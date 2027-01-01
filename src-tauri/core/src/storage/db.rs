//! Local JSON store for settings, history and quarantine records.
//!
//! Writes are atomic (temp file + rename, previous copy kept as `.bak`) so a
//! crash or power loss cannot wipe quarantine records. Nothing here ever
//! leaves the machine.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::fsutil::{atomic_write, read_json_with_backup};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: String, // "dark", "light", "system"
    pub quarantine_enabled: bool,
    pub keep_quarantine_days: u32,
    pub auto_check_updates: bool,
    /// Always false. NEXORA has no telemetry; kept for settings-file compatibility.
    pub telemetry_enabled: bool,
    /// Lite interface: no blur, no animation. Suggested automatically on low-end PCs.
    pub lite_mode: Option<bool>,
    /// Start Game Mode automatically when a known game launches (only while NEXORA is open).
    pub auto_game_mode: bool,
    /// Game Mode preset remembered between sessions.
    pub game_preset: String,
    pub reduce_motion: bool,
    /// First-run welcome has been completed.
    pub onboarded: bool,
    /// Show community (Winapp2) rules in the Cleaner. Each rule is still off until ticked.
    pub community_rules: bool,
    /// Ask GitHub for a newer release when NEXORA opens. On unless turned off.
    pub update_check: bool,
    /// Game Mode: you stream or record while playing, so capture apps get a boost too.
    pub streaming: bool,
    /// Weekly care: Task Scheduler opens NEXORA and starts a Smart scan. Off unless turned on.
    pub weekly_care: bool,
    /// "MON".."SUN"
    pub weekly_care_day: String,
    /// 0..23, local time.
    pub weekly_care_hour: u8,
    /// Closing the window keeps NEXORA in the system tray (Game Mode auto start and memory care keep working).
    pub close_to_tray: bool,
    /// Start NEXORA in the tray when you sign in to Windows.
    pub start_with_windows: bool,
    /// Memory care: release memory held by idle apps every N minutes when RAM is busy. 0 = off.
    pub memory_care_minutes: u32,
    /// Windows notifications for finished scans, Game Mode and updates.
    pub notifications: bool,
    /// The version whose "how to use" guide was last shown.
    pub guide_seen: String,
    /// "Don't show this again" in the guide.
    pub guide_hidden: bool,
    /// Smart background throttling when the PC is overloaded.
    pub smart_throttle: bool,
    /// Laptop battery mode: Windows Energy Saver on battery, NEXORA stays quiet.
    pub battery_mode: bool,
    /// Charge (%) at which Energy Saver turns on; 100 = as soon as you unplug.
    pub battery_saver_at: u8,
    /// Automatic junk cleanup in the background every N days (0 = off).
    pub auto_clean_days: u32,
    /// Warn when the Windows drive is nearly full.
    pub low_disk_alert: bool,
    /// Warn when a Bluetooth device or controller battery is low.
    pub device_alerts: bool,
    /// Show one battery icon per wireless device in the notification area.
    pub device_tray: bool,
    /// Show wireless device batteries on NEXORA's taskbar.
    pub device_strip: bool,
    /// NEXORA's own glass taskbar replaces the Windows taskbar while NEXORA runs. On unless turned off.
    pub bar_enabled: bool,
    /// How solid the glass is, 0 (clearest) to 100.
    pub bar_opacity: u8,
    /// Blur what is behind the bar (acrylic glass).
    pub bar_blur: bool,
    /// Put the bar along the top of the screen instead of the bottom.
    pub bar_top: bool,
    /// The dock's search: "hidden", "icon", "label" (icon and word) or "box".
    pub bar_search: String,
    /// A Task view button on the dock (Win+Tab).
    pub bar_task_view: bool,
    /// Look of the Start button: "glass", "logo" or "orb".
    pub bar_start: String,
    /// Size of the dock's icons: "small", "medium" or "large".
    pub bar_size: String,
    /// Show the clock and date on the dock.
    pub bar_clock: bool,
    /// "left", "center" or "right": where the floating dock sits along the screen edge.
    pub bar_align: String,
    /// Edge to edge with square corners instead of a floating pill.
    pub bar_flush: bool,
    /// The Dynamic Island: a small pill at the top of the screen for alerts and the time.
    pub island_on: bool,
    /// The island and clock were switched on once for everyone (2.28.0); never done again.
    pub overlay_seeded: bool,
    /// 2.28.0: the widget was moved to its new default place under the clock, once.
    pub layout_v2: bool,
    /// A big clock on the desktop, behind your windows.
    pub clock_on: bool,
    /// Where the desktop clock sits: "tc" (below the island), "tr", "tl", "br", "bl" or "c".
    pub clock_pos: String,
    /// The island and clock cannot be dragged while this is on (it is, until you unlock it in Customize).
    pub layout_locked: bool,
    /// Speak may switch on Online speech recognition and microphone access, and ask Windows for the speech pack.
    pub speak_auto: bool,
    /// How far the island and clock were dragged from their normal spot, in screen pixels.
    pub island_dx: i32,
    pub island_dy: i32,
    pub clock_dx: i32,
    pub clock_dy: i32,
    /// The desktop clock and island use 24-hour time.
    pub clock_24h: bool,
    /// Show the small desktop widget when the main window is closed to the tray.
    pub widget_on_close: bool,
    /// Keep the widget above other windows.
    pub widget_on_top: bool,
    /// Lock the widget in place (no dragging).
    pub widget_locked: bool,
    /// Let the widget's assistant move and animate. Independent of Lite mode.
    pub widget_animated: bool,
    /// Show the desktop buddy next to the widget.
    pub pet_on: bool,
    /// Which buddy: "nex" (boy) or "mira" (girl).
    pub pet_kind: String,
    /// Let the buddy wander around the desktop (otherwise he stays on the widget).
    pub pet_roam: bool,
    /// The buddy talks out loud (Windows' own voices, on this PC only).
    pub pet_voice: bool,
    /// A click opens the quick-action menu.
    pub pet_menu: bool,
    /// The buddy stays where you drop him instead of wandering back.
    pub pet_stay: bool,
    pub pet_x: Option<i32>,
    pub pet_y: Option<i32>,
    /// Look: preset ids (see the Super Agent page).
    pub pet_hat: String,
    pub pet_tee: String,
    pub pet_visor: String,
    pub pet_skin: String,
    /// Where you last left the widget (screen pixels). None = top right corner.
    pub widget_x: Option<i32>,
    pub widget_y: Option<i32>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "aurora".into(),
            quarantine_enabled: true,
            keep_quarantine_days: 14,
            auto_check_updates: false,
            telemetry_enabled: false,
            lite_mode: None,
            auto_game_mode: true,
            game_preset: "Performance".into(),
            reduce_motion: false,
            onboarded: false,
            community_rules: false,
            update_check: true,
            streaming: false,
            weekly_care: false,
            weekly_care_day: "SUN".into(),
            weekly_care_hour: 19,
            close_to_tray: true,
            start_with_windows: false,
            memory_care_minutes: 30,
            notifications: true,
            guide_seen: String::new(),
            guide_hidden: false,
            smart_throttle: true,
            battery_mode: true,
            battery_saver_at: 100,
            auto_clean_days: 7,
            low_disk_alert: true,
            device_alerts: true,
            device_tray: false,
            device_strip: true,
            bar_enabled: false,
            bar_opacity: 55,
            bar_blur: true,
            bar_top: false,
            bar_search: "box".into(),
            bar_task_view: false,
            bar_start: "logo".into(),
            bar_size: "medium".into(),
            bar_clock: true,
            bar_align: "center".into(),
            bar_flush: false,
            island_on: true,
            overlay_seeded: true,
            layout_v2: false,
            clock_on: true,
            clock_pos: "tc".into(),
            layout_locked: true,
            speak_auto: true,
            island_dx: 0,
            island_dy: 0,
            clock_dx: 0,
            clock_dy: 0,
            clock_24h: false,
            widget_on_close: true,
            widget_on_top: true,
            widget_locked: false,
            widget_animated: true,
            pet_on: true,
            pet_kind: "nex".into(),
            pet_roam: true,
            pet_voice: false,
            pet_menu: true,
            pet_stay: false,
            pet_x: None,
            pet_y: None,
            pet_hat: "white".into(),
            pet_tee: "tiedye".into(),
            pet_visor: "aurora".into(),
            pet_skin: "light".into(),
            widget_x: None,
            widget_y: None,
        }
    }
}

impl AppSettings {
    /// Clamps values coming from the UI to safe ranges.
    pub fn sanitized(mut self) -> Self {
        // 2.1 themes. The old light theme becomes Daylight; anything else maps to Aurora.
        self.theme = match self.theme.as_str() {
            "aurora" | "midnight" | "daylight" => self.theme,
            "light" => "daylight".into(),
            _ => "aurora".into(),
        };
        self.pet_kind = match self.pet_kind.as_str() {
            "nex" | "mira" => self.pet_kind,
            _ => "nex".into(),
        };
        self.keep_quarantine_days = self.keep_quarantine_days.clamp(1, 90);
        self.island_dx = self.island_dx.clamp(-8000, 8000);
        self.island_dy = self.island_dy.clamp(-8000, 8000);
        self.clock_dx = self.clock_dx.clamp(-8000, 8000);
        self.clock_dy = self.clock_dy.clamp(-8000, 8000);
        self.battery_saver_at = match self.battery_saver_at {
            100 | 50 | 30 | 20 => self.battery_saver_at,
            _ => 100,
        };
        self.auto_clean_days = match self.auto_clean_days {
            0 | 1 | 3 | 7 | 14 | 30 => self.auto_clean_days,
            _ => 7,
        };
        self.widget_x = self.widget_x.map(|v| v.clamp(-20_000, 20_000));
        self.widget_y = self.widget_y.map(|v| v.clamp(-20_000, 20_000));
        self.telemetry_enabled = false;
        if !["Balanced", "Performance", "Maximum"].contains(&self.game_preset.as_str()) {
            self.game_preset = "Performance".into();
        }
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanLog {
    pub id: String,
    pub timestamp: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanLog {
    pub id: String,
    pub timestamp: String,
    pub cleaned_files: usize,
    pub cleaned_bytes: u64,
    pub skipped_files: usize,
    pub quarantine_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub id: String,
    pub original_path: String,
    pub quarantined_path: String,
    pub file_size: u64,
    pub timestamp: String,
}

/// What a bulk delete of restorable copies did.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurgeSummary {
    pub removed: usize,
    pub bytes: u64,
    pub failed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanitizedDiagnosticBundle {
    pub os_name: String,
    pub os_version: String,
    pub architecture: String,
    pub app_version: String,
    pub quarantine_records_count: usize,
    pub exclusions_count: usize,
    pub privacy_declaration: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BetaFeedbackRecord {
    pub id: String,
    pub feedback_type: String,
    pub rating: Option<u8>,
    pub summary: String,
    pub description: String,
    pub steps_to_reproduce: Option<String>,
    pub include_diagnostics: bool,
    pub diagnostic_payload: Option<SanitizedDiagnosticBundle>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppDatabaseState {
    pub settings: AppSettings,
    pub scan_history: Vec<ScanLog>,
    pub clean_history: Vec<CleanLog>,
    pub quarantine_records: Vec<QuarantineRecord>,
    pub exclusions: Vec<String>,
    pub beta_feedbacks: Vec<BetaFeedbackRecord>,
}

pub struct AppDatabase {
    state: Mutex<AppDatabaseState>,
    db_path: PathBuf,
    quarantine_root: PathBuf,
}

const HISTORY_LIMIT: usize = 200;

impl AppDatabase {
    pub fn init() -> Self {
        let base = crate::data_dir();
        Self::open(&base.join("data").join("nexora_store.json"), &base.join("Quarantine"))
    }

    /// Opens a store at an explicit location (used by tests).
    pub fn open(db_path: &Path, quarantine_root: &Path) -> Self {
        let _ = fs::create_dir_all(quarantine_root);
        let mut state: AppDatabaseState = read_json_with_backup(db_path).unwrap_or_default();
        state.settings = state.settings.clone().sanitized();
        let db = Self { state: Mutex::new(state), db_path: db_path.to_path_buf(), quarantine_root: quarantine_root.to_path_buf() };
        db.purge_expired_quarantine();
        db
    }

    pub fn quarantine_root(&self) -> &Path {
        &self.quarantine_root
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, AppDatabaseState> {
        // A poisoned lock still holds valid data; never panic the UI over it.
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn persist(&self, state: &AppDatabaseState) {
        if let Ok(json) = serde_json::to_vec_pretty(state) {
            let _ = atomic_write(&self.db_path, &json);
        }
    }

    pub fn get_settings(&self) -> AppSettings {
        self.lock().settings.clone()
    }

    pub fn update_settings(&self, settings: AppSettings) {
        let mut s = self.lock();
        s.settings = settings.sanitized();
        self.persist(&s);
    }

    pub fn add_scan_log(&self, log: ScanLog) {
        let mut s = self.lock();
        s.scan_history.insert(0, log);
        s.scan_history.truncate(HISTORY_LIMIT);
        self.persist(&s);
    }

    pub fn add_clean_log(&self, log: CleanLog) {
        let mut s = self.lock();
        s.clean_history.insert(0, log);
        s.clean_history.truncate(HISTORY_LIMIT);
        self.persist(&s);
    }

    pub fn get_scan_history(&self) -> Vec<ScanLog> {
        self.lock().scan_history.clone()
    }

    pub fn get_clean_history(&self) -> Vec<CleanLog> {
        self.lock().clean_history.clone()
    }

    pub fn get_quarantine_records(&self) -> Vec<QuarantineRecord> {
        self.lock().quarantine_records.clone()
    }

    pub fn add_quarantine_records(&self, records: Vec<QuarantineRecord>) {
        if records.is_empty() {
            return;
        }
        let mut s = self.lock();
        s.quarantine_records.extend(records);
        self.persist(&s);
    }

    pub fn add_quarantine_record(&self, record: QuarantineRecord) {
        self.add_quarantine_records(vec![record]);
    }

    fn inside_quarantine(&self, p: &Path) -> bool {
        match (p.canonicalize(), self.quarantine_root.canonicalize()) {
            (Ok(a), Ok(b)) => a.starts_with(b),
            _ => false,
        }
    }

    /// Puts a quarantined file back where it came from. The record is only
    /// removed once the file is safely back. An existing file at the original
    /// location is never overwritten.
    pub fn restore_quarantine_record(&self, record_id: &str) -> Result<String, String> {
        let mut s = self.lock();
        let pos = s
            .quarantine_records
            .iter()
            .position(|r| r.id == record_id)
            .ok_or_else(|| "This quarantine item no longer exists".to_string())?;
        let record = s.quarantine_records[pos].clone();
        let src = Path::new(&record.quarantined_path);
        let dst = Path::new(&record.original_path);

        if !src.exists() {
            s.quarantine_records.remove(pos);
            self.persist(&s);
            return Err("The quarantined copy was already removed (it may have expired)".into());
        }
        if !self.inside_quarantine(src) {
            return Err("Quarantine record points outside the quarantine folder; refusing to touch it".into());
        }
        if fs::symlink_metadata(dst).is_ok() {
            return Err(format!("A file already exists at {}. Move it first if you want the old one back.", record.original_path));
        }
        // The folder it came from must still be a real folder: if any part of the way
        // there became a junction or link, restoring could put the file somewhere else.
        if crate::security::hard_floor(dst).is_err() || crate::platform::exact::link_in_chain(dst, None) {
            return Err(format!("The folder {} came from has changed into a link, so it wasn't restored there.", record.original_path));
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Could not recreate the folder: {}", e))?;
        }
        if !crate::cleaner::move_file(src, dst) {
            return Err(format!("Could not restore to {}", record.original_path));
        }
        s.quarantine_records.remove(pos);
        self.persist(&s);
        Ok(record.original_path)
    }

    /// Permanently deletes one quarantined item now.
    pub fn delete_quarantine_record(&self, record_id: &str) -> Result<(), String> {
        let mut s = self.lock();
        let pos = s.quarantine_records.iter().position(|r| r.id == record_id).ok_or("Item not found")?;
        let rec = s.quarantine_records[pos].clone();
        let src = Path::new(&rec.quarantined_path);
        if src.exists() {
            if !self.inside_quarantine(src) {
                return Err("Refusing to delete a file outside the quarantine folder".into());
            }
            fs::remove_file(src).map_err(|e| e.to_string())?;
        }
        s.quarantine_records.remove(pos);
        self.persist(&s);
        Ok(())
    }

    /// Permanently deletes the chosen restorable copies (`None` means every one) and
    /// frees their disk space. History totals are untouched. Files that can't be
    /// removed right now stay listed so nothing is orphaned.
    pub fn delete_quarantine_records(&self, ids: Option<&[String]>) -> PurgeSummary {
        let mut s = self.lock();
        let root = self.quarantine_root.canonicalize().ok();
        let mut sum = PurgeSummary::default();
        let want: Option<std::collections::HashSet<&str>> = ids.map(|v| v.iter().map(String::as_str).collect());
        s.quarantine_records.retain(|r| {
            if let Some(w) = &want {
                if !w.contains(r.id.as_str()) {
                    return true;
                }
            }
            let p = Path::new(&r.quarantined_path);
            if p.exists() {
                let inside = match (p.canonicalize(), &root) {
                    (Ok(a), Some(b)) => a.starts_with(b),
                    _ => false,
                };
                if !inside || fs::remove_file(p).is_err() {
                    sum.failed += 1;
                    return true;
                }
            }
            sum.removed += 1;
            sum.bytes += r.file_size;
            false
        });
        self.sweep_batch_folders(want.is_none() && sum.failed == 0 && s.quarantine_records.is_empty());
        if sum.removed > 0 {
            self.persist(&s);
        }
        sum
    }

    /// Removes batch folders that hold nothing but a manifest. With `everything`, also
    /// removes leftovers no record points at (for example after a crash), so a full
    /// "delete all" really returns the disk space. Links are never followed.
    fn sweep_batch_folders(&self, everything: bool) {
        let Ok(rd) = fs::read_dir(&self.quarantine_root) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(meta) = fs::symlink_metadata(&p) else { continue };
            if !meta.is_dir() || meta.file_type().is_symlink() {
                continue;
            }
            let only_manifest = fs::read_dir(&p).map(|it| it.flatten().all(|f| f.file_name() == "manifest.json")).unwrap_or(false);
            if only_manifest || everything {
                let _ = fs::remove_dir_all(&p);
            }
        }
    }

    /// Deletes quarantined files older than the retention setting and empty batch folders.
    pub fn purge_expired_quarantine(&self) -> usize {
        let mut s = self.lock();
        let days = s.settings.keep_quarantine_days.max(1) as i64;
        let cutoff = chrono::Local::now() - chrono::Duration::days(days);
        let mut removed = 0;
        let root = self.quarantine_root.canonicalize().ok();
        s.quarantine_records.retain(|r| {
            let expired = chrono::DateTime::parse_from_rfc3339(&r.timestamp).map(|t| t < cutoff).unwrap_or(false);
            if !expired {
                return true;
            }
            let p = Path::new(&r.quarantined_path);
            let inside = match (p.canonicalize(), &root) {
                (Ok(a), Some(b)) => a.starts_with(b),
                _ => false,
            };
            if inside {
                let _ = fs::remove_file(p);
            }
            removed += 1;
            false
        });
        if let Ok(rd) = fs::read_dir(&self.quarantine_root) {
            for e in rd.flatten() {
                let p = e.path();
                let only_manifest = fs::read_dir(&p)
                    .map(|it| it.flatten().all(|f| f.file_name() == "manifest.json"))
                    .unwrap_or(false);
                if p.is_dir() && only_manifest {
                    let _ = fs::remove_dir_all(&p);
                }
            }
        }
        if removed > 0 {
            self.persist(&s);
        }
        removed
    }

    pub fn get_exclusions(&self) -> Vec<String> {
        self.lock().exclusions.clone()
    }

    pub fn add_exclusion(&self, path: String) -> Result<(), String> {
        let trimmed = path.trim().to_string();
        if trimmed.is_empty() || trimmed.len() > 1024 {
            return Err("Enter a folder path".into());
        }
        let mut s = self.lock();
        if !s.exclusions.iter().any(|e| e.eq_ignore_ascii_case(&trimmed)) {
            s.exclusions.push(trimmed);
        }
        self.persist(&s);
        Ok(())
    }

    pub fn remove_exclusion(&self, path: &str) {
        let mut s = self.lock();
        s.exclusions.retain(|e| !e.eq_ignore_ascii_case(path));
        self.persist(&s);
    }

    pub fn add_beta_feedback(&self, record: BetaFeedbackRecord) {
        let mut s = self.lock();
        s.beta_feedbacks.insert(0, record);
        s.beta_feedbacks.truncate(100);
        self.persist(&s);
    }

    pub fn get_beta_feedbacks(&self) -> Vec<BetaFeedbackRecord> {
        self.lock().beta_feedbacks.clone()
    }

    pub fn generate_sanitized_diagnostics(&self) -> SanitizedDiagnosticBundle {
        let s = self.lock();
        SanitizedDiagnosticBundle {
            os_name: sysinfo::System::name().unwrap_or_else(|| "Windows".into()),
            os_version: sysinfo::System::long_os_version().unwrap_or_else(|| "Unknown".into()),
            architecture: std::env::consts::ARCH.to_string(),
            app_version: crate::APP_VERSION.to_string(),
            quarantine_records_count: s.quarantine_records.len(),
            exclusions_count: s.exclusions.len(),
            privacy_declaration: "No personal documents, credentials or file paths are included.".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_defaults_and_old_settings_files() {
        let d = AppSettings::default();
        assert!(d.widget_on_close && d.widget_animated && !d.widget_locked);
        // A settings file written before the widget existed still loads, with the widget on.
        let old: AppSettings = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert!(old.widget_animated && old.widget_on_close);
        assert!(old.pet_on && old.pet_roam && old.pet_kind == "nex");
        let odd = AppSettings { pet_kind: "robot".into(), ..AppSettings::default() }.sanitized();
        assert_eq!(odd.pet_kind, "nex");
        let mira = AppSettings { pet_kind: "mira".into(), ..AppSettings::default() }.sanitized();
        assert_eq!(mira.pet_kind, "mira");
    }

    fn store() -> (tempfile::TempDir, AppDatabase) {
        let d = tempfile::tempdir().unwrap();
        let db = AppDatabase::open(&d.path().join("data/store.json"), &d.path().join("Q"));
        (d, db)
    }

    fn quarantine(db: &AppDatabase, dir: &Path, name: &str, ts: &str) -> (PathBuf, QuarantineRecord) {
        let orig = dir.join("orig").join(name);
        let qpath = db.quarantine_root().join(format!("{}.bin", name));
        fs::create_dir_all(db.quarantine_root()).unwrap();
        fs::write(&qpath, b"data").unwrap();
        let rec = QuarantineRecord {
            id: name.into(),
            original_path: orig.to_string_lossy().into(),
            quarantined_path: qpath.to_string_lossy().into(),
            file_size: 4,
            timestamp: ts.into(),
        };
        db.add_quarantine_record(rec.clone());
        (orig, rec)
    }

    #[test]
    fn restore_moves_file_back_and_keeps_record_on_conflict() {
        let (d, db) = store();
        let now = chrono::Local::now().to_rfc3339();
        let (orig, _) = quarantine(&db, d.path(), "a", &now);
        fs::create_dir_all(orig.parent().unwrap()).unwrap();
        fs::write(&orig, b"newer").unwrap();
        assert!(db.restore_quarantine_record("a").is_err());
        assert_eq!(db.get_quarantine_records().len(), 1, "record must survive a failed restore");
        fs::remove_file(&orig).unwrap();
        assert!(db.restore_quarantine_record("a").is_ok());
        assert_eq!(fs::read(&orig).unwrap(), b"data");
        assert!(db.get_quarantine_records().is_empty());
    }

    #[test]
    fn refuses_records_pointing_outside_quarantine() {
        let (d, db) = store();
        let outside = d.path().join("elsewhere.txt");
        fs::write(&outside, b"x").unwrap();
        db.add_quarantine_record(QuarantineRecord {
            id: "evil".into(),
            original_path: d.path().join("restored.txt").to_string_lossy().into(),
            quarantined_path: outside.to_string_lossy().into(),
            file_size: 1,
            timestamp: chrono::Local::now().to_rfc3339(),
        });
        assert!(db.restore_quarantine_record("evil").is_err());
        assert!(db.delete_quarantine_record("evil").is_err());
        assert!(outside.exists());
    }

    #[test]
    fn purge_removes_only_expired_items() {
        let (d, db) = store();
        let old = (chrono::Local::now() - chrono::Duration::days(30)).to_rfc3339();
        let new = chrono::Local::now().to_rfc3339();
        quarantine(&db, d.path(), "old", &old);
        quarantine(&db, d.path(), "new", &new);
        assert_eq!(db.purge_expired_quarantine(), 1);
        let left = db.get_quarantine_records();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, "new");
    }

    #[test]
    fn settings_are_sanitized_and_persisted() {
        let (d, db) = store();
        let s = AppSettings { keep_quarantine_days: 10_000, telemetry_enabled: true, theme: "<script>".into(), ..Default::default() };
        db.update_settings(s);
        let reopened = AppDatabase::open(&d.path().join("data/store.json"), &d.path().join("Q"));
        let s = reopened.get_settings();
        assert_eq!(s.keep_quarantine_days, 90);
        assert!(!s.telemetry_enabled);
        assert_eq!(s.theme, "aurora");
    }

    #[test]
    fn old_store_files_still_load() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("store.json");
        fs::write(&p, r#"{"settings":{"theme":"light","quarantine_enabled":true,"keep_quarantine_days":14,"auto_check_updates":false,"telemetry_enabled":false},"scan_history":[],"clean_history":[],"quarantine_records":[],"exclusions":["C:\\x"]}"#).unwrap();
        let db = AppDatabase::open(&p, &d.path().join("Q"));
        assert_eq!(db.get_settings().theme, "daylight", "the 1.x/2.0 light theme maps to Daylight");
        assert!(!db.get_settings().onboarded);
        assert_eq!(db.get_exclusions().len(), 1);
    }

    #[test]
    fn delete_selected_and_all_free_the_disk_and_keep_other_records() {
        let (d, db) = store();
        let now = chrono::Local::now().to_rfc3339();
        let (_, a) = quarantine(&db, d.path(), "a", &now);
        let (_, b) = quarantine(&db, d.path(), "b", &now);
        let (_, c) = quarantine(&db, d.path(), "c", &now);
        let sum = db.delete_quarantine_records(Some(&["a".to_string(), "nope".to_string()]));
        assert_eq!(sum, PurgeSummary { removed: 1, bytes: 4, failed: 0 });
        assert!(!Path::new(&a.quarantined_path).exists());
        assert!(Path::new(&b.quarantined_path).exists() && Path::new(&c.quarantined_path).exists());
        assert_eq!(db.get_quarantine_records().len(), 2);

        // A stray batch folder no record points at is swept by "delete all".
        let stray = db.quarantine_root().join("batch-old");
        fs::create_dir_all(&stray).unwrap();
        fs::write(stray.join("left.bin"), b"x").unwrap();
        let sum = db.delete_quarantine_records(None);
        assert_eq!(sum.removed, 2);
        assert_eq!(sum.failed, 0);
        assert!(db.get_quarantine_records().is_empty());
        assert!(!Path::new(&b.quarantined_path).exists() && !stray.exists());
        assert!(db.quarantine_root().exists(), "the quarantine folder itself stays");
    }

    #[test]
    fn delete_all_refuses_records_pointing_outside_quarantine() {
        let (d, db) = store();
        let outside = d.path().join("precious.txt");
        fs::write(&outside, b"keep me").unwrap();
        db.add_quarantine_record(QuarantineRecord {
            id: "x".into(),
            original_path: "C:\\a".into(),
            quarantined_path: outside.to_string_lossy().into(),
            file_size: 7,
            timestamp: chrono::Local::now().to_rfc3339(),
        });
        let sum = db.delete_quarantine_records(None);
        assert_eq!(sum.failed, 1);
        assert_eq!(fs::read(&outside).unwrap(), b"keep me");
        assert_eq!(db.get_quarantine_records().len(), 1);
    }
}
