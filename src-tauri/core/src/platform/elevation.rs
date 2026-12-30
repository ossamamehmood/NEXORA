//! Administrator rights: check whether NEXORA has them, and restart with them
//! when the user asks. Windows shows its own UAC prompt; NEXORA never stores
//! credentials and never elevates on its own.

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;
    #[repr(C)]
    pub struct TokenElevation {
        pub is_elevated: u32,
    }
    #[link(name = "advapi32")]
    extern "system" {
        pub fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        pub fn GetTokenInformation(token: *mut c_void, class: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentProcess() -> *mut c_void;
        pub fn CloseHandle(h: *mut c_void) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn ShellExecuteW(
            hwnd: *mut c_void,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
}

/// True when this process runs with a full administrator token.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        // SAFETY: the token handle is opened here, only read, and closed before returning.
        unsafe { is_elevated_win() }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
unsafe fn is_elevated_win() -> bool {
    {
        const TOKEN_QUERY: u32 = 0x0008;
        const TOKEN_ELEVATION_CLASS: u32 = 20;
        let mut token = std::ptr::null_mut();
        if ffi::OpenProcessToken(ffi::GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = ffi::TokenElevation { is_elevated: 0 };
        let mut ret = 0u32;
        let ok = ffi::GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            &mut info as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<ffi::TokenElevation>() as u32,
            &mut ret,
        );
        ffi::CloseHandle(token);
        ok != 0 && info.is_elevated != 0
    }
}

/// Pages NEXORA may reopen on after a restart. Anything else opens Smart Care.
pub const PAGES: &[&str] = &["care", "cleaner", "protection", "performance", "taskmanager", "devices", "customize", "agent", "game", "apps", "clutter", "health", "history", "settings"];

pub fn safe_page(p: &str) -> Option<&'static str> {
    PAGES.iter().copied().find(|x| *x == p)
}

/// Arguments for the restarted copy: which page to open and which process to
/// wait for, so the single-instance check never sees two copies at once.
pub fn relaunch_args(page: &str, parent_pid: u32, full_scan: bool) -> String {
    let page = safe_page(page).unwrap_or("care");
    let then = if full_scan { " --care --full" } else { "" };
    format!("--open={} --wait-pid={}{}", page, parent_pid, then)
}

/// Starts this executable again with administrator rights. Windows asks the
/// user first; `Err` means they said no (or UAC is blocked), and nothing changed.
pub fn relaunch_as_admin(page: &str, full_scan: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let wide = |s: &str| -> Vec<u16> {
            use std::os::windows::ffi::OsStrExt;
            std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
        };
        let op = wide("runas");
        let file = wide(&exe.to_string_lossy());
        let params = wide(&relaunch_args(page, std::process::id(), full_scan));
        const SW_SHOWNORMAL: i32 = 1;
        let r = unsafe {
            ffi::ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), SW_SHOWNORMAL)
        };
        if r > 32 {
            Ok(())
        } else {
            Err("Windows didn't give administrator rights, so NEXORA keeps running as before.".into())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (page, full_scan);
        Err("Only available on Windows.".into())
    }
}

/// Parses `--open=` and `--wait-pid=` / `--care` from the command line.
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
pub struct LaunchIntent {
    pub page: Option<String>,
    pub wait_pid: Option<u32>,
    pub care: bool,
    /// Started by Windows at sign-in: stay in the tray.
    pub tray: bool,
    /// With `care`: start a Full scan rather than a Smart scan.
    pub full: bool,
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> LaunchIntent {
    let mut out = LaunchIntent::default();
    for a in args {
        if let Some(p) = a.strip_prefix("--open=") {
            out.page = safe_page(p).map(String::from);
        } else if let Some(p) = a.strip_prefix("--wait-pid=") {
            out.wait_pid = p.parse().ok();
        } else if a == "--care" {
            out.care = true;
        } else if a == "--tray" {
            out.tray = true;
        } else if a == "--full" {
            out.full = true;
        }
    }
    if out.care && out.page.is_none() {
        out.page = Some("care".into());
    }
    out
}

/// Waits (up to `max_ms`) for the copy that asked for the restart to exit.
pub fn wait_for_exit(pid: u32, max_ms: u64) {
    use sysinfo::{Pid, ProcessRefreshKind, System};
    let mut sys = System::new();
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < max_ms as u128 {
        sys.refresh_processes_specifics(ProcessRefreshKind::new());
        if sys.process(Pid::from_u32(pid)).is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_are_allowlisted() {
        let i = parse_args(["nexora.exe".into(), "--open=health".into(), "--wait-pid=42".into()]);
        assert_eq!(i.page.as_deref(), Some("health"));
        assert_eq!(i.wait_pid, Some(42));
        let bad = parse_args(["--open=../../evil".to_string(), "--wait-pid=x".into()]);
        assert_eq!(bad.page, None);
        assert_eq!(bad.wait_pid, None);
        let care = parse_args(["--care".to_string()]);
        assert!(care.care);
        assert_eq!(care.page.as_deref(), Some("care"));
    }

    #[test]
    fn relaunch_args_never_carry_unknown_pages() {
        assert_eq!(relaunch_args("game", 7, false), "--open=game --wait-pid=7");
        assert_eq!(relaunch_args("x\" & calc", 7, false), "--open=care --wait-pid=7");
        assert_eq!(relaunch_args("care", 7, true), "--open=care --wait-pid=7 --care --full");
        let i = parse_args(relaunch_args("care", 7, true).split(' ').map(String::from));
        assert!(i.care && i.full);
    }
}
