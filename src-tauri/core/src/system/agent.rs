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
    ("explorer", "File Explorer", "explorer.exe"),
    ("control", "Control Panel", "control.exe"),
    ("devmgr", "Device Manager", "devmgmt.msc"),
    ("paint", "Paint", "mspaint.exe"),
    ("camera", "Camera", "microsoft.windows.camera:"),
    ("display", "Display settings", "ms-settings:display"),
    ("sound", "Sound settings", "ms-settings:sound"),
    ("wifi", "Wi-Fi", "ms-settings:network-wifi"),
    ("apps", "Installed apps", "ms-settings:appsfeatures"),
    ("defaults", "Default apps", "ms-settings:defaultapps"),
    ("personalize", "Personalization", "ms-settings:personalization"),
    ("about", "About this PC", "ms-settings:about"),
    ("batterysettings", "Battery settings", "ms-settings:batterysaver"),
    ("nightlight", "Night light", "ms-settings:nightlight"),
];

/// Things the agent can do that are not "open a place". Fixed list, and nothing here
/// can lose work: no shutdown, restart, sign-out or closing of other programs.
pub const ACTIONS: &[(&str, &str)] = &[
    ("lock", "Lock the PC"),
    ("mute", "Mute or unmute"),
    ("volup", "Volume up"),
    ("voldown", "Volume down"),
    ("showdesktop", "Show the desktop"),
];

pub fn target(id: &str) -> Option<&'static str> {
    TARGETS.iter().find(|t| t.0 == id).map(|t| t.2)
}

pub fn open(id: &str) -> Result<(), String> {
    if ACTIONS.iter().any(|a| a.0 == id) {
        return act(id);
    }
    match target(id) {
        Some(what) => shell_open(what, ""),
        None => Err("That place isn't on the buddy's list.".into()),
    }
}

#[cfg(windows)]
fn act(id: &str) -> Result<(), String> {
    #[link(name = "user32")]
    extern "system" {
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
    }
    const UP: u32 = 2;
    let tap = |vk: u8| {
        // SAFETY: plain keyboard events, the same thing a keyboard sends.
        unsafe {
            keybd_event(vk, 0, 0, 0);
            keybd_event(vk, 0, UP, 0);
        }
    };
    match id {
        "lock" => {
            use crate::platform::{hidden_command, system_tool};
            hidden_command(&system_tool("rundll32.exe")).arg("user32.dll,LockWorkStation").spawn().map(|_| ()).map_err(|e| e.to_string())
        }
        "mute" => {
            tap(0xAD);
            Ok(())
        }
        "volup" => {
            (0..5).for_each(|_| tap(0xAF));
            Ok(())
        }
        "voldown" => {
            (0..5).for_each(|_| tap(0xAE));
            Ok(())
        }
        "showdesktop" => {
            // Windows key + D
            unsafe {
                keybd_event(0x5B, 0, 0, 0);
            }
            tap(0x44);
            unsafe {
                keybd_event(0x5B, 0, UP, 0);
            }
            Ok(())
        }
        _ => Err("That isn't on the buddy's list.".into()),
    }
}

#[cfg(not(windows))]
fn act(_id: &str) -> Result<(), String> {
    Err("Windows only.".into())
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
        assert!(open("shutdown").is_err());
        assert!(open("restart").is_err());
    }

    #[test]
    fn ids_are_unique_and_actions_never_clash_with_places() {
        let mut all: Vec<&str> = TARGETS.iter().map(|t| t.0).chain(ACTIONS.iter().map(|a| a.0)).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }

    #[test]
    fn every_target_is_a_shell_folder_a_settings_page_or_a_windows_app() {
        for (_, _, w) in TARGETS {
            let apps = ["taskmgr.exe", "notepad.exe", "calculator:", "ms-screenclip:", "explorer.exe", "control.exe", "devmgmt.msc", "mspaint.exe", "microsoft.windows.camera:"];
            assert!(w.starts_with("shell:") || w.starts_with("ms-settings:") || apps.contains(w), "{}", w);
        }
    }
}
