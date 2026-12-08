//! Per-user Xbox Game Bar settings that affect frame rate. Every change is a
//! single HKCU DWORD, backed up first and put back exactly when Game Mode ends.
//! No machine-wide settings, services or policies are touched.

use serde::{Deserialize, Serialize};

/// One HKCU DWORD that Game Mode may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    pub key: &'static str,
    pub value: &'static str,
}

/// Windows Game Mode (Settings > Gaming > Game Mode). On by default in Windows;
/// some tweak tools switch it off. 1 = on.
pub const WINDOWS_GAME_MODE: Setting = Setting { key: "Software\\Microsoft\\GameBar", value: "AutoGameModeEnabled" };

/// Game Bar's "Record what happened" background capture, which keeps encoding
/// the last minutes of gameplay. 0 = paused.
pub const BACKGROUND_CAPTURE: Setting = Setting { key: "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", value: "HistoricalCaptureEnabled" };

/// The previous state, so it can be restored exactly. `previous: None` means the
/// value didn't exist and is deleted again on restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    pub key: String,
    pub value: String,
    pub previous: Option<u32>,
}

/// Reads the current value. Outer `None` = not available on this platform.
pub fn read(s: Setting) -> Option<Option<u32>> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        match hkcu.open_subkey(s.key) {
            Ok(k) => Some(k.get_value::<u32, _>(s.value).ok()),
            Err(_) => Some(None),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = s;
        None
    }
}

/// Sets the value to `to` if it differs, returning the backup to restore later.
/// Returns `None` when nothing needed to change or the write failed.
pub fn change(s: Setting, to: u32, default_when_missing: u32) -> Option<Backup> {
    let previous = read(s)?;
    if previous.unwrap_or(default_when_missing) == to {
        return None;
    }
    if write(s.key, s.value, Some(to)) {
        Some(Backup { key: s.key.into(), value: s.value.into(), previous })
    } else {
        None
    }
}

/// Puts a value back as it was.
pub fn restore(b: &Backup) -> bool {
    // Only the two keys above can ever be restored, whatever a journal file says.
    let known = [WINDOWS_GAME_MODE, BACKGROUND_CAPTURE].iter().any(|s| s.key == b.key && s.value == b.value);
    known && write(&b.key, &b.value, b.previous)
}

fn write(key: &str, value: &str, v: Option<u32>) -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        match v {
            Some(v) => hkcu.create_subkey(key).map(|(k, _)| k.set_value(value, &v).is_ok()).unwrap_or(false),
            None => hkcu.open_subkey_with_flags(key, KEY_SET_VALUE).map(|k| k.delete_value(value).is_ok()).unwrap_or(true),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (key, value, v);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_refuses_unknown_keys() {
        let b = Backup { key: "Software\\Policies\\Anything".into(), value: "X".into(), previous: Some(1) };
        assert!(!restore(&b));
    }
}
