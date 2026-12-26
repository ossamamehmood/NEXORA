//! One-click Windows speed tweaks. Each is a built-in Windows setting, applied
//! for your account only (except hibernation), with its previous value saved so
//! "Undo" puts it back exactly. Nothing here touches services, Defender, Windows
//! Update, drivers or system policies.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::fsutil::{atomic_write, read_json_with_backup};

/// A per-user registry DWORD a tweak sets.
#[derive(Debug, Clone, Copy)]
pub struct Value {
    pub key: &'static str,
    pub name: &'static str,
    pub on: u32,
    /// What Windows behaves like when the value doesn't exist.
    pub default: u32,
}

pub struct Tweak {
    pub id: &'static str,
    pub category: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub effect: &'static str,
    pub values: &'static [Value],
    pub admin: bool,
}

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "visual_effects",
        category: "Speed",
        title: "Visual effects for best performance",
        body: "Turns off window animations, fades and shadows that cost a slow PC the most. Text stays smooth.",
        effect: "Takes full effect after you sign out and back in.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects", name: "VisualFXSetting", on: 2, default: 0 },
            Value { key: "Control Panel\\Desktop\\WindowMetrics", name: "MinAnimate", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "TaskbarAnimations", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "transparency",
        category: "Speed",
        title: "Transparency effects off",
        body: "The see-through Start menu and taskbar use the graphics chip all the time. Solid colours are lighter.",
        effect: "Right away.",
        values: &[Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", name: "EnableTransparency", on: 0, default: 1 }],
        admin: false,
    },
    Tweak {
        id: "background_apps",
        category: "Speed",
        title: "Stop Store apps running in the background",
        body: "Store apps like Weather, News or Photos stop working in the background when you're not using them. Notifications from apps you open still work.",
        effect: "Right away.",
        values: &[Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications", name: "GlobalUserDisabled", on: 1, default: 0 }],
        admin: false,
    },
    Tweak {
        id: "game_dvr",
        category: "Gaming",
        title: "Background game recording off",
        body: "Xbox Game Bar's always-on recording quietly costs FPS. You can still record clips with OBS or turn this back on.",
        effect: "Next time a game starts.",
        values: &[
            Value { key: "System\\GameConfigStore", name: "GameDVR_Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", name: "AppCaptureEnabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "storage_sense",
        category: "Disk",
        title: "Storage Sense on",
        body: "Windows' own cleaner empties temp files automatically when space runs low, so the disk doesn't fill up between scans.",
        effect: "Right away.",
        values: &[Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\StorageSense\\Parameters\\StoragePolicy", name: "01", on: 1, default: 0 }],
        admin: false,
    },
    Tweak {
        id: "advertising_id",
        category: "Privacy",
        title: "Advertising ID off",
        body: "Apps can no longer use your personal advertising ID to follow you across apps. Apps keep working; ads just aren't tailored to you.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", name: "Enabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "tailored_experiences",
        category: "Privacy",
        title: "No tailored tips from your diagnostic data",
        body: "Stops Windows using your diagnostic data to pick personalised tips, ads and recommendations.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Privacy", name: "TailoredExperiencesWithDiagnosticDataEnabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "bing_search",
        category: "Privacy",
        title: "Keep web results out of Start search",
        body: "Start search looks only at your PC and apps. Typing there no longer sends what you type to Bing.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Search", name: "BingSearchEnabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "start_suggestions",
        category: "Ads and suggestions",
        title: "Stop Windows suggestions and silent app installs",
        body: "Turns off suggested apps, promoted tiles, tips popups and the silent installs of sponsored apps. Apps you already have are not touched.",
        effect: "Right away; some changes show after you sign in again.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SystemPaneSuggestionsEnabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SoftLandingEnabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-338388Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-338389Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-353694Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-353696Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-310093Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "PreInstalledAppsEnabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "OemPreInstalledAppsEnabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SilentInstalledAppsEnabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "lock_screen_ads",
        category: "Ads and suggestions",
        title: "Lock screen without ads and tips",
        body: "The lock screen stops showing fun facts, tips and promotions next to the picture.",
        effect: "Next time you lock your PC.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "RotatingLockScreenOverlayEnabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-338387Enabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "start_recommendations",
        category: "Ads and suggestions",
        title: "Start menu without recommendations",
        body: "Hides the Recommended and account promotion rows in the Windows 11 Start menu. Your pinned apps stay.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "Start_IrisRecommendations", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "Start_AccountNotifications", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "setup_nag",
        category: "Ads and suggestions",
        title: "No finish-setting-up-your-device nags",
        body: "Stops the full-screen and notification reminders asking you to finish Windows setup.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement", name: "ScoobeSystemSettingEnabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "copilot_button",
        category: "Ads and suggestions",
        title: "Hide the Copilot button",
        body: "Removes the Copilot button from the taskbar. You can still open Copilot from the Start menu if you want it.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "ShowCopilotButton", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "file_extensions",
        category: "Explorer",
        title: "Always show file extensions",
        body: "Shows .pdf, .exe and .docx at the end of file names, so a program disguised as \"invoice.pdf.exe\" is easy to spot.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "HideFileExt", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "task_view_button",
        category: "Explorer",
        title: "Hide the Task View button",
        body: "Takes the Task View button off the taskbar. Win+Tab still works.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "ShowTaskViewButton", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "startup_delay",
        category: "Speed",
        title: "Start your startup apps sooner",
        body: "Windows waits about 10 seconds after sign-in before it starts your startup apps. This removes that wait, so the desktop is ready sooner.",
        effect: "Next time you sign in.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize", name: "StartupDelayInMSec", on: 0, default: 10000 },
        ],
        admin: false,
    },
    Tweak {
        id: "game_bar_popups",
        category: "Gaming",
        title: "Game Bar tips and controller shortcut off",
        body: "Stops the Xbox Game Bar startup tips and stops the controller's Xbox button opening Game Bar over your game.",
        effect: "Next time a game starts.",
        values: &[
            Value { key: "Software\\Microsoft\\GameBar", name: "ShowStartupPanel", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\GameBar", name: "UseNexusForGameBarEnabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "widgets_button",
        category: "Ads and suggestions",
        title: "Hide the Widgets and news button",
        body: "Takes the Widgets button (weather and news feed) off the taskbar. You can still open Widgets with Win+W.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "TaskbarDa", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "chat_button",
        category: "Ads and suggestions",
        title: "Hide the Chat button",
        body: "Removes the Chat (Teams) button from the taskbar. Teams itself is not touched.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "TaskbarMn", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "settings_suggestions",
        category: "Ads and suggestions",
        title: "No suggestions in the Settings app",
        body: "Stops the Settings app showing suggested content, tips and promotions in its pages.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-338393Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-353694Enabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", name: "SubscribedContent-353698Enabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "explorer_promos",
        category: "Ads and suggestions",
        title: "No promotions in File Explorer",
        body: "Stops File Explorer showing sync provider notices and upsell banners above your files.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "ShowSyncProviderNotifications", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "search_highlights",
        category: "Privacy",
        title: "Plain Start search, no highlights",
        body: "Removes the daily search highlights picture and keeps Start search from querying your work or Microsoft account in the cloud.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\SearchSettings", name: "IsDynamicSearchBoxEnabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\SearchSettings", name: "IsAADCloudSearchEnabled", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\SearchSettings", name: "IsMSACloudSearchEnabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "typing_data",
        category: "Privacy",
        title: "Stop collecting typing and handwriting data",
        body: "Windows stops gathering what you type and write to build its word suggestions. Autocorrect keeps working.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\InputPersonalization", name: "RestrictImplicitTextCollection", on: 1, default: 0 },
            Value { key: "Software\\Microsoft\\InputPersonalization", name: "RestrictImplicitInkCollection", on: 1, default: 0 },
            Value { key: "Software\\Microsoft\\Input\\TIPC", name: "Enabled", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "feedback_prompts",
        category: "Privacy",
        title: "No feedback pop-ups",
        body: "Windows stops asking you to rate things and give feedback.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Siuf\\Rules", name: "NumberOfSIUFInPeriod", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "start_tracking",
        category: "Privacy",
        title: "Do not track apps and files for Start",
        body: "Start stops remembering which apps you launch and which files you open to build its Most used and Recent lists. Pinned apps stay.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "Start_TrackProgs", on: 0, default: 1 },
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "Start_TrackDocs", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "explorer_this_pc",
        category: "Explorer",
        title: "Open File Explorer on This PC",
        body: "New Explorer windows open on This PC (your drives) instead of Home with recent and pinned files.",
        effect: "Next time you open Explorer.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "LaunchTo", on: 1, default: 2 },
        ],
        admin: false,
    },
    Tweak {
        id: "snap_flyout",
        category: "Explorer",
        title: "No snap layout pop-up on the maximize button",
        body: "Stops the layout picker appearing when you hover the maximize button. Win+Z and dragging to the screen edge still snap windows.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "EnableSnapAssistFlyout", on: 0, default: 1 },
        ],
        admin: false,
    },
    Tweak {
        id: "aero_shake",
        category: "Explorer",
        title: "Turn off shake to minimize",
        body: "Shaking a window by its title bar no longer minimizes all your other windows, a common accident with a mouse or touchpad.",
        effect: "Right away.",
        values: &[
            Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", name: "DisallowShaking", on: 1, default: 0 },
        ],
        admin: false,
    },
    Tweak {
        id: "hibernation",
        category: "Disk",
        title: "Hibernation off",
        body: "Deletes hiberfil.sys, often 3 to 13 GB. Sleep keeps working, but Hibernate and Fast Startup stop until you undo this.",
        effect: "Right away. Needs administrator rights.",
        values: &[],
        admin: true,
    },
    Tweak {
        id: "telemetry_tasks",
        category: "Privacy",
        title: "Pause Windows data-collection tasks",
        body: "Turns off six scheduled tasks that gather usage and compatibility data (the Customer Experience Improvement Program and feedback tasks). Windows Update, Defender and your apps are not touched, and Undo turns them back on.",
        effect: "Right away. Needs administrator rights.",
        values: &[],
        admin: true,
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TweakStatus {
    pub id: String,
    pub category: String,
    pub title: String,
    pub body: String,
    pub effect: String,
    pub admin: bool,
    pub applied: bool,
    /// Applied by NEXORA (so Undo is available).
    pub undoable: bool,
    /// For hibernation: the size of hiberfil.sys.
    pub frees_bytes: Option<u64>,
}

/// Saved previous values: tweak id -> list of (key, name, previous).
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Store {
    saved: std::collections::BTreeMap<String, Vec<(String, String, Option<u32>)>>,
}

fn store_path() -> PathBuf {
    crate::data_dir().join("tweaks.json")
}

fn load() -> Store {
    read_json_with_backup(&store_path()).unwrap_or_default()
}

fn save(s: &Store) -> Result<(), String> {
    let _ = std::fs::create_dir_all(crate::data_dir());
    atomic_write(&store_path(), &serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn read(key: &str, name: &str) -> Option<u32> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(key).ok()?.get_value::<u32, _>(name).ok()
    }
    #[cfg(not(windows))]
    {
        let _ = (key, name);
        None
    }
}

fn write(key: &str, name: &str, v: Option<u32>) -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        match v {
            Some(v) => hkcu.create_subkey(key).map(|(k, _)| k.set_value(name, &v).is_ok()).unwrap_or(false),
            None => match hkcu.open_subkey_with_flags(key, KEY_SET_VALUE) {
                Ok(k) => k.delete_value(name).is_ok() || read(key, name).is_none(),
                Err(_) => true,
            },
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (key, name, v);
        false
    }
}

fn hiberfil() -> PathBuf {
    PathBuf::from(format!("{}\\hiberfil.sys", crate::platform::system_drive()))
}

fn hibernation_on() -> bool {
    hiberfil().exists()
}

fn powercfg_hibernate(on: bool) -> Result<(), String> {
    if !crate::platform::elevation::is_elevated() {
        return Err("This one needs administrator rights.".into());
    }
    let out = crate::platform::hidden_command(&crate::platform::system_tool("powercfg.exe"))
        .args(["/hibernate", if on { "on" } else { "off" }])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("Windows didn't change the hibernation setting.".into())
    }
}

/// Scheduled tasks that only collect usage data. Paused, never deleted, so Undo can turn them back on.
const TELEMETRY_TASKS: &[&str] = &[
    "\\Microsoft\\Windows\\Customer Experience Improvement Program\\Consolidator",
    "\\Microsoft\\Windows\\Customer Experience Improvement Program\\UsbCeip",
    "\\Microsoft\\Windows\\Customer Experience Improvement Program\\KernelCeipTask",
    "\\Microsoft\\Windows\\Application Experience\\ProgramDataUpdater",
    "\\Microsoft\\Windows\\Feedback\\Siuf\\DmClient",
    "\\Microsoft\\Windows\\Feedback\\Siuf\\DmClientOnScenarioDownload",
];

/// Some(true) = enabled, Some(false) = disabled, None = this PC doesn't have the task.
fn task_enabled(task: &str) -> Option<bool> {
    if !cfg!(windows) {
        return None;
    }
    let out = crate::platform::hidden_command(&crate::platform::system_tool("schtasks.exe")).args(["/Query", "/TN", task, "/XML"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let xml = String::from_utf8_lossy(&out.stdout).replace('\0', "");
    Some(!xml.contains("<Enabled>false</Enabled>"))
}

fn set_task(task: &str, on: bool) -> bool {
    crate::platform::hidden_command(&crate::platform::system_tool("schtasks.exe"))
        .args(["/Change", "/TN", task, if on { "/ENABLE" } else { "/DISABLE" }])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn telemetry_paused() -> bool {
    let states: Vec<bool> = TELEMETRY_TASKS.iter().filter_map(|t| task_enabled(t)).collect();
    !states.is_empty() && states.iter().all(|e| !e)
}

fn pause_telemetry(st: &mut Store) -> Result<(), String> {
    if !crate::platform::elevation::is_elevated() {
        return Err("This one needs administrator rights.".into());
    }
    let mut was_on: Vec<(String, String, Option<u32>)> = vec![];
    for t in TELEMETRY_TASKS {
        if task_enabled(t) == Some(true) {
            if set_task(t, false) {
                was_on.push(((*t).to_string(), String::new(), Some(1)));
            } else {
                for (k, _, _) in &was_on {
                    set_task(k, true);
                }
                return Err("Windows didn't let a task be paused, so nothing was changed.".into());
            }
        }
    }
    st.saved.entry("telemetry_tasks".into()).or_insert(was_on);
    Ok(())
}

fn resume_telemetry(st: &mut Store) -> Result<(), String> {
    if !crate::platform::elevation::is_elevated() {
        return Err("This one needs administrator rights.".into());
    }
    for (k, _, _) in st.saved.remove("telemetry_tasks").unwrap_or_default() {
        if TELEMETRY_TASKS.contains(&k.as_str()) {
            set_task(&k, true);
        }
    }
    Ok(())
}

fn is_applied(t: &Tweak) -> bool {
    if t.id == "telemetry_tasks" {
        return telemetry_paused();
    }
    if t.id == "hibernation" {
        return cfg!(windows) && !hibernation_on();
    }
    t.values.iter().all(|v| read(v.key, v.name).unwrap_or(v.default) == v.on)
}

pub fn list() -> Vec<TweakStatus> {
    let st = load();
    TWEAKS
        .iter()
        .map(|t| TweakStatus {
            id: t.id.into(),
            category: t.category.into(),
            title: t.title.into(),
            body: t.body.into(),
            effect: t.effect.into(),
            admin: t.admin,
            applied: is_applied(t),
            undoable: st.saved.contains_key(t.id),
            frees_bytes: if t.id == "hibernation" { std::fs::metadata(hiberfil()).ok().map(|m| m.len()) } else { None },
        })
        .collect()
}

fn find(id: &str) -> Result<&'static Tweak, String> {
    TWEAKS.iter().find(|t| t.id == id).ok_or_else(|| "Unknown tweak.".to_string())
}

pub fn apply(id: &str) -> Result<(), String> {
    let t = find(id)?;
    if !cfg!(windows) {
        return Err("Only available on Windows.".into());
    }
    let mut st = load();
    if t.id == "telemetry_tasks" {
        pause_telemetry(&mut st)?;
        return save(&st);
    }
    if t.id == "hibernation" {
        powercfg_hibernate(false)?;
        st.saved.insert(t.id.into(), vec![]);
        return save(&st);
    }
    // Save what was there first (only once: re-applying keeps the original).
    let prev: Vec<(String, String, Option<u32>)> = t.values.iter().map(|v| (v.key.to_string(), v.name.to_string(), read(v.key, v.name))).collect();
    st.saved.entry(t.id.into()).or_insert(prev);
    save(&st)?;
    for v in t.values {
        if !write(v.key, v.name, Some(v.on)) {
            let _ = undo(id);
            return Err("Windows didn't accept the change, so it was put back.".into());
        }
    }
    notify_settings_changed();
    Ok(())
}

pub fn undo(id: &str) -> Result<(), String> {
    let t = find(id)?;
    let mut st = load();
    if t.id == "telemetry_tasks" {
        resume_telemetry(&mut st)?;
        return save(&st);
    }
    if t.id == "hibernation" {
        powercfg_hibernate(true)?;
        st.saved.remove(t.id);
        return save(&st);
    }
    let saved = st.saved.remove(t.id).unwrap_or_default();
    for v in t.values {
        // Restore exactly what was there; if nothing was saved, go back to Windows' default.
        let prev = saved.iter().find(|(k, n, _)| k == v.key && n == v.name).map(|x| x.2).unwrap_or(None);
        let target = if saved.is_empty() { Some(v.default) } else { prev };
        write(v.key, v.name, target);
    }
    save(&st)?;
    notify_settings_changed();
    Ok(())
}

/// Your applied tweaks as a small text you can keep and re-apply after a fresh install.
pub fn export_setup() -> String {
    let ids: Vec<&str> = TWEAKS.iter().filter(|t| is_applied(t)).map(|t| t.id).collect();
    serde_json::json!({ "nexora_setup": 1, "tweaks": ids }).to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportSummary {
    pub applied: usize,
    pub already: usize,
    /// Needs administrator rights, or not a tweak this version knows.
    pub skipped: usize,
}

/// Applies the tweaks in a saved setup. Only ids built into this version are ever applied;
/// anything else in the text is ignored.
pub fn import_setup(text: &str, elevated: bool) -> Result<ImportSummary, String> {
    if text.len() > 64 * 1024 {
        return Err("That text is too long to be a NEXORA setup.".into());
    }
    let v: serde_json::Value = serde_json::from_str(text.trim()).map_err(|_| "That doesn't look like a NEXORA setup.".to_string())?;
    if v.get("nexora_setup").and_then(|x| x.as_u64()) != Some(1) {
        return Err("That doesn't look like a NEXORA setup.".into());
    }
    let ids = v.get("tweaks").and_then(|x| x.as_array()).ok_or("That setup has no tweaks in it.")?;
    let mut sum = ImportSummary::default();
    for id in ids.iter().filter_map(|x| x.as_str()).take(200) {
        let Some(t) = TWEAKS.iter().find(|t| t.id == id) else {
            sum.skipped += 1;
            continue;
        };
        if is_applied(t) {
            sum.already += 1;
        } else if (t.admin && !elevated) || apply(id).is_err() {
            sum.skipped += 1;
        } else {
            sum.applied += 1;
        }
    }
    Ok(sum)
}

/// Tells Explorer that settings changed so most tweaks apply without signing out.
fn notify_settings_changed() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SendMessageTimeoutW(hwnd: isize, msg: u32, wparam: usize, lparam: *const u16, flags: u32, timeout: u32, result: *mut usize) -> isize;
        }
        const HWND_BROADCAST: isize = 0xffff;
        const WM_SETTINGCHANGE: u32 = 0x001A;
        const SMTO_ABORTIFHUNG: u32 = 0x0002;
        let area: Vec<u16> = "ImmersiveColorSet".encode_utf16().chain(std::iter::once(0)).collect();
        let mut r = 0usize;
        // SAFETY: broadcast with a short timeout and a valid, null-terminated string.
        unsafe {
            SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, area.as_ptr(), SMTO_ABORTIFHUNG, 500, &mut r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tweaks_are_per_user_and_known() {
        for t in TWEAKS {
            for v in t.values {
                assert!(!v.key.to_ascii_lowercase().starts_with("system\\currentcontrolset"), "{} must stay per user", t.id);
                assert!(!v.key.to_ascii_lowercase().contains("policies"), "{} must not set policies", t.id);
            }
        }
        let mut ids: Vec<_> = TWEAKS.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), TWEAKS.len(), "tweak ids must be unique");
        for t in TWEAKS {
            assert!(!t.category.is_empty() && !t.title.is_empty() && !t.body.contains("  "));
            assert!(t.admin || !t.values.is_empty(), "{} has nothing to set", t.id);
            for v in t.values {
                assert!(v.key.starts_with("Software\\") || v.key.starts_with("System\\GameConfigStore") || v.key.starts_with("Control Panel\\"), "{}", v.key);
            }
        }
        assert!(find("delete_system32").is_err());
        assert!(apply("nope").is_err());
        assert_eq!(list().len(), TWEAKS.len());
    }

    #[test]
    fn import_rejects_junk_and_ignores_unknown_ids() {
        assert!(import_setup("not json", true).is_err());
        assert!(import_setup("{\"tweaks\":[\"transparency\"]}", true).is_err());
        assert!(import_setup(&"x".repeat(70_000), true).is_err());
        let sum = import_setup("{\"nexora_setup\":1,\"tweaks\":[\"disable_defender\",\"..\\\\x\",5]}", true).unwrap();
        assert_eq!(sum, ImportSummary { applied: 0, already: 0, skipped: 2 });
        let exported: serde_json::Value = serde_json::from_str(&export_setup()).unwrap();
        assert_eq!(exported["nexora_setup"], 1);
    }
}
