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
    pub title: &'static str,
    pub body: &'static str,
    pub effect: &'static str,
    pub values: &'static [Value],
    pub admin: bool,
}

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "visual_effects",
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
        title: "Transparency effects off",
        body: "The see-through Start menu and taskbar use the graphics chip all the time. Solid colours are lighter.",
        effect: "Right away.",
        values: &[Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", name: "EnableTransparency", on: 0, default: 1 }],
        admin: false,
    },
    Tweak {
        id: "background_apps",
        title: "Stop Store apps running in the background",
        body: "Store apps like Weather, News or Photos stop working in the background when you're not using them. Notifications from apps you open still work.",
        effect: "Right away.",
        values: &[Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications", name: "GlobalUserDisabled", on: 1, default: 0 }],
        admin: false,
    },
    Tweak {
        id: "game_dvr",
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
        title: "Storage Sense on",
        body: "Windows' own cleaner empties temp files automatically when space runs low, so the disk doesn't fill up between scans.",
        effect: "Right away.",
        values: &[Value { key: "Software\\Microsoft\\Windows\\CurrentVersion\\StorageSense\\Parameters\\StoragePolicy", name: "01", on: 1, default: 0 }],
        admin: false,
    },
    Tweak {
        id: "hibernation",
        title: "Hibernation off",
        body: "Deletes hiberfil.sys, often 3 to 13 GB. Sleep keeps working, but Hibernate and Fast Startup stop until you undo this.",
        effect: "Right away. Needs administrator rights.",
        values: &[],
        admin: true,
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TweakStatus {
    pub id: String,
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
    PathBuf::from(format!("{}\\hiberfil.sys", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())))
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

fn is_applied(t: &Tweak) -> bool {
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
        assert!(find("delete_system32").is_err());
        assert!(apply("nope").is_err());
        assert_eq!(list().len(), TWEAKS.len());
    }
}
