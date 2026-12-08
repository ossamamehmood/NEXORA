//! Power plan inspection and switching through `powercfg` (the official tool).
//! NEXORA never creates, edits or deletes power plans; it only switches
//! between plans that already exist and switches back afterwards.

use super::{hidden_command, system_tool};

pub const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-cf8c7f2f6b72";
pub const ULTIMATE_PERFORMANCE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PowerScheme {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

fn is_guid(t: &str) -> bool {
    let parts: Vec<&str> = t.split('-').collect();
    parts.len() == 5
        && [8, 4, 4, 4, 12].iter().zip(&parts).all(|(n, p)| p.len() == *n && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Parses `powercfg /list` output. Works in any Windows display language
/// because it keys on GUIDs and the trailing `*`, not on words.
pub fn parse_scheme_list(out: &str) -> Vec<PowerScheme> {
    let mut v = Vec::new();
    for line in out.lines() {
        let Some(guid) = line.split_whitespace().find(|t| is_guid(t)) else { continue };
        let name = match (line.find('('), line.rfind(')')) {
            (Some(a), Some(b)) if b > a => line[a + 1..b].trim().to_string(),
            _ => guid.to_string(),
        };
        v.push(PowerScheme { guid: guid.to_lowercase(), name, active: line.trim_end().ends_with('*') });
    }
    v
}

pub fn list_schemes() -> Vec<PowerScheme> {
    if !cfg!(windows) {
        return Vec::new();
    }
    match hidden_command(&system_tool("powercfg.exe")).arg("/list").output() {
        Ok(o) => parse_scheme_list(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => Vec::new(),
    }
}

pub fn active_scheme() -> Option<PowerScheme> {
    list_schemes().into_iter().find(|s| s.active)
}

/// The fastest plan already present on this PC, preferring Ultimate, then High performance.
pub fn best_performance_scheme(schemes: &[PowerScheme]) -> Option<PowerScheme> {
    let by_guid = |g: &str| schemes.iter().find(|s| s.guid == g).cloned();
    by_guid(ULTIMATE_PERFORMANCE)
        .or_else(|| schemes.iter().find(|s| s.name.to_lowercase().contains("ultimate")).cloned())
        .or_else(|| by_guid(HIGH_PERFORMANCE))
        .or_else(|| schemes.iter().find(|s| s.name.to_lowercase().contains("high performance")).cloned())
}

pub fn activate(guid: &str) -> bool {
    if !is_guid(guid) {
        return false;
    }
    hidden_command(&system_tool("powercfg.exe"))
        .args(["/setactive", guid])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// `Some(true)` when the PC is running on battery.
pub fn on_battery() -> Option<bool> {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemPowerStatus {
            ac_line_status: u8,
            battery_flag: u8,
            battery_life_percent: u8,
            system_status_flag: u8,
            battery_life_time: u32,
            battery_full_life_time: u32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemPowerStatus(s: *mut SystemPowerStatus) -> i32;
        }
        let mut s = SystemPowerStatus { ac_line_status: 255, battery_flag: 0, battery_life_percent: 0, system_status_flag: 0, battery_life_time: 0, battery_full_life_time: 0 };
        if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
            return None;
        }
        match s.ac_line_status {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Existing Power Schemes (* Active)\n-----------------------------------\nPower Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *\nPower Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-cf8c7f2f6b72  (High performance)\nPower Scheme GUID: a1841308-3541-4fab-bc81-f71556f20b4a  (Power saver)\n";
    const GERMAN: &str = "Vorhandene Energieschemas (* Aktiv)\nGUID des Energieschemas: 381b4222-f694-41f0-9685-ff5bb260df2e  (Ausbalanciert)\nGUID des Energieschemas: 8c5e7fda-e8bf-4a96-9a85-cf8c7f2f6b72  (Höchstleistung) *\n";

    #[test]
    fn parses_english_and_localized_output() {
        let s = parse_scheme_list(SAMPLE);
        assert_eq!(s.len(), 3);
        assert!(s[0].active && s[0].name == "Balanced");
        assert_eq!(best_performance_scheme(&s).unwrap().guid, HIGH_PERFORMANCE);
        let g = parse_scheme_list(GERMAN);
        assert_eq!(g.len(), 2);
        assert!(g[1].active);
        assert_eq!(best_performance_scheme(&g).unwrap().guid, HIGH_PERFORMANCE);
    }

    #[test]
    fn no_performance_plan_means_no_change() {
        let s = parse_scheme_list("Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *");
        assert!(best_performance_scheme(&s).is_none());
    }

    #[test]
    fn activate_rejects_non_guid_input() {
        assert!(!activate("381b4222 & del C:\\x"));
        assert!(!activate(""));
    }
}
