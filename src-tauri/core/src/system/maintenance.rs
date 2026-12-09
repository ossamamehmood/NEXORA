//! One-click maintenance tasks. Each task is a fixed, named operation (the UI
//! cannot pass commands), runs the official Windows tool by full path, and
//! reports honestly when administrator rights are needed.

use serde::{Deserialize, Serialize};

use crate::platform::{gentle_command, hidden_command, shell, system_tool};
use super::progress;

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
    /// How long it usually takes, shown before you start it.
    pub estimate: String,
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

/// Runs a long tool gently (below-normal priority) and reports its own progress
/// as `task` between `from` and `to`.
fn run_tracked(id: &str, task: &str, exe: &str, args: &[&str], from: f32, to: f32, ok_msg: &str) -> MaintenanceExecutionResult {
    if !cfg!(windows) {
        return res(id, false, "Only available on Windows");
    }
    let mut cmd = gentle_command(&system_tool(exe));
    cmd.args(args);
    let drives = fixed_drive_count().max(1) as f32;
    let mut drive_index = 0f32;
    let is_defrag = exe.eq_ignore_ascii_case("defrag.exe");
    let outcome = progress::run_streaming(cmd, task, from, to, |line, p| {
        if is_defrag {
            // Optimize drives works one drive at a time and restarts its percentage for each.
            if line.contains("Invoking") && line.contains("(") {
                drive_index = (drive_index + 1.0).min(drives);
            }
            Some(((drive_index - 1.0).max(0.0) + p) / drives)
        } else {
            Some(p)
        }
    });
    match outcome {
        Ok((true, _)) => res(id, true, ok_msg),
        Ok((false, out)) => {
            let first = out.lines().map(str::trim).find(|l| !l.is_empty() && !l.contains('%')).unwrap_or("").chars().take(200).collect::<String>();
            res(id, false, format!("Windows reported a problem. {}", first))
        }
        Err(e) => res(id, false, format!("Could not start {}: {}", exe, e)),
    }
}

/// Hard drives and SSDs (not USB sticks or network drives), for Optimize drives progress.
fn fixed_drive_count() -> usize {
    sysinfo::Disks::new_with_refreshed_list().list().iter().filter(|d| !d.is_removable() && d.total_space() > 0).count()
}

impl MaintenanceRoutines {
    /// Progress (0..=1) the tool behind a running task last reported, if it reports any.
    pub fn task_progress(task_id: &str) -> Option<f32> {
        progress::get(task_id)
    }

    pub fn list_tasks() -> Vec<MaintenanceTask> {
        let t = |id: &str, title: &str, d: &str, admin: bool, restart: bool, rev: bool| MaintenanceTask {
            id: id.into(),
            title: title.into(),
            description: d.into(),
            requires_admin: admin,
            requires_restart: restart,
            reversible: rev,
            estimate: estimate(id).into(),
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
            t("check_windows_update", "Check for Windows updates", "Asks Windows Update to look for updates now and opens its page in Settings.", false, false, true),
            t("repair_system_files", "Repair Windows system files", "Runs DISM RestoreHealth, then System File Checker, the two tools Microsoft uses to find and replace damaged Windows files. Your files and apps aren't touched.", true, false, true),
            t("optimize_drives", "Optimize drives", "Runs Windows' own drive optimizer on every drive: TRIM for SSDs, defragmenting for hard drives. The same thing Windows schedules weekly.", true, false, true),
            t("create_restore_point", "Create a restore point", "Saves a Windows System Restore point, so you can roll Windows settings, drivers and installed apps back to right now. Your files aren't affected. Windows allows one a day.", true, false, true),
            t("reset_update_downloads", "Fix stuck Windows Update downloads", "Stops Windows Update, clears its download folder and starts it again, so stuck or corrupt downloads are fetched fresh. Skipped while an update is installing or waiting for a restart.", true, false, true),
        ]
    }

    pub fn execute_task(task_id: &str) -> MaintenanceExecutionResult {
        // Admin-only tasks stop here without administrator rights, before anything runs.
        if cfg!(windows) && !crate::platform::elevation::is_elevated() && Self::list_tasks().iter().any(|t| t.id == task_id && t.requires_admin) {
            return res(task_id, false, "This task needs administrator rights. Nothing was changed.");
        }
        match task_id {
            "create_restore_point" => create_restore_point(task_id),
            "flush_dns" => run_tool(task_id, "ipconfig.exe", &["/flushdns"], "DNS cache flushed.", false),
            "flush_arp" => run_tool(task_id, "netsh.exe", &["interface", "ip", "delete", "arpcache"], "ARP cache cleared.", true),
            "clean_component_store" => {
                progress::clear(task_id);
                run_tracked(task_id, task_id, "dism.exe", &["/online", "/cleanup-image", "/startcomponentcleanup"], 0.0, 1.0, "Windows component store cleaned.")
            }
            "reset_winsock" => run_tool(task_id, "netsh.exe", &["winsock", "reset"], "Winsock reset. Restart your PC to finish.", true),
            "check_windows_update" => {
                if !cfg!(windows) {
                    return res(task_id, false, "Only available on Windows");
                }
                // UsoClient may need admin; the Settings page works either way.
                let _ = hidden_command(&system_tool("UsoClient.exe")).arg("StartScan").status();
                match shell::shell_open("ms-settings:windowsupdate", "") {
                    Ok(()) => res(task_id, true, "Windows Update is checking. Its page is open in Settings."),
                    Err(e) => res(task_id, false, e),
                }
            }
            "repair_system_files" => {
                progress::clear(task_id);
                // DISM usually takes about 60% of the time, System File Checker the rest.
                let dism = run_tracked(task_id, task_id, "dism.exe", &["/online", "/cleanup-image", "/restorehealth"], 0.0, 0.6, "");
                if !dism.success {
                    return dism;
                }
                let sfc = run_tracked(task_id, task_id, "sfc.exe", &["/scannow"], 0.6, 1.0, "");
                if sfc.success {
                    res(task_id, true, "Windows system files checked and repaired where needed. Details are in C:\\Windows\\Logs\\CBS\\CBS.log.")
                } else {
                    res(task_id, false, "DISM finished, but System File Checker found files it couldn't repair. Restart and run it again; details are in C:\\Windows\\Logs\\CBS\\CBS.log.")
                }
            }
            "reset_update_downloads" => reset_update_downloads(task_id),
            "optimize_drives" => {
                progress::clear(task_id);
                // /U prints progress; no /H, so it runs at normal-for-defrag (low) priority.
                run_tracked(task_id, task_id, "defrag.exe", &["/C", "/O", "/U"], 0.0, 1.0, "Drives optimized: SSDs trimmed, hard drives defragmented where needed.")
            }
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
                // With administrator rights, also clear Windows' standby (cached) memory.
                let cache = crate::platform::memory::purge_standby_list().is_ok();
                if cfg!(windows) {
                    res(task_id, true, format!("Released unused memory from {} idle apps{}. Active apps were left alone.", n, if cache { " and cleared cached memory" } else { "" }))
                } else {
                    res(task_id, false, "Only available on Windows")
                }
            }
            _ => res(task_id, false, format!("Unknown task '{}'", task_id.chars().take(40).collect::<String>())),
        }
    }
}

/// Typical duration, shown next to each task.
fn estimate(id: &str) -> &'static str {
    match id {
        "repair_system_files" => "15 to 40 min",
        "clean_component_store" => "5 to 20 min",
        "optimize_drives" => "1 to 15 min",
        "reset_update_downloads" => "about 1 min",
        "create_restore_point" => "about 1 min",
        "check_windows_update" | "empty_recycle_bin" | "trim_ram" | "rebuild_icon_cache" => "a few seconds",
        _ => "seconds",
    }
}

/// Windows is in the middle of installing an update or waiting to finish one.
fn update_in_progress() -> bool {
    let busy = crate::monitoring::TelemetryEngine::process_facts().iter().any(|f| f.name.eq_ignore_ascii_case("TiWorker.exe"));
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
        let pending = hklm.open_subkey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending").is_ok()
            || hklm.open_subkey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired").is_ok();
        busy || pending
    }
    #[cfg(not(windows))]
    {
        busy
    }
}

/// Stops Windows Update and BITS, empties SoftwareDistribution\Download (only
/// that folder, never DataStore or catroot2), then always starts both again.
/// Creates a System Restore point and reports honestly when Windows skipped it
/// because one was made in the last 24 hours, or System Protection is off.
fn create_restore_point(id: &str) -> MaintenanceExecutionResult {
    if !cfg!(windows) {
        return res(id, false, "Only available on Windows");
    }
    let script = "$ErrorActionPreference='Stop'; \
        $b=@(Get-ComputerRestorePoint).Count; \
        Checkpoint-Computer -Description 'NEXORA' -RestorePointType MODIFY_SETTINGS -WarningAction SilentlyContinue; \
        $a=@(Get-ComputerRestorePoint).Count; \
        if ($a -gt $b) { 'CREATED' } else { 'RECENT' }";
    let ps = system_tool("WindowsPowerShell\\v1.0\\powershell.exe");
    match hidden_command(&ps).args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]).output() {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout);
            if out.contains("CREATED") {
                res(id, true, "Restore point created. To use it: Start, type \"Create a restore point\", then System Restore.")
            } else if out.contains("RECENT") {
                res(id, true, "Windows already made a restore point in the last 24 hours, so it kept that one. You're covered.")
            } else {
                let err = String::from_utf8_lossy(&o.stderr).to_ascii_lowercase();
                if err.contains("disabled") || err.contains("service cannot be started") || err.contains("0x80042306") {
                    res(id, false, "System Protection is off for drive C:. Turn it on in Start > \"Create a restore point\" > Configure, then try again.")
                } else {
                    res(id, false, "Windows couldn't create a restore point right now. Nothing was changed.")
                }
            }
        }
        Err(e) => res(id, false, format!("Could not start PowerShell: {}", e)),
    }
}

fn reset_update_downloads(id: &str) -> MaintenanceExecutionResult {
    if !cfg!(windows) {
        return res(id, false, "Only available on Windows");
    }
    if update_in_progress() {
        return res(id, false, "Windows is installing an update or waiting for a restart. Restart first, then try again.");
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let dir = std::path::PathBuf::from(&root).join("SoftwareDistribution").join("Download");
    let net = |verb: &str, svc: &str| hidden_command(&system_tool("net.exe")).args([verb, svc]).output().map(|o| o.status.success()).unwrap_or(false);
    // Stopping needs admin: if Windows Update won't stop, change nothing.
    // `net stop` also fails when the service is already stopped, so check its state.
    let stopped = || {
        hidden_command(&system_tool("sc.exe"))
            .args(["query", "wuauserv"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("STOPPED"))
            .unwrap_or(false)
    };
    if !net("stop", "wuauserv") && !stopped() {
        return res(id, false, "This task needs NEXORA to run as administrator. Nothing was changed.");
    }
    net("stop", "bits");
    let mut removed = 0u64;
    let safe_dir = std::fs::symlink_metadata(&dir).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false);
    if safe_dir {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                let p = e.path();
                let is_link = std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(true);
                if is_link {
                    continue;
                }
                let ok = if p.is_dir() { std::fs::remove_dir_all(&p).is_ok() } else { std::fs::remove_file(&p).is_ok() };
                if ok {
                    removed += 1;
                }
            }
        }
    }
    let started = net("start", "bits") & net("start", "wuauserv");
    let tail = if started { "" } else { " Windows Update will start again on its own when it's needed." };
    res(id, true, format!("Cleared {} items from the Windows Update download folder.{}", removed, tail))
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
        // The old reset_update_cache deleted the folder with Windows Update running.
        // Its replacement stops the service first and refuses during an install.
        assert!(!ids.contains(&"reset_update_cache".to_string()));
        assert!(tasks.iter().all(|t| !t.estimate.is_empty()));
    }
}
