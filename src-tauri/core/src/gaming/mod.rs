//! Game Mode: temporary, fully reversible performance tuning while a game runs.
//!
//! What it may change, by preset:
//!
//! | Change                                   | Balanced | Performance | Maximum |
//! |------------------------------------------|----------|-------------|---------|
//! | Switch to an existing high-performance plan (on AC power) | yes | yes | yes |
//! | Game priority                            | Above normal | High    | High    |
//! | Background apps to Below normal priority | no       | yes         | yes     |
//! | Silence toast notifications              | no       | yes         | yes     |
//! | Background apps to Efficiency mode       | no       | no          | yes     |
//! | Page out memory of idle background apps  | no       | no          | yes     |
//! | Windows Game Mode on (if you'd turned it off) | yes | yes        | yes     |
//! | Pause Game Bar background recording      | no       | yes         | yes     |
//! | NEXORA itself steps back (low priority, Efficiency mode, memory freed) | yes | yes | yes |
//!
//! A game started after Game Mode is switched on is picked up automatically.
//!
//! Safety rules:
//! * Every change is written to a recovery journal on disk *before* it is made.
//!   On the next start after a crash, the journal is replayed in reverse.
//! * A process is only restored when its PID, name and start time all still
//!   match, so a reused PID can never be affected.
//! * Services are never stopped, nothing is suspended or killed automatically,
//!   and Realtime priority is never used.
//! * Anti-cheat, audio, voice chat, overlays, drivers, launchers, security
//!   software and Windows itself are excluded from every change.

pub mod fps;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::fsutil::{atomic_write, read_json_with_backup};
use crate::monitoring::{ProcessFacts, ProcessMonitor, TelemetryEngine};
use crate::platform::{gamebar, notify, power, process, process::Priority};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: String,
    pub name: String,
    pub executable: String,
    pub priority: String,
    pub auto_detect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedGame {
    pub name: String,
    pub executable: String,
    pub pid: u32,
    pub cpu_usage: f32,
    pub memory_bytes: u64,
    /// "profile" or "library" (found inside a Steam/Epic/Xbox/... game folder).
    pub source: String,
    #[serde(default)]
    pub start_time: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundAppCandidate {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_usage: f32,
    pub is_safe_to_close: bool,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamingLogEntry {
    pub timestamp: String,
    pub event_type: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoostAction {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub applied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemTier {
    pub total_ram_gb: f32,
    pub logical_cpus: usize,
    pub is_low_end: bool,
    pub recommended_preset: String,
    pub on_battery: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamingModeState {
    pub is_enabled: bool,
    pub preset: String,
    pub active_game: Option<DetectedGame>,
    pub session_start: Option<String>,
    pub session_duration_seconds: u64,
    pub original_power_scheme_guid: Option<String>,
    pub current_power_scheme_name: String,
    pub managed_processes_count: usize,
    pub activity_logs: Vec<GamingLogEntry>,
    pub actions: Vec<BoostAction>,
    pub system_tier: SystemTier,
    pub auto_game_mode: bool,
    pub recovered_from_crash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Balanced,
    Performance,
    Maximum,
}

impl Preset {
    pub fn parse(s: &str) -> Preset {
        match s.to_ascii_lowercase().as_str() {
            "balanced" => Preset::Balanced,
            "maximum" | "max" | "ultimate" => Preset::Maximum,
            _ => Preset::Performance,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Preset::Balanced => "Balanced",
            Preset::Performance => "Performance",
            Preset::Maximum => "Maximum",
        }
    }
    fn game_priority(self) -> Priority {
        match self {
            Preset::Balanced => Priority::AboveNormal,
            _ => Priority::High,
        }
    }
    fn lowers_background(self) -> bool {
        self != Preset::Balanced
    }
    fn silences_toasts(self) -> bool {
        self != Preset::Balanced
    }
    fn efficiency_mode(self) -> bool {
        self == Preset::Maximum
    }
    fn trims_memory(self) -> bool {
        self == Preset::Maximum
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct ProcChange {
    pid: u32,
    name: String,
    start_time: u64,
    original_priority: Option<Priority>,
    priority_set: bool,
    efficiency_set: bool,
    role: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
struct Journal {
    version: u32,
    started_at: String,
    preset: String,
    original_power_guid: Option<String>,
    applied_power_guid: Option<String>,
    /// `Some(backup)` when toasts were changed.
    toast_backup: Option<notify::ToastBackup>,
    processes: Vec<ProcChange>,
    game: Option<(u32, u64)>,
    /// Game Bar settings changed for this session (per-user registry values).
    #[serde(default)]
    gamebar: Vec<gamebar::Backup>,
}

struct Runtime {
    state: GamingModeState,
    journal: Option<Journal>,
    /// A game the user switched Game Mode off for; auto mode leaves it alone.
    suppressed_game: Option<(u32, u64)>,
}

struct Inner {
    rt: Mutex<Runtime>,
    profiles: Mutex<Vec<GameProfile>>,
    journal_path: PathBuf,
    profiles_path: PathBuf,
    auto_mode: AtomicBool,
    /// The user streams or records: capture apps are raised and the game is
    /// kept at Above normal so the encoder never starves.
    streaming: AtomicBool,
    stop: AtomicBool,
    /// Active power plan name, refreshed at most every 10 s (powercfg is a process spawn).
    power_name: Mutex<(Option<std::time::Instant>, String)>,
}

/// Thread-safe Game Mode controller, managed as application state.
#[derive(Clone)]
pub struct GamingEngine {
    inner: Arc<Inner>,
}

// ----------------------------------------------------------------------------
// Process classification
// ----------------------------------------------------------------------------

/// Processes Game Mode never touches, matched on the lower-case executable name.
const EXCLUDED_EXACT: &[&str] = &[
    // anti-cheat
    "vgc.exe", "vgtray.exe", "easyanticheat.exe", "easyanticheat_eos.exe", "eaanticheat.gameservice.exe",
    "beservice.exe", "beservice_x64.exe", "faceitservice.exe", "faceit.exe", "faceitclient.exe",
    "esportal.exe", "gameguard.exe", "gamemon.exe", "gamemon64.exe", "xigncode.exe", "zakynthos.exe",
    "nprotect.exe", "pnkbstra.exe", "pnkbstrb.exe", "mhyprot.exe", "atvi-randgrid_sr.exe",
    // launchers and their helpers (DRM, overlays, downloads)
    "steam.exe", "steamservice.exe", "steamwebhelper.exe", "gameoverlayui.exe", "gameoverlayui64.exe",
    "epicgameslauncher.exe", "epicwebhelper.exe", "eosoverlayrenderer-win64-shipping.exe",
    "riotclientservices.exe", "riotclientux.exe", "riotclientcrashhandler.exe", "battle.net.exe",
    "agent.exe", "eadesktop.exe", "eabackgroundservice.exe", "galaxyclient.exe", "galaxyclient helper.exe",
    "upc.exe", "ubisoftconnect.exe", "uplaywebcore.exe", "rockstarservice.exe", "launcher.exe",
    "socialclubhelper.exe", "xboxpcapp.exe", "xboxappservices.exe", "gamingservices.exe",
    "gamingservicesnet.exe", "gamebar.exe", "gamebarftserver.exe", "gameinputsvc.exe",
    // voice, streaming and capture
    "discord.exe", "discordptb.exe", "discordcanary.exe", "teamspeak.exe", "ts3client_win64.exe",
    "ts3client_win32.exe", "mumble.exe", "obs64.exe", "obs32.exe", "streamlabs obs.exe",
    "medal.exe", "outplayed.exe", "overwolf.exe",
    // audio
    "audiodg.exe", "voicemeeter.exe", "voicemeeterpro.exe", "voicemeeter8.exe", "voicemeeter8x64.exe",
    "nahimicsvc64.exe", "nahimicsvc32.exe", "wavessvc64.exe", "wavessyssvc64.exe",
    // input devices and RGB (macros and mice must stay responsive)
    "lghub.exe", "lghub_agent.exe", "lghub_updater.exe", "razer synapse 3.exe", "razercentralservice.exe",
    "steelseriesgg.exe", "steelseriesengine.exe", "icue.exe", "corsair.service.exe", "armourycrate.exe",
    // GPU tools
    "nvcontainer.exe", "nvdisplay.container.exe", "nvidia share.exe", "nvsphelper64.exe", "nvidia app.exe",
    "radeonsoftware.exe", "amdrsserv.exe", "amdow.exe", "atieclxx.exe", "igfxem.exe", "igcc.exe",
    "msiafterburner.exe", "rtss.exe", "rtsshooksloader64.exe",
    // NEXORA itself
    "nexora.exe",
];
/// Substrings that mark a process as off-limits (security suites, drivers, anti-cheat).
const EXCLUDED_CONTAINS: &[&str] = &[
    "anticheat", "anti-cheat", "battleye", "vanguard", "defender", "antivirus", "avast", "avg",
    "kaspersky", "bdagent", "bitdefender", "norton", "mcafee", "eset", "malwarebytes", "sophos",
    "realtek", "nvidia", "amd", "intel", "synaptics", "elan", "audio", "sound", "driver", "update",
    "installer", "setup", "msiexec", "crash", "webview",
];
/// Executables in launcher folders that are not the game itself.
const NOT_A_GAME: &[&str] = &[
    "crash", "report", "launcher", "updater", "update", "setup", "install", "uninst", "redist",
    "vcredist", "vc_redist", "dxsetup", "dotnet", "prereq", "easyanticheat", "battleye", "helper",
    "service", "overlay", "webhelper", "bootstrap", "unitycrashhandler", "cefprocess",
];
/// Streaming and capture apps that get Above normal priority in streaming mode.
const STREAM_APPS: &[&str] = &[
    "obs64.exe", "obs32.exe", "obs.exe", "streamlabs obs.exe", "streamlabs desktop.exe", "xsplit.core.exe",
    "xsplitbroadcaster.exe", "twitchstudio.exe", "prismlivestudio.exe", "nvidia broadcast.exe", "voicemeeter.exe",
    "voicemeeterpro.exe", "voicemeeter8.exe", "voicemeeter8x64.exe",
];

/// Browsers already manage Efficiency mode for their own tabs; never override that.
const SELF_THROTTLING: &[&str] = &["msedge.exe", "chrome.exe", "brave.exe", "firefox.exe", "opera.exe", "vivaldi.exe"];

/// NEXORA's own process plus everything it started (the WebView2 processes that
/// draw the window), found by walking parent links.
/// Any game NEXORA has no profile for: the fullscreen 3D app in front, unless it's
/// a browser, player or other everyday app, a Windows component, or protected.
fn detect_fullscreen(facts: &[ProcessFacts], pid: Option<u32>) -> Option<DetectedGame> {
    let pid = pid?;
    let f = facts.iter().find(|f| f.pid == pid)?;
    let exe = f.exe.to_ascii_lowercase().replace('/', "\\");
    if !f.same_user || is_protected_for_gaming(&f.name) || crate::platform::foreground::is_not_game(&f.name) || exe.contains("\\windows\\") || exe.contains("\\windowsapps\\microsoft.") {
        return None;
    }
    let pretty = f.name.trim_end_matches(".exe").trim_end_matches(".EXE").replace(['-', '_'], " ");
    Some(DetectedGame { name: pretty, executable: f.name.clone(), pid: f.pid, cpu_usage: f.cpu_usage, memory_bytes: f.memory_bytes, source: "fullscreen".into(), start_time: f.start_time })
}

/// Releases memory NEXORA itself (and its WebView2 helpers) isn't using, e.g. when
/// its window goes to the tray. Windows pages back in whatever is needed later.
pub fn trim_own_memory() -> usize {
    let facts = TelemetryEngine::process_facts();
    own_process_tree(&facts).into_iter().filter(|pid| process::trim_working_set(*pid)).count()
}

fn own_process_tree(facts: &[ProcessFacts]) -> std::collections::HashSet<u32> {
    let mut set = std::collections::HashSet::from([std::process::id()]);
    loop {
        let before = set.len();
        for f in facts {
            if let Some(p) = f.parent {
                if set.contains(&p) && f.pid > 4 {
                    set.insert(f.pid);
                }
            }
        }
        if set.len() == before {
            return set;
        }
    }
}

pub fn is_protected_for_gaming(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ProcessMonitor::is_critical_process(&n) || EXCLUDED_EXACT.contains(&n.as_str()) || EXCLUDED_CONTAINS.iter().any(|s| n.contains(s))
}

const LIBRARY_MARKERS: &[&str] = &[
    "\\steamapps\\common\\", "\\epic games\\", "\\xboxgames\\", "\\gog galaxy\\games\\", "\\gog games\\",
    "\\riot games\\", "\\ea games\\", "\\origin games\\", "\\ubisoft game launcher\\games\\",
    "\\rockstar games\\", "\\battle.net\\games\\", "\\windowsapps\\microsoft.minecraft",
];

fn looks_like_library_game(f: &ProcessFacts) -> bool {
    let exe = f.exe.replace('/', "\\").to_ascii_lowercase();
    let name = f.name.to_ascii_lowercase();
    LIBRARY_MARKERS.iter().any(|m| exe.contains(m)) && name.ends_with(".exe") && !NOT_A_GAME.iter().any(|w| name.contains(w)) && !is_protected_for_gaming(&name)
}

fn category_for(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi"].iter().any(|b| n.contains(b)) {
        "Web Browser"
    } else if ["slack", "teams", "zoom", "skype", "whatsapp", "telegram", "signal"].iter().any(|b| n.contains(b)) {
        "Communication"
    } else if ["onedrive", "dropbox", "googledrive", "icloud", "mega"].iter().any(|b| n.contains(b)) {
        "Cloud Sync"
    } else if ["code", "idea", "devenv", "node", "python", "java", "docker"].iter().any(|b| n.contains(b)) {
        "Developer Tool"
    } else if ["spotify", "vlc", "music", "itunes"].iter().any(|b| n.contains(b)) {
        "Media"
    } else {
        "Background App"
    }
}

/// Builds the default list of well-known games.
fn default_profiles() -> Vec<GameProfile> {
    [
        ("Counter-Strike 2", "cs2.exe"), ("Valorant", "valorant-win64-shipping.exe"), ("Cyberpunk 2077", "cyberpunk2077.exe"),
        ("Dota 2", "dota2.exe"), ("Grand Theft Auto V", "gta5.exe"), ("Grand Theft Auto V Enhanced", "gta5_enhanced.exe"),
        ("Fortnite", "fortniteclient-win64-shipping.exe"), ("Elden Ring", "eldenring.exe"), ("Apex Legends", "r5apex.exe"),
        ("Apex Legends (DX12)", "r5apex_dx12.exe"), ("Helldivers 2", "helldivers2.exe"), ("Overwatch 2", "overwatch.exe"),
        ("Rocket League", "rocketleague.exe"), ("Rainbow Six Siege", "rainbowsix.exe"), ("Call of Duty", "cod.exe"),
        ("Baldur's Gate 3", "bg3_dx11.exe"), ("Baldur's Gate 3 (Vulkan)", "bg3.exe"), ("Starfield", "starfield.exe"),
        ("League of Legends", "league of legends.exe"), ("Minecraft (Java)", "javaw.exe"), ("Minecraft (Bedrock)", "minecraft.windows.exe"),
        ("PUBG: Battlegrounds", "tslgame.exe"), ("Marvel Rivals", "marvel-win64-shipping.exe"), ("Delta Force", "deltaforceclient-win64-shipping.exe"),
        ("Black Myth: Wukong", "b1-win64-shipping.exe"), ("Path of Exile 2", "pathofexile.exe"), ("Roblox", "robloxplayerbeta.exe"),
        ("World of Warcraft", "wow.exe"), ("Genshin Impact", "genshinimpact.exe"), ("Red Dead Redemption 2", "rdr2.exe"),
        ("The Finals", "discovery.exe"), ("Escape from Tarkov", "escapefromtarkov.exe"), ("Rust", "rustclient.exe"),
        ("Warframe", "warframe.x64.exe"), ("Destiny 2", "destiny2.exe"), ("Team Fortress 2", "tf_win64.exe"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (n, e))| GameProfile { id: format!("builtin-{}", i + 1), name: n.to_string(), executable: e.to_string(), priority: "High".into(), auto_detect: true })
    .collect()
}

fn validate_profile(p: &GameProfile) -> Result<GameProfile, String> {
    let exe = p.executable.trim().to_ascii_lowercase();
    if exe.len() < 5 || exe.len() > 128 || !exe.ends_with(".exe") || exe.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("Enter just the game's .exe file name, for example game.exe".into());
    }
    if is_protected_for_gaming(&exe) {
        return Err("That program is a system, security or launcher process and can't be a game profile".into());
    }
    let name = p.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err("Give the game a name (up to 80 characters)".into());
    }
    let prio = match Priority::parse(&p.priority) {
        Priority::High => "High",
        Priority::AboveNormal => "AboveNormal",
        _ => "Normal",
    };
    Ok(GameProfile {
        id: if p.id.trim().is_empty() { uuid::Uuid::new_v4().to_string() } else { p.id.chars().take(64).collect() },
        name: name.to_string(),
        executable: exe,
        priority: prio.into(),
        auto_detect: p.auto_detect,
    })
}

fn system_tier() -> SystemTier {
    let m = TelemetryEngine::get_metrics();
    let (_, cpus) = TelemetryEngine::get_cpu_brand_and_cores();
    let ram_gb = m.total_memory_bytes as f32 / 1024f32.powi(3);
    let low = ram_gb <= 8.5 || cpus <= 4;
    SystemTier {
        total_ram_gb: (ram_gb * 10.0).round() / 10.0,
        logical_cpus: cpus,
        is_low_end: low,
        recommended_preset: if low { "Maximum" } else { "Performance" }.into(),
        on_battery: power::on_battery(),
    }
}

fn log(state: &mut GamingModeState, kind: &str, msg: impl Into<String>) {
    state.activity_logs.insert(0, GamingLogEntry { timestamp: Local::now().to_rfc3339(), event_type: kind.into(), message: msg.into() });
    state.activity_logs.truncate(100);
}

// ----------------------------------------------------------------------------
// Engine
// ----------------------------------------------------------------------------

impl GamingEngine {
    pub fn init() -> Self {
        let dir = crate::data_dir();
        let _ = fs::create_dir_all(&dir);
        Self::init_at(dir.join("gaming_recovery.json"), dir.join("game_profiles.json"))
    }

    pub fn init_at(journal_path: PathBuf, profiles_path: PathBuf) -> Self {
        let mut profiles = default_profiles();
        if let Some(custom) = read_json_with_backup::<Vec<GameProfile>>(&profiles_path) {
            for p in custom.into_iter().filter_map(|p| validate_profile(&p).ok()) {
                if !profiles.iter().any(|x| x.executable == p.executable) {
                    profiles.push(p);
                }
            }
        }

        let state = GamingModeState {
            is_enabled: false,
            preset: "Performance".into(),
            active_game: None,
            session_start: None,
            session_duration_seconds: 0,
            original_power_scheme_guid: None,
            current_power_scheme_name: String::new(),
            managed_processes_count: 0,
            activity_logs: Vec::new(),
            actions: Vec::new(),
            system_tier: system_tier(),
            auto_game_mode: false,
            recovered_from_crash: false,
        };
        let engine = GamingEngine {
            inner: Arc::new(Inner {
                rt: Mutex::new(Runtime { state, journal: None, suppressed_game: None }),
                profiles: Mutex::new(profiles),
                journal_path,
                profiles_path,
                auto_mode: AtomicBool::new(false),
                streaming: AtomicBool::new(false),
                stop: AtomicBool::new(false),
                power_name: Mutex::new((None, String::new())),
            }),
        };

        // Crash recovery: a journal on disk means the last session never finished.
        if let Some(journal) = read_json_with_backup::<Journal>(&engine.inner.journal_path) {
            let mut rt = engine.rt();
            let summary = engine.undo(&journal);
            rt.state.recovered_from_crash = true;
            log(&mut rt.state, "Recovery", format!("Previous Game Mode session did not close cleanly. Restored: {}", summary));
            drop(rt);
            engine.remove_journal();
        } else {
            let mut rt = engine.rt();
            log(&mut rt.state, "System", "Game Mode ready. Nothing runs in the background until you turn it on.");
        }
        engine
    }

    fn rt(&self) -> MutexGuard<'_, Runtime> {
        self.inner.rt.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn save_journal(&self, j: &Journal) {
        if let Ok(json) = serde_json::to_vec_pretty(j) {
            let _ = atomic_write(&self.inner.journal_path, &json);
        }
    }

    fn remove_journal(&self) {
        let _ = fs::remove_file(&self.inner.journal_path);
        let _ = fs::remove_file(self.inner.journal_path.with_extension("bak"));
    }

    fn power_scheme_name(&self, force: bool) -> String {
        let mut cache = self.inner.power_name.lock().unwrap_or_else(|p| p.into_inner());
        let stale = cache.0.map(|t| t.elapsed() > Duration::from_secs(10)).unwrap_or(true);
        if force || stale {
            cache.1 = power::active_scheme().map(|s| s.name).unwrap_or_else(|| "Unknown".into());
            cache.0 = Some(std::time::Instant::now());
        }
        cache.1.clone()
    }

    pub fn get_state(&self) -> GamingModeState {
        let power_name = self.power_scheme_name(false);
        let mut rt = self.rt();
        if let Some(start) = rt.state.session_start.clone() {
            if let Ok(t) = chrono::DateTime::parse_from_rfc3339(&start) {
                rt.state.session_duration_seconds = (Local::now().timestamp() - t.timestamp()).max(0) as u64;
            }
        }
        rt.state.current_power_scheme_name = power_name;
        rt.state.auto_game_mode = self.inner.auto_mode.load(Ordering::Relaxed);
        rt.state.clone()
    }

    pub fn get_custom_profiles(&self) -> Vec<GameProfile> {
        self.inner.profiles.lock().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn add_custom_profile(&self, profile: GameProfile) -> Result<GameProfile, String> {
        let p = validate_profile(&profile)?;
        let mut profiles = self.inner.profiles.lock().map_err(|_| "Profiles unavailable")?;
        profiles.retain(|x| x.executable != p.executable);
        profiles.push(p.clone());
        let custom: Vec<_> = profiles.iter().filter(|x| !x.id.starts_with("builtin-")).cloned().collect();
        if let Ok(json) = serde_json::to_vec_pretty(&custom) {
            let _ = atomic_write(&self.inner.profiles_path, &json);
        }
        Ok(p)
    }

    pub fn remove_custom_profile(&self, id: &str) -> Result<(), String> {
        if id.starts_with("builtin-") {
            return Err("Built-in profiles can't be removed".into());
        }
        let mut profiles = self.inner.profiles.lock().map_err(|_| "Profiles unavailable")?;
        profiles.retain(|x| x.id != id);
        let custom: Vec<_> = profiles.iter().filter(|x| !x.id.starts_with("builtin-")).cloned().collect();
        if let Ok(json) = serde_json::to_vec_pretty(&custom) {
            let _ = atomic_write(&self.inner.profiles_path, &json);
        }
        Ok(())
    }

    /// Finds a running game: known profiles first, then anything launched from a game library folder.
    pub fn detect_active_game(&self) -> Option<DetectedGame> {
        let facts = TelemetryEngine::process_facts();
        self.detect_in(&facts).or_else(|| detect_fullscreen(&facts, crate::platform::foreground::fullscreen_3d_pid()))
    }

    fn detect_in(&self, facts: &[ProcessFacts]) -> Option<DetectedGame> {
        let profiles = self.get_custom_profiles();
        let by_exe: HashMap<String, &GameProfile> = profiles.iter().filter(|p| p.auto_detect).map(|p| (p.executable.to_ascii_lowercase(), p)).collect();
        let mut best: Option<DetectedGame> = None;
        for f in facts {
            let lower = f.name.to_ascii_lowercase();
            let hit = if let Some(p) = by_exe.get(&lower) {
                // javaw.exe is only Minecraft when it is clearly Minecraft.
                if lower == "javaw.exe" && !f.exe.to_ascii_lowercase().contains("minecraft") {
                    None
                } else {
                    Some((p.name.clone(), "profile"))
                }
            } else if looks_like_library_game(f) {
                let pretty = f.name.trim_end_matches(".exe").trim_end_matches(".EXE").replace(['-', '_'], " ");
                Some((pretty, "library"))
            } else {
                None
            };
            if let Some((name, source)) = hit {
                let cand = DetectedGame {
                    name,
                    executable: f.name.clone(),
                    pid: f.pid,
                    cpu_usage: f.cpu_usage,
                    memory_bytes: f.memory_bytes,
                    source: source.into(),
                    start_time: f.start_time,
                };
                let better = match &best {
                    None => true,
                    Some(b) => (cand.source == "profile" && b.source != "profile") || (cand.source == b.source && cand.memory_bytes > b.memory_bytes),
                };
                if better {
                    best = Some(cand);
                }
            }
        }
        best
    }

    /// Background apps the user may choose to close (never closed automatically).
    pub fn get_background_process_candidates(&self) -> Vec<BackgroundAppCandidate> {
        let facts = TelemetryEngine::process_facts();
        let game_pid = self.rt().state.active_game.as_ref().map(|g| g.pid);
        let mut v: Vec<_> = facts
            .into_iter()
            .filter(|f| f.same_user && Some(f.pid) != game_pid && !is_protected_for_gaming(&f.name))
            .filter(|f| f.memory_bytes > 150 * 1024 * 1024 || f.cpu_usage > 1.0)
            .map(|f| BackgroundAppCandidate {
                pid: f.pid,
                category: category_for(&f.name).into(),
                name: f.name,
                memory_bytes: f.memory_bytes,
                cpu_usage: f.cpu_usage,
                is_safe_to_close: true,
            })
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.memory_bytes));
        v.truncate(25);
        v
    }

    pub fn close_background_process(&self, pid: u32, expected_name: Option<&str>) -> Result<bool, String> {
        if let Some(n) = expected_name {
            if is_protected_for_gaming(n) {
                return Err(format!("'{}' is protected and won't be closed", n));
            }
        }
        let killed = ProcessMonitor::terminate_process(pid, expected_name)?;
        if killed {
            let mut rt = self.rt();
            rt.state.managed_processes_count += 1;
            log(&mut rt.state, "Process", format!("Closed {} at your request", expected_name.unwrap_or("app")));
        }
        Ok(killed)
    }

    /// Turns Game Mode on or off.
    pub fn toggle_gaming_mode(&self, enable: bool, preset: String) -> Result<GamingModeState, String> {
        if enable {
            self.enable(Preset::parse(&preset))
        } else {
            self.disable("Turned off by you", true)
        }
    }

    pub fn enable(&self, preset: Preset) -> Result<GamingModeState, String> {
        // Re-applying with a new preset: undo first so changes never stack.
        if self.rt().state.is_enabled {
            self.disable("Switching preset", false)?;
        }
        let facts = TelemetryEngine::process_facts();
        let game = self.detect_in(&facts);
        let tier = system_tier();

        let mut journal = Journal {
            version: 1,
            started_at: Local::now().to_rfc3339(),
            preset: preset.label().into(),
            game: game.as_ref().map(|g| (g.pid, g.start_time)),
            ..Default::default()
        };
        let mut actions: Vec<BoostAction> = Vec::new();
        let mut logs: Vec<(String, String)> = Vec::new();

        // 1. Power plan (skipped on battery to protect battery life and heat).
        let schemes = power::list_schemes();
        let active = schemes.iter().find(|s| s.active).cloned();
        let target = power::best_performance_scheme(&schemes);
        match (tier.on_battery, &active, &target) {
            (Some(true), _, _) => actions.push(BoostAction { id: "power".into(), label: "Power plan".into(), detail: "Kept as is because you're on battery".into(), applied: false }),
            (_, Some(a), Some(t)) if a.guid != t.guid => {
                journal.original_power_guid = Some(a.guid.clone());
                journal.applied_power_guid = Some(t.guid.clone());
                self.save_journal(&journal);
                let ok = power::activate(&t.guid);
                if !ok {
                    journal.original_power_guid = None;
                    journal.applied_power_guid = None;
                }
                actions.push(BoostAction { id: "power".into(), label: "Power plan".into(), detail: if ok { format!("{} → {}", a.name, t.name) } else { "Windows refused the switch".into() }, applied: ok });
                logs.push(("Power".into(), if ok { format!("Switched power plan to {}", t.name) } else { "Could not switch power plan".into() }));
            }
            (_, Some(a), Some(_)) => actions.push(BoostAction { id: "power".into(), label: "Power plan".into(), detail: format!("Already on {}", a.name), applied: false }),
            _ => actions.push(BoostAction { id: "power".into(), label: "Power plan".into(), detail: "No high-performance plan on this PC; Windows power mode is left as you set it".into(), applied: false }),
        }

        // 2. Notifications.
        if preset.silences_toasts() {
            if let Some(backup) = notify::read_toasts() {
                journal.toast_backup = Some(backup);
                self.save_journal(&journal);
                let ok = notify::set_toasts(false);
                if !ok {
                    journal.toast_backup = None;
                }
                actions.push(BoostAction { id: "toasts".into(), label: "Notifications".into(), detail: if ok { "Pop-up notifications paused".into() } else { "Could not pause notifications".into() }, applied: ok });
            }
        }

        // 2b. Windows Game Mode and Game Bar background recording (per user, restored after).
        if let Some(b) = gamebar::change(gamebar::WINDOWS_GAME_MODE, 1, 1) {
            journal.gamebar.push(b);
            self.save_journal(&journal);
            actions.push(BoostAction { id: "windows_game_mode".into(), label: "Windows Game Mode".into(), detail: "Switched on for this session (it was off)".into(), applied: true });
        }
        if preset.lowers_background() {
            if let Some(b) = gamebar::change(gamebar::BACKGROUND_CAPTURE, 0, 0) {
                journal.gamebar.push(b);
                self.save_journal(&journal);
                actions.push(BoostAction { id: "capture".into(), label: "Background recording".into(), detail: "Game Bar's \"record what happened\" paused".into(), applied: true });
                logs.push(("Game Bar".into(), "Paused background recording".into()));
            }
        }

        // 3. Game priority.
        if let Some(g) = &game {
            let target = self.game_priority_for(preset);
            let original = process::get_priority(g.pid);
            journal.processes.push(ProcChange { pid: g.pid, name: g.executable.clone(), start_time: g.start_time, original_priority: original, priority_set: true, efficiency_set: false, role: "game".into() });
            self.save_journal(&journal);
            let ok = process::set_priority(g.pid, target);
            if let Some(last) = journal.processes.last_mut() {
                last.priority_set = ok;
            }
            actions.push(BoostAction { id: "game_priority".into(), label: "Game priority".into(), detail: if ok { format!("{} set to {}", g.name, target.label()) } else { format!("{} kept at its current priority (Windows denied the change)", g.name) }, applied: ok });
            logs.push(("Priority".into(), format!("{}: {} priority {}", g.name, target.label(), if ok { "applied" } else { "not applied" })));
        } else {
            actions.push(BoostAction { id: "game_priority".into(), label: "Game priority".into(), detail: "Waiting for your game. Start it and NEXORA picks it up within a few seconds.".into(), applied: false });
        }

        // 4. Background apps.
        let game_pid = game.as_ref().map(|g| g.pid);
        let background: Vec<&ProcessFacts> = facts
            .iter()
            .filter(|f| f.same_user && Some(f.pid) != game_pid && !(game_pid.is_some() && f.parent == game_pid) && !is_protected_for_gaming(&f.name) && f.pid != std::process::id())
            .collect();

        if preset.lowers_background() {
            let mut planned = Vec::new();
            for f in &background {
                let original = process::get_priority(f.pid);
                // Only lower apps at Normal or Above normal; respect anything the user tuned.
                if !matches!(original, Some(Priority::Normal) | Some(Priority::AboveNormal)) {
                    continue;
                }
                let eff = preset.efficiency_mode() && !SELF_THROTTLING.contains(&f.name.to_ascii_lowercase().as_str());
                planned.push(ProcChange { pid: f.pid, name: f.name.clone(), start_time: f.start_time, original_priority: original, priority_set: true, efficiency_set: eff, role: "background".into() });
            }
            let first = journal.processes.len();
            journal.processes.extend(planned);
            self.save_journal(&journal);
            let mut lowered = 0usize;
            let mut eco = 0usize;
            for change in journal.processes[first..].iter_mut() {
                change.priority_set = process::set_priority(change.pid, Priority::BelowNormal);
                if change.priority_set {
                    lowered += 1;
                }
                if change.efficiency_set {
                    change.efficiency_set = process::set_efficiency_mode(change.pid, true);
                    if change.efficiency_set {
                        eco += 1;
                    }
                }
            }
            journal.processes.retain(|c| c.role == "game" || c.priority_set || c.efficiency_set);
            self.save_journal(&journal);
            actions.push(BoostAction { id: "background".into(), label: "Background apps".into(), detail: format!("{} apps lowered to Below normal priority", lowered), applied: lowered > 0 });
            if preset.efficiency_mode() {
                actions.push(BoostAction { id: "efficiency".into(), label: "Efficiency mode".into(), detail: format!("{} background apps in Windows Efficiency mode", eco), applied: eco > 0 });
            }
            logs.push(("Process".into(), format!("Background apps: {} lowered, {} in Efficiency mode", lowered, eco)));
        }

        // 5. Memory: page out idle background apps only (non-destructive, nothing to undo).
        if preset.trims_memory() {
            let mut trimmed = 0;
            for f in background.iter().filter(|f| f.cpu_usage < 0.5) {
                if process::trim_working_set(f.pid) {
                    trimmed += 1;
                }
            }
            actions.push(BoostAction { id: "memory".into(), label: "Free memory".into(), detail: format!("Released unused memory from {} idle apps", trimmed), applied: trimmed > 0 });
        }

        // 5b. Streaming: capture apps up to Above normal so the stream stays smooth.
        if self.inner.streaming.load(Ordering::Relaxed) {
            let first = journal.processes.len();
            for f in facts.iter().filter(|f| f.same_user && STREAM_APPS.contains(&f.name.to_ascii_lowercase().as_str())) {
                let original = process::get_priority(f.pid);
                if original == Some(Priority::Normal) {
                    journal.processes.push(ProcChange { pid: f.pid, name: f.name.clone(), start_time: f.start_time, original_priority: original, priority_set: true, efficiency_set: false, role: "stream".into() });
                }
            }
            self.save_journal(&journal);
            let mut raised = Vec::new();
            for change in journal.processes[first..].iter_mut() {
                change.priority_set = process::set_priority(change.pid, Priority::AboveNormal);
                if change.priority_set {
                    raised.push(change.name.clone());
                }
            }
            journal.processes.retain(|c| c.role == "game" || c.priority_set || c.efficiency_set);
            self.save_journal(&journal);
            actions.push(BoostAction {
                id: "streaming".into(),
                label: "Streaming".into(),
                detail: if raised.is_empty() { "Game kept at Above normal so your encoder has room. Start OBS or your streaming app before Game Mode to boost it too.".into() } else { format!("{} raised to Above normal; game kept at Above normal so the encoder never starves", raised.join(", ")) },
                applied: true,
            });
        }

        // 6. NEXORA steps back: its own window and web view drop to low priority and
        // Efficiency mode, and release memory, so every spare cycle goes to the game.
        let own = own_process_tree(&facts);
        let first = journal.processes.len();
        for f in facts.iter().filter(|f| own.contains(&f.pid)) {
            let original = process::get_priority(f.pid);
            if !matches!(original, Some(Priority::Normal) | Some(Priority::AboveNormal)) {
                continue;
            }
            journal.processes.push(ProcChange { pid: f.pid, name: f.name.clone(), start_time: f.start_time, original_priority: original, priority_set: true, efficiency_set: true, role: "nexora".into() });
        }
        self.save_journal(&journal);
        let mut quiet = 0;
        for change in journal.processes[first..].iter_mut() {
            change.priority_set = process::set_priority(change.pid, Priority::BelowNormal);
            change.efficiency_set = process::set_efficiency_mode(change.pid, true);
            process::trim_working_set(change.pid);
            if change.priority_set || change.efficiency_set {
                quiet += 1;
            }
        }
        journal.processes.retain(|c| c.role == "game" || c.priority_set || c.efficiency_set);
        self.save_journal(&journal);
        if quiet > 0 {
            actions.push(BoostAction { id: "nexora_quiet".into(), label: "NEXORA steps back".into(), detail: "NEXORA runs at low priority in Efficiency mode while you play".into(), applied: true });
        }

        let managed = journal.processes.len();
        let mut rt = self.rt();
        rt.journal = Some(journal);
        rt.suppressed_game = None;
        let st = &mut rt.state;
        st.is_enabled = true;
        st.preset = preset.label().into();
        st.active_game = game;
        st.session_start = Some(Local::now().to_rfc3339());
        st.session_duration_seconds = 0;
        st.original_power_scheme_guid = active.map(|a| a.guid);
        st.managed_processes_count = managed;
        st.actions = actions;
        st.system_tier = tier;
        st.recovered_from_crash = false;
        for (k, m) in logs.into_iter().rev() {
            log(st, &k, m);
        }
        log(st, "Session", format!("Game Mode on ({} preset)", preset.label()));
        let out = st.clone();
        drop(rt);
        let mut out = out;
        out.current_power_scheme_name = self.power_scheme_name(true);
        // Performance and Maximum: with administrator rights, also clear Windows'
        // standby (cached) memory so the game starts with the most free RAM.
        // Nothing to undo: Windows refills the cache as files are read again.
        if !matches!(preset, Preset::Balanced) && crate::platform::memory::purge_standby_list().is_ok() {
            let name = out.current_power_scheme_name.clone();
            {
                let mut rt = self.rt();
                log(&mut rt.state, "Memory", "Cleared cached memory for the game");
                out = rt.state.clone();
            }
            out.current_power_scheme_name = name;
        }
        Ok(out)
    }

    /// Undoes everything in the journal. Returns a short summary.
    fn undo(&self, j: &Journal) -> String {
        let mut restored_procs = 0;
        let mut skipped = 0;
        let facts: HashMap<u32, (String, u64)> = TelemetryEngine::process_facts().into_iter().map(|f| (f.pid, (f.name, f.start_time))).collect();
        for c in j.processes.iter().rev() {
            match facts.get(&c.pid) {
                Some((name, start)) if name.eq_ignore_ascii_case(&c.name) && *start == c.start_time => {
                    if c.efficiency_set {
                        process::set_efficiency_mode(c.pid, false);
                    }
                    if c.priority_set {
                        if let Some(orig) = c.original_priority {
                            process::set_priority(c.pid, orig);
                        }
                    }
                    restored_procs += 1;
                }
                _ => skipped += 1, // process exited; its settings went with it
            }
        }
        let mut parts = vec![format!("{} apps", restored_procs)];
        if let (Some(orig), Some(applied)) = (&j.original_power_guid, &j.applied_power_guid) {
            let current = power::active_scheme().map(|s| s.guid);
            if current.as_deref() == Some(applied.as_str()) || current.is_none() {
                if power::activate(orig) {
                    parts.push("power plan".into());
                }
            } else {
                parts.push("power plan left as you changed it".into());
            }
        }
        if let Some(backup) = j.toast_backup {
            if notify::restore_toasts(backup) {
                parts.push("notifications".into());
            }
        }
        if !j.gamebar.is_empty() {
            let ok = j.gamebar.iter().rev().filter(|b| gamebar::restore(b)).count();
            if ok > 0 {
                parts.push("Game Bar settings".into());
            }
        }
        if skipped > 0 {
            parts.push(format!("{} closed apps needed nothing", skipped));
        }
        parts.join(", ")
    }

    pub fn disable(&self, reason: &str, user_initiated: bool) -> Result<GamingModeState, String> {
        let mut rt = self.rt();
        let journal = rt.journal.take().or_else(|| read_json_with_backup::<Journal>(&self.inner.journal_path));
        let summary = journal.as_ref().map(|j| self.undo(j)).unwrap_or_else(|| "nothing to restore".into());
        self.remove_journal();
        if user_initiated {
            rt.suppressed_game = rt.state.active_game.as_ref().map(|g| (g.pid, g.start_time));
        }
        let st = &mut rt.state;
        let was_on = st.is_enabled;
        st.is_enabled = false;
        st.active_game = None;
        st.session_start = None;
        st.session_duration_seconds = 0;
        st.original_power_scheme_guid = None;
        st.managed_processes_count = 0;
        for a in st.actions.iter_mut() {
            a.applied = false;
        }
        if was_on {
            log(st, "Session", format!("Game Mode off ({}). Restored: {}", reason, summary));
        }
        let mut out = st.clone();
        drop(rt);
        out.current_power_scheme_name = self.power_scheme_name(true);
        Ok(out)
    }

    /// Game Mode is on but no game was running when it started: boost the game
    /// as soon as one appears, and from then on restore when it closes.
    fn adopt_game(&self) {
        let facts = TelemetryEngine::process_facts();
        let Some(g) = self.detect_in(&facts) else { return };
        let mut rt = self.rt();
        if !rt.state.is_enabled {
            return;
        }
        let Some(j) = rt.journal.as_mut() else { return };
        if j.game.is_some() {
            return;
        }
        let preset = Preset::parse(&j.preset);
        let target = self.game_priority_for(preset);
        // If the game was already lowered as a background app, undo that first.
        if let Some(i) = j.processes.iter().position(|c| c.pid == g.pid && c.start_time == g.start_time) {
            let c = j.processes.remove(i);
            if c.efficiency_set {
                process::set_efficiency_mode(c.pid, false);
            }
        }
        let original = process::get_priority(g.pid);
        j.processes.push(ProcChange { pid: g.pid, name: g.executable.clone(), start_time: g.start_time, original_priority: original, priority_set: true, efficiency_set: false, role: "game".into() });
        j.game = Some((g.pid, g.start_time));
        self.save_journal(j);
        let ok = process::set_priority(g.pid, target);
        if let Some(last) = j.processes.last_mut() {
            last.priority_set = ok;
        }
        self.save_journal(j);
        let managed = j.processes.len();
        let st = &mut rt.state;
        let detail = if ok { format!("{} set to {}", g.name, target.label()) } else { format!("{} kept at its current priority (Windows denied the change)", g.name) };
        if let Some(a) = st.actions.iter_mut().find(|a| a.id == "game_priority") {
            a.detail = detail;
            a.applied = ok;
        }
        log(st, "Priority", format!("Picked up {} after it started", g.name));
        st.active_game = Some(g);
        st.managed_processes_count = managed;
    }

    pub fn set_streaming(&self, on: bool) {
        self.inner.streaming.store(on, Ordering::Relaxed);
    }

    /// Game priority for this session: High in Performance/Maximum, but Above
    /// normal while streaming (OBS's own guidance: a High-priority game can
    /// starve the encoder and drop frames on stream).
    fn game_priority_for(&self, preset: Preset) -> Priority {
        if self.inner.streaming.load(Ordering::Relaxed) {
            Priority::AboveNormal
        } else {
            preset.game_priority()
        }
    }

    pub fn set_auto_mode(&self, on: bool) {
        self.inner.auto_mode.store(on, Ordering::Relaxed);
    }

    /// Starts the lightweight watcher: restores automatically when the game exits
    /// and, if auto mode is on, turns Game Mode on when a known game starts.
    /// Runs only while NEXORA is open.
    pub fn start_watcher(&self, preset_provider: impl Fn() -> String + Send + 'static, notify: impl Fn(&str, &str) + Send + 'static) {
        let engine = self.clone();
        std::thread::Builder::new()
            .name("nexora-game-watcher".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_secs(4));
                if engine.inner.stop.load(Ordering::Relaxed) {
                    break;
                }
                let (enabled, game, suppressed) = {
                    let rt = engine.rt();
                    (rt.state.is_enabled, rt.journal.as_ref().and_then(|j| j.game), rt.suppressed_game)
                };
                if enabled {
                    if let Some((pid, start)) = game {
                        let alive = TelemetryEngine::process_identity(pid).map(|(_, s)| s == start).unwrap_or(false);
                        if !alive && engine.disable("game closed", false).is_ok() {
                            notify("Game Mode is off", "Your game closed, so everything Game Mode changed was put back.");
                        }
                    } else {
                        engine.adopt_game();
                    }
                } else if engine.inner.auto_mode.load(Ordering::Relaxed) {
                    if let Some(g) = engine.detect_active_game() {
                        if suppressed != Some((g.pid, g.start_time)) && engine.enable(Preset::parse(&preset_provider())).is_ok() {
                            notify("Game Mode is on", &format!("{} started, so NEXORA cleared the way. Everything goes back when you close it.", g.name));
                            if crate::system::battery::on_battery() {
                                notify(
                                    "You're gaming on battery",
                                    "Games drain a laptop battery in an hour or two and the heat wears it out faster. Plug in your charger, or save and quit when you can.",
                                );
                            }
                        }
                    }
                }
            })
            .ok();
    }

    /// Called when NEXORA exits: restore everything and stop the watcher.
    pub fn shutdown(&self) {
        self.inner.stop.store(true, Ordering::Relaxed);
        if self.rt().state.is_enabled {
            let _ = self.disable("NEXORA closed", false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> (tempfile::TempDir, GamingEngine) {
        let d = tempfile::tempdir().unwrap();
        let e = GamingEngine::init_at(d.path().join("j.json"), d.path().join("p.json"));
        (d, e)
    }

    fn fact(pid: u32, name: &str, exe: &str, mem: u64) -> ProcessFacts {
        ProcessFacts { pid, parent: None, name: name.into(), exe: exe.into(), start_time: 100, cpu_usage: 1.0, memory_bytes: mem, same_user: true }
    }

    #[test]
    fn starts_disabled_with_profiles() {
        let (_d, e) = engine();
        let s = e.get_state();
        assert!(!s.is_enabled);
        assert!(e.get_custom_profiles().iter().any(|p| p.executable == "cs2.exe"));
    }

    #[test]
    fn detects_profile_games_before_library_games() {
        let (_d, e) = engine();
        let facts = vec![
            fact(10, "SomeIndie.exe", "D:\\SteamLibrary\\steamapps\\common\\Indie\\SomeIndie.exe", 900),
            fact(11, "cs2.exe", "D:\\SteamLibrary\\steamapps\\common\\Counter-Strike Global Offensive\\game\\bin\\win64\\cs2.exe", 500),
            fact(12, "UnityCrashHandler64.exe", "D:\\SteamLibrary\\steamapps\\common\\Indie\\UnityCrashHandler64.exe", 9999),
        ];
        let g = e.detect_in(&facts).unwrap();
        assert_eq!(g.pid, 11);
        assert_eq!(g.source, "profile");
        let g2 = e.detect_in(&facts[..1]).unwrap();
        assert_eq!(g2.source, "library");
        assert!(e.detect_in(&facts[2..]).is_none(), "crash handlers are not games");
    }

    #[test]
    fn javaw_is_only_minecraft_when_it_is() {
        let (_d, e) = engine();
        assert!(e.detect_in(&[fact(1, "javaw.exe", "C:\\Program Files\\Java\\bin\\javaw.exe", 1)]).is_none());
        assert!(e.detect_in(&[fact(1, "javaw.exe", "C:\\Users\\u\\AppData\\Roaming\\.minecraft\\runtime\\bin\\javaw.exe", 1)]).is_some());
    }

    #[test]
    fn protected_processes_are_never_touched() {
        for n in ["vgc.exe", "EasyAntiCheat_EOS.exe", "BEService.exe", "audiodg.exe", "Discord.exe", "obs64.exe", "MsMpEng.exe", "explorer.exe", "steam.exe", "lghub.exe", "NVIDIA Share.exe", "csrss.exe", "nexora.exe"] {
            assert!(is_protected_for_gaming(n), "{n} must be protected");
        }
        for n in ["chrome.exe", "spotify.exe", "OneDrive.exe", "slack.exe"] {
            assert!(!is_protected_for_gaming(n), "{n} may be lowered");
        }
    }

    #[test]
    fn custom_profiles_are_validated_and_persisted() {
        let (d, e) = engine();
        let bad = GameProfile { id: String::new(), name: "x".into(), executable: "C:\\evil\\x.exe".into(), priority: "Realtime".into(), auto_detect: true };
        assert!(e.add_custom_profile(bad).is_err());
        let protected = GameProfile { id: String::new(), name: "x".into(), executable: "lsass.exe".into(), priority: "High".into(), auto_detect: true };
        assert!(e.add_custom_profile(protected).is_err());
        let ok = GameProfile { id: String::new(), name: "My Game".into(), executable: "MyGame.exe".into(), priority: "Realtime".into(), auto_detect: true };
        let saved = e.add_custom_profile(ok).unwrap();
        assert_eq!(saved.executable, "mygame.exe");
        assert_eq!(saved.priority, "Normal", "realtime must never be stored");
        let e2 = GamingEngine::init_at(d.path().join("j2.json"), d.path().join("p.json"));
        assert!(e2.get_custom_profiles().iter().any(|p| p.executable == "mygame.exe"));
        assert!(e2.remove_custom_profile("builtin-1").is_err());
    }

    #[test]
    fn journal_round_trip_and_crash_recovery_clears_it() {
        let d = tempfile::tempdir().unwrap();
        let jp = d.path().join("j.json");
        let j = Journal {
            version: 1,
            started_at: "now".into(),
            preset: "Performance".into(),
            processes: vec![ProcChange { pid: 999_999, name: "gone.exe".into(), start_time: 1, original_priority: Some(Priority::Normal), priority_set: true, efficiency_set: true, role: "background".into() }],
            ..Default::default()
        };
        atomic_write(&jp, &serde_json::to_vec(&j).unwrap()).unwrap();
        let back: Journal = read_json_with_backup(&jp).unwrap();
        assert_eq!(back, j);
        let e = GamingEngine::init_at(jp.clone(), d.path().join("p.json"));
        assert!(e.get_state().recovered_from_crash);
        assert!(!jp.exists(), "journal must be cleared after recovery");
    }

    #[test]
    fn enable_then_disable_is_clean() {
        let (d, e) = engine();
        let s = e.toggle_gaming_mode(true, "Balanced".into()).unwrap();
        assert!(s.is_enabled);
        assert_eq!(s.preset, "Balanced");
        let s = e.toggle_gaming_mode(false, String::new()).unwrap();
        assert!(!s.is_enabled);
        assert!(!d.path().join("j.json").exists());
    }

    #[test]
    fn preset_parsing() {
        assert_eq!(Preset::parse("maximum"), Preset::Maximum);
        assert_eq!(Preset::parse("BALANCED"), Preset::Balanced);
        assert_eq!(Preset::parse("anything"), Preset::Performance);
        assert_eq!(Preset::Balanced.game_priority(), Priority::AboveNormal);
    }

    #[test]
    fn library_detection_ignores_helpers() {
        assert!(!looks_like_library_game(&fact(1, "EpicWebHelper.exe", "C:\\Program Files\\Epic Games\\Launcher\\EpicWebHelper.exe", 1)));
        assert!(looks_like_library_game(&fact(1, "Hades2.exe", "C:\\Program Files\\Epic Games\\Hades2\\Hades2.exe", 1)));
    }

    #[test]
    fn fullscreen_detection_skips_everyday_apps() {
        let game = fact(10, "Hollow_Knight.exe", "D:\\Games\\HK\\Hollow_Knight.exe", 900);
        let browser = fact(11, "chrome.exe", "C:\\Program Files\\Google\\Chrome\\chrome.exe", 900);
        let win = fact(12, "Magnify.exe", "C:\\Windows\\System32\\Magnify.exe", 50);
        let facts = vec![game, browser, win];
        let g = detect_fullscreen(&facts, Some(10)).unwrap();
        assert_eq!(g.name, "Hollow Knight");
        assert_eq!(g.source, "fullscreen");
        assert!(detect_fullscreen(&facts, Some(11)).is_none());
        assert!(detect_fullscreen(&facts, Some(12)).is_none());
        assert!(detect_fullscreen(&facts, None).is_none());
    }

    #[test]
    fn own_process_tree_follows_children_only() {
        let me = std::process::id();
        let mut a = fact(900_001, "msedgewebview2.exe", "", 1);
        a.parent = Some(me);
        let mut b = fact(900_002, "msedgewebview2.exe", "", 1);
        b.parent = Some(900_001);
        let mut other = fact(900_003, "game.exe", "", 1);
        other.parent = Some(1234);
        let set = own_process_tree(&[b, a, other]);
        assert!(set.contains(&me) && set.contains(&900_001) && set.contains(&900_002));
        assert!(!set.contains(&900_003));
    }

    #[test]
    fn journals_from_older_versions_still_load() {
        let j: Journal = serde_json::from_str(r#"{"version":1,"started_at":"x","preset":"Performance","original_power_guid":null,"applied_power_guid":null,"toast_backup":null,"processes":[],"game":null}"#).unwrap();
        assert!(j.gamebar.is_empty());
    }

    #[test]
    fn streaming_keeps_the_game_below_high_priority() {
        let (_d, e) = engine();
        assert_eq!(e.game_priority_for(Preset::Maximum), Priority::High);
        e.set_streaming(true);
        assert_eq!(e.game_priority_for(Preset::Maximum), Priority::AboveNormal);
        assert_eq!(e.game_priority_for(Preset::Balanced), Priority::AboveNormal);
    }
}
