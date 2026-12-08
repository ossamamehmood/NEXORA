//! Protection: reports Windows Security / antivirus status and starts a
//! Microsoft Defender quick scan. NEXORA is not an antivirus; it surfaces the
//! protection Windows already provides and makes it one click away.

use serde::{Deserialize, Serialize};

use crate::platform::{hidden_command, system_tool};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AntivirusProduct {
    pub name: String,
    pub enabled: bool,
    pub up_to_date: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ProtectionStatus {
    /// Microsoft Defender details when Defender is the active engine.
    pub defender_available: bool,
    pub realtime_protection: Option<bool>,
    pub signature_age_days: Option<u32>,
    pub quick_scan_age_days: Option<u32>,
    /// How long the last quick scan took, used as the estimate for the next one.
    #[serde(default)]
    pub last_quick_scan_minutes: Option<u32>,
    pub tamper_protection: Option<bool>,
    /// Every antivirus registered with Windows Security Center.
    pub products: Vec<AntivirusProduct>,
    /// "protected", "attention" or "unknown".
    pub verdict: String,
    pub summary: String,
}

#[derive(Deserialize)]
struct RawDefender {
    enabled: Option<bool>,
    realtime: Option<bool>,
    #[serde(rename = "sigAge")]
    sig_age: Option<u32>,
    #[serde(rename = "quickAge")]
    quick_age: Option<u64>,
    #[serde(rename = "quickMins")]
    quick_mins: Option<i64>,
    tamper: Option<bool>,
}

#[derive(Deserialize)]
struct RawProduct {
    name: Option<String>,
    state: Option<u32>,
}

#[derive(Deserialize)]
struct Raw {
    defender: Option<RawDefender>,
    #[serde(default)]
    products: Vec<RawProduct>,
}

/// Security Center `productState`: bits 12-15 = scanner on (1), bits 4-7 = signatures out of date (non-zero).
pub fn decode_product_state(state: u32) -> (bool, bool) {
    (((state >> 12) & 0xF) == 1, ((state >> 4) & 0xF) == 0)
}

/// Parses the JSON printed by the status script into a status with a plain-language verdict.
pub fn parse_status(json: &str) -> ProtectionStatus {
    let raw: Raw = match serde_json::from_str(json.trim()) {
        Ok(r) => r,
        Err(_) => return ProtectionStatus { verdict: "unknown".into(), summary: "Windows didn't report protection status.".into(), ..Default::default() },
    };
    let products: Vec<AntivirusProduct> = raw
        .products
        .into_iter()
        .filter_map(|p| {
            let (enabled, up_to_date) = decode_product_state(p.state?);
            Some(AntivirusProduct { name: p.name?, enabled, up_to_date })
        })
        .collect();
    let mut s = ProtectionStatus { products, ..Default::default() };
    if let Some(d) = raw.defender {
        s.defender_available = d.enabled.unwrap_or(false);
        s.realtime_protection = d.realtime;
        s.signature_age_days = d.sig_age;
        s.quick_scan_age_days = d.quick_age.filter(|a| *a < 10_000).map(|a| a as u32);
        s.last_quick_scan_minutes = d.quick_mins.filter(|m| (0..600).contains(m)).map(|m| m.max(1) as u32);
        s.tamper_protection = d.tamper;
    }
    let any_on = s.products.iter().any(|p| p.enabled) || s.realtime_protection == Some(true);
    let stale = s.products.iter().any(|p| p.enabled && !p.up_to_date) || s.signature_age_days.map(|d| d > 3).unwrap_or(false);
    (s.verdict, s.summary) = if !any_on {
        ("attention".into(), "Real-time antivirus protection looks off. Turn it on in Windows Security.".into())
    } else if stale {
        ("attention".into(), "Protection is on, but virus definitions are out of date. Run Windows Update.".into())
    } else {
        let name = s.products.iter().find(|p| p.enabled).map(|p| p.name.clone()).unwrap_or_else(|| "Microsoft Defender".into());
        ("protected".into(), format!("{} is on and up to date.", name))
    };
    s
}

const STATUS_SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'
$d = Get-MpComputerStatus
$p = Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntivirusProduct
$o = [ordered]@{ defender = $null; products = @() }
if ($d) { $o.defender = [ordered]@{ enabled = [bool]$d.AntivirusEnabled; realtime = [bool]$d.RealTimeProtectionEnabled; sigAge = [int]$d.AntivirusSignatureAge; quickAge = [uint64]$d.QuickScanAge; quickMins = $(if ($d.QuickScanStartTime -and $d.QuickScanEndTime -and $d.QuickScanEndTime -gt $d.QuickScanStartTime) { [int][math]::Ceiling(($d.QuickScanEndTime - $d.QuickScanStartTime).TotalMinutes) } else { $null }); tamper = [bool]$d.IsTamperProtected } }
foreach ($x in $p) { $o.products += [ordered]@{ name = [string]$x.displayName; state = [uint32]$x.productState } }
$o | ConvertTo-Json -Depth 4 -Compress"#;

fn powershell() -> String {
    system_tool("WindowsPowerShell\\v1.0\\powershell.exe")
}

pub fn status() -> ProtectionStatus {
    if !cfg!(windows) {
        return ProtectionStatus { verdict: "unknown".into(), summary: "Only available on Windows".into(), ..Default::default() };
    }
    match hidden_command(&powershell()).args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", STATUS_SCRIPT]).output() {
        Ok(o) => parse_status(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => ProtectionStatus { verdict: "unknown".into(), summary: "Couldn't read Windows Security status.".into(), ..Default::default() },
    }
}

/// Runs a Microsoft Defender quick scan with Microsoft's own command-line tool.
pub fn quick_scan() -> Result<String, String> {
    defender_scan(false)
}

/// Runs a Microsoft Defender full scan: every file on every fixed drive. This
/// can take an hour or more; the PC stays usable while it runs.
pub fn full_scan() -> Result<String, String> {
    defender_scan(true)
}

fn defender_scan(full: bool) -> Result<String, String> {
    if !cfg!(windows) {
        return Err("Only available on Windows".into());
    }
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    let tool = format!("{}\\Windows Defender\\MpCmdRun.exe", pf);
    if !std::path::Path::new(&tool).exists() {
        return Err("Microsoft Defender isn't available on this PC. Use your antivirus app to scan.".into());
    }
    let kind = if full { "2" } else { "1" };
    let out = hidden_command(&tool).args(["-Scan", "-ScanType", kind]).output().map_err(|e| format!("Couldn't start the scan: {}", e))?;
    let label = if full { "Full scan" } else { "Quick scan" };
    match out.status.code() {
        Some(0) => Ok(format!("{} finished. No threats found.", label)),
        Some(2) => Err("Defender found threats. Open Windows Security to review and remove them.".into()),
        _ => Err("The scan didn't finish. Another scan may be running, or Defender may be managed by your organisation.".into()),
    }
}

pub fn open_windows_security() -> Result<(), String> {
    crate::platform::shell::shell_open("windowsdefender:", "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_security_center_states() {
        assert_eq!(decode_product_state(0x061100), (true, true)); // Defender on, up to date
        assert_eq!(decode_product_state(0x060100), (false, true)); // off
        assert_eq!(decode_product_state(0x061110), (true, false)); // on, out of date
    }

    #[test]
    fn verdicts_are_plain_and_honest() {
        let ok = parse_status(r#"{"defender":{"enabled":true,"realtime":true,"sigAge":0,"quickAge":2,"tamper":true},"products":[{"name":"Microsoft Defender Antivirus","state":397568}]}"#);
        assert_eq!(ok.verdict, "protected");
        assert_eq!(ok.quick_scan_age_days, Some(2));
        let off = parse_status(r#"{"defender":{"enabled":false,"realtime":false,"sigAge":0,"quickAge":4294967295},"products":[]}"#);
        assert_eq!(off.verdict, "attention");
        assert_eq!(off.quick_scan_age_days, None, "never-scanned sentinel is not a number of days");
        let stale = parse_status(r#"{"defender":{"enabled":true,"realtime":true,"sigAge":9,"quickAge":1},"products":[]}"#);
        assert_eq!(stale.verdict, "attention");
        assert_eq!(parse_status("garbage").verdict, "unknown");
        let third_party = parse_status(r#"{"defender":null,"products":[{"name":"Other AV","state":266240}]}"#);
        assert_eq!(third_party.verdict, "protected");
    }

    #[test]
    fn last_quick_scan_duration_is_read_and_bounded() {
        let s = parse_status(r#"{"defender":{"enabled":true,"realtime":true,"sigAge":0,"quickAge":0,"quickMins":4},"products":[]}"#);
        assert_eq!(s.last_quick_scan_minutes, Some(4));
        let none = parse_status(r#"{"defender":{"enabled":true,"realtime":true,"sigAge":0,"quickAge":0,"quickMins":null},"products":[]}"#);
        assert_eq!(none.last_quick_scan_minutes, None);
        let silly = parse_status(r#"{"defender":{"enabled":true,"realtime":true,"sigAge":0,"quickAge":0,"quickMins":-3},"products":[]}"#);
        assert_eq!(silly.last_quick_scan_minutes, None);
    }
}
