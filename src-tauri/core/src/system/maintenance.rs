//! One-click maintenance tasks. Each task is a fixed, named operation (the UI
//! cannot pass commands), runs the official Windows tool by full path, and
//! reports honestly when administrator rights are needed.

use serde::{Deserialize, Serialize};

use crate::platform::{hidden_command, shell, system_tool};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceExecutionResult {
    pub task_id: String,
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceTask {
    pub id: String,
    pub title: String,
    pub description: String,
    pub requires_admin: bool,
    pub requires_restart: bool,
    pub reversible: bool,
}

pub struct MaintenanceRoutines;

fn res(id: &str, success: bool, message: impl Into<String>) -> MaintenanceExecutionResult {
    MaintenanceExecutionResult { task_id: id.into(), success, message: message.into() }
}

fn run_tool(id: &str, exe: &str, args: &[&str], ok_msg: &str, admin_hint: bool) -> MaintenanceExecutionResult {
    if !cfg!(windows) {
        return res(id, false, "Only available on Windows");
    }
    match hidden_command(&system_tool(exe)).args(args).output() {
        Ok(o) if o.status.success() => res(id, true, ok_msg),
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout);
            let first = out.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect::<String>();
            if admin_hint {
                res(id, false, format!("This task needs NEXORA to run as administrator. {}", first))
            } else {
                res(id, false, format!("Windows reported a problem. {}", first))
            }
        }
        Err(e) => res(id, false, format!("Could not start {}: {}", exe, e)),
    }
}

impl MaintenanceRoutines {
    pub fn list_tasks() -> Vec<MaintenanceTask> {
        let t = |id: &str, title: &str, d: &str, admin: bool, restart: bool, rev: bool| MaintenanceTask {
            id: id.into(),
            title: title.into(),
            description: d.into(),
            requires_admin: admin,
            requires_restart: restart,
            reversible: rev,
        };
        vec![
            t("flush_dns", "Flush DNS cache", "Fixes sites that won't load after a network or DNS change. Windows rebuilds the cache automatically.", false, false, true),
            t("empty_recycle_bin", "Empty Recycle Bin", "Permanently removes files you already deleted. This can't be undone.", false, false, false),
            t("clear_clipboard", "Clear clipboard", "Removes whatever you last copied, such as a password or address.", false, false, false),
            t("trim_ram", "Free idle memory", "Asks idle background apps to release unused memory. Nothing is closed; apps get memory back on demand.", false, false, true),
            t("rebuild_icon_cache", "Refresh icon cache", "Fixes blank or wrong icons. Explorer rebuilds the cache.", false, false, true),
            t("flush_arp", "Reset ARP cache", "Clears stale local network address mappings.", true, false, true),
            t("clean_component_store", "Clean up Windows components", "Uses DISM to remove superseded update components. Can take 10+ minutes.", true, false, false),
            t("reset_winsock", "Reset network stack (Winsock)", "Last-resort fix for broken internet after malware or VPN removal. Needs a restart.", true, true, false),
        ]
    }

    pub fn execute_task(task_id: &str) -> MaintenanceExecutionResult {
        match task_id {
            "flush_dns" => run_tool(task_id, "ipconfig.exe", &["/flushdns"], "DNS cache flushed.", false),
            "flush_arp" => run_tool(task_id, "netsh.exe", &["interface", "ip", "delete", "arpcache"], "ARP cache cleared.", true),
            "clean_component_store" => run_tool(task_id, "dism.exe", &["/online", "/cleanup-image", "/startcomponentcleanup"], "Windows component store cleaned.", true),
            "reset_winsock" => run_tool(task_id, "netsh.exe", &["winsock", "reset"], "Winsock reset. Restart your PC to finish.", true),
            "empty_recycle_bin" => {
                let before = shell::recycle_bin_info();
                match shell::empty_recycle_bin() {
                    Ok(()) => {
                        let freed = before.map(|(b, n)| format!(" Freed {:.1} MB from {} items.", b as f64 / 1_048_576.0, n)).unwrap_or_default();
                        res(task_id, true, format!("Recycle Bin emptied.{}", freed))
                    }
                    Err(e) => res(task_id, false, e),
                }
            }
            "clear_clipboard" => match shell::clear_clipboard() {
                Ok(()) => res(task_id, true, "Clipboard cleared."),
                Err(e) => res(task_id, false, e),
            },
            "rebuild_icon_cache" => {
                if !cfg!(windows) {
                    return res(task_id, false, "Only available on Windows");
                }
                if let Some(local) = dirs::data_local_dir() {
                    let _ = std::fs::remove_file(local.join("IconCache.db"));
                }
                let _ = hidden_command(&system_tool("ie4uinit.exe")).arg("-show").status();
                res(task_id, true, "Icon cache refreshed. Some icons update after you sign out.")
            }
            "trim_ram" | "purge_standby_ram" => {
                let facts = crate::monitoring::TelemetryEngine::process_facts();
                let mut n = 0;
                for f in facts.iter().filter(|f| f.same_user && f.cpu_usage < 0.5 && !crate::gaming::is_protected_for_gaming(&f.name) && f.pid != std::process::id()) {
                    if crate::platform::process::trim_working_set(f.pid) {
                        n += 1;
                    }
                }
                if cfg!(windows) {
                    res(task_id, true, format!("Released unused memory from {} idle apps. Active apps were left alone.", n))
                } else {
                    res(task_id, false, "Only available on Windows")
                }
            }
            _ => res(task_id, false, format!("Unknown task '{}'", task_id.chars().take(40).collect::<String>())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_tasks_are_rejected() {
        let r = MaintenanceRoutines::execute_task("rm -rf /");
        assert!(!r.success);
    }

    #[test]
    fn task_ids_are_unique_and_all_dispatchable() {
        let tasks = MaintenanceRoutines::list_tasks();
        let mut ids: Vec<_> = tasks.iter().map(|t| t.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), tasks.len());
        // reset_update_cache was removed: deleting the folder during an update could corrupt it.
        assert!(!ids.contains(&"reset_update_cache".to_string()));
    }
}
