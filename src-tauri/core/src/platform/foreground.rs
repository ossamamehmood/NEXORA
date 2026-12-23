//! Spots a game NEXORA has no profile for: the app in front must fill the whole
//! screen (exclusive or borderless fullscreen) and have a 3D graphics API loaded
//! (Direct3D, Vulkan or OpenGL). Browsers, video players and other everyday
//! fullscreen apps are excluded by name. Read-only: nothing is injected.

/// Everyday apps that go fullscreen with 3D graphics but aren't games.
pub const NOT_GAMES: &[&str] = &[
    "chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "opera_gx.exe", "brave.exe", "vivaldi.exe", "arc.exe", "iexplore.exe",
    "vlc.exe", "mpc-hc.exe", "mpc-hc64.exe", "mpc-be64.exe", "potplayermini64.exe", "potplayermini.exe", "wmplayer.exe", "mpv.exe",
    "video.ui.exe", "microsoft.media.player.exe", "photos.exe", "microsoft.photos.exe", "netflix.exe", "spotify.exe",
    "powerpnt.exe", "winword.exe", "excel.exe", "acrord32.exe", "acrobat.exe", "explorer.exe", "applicationframehost.exe",
    "obs64.exe", "obs32.exe", "discord.exe", "teams.exe", "ms-teams.exe", "zoom.exe", "slack.exe", "code.exe",
    "steamwebhelper.exe", "epicgameslauncher.exe", "nexora.exe", "msedgewebview2.exe", "searchhost.exe", "shellexperiencehost.exe",
    "startmenuexperiencehost.exe", "lockapp.exe", "screenclippinghost.exe", "snippingtool.exe", "mstsc.exe", "vmconnect.exe",
    "vmware.exe", "virtualboxvm.exe", "blender.exe", "unity.exe", "unrealeditor.exe", "photoshop.exe", "afterfx.exe", "premiere pro.exe",
    "signal.exe", "resolve.exe", "davinci resolve.exe", "kodi.exe", "plex.exe", "plexamp.exe",
];

/// Chat, notes and office apps are matched by name fragment, so every build and
/// helper of them is covered (WhatsApp ships as WhatsApp.exe, WhatsApp.Root.exe and more).
const NOT_GAME_FRAGMENTS: &[&str] = &[
    "whatsapp", "telegram", "messenger", "skype", "viber", "wechat", "weixin", "notion", "figma", "outlook", "onenote",
    "thunderbird", "webview", "electron", "cefsharp", "slack", "teams", "zoom", "discord", "dropbox", "onedrive",
];

pub fn is_not_game(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    NOT_GAMES.iter().any(|n| n.eq_ignore_ascii_case(name)) || NOT_GAME_FRAGMENTS.iter().any(|f| lower.contains(f))
}

/// 3D graphics libraries a game loads.
pub const GRAPHICS_DLLS: &[&str] = &["d3d9.dll", "d3d11.dll", "d3d12.dll", "vulkan-1.dll", "opengl32.dll", "d3d10.dll", "d3d8.dll"];

/// The process id of the window you're using right now.
pub fn foreground_pid() -> Option<u32> {
    #[cfg(windows)]
    {
        // SAFETY: two read-only Win32 queries.
        unsafe { win::foreground_pid() }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The process id of the fullscreen 3D app in front, if there is one.
pub fn fullscreen_3d_pid() -> Option<u32> {
    #[cfg(windows)]
    {
        // SAFETY: plain Win32 queries on the foreground window and a process
        // handle opened read-only and closed before returning.
        unsafe { win::fullscreen_3d_pid() }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        fn MonitorFromWindow(hwnd: *mut c_void, flags: u32) -> *mut c_void;
        fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
        fn GetShellWindow() -> *mut c_void;
        fn GetDesktopWindow() -> *mut c_void;
        fn GetWindowLongW(hwnd: *mut c_void, index: i32) -> i32;
        fn IsZoomed(hwnd: *mut c_void) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn K32EnumProcessModulesEx(process: *mut c_void, modules: *mut *mut c_void, cb: u32, needed: *mut u32, filter: u32) -> i32;
        fn K32GetModuleBaseNameW(process: *mut c_void, module: *mut c_void, name: *mut u16, size: u32) -> u32;
    }

    pub unsafe fn foreground_pid() -> Option<u32> {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        (pid != 0).then_some(pid)
    }

    pub unsafe fn fullscreen_3d_pid() -> Option<u32> {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || hwnd == GetShellWindow() || hwnd == GetDesktopWindow() {
            return None;
        }
        // A game in fullscreen has no title bar. An everyday app that is merely
        // maximized (WhatsApp, a browser, an editor) keeps its caption and is
        // "zoomed", so it is never mistaken for a game.
        const GWL_STYLE: i32 = -16;
        const WS_CAPTION: u32 = 0x00C0_0000;
        if (GetWindowLongW(hwnd, GWL_STYLE) as u32) & WS_CAPTION == WS_CAPTION || IsZoomed(hwnd) != 0 {
            return None;
        }
        let mut r = Rect::default();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return None;
        }
        const MONITOR_DEFAULTTONEAREST: u32 = 2;
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
        if mon.is_null() || GetMonitorInfoW(mon, &mut mi) == 0 {
            return None;
        }
        let m = mi.monitor;
        // The window must cover the entire monitor.
        if r.left > m.left || r.top > m.top || r.right < m.right || r.bottom < m.bottom {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        if loads_graphics(pid) {
            Some(pid)
        } else {
            None
        }
    }

    unsafe fn loads_graphics(pid: u32) -> bool {
        const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
        const PROCESS_VM_READ: u32 = 0x0010;
        let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut mods: Vec<*mut c_void> = vec![std::ptr::null_mut(); 1024];
        let mut needed = 0u32;
        const LIST_MODULES_ALL: u32 = 3;
        let ok = K32EnumProcessModulesEx(h, mods.as_mut_ptr(), (mods.len() * std::mem::size_of::<*mut c_void>()) as u32, &mut needed, LIST_MODULES_ALL);
        let mut found = false;
        if ok != 0 {
            let count = (needed as usize / std::mem::size_of::<*mut c_void>()).min(mods.len());
            let mut buf = [0u16; 260];
            for m in &mods[..count] {
                let n = K32GetModuleBaseNameW(h, *m, buf.as_mut_ptr(), buf.len() as u32) as usize;
                if n == 0 {
                    continue;
                }
                let name = String::from_utf16_lossy(&buf[..n]);
                if super::GRAPHICS_DLLS.iter().any(|g| g.eq_ignore_ascii_case(&name)) {
                    found = true;
                    break;
                }
            }
        }
        CloseHandle(h);
        found
    }
}


/// Seconds since the last keyboard or mouse input (GetLastInputInfo).
pub fn idle_seconds() -> u64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct LastInputInfo {
            size: u32,
            time: u32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetLastInputInfo(p: *mut LastInputInfo) -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTickCount() -> u32;
        }
        let mut i = LastInputInfo { size: std::mem::size_of::<LastInputInfo>() as u32, time: 0 };
        // SAFETY: valid, correctly sized LASTINPUTINFO; both calls are read-only.
        unsafe {
            if GetLastInputInfo(&mut i) == 0 {
                return 0;
            }
            (GetTickCount().wrapping_sub(i.time) / 1000) as u64
        }
    }
    #[cfg(not(windows))]
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyday_fullscreen_apps_are_not_games() {
        assert!(is_not_game("Chrome.exe"));
        assert!(is_not_game("vlc.exe"));
        assert!(!is_not_game("eldenring.exe"));
        for n in ["WhatsApp.exe", "WhatsApp.Root.exe", "WhatsAppDesktop.exe", "Telegram.exe", "ms-teams.exe", "Signal.exe"] {
            assert!(is_not_game(n), "{}", n);
        }
        assert!(!is_not_game("Hollow_Knight.exe") && !is_not_game("Signalis.exe"));
    }
}
