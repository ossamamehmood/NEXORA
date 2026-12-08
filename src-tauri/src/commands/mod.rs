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
    QuarantineRecord, SanitizedDiagnosticBundle, ScanLog, StorageAnalyzer,
};
use nexora_core::system::{
    known_folders, protection, updates, AppUpdate, ProtectionStatus, ApplicationManager, KnownFolder, DiagnosticCheckResult, DiagnosticsEngine, InstalledApp, MaintenanceExecutionResult,
    MaintenanceRoutines, MaintenanceTask, StartupEntry, StartupManager, SystemInfoProvider, SystemOverview,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

pub type Db = Arc<AppDatabase>;
pub type Cleaner = Arc<CleanerService>;
pub type Dupes = Arc<DuplicateService>;
pub type Clutter = Arc<ClutterService>;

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
    blocking(move || {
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
    blocking(move || {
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
    blocking(move || {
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

#[tauri::command]
pub async fn delete_quarantine_record(record_id: String, db: State<'_, Db>) -> Result<(), String> {
    let db = db.inner().clone();
    blocking(move || db.delete_quarantine_record(&record_id)).await?
}

// ---------------- Storage ----------------

#[tauri::command]
pub async fn analyze_directory(target_path: String) -> Result<DiskAnalysisResult, String> {
    require_local_dir(&target_path)?;
    blocking(move || StorageAnalyzer::analyze(Path::new(&target_path))).await?
}

#[tauri::command]
pub async fn find_duplicates(target_path: String, dupes: State<'_, Dupes>) -> Result<DuplicateScanResult, String> {
    require_local_dir(&target_path)?;
    let dupes = dupes.inner().clone();
    blocking(move || {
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

// ---------------- Settings & history ----------------

#[tauri::command]
pub fn get_app_settings(db: State<'_, Db>) -> AppSettings {
    db.get_settings()
}

#[tauri::command]
pub fn save_app_settings(settings: AppSettings, db: State<'_, Db>, gaming: State<'_, GamingEngine>) -> Result<AppSettings, String> {
    db.update_settings(settings);
    let saved = db.get_settings();
    gaming.set_auto_mode(saved.auto_game_mode);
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
