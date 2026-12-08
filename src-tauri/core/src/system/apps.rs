//! Installed apps (read from the same registry keys Windows Settings uses)
//! and launching an app's own official uninstaller.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    /// Stable id: `<hive>|<view>|<registry key name>`.
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub install_date: String,
    pub estimated_size_bytes: u64,
    pub uninstall_string: Option<String>,
    pub can_uninstall: bool,
}

pub struct ApplicationManager;

#[cfg(windows)]
const ROOTS: &[(&str, &str)] = &[
    ("HKLM", "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ("HKLM32", "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
];

/// Splits an UninstallString into (program, arguments). Returns None for
/// anything that is not a plain local .exe or an MSI product code.
pub fn parse_uninstall_command(raw: &str) -> Option<(String, String)> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("msiexec") || lower.contains("\\msiexec.exe") {
        let start = s.find('{')?;
        let end = s[start..].find('}')? + start;
        let code = &s[start..=end];
        let ok = code.len() == 38 && code[1..37].chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if !ok {
            return None;
        }
        return Some((crate::platform::system_tool("msiexec.exe"), format!("/x {}", code)));
    }
    let (file, args) = if let Some(rest) = s.strip_prefix('"') {
        let end = rest.find('"')?;
        (rest[..end].to_string(), rest[end + 1..].trim().to_string())
    } else {
        let pos = lower.find(".exe")? + 4;
        (s[..pos].to_string(), s[pos..].trim().to_string())
    };
    let fl = file.to_ascii_lowercase();
    let abs = file.len() > 3 && file.as_bytes()[1] == b':' && (file.as_bytes()[2] == b'\\' || file.as_bytes()[2] == b'/');
    if !abs || !fl.ends_with(".exe") || fl.contains("..") {
        return None;
    }
    Some((file, args))
}

impl ApplicationManager {
    pub fn get_installed_applications() -> Vec<InstalledApp> {
        #[allow(unused_mut)]
        let mut apps: Vec<InstalledApp> = Vec::new();
        #[cfg(windows)]
        {
            use winreg::enums::*;
            for (hive, path) in ROOTS {
                let root = if hive.starts_with("HKLM") { winreg::RegKey::predef(HKEY_LOCAL_MACHINE) } else { winreg::RegKey::predef(HKEY_CURRENT_USER) };
                let Ok(list) = root.open_subkey(path) else { continue };
                for key_name in list.enum_keys().filter_map(|k| k.ok()) {
                    let Ok(k) = list.open_subkey(&key_name) else { continue };
                    if k.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 {
                        continue;
                    }
                    if k.get_value::<String, _>("ParentKeyName").is_ok() {
                        continue; // updates/patches listed under their parent app
                    }
                    let Ok(name) = k.get_value::<String, _>("DisplayName") else { continue };
                    if name.trim().is_empty() || apps.iter().any(|a| a.name == name) {
                        continue;
                    }
                    let uninstall: Option<String> = k.get_value("UninstallString").ok();
                    let can = uninstall.as_deref().and_then(parse_uninstall_command).is_some();
                    apps.push(InstalledApp {
                        id: format!("{}|{}", hive, key_name),
                        name,
                        publisher: k.get_value("Publisher").unwrap_or_else(|_| "Unknown publisher".into()),
                        version: k.get_value("DisplayVersion").unwrap_or_default(),
                        install_date: k.get_value("InstallDate").unwrap_or_default(),
                        estimated_size_bytes: k.get_value::<u32, _>("EstimatedSize").unwrap_or(0) as u64 * 1024,
                        uninstall_string: uninstall,
                        can_uninstall: can,
                    });
                }
            }
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps
    }

    /// Opens the app's own uninstaller. The command is re-read from the
    /// registry by id; nothing from the UI is executed.
    pub fn launch_uninstaller(app_id: &str) -> Result<String, String> {
        #[cfg(windows)]
        {
            use winreg::enums::*;
            let (hive, key_name) = app_id.split_once('|').ok_or("Unknown app")?;
            if key_name.contains('\\') || key_name.is_empty() {
                return Err("Unknown app".into());
            }
            let (root, path) = ROOTS.iter().find(|(h, _)| *h == hive).map(|(h, p)| {
                (if h.starts_with("HKLM") { winreg::RegKey::predef(HKEY_LOCAL_MACHINE) } else { winreg::RegKey::predef(HKEY_CURRENT_USER) }, *p)
            }).ok_or("Unknown app")?;
            let k = root.open_subkey(format!("{}\\{}", path, key_name)).map_err(|_| "This app is no longer installed".to_string())?;
            let name: String = k.get_value("DisplayName").unwrap_or_else(|_| "app".into());
            let cmd: String = k.get_value("UninstallString").map_err(|_| "This app has no uninstaller registered".to_string())?;
            let (file, args) = parse_uninstall_command(&cmd).ok_or("The registered uninstaller isn't a standard program, so NEXORA won't run it. Use Windows Settings > Apps instead.")?;
            if !std::path::Path::new(&file).exists() {
                return Err("The app's uninstaller file is missing. Use Windows Settings > Apps instead.".into());
            }
            crate::platform::shell::shell_open(&file, &args)?;
            Ok(format!("Opened the uninstaller for {}. Follow its steps to finish.", name))
        }
        #[cfg(not(windows))]
        {
            let _ = app_id;
            Err("Only available on Windows".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_uninstall_strings() {
        let (f, a) = parse_uninstall_command("\"C:\\Program Files\\App\\unins000.exe\" /SILENT").unwrap();
        assert_eq!(f, "C:\\Program Files\\App\\unins000.exe");
        assert_eq!(a, "/SILENT");
        let (f, a) = parse_uninstall_command("C:\\Program Files (x86)\\Foo\\uninstall.exe --remove").unwrap();
        assert_eq!(f, "C:\\Program Files (x86)\\Foo\\uninstall.exe");
        assert_eq!(a, "--remove");
        let (f, a) = parse_uninstall_command("MsiExec.exe /I{12345678-1234-1234-1234-123456789ABC}").unwrap();
        assert!(f.to_lowercase().ends_with("msiexec.exe"));
        assert_eq!(a, "/x {12345678-1234-1234-1234-123456789ABC}");
    }

    #[test]
    fn rejects_unsafe_or_odd_commands() {
        assert!(parse_uninstall_command("").is_none());
        assert!(parse_uninstall_command("cmd /c del C:\\").is_none());
        assert!(parse_uninstall_command("powershell -enc AAAA").is_none());
        assert!(parse_uninstall_command("uninstall.exe").is_none(), "relative paths are refused");
        assert!(parse_uninstall_command("MsiExec.exe /X{bad}").is_none());
        assert!(parse_uninstall_command("\"C:\\a\\..\\Windows\\x.exe\"").is_none());
    }
}
