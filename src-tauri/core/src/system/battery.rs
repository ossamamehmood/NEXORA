//! Laptop battery: live charge, health and NEXORA's battery mode.
//!
//! Battery mode uses Windows' own Energy Saver (Battery saver). NEXORA sets the
//! documented "turn on at this charge" value for the active power plan with
//! `powercfg`, so Windows switches it on and off by itself the moment the charger
//! is pulled or plugged back in, even when NEXORA isn't running. The previous
//! value is saved first and put back when battery mode is turned off.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::platform::{gentle_command, hidden_command, system_tool};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BatteryStatus {
    /// This PC has a battery (a laptop or tablet).
    pub present: bool,
    pub on_battery: bool,
    pub charging: bool,
    pub percent: Option<u8>,
    /// Windows' estimate while unplugged.
    pub seconds_left: Option<u32>,
    /// Windows Energy Saver (Battery saver) is on right now.
    pub saver_on: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BatteryHealth {
    pub name: String,
    pub chemistry: String,
    /// What the battery held when new, in mWh.
    pub design_mwh: u64,
    /// What it holds today when fully charged, in mWh.
    pub full_mwh: u64,
    /// full / design, 0..=100 (capped at 100).
    pub health_pct: u8,
    pub cycles: Option<u32>,
}

/// Live status from Windows (GetSystemPowerStatus). Cheap: no tools run.
pub fn status() -> BatteryStatus {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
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
        let mut s = SystemPowerStatus::default();
        // SAFETY: valid pointer to a correctly laid out SYSTEM_POWER_STATUS.
        if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
            return BatteryStatus::default();
        }
        // BatteryFlag 128 = no system battery, 255 = unknown.
        let present = s.battery_flag != 128 && s.battery_flag != 255;
        BatteryStatus {
            present,
            on_battery: present && s.ac_line_status == 0,
            charging: present && s.battery_flag & 8 != 0,
            percent: (present && s.battery_life_percent <= 100).then_some(s.battery_life_percent),
            seconds_left: (present && s.ac_line_status == 0 && s.battery_life_time != u32::MAX).then_some(s.battery_life_time),
            saver_on: s.system_status_flag == 1,
        }
    }
    #[cfg(not(windows))]
    BatteryStatus::default()
}

/// True when running on battery power right now.
pub fn on_battery() -> bool {
    status().on_battery
}

fn tag(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{}>", name);
    let close = format!("</{}>", name);
    let i = xml.find(&open)? + open.len();
    let j = xml[i..].find(&close)? + i;
    Some(xml[i..j].trim().to_string())
}

/// Reads the first battery from a `powercfg /batteryreport /xml` report.
pub fn parse_report(xml: &str) -> Option<BatteryHealth> {
    let start = xml.find("<Battery>")?;
    let b = &xml[start..];
    let design: u64 = tag(b, "DesignCapacity")?.parse().ok()?;
    let full: u64 = tag(b, "FullChargeCapacity")?.parse().ok()?;
    if design == 0 {
        return None;
    }
    let name = [tag(b, "Manufacturer"), tag(b, "Id")].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    Some(BatteryHealth {
        name,
        chemistry: tag(b, "Chemistry").unwrap_or_default(),
        design_mwh: design,
        full_mwh: full,
        health_pct: ((full as f64 / design as f64) * 100.0).round().clamp(0.0, 100.0) as u8,
        cycles: tag(b, "CycleCount").and_then(|c| c.parse().ok()).filter(|c| *c > 0),
    })
}

/// Battery health from Windows' own battery report. Cached for 10 minutes,
/// because building the report takes a second or two.
pub fn health() -> Option<BatteryHealth> {
    static CACHE: Mutex<Option<(Instant, Option<BatteryHealth>)>> = Mutex::new(None);
    if let Ok(c) = CACHE.lock() {
        if let Some((t, h)) = c.as_ref() {
            if t.elapsed() < Duration::from_secs(600) {
                return h.clone();
            }
        }
    }
    let h = if cfg!(windows) && status().present { read_report() } else { None };
    if let Ok(mut c) = CACHE.lock() {
        *c = Some((Instant::now(), h.clone()));
    }
    h
}

fn read_report() -> Option<BatteryHealth> {
    let path = std::env::temp_dir().join(format!("nexora-battery-{}.xml", std::process::id()));
    let ok = gentle_command(&system_tool("powercfg.exe"))
        .args(["/batteryreport", "/xml", "/output"])
        .arg(&path)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let xml = if ok { std::fs::read(&path).ok() } else { None };
    let _ = std::fs::remove_file(&path);
    let xml = xml?;
    // The report is UTF-8, sometimes UTF-16 with a BOM.
    let text = if xml.starts_with(&[0xFF, 0xFE]) {
        String::from_utf16_lossy(&xml[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(&xml).to_string()
    };
    parse_report(&text)
}

// ---------------- Battery mode (Energy Saver threshold) ----------------

/// Energy Saver settings group and its "turn on at" value, as named by powercfg.
const GROUP: &str = "SUB_ENERGYSAVER";
const THRESHOLD: &str = "ESBATTTHRESHOLD";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Saved {
    /// The value before NEXORA changed it.
    previous: u32,
}

fn saved_path() -> PathBuf {
    crate::data_dir().join("battery.json")
}

/// The battery charge (%) at which Windows turns Energy Saver on, for the active plan.
pub fn current_threshold() -> Option<u32> {
    if !cfg!(windows) {
        return None;
    }
    let o = hidden_command(&system_tool("powercfg.exe")).args(["/query", "SCHEME_CURRENT", GROUP, THRESHOLD]).output().ok()?;
    parse_dc_index(&String::from_utf8_lossy(&o.stdout))
}

/// "Current DC Power Setting Index: 0x00000014" (the last 0x number in the output).
pub fn parse_dc_index(out: &str) -> Option<u32> {
    out.lines().rev().find_map(|l| l.trim().rsplit(' ').next().and_then(|v| v.strip_prefix("0x")).and_then(|h| u32::from_str_radix(h, 16).ok())).filter(|v| *v <= 100)
}

fn set_threshold(v: u32) -> Result<(), String> {
    let v = v.min(100).to_string();
    let ok = hidden_command(&system_tool("powercfg.exe"))
        .args(["/setdcvalueindex", "SCHEME_CURRENT", GROUP, THRESHOLD, &v])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        return Err("Windows didn't accept the Energy Saver setting.".into());
    }
    // Re-apply the active plan so the change takes effect now.
    let _ = hidden_command(&system_tool("powercfg.exe")).args(["/setactive", "SCHEME_CURRENT"]).status();
    Ok(())
}

/// Turns battery mode on: Windows Energy Saver switches on at `at_percent`
/// (100 = the moment you unplug). Remembers the old value the first time.
pub fn enable(at_percent: u32) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Only available on Windows".into());
    }
    if !status().present {
        return Err("No battery was found, so there's nothing to change.".into());
    }
    if !saved_path().exists() {
        let previous = current_threshold().unwrap_or(20);
        let _ = std::fs::create_dir_all(crate::data_dir());
        let _ = std::fs::write(saved_path(), serde_json::to_vec(&Saved { previous }).unwrap_or_default());
    }
    set_threshold(at_percent)
}

/// Puts back the Energy Saver value from before NEXORA changed it.
pub fn disable() -> Result<(), String> {
    let Ok(raw) = std::fs::read(saved_path()) else { return Ok(()) };
    let saved: Saved = serde_json::from_slice(&raw).unwrap_or(Saved { previous: 20 });
    set_threshold(saved.previous)?;
    let _ = std::fs::remove_file(saved_path());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_battery_report() {
        let xml = "<BatteryReport><Batteries><Battery><Id>5B10W51867</Id><Manufacturer>LGC</Manufacturer><Chemistry>LiP</Chemistry>\
                   <DesignCapacity>57000</DesignCapacity><FullChargeCapacity>48450</FullChargeCapacity><CycleCount>212</CycleCount></Battery></Batteries></BatteryReport>";
        let h = parse_report(xml).unwrap();
        assert_eq!(h.health_pct, 85);
        assert_eq!(h.cycles, Some(212));
        assert_eq!(h.name, "LGC 5B10W51867");
        assert!(parse_report("<BatteryReport></BatteryReport>").is_none());
    }

    #[test]
    fn health_is_capped_and_zero_cycles_hidden() {
        let xml = "<Battery><DesignCapacity>50000</DesignCapacity><FullChargeCapacity>51000</FullChargeCapacity><CycleCount>0</CycleCount></Battery>";
        let h = parse_report(xml).unwrap();
        assert_eq!(h.health_pct, 100);
        assert_eq!(h.cycles, None);
    }

    #[test]
    fn reads_powercfg_dc_index() {
        let out = "Power Setting GUID: e69653ca-cf7f-4f05-aa73-cb833fa90ad4  (Battery saver threshold)\n  Current AC Power Setting Index: 0x00000000\n  Current DC Power Setting Index: 0x00000014\n";
        assert_eq!(parse_dc_index(out), Some(20));
        assert_eq!(parse_dc_index("nothing"), None);
    }
}
