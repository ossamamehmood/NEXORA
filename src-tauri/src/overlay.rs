//! Two optional overlays, both off until you turn them on in Customize:
//!
//! * the **Dynamic Island**, a small pill at the top of the screen that shows the time and pops
//!   open for things worth seeing (battery plugged in or low, memory nearly full, what the agent did);
//! * the **desktop clock**, a big time and date that sits on the desktop behind your windows.
//!
//! Both are tiny transparent windows that ignore the mouse, so they never get in the way. They are
//! only built while switched on and are destroyed when switched off or when Game Mode starts. They
//! draw nothing and poll nothing while idle: the island is told what to show by events.

use nexora_core::storage::AppDatabase as Db;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

pub const ISLAND: &str = "island";
pub const CLOCK: &str = "clock";
const ISLAND_W: f64 = 380.0;
const ISLAND_H: f64 = 120.0;
const CLOCK_W: f64 = 380.0;
const CLOCK_H: f64 = 190.0;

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
    // Pure display: clicks go straight through to whatever is underneath.
    let _ = win.set_ignore_cursor_events(true);
    Some(win)
}

fn place_island(app: &AppHandle, win: &tauri::WebviewWindow) {
    let Ok(Some(m)) = app.primary_monitor() else { return };
    let scale = m.scale_factor();
    let (mx, my, mw) = (m.position().x, m.position().y, m.size().width as f64);
    let x = mx as f64 + (mw - ISLAND_W * scale) / 2.0;
    let _ = win.set_position(PhysicalPosition::new(x as i32, my + (6.0 * scale) as i32));
}

fn place_clock(app: &AppHandle, win: &tauri::WebviewWindow, pos: &str) {
    let Ok(Some(m)) = app.primary_monitor() else { return };
    let scale = m.scale_factor();
    let wa = m.work_area();
    let (x, y) = clock_spot(
        pos,
        (wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32),
        ((CLOCK_W * scale) as i32, (CLOCK_H * scale) as i32),
        (24.0 * scale) as i32,
    );
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// Builds or removes the overlays to match the settings. Safe to call at any time.
pub fn apply(app: &AppHandle) {
    let s = app.try_state::<Db>().map(|d| d.get_settings()).unwrap_or_default();
    let gaming = app.try_state::<nexora_core::gaming::GamingEngine>().map(|g| g.get_state().is_enabled).unwrap_or(false);
    // Island
    if s.island_on && !gaming {
        match app.get_webview_window(ISLAND) {
            Some(w) => place_island(app, &w),
            None => {
                if let Some(w) = build(app, ISLAND, "island", ISLAND_W, ISLAND_H, true) {
                    place_island(app, &w);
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
                let _ = app.emit_to(CLOCK, "overlay-refresh", ());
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
            loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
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
        assert_eq!(clock_spot("nonsense", area, size, 24), (1516, 24));
        // A second screen to the left keeps its own offset.
        assert_eq!(clock_spot("tl", (-1920, 0, 1920, 1080), size, 24), (-1896, 24));
    }
}
