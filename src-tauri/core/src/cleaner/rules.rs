//! Built-in cleaning rules. Rules are only ever defined here: the UI picks rules
//! by id and can never supply its own target folders.
//!
//! Locations were researched from each vendor's public documentation and from
//! how the apps behave; no third-party (GPL) rule files are copied.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RiskLevel {
    #[default]
    Low,
    Medium,
    High,
}

/// A folder to look in, with file name patterns and whether to look in subfolders.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TargetSpec {
    pub root: PathBuf,
    pub patterns: Vec<String>,
    pub recurse: bool,
}

/// Files a rule must never touch: a folder's direct children matching a
/// pattern, or a whole subtree (optionally only matching names).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExcludeSpec {
    pub root: PathBuf,
    pub pattern: Option<String>,
    pub whole_tree: bool,
}

impl ExcludeSpec {
    pub fn matches(&self, file: &Path) -> bool {
        let name = file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let name_ok = self.pattern.as_deref().map(|p| super::winapp2::glob(p, &name)).unwrap_or(true);
        let lower = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
        let root = lower(&self.root);
        if self.whole_tree {
            let f = lower(file);
            name_ok && f.starts_with(&format!("{}\\", root))
        } else {
            name_ok && file.parent().map(|p| lower(p) == root).unwrap_or(false)
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CleanerRule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub risk_level: RiskLevel,
    pub target_paths: Vec<PathBuf>,
    /// Lower-case extensions without the dot (`tmp`, `tar.gz`). Empty = any.
    pub extensions: Vec<String>,
    /// Lower-case file name prefixes (`thumbcache_`). Empty = any.
    #[serde(default)]
    pub name_prefixes: Vec<String>,
    /// Files modified more recently than this are left alone (in-use protection).
    pub min_age_hours: u64,
    pub enabled_by_default: bool,
    /// Location usually needs administrator rights; files that cannot be removed are skipped.
    #[serde(default)]
    pub requires_admin: bool,
    /// What happens after cleaning, in plain words.
    #[serde(default)]
    pub after_effect: String,
    /// Precise targets (community rules). When empty, `target_paths` are walked.
    #[serde(default)]
    pub targets: Vec<TargetSpec>,
    #[serde(default)]
    pub excludes: Vec<ExcludeSpec>,
    /// "builtin" or "winapp2".
    #[serde(default)]
    pub source: String,
    /// Shown before cleaning when present.
    #[serde(default)]
    pub warning: Option<String>,
}

impl CleanerRule {
    pub fn matches_file_name(&self, file_name: &str) -> bool {
        let lower = file_name.to_lowercase();
        if !self.name_prefixes.is_empty() && !self.name_prefixes.iter().any(|p| lower.starts_with(p.as_str())) {
            return false;
        }
        if !self.extensions.is_empty() && !self.extensions.iter().any(|e| lower.ends_with(&format!(".{}", e))) {
            return false;
        }
        true
    }

    /// Built-in rules plus, when asked, community rules for apps on this PC.
    pub fn all_rules(include_community: bool) -> Vec<CleanerRule> {
        let mut v = Self::get_default_rules();
        if include_community {
            v.extend(super::winapp2::community_rules());
        }
        v
    }

    pub fn get_default_rules() -> Vec<CleanerRule> {
        let mut b = RuleBuilder::default();
        let local = dirs::data_local_dir();
        let roaming = dirs::config_dir();
        let home = dirs::home_dir();
        let local_low = home.as_ref().map(|h| h.join("AppData").join("LocalLow"));
        let windir = PathBuf::from(crate::platform::windows_dir());
        let program_data = PathBuf::from(crate::platform::known_folder(crate::platform::Known::ProgramData));

        // ---------------- System ----------------
        // Your temp folder, only if it really is inside your own profile.
        // (Resolved first, so a short 8.3 name such as C:\\Users\\OSSAMA~1 still matches.)
        let inside_profile = |t: &String| match (PathBuf::from(t).canonicalize(), local.as_ref().and_then(|l| l.canonicalize().ok())) {
            (Ok(t), Some(l)) => crate::platform::exact::is_within(&t.to_string_lossy(), &l.to_string_lossy()),
            _ => false,
        };
        if let Some(temp) = std::env::var("TEMP").ok().filter(inside_profile) {
            b.add("user_temp", "User Temporary Files", "Leftovers that apps and installers write to your temp folder", "System", RiskLevel::Low)
                .paths([PathBuf::from(temp)])
                .age(24)
                .after("Nothing. Apps create new temp files when they need them. Files touched in the last 24 hours are kept.");
        }
        b.add("win_temp", "Windows System Temp", "System-level temporary files and setup leftovers", "System", RiskLevel::Low)
            .paths([windir.join("Temp")])
            .age(48)
            .admin()
            .after("Nothing. Files used in the last 48 hours are kept.");
        b.add("win_update_cache", "Windows Update Download Cache", "Update packages that were already installed", "System", RiskLevel::Low)
            .paths([windir.join("SoftwareDistribution").join("Download")])
            .age(240)
            .admin()
            .after("Nothing for installed updates. Only files older than 10 days are touched so an update in progress is never disturbed.");
        b.add("win_cbs_logs", "Windows Servicing Logs", "Archived component servicing and DISM logs", "Diagnostics", RiskLevel::Low)
            .paths([windir.join("Logs").join("CBS"), windir.join("Logs").join("DISM")])
            .ext(&["log", "cab"])
            .age(168)
            .admin()
            .after("Older troubleshooting logs are gone. Current logs are kept.");
        b.add("wer_system", "System Error Reports", "Crash reports Windows already processed", "Diagnostics", RiskLevel::Low)
            .paths([
                program_data.join("Microsoft").join("Windows").join("WER").join("ReportArchive"),
                program_data.join("Microsoft").join("Windows").join("WER").join("ReportQueue"),
            ])
            .age(72)
            .admin()
            .after("Old crash reports are gone. New crashes are still recorded.");
        b.add("system_crash_dumps", "Windows Crash Dumps", "Small memory dumps and kernel reports from past blue screens or driver resets", "Diagnostics", RiskLevel::Low)
            .paths([windir.join("Minidump"), windir.join("LiveKernelReports")])
            .ext(&["dmp"])
            .age(168)
            .admin()
            .after("You lose crash data from more than a week ago that a technician might ask for. Nothing else changes.");
        b.add("win_update_logs", "Windows Update Logs", "Old trace logs Windows Update writes while it works", "Diagnostics", RiskLevel::Low)
            .paths([windir.join("Logs").join("WindowsUpdate")])
            .ext(&["etl", "log"])
            .age(168)
            .admin()
            .after("Older update logs are gone. Windows keeps writing new ones.");
        let system_drive = PathBuf::from(format!("{}\\", crate::platform::system_drive()));
        b.add("driver_installer_leftovers", "Old Graphics Driver Installers", "Setup files AMD and NVIDIA unpack or download when you install a driver", "System", RiskLevel::Low)
            .paths([
                system_drive.join("AMD"),
                system_drive.join("NVIDIA"),
                program_data.join("NVIDIA Corporation").join("Downloader"),
            ])
            .age(72)
            .admin()
            .after("Nothing. Your installed driver keeps working; a new driver install downloads fresh files. These folders are often several GB.");

        if let Some(local) = &local {
            b.add("thumb_cache", "Explorer Thumbnail Cache", "Cached previews of images, videos and documents", "System", RiskLevel::Low)
                .paths([local.join("Microsoft").join("Windows").join("Explorer")])
                .ext(&["db"])
                .prefixes(&["thumbcache_"])
                .after("Explorer rebuilds thumbnails the next time you open a folder. Files in use are skipped.");
            b.add("inet_cache", "Legacy Internet Cache", "Cache used by older Windows components and Internet Explorer mode", "System", RiskLevel::Low)
                .paths([local.join("Microsoft").join("Windows").join("INetCache").join("IE")])
                .age(24)
                .after("Pages load slightly slower the first time.");
            b.add("crash_dumps", "Application Crash Dumps", "Memory dumps saved when apps crashed", "Diagnostics", RiskLevel::Low)
                .paths([local.join("CrashDumps")])
                .ext(&["dmp"])
                .after("You lose old crash data that developers might ask for. Nothing else changes.");
            b.add("store_app_temp", "Store App Temporary Files", "Temp files and web caches of Microsoft Store apps (Photos, Weather, Teams and others)", "System", RiskLevel::Low)
                .paths(list_dirs(&local.join("Packages")).into_iter().flat_map(|p| [p.join("AC").join("Temp"), p.join("AC").join("INetCache")]))
                .age(24)
                .after("Store apps reload pictures and pages once. Their settings, data and sign-in are untouched.");
            let teams = local.join("Packages").join("MSTeams_8wekyb3d8bbwe").join("LocalCache").join("Microsoft").join("MSTeams").join("EBWebView").join("Default");
            b.add("teams_cache", "Microsoft Teams Cache", "Cached media and compiled scripts from the new Teams", "Applications", RiskLevel::Low)
                .paths([teams.join("Cache"), teams.join("Code Cache"), teams.join("GPUCache")])
                .after("Teams reloads pictures once. Chats, files and sign-in are untouched.");
            b.add("win_wer", "Your Error Reports", "Crash reports queued or archived for your account", "Diagnostics", RiskLevel::Low)
                .paths([local.join("Microsoft").join("Windows").join("WER")])
                .ext(&["wer", "xml", "dmp", "txt", "csv", "hdmp", "mdmp"])
                .age(48)
                .after("Old crash reports are gone. New crashes are still recorded.");

            // ---------------- Browsers (every profile) ----------------
            for (id, name, rel) in [
                ("chrome", "Google Chrome", &["Google", "Chrome", "User Data"][..]),
                ("edge", "Microsoft Edge", &["Microsoft", "Edge", "User Data"][..]),
                ("brave", "Brave", &["BraveSoftware", "Brave-Browser", "User Data"][..]),
                ("vivaldi", "Vivaldi", &["Vivaldi", "User Data"][..]),
                ("chromium", "Chromium", &["Chromium", "User Data"][..]),
            ] {
                let user_data = rel.iter().fold(local.clone(), |p, s| p.join(s));
                let mut targets = Vec::new();
                for profile in chromium_profiles(&user_data) {
                    for sub in ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache"] {
                        targets.push(profile.join(sub));
                    }
                }
                if !targets.is_empty() {
                    // Browser-wide shader caches and crash reports already sent.
                    for sub in ["GrShaderCache", "ShaderCache", "GraphiteDawnCache"] {
                        targets.push(user_data.join(sub));
                    }
                    targets.push(user_data.join("Crashpad").join("reports"));
                }
                if !targets.is_empty() {
                    b.add(&format!("{}_cache", id), &format!("{} Cache", name), "Cached images, scripts and compiled code from websites (all profiles)", "Browsers", RiskLevel::Low)
                        .paths(targets)
                        .after("Websites load a little slower once while the cache refills. Logins, passwords, history and cookies are never touched.");
                }
            }
            // Opera keeps its profile directly in the browser folder.
            for (id, name, rel) in [
                ("opera", "Opera", &["Opera Software", "Opera Stable"][..]),
                ("opera_gx", "Opera GX", &["Opera Software", "Opera GX Stable"][..]),
            ] {
                let dir = rel.iter().fold(local.clone(), |p, s| p.join(s));
                b.add(&format!("{}_cache", id), &format!("{} Cache", name), "Cached images, scripts and compiled code from websites", "Browsers", RiskLevel::Low)
                    .paths(["Cache", "Code Cache", "GPUCache", "ShaderCache", "GrShaderCache"].map(|s| dir.join(s)))
                    .after("Websites load a little slower once while the cache refills. Logins, passwords, history and cookies are never touched.");
            }
            let ff = local.join("Mozilla").join("Firefox").join("Profiles");
            let ff_targets: Vec<PathBuf> = list_dirs(&ff).into_iter().flat_map(|p| [p.join("cache2"), p.join("startupCache"), p.join("thumbnails")]).collect();
            if !ff_targets.is_empty() {
                b.add("firefox_cache", "Mozilla Firefox Cache", "Cached web content (all profiles)", "Browsers", RiskLevel::Low)
                    .paths(ff_targets)
                    .after("Websites load a little slower once. Logins, history and cookies are never touched.");
            }

            // ---------------- Gaming ----------------
            b.add("steam_cache", "Steam Web Cache", "Store and community page cache from the Steam client", "Gaming", RiskLevel::Low)
                .paths([local.join("Steam").join("htmlcache")])
                .after("Steam store pages reload once. Games and saves are untouched.");
            if let Some(steam) = steam_dir() {
                b.add("steam_client_junk", "Steam Logs and Crash Dumps", "Old Steam client logs, crash dumps and its download web cache", "Gaming", RiskLevel::Low)
                    .paths([steam.join("logs"), steam.join("dumps"), steam.join("appcache").join("httpcache")])
                    .age(72)
                    .after("Nothing you'll notice. Games, saves and downloads are untouched.");
            }
            b.add("launcher_caches", "Game Launcher Caches", "Web caches from Battle.net, GOG Galaxy and the Ubisoft launcher", "Gaming", RiskLevel::Low)
                .paths([
                    local.join("Battle.net").join("Cache"),
                    local.join("Battle.net").join("BrowserCaches"),
                    program_data.join("GOG.com").join("Galaxy").join("webcache"),
                    local.join("Ubisoft Game Launcher").join("cache"),
                ])
                .age(24)
                .after("Launcher pages reload once. Games and saves are untouched.");
            b.add("epic_cache", "Epic Games Launcher Cache", "Launcher web cache and thumbnails", "Gaming", RiskLevel::Low)
                .paths([local.join("EpicGamesLauncher").join("Saved").join("webcache"), local.join("EpicGamesLauncher").join("Saved").join("webcache_4147")])
                .after("Launcher pages reload once. Games are untouched.");
            let mut shader_paths = vec![
                local.join("D3DSCache"),
                local.join("NVIDIA").join("DXCache"),
                local.join("NVIDIA").join("GLCache"),
                local.join("AMD").join("DxCache"),
                local.join("AMD").join("DxcCache"),
                local.join("AMD").join("VkCache"),
            ];
            if let Some(ll) = &local_low {
                shader_paths.push(ll.join("NVIDIA").join("PerDriverVersion").join("DXCache"));
                shader_paths.push(ll.join("Intel").join("ShaderCache"));
            }
            b.add("gpu_shader_cache", "GPU Shader Caches", "Compiled shaders for DirectX, Vulkan and OpenGL (NVIDIA, AMD, Intel)", "Gaming", RiskLevel::Medium)
                .paths(shader_paths)
                .age(72)
                .off()
                .after("Games recompile shaders on next launch, which can stutter for a few minutes. Useful after a driver update or when a game shows graphics glitches.");

        }

        if let Some(roaming) = &roaming {
            for (id, name, dir) in [
                ("discord_cache", "Discord Cache", "discord"),
                ("slack_cache", "Slack Cache", "Slack"),
                ("teams_classic_cache", "Teams (classic) Cache", "Microsoft\\Teams"),
                ("vscode_cache", "VS Code Cache", "Code"),
                ("discord_ptb_cache", "Discord PTB Cache", "discordptb"),
                ("discord_canary_cache", "Discord Canary Cache", "discordcanary"),
            ] {
                let base = dir.split('\\').fold(roaming.clone(), |p, s| p.join(s));
                b.add(id, name, "Cached media, compiled scripts and GPU data", "Applications", RiskLevel::Low)
                    .paths([base.join("Cache"), base.join("Code Cache"), base.join("GPUCache")])
                    .after("The app reloads images and pages once. Messages, settings and sign-in are untouched.");
            }
            let code = roaming.join("Code");
            b.add("vscode_leftovers", "VS Code Leftovers", "Compiled caches from older VS Code versions, extension installers and old logs", "Applications", RiskLevel::Low)
                .paths([code.join("CachedData"), code.join("CachedExtensionVSIXs"), code.join("logs")])
                .age(72)
                .after("Nothing. VS Code rebuilds what it needs; your extensions and settings are untouched.");
            b.add("zoom_logs", "Zoom Logs", "Old Zoom log files", "Applications", RiskLevel::Low)
                .paths([roaming.join("Zoom").join("logs")])
                .age(72)
                .after("Nothing. Meetings, recordings and settings are untouched.");
            b.add("firefox_crash_reports", "Firefox Crash Reports", "Crash reports Firefox already sent or will never send", "Browsers", RiskLevel::Low)
                .paths([roaming.join("Mozilla").join("Firefox").join("Crash Reports")])
                .ext(&["dmp", "extra"])
                .age(48)
                .after("Nothing you'll notice.");
            b.add("npm_cache", "npm Package Cache", "Downloaded package archives from the npm registry", "Developer", RiskLevel::Medium)
                .paths([roaming.join("npm-cache").join("_cacache")])
                .off()
                .after("The next npm install downloads packages again.");
        }

        if let Some(local) = &local {
            b.add("go_build_cache", "Go Build Cache", "Compiled Go packages", "Developer", RiskLevel::Medium)
                .paths([local.join("go-build")])
                .off()
                .after("The next go build compiles packages again.");
            if let Some(ll) = &local_low {
                b.add("java_cache", "Java Download Cache", "Applets and Web Start apps Java downloaded", "Applications", RiskLevel::Low)
                    .paths([ll.join("Sun").join("Java").join("Deployment").join("cache")])
                    .after("Java apps download their files again the next time they start.");
            }
            b.add("pip_cache", "Python pip Cache", "Downloaded wheels and HTTP cache", "Developer", RiskLevel::Medium)
                .paths([local.join("pip").join("cache")])
                .off()
                .after("The next pip install downloads packages again.");
            b.add("nuget_cache", "NuGet HTTP Cache", "Cached NuGet package metadata and downloads", "Developer", RiskLevel::Medium)
                .paths([local.join("NuGet").join("v3-cache")])
                .off()
                .after("The next restore downloads metadata again.");
            b.add("yarn_cache", "Yarn Cache", "Cached Yarn package archives", "Developer", RiskLevel::Medium)
                .paths([local.join("Yarn").join("Cache")])
                .off()
                .after("The next yarn install downloads packages again.");
        }
        if let Some(home) = &home {
            b.add("gradle_cache", "Gradle Build Cache", "Downloaded dependencies and build caches from Gradle (Android and Java projects)", "Developer", RiskLevel::Medium)
                .paths([home.join(".gradle").join("caches")])
                .off()
                .after("The next Gradle build downloads dependencies again.");
            b.add("cargo_cache", "Rust Cargo Registry Cache", "Downloaded .crate archives", "Developer", RiskLevel::Medium)
                .paths([home.join(".cargo").join("registry").join("cache")])
                .ext(&["crate"])
                .off()
                .after("The next cargo build downloads crates again.");
        }

        b.finish()
    }
}

/// The program whose cache a rule cleans, so unattended cleanup can skip a rule
/// while that program is open (it may be writing to the cache right then).
pub fn owner_processes(rule_id: &str) -> &'static [&'static str] {
    match rule_id {
        "chrome_cache" => &["chrome.exe"],
        "edge_cache" => &["msedge.exe"],
        "brave_cache" => &["brave.exe"],
        "vivaldi_cache" => &["vivaldi.exe"],
        "chromium_cache" => &["chrome.exe", "chromium.exe"],
        "opera_cache" | "opera_gx_cache" => &["opera.exe", "opera_gx.exe"],
        "firefox_cache" | "firefox_crash_reports" => &["firefox.exe"],
        "discord_cache" => &["discord.exe"],
        "discord_ptb_cache" => &["discordptb.exe"],
        "discord_canary_cache" => &["discordcanary.exe"],
        "slack_cache" => &["slack.exe"],
        "teams_classic_cache" => &["teams.exe"],
        "teams_cache" => &["ms-teams.exe"],
        "vscode_cache" | "vscode_leftovers" => &["code.exe"],
        "zoom_logs" => &["zoom.exe"],
        "steam_cache" | "steam_client_junk" => &["steam.exe", "steamwebhelper.exe"],
        "epic_cache" => &["epicgameslauncher.exe"],
        "launcher_caches" => &["battle.net.exe", "agent.exe", "galaxyclient.exe", "upc.exe", "ubisoftconnect.exe"],
        "java_cache" => &["java.exe", "javaw.exe", "javaws.exe"],
        _ => &[],
    }
}

/// Where Steam is installed, from Steam's own registry entry.
fn steam_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let k = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").ok()?;
        let p: String = k.get_value("SteamPath").ok()?;
        let p = PathBuf::from(p.replace('/', "\\"));
        // HKCU is yours to change, so the folder must look like a Steam install and be
        // allowed by the hard floor (never a drive root, Windows or a profile root).
        let named_steam = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase().contains("steam")).unwrap_or(false);
        (p.is_dir() && named_steam && crate::security::hard_floor(&p.join("logs").join("x.log")).is_ok()).then_some(p)
    }
    #[cfg(not(windows))]
    None
}

fn list_dirs(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p)
        .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).map(|e| e.path()).collect())
        .unwrap_or_default()
}

/// `Default` and `Profile N` folders inside a Chromium "User Data" directory.
fn chromium_profiles(user_data: &Path) -> Vec<PathBuf> {
    list_dirs(user_data)
        .into_iter()
        .filter(|p| {
            let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            n == "Default" || n.starts_with("Profile ")
        })
        .collect()
}

#[derive(Default)]
struct RuleBuilder {
    rules: Vec<CleanerRule>,
}

impl RuleBuilder {
    fn add(&mut self, id: &str, name: &str, description: &str, category: &str, risk: RiskLevel) -> &mut CleanerRule {
        self.rules.push(CleanerRule {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            category: category.into(),
            risk_level: risk,
            enabled_by_default: true,
            source: "builtin".into(),
            ..Default::default()
        });
        self.rules.last_mut().expect("just pushed")
    }

    /// Keeps only rules that have at least one existing target folder.
    fn finish(self) -> Vec<CleanerRule> {
        self.rules
            .into_iter()
            .filter_map(|mut r| {
                r.target_paths.retain(|p| p.is_dir());
                if r.target_paths.is_empty() {
                    None
                } else {
                    Some(r)
                }
            })
            .collect()
    }
}

impl CleanerRule {
    fn paths<I: IntoIterator<Item = PathBuf>>(&mut self, p: I) -> &mut Self {
        self.target_paths.extend(p);
        self
    }
    fn ext(&mut self, e: &[&str]) -> &mut Self {
        self.extensions = e.iter().map(|s| s.to_string()).collect();
        self
    }
    fn prefixes(&mut self, e: &[&str]) -> &mut Self {
        self.name_prefixes = e.iter().map(|s| s.to_string()).collect();
        self
    }
    fn age(&mut self, h: u64) -> &mut Self {
        self.min_age_hours = h;
        self
    }
    fn off(&mut self) -> &mut Self {
        self.enabled_by_default = false;
        self
    }
    fn admin(&mut self) -> &mut Self {
        self.requires_admin = true;
        self
    }
    fn after(&mut self, s: &str) -> &mut Self {
        self.after_effect = s.into();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(ext: &[&str], pre: &[&str]) -> CleanerRule {
        CleanerRule {
            id: "t".into(),
            name: "t".into(),
            extensions: ext.iter().map(|s| s.to_string()).collect(),
            name_prefixes: pre.iter().map(|s| s.to_string()).collect(),
            enabled_by_default: true,
            ..Default::default()
        }
    }

    #[test]
    fn extension_and_prefix_matching() {
        let r = rule(&["tar.gz", "whl"], &[]);
        assert!(r.matches_file_name("pkg-1.0.TAR.GZ"));
        assert!(r.matches_file_name("x.whl"));
        assert!(!r.matches_file_name("x.gz"));
        assert!(!r.matches_file_name("whl"));
        let t = rule(&["db"], &["thumbcache_"]);
        assert!(t.matches_file_name("thumbcache_1024.db"));
        assert!(!t.matches_file_name("iconcache_32.db"));
        assert!(rule(&[], &[]).matches_file_name("anything"));
    }

    #[test]
    fn exclude_specs_match_children_or_trees() {
        let f = ExcludeSpec { root: PathBuf::from("/a/b"), pattern: Some("keep.*".into()), whole_tree: false };
        assert!(f.matches(Path::new("/a/b/keep.db")));
        assert!(!f.matches(Path::new("/a/b/sub/keep.db")));
        assert!(!f.matches(Path::new("/a/b/other.db")));
        let t = ExcludeSpec { root: PathBuf::from("/a/b"), pattern: None, whole_tree: true };
        assert!(t.matches(Path::new("/a/b/x/y/z.tmp")));
        assert!(!t.matches(Path::new("/a/bc/z.tmp")));
    }

    #[test]
    fn default_rules_have_unique_ids_and_existing_targets() {
        let rules = CleanerRule::get_default_rules();
        let mut ids: Vec<_> = rules.iter().map(|r| r.id.clone()).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(n, ids.len());
        for r in &rules {
            assert!(!r.target_paths.is_empty());
            assert!(r.target_paths.iter().all(|p| p.is_dir()));
        }
    }
}
