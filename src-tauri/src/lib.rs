mod commands;

use std::sync::Arc;

use nexora_core::cleaner::CleanerService;
use nexora_core::gaming::GamingEngine;
use nexora_core::storage::{AppDatabase, ClutterService, DuplicateService};
use tauri::Manager;

pub fn run() {
    let database: commands::Db = Arc::new(AppDatabase::init());
    let cleaner: commands::Cleaner = Arc::new(CleanerService::default());
    let gaming = GamingEngine::init();

    let settings = database.get_settings();
    gaming.set_auto_mode(settings.auto_game_mode);
    gaming.set_streaming(settings.streaming);
    {
        let db = database.clone();
        gaming.start_watcher(move || db.get_settings().game_preset);
    }

    let app = tauri::Builder::default()
        // Must be first: a second launch focuses the running window instead of
        // starting a second engine that could fight over Game Mode state.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .manage(database)
        .manage(cleaner)
        .manage::<commands::Dupes>(Arc::new(DuplicateService::default()))
        .manage::<commands::Clutter>(Arc::new(ClutterService::default()))
        .manage::<commands::Leftovers>(Arc::new(nexora_core::system::leftovers::LeftoverService::default()))
        .manage(gaming.clone())
        .invoke_handler(tauri::generate_handler![
            commands::get_system_overview,
            commands::get_realtime_metrics,
            commands::get_processes,
            commands::terminate_process,
            commands::run_system_diagnostics,
            commands::get_recycle_bin_info,
            commands::get_app_version,
            commands::get_cleaner_rules,
            commands::scan_cleaner,
            commands::execute_cleaner,
            commands::cancel_clean,
            commands::get_community_info,
            commands::get_protection_status,
            commands::run_quick_scan,
            commands::run_full_scan,
            commands::check_for_update,
            commands::list_power_plans,
            commands::set_power_plan,
            commands::deep_uninstall_start,
            commands::app_still_installed,
            commands::scan_leftovers,
            commands::remove_leftovers,
            commands::open_registry_backups,
            commands::install_update,
            commands::open_windows_security,
            commands::find_clutter,
            commands::recycle_clutter,
            commands::get_quarantine_records,
            commands::restore_quarantine_record,
            commands::delete_quarantine_record,
            commands::analyze_directory,
            commands::find_duplicates,
            commands::recycle_duplicates,
            commands::reveal_in_explorer,
            commands::get_known_folders,
            commands::get_startup_entries,
            commands::toggle_startup_entry,
            commands::get_installed_applications,
            commands::uninstall_application,
            commands::list_app_updates,
            commands::upgrade_app,
            commands::list_maintenance_tasks,
            commands::execute_maintenance_task,
            commands::get_app_settings,
            commands::save_app_settings,
            commands::get_scan_history,
            commands::get_clean_history,
            commands::add_exclusion,
            commands::remove_exclusion,
            commands::get_exclusions,
            commands::submit_beta_feedback,
            commands::get_beta_feedbacks,
            commands::get_sanitized_diagnostic_bundle,
            commands::get_gaming_mode_state,
            commands::toggle_gaming_mode,
            commands::detect_active_game,
            commands::get_background_process_candidates,
            commands::close_background_process,
            commands::get_custom_game_profiles,
            commands::add_custom_game_profile,
            commands::remove_custom_game_profile,
        ])
        .build(tauri::generate_context!())
        .expect("error while building NEXORA");

    app.run(move |_handle, event| {
        if let tauri::RunEvent::Exit = event {
            // Put every Game Mode change back before the process ends.
            gaming.shutdown();
        }
    });
}
