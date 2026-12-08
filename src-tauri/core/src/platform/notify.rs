//! Toast notification on/off switch (per user, reversible).

#[cfg(windows)]
const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\PushNotifications";
#[cfg(windows)]
const VALUE: &str = "ToastEnabled";

/// Previous state so it can be put back exactly: `None` = value did not exist.
pub type ToastBackup = Option<u32>;

pub fn read_toasts() -> Option<ToastBackup> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey(KEY) {
            Ok(k) => k,
            Err(_) => return Some(None),
        };
        Some(key.get_value::<u32, _>(VALUE).ok())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn set_toasts(enabled: bool) -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        match hkcu.create_subkey(KEY) {
            Ok((k, _)) => k.set_value(VALUE, &(enabled as u32)).is_ok(),
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        false
    }
}

pub fn restore_toasts(backup: ToastBackup) -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        match backup {
            Some(v) => hkcu.create_subkey(KEY).map(|(k, _)| k.set_value(VALUE, &v).is_ok()).unwrap_or(false),
            None => hkcu
                .open_subkey_with_flags(KEY, KEY_SET_VALUE)
                .map(|k| k.delete_value(VALUE).is_ok())
                .unwrap_or(true),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = backup;
        false
    }
}
