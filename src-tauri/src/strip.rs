//! A small strip on the taskbar, just left of the clock and tray, that shows every wireless
//! device with its picture and charge in plain readable text (headphones 82%, mouse 64% ...).
//!
//! It is one tiny transparent page that only exists while there is at least one device with a
//! battery, it is closed during Game Mode and whenever a full-screen app is in front, and it is
//! only moved or refreshed by the existing 20-second device thread, so it adds no timers of its own.
//! Windows has no official way to put widgets inside the taskbar, so this sits on top of its empty part.

use std::sync::Mutex;

use nexora_core::system::devices::DeviceBattery;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

use crate::commands::Db;

pub const LABEL: &str = "strip";
const ITEM_W: f64 = 74.0;
const PAD: f64 = 10.0;
const GAP: f64 = 6.0;

static LATEST: Mutex<Vec<DeviceBattery>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    fn w(&self) -> i32 {
        self.right - self.left
    }
    fn h(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Where the strip goes (physical pixels): vertically centred in a horizontal taskbar, ending just
/// left of the notification area. `None` when the taskbar is not a horizontal bar on this screen.
pub fn place(taskbar: Rect, notify: Option<Rect>, screen: Rect, count: usize, scale: f64) -> Option<(i32, i32, u32, u32)> {
    if count == 0 || taskbar.w() <= taskbar.h() || taskbar.h() < 20 {
        return None;
    }
    // A taskbar that is hidden (auto-hide) or on another screen is skipped.
    if taskbar.bottom <= screen.top + 4 || taskbar.top >= screen.bottom - 4 || taskbar.right <= screen.left || taskbar.left >= screen.right {
        return None;
    }
    let w = ((count as f64 * ITEM_W + PAD * 2.0) * scale).round() as i32;
    let h = (taskbar.h() - (10.0 * scale) as i32).clamp(24, (44.0 * scale) as i32);
    let end = match notify {
        Some(n) if n.w() > 20 && n.left > taskbar.left + taskbar.w() / 2 => n.left,
        _ => taskbar.right - (340.0 * scale) as i32,
    };
    let x = (end - w - (GAP * scale) as i32).max(taskbar.left);
    let y = taskbar.top + (taskbar.h() - h) / 2;
    Some((x, y, w as u32, h as u32))
}

#[cfg(windows)]
mod win {
    use super::Rect;
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn FindWindowExW(parent: *mut c_void, after: *mut c_void, class: *const u16, title: *const u16) -> *mut c_void;
        fn GetWindowRect(hwnd: *mut c_void, rect: *mut WinRect) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHQueryUserNotificationState(state: *mut i32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn rect_of(h: *mut c_void) -> Option<Rect> {
        if h.is_null() {
            return None;
        }
        let mut r = WinRect::default();
        // SAFETY: a window handle Windows just gave us and a valid out pointer.
        if unsafe { GetWindowRect(h, &mut r) } == 0 {
            return None;
        }
        Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
    }

    /// The main taskbar and its notification area (clock and tray icons).
    pub fn taskbar() -> Option<(Rect, Option<Rect>)> {
        let class = wide("Shell_TrayWnd");
        let notify = wide("TrayNotifyWnd");
        // SAFETY: plain lookups of the shell's own windows by class name.
        unsafe {
            let tray = FindWindowW(class.as_ptr(), std::ptr::null());
            let bar = rect_of(tray)?;
            let n = rect_of(FindWindowExW(tray, std::ptr::null_mut(), notify.as_ptr(), std::ptr::null()));
            Some((bar, n))
        }
    }

    /// True when a full-screen app, game or presentation is in front.
    pub fn fullscreen_busy() -> bool {
        let mut s = 0i32;
        // SAFETY: valid out pointer.
        let hr = unsafe { SHQueryUserNotificationState(&mut s) };
        hr >= 0 && matches!(s, 2..=4)
    }
}

#[cfg(not(windows))]
mod win {
    use super::Rect;
    pub fn taskbar() -> Option<(Rect, Option<Rect>)> {
        None
    }
    pub fn fullscreen_busy() -> bool {
        false
    }
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}

/// New device list from the device thread.
pub fn set(app: &AppHandle, list: Vec<DeviceBattery>) {
    if let Ok(mut l) = LATEST.lock() {
        *l = list;
    }
    refresh(app);
}

/// Shows, moves or hides the strip to match the settings, the devices and the screen.
pub fn refresh(app: &AppHandle) {
    let on = app.try_state::<Db>().is_some_and(|d| d.get_settings().device_strip);
    let list = LATEST.lock().map(|l| l.clone()).unwrap_or_default();
    if !on || list.is_empty() || crate::background::is_gaming(app) || win::fullscreen_busy() {
        return close(app);
    }
    let Some((bar, notify)) = win::taskbar() else { return close(app) };
    let Some(mon) = app.primary_monitor().ok().flatten() else { return close(app) };
    let scale = mon.scale_factor();
    let (mp, ms) = (mon.position(), mon.size());
    let screen = Rect { left: mp.x, top: mp.y, right: mp.x + ms.width as i32, bottom: mp.y + ms.height as i32 };
    let Some((x, y, w, h)) = place(bar, notify, screen, list.len(), scale) else { return close(app) };
    let win = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => {
            let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html?strip".into()))
                .title("NEXORA device batteries")
                .inner_size(200.0, 40.0)
                .resizable(false)
                .maximizable(false)
                .minimizable(false)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .visible(false)
                .focused(false)
                .focusable(false)
                .build();
            let Ok(w) = built else { return };
            crate::pet::no_border(&w);
            w
        }
    };
    let _ = win.set_size(PhysicalSize::new(w, h));
    let _ = win.set_position(PhysicalPosition::new(x, y));
    let _ = win.set_always_on_top(true);
    let _ = win.show();
    let _ = app.emit_to(LABEL, "strip-data", list);
}

/// What the strip page shows (it asks once when it opens, then listens for updates).
#[tauri::command]
pub fn strip_data() -> Vec<DeviceBattery> {
    LATEST.lock().map(|l| l.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const BAR: Rect = Rect { left: 0, top: 1040, right: 1920, bottom: 1080 };
    const TRAY: Rect = Rect { left: 1560, top: 1040, right: 1920, bottom: 1080 };

    #[test]
    fn sits_just_left_of_the_tray_and_centred_in_the_bar() {
        let (x, y, w, h) = place(BAR, Some(TRAY), SCREEN, 2, 1.0).unwrap();
        assert_eq!(w, 168);
        assert_eq!(x + w as i32 + 6, 1560);
        assert!(y >= BAR.top && y + h as i32 <= BAR.bottom);
        assert_eq!(y - BAR.top, BAR.bottom - (y + h as i32));
    }

    #[test]
    fn falls_back_when_the_tray_area_is_unknown() {
        let (x, _, w, _) = place(BAR, None, SCREEN, 1, 1.0).unwrap();
        assert!(x + (w as i32) < 1920 - 300);
    }

    #[test]
    fn skips_nothing_to_show_side_bars_and_hidden_bars() {
        assert!(place(BAR, Some(TRAY), SCREEN, 0, 1.0).is_none());
        let side = Rect { left: 0, top: 0, right: 48, bottom: 1080 };
        assert!(place(side, None, SCREEN, 2, 1.0).is_none());
        let hidden = Rect { left: 0, top: 1078, right: 1920, bottom: 1118 };
        assert!(place(hidden, Some(TRAY), SCREEN, 2, 1.0).is_none());
    }

    #[test]
    fn scales_with_the_screen() {
        let bar = Rect { left: 0, top: 1620, right: 2880, bottom: 1680 };
        let tray = Rect { left: 2300, top: 1620, right: 2880, bottom: 1680 };
        let screen = Rect { left: 0, top: 0, right: 2880, bottom: 1680 };
        let (_, _, w, h) = place(bar, Some(tray), screen, 3, 1.5).unwrap();
        assert_eq!(w, ((3.0 * ITEM_W + PAD * 2.0) * 1.5) as u32);
        assert!(h <= 66);
    }
}
