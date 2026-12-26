//! Devices: battery levels of wireless gear, plus safe on/off and eject.
//!
//! Where the numbers come from (nothing is guessed and nothing is read from a
//! vendor's private protocol):
//! * Bluetooth devices: the battery level Windows itself stores for the device
//!   (the standard `DEVPKEY_Device_BatteryLevel` property).
//! * Xbox and other XInput controllers: Windows' own XInput battery report.
//!   It has four steps (empty, low, medium, full), so the percentage is a range
//!   and is marked as approximate.
//!
//! Turning a device off uses Windows' own Disable/Enable device switch, the same
//! as Device Manager, and only for a short allow-list: Bluetooth peripherals,
//! cameras, USB drives and phones. Keyboards, mice, touchpads, pens, the
//! Bluetooth radio, displays, network and system devices are never listed, and
//! the id you send is checked against a fresh list before anything is changed.

use serde::{Deserialize, Serialize};

use crate::platform::{gentle_command, system_tool};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DeviceBattery {
    pub id: String,
    pub name: String,
    /// Where the number came from: "bluetooth", "controller" or "hid".
    pub kind: String,
    /// What to draw: "headset", "mouse", "keyboard", "controller" or "other".
    pub icon: String,
    pub percent: u8,
    /// The percentage is a range (controllers report four steps).
    pub approx: bool,
    /// A wired controller has no battery to report.
    pub wired: bool,
    pub charging: bool,
}

/// Which picture suits a device, from its name (Windows doesn't say what a Bluetooth device is).
pub fn icon_for_name(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["controller", "gamepad", "dualsense", "dualshock", "xbox", "joy-con", "pro controller", "joystick"]) {
        "controller"
    } else if has(&["mouse", "mx master", "mx anywhere", "trackball", "g502", "g305", "g703", "g pro"]) {
        "mouse"
    } else if has(&["keyboard", "keys", "k380", "k780", "mx keys", "craft", "keychron"]) {
        "keyboard"
    } else if has(&["headset", "headphone", "buds", "airpods", "earbuds", "earphone", "wh-1000", "wf-1000", "speaker", "soundcore", "jabra", "bose", "arctis", "cloud", "freebuds", "pods"]) {
        "headset"
    } else {
        "other"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToggleDevice {
    pub id: String,
    pub name: String,
    /// "bluetooth", "camera", "usb_drive" or "phone".
    pub kind: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UsbDrive {
    /// Drive letter with a colon, for example `E:`.
    pub letter: String,
    pub label: String,
    pub size_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DevicesSnapshot {
    pub batteries: Vec<DeviceBattery>,
    pub devices: Vec<ToggleDevice>,
    pub drives: Vec<UsbDrive>,
    /// Turning devices on and off needs administrator rights.
    pub can_toggle: bool,
}

// ---------------------------------------------------------------------------
// Allow-list
// ---------------------------------------------------------------------------

/// Names that are never offered for switching off, whatever Windows calls the class.
const NEVER: &[&str] = &[
    "keyboard", "mouse", "trackpad", "touchpad", "pointing", "keys", "surface pen", "stylus", "radio", "adapter", "host controller", "hub", "root",
];

/// Which kind a Windows device is, or `None` when NEXORA must not touch it.
pub fn toggle_kind(class: &str, instance_id: &str, name: &str) -> Option<&'static str> {
    let id = instance_id.to_ascii_uppercase();
    let lname = name.to_ascii_lowercase();
    if lname.is_empty() || NEVER.iter().any(|w| lname.contains(w)) {
        return None;
    }
    let class = class.to_ascii_lowercase();
    match class.as_str() {
        // A paired device itself, not the radio and not a profile service node.
        "bluetooth" if id.starts_with("BTHENUM\\DEV_") || id.starts_with("BTHLE\\DEV_") => Some("bluetooth"),
        "camera" | "image" if id.starts_with("USB\\") => Some("camera"),
        "diskdrive" if id.starts_with("USBSTOR\\") => Some("usb_drive"),
        "wpd" if id.starts_with("USB\\") || id.starts_with("SWD\\WPDBUSENUM\\") => Some("phone"),
        _ => None,
    }
}

/// Instance ids are only ever passed on after they match this shape.
fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '\\' | '&' | '_' | '-' | '{' | '}' | '.' | '#' | '@' | ' '))
}

/// `E:` style drive letters only.
fn safe_letter(l: &str) -> bool {
    let b = l.as_bytes();
    b.len() == 2 && b[0].is_ascii_uppercase() && b[1] == b':'
}

/// PowerShell single-quoted string.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

fn as_list(v: &serde_json::Value) -> Vec<&serde_json::Value> {
    match v {
        serde_json::Value::Array(a) => a.iter().collect(),
        serde_json::Value::Null => Vec::new(),
        other => vec![other],
    }
}

fn s(v: &serde_json::Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}

/// Reads the single JSON document the PowerShell script prints.
pub fn parse(json: &str) -> DevicesSnapshot {
    let mut out = DevicesSnapshot::default();
    let Ok(root) = serde_json::from_str::<serde_json::Value>(json.trim()) else {
        return out;
    };
    if let Some(bt) = root.get("bt") {
        for d in as_list(bt) {
            let pct = d.get("level").and_then(|x| x.as_u64()).unwrap_or(256);
            let name = s(d, "name");
            if pct > 100 || name.is_empty() || out.batteries.iter().any(|b| b.name == name) {
                continue;
            }
            let icon = icon_for_name(&name).into();
            out.batteries.push(DeviceBattery { id: s(d, "id"), name, kind: "bluetooth".into(), icon, percent: pct as u8, approx: false, wired: false, charging: false });
        }
    }
    if let Some(dev) = root.get("dev") {
        for d in as_list(dev) {
            let (id, name) = (s(d, "id"), s(d, "name"));
            let Some(kind) = toggle_kind(&s(d, "class"), &id, &name) else { continue };
            if !safe_id(&id) || out.devices.iter().any(|x| x.id == id) {
                continue;
            }
            let enabled = s(d, "status").eq_ignore_ascii_case("ok");
            out.devices.push(ToggleDevice { id, name, kind: kind.into(), enabled });
        }
    }
    if let Some(dr) = root.get("drives") {
        for d in as_list(dr) {
            let letter = s(d, "letter");
            if !safe_letter(&letter) {
                continue;
            }
            out.drives.push(UsbDrive {
                letter,
                label: s(d, "label"),
                size_bytes: d.get("size").and_then(|x| x.as_u64()).unwrap_or(0),
                free_bytes: d.get("free").and_then(|x| x.as_u64()).unwrap_or(0),
            });
        }
    }
    out
}

/// XInput's four battery steps as a percentage range midpoint.
pub fn controller_percent(level: u8) -> u8 {
    match level {
        0 => 5,
        1 => 25,
        2 => 60,
        _ => 100,
    }
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

const LIST: &str = r#"$ErrorActionPreference='SilentlyContinue'
$all = @(Get-PnpDevice -PresentOnly)
$bt = @(); foreach ($d in ($all | Where-Object { $_.InstanceId -like 'BTHENUM\DEV_*' -or $_.InstanceId -like 'BTHLE\DEV_*' -or $_.InstanceId -like 'BTHENUM\{*' -or $_.InstanceId -like 'BTHLE\{*' })) {
  if ($d.Status -ne 'OK') { continue }
  $p = Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2'
  if ($p -and $p.Data -ne $null -and $p.Type -ne 'Empty') { $bt += [pscustomobject]@{ id=$d.InstanceId; name=$d.FriendlyName; level=[int]$p.Data } }
}
$dev = @($all | Where-Object { @('Bluetooth','Camera','Image','DiskDrive','WPD') -contains $_.Class } | ForEach-Object { [pscustomobject]@{ id=$_.InstanceId; name=$_.FriendlyName; class=$_.Class; status=[string]$_.Status } })
$dr = @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=2' | ForEach-Object { [pscustomobject]@{ letter=$_.DeviceID; label=$_.VolumeName; size=[uint64]$_.Size; free=[uint64]$_.FreeSpace } })
[pscustomobject]@{ bt=$bt; dev=$dev; drives=$dr } | ConvertTo-Json -Compress -Depth 4"#;

fn powershell(script: &str) -> Result<std::process::Output, String> {
    gentle_command(&system_tool("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .map_err(|e| format!("Could not start PowerShell: {}", e))
}

/// Battery levels of connected Xbox and other XInput controllers. No process is
/// started: it asks Windows' XInput directly and unloads it again.
fn controllers() -> Vec<DeviceBattery> {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn LoadLibraryW(name: *const u16) -> *mut c_void;
            fn GetProcAddress(module: *mut c_void, name: *const std::ffi::c_char) -> *mut c_void;
            fn FreeLibrary(module: *mut c_void) -> i32;
        }
        #[repr(C)]
        #[derive(Default)]
        struct BatteryInfo {
            kind: u8,
            level: u8,
        }
        type GetBattery = unsafe extern "system" fn(u32, u8, *mut BatteryInfo) -> u32;
        let name: Vec<u16> = "xinput1_4.dll".encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: a system DLL is loaded by name, one documented function is looked
        // up and called with a valid out-pointer, and the DLL is released again.
        unsafe {
            let m = LoadLibraryW(name.as_ptr());
            if m.is_null() {
                return Vec::new();
            }
            let mut out = Vec::new();
            let p = GetProcAddress(m, c"XInputGetBatteryInformation".as_ptr());
            if !p.is_null() {
                let f: GetBattery = std::mem::transmute::<*mut c_void, GetBattery>(p);
                for i in 0..4u32 {
                    let mut info = BatteryInfo::default();
                    // Type 0 = gamepad itself (not its headset). Returns 0 when connected.
                    if f(i, 0, &mut info) != 0 || info.kind == 0 {
                        continue;
                    }
                    let wired = info.kind == 1;
                    out.push(DeviceBattery {
                        id: format!("xinput{}", i),
                        name: format!("Controller {}", i + 1),
                        kind: "controller".into(),
                        icon: "controller".into(),
                        charging: false,
                        percent: if wired { 100 } else { controller_percent(info.level) },
                        approx: !wired,
                        wired,
                    });
                }
            }
            FreeLibrary(m);
            out
        }
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// Controllers and Logitech devices: asked directly, no process started. Cheap enough to repeat every minute or two.
pub fn native_batteries() -> Vec<DeviceBattery> {
    let mut v = controllers();
    v.extend(crate::system::hid::logitech_batteries());
    v
}

/// Bluetooth battery levels only (one PowerShell call).
pub fn bluetooth_batteries() -> Vec<DeviceBattery> {
    if !cfg!(windows) {
        return Vec::new();
    }
    powershell(LIST).map(|o| parse(&String::from_utf8_lossy(&o.stdout)).batteries).unwrap_or_default()
}

/// Everything the Devices tab shows. One PowerShell call (about a second).
pub fn snapshot() -> DevicesSnapshot {
    let mut snap = if cfg!(windows) {
        powershell(LIST).map(|o| parse(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
    } else {
        DevicesSnapshot::default()
    };
    for b in native_batteries() {
        // A device can show up twice (for example over Bluetooth and through its receiver).
        if !snap.batteries.iter().any(|x| x.name == b.name) {
            snap.batteries.push(b);
        }
    }
    snap.batteries.sort_by_key(|b| b.percent);
    snap.can_toggle = crate::platform::elevation::is_elevated();
    snap
}

/// Switches one listed device on or off. The id must be in a fresh allow-listed list.
pub fn set_enabled(id: &str, enable: bool) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Devices can only be switched on Windows.".into());
    }
    if !safe_id(id) {
        return Err("That device isn't on NEXORA's list.".into());
    }
    if !crate::platform::elevation::is_elevated() {
        return Err("Switching devices on and off needs administrator rights. Restart NEXORA as administrator first.".into());
    }
    let fresh = snapshot();
    let Some(dev) = fresh.devices.iter().find(|d| d.id == id) else {
        return Err("That device isn't on NEXORA's list, or it was unplugged.".into());
    };
    let cmd = if enable { "Enable-PnpDevice" } else { "Disable-PnpDevice" };
    let script = format!("$ErrorActionPreference='Stop'; try {{ {} -InstanceId {} -Confirm:$false; 'OK' }} catch {{ 'FAIL ' + $_.Exception.Message }}", cmd, q(&dev.id));
    let o = powershell(&script)?;
    let out = String::from_utf8_lossy(&o.stdout);
    if out.contains("OK") && !out.contains("FAIL") {
        Ok(())
    } else {
        Err(format!("Windows didn't switch {} {}.", dev.name, if enable { "on" } else { "off" }))
    }
}

/// Safely ejects a USB drive the way the tray icon does.
pub fn eject(letter: &str) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Eject only works on Windows.".into());
    }
    if !safe_letter(letter) {
        return Err("That isn't a drive letter.".into());
    }
    let fresh = snapshot();
    if !fresh.drives.iter().any(|d| d.letter == letter) {
        return Err("That drive isn't a removable drive.".into());
    }
    let script = format!("(New-Object -ComObject Shell.Application).Namespace(17).ParseName({}).InvokeVerb('Eject')", q(letter));
    powershell(&script)?;
    Ok(())
}

/// Low-battery message for a hourly check: the lowest device at or under `limit`.
pub fn low_one(batts: &[DeviceBattery], limit: u8) -> Option<&DeviceBattery> {
    batts.iter().filter(|b| !b.wired && b.percent <= limit).min_by_key(|b| b.percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_list_never_touches_input_radio_or_system_devices() {
        assert_eq!(toggle_kind("Bluetooth", "BTHENUM\\DEV_AABBCC", "WH-1000XM4"), Some("bluetooth"));
        assert_eq!(toggle_kind("Bluetooth", "BTHLE\\DEV_AABBCC", "MX Keys"), None);
        assert_eq!(toggle_kind("Bluetooth", "BTHENUM\\DEV_1", "Logitech Mouse"), None);
        assert_eq!(toggle_kind("Bluetooth", "USB\\VID_8087&PID_0029\\5&1", "Intel Wireless Bluetooth"), None);
        assert_eq!(toggle_kind("Bluetooth", "BTH\\MS_RFCOMM\\6", "Bluetooth Device (RFCOMM)"), None);
        assert_eq!(toggle_kind("Camera", "USB\\VID_0C45&PID_6A10\\1", "Integrated Webcam"), Some("camera"));
        assert_eq!(toggle_kind("DiskDrive", "USBSTOR\\DISK&VEN_SANDISK\\1", "SanDisk Ultra"), Some("usb_drive"));
        assert_eq!(toggle_kind("DiskDrive", "SCSI\\DISK&VEN_NVME\\1", "Samsung SSD 970"), None);
        assert_eq!(toggle_kind("Display", "DISPLAY\\ABC", "Generic Monitor"), None);
        assert_eq!(toggle_kind("System", "ACPI\\PNP0C0A", "Battery"), None);
        assert_eq!(toggle_kind("WPD", "USB\\VID_04E8\\1", "Galaxy S23"), Some("phone"));
        assert_eq!(toggle_kind("Camera", "USB\\VID_1", ""), None);
    }

    #[test]
    fn ids_and_letters_are_checked_before_use() {
        assert!(safe_id("BTHENUM\\DEV_AABBCCDDEEFF\\7&2F&0&BLUETOOTHDEVICE_AABB"));
        assert!(!safe_id("x'; calc; '"));
        assert!(!safe_id("a|b"));
        assert!(!safe_id(""));
        assert!(safe_letter("E:"));
        assert!(!safe_letter("e:"));
        assert!(!safe_letter("E:\\"));
        assert!(!safe_letter("C: & calc"));
        assert_eq!(q("it's"), "'it''s'");
    }

    #[test]
    fn parses_one_object_and_many() {
        let json = r#"{"bt":{"id":"BTHENUM\\DEV_1","name":"Headset","level":72},
          "dev":[{"id":"BTHENUM\\DEV_1","name":"Headset","class":"Bluetooth","status":"OK"},
                 {"id":"BTHENUM\\DEV_2","name":"Speaker","class":"Bluetooth","status":"Error"},
                 {"id":"HID\\X","name":"Keyboard","class":"Keyboard","status":"OK"}],
          "drives":{"letter":"E:","label":"STICK","size":16000000000,"free":4000000000}}"#;
        let s = parse(json);
        assert_eq!(s.batteries.len(), 1);
        assert_eq!(s.batteries[0].percent, 72);
        assert_eq!(s.devices.len(), 2);
        assert!(s.devices[0].enabled);
        assert!(!s.devices[1].enabled);
        assert_eq!(s.drives[0].letter, "E:");
    }

    #[test]
    fn bad_input_gives_an_empty_snapshot() {
        assert_eq!(parse(""), DevicesSnapshot::default());
        assert_eq!(parse("not json"), DevicesSnapshot::default());
        let s = parse(r#"{"bt":[{"id":"a","name":"X","level":400},{"id":"b","name":"","level":50}],"drives":[{"letter":"bad"}]}"#);
        assert!(s.batteries.is_empty() && s.drives.is_empty());
    }

    #[test]
    fn icons_follow_the_name() {
        assert_eq!(icon_for_name("WH-1000XM4"), "headset");
        assert_eq!(icon_for_name("Galaxy Buds2 Pro"), "headset");
        assert_eq!(icon_for_name("Xbox Wireless Controller"), "controller");
        assert_eq!(icon_for_name("MX Master 3S"), "mouse");
        assert_eq!(icon_for_name("MX Keys"), "keyboard");
        assert_eq!(icon_for_name("Thing"), "other");
    }

    #[test]
    fn controller_steps_and_low_alert() {
        assert_eq!(controller_percent(0), 5);
        assert_eq!(controller_percent(3), 100);
        let mk = |n: &str, p: u8, wired: bool| DeviceBattery { id: n.into(), name: n.into(), kind: "bluetooth".into(), icon: "other".into(), percent: p, approx: false, wired, charging: false };
        let v = vec![mk("a", 80, false), mk("b", 12, false), mk("c", 5, true), mk("d", 9, false)];
        assert_eq!(low_one(&v, 15).map(|b| b.name.as_str()), Some("d"));
        assert!(low_one(&v[..1], 15).is_none());
    }
}
