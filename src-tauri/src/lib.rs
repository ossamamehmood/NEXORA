mod background;
mod bar;
mod commands;
mod crashlog;
mod devtray;
mod overlay;
mod pet;
mod widget;

use std::sync::Arc;

use nexora_core::cleaner::CleanerService;
use nexora_core::gaming::GamingEngine;
use nexora_core::storage::{AppDatabase, ClutterService, DuplicateService};
use tauri::{Emitter, Manager};

pub fn run() {
    // Started by NEXORA itself as the taskbar watchdog: wait, put the Windows taskbar back if needed, leave.
    if bar::watchdog_from_args() {
        return;
    }
    crashlog::install();
    crashlog::note("start");
    // A copy restarted with administrator rights waits for the old copy to close,
    // so the single-instance check doesn't send it back to the old window.
    let intent = nexora_core::platform::elevation::parse_args(std::env::args().skip(1));
    if let Some(pid) = intent.wait_pid {
        nexora_core::platform::elevation::wait_for_exit(pid, 8000);
    }
    let start_hidden = intent.tray;
    let throttle = nexora_core::system::throttle::Throttle::default();
    let launch: commands::Launch = Arc::new(std::sync::Mutex::new(Some(intent)));

    let database: commands::Db = Arc::new(AppDatabase::init());
    let cleaner: commands::Cleaner = Arc::new(CleanerService::default());
    let gaming = GamingEngine::init();

    let settings = database.get_settings();
    gaming.set_auto_mode(settings.auto_game_mode);
    gaming.set_streaming(settings.streaming);
    // Filled in once the app exists, so the game watcher can send notifications.
    let handle_slot: Arc<std::sync::OnceLock<tauri::AppHandle>> = Arc::new(std::sync::OnceLock::new());
    {
        let db = database.clone();
        let slot = handle_slot.clone();
        gaming.start_watcher(
            move || db.get_settings().game_preset,
            move |title, body| {
                if let Some(app) = slot.get() {
                    use tauri::Emitter;
                    let _ = app.emit("game-mode-changed", ());
                    background::notify(app, title, body);
                }
            },
        );
    }
    throttle.set_enabled(settings.smart_throttle);
    {
        let g = gaming.clone();
        throttle.start(move || g.get_state().is_enabled);
    }
    // Today's "PC over time" snapshot, off the start-up path.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(20));
        let _ = nexora_core::system::trends::record_today();
    });
    if settings.battery_mode {
        // Keep Energy Saver set for the active power plan (it may have been switched).
        let at = settings.battery_saver_at as u32;
        std::thread::spawn(move || {
            use nexora_core::system::battery;
            std::thread::sleep(std::time::Duration::from_secs(15));
            if battery::status().present && battery::current_threshold() != Some(at) {
                let _ = battery::enable(at);
            }
        });
    }
    if settings.start_with_windows {
        // Keep the sign-in entry pointing at this copy (it may have moved or been updated).
        std::thread::spawn(|| {
            let _ = nexora_core::platform::autostart::set(true);
        });
    }
    if settings.weekly_care {
        // Keep the weekly task pointing at this copy (portable copies can move).
        let (day, hour) = (settings.weekly_care_day.clone(), settings.weekly_care_hour);
        std::thread::spawn(move || {
            let _ = nexora_core::system::schedule::enable(&day, hour);
        });
    }

    let app = tauri::Builder::default()
        // Must be first: a second launch focuses the running window instead of
        // starting a second engine that could fight over Game Mode state.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            crashlog::note("another launch was handed to the copy that is already running");
            // Weekly care while NEXORA is already open: ask the window to start it.
            let intent = nexora_core::platform::elevation::parse_args(args.into_iter().skip(1));
            if intent.care {
                use tauri::Emitter;
                let _ = app.emit("launch-intent", intent.clone());
            }
            if !intent.tray {
                background::show_window(app);
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let _ = handle_slot.set(handle.clone());
            crashlog::note("setup");
            if let Err(e) = background::setup_tray(&handle) {
                eprintln!("tray: {}", e);
            }
            background::start_memory_care(handle.clone());
            devtray::start(handle.clone());
            bar::start(&handle);
            {
                // One time: the island and the big clock are on by default now, also for people who saw 2.26 and 2.27.
                let db = handle.state::<commands::Db>();
                let mut s = db.get_settings();
                if !s.layout_v2 {
                    s.layout_v2 = true;
                    s.widget_x = None;
                    s.widget_y = None;
                    db.update_settings(s.clone());
                }
                if !s.overlay_seeded {
                    s.overlay_seeded = true;
                    s.island_on = true;
                    s.clock_on = true;
                    db.update_settings(s);
                }
            }
            overlay::apply(&handle);
            overlay::start_watch(handle.clone());
            background::start_background_care(handle.clone());
            if !start_hidden {
                background::show_window(&handle);
            } else if handle.state::<commands::Db>().get_settings().widget_on_close {
                // Started quietly in the tray: the widget is the only thing on screen.
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(6));
                    widget::show(&h);
                });
            }
            crashlog::note("ready");
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == pet::LABEL {
                return;
            }
            if window.label() == widget::LABEL {
                match event {
                    tauri::WindowEvent::Moved(p) => {
                        widget::note_moved(p.x, p.y);
                        // The buddy follows if he is sitting on it.
                        let _ = window.app_handle().emit_to(pet::LABEL, "widget-moved", ());
                    }
                    tauri::WindowEvent::CloseRequested { .. } => widget::persist_position(window.app_handle()),
                    _ => {}
                }
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let to_tray = app.try_state::<commands::Db>().map(|db| db.get_settings().close_to_tray).unwrap_or(false);
                if to_tray {
                    api.prevent_close();
                    background::hide_to_tray(app);
                    static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                    if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        background::notify(app, "NEXORA is still here", "It's in the tray by the clock, keeping Game Mode and memory care ready. Right-click it to quit.");
                    }
                }
            }
        })
        .manage(database)
        .manage(cleaner)
        .manage::<commands::Dupes>(Arc::new(DuplicateService::default()))
        .manage::<commands::Clutter>(Arc::new(ClutterService::default()))
        .manage::<commands::Shortcuts>(Arc::new(nexora_core::storage::shortcuts::ShortcutService::default()))
        .manage::<commands::Leftovers>(Arc::new(nexora_core::system::leftovers::LeftoverService::default()))
        .manage(gaming.clone())
        .manage(throttle.clone())
        .manage(launch)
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
            commands::find_broken_shortcuts,
            commands::recycle_shortcuts,
            commands::get_quarantine_records,
            commands::restore_quarantine_record,
            commands::delete_quarantine_record,
            commands::delete_quarantine_records,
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
            commands::is_elevated,
            commands::set_ui_busy,
            commands::throttle_status,
            commands::list_tweaks,
            commands::apply_tweak,
            commands::undo_tweak,
            pet::pet_env,
            pet::pet_move,
            pet::pet_restack,
            pet::pet_refresh,
            pet::pet_save_pos,
            pet::agent_open,
            pet::agent_page,
            pet::voice_listen,
            pet::agent_do,
            pet::agent_listen,
            pet::pet_cursor,
            overlay::island_size,
            overlay::overlay_arrange,
            overlay::overlay_moved,
            overlay::overlay_drag,
            overlay::overlay_pos,
            overlay::windows_list,
            overlay::window_focus,
            overlay::media_now,
            overlay::media_control,
            widget::widget_show,
            widget::widget_disk_space,
            widget::widget_close,
            widget::widget_open_app,
            widget::voice_typing,
            overlay::overlay_nudge,
            widget::widget_set_locked,
            widget::widget_quick_scan,
            widget::widget_quick_clean,
            commands::export_tweak_setup,
            commands::import_tweak_setup,
            commands::list_trends,
            commands::task_progress,
            commands::battery_status,
            commands::open_windows_settings,
            commands::battery_health,
            commands::devices_snapshot,
            commands::devices_hid_report,
            commands::device_set_enabled,
            commands::device_eject,
            commands::system_drive_free,
            commands::notify,
            commands::hide_to_tray,
            commands::free_memory_now,
            commands::list_disk_cleanup,
            commands::run_disk_cleanup,
            commands::search_driver_updates,
            commands::install_driver_updates,
            commands::update_store_apps,
            commands::take_launch_intent,
            commands::restart_as_admin,
            commands::measure_fps,
            commands::list_fps_measurements,
            commands::clear_fps_measurements,
        ])
        .build(tauri::generate_context!())
        .expect("error while building NEXORA");

    app.run(move |_handle, event| {
        // Closing the last window in ultra-light tray mode must not end NEXORA.
        if let tauri::RunEvent::ExitRequested { api, code, .. } = &event {
            let to_tray = _handle.try_state::<commands::Db>().map(|db| db.get_settings().close_to_tray).unwrap_or(false);
            if code.is_none() && to_tray && !background::QUITTING.load(std::sync::atomic::Ordering::Relaxed) {
                api.prevent_exit();
            }
        }
        if let tauri::RunEvent::Exit = event {
            crashlog::note("exit");
            // Put every Game Mode change back before the process ends.
            bar::shutdown();
            gaming.shutdown();
            throttle.restore_all();
        }
    });
}
