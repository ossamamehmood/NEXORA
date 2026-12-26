//! Quick actions for the desktop buddy: open a handful of well-known places.
//!
//! Only the fixed ids below can be opened. Nothing the page sends is ever run as a
//! command or path, and everything opens through the normal Windows shell (the same as
//! typing it in the Run box), so Windows decides what happens.

use crate::platform::shell::shell_open;

/// (id, label, what the shell opens)
pub const TARGETS: &[(&str, &str, &str)] = &[
    ("downloads", "Downloads", "shell:Downloads"),
    ("desktop", "Desktop", "shell:Desktop"),
    ("documents", "Documents", "shell:Personal"),
    ("pictures", "Pictures", "shell:My Pictures"),
    ("videos", "Videos", "shell:My Video"),
    ("music", "Music", "shell:My Music"),
    ("thispc", "This PC", "shell:MyComputerFolder"),
    ("recyclebin", "Recycle Bin", "shell:RecycleBinFolder"),
    ("taskmgr", "Task Manager", "taskmgr.exe"),
    ("startup", "Startup apps", "ms-settings:startupapps"),
    ("storage", "Storage", "ms-settings:storagesense"),
    ("updates", "Windows Update", "ms-settings:windowsupdate"),
    ("bluetooth", "Bluetooth", "ms-settings:bluetooth"),
    ("calc", "Calculator", "calculator:"),
    ("snip", "Screenshot", "ms-screenclip:"),
    ("notepad", "Notepad", "notepad.exe"),
];

pub fn target(id: &str) -> Option<&'static str> {
    TARGETS.iter().find(|t| t.0 == id).map(|t| t.2)
}

pub fn open(id: &str) -> Result<(), String> {
    match target(id) {
        Some(what) => shell_open(what, ""),
        None => Err("That place isn't on the buddy's list.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_places_open() {
        assert_eq!(target("downloads"), Some("shell:Downloads"));
        assert_eq!(target("cmd.exe"), None);
        assert_eq!(target("shell:Downloads"), None);
        assert_eq!(target("../x"), None);
        assert!(open("calc.exe").is_err());
    }

    #[test]
    fn every_target_is_a_shell_folder_a_settings_page_or_a_windows_app() {
        for (_, _, w) in TARGETS {
            assert!(w.starts_with("shell:") || w.starts_with("ms-settings:") || ["taskmgr.exe", "notepad.exe", "calculator:", "ms-screenclip:"].contains(w), "{}", w);
        }
    }
}
