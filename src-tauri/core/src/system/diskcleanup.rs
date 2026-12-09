//! Windows Disk Cleanup, driven by Windows itself. NEXORA marks the cleanup
//! handlers you picked (the same list Disk Cleanup's "Clean up system files"
//! shows), runs `cleanmgr /sagerun` out of sight as a one-off SYSTEM task, then
//! removes its marks and the task again. Windows does
//! the deleting, so it's exactly as safe as the built-in tool. Needs administrator rights.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::platform::{hidden_command, system_tool};

/// Our private "sageset" slot. Disk Cleanup reads `StateFlags0921` on each handler.
pub const SLOT: u32 = 921;
pub const FLAG: &str = "StateFlags0921";
pub const VOLUME_CACHES: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VolumeCaches";

/// Handlers NEXORA may turn on: (registry key, label, on by default, note).
/// Anything not on this list is never touched.
pub const HANDLERS: &[(&str, &str, bool, &str)] = &[
    ("Update Cleanup", "Windows Update cleanup", true, "Old versions of Windows components that newer updates replaced. You can't uninstall those older updates afterwards."),
    ("Temporary Setup Files", "Temporary setup files", true, "Files left behind by app and Windows setups."),
    ("Delivery Optimization Files", "Delivery Optimization files", true, "Update pieces your PC kept to share with other PCs. Windows downloads them again if needed."),
    ("Windows Upgrade Log Files", "Windows upgrade logs", true, "Logs from past Windows upgrades."),
    ("Setup Log Files", "Setup log files", true, "Logs Windows setup wrote."),
    ("System error minidump files", "Small crash dump files", true, "Small files saved after a blue screen."),
    ("System error memory dump files", "Full crash dump file", true, "The large MEMORY.DMP file saved after a blue screen."),
    ("Windows Error Reporting Files", "Windows error reports", true, "Problem reports Windows already handled."),
    ("Temporary Files", "Temporary files", true, "Temp files older than 7 days, as Disk Cleanup does."),
    ("Downloaded Program Files", "Downloaded program files", true, "Old ActiveX and Java applets from web pages."),
    ("Internet Cache Files", "Legacy internet cache", true, "Cache from Internet Explorer mode."),
    ("Old ChkDsk Files", "Old disk check fragments", true, "File fragments saved by old disk checks."),
    ("D3D Shader Cache", "DirectX shader cache", false, "Games rebuild shaders on next launch and may stutter briefly."),
    ("Thumbnail Cache", "Thumbnails", false, "Explorer rebuilds thumbnails when you open folders."),
    ("Feedback Hub Archive log files", "Feedback Hub logs", true, "Logs attached to past feedback."),
    ("Diagnostic Data Viewer database files", "Diagnostic Data Viewer data", true, "Data used only by the Diagnostic Data Viewer app."),
    ("RetailDemo Offline Content", "Store demo content", true, "Shop display mode content. Not used on personal PCs."),
    ("Temporary Windows installation files", "Temporary Windows installation files", true, "Leftovers from Windows feature updates."),
    ("Upgrade Discarded Files", "Discarded upgrade files", true, "Files a Windows upgrade set aside."),
    ("Previous Installations", "Previous Windows installation (Windows.old)", false, "Removes the option to go back to your previous version of Windows. Only pick this once you're happy with the update."),
    ("Windows ESD installation files", "Windows reset files (ESD)", false, "Used by Settings > Recovery > Reset this PC on some PCs. Reset can still download Windows from the cloud."),
    ("Device Driver Packages", "Old driver versions", false, "Older copies of drivers. Current drivers stay, but you can't roll back to older ones."),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupHandler {
    pub id: String,
    pub label: String,
    pub note: String,
    pub default_on: bool,
    /// Size NEXORA could measure itself; `None` means Windows works it out when it runs.
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskCleanupResult {
    pub success: bool,
    pub freed_bytes: u64,
    pub message: String,
}

pub fn allowed(id: &str) -> bool {
    HANDLERS.iter().any(|h| h.0 == id)
}

fn windir() -> PathBuf {
    PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
}

fn system_drive() -> PathBuf {
    PathBuf::from(format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())))
}

/// Total size of a folder, not following links, stopping after `limit` entries.
pub fn folder_size(p: &Path, limit: usize) -> u64 {
    walkdir::WalkDir::new(p)
        .follow_links(false)
        .into_iter()
        .take(limit)
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

fn measured(id: &str) -> Option<u64> {
    let w = windir();
    let d = system_drive();
    let sum = |paths: Vec<PathBuf>| -> Option<u64> {
        let s: u64 = paths.iter().filter(|p| p.exists()).map(|p| folder_size(p, 400_000)).sum();
        Some(s)
    };
    match id {
        "Previous Installations" => sum(vec![d.join("Windows.old")]),
        "Temporary Windows installation files" => sum(vec![d.join("$Windows.~BT"), d.join("$Windows.~WS")]),
        "Delivery Optimization Files" => sum(vec![w.join("ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache")]),
        "System error memory dump files" => Some(std::fs::metadata(w.join("MEMORY.DMP")).map(|m| m.len()).unwrap_or(0)),
        "System error minidump files" => sum(vec![w.join("Minidump")]),
        "Downloaded Program Files" => sum(vec![w.join("Downloaded Program Files")]),
        "Windows ESD installation files" => sum(vec![d.join("ESD")]),
        _ => None,
    }
}

/// Handlers available on this PC, in NEXORA's order, with sizes where measurable.
pub fn list() -> Vec<CleanupHandler> {
    let present = present_handlers();
    HANDLERS
        .iter()
        .filter(|h| present.as_ref().map(|p| p.iter().any(|x| x.eq_ignore_ascii_case(h.0))).unwrap_or(true))
        .map(|h| CleanupHandler { id: h.0.into(), label: h.1.into(), note: h.3.into(), default_on: h.2, size_bytes: measured(h.0) })
        .filter(|h| h.size_bytes != Some(0) || h.default_on)
        .collect()
}

/// Handler key names registered on this PC (`None` off Windows).
fn present_handlers() -> Option<Vec<String>> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
        let k = hklm.open_subkey(VOLUME_CACHES).ok()?;
        Some(k.enum_keys().filter_map(|x| x.ok()).collect())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Free bytes on the Windows drive.
/// Free and total space on the Windows drive.
pub fn system_drive_space() -> (u64, u64) {
    let drive = system_drive().to_string_lossy().to_ascii_lowercase();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .find(|d| d.mount_point().to_string_lossy().to_ascii_lowercase() == drive)
        .map(|d| (d.available_space(), d.total_space()))
        .unwrap_or((0, 0))
}

pub fn free_space() -> u64 {
    let drive = system_drive().to_string_lossy().to_ascii_lowercase();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .find(|d| d.mount_point().to_string_lossy().to_ascii_lowercase() == drive)
        .map(|d| d.available_space())
        .unwrap_or(0)
}

/// Removes our marks from every handler, whatever happened before.
#[cfg(windows)]
fn clear_marks() {
    use winreg::enums::*;
    let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(root) = hklm.open_subkey(VOLUME_CACHES) {
        for name in root.enum_keys().filter_map(|x| x.ok()) {
            if let Ok(k) = root.open_subkey_with_flags(&name, KEY_READ | KEY_SET_VALUE) {
                let _ = k.delete_value(FLAG);
            }
        }
    }
}

const HIDDEN_TASK: &str = "NEXORA\\Disk cleanup";

fn cleanmgr_running() -> bool {
    crate::monitoring::TelemetryEngine::process_facts().iter().any(|f| f.name.eq_ignore_ascii_case("cleanmgr.exe"))
}

/// Runs `cleanmgr /sagerun` as a one-off SYSTEM task (no window anywhere on the
/// desktop), waits for it to finish (at most 90 minutes) and deletes the task.
#[cfg(windows)]
fn run_hidden(drive: &str) -> Result<(), String> {
    let schtasks = system_tool("schtasks.exe");
    let tr = format!("\"{}\" /sagerun:{} /d {}", system_tool("cleanmgr.exe"), SLOT, drive);
    let created = hidden_command(&schtasks)
        .args(["/Create", "/TN", HIDDEN_TASK, "/TR", tr.as_str(), "/SC", "ONCE", "/ST", "00:00", "/RU", "SYSTEM", "/RL", "HIGHEST", "/F"])
        .output()
        .map_err(|e| e.to_string())?;
    if !created.status.success() {
        return Err("Task Scheduler refused".into());
    }
    let ran = hidden_command(&schtasks).args(["/Run", "/TN", HIDDEN_TASK]).output();
    let result = match ran {
        Ok(o) if o.status.success() => {
            // Wait for Disk Cleanup to appear, then to finish.
            let start = std::time::Instant::now();
            while !cleanmgr_running() && start.elapsed().as_secs() < 30 {
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            while cleanmgr_running() && start.elapsed().as_secs() < 90 * 60 {
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            Ok(())
        }
        _ => Err("Task Scheduler couldn't start Disk Cleanup".to_string()),
    };
    let _ = hidden_command(&schtasks).args(["/Delete", "/TN", HIDDEN_TASK, "/F"]).output();
    result
}

/// Runs Windows Disk Cleanup for the chosen handlers. Must run as administrator.
pub fn run(ids: &[String]) -> DiskCleanupResult {
    let fail = |m: &str| DiskCleanupResult { success: false, freed_bytes: 0, message: m.into() };
    if ids.is_empty() {
        return fail("Pick at least one item.");
    }
    if let Some(bad) = ids.iter().find(|i| !allowed(i)) {
        return fail(&format!("\"{}\" isn't on NEXORA's list, so nothing was run.", bad));
    }
    #[cfg(windows)]
    {
        use winreg::enums::*;
        if !crate::platform::elevation::is_elevated() {
            return fail("Windows Disk Cleanup needs administrator rights. Nothing was changed.");
        }
        let before = free_space();
        clear_marks();
        let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
        let root = match hklm.open_subkey(VOLUME_CACHES) {
            Ok(r) => r,
            Err(_) => return fail("Windows Disk Cleanup isn't available on this PC."),
        };
        let mut marked = 0;
        for id in ids {
            if let Ok(k) = root.open_subkey_with_flags(id, KEY_READ | KEY_SET_VALUE) {
                if k.set_value(FLAG, &2u32).is_ok() {
                    marked += 1;
                }
            }
        }
        if marked == 0 {
            clear_marks();
            return fail("None of those items exist on this PC.");
        }
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        // Run Disk Cleanup out of sight: as a one-off SYSTEM task it has no window on
        // your desktop. If Task Scheduler refuses, run it directly instead.
        let status = match run_hidden(&drive) {
            Ok(()) => Ok(()),
            Err(_) => hidden_command(&system_tool("cleanmgr.exe")).args([format!("/sagerun:{}", SLOT), "/d".into(), drive]).status().map(|_| ()),
        };
        clear_marks();
        let after = free_space();
        let freed = after.saturating_sub(before);
        match status {
            Ok(_) => DiskCleanupResult { success: true, freed_bytes: freed, message: "Windows Disk Cleanup finished.".into() },
            Err(e) => DiskCleanupResult { success: false, freed_bytes: freed, message: format!("Couldn't start Disk Cleanup: {}", e) },
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (hidden_command, system_tool, cleanmgr_running, HIDDEN_TASK);
        fail("Only available on Windows.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_handlers_are_allowed() {
        assert!(allowed("Update Cleanup"));
        assert!(!allowed("Recycle Bin"), "NEXORA empties the Recycle Bin itself, with a prompt");
        assert!(!allowed("..\\..\\Run"));
        let r = run(&["Something Else".into()]);
        assert!(!r.success);
        assert!(run(&[]).message.contains("Pick"));
    }

    #[test]
    fn risky_handlers_are_off_by_default() {
        for id in ["Previous Installations", "Windows ESD installation files", "Device Driver Packages"] {
            let h = HANDLERS.iter().find(|h| h.0 == id).unwrap();
            assert!(!h.2, "{} must be opt-in", id);
        }
    }

    #[test]
    fn folder_size_counts_files() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a"), vec![0u8; 1000]).unwrap();
        std::fs::create_dir(d.path().join("s")).unwrap();
        std::fs::write(d.path().join("s").join("b"), vec![0u8; 24]).unwrap();
        assert_eq!(folder_size(d.path(), 100), 1024);
    }
}
