//! The desktop buddy: Nex (boy) or Mira (girl), a small character that lives on the
//! desktop behind your windows, wanders around, naps, can be picked up and tossed,
//! and runs over to press the widget's buttons.
//!
//! It is a second tiny transparent window. It is only built while the widget is, it is
//! destroyed with it (and whenever Game Mode starts), and while the character is idle
//! or asleep nothing moves and nothing is polled. All the behaviour lives in the page;
//! this file only reports the screen layout and moves the window.

use nexora_core::storage::AppDatabase as Db;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "pet";
/// Window size in logical pixels.
const PET_W: f64 = 224.0;
const PET_H: f64 = 200.0;
/// Where the character's feet are inside the window (logical pixels from the top left).
pub const FEET_X: f64 = 112.0;
pub const FEET_Y: f64 = 196.0;
/// How far his legs hang over the widget's top edge when he sits on it.
const SEAT_OVERLAP: f64 = 22.0;

#[derive(Serialize, Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PetEnv {
    /// Usable desktop (without the taskbar) of the screen he is on, in physical pixels.
    pub area: Rect,
    pub scale: f64,
    pub pet: Rect,
    pub widget: Option<Rect>,
    pub feet_x: f64,
    pub feet_y: f64,
    pub seat_overlap: f64,
}

fn rect_of(w: &tauri::WebviewWindow) -> Option<Rect> {
    let p = w.outer_position().ok()?;
    let s = w.outer_size().ok()?;
    Some(Rect { x: p.x, y: p.y, w: s.width, h: s.height })
}

/// Where he sits when he is "home": on the top edge of the widget.
fn home_position(app: &AppHandle, scale: f64) -> Option<PhysicalPosition<i32>> {
    let widget = app.get_webview_window(crate::widget::LABEL)?;
    let r = rect_of(&widget)?;
    let x = r.x as f64 + r.w as f64 / 2.0 - FEET_X * scale;
    let y = r.y as f64 + SEAT_OVERLAP * scale - FEET_Y * scale;
    Some(PhysicalPosition::new(x as i32, y as i32))
}

/// Puts the pet window above the widget in the stack (both stay behind normal windows).
pub fn restack(app: &AppHandle) {
    for label in [LABEL, crate::widget::LABEL] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_always_on_bottom(false);
            let _ = w.set_always_on_bottom(true);
        }
    }
}

/// Builds (or refreshes) the buddy to match the settings.
pub fn show(app: &AppHandle) {
    let s = app.try_state::<Db>().map(|d| d.get_settings()).unwrap_or_default();
    // The buddy only lives while the widget does.
    if !s.pet_on || app.get_webview_window(crate::widget::LABEL).is_none() {
        close(app);
        return;
    }
    if app.get_webview_window(LABEL).is_some() {
        let _ = app.emit_to(LABEL, "pet-refresh", ());
        return;
    }
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html?pet".into()))
        .title("NEXORA buddy")
        .inner_size(PET_W, PET_H)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_bottom(true)
        .focused(false)
        .focusable(false)
        .build();
    let Ok(w) = built else { return };
    let scale = w.scale_factor().unwrap_or(1.0);
    if let Some(p) = home_position(app, scale) {
        let _ = w.set_position(p);
    }
    restack(app);
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}

/// Screen layout for the page: the usable area, where the window and the widget are.
#[tauri::command]
pub fn pet_env(app: AppHandle) -> Option<PetEnv> {
    let w = app.get_webview_window(LABEL)?;
    let m = w.current_monitor().ok().flatten().or_else(|| app.primary_monitor().ok().flatten())?;
    let a = m.work_area();
    Some(PetEnv {
        area: Rect { x: a.position.x, y: a.position.y, w: a.size.width, h: a.size.height },
        scale: w.scale_factor().unwrap_or(1.0),
        pet: rect_of(&w)?,
        widget: app.get_webview_window(crate::widget::LABEL).and_then(|x| rect_of(&x)),
        feet_x: FEET_X,
        feet_y: FEET_Y,
        seat_overlap: SEAT_OVERLAP,
    })
}

/// Moves the buddy (physical screen pixels, top left of his window).
#[tauri::command]
pub fn pet_move(app: AppHandle, x: i32, y: i32) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

/// Keeps him in front of the widget when he walks over to press a button.
#[tauri::command]
pub fn pet_restack(app: AppHandle) {
    restack(&app);
}

/// The settings changed (character, roaming, on or off): rebuild or refresh.
#[tauri::command]
pub fn pet_refresh(app: AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || show(&app));
}
