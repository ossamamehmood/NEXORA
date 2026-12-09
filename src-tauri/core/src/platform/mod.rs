//! Thin, audited wrappers over the few Win32 APIs NEXORA needs. Each function
//! returns `false`/`None` on other platforms so the engine stays testable.

pub mod autostart;
pub mod elevation;
pub mod exact;
pub mod foreground;
pub mod gamebar;
pub mod memory;
pub mod notify;
pub mod power;
pub mod process;
pub mod shell;

use std::process::Command;

/// A `Command` that never flashes a console window on Windows.
pub fn hidden_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// The Windows folder (for example `C:\\Windows`), straight from Windows.
pub fn windows_dir() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemWindowsDirectoryW(buf: *mut u16, size: u32) -> u32;
        }
        let mut buf = [0u16; 260];
        // SAFETY: valid buffer of the stated length; the call only writes into it.
        let n = unsafe { GetSystemWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n > 0 && n < buf.len() {
            return String::from_utf16_lossy(&buf[..n]);
        }
        "C:\\Windows".into()
    }
    #[cfg(not(windows))]
    {
        "C:\\Windows".into()
    }
}

/// System folders NEXORA asks Windows for, instead of trusting environment variables.
#[derive(Clone, Copy)]
pub enum Known {
    ProgramData,
    ProgramFiles,
    ProgramFilesX86,
}

/// A system folder from Windows (SHGetKnownFolderPath), with the usual default.
pub fn known_folder(which: Known) -> String {
    let default = match which {
        Known::ProgramData => "C:\\ProgramData",
        Known::ProgramFiles => "C:\\Program Files",
        Known::ProgramFilesX86 => "C:\\Program Files (x86)",
    };
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Guid(u32, u16, u16, [u8; 8]);
        let id = match which {
            Known::ProgramData => Guid(0x62AB5D82, 0xFDC1, 0x4DC3, [0xA9, 0xDD, 0x07, 0x0D, 0x1D, 0x49, 0x5D, 0x97]),
            Known::ProgramFiles => Guid(0x905E63B6, 0xC1BF, 0x494E, [0xB2, 0x9C, 0x65, 0xB7, 0x32, 0xD3, 0xD2, 0x1A]),
            Known::ProgramFilesX86 => Guid(0x7C5A40EF, 0xA0FB, 0x4BFC, [0x87, 0x4A, 0xC0, 0xF2, 0xE0, 0xB9, 0xFA, 0x8E]),
        };
        #[link(name = "shell32")]
        extern "system" {
            fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut std::ffi::c_void, out: *mut *mut u16) -> i32;
        }
        #[link(name = "ole32")]
        extern "system" {
            fn CoTaskMemFree(p: *mut std::ffi::c_void);
        }
        let mut out: *mut u16 = std::ptr::null_mut();
        // SAFETY: valid GUID; on success Windows returns a NUL-terminated string we free once.
        unsafe {
            if SHGetKnownFolderPath(&id, 0, std::ptr::null_mut(), &mut out) == 0 && !out.is_null() {
                let mut n = 0usize;
                while *out.add(n) != 0 && n < 32_768 {
                    n += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(out, n));
                CoTaskMemFree(out as *mut _);
                return s;
            }
            if !out.is_null() {
                CoTaskMemFree(out as *mut _);
            }
        }
    }
    default.into()
}

/// The drive Windows is installed on (`C:`), from [`windows_dir`].
pub fn system_drive() -> String {
    windows_dir().chars().take(2).collect()
}

/// Like [`hidden_command`], but the tool also runs at below-normal priority, so
/// long jobs (DISM, System File Checker, Optimize drives) never slow down what
/// you're doing. They simply take the PC's spare time.
pub fn gentle_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        cmd.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }
    cmd
}

/// Full path to a Windows system tool (`%SystemRoot%\System32\<exe>`), so a
/// same-named binary planted in the working directory or PATH is never run.
/// The folder is asked from Windows (GetSystemWindowsDirectoryW), not read from
/// the `SystemRoot` environment variable, which a program could change for us.
pub fn system_tool(exe: &str) -> String {
    #[cfg(windows)]
    {
        format!("{}\\System32\\{}", windows_dir(), exe)
    }
    #[cfg(not(windows))]
    {
        exe.to_string()
    }
}
