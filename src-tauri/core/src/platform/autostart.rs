//! "Start with Windows": one value under HKCU\...\Run that opens NEXORA in the
//! tray at sign-in. Per user, no administrator rights, removed when turned off.

#[cfg(windows)]
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub const VALUE: &str = "NEXORA";

pub fn command_line(exe: &str) -> String {
    format!("\"{}\" --tray", exe)
}

pub fn set(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            key.set_value(VALUE, &command_line(&exe.to_string_lossy())).map_err(|e| e.to_string())
        } else {
            match key.delete_value(VALUE) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn starts_in_tray() {
        assert_eq!(super::command_line("C:\\A B\\nexora.exe"), "\"C:\\A B\\nexora.exe\" --tray");
    }
}
