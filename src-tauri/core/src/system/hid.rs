//! Battery of wireless mice, keyboards and headsets that report it over HID, with
//! no vendor software needed. Right now: Logitech receivers (Unifying, Bolt, Lightspeed,
//! Nano) and Logitech devices connected directly, through Logitech's documented HID++ 2.0
//! "battery" features. Everything here is a read-only question: NEXORA asks the device for
//! its charge and never sends anything else, and only to Logitech's own vendor interface.
//!
//! The message building and answer parsing are plain functions with tests. Only the thin
//! part that opens the HID interface is Windows-only.

use super::devices::DeviceBattery;

/// Logitech's USB vendor id.
pub const LOGITECH: u16 = 0x046D;
/// Our software id inside a HID++ function byte, so answers can be matched to questions.
const SW_ID: u8 = 0x0E;

/// A 20-byte HID++ "long" request.
pub fn request(device: u8, feature_index: u8, function: u8, params: &[u8]) -> [u8; 20] {
    let mut m = [0u8; 20];
    m[0] = 0x11;
    m[1] = device;
    m[2] = feature_index;
    m[3] = (function << 4) | SW_ID;
    for (i, b) in params.iter().take(16).enumerate() {
        m[4 + i] = *b;
    }
    m
}

/// True when `answer` is the reply to `request(device, feature_index, function, ..)`.
pub fn is_answer(answer: &[u8], device: u8, feature_index: u8, function: u8) -> bool {
    answer.len() >= 7 && answer[0] == 0x11 && answer[1] == device && answer[2] == feature_index && answer[3] == ((function << 4) | SW_ID)
}

/// True when the device answered the question with an error (HID++ 2.0 error 0xFF, or a
/// HID++ 1.0 error 0x8F in a short message).
pub fn is_error(answer: &[u8], device: u8) -> bool {
    answer.len() >= 4 && answer[1] == device && ((answer[0] == 0x11 && answer[2] == 0xFF) || (answer[0] == 0x10 && answer[2] == 0x8F))
}

/// What a battery feature told us.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub percent: u8,
    pub charging: bool,
    /// Only a level band (low/good/full) was reported, not an exact number.
    pub approx: bool,
}

/// Feature 0x1004 "Unified battery", function 1 (get status). Params: charge %, level flags,
/// charging status, external power.
pub fn parse_unified(p: &[u8]) -> Option<Level> {
    if p.len() < 3 {
        return None;
    }
    let (soc, flags, status) = (p[0], p[1], p[2]);
    let charging = matches!(status, 1..=3);
    if soc > 0 && soc <= 100 {
        return Some(Level { percent: soc, charging, approx: false });
    }
    // Some devices only report a band: critical 1, low 2, good 4, full 8.
    let percent = match flags {
        f if f & 8 != 0 => 100,
        f if f & 4 != 0 => 60,
        f if f & 2 != 0 => 20,
        f if f & 1 != 0 => 5,
        _ => return None,
    };
    Some(Level { percent, charging, approx: true })
}

/// Feature 0x1000 "Battery level status", function 0. Params: level %, next level %, status.
pub fn parse_level_status(p: &[u8]) -> Option<Level> {
    if p.len() < 3 || p[0] > 100 {
        return None;
    }
    Some(Level { percent: p[0], charging: matches!(p[2], 1 | 2 | 4), approx: false })
}

/// Feature 0x1001 "Battery voltage", function 0. Params: millivolts (big endian), flags.
/// The percentage comes from a typical single-cell lithium discharge curve, so it's approximate.
pub fn parse_voltage(p: &[u8]) -> Option<Level> {
    if p.len() < 3 {
        return None;
    }
    let mv = u16::from_be_bytes([p[0], p[1]]);
    if !(3000..=4400).contains(&mv) {
        return None;
    }
    Some(Level { percent: voltage_percent(mv), charging: p[2] & 0x80 != 0, approx: true })
}

pub fn voltage_percent(mv: u16) -> u8 {
    const CURVE: [(u16, u8); 13] = [
        (4186, 100),
        (4067, 90),
        (3989, 80),
        (3922, 70),
        (3859, 60),
        (3811, 50),
        (3778, 40),
        (3751, 30),
        (3717, 20),
        (3671, 10),
        (3646, 5),
        (3579, 2),
        (3500, 0),
    ];
    if mv >= CURVE[0].0 {
        return 100;
    }
    for w in CURVE.windows(2) {
        let ((hi_mv, hi_p), (lo_mv, lo_p)) = (w[0], w[1]);
        if mv >= lo_mv {
            let span = (hi_mv - lo_mv) as f32;
            let t = (mv - lo_mv) as f32 / span;
            return (lo_p as f32 + t * (hi_p - lo_p) as f32).round() as u8;
        }
    }
    0
}

/// Logitech's device type (feature 0x0005) as an icon name.
pub fn icon_for_type(t: u8) -> &'static str {
    match t {
        0 | 2 => "keyboard",
        3..=5 => "mouse",
        8 | 14 | 15 => "headset",
        11 | 12 | 17 => "controller",
        _ => "other",
    }
}

/// One HID interface, for the "copy my device list" report.
#[derive(Debug, Clone, PartialEq)]
pub struct HidInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub product: String,
}

/// Plain-text list of the HID devices Windows reports, for a bug report.
pub fn format_report(list: &[HidInfo]) -> String {
    let mut out = String::from("HID devices (vendor:product, usage page/usage, name)\n");
    for d in list {
        out.push_str(&format!("{:04X}:{:04X}  {:04X}/{:04X}  {}\n", d.vendor_id, d.product_id, d.usage_page, d.usage, if d.product.is_empty() { "(no name)" } else { &d.product }));
    }
    out
}

// ---------------------------------------------------------------------------
// Windows: open the interface and ask.
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win {
    use super::*;
    use crate::system::devices::icon_for_name;
    use hidapi::{HidApi, HidDevice};
    use std::time::{Duration, Instant};

    /// Sends one question and waits briefly for its answer.
    fn ask(dev: &HidDevice, device: u8, feature: u8, function: u8, params: &[u8], wait_ms: u64) -> Option<[u8; 20]> {
        dev.write(&request(device, feature, function, params)).ok()?;
        let end = Instant::now() + Duration::from_millis(wait_ms);
        let mut buf = [0u8; 32];
        while Instant::now() < end {
            let left = end.saturating_duration_since(Instant::now()).as_millis().clamp(1, 120) as i32;
            let n = dev.read_timeout(&mut buf, left).ok()?;
            if n == 0 {
                continue;
            }
            if is_answer(&buf[..n], device, feature, function) {
                let mut out = [0u8; 20];
                let m = n.min(20);
                out[..m].copy_from_slice(&buf[..m]);
                return Some(out);
            }
            if is_error(&buf[..n], device) {
                return None;
            }
        }
        None
    }

    /// Index of a feature in this device's table (IRoot, function 0), or None when unsupported.
    fn feature(dev: &HidDevice, device: u8, id: u16, wait_ms: u64) -> Option<u8> {
        let r = ask(dev, device, 0x00, 0, &id.to_be_bytes(), wait_ms)?;
        (r[4] != 0).then_some(r[4])
    }

    fn name_and_type(dev: &HidDevice, device: u8) -> (Option<String>, u8) {
        let Some(f) = feature(dev, device, 0x0005, 250) else { return (None, 255) };
        let kind = ask(dev, device, f, 2, &[], 250).map(|r| r[4]).unwrap_or(255);
        let count = ask(dev, device, f, 0, &[], 250).map(|r| r[4] as usize).unwrap_or(0);
        let mut name = Vec::new();
        while name.len() < count.min(48) {
            let Some(r) = ask(dev, device, f, 1, &[name.len() as u8], 250) else { break };
            let chunk: Vec<u8> = r[4..20].iter().copied().take_while(|b| *b != 0).collect();
            if chunk.is_empty() {
                break;
            }
            name.extend(chunk);
        }
        let s = String::from_utf8_lossy(&name).trim().to_string();
        ((!s.is_empty()).then_some(s), kind)
    }

    fn battery_of(dev: &HidDevice, device: u8, fallback_name: &str) -> Option<DeviceBattery> {
        // Is anything there? IRoot answers a ping quickly if the device is on.
        let level = if let Some(f) = feature(dev, device, 0x1004, 200) {
            ask(dev, device, f, 1, &[], 300).and_then(|r| parse_unified(&r[4..]))
        } else if let Some(f) = feature(dev, device, 0x1000, 200) {
            ask(dev, device, f, 0, &[], 300).and_then(|r| parse_level_status(&r[4..]))
        } else if let Some(f) = feature(dev, device, 0x1001, 200) {
            ask(dev, device, f, 0, &[], 300).and_then(|r| parse_voltage(&r[4..]))
        } else {
            None
        }?;
        let (name, kind) = name_and_type(dev, device);
        let name = name.unwrap_or_else(|| fallback_name.to_string());
        let icon = match icon_for_type(kind) {
            "other" => icon_for_name(&name),
            i => i,
        };
        Some(DeviceBattery { id: format!("hidpp-{}-{}", device, name), name, kind: "hid".into(), icon: icon.into(), percent: level.percent, approx: level.approx, wired: false, charging: level.charging })
    }

    pub fn logitech() -> Vec<DeviceBattery> {
        let Ok(api) = HidApi::new() else { return Vec::new() };
        let mut out: Vec<DeviceBattery> = Vec::new();
        for info in api.device_list() {
            if info.vendor_id() != LOGITECH {
                continue;
            }
            // Receivers answer for up to six paired devices; a direct (Bluetooth or cable) device answers as 0xFF.
            let indexes: Vec<u8> = match (info.usage_page(), info.usage()) {
                (0xFF00, 0x0002) => (1..=6).collect(),
                (0xFF43, 0x0202) => vec![0xFF],
                _ => continue,
            };
            let Ok(dev) = info.open_device(&api) else { continue };
            let fallback = info.product_string().unwrap_or("Logitech device").to_string();
            for idx in indexes {
                if let Some(b) = battery_of(&dev, idx, &fallback) {
                    if !out.iter().any(|o| o.name == b.name) {
                        out.push(b);
                    }
                }
            }
        }
        out
    }

    pub fn list() -> Vec<HidInfo> {
        let Ok(api) = HidApi::new() else { return Vec::new() };
        let mut v: Vec<HidInfo> = api
            .device_list()
            .map(|d| HidInfo { vendor_id: d.vendor_id(), product_id: d.product_id(), usage_page: d.usage_page(), usage: d.usage(), product: d.product_string().unwrap_or("").to_string() })
            .collect();
        v.sort_by_key(|d| (d.vendor_id, d.product_id, d.usage_page, d.usage));
        v
    }
}

/// Batteries of Logitech mice, keyboards and headsets (empty on other systems).
pub fn logitech_batteries() -> Vec<DeviceBattery> {
    #[cfg(windows)]
    {
        win::logitech()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// Every HID interface Windows reports, for a "my device isn't listed" report.
pub fn list_report() -> String {
    #[cfg(windows)]
    {
        format_report(&win::list())
    }
    #[cfg(not(windows))]
    format_report(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_requests_and_matches_answers() {
        let r = request(0x01, 0x05, 1, &[0x10, 0x04]);
        assert_eq!(r[..6], [0x11, 0x01, 0x05, 0x1E, 0x10, 0x04]);
        assert_eq!(r.len(), 20);
        let mut a = [0u8; 20];
        a[..4].copy_from_slice(&[0x11, 0x01, 0x05, 0x1E]);
        assert!(is_answer(&a, 1, 5, 1));
        assert!(!is_answer(&a, 2, 5, 1));
        assert!(!is_answer(&a, 1, 5, 0));
        let e = [0x11, 0x01, 0xFF, 0x05, 0x1E, 0x02, 0, 0];
        assert!(is_error(&e, 1));
        assert!(!is_error(&e, 2));
        assert!(is_error(&[0x10, 0x01, 0x8F, 0x00, 0x01, 0x09, 0x00], 1));
    }

    #[test]
    fn reads_the_three_battery_features() {
        assert_eq!(parse_unified(&[73, 4, 0, 0]), Some(Level { percent: 73, charging: false, approx: false }));
        assert_eq!(parse_unified(&[100, 8, 1, 1]), Some(Level { percent: 100, charging: true, approx: false }));
        assert_eq!(parse_unified(&[0, 2, 0, 0]), Some(Level { percent: 20, charging: false, approx: true }));
        assert_eq!(parse_unified(&[0, 0, 0, 0]), None);
        assert_eq!(parse_level_status(&[55, 40, 0]), Some(Level { percent: 55, charging: false, approx: false }));
        assert_eq!(parse_level_status(&[55, 40, 1]).map(|l| l.charging), Some(true));
        assert_eq!(parse_level_status(&[200, 0, 0]), None);
        let v = parse_voltage(&[0x0F, 0x23, 0x00]).unwrap(); // 3875 mV
        assert!(v.approx && (55..=65).contains(&v.percent), "{:?}", v);
        assert_eq!(parse_voltage(&[0x00, 0x10, 0]), None);
    }

    #[test]
    fn voltage_curve_is_monotonic() {
        let mut last = 0;
        for mv in (3400..=4300).step_by(10) {
            let p = voltage_percent(mv);
            assert!(p >= last, "{} mV -> {}", mv, p);
            last = p;
        }
        assert_eq!(voltage_percent(4300), 100);
        assert_eq!(voltage_percent(3300), 0);
    }

    #[test]
    fn icons_and_report() {
        assert_eq!(icon_for_type(3), "mouse");
        assert_eq!(icon_for_type(0), "keyboard");
        assert_eq!(icon_for_type(8), "headset");
        let r = format_report(&[HidInfo { vendor_id: 0x046D, product_id: 0xC548, usage_page: 0xFF00, usage: 2, product: "USB Receiver".into() }]);
        assert!(r.contains("046D:C548  FF00/0002  USB Receiver"));
    }
}
