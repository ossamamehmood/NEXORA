//! "Your PC over time": one small snapshot a day (free space, memory use,
//! startup apps and, with administrator rights, Windows' own measured boot time),
//! so NEXORA can show what actually changed instead of claiming it. Local only.

use serde::{Deserialize, Serialize};

use crate::fsutil::{atomic_write, read_json_with_backup};

const KEEP_DAYS: usize = 180;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub date: String,
    pub disk_free: u64,
    pub disk_total: u64,
    pub ram_used_pct: f32,
    pub startup_apps: u32,
    #[serde(default)]
    pub boot_seconds: Option<f64>,
}

fn path() -> std::path::PathBuf {
    crate::data_dir().join("trends.json")
}

pub fn list() -> Vec<Snapshot> {
    read_json_with_backup(&path()).unwrap_or_default()
}

/// Adds today's snapshot (or refreshes it), keeping about six months.
pub fn merge(mut all: Vec<Snapshot>, s: Snapshot) -> Vec<Snapshot> {
    match all.last_mut() {
        Some(last) if last.date == s.date => {
            let boot = s.boot_seconds.or(last.boot_seconds);
            *last = Snapshot { boot_seconds: boot, ..s };
        }
        _ => all.push(s),
    }
    let excess = all.len().saturating_sub(KEEP_DAYS);
    all.drain(..excess);
    all
}

/// Windows' own last boot duration (Diagnostics-Performance event 100), in seconds.
/// Readable with administrator rights; `None` otherwise.
fn last_boot_seconds() -> Option<f64> {
    if !cfg!(windows) || !crate::platform::elevation::is_elevated() {
        return None;
    }
    let script = "$e=Get-WinEvent -FilterHashtable @{LogName='Microsoft-Windows-Diagnostics-Performance/Operational';Id=100} -MaxEvents 1 -ErrorAction Stop; \
        (([xml]$e.ToXml()).Event.EventData.Data | Where-Object { $_.Name -eq 'BootTime' }).'#text'";
    let out = crate::platform::hidden_command(&crate::platform::system_tool("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .ok()?;
    let ms: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    (ms > 1000.0 && ms < 30.0 * 60.0 * 1000.0).then_some((ms / 100.0).round() / 10.0)
}

/// Takes today's snapshot and saves it. Cheap; called once at start and then daily.
pub fn record_today() -> Option<Snapshot> {
    let m = crate::monitoring::TelemetryEngine::get_metrics();
    let free = crate::system::diskcleanup::free_space();
    let drive = format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())).to_ascii_lowercase();
    let total = sysinfo::Disks::new_with_refreshed_list().list().iter().find(|d| d.mount_point().to_string_lossy().to_ascii_lowercase() == drive).map(|d| d.total_space()).unwrap_or(0);
    let startup = crate::system::startup::StartupManager::get_startup_entries().iter().filter(|e| e.enabled).count() as u32;
    let s = Snapshot {
        date: chrono::Local::now().format("%Y-%m-%d").to_string(),
        disk_free: free,
        disk_total: total,
        ram_used_pct: if m.total_memory_bytes > 0 { (m.used_memory_bytes as f64 * 1000.0 / m.total_memory_bytes as f64).round() as f32 / 10.0 } else { 0.0 },
        startup_apps: startup,
        boot_seconds: last_boot_seconds(),
    };
    let all = merge(list(), s.clone());
    let _ = std::fs::create_dir_all(crate::data_dir());
    let _ = atomic_write(&path(), &serde_json::to_vec(&all).ok()?);
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(date: &str, boot: Option<f64>) -> Snapshot {
        Snapshot { date: date.into(), disk_free: 1, disk_total: 2, ram_used_pct: 50.0, startup_apps: 3, boot_seconds: boot }
    }

    #[test]
    fn one_snapshot_per_day_and_boot_time_kept() {
        let all = merge(vec![s("2026-12-01", Some(30.0))], s("2026-12-01", None));
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].boot_seconds, Some(30.0));
        let all = merge(all, s("2026-12-02", None));
        assert_eq!(all.len(), 2);
        let mut many = vec![];
        for i in 0..200 {
            many = merge(many, s(&format!("d{:03}", i), None));
        }
        assert_eq!(many.len(), KEEP_DAYS);
        assert_eq!(many[0].date, "d020");
    }
}
