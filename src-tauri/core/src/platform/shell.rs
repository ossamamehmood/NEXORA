//! Recycle Bin, clipboard and "open with the official program" helpers.

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
mod ffi {
    #[repr(C)]
    pub struct ShQueryRbInfo {
        pub cb_size: u32,
        pub size: i64,
        pub num_items: i64,
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn SHQueryRecycleBinW(root: *const u16, info: *mut ShQueryRbInfo) -> i32;
        pub fn SHEmptyRecycleBinW(hwnd: *mut std::ffi::c_void, root: *const u16, flags: u32) -> i32;
        pub fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    #[repr(C)]
    pub struct ShFileOpStructW {
        pub hwnd: *mut std::ffi::c_void,
        pub w_func: u32,
        pub p_from: *const u16,
        pub p_to: *const u16,
        pub f_flags: u16,
        pub f_any_operations_aborted: i32,
        pub h_name_mappings: *mut std::ffi::c_void,
        pub lpsz_progress_title: *const u16,
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn SHFileOperationW(op: *mut ShFileOpStructW) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        pub fn OpenClipboard(hwnd: *mut std::ffi::c_void) -> i32;
        pub fn EmptyClipboard() -> i32;
        pub fn CloseClipboard() -> i32;
    }
}

/// (bytes, item count) currently in the Recycle Bin on all drives.
pub fn recycle_bin_info() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        let mut info = ffi::ShQueryRbInfo { cb_size: std::mem::size_of::<ffi::ShQueryRbInfo>() as u32, size: 0, num_items: 0 };
        let hr = unsafe { ffi::SHQueryRecycleBinW(std::ptr::null(), &mut info) };
        if hr >= 0 {
            Some((info.size.max(0) as u64, info.num_items.max(0) as u64))
        } else {
            None
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Empties the Recycle Bin on all drives using the Windows shell (the same
/// call Explorer makes). Items in it were already deleted by the user.
pub fn empty_recycle_bin() -> Result<(), String> {
    #[cfg(windows)]
    {
        const NOCONFIRMATION: u32 = 0x1;
        const NOPROGRESSUI: u32 = 0x2;
        const NOSOUND: u32 = 0x4;
        let hr = unsafe { ffi::SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), NOCONFIRMATION | NOPROGRESSUI | NOSOUND) };
        // E_UNEXPECTED (0x8000FFFF) is returned when the bin is already empty.
        if hr >= 0 || hr as u32 == 0x8000_FFFF {
            Ok(())
        } else {
            Err(format!("Windows could not empty the Recycle Bin (HRESULT 0x{:08X})", hr as u32))
        }
    }
    #[cfg(not(windows))]
    {
        Err("Recycle Bin is only available on Windows".into())
    }
}

/// Sends one file to the Recycle Bin so the user can undo it from Explorer.
pub fn recycle_file(path: &str) -> Result<(), String> {
    crate::security::hard_floor(std::path::Path::new(path))?;
    #[cfg(windows)]
    {
        const FO_DELETE: u32 = 3;
        const FOF_SILENT: u16 = 0x0004;
        const FOF_NOCONFIRMATION: u16 = 0x0010;
        const FOF_ALLOWUNDO: u16 = 0x0040;
        const FOF_NOERRORUI: u16 = 0x0400;
        // If something is too big for the Recycle Bin, Windows asks first
        // instead of deleting it for good without a word.
        const FOF_WANTNUKEWARNING: u16 = 0x4000;
        // pFrom must be double-null terminated.
        let mut from = wide(path);
        from.push(0);
        let mut op = ffi::ShFileOpStructW {
            hwnd: std::ptr::null_mut(),
            w_func: FO_DELETE,
            p_from: from.as_ptr(),
            p_to: std::ptr::null(),
            f_flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING,
            f_any_operations_aborted: 0,
            h_name_mappings: std::ptr::null_mut(),
            lpsz_progress_title: std::ptr::null(),
        };
        let r = unsafe { ffi::SHFileOperationW(&mut op) };
        if r == 0 && op.f_any_operations_aborted == 0 {
            Ok(())
        } else {
            Err(format!("Windows could not move it to the Recycle Bin (code {})", r))
        }
    }
    #[cfg(not(windows))]
    {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}

/// Opens Explorer with the file selected.
pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    if !p.is_absolute() || !p.exists() || path.contains('"') {
        return Err("That file no longer exists".into());
    }
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    shell_open(&format!("{}\\explorer.exe", windir), &format!("/select,\"{}\"", path))
}

/// Clears the clipboard contents.
pub fn clear_clipboard() -> Result<(), String> {
    #[cfg(windows)]
    {
        unsafe {
            if ffi::OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err("Another app is using the clipboard right now. Try again in a moment.".into());
            }
            let ok = ffi::EmptyClipboard() != 0;
            ffi::CloseClipboard();
            if ok {
                Ok(())
            } else {
                Err("Windows refused to clear the clipboard".into())
            }
        }
    }
    #[cfg(not(windows))]
    {
        Err("Clipboard control is only available on Windows".into())
    }
}

/// Launches a program through the Windows shell so it can show its own UAC
/// prompt when it needs elevation (used to run official uninstallers).
pub fn shell_open(file: &str, params: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let op = wide("open");
        let f = wide(file);
        let p = wide(params);
        const SW_SHOWNORMAL: i32 = 1;
        let r = unsafe {
            ffi::ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                f.as_ptr(),
                if params.is_empty() { std::ptr::null() } else { p.as_ptr() },
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if r > 32 {
            Ok(())
        } else {
            Err(format!("Windows could not start '{}' (code {})", file, r))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (file, params);
        Err("Only available on Windows".into())
    }
}
