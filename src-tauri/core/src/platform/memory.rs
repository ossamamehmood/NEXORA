//! Clearing Windows' standby list ("cached" memory): the same documented call that
//! Sysinternals RAMMap's "Empty Standby List" uses. Cached files are simply read
//! from disk again when needed, so nothing is lost. Needs administrator rights.

/// Empties the standby list. `Err` without administrator rights or on failure.
pub fn purge_standby_list() -> Result<(), String> {
    #[cfg(windows)]
    {
        if !super::elevation::is_elevated() {
            return Err("needs administrator rights".into());
        }
        // SAFETY: enables one privilege on our own token, then makes a single
        // documented system call with a 4-byte command; handles are closed.
        unsafe { win::purge() }
    }
    #[cfg(not(windows))]
    {
        Err("Only available on Windows.".into())
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    #[repr(C)]
    struct Luid {
        low: u32,
        high: i32,
    }
    #[repr(C)]
    struct TokenPrivileges {
        count: u32,
        luid: Luid,
        attributes: u32,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut Luid) -> i32;
        fn AdjustTokenPrivileges(token: *mut c_void, disable_all: i32, new: *const TokenPrivileges, len: u32, prev: *mut c_void, ret: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn NtSetSystemInformation(class: u32, info: *const c_void, len: u32) -> i32;
    }

    pub unsafe fn purge() -> Result<(), String> {
        const TOKEN_ADJUST_PRIVILEGES: u32 = 0x20;
        const TOKEN_QUERY: u32 = 0x8;
        const SE_PRIVILEGE_ENABLED: u32 = 0x2;
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
            return Err("couldn't open the process token".into());
        }
        let name: Vec<u16> = "SeProfileSingleProcessPrivilege".encode_utf16().chain(std::iter::once(0)).collect();
        let mut luid = Luid { low: 0, high: 0 };
        let ok = LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut luid);
        if ok == 0 {
            CloseHandle(token);
            return Err("privilege not available".into());
        }
        let tp = TokenPrivileges { count: 1, luid, attributes: SE_PRIVILEGE_ENABLED };
        AdjustTokenPrivileges(token, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut());
        CloseHandle(token);
        const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
        const MEMORY_PURGE_STANDBY_LIST: u32 = 4;
        let cmd = MEMORY_PURGE_STANDBY_LIST;
        let status = NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, &cmd as *const u32 as *const c_void, 4);
        if status == 0 {
            Ok(())
        } else {
            Err(format!("Windows refused (0x{:08x})", status as u32))
        }
    }
}
