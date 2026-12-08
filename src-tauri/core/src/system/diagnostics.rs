//! Health checks. Every result is measured on this PC; nothing is a canned
//! "all good" message.

use serde::{Deserialize, Serialize};
use sysinfo::{Disks, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticCheckResult {
    pub id: String,
    pub title: String,
    pub category: String,
    pub status: String, // "Optimal", "Good", "Warning"
    pub details: String,
    pub is_actionable: bool,
}

pub struct DiagnosticsEngine;

fn check(id: &str, title: &str, cat: &str, status: &str, details: String, actionable: bool) -> DiagnosticCheckResult {
    DiagnosticCheckResult { id: id.into(), title: title.into(), category: cat.into(), status: status.into(), details, is_actionable: actionable }
}

impl DiagnosticsEngine {
    pub fn run_diagnostics() -> Vec<DiagnosticCheckResult> {
        let mut out = Vec::new();

        // Storage: every local drive.
        let disks = Disks::new_with_refreshed_list();
        for d in disks.iter().filter(|d| !d.is_removable() && d.total_space() > 0) {
            let total = d.total_space() as f64;
            let free = d.available_space() as f64;
            let used_pct = ((total - free) / total * 100.0).round();
            let free_gb = (free / 1024f64.powi(3) * 10.0).round() / 10.0;
            let mount = d.mount_point().to_string_lossy().to_string();
            let (status, msg, act) = if used_pct >= 90.0 || free_gb < 10.0 {
                ("Warning", format!("{} is {}% full ({} GB free). Windows needs free space for updates and the page file.", mount, used_pct, free_gb), true)
            } else if used_pct >= 75.0 {
                ("Good", format!("{} is {}% full ({} GB free).", mount, used_pct, free_gb), false)
            } else {
                ("Optimal", format!("{} has {} GB free ({}% used).", mount, free_gb, used_pct), false)
            };
            out.push(check(&format!("storage_{}", mount.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>()), &format!("Drive {}", mount), "Storage", status, msg, act));
        }

        // Memory.
        let mut sys = System::new();
        sys.refresh_memory();
        let total = sys.total_memory().max(1) as f64;
        let pct = (sys.used_memory() as f64 / total * 100.0).round();
        let gb = (total / 1024f64.powi(3) * 10.0).round() / 10.0;
        let (st, msg) = if pct > 90.0 {
            ("Warning", format!("{}% of {} GB RAM in use. Close heavy apps or use Game Mode's Maximum preset.", pct, gb))
        } else if pct > 75.0 {
            ("Good", format!("{}% of {} GB RAM in use.", pct, gb))
        } else {
            ("Optimal", format!("{}% of {} GB RAM in use.", pct, gb))
        };
        out.push(check("memory_check", "Memory", "Memory", st, msg, pct > 90.0));

        // Uptime.
        let days = System::uptime() / 86_400;
        out.push(if days >= 7 {
            check("uptime", "Time since restart", "System", "Warning", format!("Running for {} days. A restart clears leaked memory and finishes pending updates.", days), true)
        } else {
            check("uptime", "Time since restart", "System", "Optimal", format!("Restarted {} day(s) ago.", days), false)
        });

        // Pending reboot flag set by Windows Update or servicing.
        #[cfg(windows)]
        {
            use winreg::enums::*;
            let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
            let pending = hklm.open_subkey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired").is_ok()
                || hklm.open_subkey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending").is_ok();
            out.push(if pending {
                check("pending_reboot", "Pending restart", "Updates", "Warning", "Windows has updates waiting for a restart to finish installing.".into(), true)
            } else {
                check("pending_reboot", "Pending restart", "Updates", "Optimal", "No restart is pending.".into(), false)
            });
        }

        // Startup load.
        let startup = super::StartupManager::get_startup_entries();
        let enabled = startup.iter().filter(|e| e.enabled).count();
        out.push(if enabled > 12 {
            check("startup_load", "Startup apps", "Performance", "Warning", format!("{} apps start with Windows. Turning some off in Startup speeds up sign-in.", enabled), true)
        } else {
            check("startup_load", "Startup apps", "Performance", "Optimal", format!("{} apps start with Windows.", enabled), false)
        });

        // Recycle Bin.
        if let Some((bytes, items)) = crate::platform::shell::recycle_bin_info() {
            let gb = bytes as f64 / 1024f64.powi(3);
            out.push(if gb >= 1.0 {
                check("recycle_bin", "Recycle Bin", "Storage", "Good", format!("{} items use {:.1} GB. You can empty it from Maintenance.", items, gb), true)
            } else {
                check("recycle_bin", "Recycle Bin", "Storage", "Optimal", format!("{} items ({:.0} MB).", items, bytes as f64 / 1024f64.powi(2)), false)
            });
        }

        // Power source.
        if let Some(true) = crate::platform::power::on_battery() {
            out.push(check("power_source", "Power source", "Power", "Good", "Running on battery. Windows limits performance to save power; plug in for gaming.".into(), false));
        }

        out
    }
}
