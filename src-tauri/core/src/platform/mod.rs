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
