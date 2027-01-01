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

/// Removes the thin outline Windows 11 draws around a window (and the rounded-corner
/// frame), so the transparent buddy and widget windows show no box while they move.
/// On Windows 10 these settings don't exist and the calls simply fail, which is fine.
pub fn no_border(w: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(hwnd: *mut c_void, attr: u32, value: *const c_void, size: u32) -> i32;
        }
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWCP_DONOTROUND: u32 = 1;
        const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
        if let Ok(h) = w.hwnd() {
            let hwnd = h.0 as usize as *mut c_void;
            // SAFETY: a valid window handle of our own window and pointers to 4-byte values.
            unsafe {
                let none = DWMWA_COLOR_NONE;
                let square = DWMWCP_DONOTROUND;
                DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &none as *const u32 as *const c_void, 4);
                DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &square as *const u32 as *const c_void, 4);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = w;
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
    no_border(&w);
    let scale = w.scale_factor().unwrap_or(1.0);
    // "Stay where I put him": come back exactly where he was left, if that is still on a screen.
    let saved = match (s.pet_stay, s.pet_x, s.pet_y) {
        (true, Some(x), Some(y)) if on_a_screen(app, x, y) => Some(PhysicalPosition::new(x, y)),
        _ => None,
    };
    if let Some(p) = saved.or_else(|| home_position(app, scale)) {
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

fn on_a_screen(app: &AppHandle, x: i32, y: i32) -> bool {
    app.available_monitors()
        .map(|ms| {
            ms.iter().any(|m| {
                let (p, s) = (m.position(), m.size());
                x + 40 >= p.x && x < p.x + s.width as i32 - 40 && y + 40 >= p.y && y < p.y + s.height as i32 - 40
            })
        })
        .unwrap_or(true)
}

/// Remembers where he was dropped (only used when "stay where I put him" is on).
#[tauri::command]
pub fn pet_save_pos(app: AppHandle, x: i32, y: i32) {
    if let Some(db) = app.try_state::<Db>() {
        let mut s = db.get_settings();
        if s.pet_x != Some(x) || s.pet_y != Some(y) {
            s.pet_x = Some(x);
            s.pet_y = Some(y);
            db.update_settings(s);
        }
    }
}

/// Where the mouse pointer is, in screen pixels (for "Follow me").
#[tauri::command]
pub fn pet_cursor(app: AppHandle) -> Option<(i32, i32)> {
    app.cursor_position().ok().map(|p| (p.x as i32, p.y as i32))
}

/// Opens one of the buddy's fixed quick-action places (Downloads, Desktop, Task Manager ...).
#[tauri::command]
pub fn agent_open(id: String) -> Result<(), String> {
    nexora_core::system::agent::open(&id)
}

/// Shows NEXORA on one of its own pages.
pub fn open_page(app: &AppHandle, page: &str) {
    if let Some(page) = nexora_core::platform::elevation::safe_page(page) {
        crate::background::show_window(app);
        let _ = app.emit("launch-intent", serde_json::json!({ "page": page, "wait_pid": null, "care": false, "tray": false }));
    }
}

/// Opens NEXORA on one of its own pages (for "show me my devices").
#[tauri::command]
pub fn agent_page(app: AppHandle, page: String) -> Result<(), String> {
    nexora_core::platform::elevation::safe_page(&page).ok_or("That page isn't on the list.")?;
    open_page(&app, &page);
    Ok(())
}

/// Listens once through the microphone (offline, built-in Windows speech) for one of the
/// given phrases. Only runs when the person presses the mic button.
#[tauri::command]
pub async fn voice_listen(phrases: Vec<String>) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || nexora_core::system::voice::listen(&phrases)).await.map_err(|e| e.to_string())?
}

/// What the agent made of a sentence and did about it.
#[derive(serde::Serialize)]
pub struct AgentReply {
    /// False when the sentence is not something the agent does on Windows (the buddy's own
    /// commands and NEXORA pages are handled by the page).
    pub known: bool,
    pub ok: bool,
    pub reply: String,
}

/// Does what was said or typed: opens apps, settings, folders and sites, types into Notepad,
/// presses shortcuts. Runs on a worker thread because opening a window can take a few seconds.
#[tauri::command]
pub async fn agent_do(app: AppHandle, text: String) -> Result<AgentReply, String> {
    let note_app = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let plan = nexora_core::system::assistant::plan(&text);
        if !plan.known() {
            return AgentReply { known: false, ok: false, reply: plan.reply() };
        }
        if plan.refused.is_some() {
            return AgentReply { known: true, ok: false, reply: plan.reply() };
        }
        match nexora_core::system::assistant::run(&plan) {
            Ok(reply) => AgentReply { known: true, ok: true, reply },
            Err(e) => AgentReply { known: true, ok: false, reply: e },
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    if r.known {
        // The island, when it is on, shows what the agent did.
        crate::overlay::note(&note_app, "agent", if r.ok { "Done" } else { "Could not do that" }, &r.reply, 4500);
    }
    Ok(r)
}

/// Listens once for anything said (offline, built-in Windows speech). Only runs when the person
/// presses Speak, then the microphone closes by itself.
#[tauri::command]
pub async fn agent_listen(app: AppHandle) -> Result<Option<String>, String> {
    let auto = app.try_state::<Db>().map(|d| d.get_settings().speak_auto).unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || nexora_core::system::voice::listen_free(auto)).await.map_err(|e| e.to_string())?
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
