//! Thin, audited wrappers over the few Win32 APIs NEXORA needs. Each function
//! returns `false`/`None` on other platforms so the engine stays testable.

pub mod autostart;
pub mod elevation;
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
pub fn system_tool(exe: &str) -> String {
    #[cfg(windows)]
    {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        format!("{}\\System32\\{}", root, exe)
    }
    #[cfg(not(windows))]
    {
        exe.to_string()
    }
}
