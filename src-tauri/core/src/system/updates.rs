//! App updates through winget, Microsoft's official package manager.
//! NEXORA only lists what winget reports and upgrades one package id at a time.

use serde::{Deserialize, Serialize};

use crate::platform::hidden_command;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppUpdate {
    pub name: String,
    pub id: String,
    pub current_version: String,
    pub available_version: String,
    pub source: String,
}

fn winget_path() -> String {
    if let Some(local) = dirs::data_local_dir() {
        let p = local.join("Microsoft").join("WindowsApps").join("winget.exe");
        if p.exists() {
            return p.to_string_lossy().to_string();
        }
    }
    "winget".into()
}

/// Package ids look like `Publisher.App` or `9NBLGGH4NNS1`; anything else is refused.
pub fn valid_package_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false)
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// Parses the table printed by `winget upgrade`, in any language: columns
/// are located from the header row that sits above the dashed separator.
pub fn parse_upgrade_table(output: &str) -> Vec<AppUpdate> {
    let lines: Vec<String> = output
        .lines()
        .map(|l| l.rsplit('\r').next().unwrap_or(l).to_string())
        .collect();
    let Some(sep) = lines.iter().position(|l| l.trim().len() > 10 && l.trim().chars().all(|c| c == '-')) else { return Vec::new() };
    if sep == 0 {
        return Vec::new();
    }
    let header: Vec<char> = lines[sep - 1].chars().collect();
    let mut starts = Vec::new();
    for (i, c) in header.iter().enumerate() {
        if !c.is_whitespace() && (i == 0 || header[i - 1].is_whitespace()) {
            starts.push(i);
        }
    }
    if starts.len() < 4 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in &lines[sep + 1..] {
        let chars: Vec<char> = line.chars().collect();
        if chars.len() < starts[3] {
            break; // footer such as "3 upgrades available."
        }
        let col = |i: usize| -> String {
            let a = starts[i].min(chars.len());
            let b = if i + 1 < starts.len() { starts[i + 1].min(chars.len()) } else { chars.len() };
            chars[a..b].iter().collect::<String>().trim().to_string()
        };
        let id = col(1);
        if !valid_package_id(&id) {
            continue; // truncated ("…") or malformed ids can't be upgraded safely
        }
        out.push(AppUpdate {
            name: col(0),
            id,
            current_version: col(2),
            available_version: col(3),
            source: if starts.len() > 4 { col(4) } else { String::new() },
        });
    }
    out
}

pub fn list_updates() -> Result<Vec<AppUpdate>, String> {
    if !cfg!(windows) {
        return Err("Only available on Windows".into());
    }
    let out = hidden_command(&winget_path())
        .args(["upgrade", "--accept-source-agreements", "--disable-interactivity"])
        .output()
        .map_err(|_| "winget isn't installed. Get \"App Installer\" from the Microsoft Store to enable app updates.".to_string())?;
    Ok(parse_upgrade_table(&String::from_utf8_lossy(&out.stdout)))
}

pub fn upgrade(id: &str) -> Result<String, String> {
    if !valid_package_id(id) {
        return Err("Invalid package id".into());
    }
    if !cfg!(windows) {
        return Err("Only available on Windows".into());
    }
    let out = hidden_command(&winget_path())
        .args([
            "upgrade", "--id", id, "--exact", "--silent", "--accept-source-agreements",
            "--accept-package-agreements", "--disable-interactivity",
        ])
        .output()
        .map_err(|e| format!("Could not start winget: {}", e))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let last = text.lines().map(|l| l.rsplit('\r').next().unwrap_or(l).trim()).rfind(|l| !l.is_empty()).unwrap_or("").to_string();
    if out.status.success() {
        Ok(if last.is_empty() { "Updated".into() } else { last })
    } else {
        Err(if last.is_empty() { "winget could not update this app".into() } else { last })
    }
}

/// Asks the Microsoft Store to check for and install updates for all Store apps
/// right now (the same as "Get updates" in the Store's Downloads page). Needs
/// administrator rights; without them NEXORA opens that Store page instead.
pub fn update_store_apps() -> Result<String, String> {
    if !cfg!(windows) {
        return Err("Only available on Windows.".into());
    }
    let open_store = || {
        let _ = crate::platform::shell::shell_open("ms-windows-store://downloadsandupdates", "");
    };
    if !crate::platform::elevation::is_elevated() {
        open_store();
        return Ok("Opened the Microsoft Store's updates page. Click \"Get updates\" there, or restart NEXORA as administrator to start it from here.".into());
    }
    let script = "$ErrorActionPreference='Stop'; \
        $m=Get-CimInstance -Namespace 'Root\\cimv2\\mdm\\dmmap' -ClassName 'MDM_EnterpriseModernAppManagement_AppManagement01'; \
        $r=$m | Invoke-CimMethod -MethodName UpdateScanMethod; \
        \"RESULT $($r.ReturnValue)\"";
    let out = hidden_command(&crate::platform::system_tool("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .map_err(|e| format!("Could not start PowerShell: {}", e))?;
    let text = String::from_utf8_lossy(&out.stdout);
    open_store();
    if text.contains("RESULT 0") {
        Ok("The Microsoft Store is updating your Store apps now. You can follow it on the Store page that just opened.".into())
    } else {
        Ok("Opened the Microsoft Store's updates page. Click \"Get updates\" to update your Store apps.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "   - \r   \\ \rName                         Id                        Version      Available    Source\n--------------------------------------------------------------------------------------------\nMozilla Firefox (x64 en-US)  Mozilla.Firefox           130.0        131.0.2      winget\nVisual Studio Code           Microsoft.VisualStudioCode 1.93.0      1.94.2       winget\nSome Very Long App Name      Publisher.VeryLongAppNam…  1.0          2.0          winget\n3 upgrades available.\n";

    #[test]
    fn parses_table_and_skips_truncated_ids() {
        let v = parse_upgrade_table(SAMPLE);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].id, "Mozilla.Firefox");
        assert_eq!(v[0].available_version, "131.0.2");
        assert_eq!(v[1].name, "Visual Studio Code");
    }

    #[test]
    fn empty_or_garbage_output_is_safe() {
        assert!(parse_upgrade_table("").is_empty());
        assert!(parse_upgrade_table("No installed package found matching input criteria.").is_empty());
    }

    #[test]
    fn package_id_validation() {
        assert!(valid_package_id("Mozilla.Firefox"));
        assert!(valid_package_id("9NBLGGH4NNS1"));
        assert!(!valid_package_id("--source msstore"));
        assert!(!valid_package_id("a; rm -rf"));
        assert!(!valid_package_id("Foo.Bar…"));
        assert!(!valid_package_id(""));
    }
}
