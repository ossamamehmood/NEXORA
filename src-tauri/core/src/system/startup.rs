//! Startup apps. Turning an app off uses the same `StartupApproved` switch as
//! Task Manager, so the app's own entry is never deleted and can be turned
//! back on from NEXORA, Task Manager or Windows Settings.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
    pub is_protected: bool,
    pub requires_admin: bool,
}

pub struct StartupManager;

#[cfg(windows)]
struct Source {
    prefix: &'static str,
    location: &'static str,
    hklm: bool,
    run_key: &'static str,
    approved: &'static str,
}

#[cfg(windows)]
const SOURCES: &[Source] = &[
    Source { prefix: "hkcu", location: "Your account (Run)", hklm: false, run_key: "Software\\Microsoft\\Windows\\CurrentVersion\\Run", approved: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run" },
    Source { prefix: "hklm", location: "All users (Run)", hklm: true, run_key: "Software\\Microsoft\\Windows\\CurrentVersion\\Run", approved: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run" },
    Source { prefix: "hklm32", location: "All users (32-bit Run)", hklm: true, run_key: "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run", approved: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run32" },
];

#[cfg(windows)]
const FOLDER_APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder";

/// StartupApproved data: first byte 0x02/0x06 = on, 0x03/0x07 = off.
pub fn approved_bytes_enabled(bytes: &[u8]) -> bool {
    bytes.first().map(|b| b & 0x01 == 0).unwrap_or(true)
}

impl StartupManager {
    pub fn get_startup_entries() -> Vec<StartupEntry> {
        #[allow(unused_mut)]
        let mut entries: Vec<StartupEntry> = Vec::new();
        #[cfg(windows)]
        {
            use winreg::enums::*;
            use winreg::RegKey;
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
            for src in SOURCES {
                let root = if src.hklm { &hklm } else { &hkcu };
                let Ok(run) = root.open_subkey(src.run_key) else { continue };
                let approved = root.open_subkey(src.approved).ok();
                for (name, value) in run.enum_values().filter_map(|x| x.ok()) {
                    let enabled = approved.as_ref().and_then(|k| k.get_raw_value(&name).ok()).map(|v| approved_bytes_enabled(&v.bytes)).unwrap_or(true);
                    let command = value.to_string();
                    entries.push(StartupEntry {
                        id: format!("{}_{}", src.prefix, name),
                        is_protected: Self::is_protected_app(&name, &command),
                        name,
                        command,
                        location: src.location.into(),
                        enabled,
                        requires_admin: src.hklm,
                    });
                }
            }
            if let Some(dir) = Self::startup_folder() {
                let approved = hkcu.open_subkey(FOLDER_APPROVED).ok();
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let p = e.path();
                        let file = e.file_name().to_string_lossy().to_string();
                        if !p.is_file() || file.eq_ignore_ascii_case("desktop.ini") {
                            continue;
                        }
                        let enabled = approved.as_ref().and_then(|k| k.get_raw_value(&file).ok()).map(|v| approved_bytes_enabled(&v.bytes)).unwrap_or(true);
                        entries.push(StartupEntry {
                            id: format!("folder_{}", file),
                            name: p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(file.clone()),
                            command: p.to_string_lossy().to_string(),
                            location: "Startup folder".into(),
                            enabled,
                            is_protected: false,
                            requires_admin: false,
                        });
                    }
                }
            }
        }
        entries.sort_by_key(|e| e.name.to_lowercase());
        entries
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn startup_folder() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|d| d.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("Startup"))
    }

    /// Turns a startup entry on or off without deleting it.
    pub fn toggle_entry(entry_id: &str, enable: bool) -> Result<(), String> {
        let entry = Self::get_startup_entries()
            .into_iter()
            .find(|e| e.id == entry_id)
            .ok_or_else(|| "That startup item no longer exists. Refresh the list.".to_string())?;
        if entry.is_protected && !enable {
            return Err(format!("{} is a driver or security component and stays on.", entry.name));
        }
        #[cfg(windows)]
        {
            use winreg::enums::*;
            use winreg::RegKey;
            let data = winreg::RegValue { vtype: REG_BINARY, bytes: { let mut b = vec![0u8; 12]; b[0] = if enable { 0x02 } else { 0x03 }; b } };
            let (root, key, value_name) = if let Some(file) = entry_id.strip_prefix("folder_") {
                (RegKey::predef(HKEY_CURRENT_USER), FOLDER_APPROVED, file.to_string())
            } else {
                let (prefix, name) = entry_id.split_once('_').ok_or("Unknown startup item")?;
                let src = SOURCES.iter().find(|s| s.prefix == prefix).ok_or("Unknown startup item")?;
                (RegKey::predef(if src.hklm { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }), src.approved, name.to_string())
            };
            let (k, _) = root.create_subkey(key).map_err(|_| admin_msg(&entry))?;
            k.set_raw_value(&value_name, &data).map_err(|_| admin_msg(&entry))?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = enable;
            Err("Only available on Windows".into())
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn is_protected_app(name: &str, command: &str) -> bool {
        let c = format!("{} {}", name, command).to_lowercase();
        ["windows defender", "securityhealth", "realtek", "nvidia", "amd", "igfx", "intel", "audio", "synaptics", "elan", "onedrive setup"]
            .iter()
            .any(|k| c.contains(k))
    }
}

#[cfg(windows)]
fn admin_msg(e: &StartupEntry) -> String {
    if e.requires_admin {
        format!("{} starts for all users, so changing it needs NEXORA to run as administrator.", e.name)
    } else {
        format!("Windows didn't allow changing {}", e.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approved_flag_decoding() {
        assert!(approved_bytes_enabled(&[0x02, 0, 0]));
        assert!(approved_bytes_enabled(&[0x06]));
        assert!(!approved_bytes_enabled(&[0x03, 1, 2]));
        assert!(!approved_bytes_enabled(&[0x07]));
        assert!(approved_bytes_enabled(&[]));
    }

    #[test]
    fn unknown_entries_are_rejected() {
        assert!(StartupManager::toggle_entry("hkcu_DoesNotExist_12345", false).is_err());
    }
}
