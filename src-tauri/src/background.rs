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
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(2));
                nexora_core::gaming::trim_own_memory();
            });
            return;
        }
        let _ = w.hide();
        let _ = app.emit("window-visible", false);
        std::thread::spawn(|| {
            // Give the page a moment to stop its timers first.
            std::thread::sleep(Duration::from_secs(3));
            nexora_core::gaming::trim_own_memory();
        });
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open NEXORA", true, None::<&str>)?;
    let scan = MenuItem::with_id(app, "scan", "Run a Smart scan", true, None::<&str>)?;
    let memory = MenuItem::with_id(app, "memory", "Free up memory now", true, None::<&str>)?;
    let game = MenuItem::with_id(app, "game", "Game Mode on / off", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit NEXORA", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &scan, &memory, &game, &sep, &quit])?;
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
