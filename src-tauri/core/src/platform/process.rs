//! Process priority, Efficiency Mode (EcoQoS) and working-set control.

/// Priority classes NEXORA may set. Realtime is intentionally absent: it can
/// starve input, audio and the OS itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

impl Priority {
    pub fn to_win(self) -> u32 {
        match self {
            Priority::Idle => 0x0000_0040,
            Priority::BelowNormal => 0x0000_4000,
            Priority::Normal => 0x0000_0020,
            Priority::AboveNormal => 0x0000_8000,
            Priority::High => 0x0000_0080,
        }
    }

    /// Maps a raw Windows priority class; Realtime is reported as High so it can
    /// never be written back.
    pub fn from_win(v: u32) -> Option<Self> {
        Some(match v {
            0x0000_0040 => Priority::Idle,
            0x0000_4000 => Priority::BelowNormal,
            0x0000_0020 => Priority::Normal,
            0x0000_8000 => Priority::AboveNormal,
            0x0000_0080 | 0x0000_0100 => Priority::High,
            _ => return None,
        })
    }

    pub fn parse(s: &str) -> Priority {
        match s.to_ascii_lowercase().replace(['_', ' '], "").as_str() {
            "high" => Priority::High,
            "abovenormal" => Priority::AboveNormal,
            "belownormal" => Priority::BelowNormal,
            "idle" | "low" => Priority::Idle,
            _ => Priority::Normal,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Priority::Idle => "Idle",
            Priority::BelowNormal => "BelowNormal",
            Priority::Normal => "Normal",
            Priority::AboveNormal => "AboveNormal",
            Priority::High => "High",
        }
    }
}

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;
    pub type Handle = *mut c_void;
    pub const PROCESS_SET_QUOTA: u32 = 0x0100;
    pub const PROCESS_SET_INFORMATION: u32 = 0x0200;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    pub const PROCESS_POWER_THROTTLING: i32 = 4; // ProcessPowerThrottling
    pub const THROTTLE_VERSION: u32 = 1;
    pub const THROTTLE_EXECUTION_SPEED: u32 = 0x1;

    #[repr(C)]
    pub struct PowerThrottlingState {
        pub version: u32,
        pub control_mask: u32,
        pub state_mask: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        pub fn CloseHandle(h: Handle) -> i32;
        pub fn GetPriorityClass(h: Handle) -> u32;
        pub fn SetPriorityClass(h: Handle, class: u32) -> i32;
        pub fn SetProcessInformation(h: Handle, class: i32, info: *const c_void, size: u32) -> i32;
        pub fn K32EmptyWorkingSet(h: Handle) -> i32;
    }

    /// RAII process handle.
    pub struct Proc(pub Handle);
    impl Proc {
        pub fn open(pid: u32, access: u32) -> Option<Proc> {
            if pid == 0 || pid == 4 {
                return None;
            }
            let h = unsafe { OpenProcess(access, 0, pid) };
            if h.is_null() {
                None
            } else {
                Some(Proc(h))
            }
        }
    }
    impl Drop for Proc {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

/// Reads a process priority class.
pub fn get_priority(pid: u32) -> Option<Priority> {
    #[cfg(windows)]
    {
        let p = ffi::Proc::open(pid, ffi::PROCESS_QUERY_LIMITED_INFORMATION)?;
        let raw = unsafe { ffi::GetPriorityClass(p.0) };
        Priority::from_win(raw)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Sets a process priority class. Returns true on success.
pub fn set_priority(pid: u32, prio: Priority) -> bool {
    #[cfg(windows)]
    {
        match ffi::Proc::open(pid, ffi::PROCESS_SET_INFORMATION | ffi::PROCESS_QUERY_LIMITED_INFORMATION) {
            Some(p) => unsafe { ffi::SetPriorityClass(p.0, prio.to_win()) != 0 },
            None => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, prio);
        false
    }
}

/// Turns Windows Efficiency Mode (EcoQoS execution-speed throttling) on, or
/// hands the decision back to Windows when `on` is false. This is the same
/// switch Task Manager's "Efficiency mode" uses and is fully reversible.
pub fn set_efficiency_mode(pid: u32, on: bool) -> bool {
    #[cfg(windows)]
    {
        let p = match ffi::Proc::open(pid, ffi::PROCESS_SET_INFORMATION) {
            Some(p) => p,
            None => return false,
        };
        let state = ffi::PowerThrottlingState {
            version: ffi::THROTTLE_VERSION,
            control_mask: if on { ffi::THROTTLE_EXECUTION_SPEED } else { 0 },
            state_mask: if on { ffi::THROTTLE_EXECUTION_SPEED } else { 0 },
        };
        unsafe {
            ffi::SetProcessInformation(
                p.0,
                ffi::PROCESS_POWER_THROTTLING,
                &state as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<ffi::PowerThrottlingState>() as u32,
            ) != 0
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, on);
        false
    }
}

/// Asks Windows to page out a process's unused memory. Non-destructive: pages
/// come back on demand. NEXORA only calls this for idle background apps.
pub fn trim_working_set(pid: u32) -> bool {
    #[cfg(windows)]
    {
        match ffi::Proc::open(pid, ffi::PROCESS_SET_QUOTA | ffi::PROCESS_QUERY_LIMITED_INFORMATION) {
            Some(p) => unsafe { ffi::K32EmptyWorkingSet(p.0) != 0 },
            None => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}


/// While alive, the current thread runs in Windows' background mode: low CPU,
/// disk and memory priority. Scans and cleanups use it so they never compete
/// with what you're doing; they just take the PC's spare capacity.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct BackgroundMode(bool, std::marker::PhantomData<*const ()>);

impl BackgroundMode {
    pub fn enter() -> BackgroundMode {
        #[cfg(windows)]
        {
            const THREAD_MODE_BACKGROUND_BEGIN: i32 = 0x0001_0000;
            // SAFETY: GetCurrentThread returns a pseudo-handle valid for this thread.
            let ok = unsafe { bg::SetThreadPriority(bg::GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) } != 0;
            BackgroundMode(ok, std::marker::PhantomData)
        }
        #[cfg(not(windows))]
        BackgroundMode(false, std::marker::PhantomData)
    }
}

impl Drop for BackgroundMode {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.0 {
            const THREAD_MODE_BACKGROUND_END: i32 = 0x0002_0000;
            // SAFETY: same thread that entered background mode (the guard is !Send).
            unsafe {
                bg::SetThreadPriority(bg::GetCurrentThread(), THREAD_MODE_BACKGROUND_END);
            }
        }
    }
}

#[cfg(windows)]
mod bg {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentThread() -> *mut c_void;
        pub fn SetThreadPriority(h: *mut c_void, priority: i32) -> i32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realtime_is_never_representable() {
        assert_eq!(Priority::from_win(0x100), Some(Priority::High));
        for p in [Priority::Idle, Priority::BelowNormal, Priority::Normal, Priority::AboveNormal, Priority::High] {
            assert_ne!(p.to_win(), 0x100);
            assert_eq!(Priority::from_win(p.to_win()), Some(p));
        }
        assert_eq!(Priority::parse("realtime"), Priority::Normal);
        assert_eq!(Priority::parse("Above_Normal"), Priority::AboveNormal);
    }
}
