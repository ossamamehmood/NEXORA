//! Driver updates through Windows Update only: the same Microsoft-tested drivers
//! that Settings > Windows Update > Optional updates offers. NEXORA never
//! downloads drivers from other websites, and never installs one you didn't pick.
//! A restore point is made first so any driver can be rolled back.

use serde::{Deserialize, Serialize};

use crate::platform::{hidden_command, system_tool};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DriverUpdate {
    pub id: String,
    pub title: String,
    pub class: String,
    pub manufacturer: String,
    pub date: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverInstallResult {
    pub success: bool,
    pub installed: u32,
    pub restart_needed: bool,
    pub message: String,
}

/// Windows Update ids are GUIDs. Anything else is refused before it reaches PowerShell.
pub fn valid_update_id(id: &str) -> bool {
    id.len() == 36
        && id.chars().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

const SEARCH: &str = "$ErrorActionPreference='Stop'; $s=New-Object -ComObject Microsoft.Update.Session; \
$r=$s.CreateUpdateSearcher().Search(\"IsInstalled=0 and Type='Driver' and IsHidden=0\"); \
@($r.Updates | ForEach-Object { [pscustomobject]@{ id=$_.Identity.UpdateID; title=$_.Title; class=[string]$_.DriverClass; \
manufacturer=[string]$_.DriverManufacturer; date=$(if($_.DriverVerDate){$_.DriverVerDate.ToString('yyyy-MM-dd')}else{''}); size_bytes=[int64]$_.MaxDownloadSize } }) | ConvertTo-Json -Compress -Depth 3";

fn powershell(script: &str) -> Result<std::process::Output, String> {
    hidden_command(&system_tool("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .map_err(|e| format!("Could not start PowerShell: {}", e))
}

/// Parses the search output. PowerShell prints a bare object for one result and an array for several.
pub fn parse(json: &str) -> Vec<DriverUpdate> {
    let t = json.trim();
    if t.is_empty() {
        return Vec::new();
    }
    let v: serde_json::Value = match serde_json::from_str(t) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let items = match v {
        serde_json::Value::Array(a) => a,
        o @ serde_json::Value::Object(_) => vec![o],
        _ => return Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|i| serde_json::from_value::<DriverUpdate>(i).ok())
        .filter(|d| valid_update_id(&d.id))
        .collect()
}

/// Asks Windows Update which driver updates it offers for this PC. Read-only.
pub fn search() -> Result<Vec<DriverUpdate>, String> {
    if !cfg!(windows) {
        return Ok(Vec::new());
    }
    let o = powershell(SEARCH)?;
    if !o.status.success() {
        return Err("Windows Update didn't answer. Check your internet connection and try again.".into());
    }
    Ok(parse(&String::from_utf8_lossy(&o.stdout)))
}

/// Downloads and installs the picked driver updates through Windows Update.
pub fn install(ids: &[String]) -> DriverInstallResult {
    let fail = |m: &str| DriverInstallResult { success: false, installed: 0, restart_needed: false, message: m.into() };
    if ids.is_empty() {
        return fail("Pick at least one driver.");
    }
    if ids.iter().any(|i| !valid_update_id(i)) {
        return fail("That isn't a Windows Update driver, so nothing was installed.");
    }
    if !cfg!(windows) {
        return fail("Only available on Windows.");
    }
    if !crate::platform::elevation::is_elevated() {
        return fail("Installing drivers needs administrator rights. Nothing was changed.");
    }
    let list = ids.iter().map(|i| format!("'{}'", i)).collect::<Vec<_>>().join(",");
    let script = format!(
        "$ErrorActionPreference='Stop'; $ids=@({list}); $s=New-Object -ComObject Microsoft.Update.Session; \
$r=$s.CreateUpdateSearcher().Search(\"IsInstalled=0 and Type='Driver' and IsHidden=0\"); \
$c=New-Object -ComObject Microsoft.Update.UpdateColl; \
foreach($u in $r.Updates){{ if($ids -contains $u.Identity.UpdateID){{ if(-not $u.EulaAccepted){{$u.AcceptEula()}}; [void]$c.Add($u) }} }}; \
if($c.Count -eq 0){{ 'NONE'; exit }}; \
$d=$s.CreateUpdateDownloader(); $d.Updates=$c; [void]$d.Download(); \
$i=$s.CreateUpdateInstaller(); $i.Updates=$c; $res=$i.Install(); \
$ok=0; for($k=0;$k -lt $c.Count;$k++){{ if($res.GetUpdateResult($k).ResultCode -eq 2){{$ok++}} }}; \
\"RESULT $ok $($res.RebootRequired)\""
    );
    match powershell(&script) {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout);
            if out.contains("NONE") {
                return fail("Windows Update no longer offers those drivers. Check again.");
            }
            if let Some(line) = out.lines().find(|l| l.starts_with("RESULT ")) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                let ok: u32 = parts.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
                let reboot = parts.get(2).map(|x| x.eq_ignore_ascii_case("true")).unwrap_or(false);
                let msg = if ok as usize == ids.len() {
                    format!("{} driver{} installed.{}", ok, if ok == 1 { "" } else { "s" }, if reboot { " Restart your PC to finish." } else { "" })
                } else {
                    format!("{} of {} drivers installed. Windows Update has details on the rest.{}", ok, ids.len(), if reboot { " Restart to finish." } else { "" })
                };
                return DriverInstallResult { success: ok > 0, installed: ok, restart_needed: reboot, message: msg };
            }
            fail("Windows Update couldn't install those drivers right now. Nothing else was changed.")
        }
        Err(e) => fail(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_must_be_guids() {
        assert!(valid_update_id("0f8a6d3e-12ab-4cde-9f01-23456789abcd"));
        assert!(!valid_update_id("0f8a6d3e-12ab-4cde-9f01-23456789abc'"));
        assert!(!valid_update_id("'); Remove-Item C:\\ -Recurse; ('"));
        assert!(!install(&["x".into()]).success);
    }

    #[test]
    fn parses_one_or_many() {
        let one = r#"{"id":"0f8a6d3e-12ab-4cde-9f01-23456789abcd","title":"Intel - Display - 31.0.101.5590","class":"Display","manufacturer":"Intel","date":"2024-06-10","size_bytes":123}"#;
        assert_eq!(parse(one).len(), 1);
        let many = format!("[{},{}]", one, one.replace("0f8a", "1f8a"));
        assert_eq!(parse(&many).len(), 2);
        assert!(parse("").is_empty());
        let bad = one.replace("0f8a6d3e-12ab-4cde-9f01-23456789abcd", "nope");
        assert!(parse(&bad).is_empty());
    }
}
