//! NEXORA in the background: the tray icon, closing to the tray, memory care,
//! start with Windows and Windows notifications. While the window is hidden the
//! page stops polling and NEXORA releases its own memory, so it stays very light.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use nexora_core::gaming::GamingEngine;
use nexora_core::monitoring::TelemetryEngine;
use nexora_core::system::maintenance::MaintenanceRoutines;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::commands::Db;

/// Unix seconds of the last memory care run (0 = never).
static LAST_CARE: AtomicU64 = AtomicU64::new(0);
/// The page has a job running (a scan, a cleanup), so its window must stay alive.
pub static UI_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set when the user really quits, so closing the last window may end the app.
pub static QUITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Shows a Windows notification if the user hasn't turned them off.
pub fn notify(app: &AppHandle, title: &str, body: &str) {
    let on = app.try_state::<Db>().map(|db| db.get_settings().notifications).unwrap_or(true);
    if on {
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

pub fn show_window(app: &AppHandle) {
    if app.get_webview_window("main").is_none() {
        // The interface was fully closed in ultra-light tray mode: build it again.
        if let Some(cfg) = app.config().app.windows.first() {
            let _ = tauri::WebviewWindowBuilder::from_config(app, cfg).and_then(|b| b.build());
        }
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit("window-visible", true);
    }
}

/// Goes to the tray. Ultra-light mode: when nothing is running in the window, the
/// whole interface (and its WebView2 helpers) is closed, leaving only NEXORA's
/// small engine for Game Mode, memory care and smart throttling. Clicking the tray
/// icon builds it again in about a second. If a scan or cleanup is running, the
/// window is only hidden so the job carries on.
pub fn hide_to_tray(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if !UI_BUSY.load(Ordering::Relaxed) {
            let _ = w.destroy();
            show_widget_if_wanted(app);
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(2));
                nexora_core::gaming::trim_own_memory();
            });
            return;
        }
        let _ = w.hide();
        let _ = app.emit("window-visible", false);
        show_widget_if_wanted(app);
        std::thread::spawn(|| {
            // Give the page a moment to stop its timers first.
            std::thread::sleep(Duration::from_secs(3));
            nexora_core::gaming::trim_own_memory();
        });
    }
}

fn show_widget_if_wanted(app: &AppHandle) {
    if app.try_state::<Db>().map(|d| d.get_settings().widget_on_close).unwrap_or(false) {
        // Built off the calling thread: window creation must not block the close handler.
        let app = app.clone();
        std::thread::spawn(move || crate::widget::show(&app));
    }
}

/// True while Game Mode is on.
pub fn is_gaming(app: &AppHandle) -> bool {
    app.state::<GamingEngine>().get_state().is_enabled
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open NEXORA", true, None::<&str>)?;
    let scan = MenuItem::with_id(app, "scan", "Run a Smart scan", true, None::<&str>)?;
    let memory = MenuItem::with_id(app, "memory", "Free up memory now", true, None::<&str>)?;
    let widget = MenuItem::with_id(app, "widget", "Show desktop widget", true, None::<&str>)?;
    let game = MenuItem::with_id(app, "game", "Game Mode on / off", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit NEXORA", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &scan, &memory, &widget, &game, &sep, &quit])?;
    let mut builder = TrayIconBuilder::with_id("nexora").tooltip("NEXORA").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show_window(app),
            "scan" => {
                show_window(app);
                let _ = app.emit("launch-intent", serde_json::json!({ "page": "care", "wait_pid": null, "care": true, "tray": false }));
            }
            "widget" => {
                let app = app.clone();
                std::thread::spawn(move || crate::widget::show(&app));
            }
            "memory" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let freed = memory_care_now();
                    notify(&app, "Memory freed", &freed_text(freed));
                });
            }
            "game" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let engine = app.state::<GamingEngine>().inner().clone();
                    let preset = app.state::<Db>().get_settings().game_preset;
                    let on = engine.get_state().is_enabled;
                    let r = if on { engine.disable("turned off from the tray", true) } else { engine.enable(nexora_core::gaming::Preset::parse(&preset)) };
                    let _ = app.emit("game-mode-changed", ());
                    match r {
                        Ok(s) if s.is_enabled => notify(&app, "Game Mode is on", "Background apps are paused and your game gets priority."),
                        Ok(_) => notify(&app, "Game Mode is off", "Everything Game Mode changed was put back."),
                        Err(e) => notify(&app, "Game Mode", &e),
                    }
                });
            }
            "quit" => {
                QUITTING.store(true, Ordering::Relaxed);
                crate::widget::persist_position(app);
                app.exit(0)
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn available_memory() -> u64 {
    let m = TelemetryEngine::get_metrics();
    m.total_memory_bytes.saturating_sub(m.used_memory_bytes)
}

/// Releases memory idle apps aren't using (the same as Performance > Free idle memory)
/// and returns how much more memory is available afterwards.
pub fn memory_care_now() -> u64 {
    let before = available_memory();
    let _ = MaintenanceRoutines::execute_task("trim_ram");
    std::thread::sleep(Duration::from_secs(2));
    LAST_CARE.store(now_secs(), Ordering::Relaxed);
    available_memory().saturating_sub(before)
}

fn freed_text(bytes: u64) -> String {
    if bytes >= 50 * 1024 * 1024 {
        format!("{:.1} GB more memory is free for your apps.", bytes as f64 / 1_073_741_824.0)
    } else {
        "Your apps were already using memory well. Nothing needed freeing.".into()
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Memory care: every N minutes (the user's choice), when RAM is at least 70% used
/// and no game is running, release memory held by idle apps. Quiet: no notification.
pub fn start_memory_care(app: AppHandle) {
    std::thread::Builder::new()
        .name("nexora-memory-care".into())
        .spawn(move || {
            let started = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(60));
                let Some(db) = app.try_state::<Db>() else { continue };
                let minutes = db.get_settings().memory_care_minutes as u64;
                if minutes == 0 {
                    continue;
                }
                let last = LAST_CARE.load(Ordering::Relaxed);
                let due = if last == 0 { started.elapsed().as_secs() >= minutes * 60 } else { now_secs().saturating_sub(last) >= minutes * 60 };
                if !due {
                    continue;
                }
                let m = TelemetryEngine::get_metrics();
                let busy = m.total_memory_bytes > 0 && m.used_memory_bytes * 100 / m.total_memory_bytes >= 70;
                // On battery NEXORA stays quiet: freeing memory costs a little power for little gain.
                let busy = busy && !nexora_core::system::battery::on_battery();
                let gaming = app.state::<GamingEngine>().get_state().is_enabled;
                if busy && !gaming {
                    memory_care_now();
                } else {
                    LAST_CARE.store(now_secs(), Ordering::Relaxed);
                }
            }
        })
        .ok();
}

// ---------------- Background care: auto clean, low disk, battery ----------------

fn stamp_path(name: &str) -> std::path::PathBuf {
    nexora_core::data_dir().join(name)
}

fn read_stamp(name: &str) -> u64 {
    std::fs::read_to_string(stamp_path(name)).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

fn write_stamp(name: &str) {
    let _ = std::fs::create_dir_all(nexora_core::data_dir());
    let _ = std::fs::write(stamp_path(name), now_secs().to_string());
}

/// The rules the unattended cleanup and the widget use: only low-risk junk that is
/// ticked by default (temp files, caches, old logs and crash reports). Never
/// admin-only rules: those folders (Windows Temp, C:\\AMD, ...) can be shared with
/// other accounts, so they're only cleaned when you press Run in the app. Caches of
/// apps that are open right now are skipped, because they may be writing to them.
fn safe_rules() -> Vec<nexora_core::cleaner::rules::CleanerRule> {
    use nexora_core::cleaner::rules::{CleanerRule, RiskLevel};
    let running: std::collections::HashSet<String> = TelemetryEngine::process_facts().into_iter().map(|f| f.name.to_ascii_lowercase()).collect();
    CleanerRule::all_rules(false)
        .into_iter()
        .filter(|r| r.enabled_by_default && r.risk_level == RiskLevel::Low && !r.requires_admin)
        .filter(|r| !nexora_core::cleaner::rules::owner_processes(&r.id).iter().any(|p| running.contains(*p)))
        .collect()
}

/// Looks only (nothing is deleted): how much safe junk there is right now. Returns (bytes, files).
pub fn quick_scan(app: &AppHandle) -> (u64, usize) {
    use nexora_core::cleaner::CleanerEngine;
    let Some(db) = app.try_state::<Db>() else { return (0, 0) };
    let rules = safe_rules();
    let _bg = nexora_core::platform::process::BackgroundMode::enter();
    let (summary, _session) = CleanerEngine::scan(&rules, &db.get_exclusions());
    (summary.total_bytes, summary.total_files)
}

/// Cleans the safe junk, in Windows' background mode, keeping restorable copies
/// when Quarantine is on. Returns (bytes, files).
pub fn auto_clean_now(app: &AppHandle) -> (u64, usize) {
    use nexora_core::cleaner::CleanerEngine;
    let Some(db) = app.try_state::<Db>() else { return (0, 0) };
    let settings = db.get_settings();
    let rules = safe_rules();
    let _bg = nexora_core::platform::process::BackgroundMode::enter();
    let (summary, session) = CleanerEngine::scan(&rules, &db.get_exclusions());
    if summary.total_files == 0 {
        return (0, 0);
    }
    let ids: Vec<String> = rules.iter().map(|r| r.id.clone()).collect();
    let qroot = db.quarantine_root().to_path_buf();
    let result = CleanerEngine::clean(&session, &ids, &[], if settings.quarantine_enabled { Some(qroot.as_path()) } else { None });
    crate::commands::record_clean(&db, &result);
    (result.cleaned_bytes, result.cleaned_files)
}

/// One light loop (a cheap check every 30 seconds) for everything NEXORA does
/// while it sits in the tray: battery changes, the low disk warning and
/// automatic cleanup. Heavy work only happens when you're away from the PC,
/// plugged in and not gaming.
pub fn start_background_care(app: AppHandle) {
    std::thread::Builder::new()
        .name("nexora-care".into())
        .spawn(move || {
            let started = Instant::now();
            let mut was_on_battery = nexora_core::system::battery::on_battery();
            let mut last_hourly: Option<Instant> = None;
            let mut last_devices: Option<Instant> = None;
            let mut was_gaming = false;
            loop {
                std::thread::sleep(Duration::from_secs(30));
                let Some(db) = app.try_state::<Db>() else { continue };
                let settings = db.get_settings();
                let gaming = app.state::<GamingEngine>().get_state().is_enabled;
                if gaming != was_gaming {
                    was_gaming = gaming;
                    crate::widget::on_game_changed(&app, gaming);
                }

                // Charger pulled or plugged in.
                let on_battery = nexora_core::system::battery::on_battery();
                if on_battery != was_on_battery {
                    was_on_battery = on_battery;
                    let _ = app.emit("power-changed", on_battery);
                    if on_battery && gaming {
                        notify(&app, "You're gaming on battery", "Games drain a laptop battery in an hour or two and the heat wears it out faster. Plug your charger back in, or save and quit when you can.");
                    }
                }

                // Low battery on a Bluetooth device or controller: checked every 10 minutes,
                // only if you left the alert on, never during a game, once per device per day.
                if settings.device_alerts && !gaming && last_devices.map_or(started.elapsed() > Duration::from_secs(120), |t| t.elapsed() > Duration::from_secs(600)) {
                    last_devices = Some(Instant::now());
                    let snap = nexora_core::system::devices::snapshot();
                    if let Some(b) = nexora_core::system::devices::low_one(&snap.batteries, 15) {
                        let key = format!("device-low-{}", b.name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>());
                        if now_secs().saturating_sub(read_stamp(&key)) > 86_400 {
                            write_stamp(&key);
                            notify(&app, &format!("{} battery is low", b.name), &format!("It's at {}{}%. Charge it soon so it doesn't cut out.", if b.approx { "about " } else { "" }, b.percent));
                        }
                    }
                }

                // The rest runs once an hour, starting 10 minutes after NEXORA starts.
                if started.elapsed() < Duration::from_secs(600) || last_hourly.is_some_and(|t| t.elapsed() < Duration::from_secs(3600)) {
                    continue;
                }
                last_hourly = Some(Instant::now());

                // Low disk warning, at most once a day.
                if settings.low_disk_alert && now_secs().saturating_sub(read_stamp("low-disk-warned")) > 86_400 {
                    let (free, total) = nexora_core::system::diskcleanup::system_drive_space();
                    if total > 0 && free < total / 10 && free < 15 * 1_073_741_824 {
                        write_stamp("low-disk-warned");
                        notify(&app, "Your Windows drive is almost full", &format!("Only {:.1} GB is left. Open NEXORA and run Smart Care to free space.", free as f64 / 1_073_741_824.0));
                    }
                }

                // Automatic cleanup: due, you're away, plugged in, no game, nothing else running.
                let days = settings.auto_clean_days as u64;
                let due = days > 0 && now_secs().saturating_sub(read_stamp("auto-clean")) >= days * 86_400;
                let away = nexora_core::platform::foreground::idle_seconds() >= 300;
                if due && away && !on_battery && !gaming && !UI_BUSY.load(Ordering::Relaxed) {
                    write_stamp("auto-clean");
                    let (bytes, files) = auto_clean_now(&app);
                    if bytes >= 50 * 1_048_576 {
                        let _ = app.emit("history-changed", ());
                        let restore = if settings.quarantine_enabled { format!(" You can restore anything from History for {} days.", settings.keep_quarantine_days) } else { String::new() };
                        notify(&app, "Cleaned up while you were away", &format!("{} of junk from {} files.{}", freed_size(bytes), files, restore));
                    }
                }
            }
        })
        .ok();
}

fn freed_size(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    } else {
        format!("{} MB", bytes / 1_048_576)
    }
}
