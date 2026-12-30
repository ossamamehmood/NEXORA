//! Tauri command layer. Commands only validate input and forward to
//! `nexora-core`; slow work runs on a blocking thread so the window never freezes.

use std::path::Path;
use std::sync::Arc;

use nexora_core::cleaner::{winapp2, CleanProgress, CleanResult, CleanerEngine, CleanerRule, CleanerService, ScanSummary};
use std::sync::atomic::Ordering;
use nexora_core::gaming::{BackgroundAppCandidate, DetectedGame, GameProfile, GamingEngine, GamingModeState};
use nexora_core::monitoring::{ProcessItem, ProcessMonitor, RealtimeMetrics};
use nexora_core::storage::{
    AppDatabase, AppSettings, BetaFeedbackRecord, ClutterScan, ClutterService, CleanLog, DiskAnalysisResult, DuplicateFinder, DuplicateScanResult, DuplicateService, RecycleResult,
    PurgeSummary, QuarantineRecord, SanitizedDiagnosticBundle, ScanLog, StorageAnalyzer,
};
use nexora_core::system::{
    known_folders, protection, updates, AppUpdate, ProtectionStatus, ApplicationManager, KnownFolder, DiagnosticCheckResult, DiagnosticsEngine, InstalledApp, MaintenanceExecutionResult,
    MaintenanceRoutines, MaintenanceTask, StartupEntry, StartupManager, SystemInfoProvider, SystemOverview,
};
use nexora_core::gaming::fps::{self, FpsStore, Measurement};
use nexora_core::platform::elevation::{self, LaunchIntent};
use nexora_core::system::schedule;
use nexora_core::system::diskcleanup::{self, CleanupHandler, DiskCleanupResult};
use nexora_core::system::drivers::{self, DriverInstallResult, DriverUpdate};
use serde::Serialize;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

pub type Db = Arc<AppDatabase>;
pub type Cleaner = Arc<CleanerService>;
pub type Dupes = Arc<DuplicateService>;
pub type Clutter = Arc<ClutterService>;
pub type Shortcuts = Arc<nexora_core::storage::shortcuts::ShortcutService>;

/// Heavy disk work (scans, cleanups, duplicate search): runs in Windows' background
/// mode so it uses only spare CPU and disk time and never makes the PC feel slow.
async fn gentle<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    blocking(move || {
        let _bg = nexora_core::platform::process::BackgroundMode::enter();
        f()
    })
    .await
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("Background task failed: {}", e))
}

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

fn require_local_dir(p: &str) -> Result<(), String> {
    let path = Path::new(p);
    if p.trim().is_empty() || !path.is_absolute() {
        return Err("Choose a full folder path, for example C:\\Users\\you\\Videos".into());
    }
    if !path.is_dir() {
        return Err("That folder doesn't exist".into());
    }
    Ok(())
}

// ---------------- System ----------------

#[tauri::command]
pub async fn get_system_overview() -> Result<SystemOverview, String> {
    blocking(SystemInfoProvider::get_system_overview).await
}

#[tauri::command]
pub fn get_realtime_metrics() -> RealtimeMetrics {
    ProcessMonitor::get_realtime_metrics()
}

#[tauri::command]
pub async fn get_processes() -> Result<Vec<ProcessItem>, String> {
    blocking(ProcessMonitor::get_processes).await
}

#[tauri::command]
pub fn terminate_process(pid: u32, name: Option<String>) -> Result<bool, String> {
    ProcessMonitor::terminate_process(pid, name.as_deref())
}

#[tauri::command]
pub async fn run_system_diagnostics() -> Result<Vec<DiagnosticCheckResult>, String> {
    blocking(DiagnosticsEngine::run_diagnostics).await
}

#[derive(Serialize)]
pub struct RecycleBinInfo {
    pub bytes: u64,
    pub items: u64,
}

#[tauri::command]
pub fn get_recycle_bin_info() -> Option<RecycleBinInfo> {
    nexora_core::platform::shell::recycle_bin_info().map(|(bytes, items)| RecycleBinInfo { bytes, items })
}

#[tauri::command]
pub fn get_app_version() -> String {
    nexora_core::APP_VERSION.to_string()
}

// ---------------- Updates ----------------

/// Checks GitHub for a newer release. `None` means you're up to date.
#[tauri::command]
pub async fn check_for_update() -> Result<Option<nexora_core::update::UpdateInfo>, String> {
    let found = blocking(|| nexora_core::update::check(nexora_core::APP_VERSION)).await??;
    if let Ok(mut last) = LAST_UPDATE.lock() {
        *last = found.clone();
    }
    Ok(found)
}

/// The update NEXORA itself found on GitHub. Installing always uses this copy,
/// never the one the page sends back.
static LAST_UPDATE: Mutex<Option<nexora_core::update::UpdateInfo>> = Mutex::new(None);

#[derive(Clone, serde::Serialize)]
struct UpdateProgress {
    done: u64,
    total: u64,
}

/// Downloads and verifies the update, starts its installer and closes NEXORA
/// (which also restores anything Game Mode changed).
#[tauri::command]
pub async fn install_update(app: AppHandle, info: nexora_core::update::UpdateInfo) -> Result<(), String> {
    if !nexora_core::update::installed_with_setup() {
        return Err("This copy wasn't installed with NEXORA's setup (portable or MSI), so it can't update itself. Download the new version from GitHub.".into());
    }
    // The page only says which version it means; the details come from NEXORA's own check.
    let info = LAST_UPDATE
        .lock()
        .ok()
        .and_then(|l| l.clone())
        .filter(|l| l.version == info.version)
        .ok_or("Check for updates again, then install.")?;
    let emitter = app.clone();
    let path = blocking(move || {
        let dir = std::env::temp_dir().join("NEXORA-update");
        let mut last = 0u64;
        nexora_core::update::download(&info, &dir, &mut |done, total| {
            // About 100 events per download at most.
            if done == total || done - last >= total / 100 {
                last = done;
                let _ = emitter.emit("update-progress", UpdateProgress { done, total });
            }
        })
    })
    .await??;
    nexora_core::update::launch_installer(&path)?;
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio_sleep_ms(600).await;
        handle.exit(0);
    });
    Ok(())
}

async fn tokio_sleep_ms(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_millis(ms))).await;
}

// ---------------- Cleaner ----------------

#[tauri::command]
pub async fn get_cleaner_rules(db: State<'_, Db>) -> Result<Vec<CleanerRule>, String> {
    let community = db.get_settings().community_rules;
    blocking(move || CleanerRule::all_rules(community)).await
}

#[derive(Serialize)]
pub struct CommunityInfo {
    pub bundled_entries: usize,
    pub source: &'static str,
    pub license: &'static str,
}

#[tauri::command]
pub async fn get_community_info() -> Result<CommunityInfo, String> {
    blocking(|| CommunityInfo {
        bundled_entries: winapp2::bundled_entry_count(),
        source: "https://github.com/MoscaDotTo/Winapp2",
        license: "CC BY-SA 4.0",
    })
    .await
}

/// Scans built-in rules. `rule_ids = None` scans every rule.
#[tauri::command]
pub async fn scan_cleaner(app: AppHandle, rule_ids: Option<Vec<String>>, db: State<'_, Db>, cleaner: State<'_, Cleaner>) -> Result<ScanSummary, String> {
    let db = db.inner().clone();
    let cleaner = cleaner.inner().clone();
    gentle(move || {
        let mut rules = CleanerRule::all_rules(db.get_settings().community_rules);
        if let Some(ids) = rule_ids {
            rules.retain(|r| ids.contains(&r.id));
        }
        // Progress after each rule, so the UI can show what's done and how long is left.
        let (summary, session) = CleanerEngine::scan_with_progress(&rules, &db.get_exclusions(), &mut |p| {
            let _ = app.emit("scan-progress", p);
        });
        cleaner.store(session);
        db.add_scan_log(ScanLog {
            id: summary.scan_id.clone(),
            timestamp: now(),
            total_files: summary.total_files,
            total_bytes: summary.total_bytes,
            duration_ms: summary.scan_duration_ms,
        });
        summary
    })
    .await
}

/// Writes a cleanup to History and its restorable files to Quarantine.
pub fn record_clean(db: &AppDatabase, result: &CleanResult) {
    db.add_clean_log(CleanLog {
        id: uuid::Uuid::new_v4().to_string(),
        timestamp: now(),
        cleaned_files: result.cleaned_files,
        cleaned_bytes: result.cleaned_bytes,
        skipped_files: result.skipped_files,
        quarantine_id: result.quarantine_id.clone(),
    });
    let ts = now();
    db.add_quarantine_records(
        result
            .quarantined_items
            .iter()
            .map(|i| QuarantineRecord {
                id: i.id.clone(),
                original_path: i.original_path.clone(),
                quarantined_path: i.quarantined_path.clone(),
                file_size: i.file_size,
                timestamp: ts.clone(),
            })
            .collect(),
    );
}

/// Cleans and emits `clean-progress` events while it works. Stop with `cancel_clean`.
#[tauri::command]
pub async fn execute_cleaner(
    app: AppHandle,
    scan_id: String,
    rule_ids: Vec<String>,
    file_paths: Option<Vec<String>>,
    use_quarantine: bool,
    db: State<'_, Db>,
    cleaner: State<'_, Cleaner>,
) -> Result<CleanResult, String> {
    let db = db.inner().clone();
    let cleaner = cleaner.inner().clone();
    gentle(move || {
        let qroot = db.quarantine_root().to_path_buf();
        cleaner.cancel.store(false, Ordering::Relaxed);
        let result = cleaner.with_session(&scan_id, |s| {
            let mut emit = |p: &CleanProgress| {
                let _ = app.emit("clean-progress", p);
            };
            CleanerEngine::clean_with_progress(
                s,
                &rule_ids,
                &file_paths.unwrap_or_default(),
                if use_quarantine { Some(qroot.as_path()) } else { None },
                &mut emit,
                &cleaner.cancel,
            )
        })?;
        cleaner.clear();
        record_clean(&db, &result);
        Ok(result)
    })
    .await?
}

#[tauri::command]
pub fn cancel_clean(cleaner: State<'_, Cleaner>) {
    cleaner.cancel.store(true, Ordering::Relaxed);
}

// ---------------- Protection ----------------

#[tauri::command]
pub async fn get_protection_status() -> Result<ProtectionStatus, String> {
    blocking(protection::status).await
}

#[tauri::command]
pub async fn run_quick_scan() -> Result<String, String> {
    blocking(protection::quick_scan).await?
}

/// Microsoft Defender full scan of every fixed drive. Can take an hour or more.
#[tauri::command]
pub async fn run_full_scan() -> Result<String, String> {
    blocking(protection::full_scan).await?
}

#[tauri::command]
pub fn open_windows_security() -> Result<(), String> {
    protection::open_windows_security()
}

// ---------------- Clutter ----------------

#[tauri::command]
pub async fn find_clutter(clutter: State<'_, Clutter>) -> Result<ClutterScan, String> {
    let clutter = clutter.inner().clone();
    gentle(move || {
        let dir = dirs_downloads().ok_or("Your Downloads folder wasn't found")?;
        let scan = nexora_core::storage::clutter::find_installers(&dir);
        clutter.remember(&scan);
        Ok(scan)
    })
    .await?
}

#[tauri::command]
pub async fn recycle_clutter(paths: Vec<String>, clutter: State<'_, Clutter>) -> Result<RecycleResult, String> {
    let clutter = clutter.inner().clone();
    blocking(move || clutter.recycle(&paths)).await
}

/// Shortcuts on the Desktop and in the Start menu whose program or file is gone.
#[tauri::command]
pub async fn find_broken_shortcuts(shortcuts: State<'_, Shortcuts>) -> Result<nexora_core::storage::shortcuts::ShortcutScan, String> {
    let shortcuts = shortcuts.inner().clone();
    gentle(move || {
        let scan = nexora_core::storage::shortcuts::find();
        shortcuts.remember(&scan);
        scan
    })
    .await
}

/// Sends chosen broken shortcuts from the last scan to the Recycle Bin.
#[tauri::command]
pub async fn recycle_shortcuts(paths: Vec<String>, shortcuts: State<'_, Shortcuts>) -> Result<RecycleResult, String> {
    let shortcuts = shortcuts.inner().clone();
    blocking(move || shortcuts.recycle(&paths)).await
}

fn dirs_downloads() -> Option<std::path::PathBuf> {
    known_folders().into_iter().find(|f| f.id == "downloads").map(|f| std::path::PathBuf::from(f.path))
}

#[tauri::command]
pub fn get_quarantine_records(db: State<'_, Db>) -> Vec<QuarantineRecord> {
    db.get_quarantine_records()
}

// Restoring or deleting can move many files (or copy across drives), so both run
// off the main thread to keep the window responsive.
#[tauri::command]
pub async fn restore_quarantine_record(record_id: String, db: State<'_, Db>) -> Result<String, String> {
    let db = db.inner().clone();
    blocking(move || db.restore_quarantine_record(&record_id)).await?
}

/// Frees the disk space of restorable copies. `ids` None deletes every one.
/// Clean-up totals in History stay; only the restorable files go.
#[tauri::command]
pub async fn delete_quarantine_records(ids: Option<Vec<String>>, db: State<'_, Db>) -> Result<PurgeSummary, String> {
    let db = db.inner().clone();
    blocking(move || db.delete_quarantine_records(ids.as_deref())).await
}

#[tauri::command]
pub async fn delete_quarantine_record(record_id: String, db: State<'_, Db>) -> Result<(), String> {
    let db = db.inner().clone();
    blocking(move || db.delete_quarantine_record(&record_id)).await?
}

// ---------------- Storage ----------------

#[tauri::command]
pub async fn analyze_directory(target_path: String) -> Result<DiskAnalysisResult, String> {
    require_local_dir(&target_path)?;
    gentle(move || StorageAnalyzer::analyze(Path::new(&target_path))).await?
}

#[tauri::command]
pub async fn find_duplicates(target_path: String, dupes: State<'_, Dupes>) -> Result<DuplicateScanResult, String> {
    require_local_dir(&target_path)?;
    let dupes = dupes.inner().clone();
    gentle(move || {
        let r = DuplicateFinder::find_duplicates(Path::new(&target_path))?;
        dupes.remember(&r);
        Ok(r)
    })
    .await?
}

/// Moves chosen duplicate copies to the Recycle Bin (undoable from Explorer).
#[tauri::command]
pub async fn recycle_duplicates(paths: Vec<String>, dupes: State<'_, Dupes>) -> Result<RecycleResult, String> {
    if paths.len() > 10_000 {
        return Err("Too many files at once".into());
    }
    let dupes = dupes.inner().clone();
    blocking(move || dupes.recycle(&paths)).await
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    nexora_core::platform::shell::reveal_in_explorer(&path)
}

#[tauri::command]
pub fn get_known_folders() -> Vec<KnownFolder> {
    known_folders()
}

// ---------------- Startup, apps, updates, maintenance ----------------

#[tauri::command]
pub async fn get_startup_entries() -> Result<Vec<StartupEntry>, String> {
    blocking(StartupManager::get_startup_entries).await
}

#[tauri::command]
pub fn toggle_startup_entry(entry_id: String, enable: bool) -> Result<(), String> {
    StartupManager::toggle_entry(&entry_id, enable)
}

#[tauri::command]
pub async fn get_installed_applications() -> Result<Vec<InstalledApp>, String> {
    blocking(ApplicationManager::get_installed_applications).await
}

#[tauri::command]
pub fn uninstall_application(app_id: String) -> Result<String, String> {
    ApplicationManager::launch_uninstaller(&app_id)
}

// ---------------- Power plans ----------------

/// The power plans already on this PC, with the active one marked.
#[tauri::command]
pub async fn list_power_plans() -> Result<Vec<nexora_core::platform::power::PowerScheme>, String> {
    blocking(nexora_core::platform::power::list_schemes).await
}

/// Switches to one of the plans already on this PC. Nothing is created or edited.
#[tauri::command]
pub async fn set_power_plan(guid: String, gaming: State<'_, GamingEngine>) -> Result<(), String> {
    if gaming.get_state().is_enabled {
        return Err("Game Mode is managing the power plan right now. Turn it off first.".into());
    }
    blocking(move || {
        let plans = nexora_core::platform::power::list_schemes();
        if !plans.iter().any(|p| p.guid.eq_ignore_ascii_case(&guid)) {
            return Err("That power plan isn't on this PC.".to_string());
        }
        if nexora_core::platform::power::activate(&guid) {
            Ok(())
        } else {
            Err("Windows didn't switch the power plan. Your organisation may manage it.".to_string())
        }
    })
    .await?
}

// ---------------- Deep Uninstall ----------------

pub type Leftovers = Arc<nexora_core::system::leftovers::LeftoverService>;

fn registry_backup_dir() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("NEXORA").join("Registry backups")
}

/// Records what the app looks like, then opens its own uninstaller.
#[tauri::command]
pub async fn deep_uninstall_start(app_id: String, leftovers: State<'_, Leftovers>) -> Result<String, String> {
    let svc = leftovers.inner().clone();
    blocking(move || {
        let fp = ApplicationManager::fingerprint(&app_id)?;
        svc.remember(fp);
        ApplicationManager::launch_uninstaller(&app_id)
    })
    .await?
}

#[tauri::command]
pub async fn app_still_installed(app_id: String) -> Result<bool, String> {
    blocking(move || ApplicationManager::is_installed(&app_id)).await
}

/// Looks for what the app left behind. Refuses while it's still installed.
#[tauri::command]
pub async fn scan_leftovers(app_id: String, leftovers: State<'_, Leftovers>) -> Result<nexora_core::system::leftovers::LeftoverScan, String> {
    let svc = leftovers.inner().clone();
    gentle(move || {
        if ApplicationManager::is_installed(&app_id) {
            return Err("The app is still installed. Finish its uninstaller first.".to_string());
        }
        let fp = svc.fingerprint(&app_id).ok_or("Start Deep Uninstall from the app's row first.")?;
        let (paths, names) = ApplicationManager::in_use();
        Ok(svc.scan(&fp, &nexora_core::system::leftovers::default_roots(), &paths, &names))
    })
    .await?
}

#[tauri::command]
pub async fn remove_leftovers(app_id: String, ids: Vec<String>, leftovers: State<'_, Leftovers>) -> Result<nexora_core::system::leftovers::LeftoverResult, String> {
    let svc = leftovers.inner().clone();
    blocking(move || svc.remove(&app_id, &ids, &registry_backup_dir())).await
}

#[tauri::command]
pub fn open_registry_backups() -> Result<(), String> {
    let dir = registry_backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    nexora_core::platform::shell::shell_open(&dir.to_string_lossy(), "")
}

#[tauri::command]
pub async fn list_app_updates() -> Result<Vec<AppUpdate>, String> {
    blocking(updates::list_updates).await?
}

#[tauri::command]
pub async fn upgrade_app(package_id: String) -> Result<String, String> {
    blocking(move || updates::upgrade(&package_id)).await?
}

#[tauri::command]
pub fn list_maintenance_tasks() -> Vec<MaintenanceTask> {
    MaintenanceRoutines::list_tasks()
}

#[tauri::command]
pub async fn execute_maintenance_task(task_id: String) -> Result<MaintenanceExecutionResult, String> {
    blocking(move || MaintenanceRoutines::execute_task(&task_id)).await
}

/// Progress (0..=1) the Windows tool behind a running task reports, if any.
#[tauri::command]
pub fn task_progress(task_id: String) -> Option<f32> {
    MaintenanceRoutines::task_progress(&task_id)
}

/// Opens a Windows Settings page. Only these fixed pages can be opened.
#[tauri::command]
pub fn open_windows_settings(page: String) -> Result<(), String> {
    let uri = match page.as_str() {
        "display" => "ms-settings:display",
        "batterysaver" => "ms-settings:batterysaver",
        "powersleep" => "ms-settings:powersleep",
        _ => return Err("That Settings page isn't on NEXORA's list.".into()),
    };
    nexora_core::platform::shell::shell_open(uri, "")
}

/// Live battery state (cheap; safe to poll).
#[tauri::command]
pub fn battery_status() -> nexora_core::system::battery::BatteryStatus {
    nexora_core::system::battery::status()
}

/// Bluetooth and controller batteries, switchable devices and USB drives.
#[tauri::command]
pub async fn devices_snapshot() -> Result<nexora_core::system::devices::DevicesSnapshot, String> {
    blocking(nexora_core::system::devices::snapshot).await
}

/// Plain-text list of the HID devices Windows reports, for a "my device isn't listed" report.
#[tauri::command]
pub async fn devices_hid_report() -> Result<String, String> {
    blocking(nexora_core::system::hid::list_report).await
}

/// Switches one allow-listed device on or off (needs administrator rights).
#[tauri::command]
pub async fn device_set_enabled(id: String, enabled: bool) -> Result<(), String> {
    blocking(move || nexora_core::system::devices::set_enabled(&id, enabled)).await?
}

/// Safely ejects a USB drive.
#[tauri::command]
pub async fn device_eject(letter: String) -> Result<(), String> {
    blocking(move || nexora_core::system::devices::eject(&letter)).await?
}

/// Battery health from Windows' battery report (cached for 10 minutes).
#[tauri::command]
pub async fn battery_health() -> Result<Option<nexora_core::system::battery::BatteryHealth>, String> {
    blocking(nexora_core::system::battery::health).await
}

/// Free space on the Windows drive, for live Disk Cleanup progress.
#[tauri::command]
pub async fn system_drive_free() -> Result<u64, String> {
    blocking(nexora_core::system::diskcleanup::free_space).await
}

// ---------------- Settings & history ----------------

#[tauri::command]
pub fn get_app_settings(db: State<'_, Db>) -> AppSettings {
    db.get_settings()
}

#[tauri::command]
pub async fn save_app_settings(app: tauri::AppHandle, settings: AppSettings, db: State<'_, Db>, gaming: State<'_, GamingEngine>, throttle: State<'_, nexora_core::system::throttle::Throttle>) -> Result<AppSettings, String> {
    let before = db.get_settings();
    let care_changed = before.weekly_care != settings.weekly_care || before.weekly_care_day != settings.weekly_care_day || before.weekly_care_hour != settings.weekly_care_hour;
    if care_changed {
        // Apply the Task Scheduler change first; if Windows refuses, the setting isn't saved.
        let (on, day, hour) = (settings.weekly_care, settings.weekly_care_day.clone(), settings.weekly_care_hour);
        blocking(move || if on { schedule::enable(&day, hour) } else { schedule::disable() }).await??;
    }
    if before.smart_throttle != settings.smart_throttle {
        throttle.set_enabled(settings.smart_throttle);
    }
    if before.battery_mode != settings.battery_mode || (settings.battery_mode && before.battery_saver_at != settings.battery_saver_at) {
        use nexora_core::system::battery;
        let (on, at) = (settings.battery_mode, settings.battery_saver_at as u32);
        // Only laptops have anything to change; on a desktop the setting is just remembered.
        blocking(move || if !battery::status().present { Ok(()) } else if on { battery::enable(at) } else { battery::disable() }).await??;
    }
    if before.start_with_windows != settings.start_with_windows {
        let on = settings.start_with_windows;
        blocking(move || nexora_core::platform::autostart::set(on)).await??;
    }
    db.update_settings(settings);
    let saved = db.get_settings();
    crate::bar::apply(&app);
    crate::overlay::apply(&app);
    gaming.set_auto_mode(saved.auto_game_mode);
    gaming.set_streaming(saved.streaming);
    Ok(saved)
}

#[tauri::command]
pub fn get_scan_history(db: State<'_, Db>) -> Vec<ScanLog> {
    db.get_scan_history()
}

#[tauri::command]
pub fn get_clean_history(db: State<'_, Db>) -> Vec<CleanLog> {
    db.get_clean_history()
}

#[tauri::command]
pub fn add_exclusion(path: String, db: State<'_, Db>) -> Result<(), String> {
    db.add_exclusion(path)
}

#[tauri::command]
pub fn remove_exclusion(path: String, db: State<'_, Db>) {
    db.remove_exclusion(&path)
}

#[tauri::command]
pub fn get_exclusions(db: State<'_, Db>) -> Vec<String> {
    db.get_exclusions()
}

#[tauri::command]
pub fn submit_beta_feedback(feedback: BetaFeedbackRecord, db: State<'_, Db>) -> Result<String, String> {
    if feedback.summary.len() > 300 || feedback.description.len() > 10_000 {
        return Err("Feedback is too long".into());
    }
    let id = feedback.id.clone();
    db.add_beta_feedback(feedback);
    Ok(id)
}

#[tauri::command]
pub fn get_beta_feedbacks(db: State<'_, Db>) -> Vec<BetaFeedbackRecord> {
    db.get_beta_feedbacks()
}

#[tauri::command]
pub fn get_sanitized_diagnostic_bundle(db: State<'_, Db>) -> SanitizedDiagnosticBundle {
    db.generate_sanitized_diagnostics()
}

// ---------------- Windows Disk Cleanup, drivers, Store apps ----------------

#[tauri::command]
pub async fn list_disk_cleanup() -> Result<Vec<CleanupHandler>, String> {
    blocking(diskcleanup::list).await
}

#[tauri::command]
pub async fn run_disk_cleanup(ids: Vec<String>, db: State<'_, Db>) -> Result<DiskCleanupResult, String> {
    let r = blocking(move || diskcleanup::run(&ids)).await?;
    if r.success && r.freed_bytes > 0 {
        db.add_clean_log(CleanLog {
            id: uuid::Uuid::new_v4().to_string(),
            timestamp: now(),
            cleaned_files: 0,
            cleaned_bytes: r.freed_bytes,
            skipped_files: 0,
            quarantine_id: None,
        });
    }
    Ok(r)
}

#[tauri::command]
pub async fn search_driver_updates() -> Result<Vec<DriverUpdate>, String> {
    blocking(drivers::search).await?
}

/// Makes a restore point, then installs the picked Windows Update drivers.
#[tauri::command]
pub async fn install_driver_updates(ids: Vec<String>) -> Result<DriverInstallResult, String> {
    blocking(move || {
        if !elevation::is_elevated() {
            return drivers::install(&ids);
        }
        let rp = MaintenanceRoutines::execute_task("create_restore_point");
        let mut r = drivers::install(&ids);
        if !rp.success {
            r.message = format!("{} (No restore point was made: {})", r.message, rp.message);
        }
        r
    })
    .await
}

#[tauri::command]
pub async fn update_store_apps() -> Result<String, String> {
    blocking(updates::update_store_apps).await?
}

// ---------------- Speed tweaks, throttling, trends ----------------

#[tauri::command]
pub fn throttle_status(t: State<'_, nexora_core::system::throttle::Throttle>) -> nexora_core::system::throttle::ThrottleStatus {
    t.status()
}

#[tauri::command]
pub async fn list_tweaks() -> Result<Vec<nexora_core::system::tweaks::TweakStatus>, String> {
    blocking(nexora_core::system::tweaks::list).await
}

#[tauri::command]
pub async fn apply_tweak(id: String) -> Result<Vec<nexora_core::system::tweaks::TweakStatus>, String> {
    blocking(move || nexora_core::system::tweaks::apply(&id).map(|_| nexora_core::system::tweaks::list())).await?
}

#[tauri::command]
pub async fn export_tweak_setup() -> Result<String, String> {
    blocking(nexora_core::system::tweaks::export_setup).await
}

#[tauri::command]
pub async fn import_tweak_setup(text: String) -> Result<nexora_core::system::tweaks::ImportSummary, String> {
    let elevated = nexora_core::platform::elevation::is_elevated();
    blocking(move || nexora_core::system::tweaks::import_setup(&text, elevated)).await?
}

#[tauri::command]
pub async fn undo_tweak(id: String) -> Result<Vec<nexora_core::system::tweaks::TweakStatus>, String> {
    blocking(move || nexora_core::system::tweaks::undo(&id).map(|_| nexora_core::system::tweaks::list())).await?
}

#[tauri::command]
pub async fn list_trends() -> Result<Vec<nexora_core::system::trends::Snapshot>, String> {
    blocking(|| {
        nexora_core::system::trends::record_today();
        nexora_core::system::trends::list()
    })
    .await
}

// ---------------- Background ----------------

/// A Windows notification (only if the user has them on).
#[tauri::command]
pub fn notify(app: AppHandle, title: String, body: String) {
    crate::background::notify(&app, &title.chars().take(80).collect::<String>(), &body.chars().take(300).collect::<String>());
}

/// The page tells the engine when a job is running, so going to the tray keeps the window alive.
#[tauri::command]
pub fn set_ui_busy(busy: bool) {
    crate::background::UI_BUSY.store(busy, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
pub fn hide_to_tray(app: AppHandle) {
    crate::background::hide_to_tray(&app);
}

/// Frees memory held by idle apps; returns how many more bytes are available.
#[tauri::command]
pub async fn free_memory_now() -> Result<u64, String> {
    blocking(crate::background::memory_care_now).await
}

// ---------------- Administrator & launch ----------------

/// How NEXORA was started (page to open, weekly care). Handed to the window once.
pub type Launch = Arc<Mutex<Option<LaunchIntent>>>;

#[tauri::command]
pub fn is_elevated() -> bool {
    elevation::is_elevated()
}

#[tauri::command]
pub fn take_launch_intent(launch: State<'_, Launch>) -> Option<LaunchIntent> {
    launch.lock().ok().and_then(|mut l| l.take())
}

/// Opens a new copy of NEXORA with administrator rights (Windows asks first),
/// then closes this one, which also restores anything Game Mode changed.
#[tauri::command]
pub async fn restart_as_admin(app: AppHandle, page: String, then: Option<String>) -> Result<(), String> {
    if elevation::is_elevated() {
        return Err("NEXORA already has administrator rights.".into());
    }
    let full_scan = then.as_deref() == Some("full-scan");
    blocking(move || elevation::relaunch_as_admin(&page, full_scan)).await??;
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio_sleep_ms(250).await;
        handle.exit(0);
    });
    Ok(())
}

// ---------------- Measured FPS ----------------

static MEASURING: AtomicBool = AtomicBool::new(false);

fn fps_store() -> FpsStore {
    FpsStore::at(nexora_core::data_dir().join("fps.json"))
}

/// Records the running game's frames for `seconds` (after `delay` seconds, so the
/// user can switch back to the game) and saves the result next to whether Game Mode was on.
#[tauri::command]
pub async fn measure_fps(app: AppHandle, delay: u32, seconds: u32, engine: State<'_, GamingEngine>) -> Result<Measurement, String> {
    if !(10..=120).contains(&seconds) || delay > 30 {
        return Err("Pick between 10 and 120 seconds.".into());
    }
    if !elevation::is_elevated() {
        return Err("Windows only lets the FPS meter run with administrator rights. Restart NEXORA as administrator and try again.".into());
    }
    if MEASURING.swap(true, Ordering::SeqCst) {
        return Err("A measurement is already running.".into());
    }
    let engine = engine.inner().clone();
    let elevated = elevation::is_elevated();
    let pm = app.path().resource_dir().map_err(|e| e.to_string())?.join("tools").join("PresentMon.exe");
    let result = blocking(move || -> Result<Measurement, String> {
        let game = engine.detect_active_game().ok_or("Start your game first. NEXORA measures the game that's running.")?;
        let state = engine.get_state();
        let out = std::env::temp_dir().join(format!("nexora-fps-{}.csv", uuid::Uuid::new_v4()));
        let captured = fps::capture(&pm, game.pid, delay, seconds, &out, elevated);
        let csv = std::fs::read_to_string(&out).unwrap_or_default();
        let _ = std::fs::remove_file(&out);
        captured?;
        let stats = fps::stats_from_csv(&csv, Some(game.pid)).ok_or("No frames were recorded. Keep the game in front (not paused or minimized) while NEXORA measures.")?;
        let m = Measurement {
            id: uuid::Uuid::new_v4().to_string(),
            game: game.name,
            executable: game.executable,
            taken_at: now(),
            game_mode: state.is_enabled,
            preset: state.is_enabled.then_some(state.preset),
            stats,
        };
        fps_store().add(m.clone())?;
        Ok(m)
    })
    .await;
    MEASURING.store(false, Ordering::SeqCst);
    result?
}

#[tauri::command]
pub fn list_fps_measurements() -> Vec<Measurement> {
    fps_store().list()
}

#[tauri::command]
pub fn clear_fps_measurements() -> Result<(), String> {
    fps_store().clear()
}

// ---------------- Game Mode ----------------

#[tauri::command]
pub fn get_gaming_mode_state(engine: State<'_, GamingEngine>) -> GamingModeState {
    engine.get_state()
}

#[tauri::command]
pub async fn toggle_gaming_mode(enable: bool, preset: String, engine: State<'_, GamingEngine>, db: State<'_, Db>) -> Result<GamingModeState, String> {
    let engine = engine.inner().clone();
    if enable {
        let mut s = db.get_settings();
        s.game_preset = preset.clone();
        db.update_settings(s);
    }
    blocking(move || engine.toggle_gaming_mode(enable, preset)).await?
}

#[tauri::command]
pub async fn detect_active_game(engine: State<'_, GamingEngine>) -> Result<Option<DetectedGame>, String> {
    let engine = engine.inner().clone();
    blocking(move || engine.detect_active_game()).await
}

#[tauri::command]
pub async fn get_background_process_candidates(engine: State<'_, GamingEngine>) -> Result<Vec<BackgroundAppCandidate>, String> {
    let engine = engine.inner().clone();
    blocking(move || engine.get_background_process_candidates()).await
}

#[tauri::command]
pub fn close_background_process(pid: u32, name: Option<String>, engine: State<'_, GamingEngine>) -> Result<bool, String> {
    engine.close_background_process(pid, name.as_deref())
}

#[tauri::command]
pub fn get_custom_game_profiles(engine: State<'_, GamingEngine>) -> Vec<GameProfile> {
    engine.get_custom_profiles()
}

#[tauri::command]
pub fn add_custom_game_profile(profile: GameProfile, engine: State<'_, GamingEngine>) -> Result<GameProfile, String> {
    engine.add_custom_profile(profile)
}

#[tauri::command]
pub fn remove_custom_game_profile(id: String, engine: State<'_, GamingEngine>) -> Result<(), String> {
    engine.remove_custom_profile(&id)
}
