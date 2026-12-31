//! Two optional overlays, both off until you turn them on in Customize:
//!
//! * the **Dynamic Island**, a small glass pill at the top of the screen with the time. It opens when
//!   you point at it (music controls, app launcher) and pops open by itself for things worth seeing
//!   (battery plugged in or low, memory nearly full, what the agent did). The window is always exactly
//!   the size of the pill, so it never blocks anything around it;
//! * the **desktop clock**, big glass numbers on the desktop just below the island, behind your windows,
//!   which ignore the mouse.
//!
//! Both are only built while switched on and are destroyed when switched off or when Game Mode starts.

use nexora_core::storage::AppDatabase as Db;
use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

pub const ISLAND: &str = "island";
pub const CLOCK: &str = "clock";
/// The island starts as a small pill; the page asks for more room with `island_size`.
const ISLAND_W: f64 = 100.0;
const ISLAND_H: f64 = 32.0;
const CLOCK_W: f64 = 600.0;
const CLOCK_H: f64 = 210.0;
/// How far below the top of the screen the centred clock sits, so the island has room above it.
pub const CLOCK_TOP: f64 = 92.0;

/// What the island shows for a moment.
#[derive(Serialize, Clone)]
pub struct Note {
    pub icon: String,
    pub title: String,
    pub text: String,
    pub ms: u32,
}

/// Where the clock goes: "tr", "tl", "br", "bl" or "c". Pure, so it can be tested.
pub fn clock_spot(pos: &str, area: (i32, i32, i32, i32), size: (i32, i32), margin: i32) -> (i32, i32) {
    let (ax, ay, aw, ah) = area;
    let (w, h) = size;
    match pos {
        "tl" => (ax + margin, ay + margin),
        "bl" => (ax + margin, ay + ah - h - margin),
        "br" => (ax + aw - w - margin, ay + ah - h - margin),
        "c" => (ax + (aw - w) / 2, ay + (ah - h) / 2),
        "tc" => (ax + (aw - w) / 2, ay + margin),
        _ => (ax + aw - w - margin, ay + margin),
    }
}

fn build(app: &AppHandle, label: &str, query: &str, w: f64, h: f64, on_top: bool) -> Option<tauri::WebviewWindow> {
    let b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("index.html?{query}").into()))
        .title("NEXORA overlay")
        .inner_size(w, h)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(on_top)
        .always_on_bottom(!on_top)
        .focused(false)
        .focusable(false);
    let win = b.build().ok()?;
    crate::pet::no_border(&win);
    // The clock is pure display: clicks go straight through to whatever is underneath. The island is
    // exactly pill-sized, so it can take clicks without blocking anything else.
    if label == CLOCK {
        let _ = win.set_ignore_cursor_events(true);
    }
    Some(win)
}

/// True while Customize is open with the layout unlocked: the island and clock can be dragged.
static ARRANGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn settings_of(app: &AppHandle) -> nexora_core::storage::AppSettings {
    app.try_state::<Db>().map(|d| d.get_settings()).unwrap_or_default()
}

/// Where the island sits with no dragging: centred at the top.
fn island_base(app: &AppHandle, width: f64) -> Option<(i32, i32)> {
    let m = app.primary_monitor().ok()??;
    let scale = m.scale_factor();
    let (mx, my, mw) = (m.position().x, m.position().y, m.size().width as f64);
    Some((((mx as f64 + (mw - width * scale) / 2.0) as i32), my + (6.0 * scale) as i32))
}

/// Where the clock sits with no dragging.
fn clock_base(app: &AppHandle, pos: &str) -> Option<(i32, i32)> {
    let m = app.primary_monitor().ok()??;
    let scale = m.scale_factor();
    let wa = m.work_area();
    Some(clock_spot(
        pos,
        (wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32),
        ((CLOCK_W * scale) as i32, (CLOCK_H * scale) as i32),
        if pos == "tc" { (CLOCK_TOP * scale) as i32 } else { (24.0 * scale) as i32 },
    ))
}

fn place_island(app: &AppHandle, win: &tauri::WebviewWindow, width: f64) {
    let s = settings_of(app);
    if let Some((x, y)) = island_base(app, width) {
        let _ = win.set_position(PhysicalPosition::new(x + s.island_dx, y + s.island_dy));
    }
}

fn place_clock(app: &AppHandle, win: &tauri::WebviewWindow, pos: &str) {
    let s = settings_of(app);
    if let Some((x, y)) = clock_base(app, pos) {
        let _ = win.set_position(PhysicalPosition::new(x + s.clock_dx, y + s.clock_dy));
    }
}

/// Customize asks for the island and clock to become draggable (or not). Ignored while locked.
#[tauri::command]
pub fn overlay_arrange(app: AppHandle, on: bool) {
    let on = on && !settings_of(&app).layout_locked;
    ARRANGE.store(on, std::sync::atomic::Ordering::Relaxed);
    if let Some(w) = app.get_webview_window(CLOCK) {
        let _ = w.set_ignore_cursor_events(!on);
        // While arranging, the clock rides above other windows (including this app) so it can be grabbed;
        // afterwards it goes back under everything, on the desktop.
        if on {
            let _ = w.set_always_on_bottom(false);
            let _ = w.set_always_on_top(true);
        } else {
            let _ = w.set_always_on_top(false);
            let _ = w.set_always_on_bottom(true);
        }
    }
    let _ = app.emit("overlay-arrange", on);
}

/// Moves the island or the clock by a few pixels from Customize (arrow buttons), or puts it back.
/// Works without dragging, so it is the reliable way to place them. Ignored while the layout is locked.
#[tauri::command]
pub fn overlay_nudge(app: AppHandle, label: String, dx: i32, dy: i32, reset: bool) {
    let Some(db) = app.try_state::<Db>() else { return };
    let mut s = db.get_settings();
    if s.layout_locked {
        return;
    }
    if label == ISLAND {
        s.island_dx = if reset { 0 } else { s.island_dx + dx };
        s.island_dy = if reset { 0 } else { s.island_dy + dy };
    } else if label == CLOCK {
        s.clock_dx = if reset { 0 } else { s.clock_dx + dx };
        s.clock_dy = if reset { 0 } else { s.clock_dy + dy };
    } else {
        return;
    }
    db.update_settings(s);
    apply(&app);
}

/// A window was dragged: remember how far it is from its normal spot. Only while arranging.
#[tauri::command]
pub fn overlay_moved(app: AppHandle, label: String, x: i32, y: i32) {
    if !ARRANGE.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Some(db) = app.try_state::<Db>() else { return };
    let mut s = db.get_settings();
    if label == ISLAND {
        let Some(w) = app.get_webview_window(ISLAND) else { return };
        let width = w.inner_size().map(|s| s.width as f64 / w.scale_factor().unwrap_or(1.0)).unwrap_or(ISLAND_W);
        if let Some((bx, by)) = island_base(&app, width) {
            s.island_dx = x - bx;
            s.island_dy = y - by;
        }
    } else if label == CLOCK {
        if let Some((bx, by)) = clock_base(&app, &s.clock_pos) {
            s.clock_dx = x - bx;
            s.clock_dy = y - by;
        }
    } else {
        return;
    }
    db.update_settings(s);
}

/// Where a dragged overlay window is right now (physical pixels).
#[tauri::command]
pub fn overlay_pos(app: AppHandle, label: String) -> Option<(i32, i32)> {
    let w = app.get_webview_window(&label)?;
    let p = w.outer_position().ok()?;
    Some((p.x, p.y))
}

/// Moves an overlay window while it is being dragged (page-driven, so it works for windows that cannot
/// take focus). `done` saves where it ended up. Only while arranging.
#[tauri::command]
pub fn overlay_drag(app: AppHandle, label: String, x: i32, y: i32, done: bool) {
    if !ARRANGE.load(std::sync::atomic::Ordering::Relaxed) || (label != ISLAND && label != CLOCK) {
        return;
    }
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    if done {
        overlay_moved(app, label, x, y);
    }
}

/// The open windows, front first, for the island's window stack.
#[tauri::command]
pub async fn windows_list() -> Vec<crate::bar::WinEntry> {
    tauri::async_runtime::spawn_blocking(crate::bar::list_windows).await.unwrap_or_default()
}

/// Brings one of those windows forward.
#[tauri::command]
pub async fn window_focus(hwnd: i64) {
    let _ = tauri::async_runtime::spawn_blocking(move || crate::bar::focus_window(hwnd)).await;
}

/// The agent button on the dock: opens the island and starts listening (or the widget when the island is off).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn open_agent(app: &AppHandle) {
    if app.get_webview_window(ISLAND).is_some() {
        let _ = app.emit_to(ISLAND, "island-agent", ());
    } else {
        crate::widget::show(app);
    }
}

/// Builds or removes the overlays to match the settings. Safe to call at any time.
pub fn apply(app: &AppHandle) {
    let s = app.try_state::<Db>().map(|d| d.get_settings()).unwrap_or_default();
    let gaming = app.try_state::<nexora_core::gaming::GamingEngine>().map(|g| g.get_state().is_enabled).unwrap_or(false);
    // Island
    if s.island_on && !gaming {
        match app.get_webview_window(ISLAND) {
            Some(w) => {
                let width = w.inner_size().map(|s| s.width as f64 / w.scale_factor().unwrap_or(1.0)).unwrap_or(ISLAND_W);
                place_island(app, &w, width);
            }
            None => {
                if let Some(w) = build(app, ISLAND, "island", ISLAND_W, ISLAND_H, true) {
                    place_island(app, &w, ISLAND_W);
                }
            }
        }
    } else if let Some(w) = app.get_webview_window(ISLAND) {
        let _ = w.destroy();
    }
    // Clock
    if s.clock_on && !gaming {
        match app.get_webview_window(CLOCK) {
            Some(w) => {
                place_clock(app, &w, &s.clock_pos);
                let _ = app.emit("overlay-refresh", ());
            }
            None => {
                if let Some(w) = build(app, CLOCK, "clock", CLOCK_W, CLOCK_H, false) {
                    place_clock(app, &w, &s.clock_pos);
                }
            }
        }
    } else if let Some(w) = app.get_webview_window(CLOCK) {
        let _ = w.destroy();
    }
}

/// Shows a short message on the island (nothing happens if the island is off).
pub fn note(app: &AppHandle, icon: &str, title: &str, text: &str, ms: u32) {
    if app.get_webview_window(ISLAND).is_some() {
        let _ = app.emit_to(ISLAND, "island-note", Note { icon: icon.into(), title: title.into(), text: text.into(), ms });
    }
}

/// Watches battery and memory every 30 seconds, only while the island is on, and tells it what changed.
pub fn start_watch(app: AppHandle) {
    std::thread::Builder::new()
        .name("nexora-island".into())
        .spawn(move || {
            let (mut last_plugged, mut warned_low, mut warned_full, mut warned_ram) = (None::<bool>, false, false, false);
            let (mut tick, mut last_media) = (0u32, nexora_core::system::media::NowPlaying::default());
            loop {
                std::thread::sleep(std::time::Duration::from_secs(4));
                tick = tick.wrapping_add(1);
                // Music: every 4 seconds while the island exists, told to the page only when it changes.
                if app.get_webview_window(ISLAND).is_some() {
                    let now = nexora_core::system::media::now_playing();
                    if now != last_media {
                        let _ = app.emit_to(ISLAND, "island-media", now.clone());
                        last_media = now;
                    }
                }
                // Everything below is checked every 32 seconds.
                if tick % 8 != 0 {
                    continue;
                }
                // Game Mode started or ended, or a setting changed another way: make the windows match.
                if let Some(db) = app.try_state::<Db>() {
                    let s = db.get_settings();
                    let gaming = app.try_state::<nexora_core::gaming::GamingEngine>().map(|g| g.get_state().is_enabled).unwrap_or(false);
                    if (s.island_on && !gaming) != app.get_webview_window(ISLAND).is_some() || (s.clock_on && !gaming) != app.get_webview_window(CLOCK).is_some() {
                        apply(&app);
                    }
                }
                if app.get_webview_window(ISLAND).is_none() {
                    last_plugged = None;
                    continue;
                }
                let b = nexora_core::system::battery::status();
                if b.present {
                    let plugged = !b.on_battery;
                    if let Some(prev) = last_plugged {
                        if prev != plugged {
                            let pct = b.percent.map(|p| format!("{p}%")).unwrap_or_default();
                            if plugged {
                                note(&app, "plug", "Charging", &pct, 4000);
                            } else {
                                note(&app, "battery", "On battery", &pct, 4000);
                            }
                        }
                    }
                    last_plugged = Some(plugged);
                    let pct = b.percent.unwrap_or(100);
                    if b.on_battery && pct <= 20 && !warned_low {
                        warned_low = true;
                        note(&app, "battery-low", "Battery low", &format!("{pct}% left. Plug in soon."), 7000);
                    }
                    if !b.on_battery && pct <= 30 {
                        warned_low = false;
                    }
                    if !b.on_battery && pct >= 100 && !warned_full {
                        warned_full = true;
                        note(&app, "battery", "Fully charged", "You can unplug.", 5000);
                    }
                    if pct < 95 {
                        warned_full = false;
                    }
                }
                let m = memory_percent();
                if m >= 92 && !warned_ram {
                    warned_ram = true;
                    note(&app, "ram", "Memory is nearly full", &format!("{m}% in use. Try Free RAM."), 7000);
                } else if m < 80 {
                    warned_ram = false;
                }
            }
        })
        .ok();
}

fn memory_percent() -> u64 {
    let m = nexora_core::monitoring::TelemetryEngine::get_metrics();
    (m.used_memory_bytes * 100).checked_div(m.total_memory_bytes).unwrap_or(0)
}

/// The island asks for more room (or less) as it opens and closes. Always re-centred at the top.
#[tauri::command]
pub fn island_size(app: AppHandle, w: f64, h: f64) {
    let (w, h) = (w.clamp(60.0, 560.0), h.clamp(24.0, 280.0));
    if let Some(win) = app.get_webview_window(ISLAND) {
        let _ = win.set_size(LogicalSize::new(w, h));
        place_island(&app, &win, w);
    }
}

/// What is playing now, for the island when it opens.
#[tauri::command]
pub async fn media_now() -> Result<nexora_core::system::media::NowPlaying, String> {
    tauri::async_runtime::spawn_blocking(nexora_core::system::media::now_playing).await.map_err(|e| e.to_string())
}

/// Play/pause, next or previous in whatever is playing.
#[tauri::command]
pub async fn media_control(action: String) -> Result<(), String> {
    let c = nexora_core::system::media::Control::parse(&action).ok_or_else(|| "Unknown media button.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || nexora_core::system::media::control(c)).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::clock_spot;

    #[test]
    fn clock_goes_to_the_chosen_corner() {
        let area = (0, 0, 1920, 1040);
        let size = (380, 190);
        assert_eq!(clock_spot("tr", area, size, 24), (1516, 24));
        assert_eq!(clock_spot("tl", area, size, 24), (24, 24));
        assert_eq!(clock_spot("bl", area, size, 24), (24, 826));
        assert_eq!(clock_spot("br", area, size, 24), (1516, 826));
        assert_eq!(clock_spot("c", area, size, 24), (770, 425));
        assert_eq!(clock_spot("tc", area, size, 62), (770, 62));
        assert_eq!(clock_spot("nonsense", area, size, 24), (1516, 24));
        // A second screen to the left keeps its own offset.
        assert_eq!(clock_spot("tl", (-1920, 0, 1920, 1080), size, 24), (-1896, 24));
    }
}
