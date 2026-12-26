//! Integration tests for NEXORA's two roles (a normal user and an administrator)
//! and the permission boundaries between the page and the engine.
//!
//! NEXORA has no accounts: the "roles" are Windows' own. A normal user can clean
//! their own junk, apply per-user tweaks and manage their apps. Anything that
//! changes Windows itself needs administrator rights, which Windows grants only
//! after its own prompt. These tests pin down, end to end through the public
//! API, that:
//!   * every system-wide action is marked admin-only and refuses cleanly;
//!   * whatever the role, nothing outside NEXORA's fixed lists can be run,
//!     opened or deleted (the page can't pass commands, ids or paths of its own);
//!   * protected Windows locations are refused for both roles;
//!   * a full scan, clean, restore round trip works and never loses a file.
//!
//! They run on Linux and on the Windows CI runner (which is elevated), so each
//! check holds for both roles.

use std::collections::BTreeSet;
use std::path::Path;

use nexora_core::cleaner::{CleanerEngine, CleanerRule, RiskLevel};
use nexora_core::platform::elevation::{parse_args, relaunch_args, safe_page};
use nexora_core::security::hard_floor;
use nexora_core::storage::{AppDatabase, AppSettings, QuarantineRecord};
use nexora_core::system::maintenance::MaintenanceRoutines;
use nexora_core::system::{battery, diskcleanup, tweaks};

// ---------------- Role matrix ----------------

/// The admin-only set is exact: adding a system-wide task without marking it
/// admin-only (or silently changing a task's role) fails this test.
#[test]
fn system_wide_tasks_are_admin_only_and_user_tasks_are_not() {
    let tasks = MaintenanceRoutines::list_tasks();
    let admin: BTreeSet<&str> = tasks.iter().filter(|t| t.requires_admin).map(|t| t.id.as_str()).collect();
    let user: BTreeSet<&str> = tasks.iter().filter(|t| !t.requires_admin).map(|t| t.id.as_str()).collect();
    assert_eq!(
        admin,
        ["clean_component_store", "create_restore_point", "flush_arp", "optimize_drives", "repair_system_files", "reset_update_downloads", "reset_winsock"].into_iter().collect()
    );
    assert_eq!(user, ["check_windows_update", "clear_clipboard", "empty_recycle_bin", "flush_dns", "rebuild_icon_cache", "trim_ram"].into_iter().collect());
    // A task that can't be undone always says so before it runs.
    for t in &tasks {
        assert!(!t.estimate.is_empty(), "{} needs an estimate", t.id);
        if t.id == "empty_recycle_bin" || t.id == "clear_clipboard" {
            assert!(!t.reversible, "{} must be marked irreversible", t.id);
        }
    }
}

#[test]
fn per_user_tweaks_never_need_admin_and_system_ones_do() {
    for t in tweaks::list() {
        // Hibernation and the data-collection tasks are the only tweaks that change Windows for every user.
        assert_eq!(t.admin, t.id == "hibernation" || t.id == "telemetry_tasks", "{} has the wrong role", t.id);
        assert!(!t.title.is_empty() && !t.body.is_empty() && !t.effect.is_empty());
    }
}

// ---------------- Nothing outside the fixed lists, whatever the role ----------------

#[test]
fn unknown_maintenance_tasks_are_refused() {
    for id in ["", "format_c", "repair_system_files; del C:\\", "../flush_dns", "FLUSH_DNS"] {
        let r = MaintenanceRoutines::execute_task(id);
        assert!(!r.success, "{:?} must be refused", id);
    }
}

#[test]
fn disk_cleanup_only_runs_windows_own_handlers() {
    for ids in [vec![], vec!["..\\..\\Windows".to_string()], vec!["Temporary Files".into(), "Evil Handler".into()]] {
        let r = diskcleanup::run(&ids);
        assert!(!r.success, "{:?} must be refused", ids);
        assert_eq!(r.freed_bytes, 0);
    }
}

#[test]
fn unknown_tweaks_are_refused() {
    assert!(tweaks::apply("disable_defender").is_err());
    assert!(tweaks::undo("disable_defender").is_err());
    assert!(tweaks::apply("").is_err());
}

#[test]
fn relaunch_as_admin_can_only_open_known_pages() {
    // The elevated copy is started with arguments NEXORA builds itself.
    assert_eq!(relaunch_args("../../evil", 42, false), "--open=care --wait-pid=42");
    assert_eq!(relaunch_args("care", 7, true), "--open=care --wait-pid=7 --care --full");
    assert!(safe_page("C:\\Windows").is_none());
    // And whatever arrives on the command line is filtered again.
    let i = parse_args(["--open=../../x", "--wait-pid=abc", "--exec=cmd.exe", "--full"].map(String::from));
    assert_eq!(i.page, None);
    assert_eq!(i.wait_pid, None);
}

#[test]
fn settings_from_the_page_are_clamped() {
    let s = AppSettings { battery_saver_at: 77, auto_clean_days: 999, keep_quarantine_days: 10_000, telemetry_enabled: true, theme: "<script>".into(), ..AppSettings::default() }.sanitized();
    assert_eq!(s.battery_saver_at, 100);
    assert_eq!(s.auto_clean_days, 7);
    assert!(s.keep_quarantine_days <= 90);
    assert!(!s.telemetry_enabled, "telemetry can never be switched on");
    assert_eq!(s.theme, "aurora");
}

#[test]
fn new_installs_get_safe_defaults() {
    let s = AppSettings::default();
    assert!(s.quarantine_enabled, "cleanups are restorable by default");
    assert!(!s.community_rules, "community rules start off");
    assert!(s.battery_mode && s.battery_saver_at == 100);
    assert_eq!(s.auto_clean_days, 7);
    assert!(!s.telemetry_enabled);
}

#[test]
fn battery_mode_does_nothing_without_a_battery() {
    // On a desktop (and the Linux test runner) enabling battery mode must refuse
    // without touching any power setting.
    if !battery::status().present {
        assert!(battery::enable(100).is_err());
    }
}

// ---------------- Protected locations, for both roles ----------------

#[test]
fn every_built_in_rule_stays_out_of_protected_places() {
    for r in CleanerRule::get_default_rules() {
        for p in &r.target_paths {
            // Rules clean what is inside their folders (the folder itself, such as
            // C:\Windows\Temp, always stays), so check a file within each one.
            let inside = p.join("nexora-example.tmp");
            assert!(hard_floor(&inside).is_ok(), "rule {} targets a protected place: {}", r.id, p.display());
        }
        assert!(!r.after_effect.is_empty(), "rule {} must say what happens after cleaning", r.id);
    }
}

#[test]
fn background_cleanup_only_uses_low_risk_default_rules() {
    // The same filter the tray's automatic cleanup applies.
    let auto: Vec<CleanerRule> = CleanerRule::all_rules(false).into_iter().filter(|r| r.enabled_by_default && r.risk_level == RiskLevel::Low).collect();
    for r in &auto {
        assert_ne!(r.category, "Developer", "{} must never run unattended", r.id);
        assert_ne!(r.id, "gpu_shader_cache", "shader caches cause stutter and are never cleaned unattended");
        assert_eq!(r.source, "builtin", "community rules never run unattended");
    }
}

#[test]
fn the_hard_floor_refuses_windows_core_for_any_caller() {
    for p in ["C:\\", "C:\\Windows", "C:\\Windows\\System32\\config\\SAM", "C:\\Users\\Sam", "C:\\Program Files", "C:\\pagefile.sys", "C:\\EFI\\Boot"] {
        assert!(hard_floor(Path::new(p)).is_err(), "{} must be refused", p);
    }
}

// ---------------- End to end: scan, clean, restore ----------------

fn write(p: &Path, data: &[u8]) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

#[test]
fn scan_clean_restore_round_trip_never_loses_a_file() {
    let junk = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    write(&junk.path().join("a.tmp"), b"aaaa");
    write(&junk.path().join("deep/b.tmp"), b"bb");
    write(&junk.path().join("notes.txt"), b"mine");

    let rule = CleanerRule {
        id: "it_rule".into(),
        name: "Integration".into(),
        category: "System".into(),
        target_paths: vec![junk.path().to_path_buf()],
        extensions: vec!["tmp".into()],
        enabled_by_default: true,
        source: "builtin".into(),
        ..Default::default()
    };
    let (summary, session) = CleanerEngine::scan(&[rule], &[]);
    assert_eq!(summary.total_files, 2, "only matching files are found");

    let db = AppDatabase::open(&home.path().join("db.json"), &home.path().join("q"));
    let result = CleanerEngine::clean(&session, &["it_rule".into()], &[], Some(db.quarantine_root()));
    assert_eq!(result.cleaned_files, 2);
    assert!(junk.path().join("notes.txt").exists(), "files outside the rule are untouched");
    assert!(!junk.path().join("a.tmp").exists());

    db.add_quarantine_records(
        result
            .quarantined_items
            .iter()
            .map(|i| QuarantineRecord { id: i.id.clone(), original_path: i.original_path.clone(), quarantined_path: i.quarantined_path.clone(), file_size: i.file_size, timestamp: "now".into() })
            .collect(),
    );
    for i in &result.quarantined_items {
        db.restore_quarantine_record(&i.id).expect("restore works");
    }
    assert_eq!(std::fs::read(junk.path().join("a.tmp")).unwrap(), b"aaaa");
    assert_eq!(std::fs::read(junk.path().join("deep/b.tmp")).unwrap(), b"bb");
}

#[test]
fn a_stale_scan_cannot_delete_files_that_changed() {
    let junk = tempfile::tempdir().unwrap();
    write(&junk.path().join("x.tmp"), b"old");
    let rule = CleanerRule { id: "it_rule".into(), target_paths: vec![junk.path().to_path_buf()], extensions: vec!["tmp".into()], enabled_by_default: true, source: "builtin".into(), ..Default::default() };
    let (_, session) = CleanerEngine::scan(&[rule], &[]);
    // The file is rewritten between scan and clean (an app started using it again).
    std::thread::sleep(std::time::Duration::from_millis(20));
    write(&junk.path().join("x.tmp"), b"new content");
    let r = CleanerEngine::clean(&session, &["it_rule".into()], &[], None);
    assert_eq!(r.cleaned_files, 0);
    assert!(junk.path().join("x.tmp").exists(), "a file that changed since the scan is kept");
}

#[test]
fn every_app_cache_rule_names_its_app_for_unattended_cleanup() {
    // Unattended cleanup skips a cache while its app is open. Any app cache rule
    // added later must say which program owns it, or this test fails.
    for r in CleanerRule::get_default_rules() {
        if r.category == "Browsers" || r.category == "Applications" || (r.category == "Gaming" && r.id != "gpu_shader_cache") {
            assert!(!nexora_core::cleaner::rules::owner_processes(&r.id).is_empty(), "{} needs owner_processes", r.id);
        }
    }
}
