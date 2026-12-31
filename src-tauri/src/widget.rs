//! The desktop widget: a tiny frameless window with live CPU, memory and disk,
//! one-click memory freeing, a quick junk scan and clean, and a Game Mode switch.
//!
//! It is built only when it is wanted (when you close the window to the tray, or
//! from the tray menu) and destroyed when you close it, so it costs nothing while
//! hidden. While it is open the page asks for fresh numbers every three seconds and
//! stops asking whenever the widget isn't visible.

use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

use nexora_core::storage::AppDatabase as Db;
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "widget";
const WIDTH: f64 = 208.0;
const HEIGHT: f64 = 238.0;

const NO_POS: i32 = i32::MIN;
static LAST_X: AtomicI32 = AtomicI32::new(NO_POS);
static LAST_Y: AtomicI32 = AtomicI32::new(NO_POS);

/// Remembers where the widget was dragged to (called from the window's Moved event).
pub fn note_moved(x: i32, y: i32) {
    LAST_X.store(x, Ordering::Relaxed);
    LAST_Y.store(y, Ordering::Relaxed);
}

/// Saves the last position so a locked widget comes back to the same spot.
pub fn persist_position(app: &AppHandle) {
    let (x, y) = (LAST_X.load(Ordering::Relaxed), LAST_Y.load(Ordering::Relaxed));
    if x == NO_POS || y == NO_POS {
        return;
    }
    if let Some(db) = app.try_state::<Db>() {
        let mut s = db.get_settings();
        if s.widget_x != Some(x) || s.widget_y != Some(y) {
            s.widget_x = Some(x);
            s.widget_y = Some(y);
            db.update_settings(s);
        }
    }
}

/// True when the point sits on one of the connected screens (a saved position can be
/// off screen after a monitor is unplugged).
fn on_a_screen(app: &AppHandle, x: i32, y: i32) -> bool {
    app.available_monitors().map(|ms| {
        ms.iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            x >= p.x - 20 && y >= p.y - 20 && x < p.x + s.width as i32 - 60 && y < p.y + s.height as i32 - 60
        })
    }).unwrap_or(false)
}

fn default_position(app: &AppHandle) -> Option<PhysicalPosition<i32>> {
    let m = app.primary_monitor().ok().flatten()?;
    let scale = m.scale_factor();
    let (p, s) = (m.position(), m.size());
    // Centred under the big clock (which sits just below the island), with room above for the buddy
    // who sits on the widget's top edge.
    let x = p.x + (s.width as i32 - (WIDTH * scale) as i32) / 2;
    let y = p.y + ((crate::overlay::CLOCK_TOP + 196.0 + 100.0) * scale) as i32;
    Some(PhysicalPosition::new(x, y))
}

/// Opens the widget (or brings it forward if it's already open).
pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.show();
        crate::pet::show(app);
        return;
    }
    let s = app.try_state::<Db>().map(|d| d.get_settings()).unwrap_or_default();
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html?widget".into()))
        .title("NEXORA widget")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        // Desktop only: it sits behind every other window and never covers a browser or Explorer.
        .always_on_bottom(true)
        .focused(false)
        // Clicking it never pulls it in front of the window you are working in.
        .focusable(false)
        .build();
    let Ok(w) = built else { return };
    crate::pet::no_border(&w);
    let spot = match (s.widget_x, s.widget_y) {
        (Some(x), Some(y)) if on_a_screen(app, x, y) => Some(PhysicalPosition::new(x, y)),
        _ => default_position(app),
    };
    if let Some(p) = spot {
        let _ = w.set_position(p);
        note_moved(p.x, p.y);
    }
    crate::pet::show(app);
}

/// Closes the widget completely so it uses no memory.
pub fn close(app: &AppHandle) {
    persist_position(app);
    crate::pet::close(app);
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(2));
            nexora_core::gaming::trim_own_memory();
        });
    }
}

/// Game Mode starts: the widget goes away so the game gets every bit of CPU, memory
/// and GPU. When the game ends it comes back, but only if NEXORA's window isn't open.
pub fn on_game_changed(app: &AppHandle, gaming: bool) {
    if gaming {
        close(app);
        return;
    }
    let window_open = app.get_webview_window("main").map(|w| w.is_visible().unwrap_or(false)).unwrap_or(false);
    let wanted = app.try_state::<Db>().map(|d| d.get_settings().widget_on_close).unwrap_or(false);
    if wanted && !window_open {
        show(app);
    }
}

#[tauri::command]
pub fn widget_show(app: AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || show(&app));
}

/// Free and total space on the Windows drive, for the widget's disk ring.
#[tauri::command]
pub fn widget_disk_space() -> (u64, u64) {
    nexora_core::system::diskcleanup::system_drive_space()
}

#[tauri::command]
pub fn widget_close(app: AppHandle) {
    close(&app);
}

/// Presses Win+H, which opens Windows voice typing. It writes what you say into the box that has focus,
/// and works on PCs where the offline speech recognizer is missing.
#[tauri::command]
pub fn voice_typing() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        }
        const KEYUP: u32 = 2;
        // SAFETY: plain keyboard events with fixed key codes (left Windows key and H).
        unsafe {
            keybd_event(0x5B, 0, 0, 0);
            keybd_event(0x48, 0, 0, 0);
            keybd_event(0x48, 0, KEYUP, 0);
            keybd_event(0x5B, 0, KEYUP, 0);
        }
    }
}

#[tauri::command]
pub fn widget_open_app(app: AppHandle) {
    crate::background::show_window(&app);
}

#[tauri::command]
pub fn widget_set_locked(app: AppHandle, on: bool) {
    persist_position(&app);
    if let Some(db) = app.try_state::<Db>() {
        let mut s = db.get_settings();
        s.widget_locked = on;
        db.update_settings(s);
    }
}

/// How much safe junk there is (nothing is deleted).
#[tauri::command]
pub async fn widget_quick_scan(app: AppHandle) -> Result<(u64, usize), String> {
    tauri::async_runtime::spawn_blocking(move || crate::background::quick_scan(&app)).await.map_err(|e| e.to_string())
}

/// Cleans that safe junk. Restorable copies are kept when Quarantine is on.
#[tauri::command]
pub async fn widget_quick_clean(app: AppHandle) -> Result<(u64, usize), String> {
    tauri::async_runtime::spawn_blocking(move || crate::background::auto_clean_now(&app)).await.map_err(|e| e.to_string())
}
