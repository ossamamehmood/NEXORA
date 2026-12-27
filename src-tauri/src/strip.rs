//! The battery strip on the taskbar: each wireless device's picture and charge ("headphones 30%
//! mouse 93%") drawn straight onto the taskbar, just left of the tray, as plain text with no box.
//!
//! This is a native Windows window, not a web page. It is one tiny transparent window that lives
//! inside the taskbar window itself (so it slides away and back with an auto-hiding taskbar), drawn with
//! GDI, so it costs well under a megabyte, uses no GPU and no timers other than a 3-second tick
//! that only checks whether the taskbar moved. It exists only while a device with a battery is
//! known, and it hides during Game Mode and behind full-screen apps. Windows has no official place
//! for apps inside the taskbar, so it sits on top of the taskbar's empty part.

use std::path::PathBuf;
use std::sync::Mutex;

use nexora_core::system::devices::DeviceBattery;
use tauri::AppHandle;

static LATEST: Mutex<Vec<DeviceBattery>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn w(&self) -> i32 {
        self.right - self.left
    }
    pub fn h(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Where a strip of `width` pixels goes: the full height of a horizontal taskbar, ending just left
/// of the notification area. `None` for a side taskbar, a hidden one or one on another screen.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn place(taskbar: Rect, notify: Option<Rect>, screen: Rect, width: i32, scale: f64) -> Option<(i32, i32, i32, i32)> {
    if width <= 0 || taskbar.w() <= taskbar.h() || taskbar.h() < 20 {
        return None;
    }
    if taskbar.bottom <= screen.top + 4 || taskbar.top >= screen.bottom - 4 || taskbar.right <= screen.left || taskbar.left >= screen.right {
        return None;
    }
    let end = match notify {
        Some(n) if n.w() > 20 && n.left > taskbar.left + taskbar.w() / 2 => n.left,
        _ => taskbar.right - (340.0 * scale) as i32,
    };
    let x = (end - width - (6.0 * scale) as i32).max(taskbar.left);
    Some((x, taskbar.top, width, taskbar.h()))
}

#[cfg_attr(not(windows), allow(dead_code))]
/// The text shown for one device, like "93%".
pub fn label(b: &DeviceBattery) -> String {
    format!("{}%", b.percent.min(100))
}

#[cfg_attr(not(windows), allow(dead_code))]
/// A private Segoe MDL2 Assets code point (the icon font every Windows 10 and 11 PC has) for a device.
pub fn glyph(icon: &str) -> u16 {
    match icon {
        "headset" => 0xE7F6,
        "mouse" => 0xE962,
        "keyboard" => 0xE765,
        "controller" => 0xE7FC,
        _ => 0xE83F,
    }
}

fn cache_file() -> PathBuf {
    nexora_core::data_dir().join("devices-last.json")
}

/// The list from the last run, so the strip is there the moment NEXORA starts.
pub fn load_cache() -> Vec<DeviceBattery> {
    std::fs::read_to_string(cache_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_cache(list: &[DeviceBattery]) {
    let _ = std::fs::create_dir_all(nexora_core::data_dir());
    if let Ok(s) = serde_json::to_string(list) {
        let _ = std::fs::write(cache_file(), s);
    }
}

/// New device list from the device thread (an empty list hides the strip).
pub fn set(app: &AppHandle, list: Vec<DeviceBattery>) {
    if !list.is_empty() {
        save_cache(&list);
    }
    if let Ok(mut l) = LATEST.lock() {
        *l = list.clone();
    }
    native::update(app, list);
}

/// Re-checks position, full-screen and Game Mode now (the native tick does this too).
pub fn refresh(_app: &AppHandle) {
    native::poke();
}

#[cfg(not(windows))]
mod native {
    use super::*;
    pub fn update(_app: &AppHandle, _list: Vec<DeviceBattery>) {}
    pub fn poke() {}
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{POINT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Registry::RegGetValueW;
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WM_REDRAW: u32 = 0x8001; // WM_APP + 1
    const TICK_MS: u32 = 3000;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
    static RUNNING: AtomicBool = AtomicBool::new(false);
    /// True when the strip is a child of the taskbar window (it moves and hides with it).
    static EMBEDDED: AtomicBool = AtomicBool::new(false);
    /// Taskbar, tray area, light theme, hidden: what the last drawing was based on.
    type Seen = (Rect, Option<Rect>, bool, bool);
    static LAST: Mutex<Option<Seen>> = Mutex::new(None);

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn FindWindowExW(parent: *mut c_void, after: *mut c_void, class: *const u16, title: *const u16) -> *mut c_void;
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
        let mut r: windows_sys::Win32::Foundation::RECT = unsafe { std::mem::zeroed() };
        // SAFETY: a window handle Windows just gave us and a valid out pointer.
        if unsafe { GetWindowRect(h, &mut r) } == 0 {
            return None;
        }
        Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
    }

    /// The main taskbar and its notification area (clock and tray icons).
    fn taskbar() -> Option<(Rect, Option<Rect>)> {
        let class = wide("Shell_TrayWnd");
        let notify = wide("TrayNotifyWnd");
        // SAFETY: plain lookups of the shell's own windows by class name.
        unsafe {
            let tray = FindWindowW(class.as_ptr(), null());
            let bar = rect_of(tray)?;
            let n = rect_of(FindWindowExW(tray, null_mut(), notify.as_ptr(), null()));
            Some((bar, n))
        }
    }

    fn fullscreen_busy() -> bool {
        let mut s = 0i32;
        // SAFETY: valid out pointer.
        let hr = unsafe { SHQueryUserNotificationState(&mut s) };
        hr >= 0 && matches!(s, 2..=4)
    }

    /// True when Windows is set to the light theme, so the taskbar is light and text must be dark.
    fn light_taskbar() -> bool {
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let name = wide("SystemUsesLightTheme");
        let (mut data, mut size) = (1u32, 4u32);
        // SAFETY: valid strings and out pointers; HKEY_CURRENT_USER is the predefined handle.
        let r = unsafe { RegGetValueW(-2147483647i32 as _, key.as_ptr(), name.as_ptr(), 0x10, null_mut(), &mut data as *mut u32 as *mut c_void, &mut size) };
        r == 0 && data == 1
    }

    fn gaming() -> bool {
        APP.get().is_some_and(crate::background::is_gaming)
    }

    pub fn update(app: &AppHandle, list: Vec<DeviceBattery>) {
        let _ = APP.set(app.clone());
        if list.is_empty() {
            let h = HWND_RAW.load(Ordering::SeqCst);
            if h != 0 {
                // SAFETY: closing our own window; the thread ends when it is destroyed.
                unsafe { PostMessageW(h as *mut c_void, WM_CLOSE, 0, 0) };
            }
            return;
        }
        if RUNNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            std::thread::Builder::new().name("nexora-strip".into()).spawn(run).ok();
        } else {
            poke_msg(WM_REDRAW);
        }
    }

    pub fn poke() {
        if HWND_RAW.load(Ordering::SeqCst) != 0 {
            return poke_msg(WM_REDRAW);
        }
        // The window is gone (Explorer restarted, say): start it again if there is something to show.
        let list = LATEST.lock().map(|l| l.clone()).unwrap_or_default();
        if !list.is_empty() && !RUNNING.load(Ordering::SeqCst) {
            if let Some(app) = APP.get() {
                update(app, list);
            }
        }
    }

    fn poke_msg(m: u32) {
        let h = HWND_RAW.load(Ordering::SeqCst);
        if h != 0 {
            // SAFETY: posting to our own window; harmless if it is already gone.
            unsafe { PostMessageW(h as *mut c_void, m, 0, 0) };
        }
    }

    fn run() {
        // SAFETY: standard window class, window and message loop on one thread.
        unsafe {
            let hinst = GetModuleHandleW(null());
            let class = wide("NexoraBatteryStrip");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_HAND),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            let title = wide("NEXORA device batteries");
            // First choice: a child of the taskbar window, so it is part of the taskbar. It slides
            // away and back with an auto-hiding taskbar and is never left floating on the desktop.
            let tray_class = wide("Shell_TrayWnd");
            let tray = FindWindowW(tray_class.as_ptr(), null());
            let mut hwnd: *mut c_void = null_mut();
            if !tray.is_null() {
                hwnd = CreateWindowExW(0x0008_0000 | 0x0800_0000, class.as_ptr(), title.as_ptr(), 0x4000_0000 | 0x1000_0000 | 0x0400_0000, 0, 0, 1, 1, tray, null_mut(), hinst, null());
            }
            EMBEDDED.store(!hwnd.is_null(), Ordering::SeqCst);
            if hwnd.is_null() {
                // Fallback: a window on top of the taskbar.
                hwnd = CreateWindowExW(0x0008_0000 | 0x80 | 0x8 | 0x0800_0000, class.as_ptr(), title.as_ptr(), 0x8000_0000, 0, 0, 1, 1, null_mut(), null_mut(), hinst, null());
            }
            if hwnd.is_null() {
                RUNNING.store(false, Ordering::SeqCst);
                return;
            }
            HWND_RAW.store(hwnd as isize, Ordering::SeqCst);
            SetTimer(hwnd, 1, TICK_MS, None);
            redraw(hwnd, true);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            HWND_RAW.store(0, Ordering::SeqCst);
            RUNNING.store(false, Ordering::SeqCst);
            // Devices may have arrived while we were closing.
            let again = LATEST.lock().map(|l| !l.is_empty()).unwrap_or(false);
            if again {
                if let Some(app) = APP.get() {
                    let list = LATEST.lock().map(|l| l.clone()).unwrap_or_default();
                    update(app, list);
                }
            }
        }
    }

    unsafe extern "system" fn proc(hwnd: *mut c_void, msg: u32, wp: usize, lp: isize) -> isize {
        match msg {
            WM_REDRAW => {
                redraw(hwnd, true);
                0
            }
            0x0113 => {
                // WM_TIMER: redraw only if the taskbar, theme or visibility changed, else just stay on top.
                redraw(hwnd, false);
                0
            }
            0x007E | 0x02E0 => {
                // WM_DISPLAYCHANGE, WM_DPICHANGED
                redraw(hwnd, true);
                0
            }
            0x0021 => 3, // WM_MOUSEACTIVATE: never take focus from what you are typing in
            0x0202 => {
                // WM_LBUTTONUP: open NEXORA on the Devices page
                if let Some(app) = APP.get() {
                    let a = app.clone();
                    let _ = app.run_on_main_thread(move || crate::pet::open_page(&a, "devices"));
                }
                0
            }
            0x0002 => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    struct Part {
        icon: u16,
        bolt: bool,
        text: Vec<u16>,
        red: bool,
        icon_w: i32,
        x: i32,
    }

    /// Draws the strip and puts it in place. `force` redraws even when nothing seems to have changed.
    unsafe fn redraw(hwnd: *mut c_void, force: bool) {
        let list = LATEST.lock().map(|l| l.clone()).unwrap_or_default();
        let hide = list.is_empty() || fullscreen_busy() || gaming();
        let Some((bar, notify)) = taskbar() else {
            if !EMBEDDED.load(Ordering::SeqCst) {
                ShowWindow(hwnd, 0);
            }
            return;
        };
        let light = light_taskbar();
        let state = (bar, notify, light, hide);
        let same = LAST.lock().map(|l| *l == Some(state)).unwrap_or(false);
        if let Ok(mut l) = LAST.lock() {
            *l = Some(state);
        }
        if hide {
            ShowWindow(hwnd, 0);
            return;
        }
        if same && !force {
            // Nothing moved: just make sure nothing has climbed over us.
            SetWindowPos(hwnd, top_of_order(), 0, 0, 0, 0, 0x1 | 0x2 | 0x10 | 0x40);
            return;
        }
        let dpi = GetDpiForWindow(hwnd).max(96);
        let scale = dpi as f64 / 96.0;
        let px = |v: f64| (v * scale).round() as i32;

        let screen_dc = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen_dc);
        let face_icons = wide("Segoe MDL2 Assets");
        let face_text = wide("Segoe UI");
        let f_icon = CreateFontW(-px(17.0), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, face_icons.as_ptr());
        let f_text = CreateFontW(-px(15.0), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, face_text.as_ptr());

        let measure = |font: *mut c_void, s: &[u16]| -> (i32, i32) {
            SelectObject(mem, font);
            let mut sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(mem, s.as_ptr(), s.len() as i32, &mut sz);
            (sz.cx, sz.cy)
        };

        let (gap, between, pad) = (px(5.0), px(16.0), px(6.0));
        let mut parts: Vec<Part> = Vec::new();
        let mut x = pad;
        let mut line_h = px(18.0);
        for b in &list {
            let icon = glyph(&b.icon);
            let text: Vec<u16> = label(b).encode_utf16().collect();
            let (iw, ih) = measure(f_icon, &[icon]);
            let (tw, th) = measure(f_text, &text);
            line_h = line_h.max(ih).max(th);
            let bolt_w = if b.charging { measure(f_icon, &[0xE945]).0 } else { 0 };
            parts.push(Part { icon, bolt: b.charging, text, red: b.percent <= 15 && !b.charging, icon_w: iw + bolt_w, x });
            x += iw + bolt_w + gap + tw + between;
        }
        let width = x - between + pad;
        let anywhere = Rect { left: i32::MIN / 2, top: i32::MIN / 2, right: i32::MAX / 2, bottom: i32::MAX / 2 };
        let Some((px_x, px_y, w, h)) = place(bar, notify, anywhere, width, scale) else {
            // An auto-hiding taskbar that is tucked away has no usable size. Inside the taskbar the
            // strip simply goes with it, so leave it be; a floating one must hide.
            if !EMBEDDED.load(Ordering::SeqCst) {
                ShowWindow(hwnd, 0);
            }
            free_gdi(mem, screen_dc, &[f_icon, f_text]);
            return;
        };

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits: *mut c_void = null_mut();
        let dib = CreateDIBSection(mem, &bmi, 0, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            free_gdi(mem, screen_dc, &[f_icon, f_text]);
            return;
        }
        let old = SelectObject(mem, dib);
        SetBkMode(mem, 1);
        SetTextColor(mem, 0x00FF_FFFF);
        let top = (h - line_h) / 2;
        for p in &parts {
            SelectObject(mem, f_icon);
            TextOutW(mem, p.x, top, &p.icon, 1);
            if p.bolt {
                let (iw, _) = measure(f_icon, &[p.icon]);
                TextOutW(mem, p.x + iw, top, &0xE945u16, 1);
            }
            SelectObject(mem, f_text);
            TextOutW(mem, p.x + p.icon_w + gap, top, p.text.as_ptr(), p.text.len() as i32);
        }
        // GDI drew white on black. Turn the brightness into transparency and tint it.
        let (br, bg, bb) = if light { (24u32, 24, 24) } else { (255u32, 255, 255) };
        let buf = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        for (i, px32) in buf.iter_mut().enumerate() {
            let col = (i as i32) % w;
            let a = *px32 & 0xFF;
            let part = parts.iter().rev().find(|p| col >= p.x - gap);
            let (r, g, b) = match part {
                Some(p) if p.red => (255u32, 90, 90),
                _ => (br, bg, bb),
            };
            let a = a.max(1); // nearly invisible, but clickable anywhere on the strip
            *px32 = (a << 24) | ((r * a / 255) << 16) | ((g * a / 255) << 8) | (b * a / 255);
        }
        let dst = POINT { x: px_x, y: px_y };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        let embedded = EMBEDDED.load(Ordering::SeqCst);
        // A child is placed in the taskbar's own coordinates; a floating window in screen coordinates.
        let (wx, wy) = if embedded { (px_x - bar.left, px_y - bar.top) } else { (px_x, px_y) };
        UpdateLayeredWindow(hwnd, screen_dc, if embedded { null() } else { &dst }, &size, mem, &src, 0, &blend, 2);
        SetWindowPos(hwnd, top_of_order(), wx, wy, w, h, 0x10 | 0x40);
        SelectObject(mem, old);
        DeleteObject(dib);
        free_gdi(mem, screen_dc, &[f_icon, f_text]);
    }

    /// Above its siblings inside the taskbar, or topmost when it floats.
    fn top_of_order() -> *mut c_void {
        if EMBEDDED.load(Ordering::SeqCst) {
            null_mut()
        } else {
            -1isize as *mut c_void
        }
    }

    unsafe fn free_gdi(mem: *mut c_void, screen_dc: *mut c_void, fonts: &[*mut c_void]) {
        for f in fonts {
            DeleteObject(*f);
        }
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen_dc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const BAR: Rect = Rect { left: 0, top: 1040, right: 1920, bottom: 1080 };
    const TRAY: Rect = Rect { left: 1560, top: 1040, right: 1920, bottom: 1080 };

    fn dev(icon: &str, percent: u8, approx: bool) -> DeviceBattery {
        DeviceBattery { id: "x".into(), name: "x".into(), kind: "hid".into(), icon: icon.into(), percent, approx, wired: false, charging: false }
    }

    #[test]
    fn sits_just_left_of_the_tray_and_fills_the_bar_height() {
        let (x, y, w, h) = place(BAR, Some(TRAY), SCREEN, 200, 1.0).unwrap();
        assert_eq!((y, h), (1040, 40));
        assert_eq!(x + w + 6, 1560);
    }

    #[test]
    fn falls_back_when_the_tray_area_is_unknown() {
        let (x, _, w, _) = place(BAR, None, SCREEN, 150, 1.0).unwrap();
        assert!(x + w < 1920 - 300);
    }

    #[test]
    fn skips_nothing_to_show_side_bars_and_hidden_bars() {
        assert!(place(BAR, Some(TRAY), SCREEN, 0, 1.0).is_none());
        let side = Rect { left: 0, top: 0, right: 48, bottom: 1080 };
        assert!(place(side, None, SCREEN, 100, 1.0).is_none());
        let hidden = Rect { left: 0, top: 1078, right: 1920, bottom: 1118 };
        assert!(place(hidden, Some(TRAY), SCREEN, 100, 1.0).is_none());
    }

    #[test]
    fn labels_and_icons() {
        assert_eq!(label(&dev("mouse", 93, false)), "93%");
        assert_eq!(label(&dev("controller", 50, true)), "50%");
        assert_eq!(label(&dev("mouse", 250, false)), "100%");
        assert_eq!(glyph("headset"), 0xE7F6);
        assert_ne!(glyph("mouse"), glyph("keyboard"));
        assert_eq!(glyph("whatever"), 0xE83F);
    }

    #[test]
    fn the_cache_round_trips() {
        let list = vec![dev("mouse", 93, false), dev("headset", 30, false)];
        let s = serde_json::to_string(&list).unwrap();
        let back: Vec<DeviceBattery> = serde_json::from_str(&s).unwrap();
        assert_eq!(back, list);
    }
}
