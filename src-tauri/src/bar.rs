//! NEXORA's own taskbar: a slim glass bar along the bottom (or top) of the main screen that
//! takes the place of the Windows taskbar while NEXORA runs.
//!
//! It is one native window drawn with GDI, not a web page: no browser engine, no GPU work, no
//! polling loop. It repaints only when something changed (a window opened, closed or got focus, a
//! device battery moved, the minute rolled over) and otherwise sleeps. A 5-second timer does the
//! housekeeping: clock, battery, Game Mode and keeping Explorer's taskbar hidden.
//!
//! Safety first. Windows' own taskbar is never closed or replaced: it is only put in auto-hide and
//! hidden, and given back exactly as the user had it when the bar closes, when NEXORA quits, and
//! (through a tiny watchdog process) if NEXORA is killed. Explorer, Start and search stay Windows'.
//! The Windows taskbar is hidden only after the bar window exists and is on screen.

#![cfg_attr(not(windows), allow(dead_code))]

use std::path::PathBuf;
use std::sync::Mutex;

use nexora_core::system::devices::DeviceBattery;
use tauri::AppHandle;

static LATEST: Mutex<Vec<DeviceBattery>> = Mutex::new(Vec::new());

// ---------------------------------------------------------------- pure parts (tested anywhere)

#[cfg_attr(not(windows), allow(dead_code))]
/// The text shown for one device, like "93%".
pub fn label(b: &DeviceBattery) -> String {
    format!("{}%", b.percent.min(100))
}

#[cfg_attr(not(windows), allow(dead_code))]
/// A Segoe MDL2 Assets code point (the icon font every Windows 10 and 11 PC has) for a device.
pub fn glyph(icon: &str) -> u16 {
    match icon {
        "headset" => 0xE7F6,
        "mouse" => 0xE962,
        "keyboard" => 0xE765,
        "controller" => 0xE7FC,
        _ => 0xE83F,
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
/// The glass tint as the 0xAABBGGRR colour Windows wants. `opacity` is 0 to 100 percent.
pub fn tint(opacity: u8) -> u32 {
    let a = (opacity.min(100) as u32 * 255 / 100).max(1);
    (a << 24) | (0x1C << 16) | (0x14 << 8) | 0x12
}

/// Frosted glass, made by NEXORA itself so it never depends on a Windows setting: blurs a captured
/// picture of what is behind the bar (pixels as 0x00RRGGBB, `w` by `h`). It shrinks the picture, blurs
/// that twice with a small box, and stretches it back smoothly.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn frost(src: &[u32], w: usize, h: usize) -> Vec<u32> {
    if w == 0 || h == 0 || src.len() < w * h {
        return Vec::new();
    }
    let f = 6usize.min(w).min(h).max(1);
    let (sw, sh) = (w.div_ceil(f), h.div_ceil(f));
    let mut small = vec![[0f32; 3]; sw * sh];
    for sy in 0..sh {
        for sx in 0..sw {
            let (mut acc, mut n) = ([0f32; 3], 0f32);
            for y in sy * f..((sy + 1) * f).min(h) {
                for x in sx * f..((sx + 1) * f).min(w) {
                    let p = src[y * w + x];
                    acc[0] += ((p >> 16) & 0xFF) as f32;
                    acc[1] += ((p >> 8) & 0xFF) as f32;
                    acc[2] += (p & 0xFF) as f32;
                    n += 1.0;
                }
            }
            small[sy * sw + sx] = [acc[0] / n, acc[1] / n, acc[2] / n];
        }
    }
    for _ in 0..2 {
        let mut tmp = small.clone();
        for y in 0..sh {
            for x in 0..sw {
                let mut acc = [0f32; 3];
                for k in -2i32..=2 {
                    let xx = (x as i32 + k).clamp(0, sw as i32 - 1) as usize;
                    for (c, a) in acc.iter_mut().enumerate() {
                        *a += small[y * sw + xx][c];
                    }
                }
                tmp[y * sw + x] = [acc[0] / 5.0, acc[1] / 5.0, acc[2] / 5.0];
            }
        }
        for y in 0..sh {
            for x in 0..sw {
                let mut acc = [0f32; 3];
                for k in -2i32..=2 {
                    let yy = (y as i32 + k).clamp(0, sh as i32 - 1) as usize;
                    for (c, a) in acc.iter_mut().enumerate() {
                        *a += tmp[yy * sw + x][c];
                    }
                }
                small[y * sw + x] = [acc[0] / 5.0, acc[1] / 5.0, acc[2] / 5.0];
            }
        }
    }
    let mut out = vec![0u32; w * h];
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, sh as f32 - 1.0);
        let (y0, ty) = (fy.floor() as usize, fy - fy.floor());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, sw as f32 - 1.0);
            let (x0, tx) = (fx.floor() as usize, fx - fx.floor());
            let x1 = (x0 + 1).min(sw - 1);
            let mut c = [0u32; 3];
            for (i, ch) in c.iter_mut().enumerate() {
                let top = small[y0 * sw + x0][i] * (1.0 - tx) + small[y0 * sw + x1][i] * tx;
                let bot = small[y1 * sw + x0][i] * (1.0 - tx) + small[y1 * sw + x1][i] * tx;
                *ch = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u32;
            }
            out[y * w + x] = (c[0] << 16) | (c[1] << 8) | c[2];
        }
    }
    out
}

/// One pixel of the glass: the blurred backdrop a little darker, the dark tint over it at the chosen
/// opacity, and a soft sheen along the top. Fully opaque (0xFFRRGGBB).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn glass_pixel(frosted: u32, opacity: u8, row: usize, rows: usize) -> u32 {
    let a = (opacity.min(100) as f32 / 100.0).max(0.12);
    let t = if rows > 1 { row as f32 / (rows - 1) as f32 } else { 0.0 };
    let sheen = 0.16 * (1.0 - t).powf(1.6);
    let mut out = 0xFF00_0000u32;
    for (i, shift) in [16u32, 8, 0].iter().enumerate() {
        let back = (((frosted >> shift) & 0xFF) as f32 * 1.12 + 10.0).min(255.0);
        let mut c = back * (1.0 - a) + [0x1E as f32, 0x22 as f32, 0x34 as f32][i] * a;
        c += (255.0 - c) * sheen;
        out |= (c.round().clamp(0.0, 255.0) as u32) << shift;
    }
    out
}

/// True when a picture is (nearly) black all over, which is what a failed screen copy looks like.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn mostly_black(px: &[u32]) -> bool {
    if px.is_empty() {
        return true;
    }
    let step = (px.len() / 400).max(1);
    let (mut sum, mut n) = (0u64, 0u64);
    for p in px.iter().step_by(step) {
        sum += (((p >> 16) & 0xFF) + ((p >> 8) & 0xFF) + (p & 0xFF)) as u64;
        n += 1;
    }
    sum / n.max(1) < 18
}

/// A soft blue to violet sweep, used as the glass floor when the screen behind the dock cannot be copied.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn aurora(w: usize, h: usize) -> Vec<u32> {
    let mut v = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let t = x as f32 / w.max(1) as f32;
            let u = y as f32 / h.max(1) as f32;
            let r = 70.0 + 90.0 * t + 20.0 * u;
            let g = 90.0 + 40.0 * (1.0 - t);
            let b = 190.0 - 40.0 * t;
            v.push(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
        }
    }
    v
}

/// The program a shortcut points at, read from the bytes of a `.lnk` file (its local base path).
/// `None` for shortcuts that point at store apps or anything unusual.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn lnk_target(b: &[u8]) -> Option<String> {
    let u32_at = |o: usize| -> Option<u32> { Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?)) };
    let u16_at = |o: usize| -> Option<u16> { Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?)) };
    if u32_at(0)? != 0x4C {
        return None;
    }
    let flags = u32_at(0x14)?;
    let mut p = 0x4C_usize;
    if flags & 1 != 0 {
        p += 2 + u16_at(p)? as usize; // skip the item id list
    }
    if flags & 2 == 0 {
        return None;
    }
    let info = p;
    let size = u32_at(info)? as usize;
    if info.checked_add(size)? > b.len() {
        return None;
    }
    let hdr = u32_at(info + 4)? as usize;
    if u32_at(info + 8)? & 1 == 0 {
        return None;
    }
    let ansi = |off: usize| -> Option<String> {
        let s = b.get(off..info + size)?;
        let end = s.iter().position(|&c| c == 0)?;
        Some(String::from_utf8_lossy(&s[..end]).into_owned())
    };
    let wide = |off: usize| -> Option<String> {
        let s = b.get(off..info + size)?;
        let units: Vec<u16> = (0..s.len() / 2).map(|i| u16::from_le_bytes([s[2 * i], s[2 * i + 1]])).take_while(|&u| u != 0).collect();
        Some(String::from_utf16_lossy(&units))
    };
    let (base, suffix) = if hdr >= 0x24 {
        (wide(info + u32_at(info + 28)? as usize)?, wide(info + u32_at(info + 32)? as usize).unwrap_or_default())
    } else {
        (ansi(info + u32_at(info + 16)? as usize)?, ansi(info + u32_at(info + 24)? as usize).unwrap_or_default())
    };
    let full = format!("{}{}", base, suffix);
    (!full.is_empty()).then_some(full)
}

/// A pinned app of the Windows taskbar.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub lnk: String,
    /// Lower-case program path, empty when it could not be read.
    pub exe: String,
    /// Store apps (WhatsApp, Calculator, Photos...) are pinned by app id and have no program path.
    pub aumid: String,
}

/// A top-level window worth a button.
#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    /// Lower-case program path (empty if unknown).
    pub exe: String,
    /// Windows that must not be merged with others of the same program (store apps share one host).
    pub alone: bool,
    /// App id of a Store app's window, empty for ordinary programs.
    pub aumid: String,
}

/// One button on the bar: an app, with the windows it has open (top of the z-order first).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub exe: String,
    pub pin: Option<String>,
    pub hwnds: Vec<isize>,
    pub aumid: String,
}

fn aumid_key(a: &str) -> String {
    format!("aumid:{}", a.to_lowercase())
}

fn pin_key(p: &Pin) -> String {
    if !p.aumid.is_empty() {
        aumid_key(&p.aumid)
    } else if p.exe.is_empty() {
        p.lnk.to_lowercase()
    } else {
        p.exe.clone()
    }
}

fn key_of(w: &Win) -> String {
    if !w.aumid.is_empty() {
        aumid_key(&w.aumid)
    } else if w.alone || w.exe.is_empty() {
        format!("hwnd:{}", w.hwnd)
    } else {
        w.exe.clone()
    }
}

/// Pinned apps first (in their order), then the other running apps in the order they first showed up.
/// `order` remembers that order between calls.
pub fn build_items(pins: &[Pin], wins: &[Win], order: &mut Vec<String>) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    for p in pins {
        let key = pin_key(p);
        if items.iter().any(|i| i.key == key) {
            continue;
        }
        items.push(Item { key, exe: p.exe.clone(), pin: Some(p.lnk.clone()), hwnds: Vec::new(), aumid: p.aumid.clone() });
    }
    let mut seen: Vec<String> = Vec::new();
    for w in wins {
        let mut key = key_of(w);
        // A Store app that was pinned with a shortcut to its program still joins its pin.
        if !w.aumid.is_empty() && !w.exe.is_empty() && !items.iter().any(|i| i.key == key) && items.iter().any(|i| i.key == w.exe) {
            key = w.exe.clone();
        }
        if let Some(i) = items.iter_mut().find(|i| i.key == key) {
            i.hwnds.push(w.hwnd);
        } else {
            items.push(Item { key: key.clone(), exe: w.exe.clone(), pin: None, hwnds: vec![w.hwnd], aumid: w.aumid.clone() });
        }
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    order.retain(|k| seen.contains(k) || pins.iter().any(|p| pin_key(p) == *k));
    for k in &seen {
        if !order.contains(k) {
            order.push(k.clone());
        }
    }
    let pinned = items.iter().filter(|i| i.pin.is_some()).count();
    let mut rest: Vec<Item> = items.split_off(pinned);
    rest.sort_by_key(|i| order.iter().position(|k| *k == i.key).unwrap_or(usize::MAX));
    items.extend(rest);
    items
}

/// What a click on an app button does.
#[derive(Debug, PartialEq)]
pub enum Act {
    Launch,
    Activate(isize),
    Minimize(isize),
}

/// A click on an app: open it if it is not running, bring it forward, step through its windows, or
/// minimize it when it is already the one in front.
pub fn click_act(hwnds: &[isize], front: isize) -> Act {
    match hwnds.iter().position(|&h| h == front) {
        _ if hwnds.is_empty() => Act::Launch,
        None => Act::Activate(hwnds[0]),
        Some(_) if hwnds.len() == 1 => Act::Minimize(front),
        Some(i) => Act::Activate(hwnds[(i + 1) % hwnds.len()]),
    }
}

/// How many app buttons fit in `room` pixels.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn fit(room: i32, cell: i32, n: usize) -> usize {
    if cell <= 0 || room <= 0 {
        return 0;
    }
    ((room / cell) as usize).min(n)
}

/// Puts the pinned shortcuts in the order Windows shows them. Windows keeps that order in the
/// `Favorites` value of the Taskband registry key, as a list of shell items that spell out each
/// shortcut's file name in UTF-16. The names are looked up in that blob, longest first so that
/// `Chrome.lnk` is never mistaken for part of `Google Chrome.lnk`; whatever is not found keeps its
/// alphabetical place at the end. Returns indexes into `names`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn order_pins(names: &[String], blob: &[u8]) -> Vec<usize> {
    let wide_bytes = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect() };
    let lower: Vec<u8> = blob.to_vec();
    let find = |needle: &[u8], taken: &[(usize, usize)]| -> Option<usize> {
        if needle.is_empty() || needle.len() > lower.len() {
            return None;
        }
        (0..=lower.len() - needle.len()).find(|&i| {
            lower[i..i + needle.len()].eq_ignore_ascii_case(needle) && !taken.iter().any(|&(a, b)| i < b && i + needle.len() > a)
        })
    };
    let mut by_len: Vec<usize> = (0..names.len()).collect();
    by_len.sort_by_key(|&i| std::cmp::Reverse(names[i].len()));
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let mut pos: Vec<Option<usize>> = vec![None; names.len()];
    for i in by_len {
        let needle = wide_bytes(&names[i]);
        if let Some(at) = find(&needle, &taken) {
            taken.push((at, at + needle.len()));
            pos[i] = Some(at);
        }
    }
    let mut idx: Vec<usize> = (0..names.len()).collect();
    idx.sort_by_key(|&i| (pos[i].is_none(), pos[i].unwrap_or(0), names[i].to_lowercase()));
    idx
}

/// A readable name for an app button: the program's file name without `.exe`, first letter up.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn item_name(exe: &str, key: &str) -> String {
    let stem = exe.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe").trim_end_matches(".EXE");
    let from_id;
    let stem = if stem.is_empty() {
        match key.strip_prefix("aumid:") {
            // "5319275a.whatsappdesktop_cv1g1gvanyjgm!app" is shown as "Whatsappdesktop".
            Some(id) => {
                let family = id.split(['_', '!']).next().unwrap_or(id);
                from_id = family.rsplit('.').next().unwrap_or(family).to_string();
                from_id.as_str()
            }
            None => key,
        }
    } else {
        stem
    };
    let mut c = stem.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The Store apps the Windows taskbar has pinned. They have no shortcut file: Windows keeps their app
/// id (like `5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App`) in the same `Favorites` value, spelled in
/// UTF-16. Returns each id with where it sits in the blob, which is also the pin's place in the row.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn aumids_in(blob: &[u8]) -> Vec<(usize, String)> {
    let valid = |lo: u8, hi: u8| hi == 0 && (lo.is_ascii_alphanumeric() || matches!(lo, b'.' | b'_' | b'-' | b'!'));
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i + 1 < blob.len() {
        if valid(blob[i], blob[i + 1]) && (i < 2 || !valid(blob[i - 2], blob[i - 1])) {
            let (start, mut j) = (i, i);
            let mut text = String::new();
            while j + 1 < blob.len() && valid(blob[j], blob[j + 1]) {
                text.push(blob[j] as char);
                j += 2;
            }
            if let Some((family, app)) = text.split_once('!') {
                let ok = family.len() >= 8 && family.contains('_') && !app.is_empty() && !app.contains('!');
                if ok && !out.iter().any(|(_, t)| t.eq_ignore_ascii_case(&text)) {
                    out.push((start, text));
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// True when `blob` holds `text`, spelled in UTF-16 or plain bytes, ignoring case.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn blob_has(blob: &[u8], text: &str) -> bool {
    let wide: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let has = |needle: &[u8]| !needle.is_empty() && blob.len() >= needle.len() && blob.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle));
    has(&wide) || has(text.as_bytes())
}

fn cache_file() -> PathBuf {
    nexora_core::data_dir().join("devices-last.json")
}

/// The device list from the last run, so batteries are on the bar the moment NEXORA starts.
pub fn load_cache() -> Vec<DeviceBattery> {
    std::fs::read_to_string(cache_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_cache(list: &[DeviceBattery]) {
    let _ = std::fs::create_dir_all(nexora_core::data_dir());
    if let Ok(s) = serde_json::to_string(list) {
        let _ = std::fs::write(cache_file(), s);
    }
}

/// What the user chose for the bar (kept from the settings).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cfg {
    pub on: bool,
    pub opacity: u8,
    pub blur: bool,
    pub top: bool,
    /// 0 hidden, 1 icon, 2 icon and label, 3 search box.
    pub search: u8,
    pub task_view: bool,
    /// 0 glass tile, 1 Windows logo, 2 orb, 3 NEXORA N.
    pub start: u8,
    /// 0 small, 1 medium, 2 large.
    pub size: u8,
    pub clock: bool,
    /// 0 left, 1 centre, 2 right.
    pub align: u8,
    /// Edge to edge along the screen, square corners, instead of a floating pill.
    pub flush: bool,
}

pub fn align_code(s: &str) -> u8 {
    match s {
        "left" => 0,
        "right" => 2,
        _ => 1,
    }
}

/// Left edge of the dock inside the bar window for the chosen side (0 left, 1 centre, 2 right).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn dock_x(align: u8, w: i32, dw: i32, side: i32) -> i32 {
    match align {
        0 => side.min((w - dw).max(0)),
        2 => (w - dw - side).max(0),
        _ => ((w - dw) / 2).max(0),
    }
}

pub fn search_code(s: &str) -> u8 {
    match s {
        "hidden" => 0,
        "icon" => 1,
        "label" => 2,
        _ => 3,
    }
}

pub fn start_code(s: &str) -> u8 {
    match s {
        "logo" => 1,
        "orb" => 2,
        "nexora" => 3,
        _ => 0,
    }
}

pub fn size_code(s: &str) -> u8 {
    match s {
        "small" => 0,
        "large" => 2,
        _ => 1,
    }
}

impl Cfg {
    const FALLBACK: Cfg = Cfg { on: true, opacity: 60, blur: true, top: false, search: 3, task_view: false, start: 1, size: 1, clock: true, align: 1, flush: false };

    fn from(app: &AppHandle) -> Cfg {
        use tauri::Manager;
        match app.try_state::<crate::commands::Db>() {
            Some(db) => {
                let s = db.get_settings();
                Cfg {
                    on: s.bar_enabled,
                    opacity: s.bar_opacity,
                    blur: s.bar_blur,
                    top: s.bar_top,
                    search: search_code(&s.bar_search),
                    task_view: s.bar_task_view,
                    start: start_code(&s.bar_start),
                    size: size_code(&s.bar_size),
                    clock: s.bar_clock,
                    align: align_code(&s.bar_align),
                    flush: s.bar_flush,
                }
            }
            None => Cfg { on: false, ..Cfg::FALLBACK },
        }
    }
}

// ---------------------------------------------------------------- public API

/// Starts the bar at launch if it is on (it is by default).
pub fn start(app: &AppHandle) {
    native::set_app(app);
    let cfg = Cfg::from(app);
    if !cfg.on {
        return;
    }
    // Crash guard: a marker is left for the first 20 seconds. If NEXORA ended inside that window last
    // time, the bar is the suspect, so it is switched off (the Windows taskbar stays) instead of
    // crashing again on every start. It can be turned back on in Customize.
    let marker = nexora_core::data_dir().join("bar-boot.txt");
    let fault = nexora_core::data_dir().join("bar-fault.txt");
    if marker.exists() || fault.exists() {
        let _ = std::fs::remove_file(&fault);
        let _ = std::fs::remove_file(&marker);
        use tauri::Manager;
        if let Some(db) = app.try_state::<crate::commands::Db>() {
            let mut s = db.get_settings();
            s.bar_enabled = false;
            db.update_settings(s);
        }
        return;
    }
    let _ = std::fs::create_dir_all(nexora_core::data_dir());
    let _ = std::fs::write(&marker, "starting");
    std::thread::Builder::new()
        .name("nexora-bar-guard".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(20));
            let _ = std::fs::remove_file(marker);
        })
        .ok();
    native::open(app, cfg);
}

/// The settings changed: open, close or restyle the bar.
pub fn apply(app: &AppHandle) {
    native::apply(app, Cfg::from(app));
}

/// One open window, for the Dynamic Island's window stack.
#[derive(serde::Serialize, Clone, Debug)]
pub struct WinEntry {
    pub hwnd: i64,
    pub title: String,
    pub app: String,
    pub active: bool,
}

/// A readable program name from its path: "C:\\Program Files\\Google\\Chrome\\chrome.exe" is "Chrome".
pub fn app_name(exe: &str) -> String {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or("");
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    match stem {
        "" => "App".into(),
        "explorer" => "File Explorer".into(),
        "msedge" => "Edge".into(),
        "code" => "VS Code".into(),
        s => {
            let mut c = s.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

/// Open windows in the order Alt+Tab would list them (front first).
pub fn list_windows() -> Vec<WinEntry> {
    native::list_windows()
}

/// Brings one of the listed windows forward (restoring it if minimised).
pub fn focus_window(hwnd: i64) {
    native::focus_window(hwnd)
}

/// New device list from the device thread.
pub fn set_devices(_app: &AppHandle, list: Vec<DeviceBattery>) {
    if !list.is_empty() {
        save_cache(&list);
    }
    if let Ok(mut l) = LATEST.lock() {
        *l = list;
    }
    native::redraw();
}

/// Checks Game Mode, full-screen and the clock now.
pub fn refresh(_app: &AppHandle) {
    native::redraw();
}

/// Gives the Windows taskbar back. Safe to call at any time, from any thread.
pub fn shutdown() {
    native::shutdown();
}

/// `nexora --restore-taskbar <pid>`: the watchdog. Waits for NEXORA with that id to end, then puts
/// the Windows taskbar back if NEXORA left it hidden (it crashed or was ended from Task Manager).
/// Returns true when this process was started as the watchdog and should now exit.
pub fn watchdog_from_args() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("--restore-taskbar") {
        return false;
    }
    if let Some(pid) = args.get(1).and_then(|p| p.parse::<u32>().ok()) {
        native::watch(pid);
    }
    true
}

#[cfg(not(windows))]
mod native {
    use super::*;
    pub fn set_app(_app: &AppHandle) {}
    pub fn open(_app: &AppHandle, _cfg: Cfg) {}
    pub fn apply(_app: &AppHandle, _cfg: Cfg) {}
    pub fn redraw() {}
    pub fn list_windows() -> Vec<super::WinEntry> {
        Vec::new()
    }
    pub fn focus_window(_h: i64) {}
    pub fn shutdown() {}
    pub fn watch(_pid: u32) {}
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{POINT, RECT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WM_CFG: u32 = 0x8001;
    const WM_SYNC: u32 = 0x8002;
    const WM_REPAINT: u32 = 0x8003;
    const WM_APPBAR: u32 = 0x8004;
    const T_TICK: usize = 1;
    const T_SYNC: usize = 2;
    const TICK_MS: u32 = 5000;
    /// Space around the dock and the roundness of its corners, in pixels at 100% scale.
    const DOCK_GAP: f64 = 8.0;
    const DOCK_ROUND: f64 = 28.0;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static RGN_KEY: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    static PENDING: AtomicBool = AtomicBool::new(false);
    /// Where the bar is currently drawing, so hover glass can be blended straight into the picture:
    /// the picture's pixels, its size, and the origin of the dock inside it. Only set during the real
    /// drawing pass while the glass is on.
    static GLASS_BUF: std::sync::atomic::AtomicPtr<u32> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
    static GLASS_W: AtomicU32 = AtomicU32::new(0);
    static GLASS_H: AtomicU32 = AtomicU32::new(0);
    static GLASS_OX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    static GLASS_OY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    static CLOSING: AtomicBool = AtomicBool::new(false);
    static FAULTED: AtomicBool = AtomicBool::new(false);
    static WATCHDOG: AtomicBool = AtomicBool::new(false);
    static CREATED_MSG: AtomicU32 = AtomicU32::new(0);
    static CFG: Mutex<Option<Cfg>> = Mutex::new(None);
    type Placed = (i32, i32, i32, bool, i32);
    static LAST: Mutex<Option<Placed>> = Mutex::new(None);

    #[repr(C)]
    struct AppBarData {
        cb_size: u32,
        hwnd: *mut c_void,
        callback: u32,
        edge: u32,
        rc: RECT,
        lparam: isize,
    }

    #[repr(C)]
    struct ShFileInfo {
        icon: *mut c_void,
        index: i32,
        attrs: u32,
        display: [u16; 260],
        type_name: [u16; 80],
    }

    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        dow: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        ms: u16,
    }

    #[repr(C)]
    struct PowerStatus {
        ac: u8,
        flag: u8,
        percent: u8,
        sys: u8,
        life: u32,
        full: u32,
    }

    #[repr(C)]
    struct TrackMouse {
        size: u32,
        flags: u32,
        hwnd: *mut c_void,
        hover: u32,
    }

    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        color: u32,
        anim: u32,
    }

    #[repr(C)]
    struct CompAttr {
        attr: u32,
        data: *mut c_void,
        size: usize,
    }

    type WinEventProc = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, i32, i32, u32, u32);

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn SetWinEventHook(min: u32, max: u32, module: *mut c_void, cb: Option<WinEventProc>, pid: u32, tid: u32, flags: u32) -> *mut c_void;
        fn UnhookWinEvent(hook: *mut c_void) -> i32;
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        fn TrackMouseEvent(t: *mut TrackMouse) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHAppBarMessage(msg: u32, data: *mut AppBarData) -> usize;
        fn SHGetFileInfoW(path: *const u16, attrs: u32, info: *mut ShFileInfo, size: u32, flags: u32) -> usize;
        fn ShellExecuteW(hwnd: *mut c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> *mut c_void;
        fn SHQueryUserNotificationState(state: *mut i32) -> i32;
        fn SHParseDisplayName(name: *const u16, ctx: *mut c_void, pidl: *mut *mut c_void, attrs_in: u32, attrs_out: *mut u32) -> i32;
        fn ILFree(pidl: *mut c_void);
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn QueryFullProcessImageNameW(h: *mut c_void, flags: u32, name: *mut u16, len: *mut u32) -> i32;
        fn GetLocalTime(t: *mut SystemTime);
        fn GetSystemPowerStatus(s: *mut PowerStatus) -> i32;
        fn GetTimeFormatEx(locale: *const u16, flags: u32, time: *const SystemTime, format: *const u16, out: *mut u16, len: i32) -> i32;
        fn GetDateFormatEx(locale: *const u16, flags: u32, date: *const SystemTime, format: *const u16, out: *mut u16, len: i32, cal: *const u16) -> i32;
        fn GetCurrentProcessId() -> u32;
        fn GetApplicationUserModelId(process: *mut c_void, len: *mut u32, id: *mut u16) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmGetWindowAttribute(hwnd: *mut c_void, attr: u32, value: *mut c_void, size: u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn from_wide(buf: &[u16]) -> String {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..n])
    }

    pub fn set_app(app: &AppHandle) {
        let _ = APP.set(app.clone());
    }

    fn app() -> Option<&'static AppHandle> {
        APP.get()
    }

    // ------------------------------------------------------------ the Windows taskbar

    const ABM_NEW: u32 = 0;
    const ABM_REMOVE: u32 = 1;
    const ABM_QUERYPOS: u32 = 2;
    const ABM_SETPOS: u32 = 3;
    const ABM_GETSTATE: u32 = 4;
    const ABM_SETSTATE: u32 = 10;
    const ABS_AUTOHIDE: usize = 1;
    const ABS_ALWAYSONTOP: usize = 2;

    fn state_file() -> PathBuf {
        nexora_core::data_dir().join("taskbar-state.txt")
    }

    unsafe fn explorer_taskbar() -> *mut c_void {
        let class = wide("Shell_TrayWnd");
        FindWindowW(class.as_ptr(), null())
    }

    unsafe fn bar_data(hwnd: *mut c_void) -> AppBarData {
        let mut ab: AppBarData = std::mem::zeroed();
        ab.cb_size = std::mem::size_of::<AppBarData>() as u32;
        ab.hwnd = hwnd;
        ab
    }

    unsafe fn set_taskbar_state(tb: *mut c_void, state: usize) {
        let mut ab = bar_data(tb);
        ab.lparam = state as isize;
        SHAppBarMessage(ABM_SETSTATE, &mut ab);
    }

    unsafe fn get_taskbar_state(tb: *mut c_void) -> usize {
        let mut ab = bar_data(tb);
        SHAppBarMessage(ABM_GETSTATE, &mut ab) & (ABS_AUTOHIDE | ABS_ALWAYSONTOP)
    }

    /// Puts Windows' taskbar in auto-hide and hides it. The mode the user had is written down first
    /// (with this process id) so it can be given back, even by the watchdog after a crash.
    unsafe fn hide_native() {
        let tb = explorer_taskbar();
        if tb.is_null() || CLOSING.load(Ordering::SeqCst) {
            return;
        }
        // The mode to give back: a file from an earlier run wins (Explorer's current mode is then our own
        // auto-hide). It is stamped with this process so the watchdog of this run is the one that restores.
        let pid = GetCurrentProcessId();
        let keep = saved_state().map(|s| s.0).unwrap_or_else(|| get_taskbar_state(tb));
        if saved_state() != Some((keep, pid)) {
            let _ = std::fs::create_dir_all(nexora_core::data_dir());
            let _ = std::fs::write(state_file(), format!("{} {}", keep, pid));
        }
        if get_taskbar_state(tb) != ABS_AUTOHIDE {
            set_taskbar_state(tb, ABS_AUTOHIDE);
        }
        if IsWindowVisible(tb) != 0 {
            ShowWindow(tb, 0);
        }
        HIDDEN.store(true, Ordering::SeqCst);
    }

    fn saved_state() -> Option<(usize, u32)> {
        let s = std::fs::read_to_string(state_file()).ok()?;
        let mut it = s.split_whitespace();
        Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
    }

    /// Gives Windows' taskbar back exactly as the user had it.
    fn restore_native() {
        // SAFETY: plain shell calls on Explorer's own taskbar window.
        unsafe {
            let tb = explorer_taskbar();
            if !tb.is_null() && (HIDDEN.load(Ordering::SeqCst) || state_file().exists()) {
                let state = saved_state().map(|s| s.0).unwrap_or(ABS_ALWAYSONTOP);
                set_taskbar_state(tb, state);
                ShowWindow(tb, 8);
            }
        }
        let _ = std::fs::remove_file(state_file());
        HIDDEN.store(false, Ordering::SeqCst);
    }

    /// The watchdog: waits for NEXORA to end, then restores the taskbar if that copy left it hidden.
    pub fn watch(pid: u32) {
        // SAFETY: waiting on a process handle we opened for that purpose only.
        unsafe {
            let h = OpenProcess(0x0010_0000, 0, pid); // SYNCHRONIZE
            if h.is_null() {
                return;
            }
            WaitForSingleObject(h, 0xFFFF_FFFF);
            CloseHandle(h);
        }
        // A newer copy may have started since and owns the file now: only the one we watched restores.
        if saved_state().is_some_and(|s| s.1 == pid) {
            restore_native();
        }
    }

    fn spawn_watchdog() {
        use std::os::windows::process::CommandExt;
        if WATCHDOG.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            // SAFETY: plain query of our own process id.
            let pid = unsafe { GetCurrentProcessId() };
            let _ = std::process::Command::new(exe).args(["--restore-taskbar", &pid.to_string()]).creation_flags(0x0800_0000).spawn();
        }
    }

    pub fn shutdown() {
        CLOSING.store(true, Ordering::SeqCst);
        restore_native();
        let h = HWND_RAW.load(Ordering::SeqCst);
        if h != 0 {
            // SAFETY: posting to our own window; harmless if it is gone.
            unsafe { PostMessageW(h as *mut c_void, WM_CLOSE, 0, 0) };
        }
    }

    // ------------------------------------------------------------ lifecycle

    pub fn open(app: &AppHandle, cfg: Cfg) {
        if FAULTED.load(Ordering::SeqCst) {
            return;
        }
        let _ = APP.set(app.clone());
        if let Ok(mut c) = CFG.lock() {
            *c = Some(cfg);
        }
        if RUNNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            std::thread::Builder::new().name("nexora-bar".into()).spawn(run).ok();
        }
    }

    pub fn apply(app: &AppHandle, cfg: Cfg) {
        let _ = APP.set(app.clone());
        let was = CFG.lock().ok().and_then(|c| *c);
        if let Ok(mut c) = CFG.lock() {
            *c = Some(cfg);
        }
        let h = HWND_RAW.load(Ordering::SeqCst);
        if cfg.on {
            if h == 0 {
                open(app, cfg);
            } else if was != Some(cfg) {
                post(WM_CFG);
            }
        } else if h != 0 {
            // SAFETY: closing our own window; it gives the Windows taskbar back as it goes.
            unsafe { PostMessageW(h as *mut c_void, WM_CLOSE, 0, 0) };
        }
    }

    fn post(m: u32) {
        let h = HWND_RAW.load(Ordering::SeqCst);
        if h != 0 {
            // SAFETY: posting to our own window; harmless if it is already gone.
            unsafe { PostMessageW(h as *mut c_void, m, 0, 0) };
        }
    }

    pub fn list_windows() -> Vec<super::WinEntry> {
        let mut wins: Vec<Win> = Vec::new();
        // SAFETY: `collect` only pushes into the vector we pass; the callback runs inside this call.
        unsafe {
            EnumWindows(Some(collect), &mut wins as *mut Vec<Win> as isize);
            let front = GetForegroundWindow() as isize;
            wins.iter()
                .map(|w| {
                    let hwnd = w.hwnd as *mut c_void;
                    let n = GetWindowTextLengthW(hwnd).clamp(0, 400);
                    let mut buf = vec![0u16; n as usize + 1];
                    let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), n + 1).max(0) as usize;
                    super::WinEntry {
                        hwnd: w.hwnd as i64,
                        title: String::from_utf16_lossy(&buf[..got]),
                        app: super::app_name(&w.exe),
                        active: w.hwnd == front,
                    }
                })
                .collect()
        }
    }

    pub fn focus_window(h: i64) {
        // SAFETY: only a window that is in the current list is brought forward.
        unsafe {
            if list_windows().iter().any(|w| w.hwnd == h) {
                activate(h as isize);
            }
        }
    }

    pub fn redraw() {
        post(WM_REPAINT);
    }

    // ------------------------------------------------------------ state of the bar window

    struct Hit {
        rect: RECT,
        what: What,
    }

    #[derive(Clone, Copy, PartialEq)]
    enum What {
        Start,
        Search,
        TaskView,
        More,
        App(usize),
        Device,
        Battery,
        Quick,
        Agent,
        Clock,
        Desktop,
    }

    struct St {
        pins: Vec<Pin>,
        pins_stamp: Option<std::time::SystemTime>,
        pins_sig: u64,
        order: Vec<String>,
        items: Vec<Item>,
        icons: HashMap<String, isize>,
        item_icons: Vec<isize>,
        front: isize,
        hits: Vec<Hit>,
        /// How many app buttons fit on the dock; the rest sit in the overflow menu.
        shown: usize,
        hot: Option<What>,
        tracking: bool,
        clock: String,
        battery: (u8, bool, bool),
        cfg: Cfg,
        scale: f64,
    }

    thread_local! {
        static ST: RefCell<Option<St>> = const { RefCell::new(None) };
    }

    /// Runs `f` on the bar's state. If the state is busy (a Windows message arrived in the middle of an
    /// update) it does nothing instead of panicking: a panic inside a window procedure ends the program.
    fn with<R>(f: impl FnOnce(&mut St) -> R) -> Option<R> {
        ST.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
    }

    fn pins_dir() -> Option<PathBuf> {
        let a = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(a).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar"))
    }

    /// Re-reads the Windows taskbar's pins when that folder changed.
    /// The raw `Favorites` value Windows uses to remember the order of the taskbar's pins.
    fn taskband_favorites() -> Vec<u8> {
        use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER};
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband");
        let val = wide("Favorites");
        let mut size: u32 = 0;
        // SAFETY: documented two-step read of a binary value; the buffer is as large as Windows says.
        unsafe {
            if RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr(), 0x8, null_mut(), null_mut(), &mut size) != 0 || size == 0 || size > 1 << 20 {
                return Vec::new();
            }
            let mut buf = vec![0u8; size as usize];
            if RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr(), 0x8, null_mut(), buf.as_mut_ptr() as *mut c_void, &mut size) != 0 {
                return Vec::new();
            }
            buf.truncate(size as usize);
            buf
        }
    }

    fn edge_exe() -> Option<String> {
        ["ProgramFiles(x86)", "ProgramFiles"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|d| PathBuf::from(d).join("Microsoft\\Edge\\Application\\msedge.exe"))
            .find(|p| p.exists())
            .map(|p| p.to_string_lossy().into_owned())
    }

    fn load_pins(st: &mut St) {
        let Some(dir) = pins_dir() else { return };
        let stamp = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
        let favorites = taskband_favorites();
        let sig = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            favorites.hash(&mut h);
            h.finish()
        };
        if stamp == st.pins_stamp && sig == st.pins_sig && !st.pins.is_empty() {
            return;
        }
        st.pins_stamp = stamp;
        st.pins_sig = sig;
        let mut entries: Vec<(String, Pin)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
            files.sort();
            for f in files {
                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let exe = std::fs::read(&f).ok().and_then(|b| lnk_target(&b)).unwrap_or_default().to_lowercase();
                entries.push((name, Pin { lnk: f.to_string_lossy().into_owned(), exe, aumid: String::new() }));
            }
        }
        // Windows pins Edge by app id, with no shortcut file in that folder: add it where Windows lists it.
        if !entries.iter().any(|(_, p)| p.exe.ends_with("msedge.exe")) && blob_has(&favorites, "MSEdge") {
            if let Some(edge) = edge_exe() {
                entries.push(("MSEdge".into(), Pin { exe: edge.to_lowercase(), lnk: edge, aumid: String::new() }));
            }
        }
        // Store apps (WhatsApp, Photos, Calculator...) are pinned by app id, with no shortcut file.
        // A length byte that happens to be a letter can stick to the front of an id, so the id is
        // taken as found, or without its first one or two characters, whichever the Apps folder knows.
        for (_, found) in aumids_in(&favorites) {
            let id = (0..3).filter_map(|n| found.get(n..)).find(|c| c.len() >= 9 && app_known(c));
            if let Some(id) = id {
                entries.push((found.clone(), Pin { lnk: format!("shell:AppsFolder\\{id}"), exe: String::new(), aumid: id.to_string() }));
            }
        }
        let names: Vec<String> = entries.iter().map(|(n, _)| n.clone()).collect();
        let pins: Vec<Pin> = order_pins(&names, &favorites).into_iter().map(|i| entries[i].1.clone()).collect();
        st.pins = pins;
    }

    fn exe_of(hwnd: *mut c_void) -> String {
        // SAFETY: window and process queries with valid out pointers.
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return String::new();
            }
            let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
            if h.is_null() {
                return String::new();
            }
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(h);
            if ok == 0 {
                return String::new();
            }
            from_wide(&buf[..len as usize]).to_lowercase()
        }
    }

    unsafe extern "system" fn collect(hwnd: *mut c_void, lp: isize) -> i32 {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| collect_one(hwnd, lp))).unwrap_or(1)
    }

    unsafe fn collect_one(hwnd: *mut c_void, lp: isize) -> i32 {
        let out = &mut *(lp as *mut Vec<Win>);
        let me = HWND_RAW.load(Ordering::SeqCst);
        if hwnd as isize == me || IsWindowVisible(hwnd) == 0 || GetWindowTextLengthW(hwnd) == 0 {
            return 1;
        }
        let ex = GetWindowLongW(hwnd, -20) as u32;
        let owner = GetWindow(hwnd, 4); // GW_OWNER
        let appwin = ex & 0x0004_0000 != 0;
        if (!owner.is_null() && !appwin) || (ex & 0x80 != 0 && !appwin) || (ex & 0x0800_0000 != 0 && !appwin) {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, 14, &mut cloaked as *mut u32 as *mut c_void, 4);
        if cloaked != 0 {
            return 1;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, cls.as_mut_ptr(), 64);
        let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        if matches!(class.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "NexoraBar") {
            return 1;
        }
        let frame = class == "ApplicationFrameWindow";
        let exe = if frame { String::new() } else { exe_of(hwnd) };
        let aumid = aumid_of(hwnd, frame, &exe);
        let alone = frame && aumid.is_empty();
        out.push(Win { hwnd: hwnd as isize, exe, alone, aumid });
        1
    }

    /// The app id of a Store app's window ("" for ordinary programs). A Store app's window is hosted
    /// by a frame; the app itself is the process of the core window inside it.
    unsafe fn aumid_of(hwnd: *mut c_void, frame: bool, exe: &str) -> String {
        let mut target = hwnd;
        if frame {
            let cls = wide("Windows.UI.Core.CoreWindow");
            let child = FindWindowExW(hwnd, null_mut(), cls.as_ptr(), null());
            if !child.is_null() {
                target = child;
            }
        } else if !exe.contains("\\windowsapps\\") {
            return String::new();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(target, &mut pid);
        if pid == 0 {
            return String::new();
        }
        let h = OpenProcess(0x1000, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 130];
        let mut len = buf.len() as u32;
        let rc = GetApplicationUserModelId(h, &mut len, buf.as_mut_ptr());
        CloseHandle(h);
        if rc != 0 || len < 2 || len as usize > buf.len() {
            return String::new();
        }
        from_wide(&buf[..len as usize - 1])
    }

    /// True when the Apps folder knows an app with this id.
    fn app_known(aumid: &str) -> bool {
        let name = wide(&format!("shell:AppsFolder\\{aumid}"));
        let mut pidl: *mut c_void = null_mut();
        // SAFETY: parses a name into an item list, which is freed right away.
        unsafe {
            let ok = SHParseDisplayName(name.as_ptr(), null_mut(), &mut pidl, 0, null_mut()) == 0 && !pidl.is_null();
            if ok {
                ILFree(pidl);
            }
            ok
        }
    }

    /// The icon Windows shows for a Store app, found through the Apps folder.
    unsafe fn aumid_icon(cache: &mut HashMap<String, isize>, aumid: &str) -> isize {
        let key = aumid_key(aumid);
        if let Some(&i) = cache.get(&key) {
            return i;
        }
        let name = wide(&format!("shell:AppsFolder\\{aumid}"));
        let mut pidl: *mut c_void = null_mut();
        let mut icon = 0isize;
        if SHParseDisplayName(name.as_ptr(), null_mut(), &mut pidl, 0, null_mut()) == 0 && !pidl.is_null() {
            let mut info: ShFileInfo = std::mem::zeroed();
            // SHGFI_ICON | SHGFI_PIDL: the "path" is the item list we just got.
            SHGetFileInfoW(pidl as *const u16, 0, &mut info, std::mem::size_of::<ShFileInfo>() as u32, 0x100 | 0x8);
            icon = info.icon as isize;
            ILFree(pidl);
        }
        if cache.len() < 200 {
            cache.insert(key, icon);
        }
        icon
    }

    unsafe fn exe_icon(cache: &mut HashMap<String, isize>, path: &str) -> isize {
        if let Some(&i) = cache.get(path) {
            return i;
        }
        let w = wide(path);
        let mut info: ShFileInfo = std::mem::zeroed();
        SHGetFileInfoW(w.as_ptr(), 0, &mut info, std::mem::size_of::<ShFileInfo>() as u32, 0x100);
        let icon = info.icon as isize;
        if cache.len() < 200 {
            cache.insert(path.to_string(), icon);
        }
        icon
    }

    unsafe fn window_icon(h: isize) -> isize {
        let hwnd = h as *mut c_void;
        for kind in [2usize, 1, 0] {
            let mut r = 0usize;
            SendMessageTimeoutW(hwnd, 0x007F, kind, 0, 2, 40, &mut r); // WM_GETICON, SMTO_ABORTIFHUNG
            if r != 0 {
                return r as isize;
            }
        }
        GetClassLongPtrW(hwnd, -14) as isize // GCLP_HICON
    }

    /// Looks at the windows and pins again. True when what the bar shows changed. The state is only
    /// borrowed for short moments: asking other programs' windows for their title or icon can let
    /// Windows deliver messages to the bar in the middle.
    unsafe fn rescan() -> bool {
        crate::crashlog::stage(20);
        with(load_pins);
        crate::crashlog::stage(21);
        let mut wins: Vec<Win> = Vec::new();
        EnumWindows(Some(collect), &mut wins as *mut Vec<Win> as isize);
        crate::crashlog::stage(22);
        let front = GetForegroundWindow() as isize;
        let Some((pins, mut order, mut cache)) = with(|st| (st.pins.clone(), std::mem::take(&mut st.order), std::mem::take(&mut st.icons))) else {
            return false;
        };
        crate::crashlog::stage(23);
        let items = build_items(&pins, &wins, &mut order);
        crate::crashlog::stage(24);
        let mut icons: Vec<isize> = Vec::with_capacity(items.len());
        for it in &items {
            let store = if it.aumid.is_empty() { 0 } else { aumid_icon(&mut cache, &it.aumid) };
            let ico = if store != 0 {
                store
            } else if !it.aumid.is_empty() {
                it.hwnds.first().map(|&h| window_icon(h)).unwrap_or(0)
            } else if !it.exe.is_empty() {
                exe_icon(&mut cache, &it.exe)
            } else if let Some(p) = &it.pin {
                exe_icon(&mut cache, p)
            } else {
                it.hwnds.first().map(|&h| window_icon(h)).unwrap_or(0)
            };
            icons.push(ico);
        }
        crate::crashlog::stage(25);
        with(|st| {
            let changed = items != st.items || front != st.front || icons != st.item_icons;
            st.items = items;
            st.item_icons = icons;
            st.front = front;
            st.order = order;
            st.icons = cache;
            changed
        })
        .unwrap_or(false)
    }

    // ------------------------------------------------------------ window

    fn gaming() -> bool {
        app().is_some_and(crate::background::is_gaming)
    }

    fn fullscreen_busy() -> bool {
        let mut s = 0i32;
        // SAFETY: valid out pointer.
        let hr = unsafe { SHQueryUserNotificationState(&mut s) };
        hr >= 0 && matches!(s, 2..=4)
    }

    /// The height of the reserved strip: the dock itself plus the gap above and below it.
    fn bar_height(scale: f64, flush: bool) -> i32 {
        ((50.0 + if flush { 0.0 } else { 2.0 * DOCK_GAP }) * scale).round() as i32
    }

    /// Reserves the bar's strip of the screen and puts the window on it.
    unsafe fn place(hwnd: *mut c_void, cfg: Cfg, scale: f64) {
        let (sw, sh) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let h = bar_height(scale, cfg.flush);
        let mut ab = bar_data(hwnd);
        ab.edge = if cfg.top { 1 } else { 3 };
        ab.rc = RECT { left: 0, top: 0, right: sw, bottom: sh };
        // Same screen, same height, same edge as last time: nothing to do (and no message loops).
        let key = (sw, sh, h, cfg.top, hwnd as isize as i32 ^ if cfg.flush { 0x5A5A } else { 0 });
        if LAST.lock().ok().is_some_and(|l| *l == Some(key)) {
            return;
        }
        if let Ok(mut l) = LAST.lock() {
            *l = Some(key);
        }
        SHAppBarMessage(ABM_QUERYPOS, &mut ab);
        if cfg.top {
            ab.rc.bottom = ab.rc.top + h;
        } else {
            ab.rc.top = ab.rc.bottom - h;
        }
        SHAppBarMessage(ABM_SETPOS, &mut ab);
        SetWindowPos(hwnd, -1isize as *mut c_void, ab.rc.left, ab.rc.top, ab.rc.right - ab.rc.left, h, 0x10);
    }

    /// Clears any Windows blur on the bar. The frosted glass is drawn by `render` itself.
    unsafe fn glass(hwnd: *mut c_void, _cfg: Cfg) {
        let user32 = wide("user32.dll");
        let m = GetModuleHandleW(user32.as_ptr());
        if m.is_null() {
            return;
        }
        let Some(f) = GetProcAddress(m, c"SetWindowCompositionAttribute".as_ptr() as *const u8) else { return };
        let f: unsafe extern "system" fn(*mut c_void, *mut CompAttr) -> i32 = std::mem::transmute(f);
        // The glass is drawn by NEXORA itself (see `frost`), so Windows' own blur is switched off: it
        // turns solid black on PCs with transparency effects off or in battery saver.
        let mut policy = AccentPolicy { state: 0, flags: 0, color: 0, anim: 0 };
        let mut data = CompAttr { attr: 19, data: &mut policy as *mut AccentPolicy as *mut c_void, size: std::mem::size_of::<AccentPolicy>() };
        f(hwnd, &mut data);
    }

    unsafe extern "system" fn on_event(_hook: *mut c_void, _event: u32, hwnd: *mut c_void, id_object: i32, id_child: i32, _t: u32, _time: u32) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| on_event_inner(hwnd, id_object, id_child)));
    }

    unsafe fn on_event_inner(hwnd: *mut c_void, id_object: i32, id_child: i32) {
        if id_object == 0 && id_child == 0 && !hwnd.is_null() && !PENDING.swap(true, Ordering::SeqCst) {
            post(WM_SYNC);
        }
    }

    fn run() {
        // Whatever happens inside, Windows' taskbar is given back if this thread ever ends.
        if std::panic::catch_unwind(run_inner).is_err() {
            HWND_RAW.store(0, Ordering::SeqCst);
            RUNNING.store(false, Ordering::SeqCst);
            restore_native();
        }
    }

    /// Runs if the bar thread hits a Windows fault: Windows' taskbar is given back and the bar stays
    /// off for the rest of this run and the next start. NEXORA itself keeps running.
    fn on_fault() {
        FAULTED.store(true, Ordering::SeqCst);
        HWND_RAW.store(0, Ordering::SeqCst);
        RUNNING.store(false, Ordering::SeqCst);
        let _ = std::fs::write(nexora_core::data_dir().join("bar-fault.txt"), "fault");
        restore_native();
    }

    fn run_inner() {
        crate::crashlog::guard_this_thread(on_fault);
        crate::crashlog::stage(1);
        RGN_KEY.store(0, Ordering::Relaxed);
        // SAFETY: one window class, one window, hooks and the message loop all on this thread.
        unsafe {
            // The shell wants COM on a thread that asks it for icons (apartment threaded).
            CoInitializeEx(null_mut(), 2);
            let hinst = GetModuleHandleW(null());
            let class = wide("NexoraBar");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            crate::crashlog::stage(2);
            let cfg = CFG.lock().ok().and_then(|c| *c).unwrap_or(Cfg::FALLBACK);
            let title = wide("NEXORA taskbar");
            let hwnd = CreateWindowExW(0x80 | 0x0800_0000 | 0x8 | 0x0008_0000, class.as_ptr(), title.as_ptr(), 0x8000_0000, 0, 0, 10, 10, null_mut(), null_mut(), hinst, null());
            if hwnd.is_null() {
                RUNNING.store(false, Ordering::SeqCst);
                return;
            }
            HWND_RAW.store(hwnd as isize, Ordering::SeqCst);
            CREATED_MSG.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::SeqCst);
            crate::crashlog::stage(3);
            let scale = GetDpiForWindow(hwnd).max(96) as f64 / 96.0;
            ST.with(|s| {
                *s.borrow_mut() = Some(St {
                    pins: Vec::new(),
                    pins_stamp: None,
                    pins_sig: 0,
                    order: Vec::new(),
                    items: Vec::new(),
                    icons: HashMap::new(),
                    item_icons: Vec::new(),
                    front: 0,
                    hits: Vec::new(),
                    shown: 0,
                    hot: None,
                    tracking: false,
                    clock: String::new(),
                    battery: (255, false, false),
                    cfg,
                    scale,
                })
            });
            let mut ab = bar_data(hwnd);
            ab.callback = WM_APPBAR;
            crate::crashlog::stage(4);
            SHAppBarMessage(ABM_NEW, &mut ab);
            crate::crashlog::stage(5);
            glass(hwnd, cfg);
            crate::crashlog::stage(6);
            place(hwnd, cfg, scale);
            crate::crashlog::stage(7);
            rescan();
            crate::crashlog::stage(8);
            // Show the bar only once it has drawn itself; if it cannot, Windows' taskbar stays as it is.
            if !render(hwnd) {
                DestroyWindow(hwnd);
                HWND_RAW.store(0, Ordering::SeqCst);
                ST.with(|s| *s.borrow_mut() = None);
                RUNNING.store(false, Ordering::SeqCst);
                return;
            }
            crate::crashlog::stage(9);
            ShowWindow(hwnd, 4); // SW_SHOWNOACTIVATE
            crate::crashlog::stage(10);
            // Only now, with our bar on screen, is Windows' taskbar put away, and a watchdog is
            // left behind to bring it back if NEXORA is ever killed.
            spawn_watchdog();
            crate::crashlog::stage(11);
            hide_native();
            crate::crashlog::stage(12);
            SetTimer(hwnd, T_TICK, TICK_MS, None);
            let hooks: Vec<*mut c_void> = [(3u32, 3u32), (0x16, 0x17), (0x8000, 0x8003)].iter().map(|&(a, b)| SetWinEventHook(a, b, null_mut(), Some(on_event), 0, 0, 0)).collect();

            crate::crashlog::stage(13);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            for h in hooks {
                if !h.is_null() {
                    UnhookWinEvent(h);
                }
            }
            HWND_RAW.store(0, Ordering::SeqCst);
            ST.with(|s| *s.borrow_mut() = None);
            RUNNING.store(false, Ordering::SeqCst);
            restore_native();
        }
    }

    unsafe fn tap(keys: &[u8]) {
        for &k in keys {
            keybd_event(k, 0, 0, 0);
        }
        for &k in keys.iter().rev() {
            keybd_event(k, 0, 2, 0);
        }
    }

    unsafe fn open_target(what: &str) {
        let w = wide(what);
        let op = wide("open");
        ShellExecuteW(null_mut(), op.as_ptr(), w.as_ptr(), null(), null(), 1);
    }

    unsafe fn activate(h: isize) {
        let hwnd = h as *mut c_void;
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, 9);
        }
        SetForegroundWindow(hwnd);
    }

    fn open_nexora(page: &'static str) {
        if let Some(a) = app() {
            let a2 = a.clone();
            let _ = a.run_on_main_thread(move || crate::pet::open_page(&a2, page));
        }
    }

    fn hit_at(st: &St, x: i32, y: i32) -> Option<What> {
        st.hits.iter().find(|h| x >= h.rect.left && x < h.rect.right && y >= h.rect.top && y < h.rect.bottom).map(|h| h.what)
    }

    /// What a click on an app button does: open it, bring it up, minimise it or cycle its windows.
    unsafe fn click_item(i: usize) {
        let item = with(|st| st.items.get(i).cloned()).flatten();
        let Some(item) = item else { return };
        let front = GetForegroundWindow() as isize;
        match click_act(&item.hwnds, front) {
            Act::Launch => {
                if let Some(p) = &item.pin {
                    open_target(p);
                }
            }
            Act::Activate(h) => activate(h),
            Act::Minimize(h) => {
                ShowWindow(h as *mut c_void, 6);
            }
        }
    }

    /// The overflow button: a menu of the apps that did not fit on the dock.
    unsafe fn on_more(hwnd: *mut c_void) {
        let hidden: Vec<(usize, String)> = with(|st| st.items.iter().enumerate().skip(st.shown).map(|(i, it)| (i, item_name(&it.exe, &it.key))).collect()).unwrap_or_default();
        if hidden.is_empty() {
            return;
        }
        let menu = CreatePopupMenu();
        for (i, name) in hidden.iter().take(60) {
            AppendMenuW(menu, 0, 100 + *i, wide(name).as_ptr());
        }
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let top = with(|st| st.cfg.top).unwrap_or(false);
        let cmd = TrackPopupMenu(menu, 0x100 | 0x2 | if top { 0 } else { 0x20 }, p.x, p.y, 0, hwnd, null());
        DestroyMenu(menu);
        PostMessageW(hwnd, 0, 0, 0);
        if cmd >= 100 {
            click_item(cmd as usize - 100);
        }
    }

    unsafe fn on_click(hwnd: *mut c_void, x: i32, y: i32) {
        let what = with(|st| hit_at(st, x, y)).flatten();
        let Some(what) = what else { return };
        match what {
            What::Start => tap(&[0x5B]),
            What::Search => tap(&[0x5B, 0x53]),
            What::TaskView => tap(&[0x5B, 0x09]),
            What::More => on_more(hwnd),
            What::Quick => tap(&[0x5B, 0x41]),
            What::Clock => tap(&[0x5B, 0x4E]),
            What::Agent => {
                if let Some(a) = app() {
                    let a2 = a.clone();
                    let _ = a.run_on_main_thread(move || crate::overlay::open_agent(&a2));
                }
            }
            What::Desktop => tap(&[0x5B, 0x44]),
            What::Battery => open_target("ms-settings:batterysaver"),
            What::Device => open_nexora("devices"),
            What::App(i) => click_item(i),
        }
        let _ = hwnd;
    }

    unsafe fn on_menu(hwnd: *mut c_void, x: i32, y: i32) {
        let what = with(|st| hit_at(st, x, y)).flatten();
        let menu = CreatePopupMenu();
        let item = if let Some(What::App(i)) = what { with(|st| st.items.get(i).cloned()).flatten() } else { None };
        if let Some(it) = &item {
            if !it.hwnds.is_empty() {
                AppendMenuW(menu, 0, 1, wide("Close window").as_ptr());
            }
            if it.pin.is_some() {
                AppendMenuW(menu, 0, 2, wide("Open new window").as_ptr());
            }
        }
        if item.is_some() {
            AppendMenuW(menu, 0x800, 0, null()); // separator
        }
        // The same choices the Windows taskbar offers on a right-click.
        AppendMenuW(menu, 0, 5, wide("Task Manager").as_ptr());
        AppendMenuW(menu, 0, 6, wide("Show the desktop").as_ptr());
        AppendMenuW(menu, 0x800, 0, null());
        AppendMenuW(menu, 0, 7, wide("Cascade windows").as_ptr());
        AppendMenuW(menu, 0, 8, wide("Show windows stacked").as_ptr());
        AppendMenuW(menu, 0, 9, wide("Show windows side by side").as_ptr());
        AppendMenuW(menu, 0x800, 0, null());
        AppendMenuW(menu, 0, 11, wide("Windows taskbar settings").as_ptr());
        AppendMenuW(menu, 0, 3, wide("NEXORA dock settings").as_ptr());
        AppendMenuW(menu, 0, 4, wide("Turn off and use the Windows taskbar").as_ptr());
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let top = with(|st| st.cfg.top).unwrap_or(false);
        let cmd = TrackPopupMenu(menu, 0x100 | 0x2 | if top { 0 } else { 0x20 }, p.x, p.y, 0, hwnd, null());
        DestroyMenu(menu);
        PostMessageW(hwnd, 0, 0, 0);
        match cmd {
            1 => {
                if let Some(h) = item.and_then(|i| i.hwnds.first().copied()) {
                    PostMessageW(h as *mut c_void, 0x0010, 0, 0); // WM_CLOSE
                }
            }
            2 => {
                if let Some(p) = item.and_then(|i| i.pin) {
                    open_target(&p);
                }
            }
            3 => open_nexora("customize"),
            5 => open_target("taskmgr.exe"),
            6 => tap(&[0x5B, 0x44]),
            7 => {
                CascadeWindows(null_mut(), 0, null(), 0, null());
            }
            8 => {
                TileWindows(null_mut(), 1, null(), 0, null()); // MDITILE_HORIZONTAL
            }
            9 => {
                TileWindows(null_mut(), 0, null(), 0, null()); // MDITILE_VERTICAL
            }
            11 => open_target("ms-settings:taskbar"),
            4 => {
                if let Some(a) = app() {
                    use tauri::Manager;
                    if let Some(db) = a.try_state::<crate::commands::Db>() {
                        let mut s = db.get_settings();
                        s.bar_enabled = false;
                        db.update_settings(s);
                    }
                    apply(a, Cfg::from(a));
                }
            }
            _ => {}
        }
    }

    unsafe extern "system" fn proc(hwnd: *mut c_void, msg: u32, wp: usize, lp: isize) -> isize {
        // A panic must never cross into Windows: it would end NEXORA. Treat it as "not handled".
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| proc_inner(hwnd, msg, wp, lp))).unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wp, lp))
    }

    unsafe fn proc_inner(hwnd: *mut c_void, msg: u32, wp: usize, lp: isize) -> isize {
        crate::crashlog::message(msg);
        let x = (lp & 0xFFFF) as i16 as i32;
        let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
        match msg {
            0x0014 => 1, // WM_ERASEBKGND: the bar is drawn in one go by `render`
            WM_REPAINT => {
                render(hwnd);
                0
            }
            WM_SYNC => {
                SetTimer(hwnd, T_SYNC, 120, None);
                0
            }
            WM_CFG => {
                if let Some(cfg) = CFG.lock().ok().and_then(|c| *c) {
                    let scale = with(|st| {
                        st.cfg = cfg;
                        st.scale
                    })
                    .unwrap_or(1.0);
                    glass(hwnd, cfg);
                    place(hwnd, cfg, scale);
                    render(hwnd);
                }
                0
            }
            WM_APPBAR => {
                match wp {
                    1 => {
                        // ABN_POSCHANGED: the screen layout moved under us
                        let (cfg, scale) = with(|st| (st.cfg, st.scale)).unwrap_or((Cfg::FALLBACK, 1.0));
                        place(hwnd, cfg, scale);
                    }
                    2 => {
                        // ABN_FULLSCREENAPP: step back for a full-screen app, return when it ends
                        let after = (if lp != 0 { 1isize } else { -1isize }) as *mut c_void;
                        SetWindowPos(hwnd, after, 0, 0, 0, 0, 0x1 | 0x2 | 0x10);
                    }
                    _ => {}
                }
                0
            }
            0x0113 => {
                // WM_TIMER
                if wp == T_SYNC {
                    KillTimer(hwnd, T_SYNC);
                    PENDING.store(false, Ordering::SeqCst);
                    if rescan() {
                        render(hwnd);
                    }
                } else {
                    tick(hwnd);
                }
                0
            }
            0x007E | 0x02E0 | 0x001A => {
                // display, DPI or system settings changed
                let scale = GetDpiForWindow(hwnd).max(96) as f64 / 96.0;
                let cfg = with(|st| {
                    st.scale = scale;
                    st.cfg
                });
                if let Some(cfg) = cfg {
                    place(hwnd, cfg, scale);
                }
                render(hwnd);
                0
            }
            0x0200 => {
                // WM_MOUSEMOVE
                let changed = with(|st| {
                    let h = hit_at(st, x, y);
                    let c = h != st.hot;
                    st.hot = h;
                    c
                })
                .unwrap_or(false);
                let need_track = with(|st| !std::mem::replace(&mut st.tracking, true)).unwrap_or(false);
                if need_track {
                    let mut t = TrackMouse { size: std::mem::size_of::<TrackMouse>() as u32, flags: 2, hwnd, hover: 0 };
                    TrackMouseEvent(&mut t);
                }
                if changed {
                    render(hwnd);
                }
                0
            }
            0x02A3 => {
                // WM_MOUSELEAVE
                with(|st| {
                    st.hot = None;
                    st.tracking = false;
                });
                render(hwnd);
                0
            }
            0x0021 => 3, // WM_MOUSEACTIVATE: never take focus from what you are typing in
            0x0202 => {
                on_click(hwnd, x, y);
                0
            }
            0x0205 => {
                on_menu(hwnd, x, y);
                0
            }
            0x0010 => {
                DestroyWindow(hwnd);
                0
            }
            0x0002 => {
                // WM_DESTROY: give the screen and the Windows taskbar back
                let mut ab = bar_data(hwnd);
                SHAppBarMessage(ABM_REMOVE, &mut ab);
                CLOSING.store(true, Ordering::SeqCst);
                restore_native();
                CLOSING.store(false, Ordering::SeqCst);
                PostQuitMessage(0);
                0
            }
            m if m != 0 && m == CREATED_MSG.load(Ordering::SeqCst) => {
                // Explorer restarted: sign in again and put its new taskbar away.
                let mut ab = bar_data(hwnd);
                ab.callback = WM_APPBAR;
                SHAppBarMessage(ABM_NEW, &mut ab);
                if let Ok(mut l) = LAST.lock() {
                    *l = None;
                }
                let (cfg, scale) = with(|st| (st.cfg, st.scale)).unwrap_or((Cfg::FALLBACK, 1.0));
                place(hwnd, cfg, scale);
                hide_native();
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    unsafe fn clock_text() -> (String, String) {
        let mut t: SystemTime = std::mem::zeroed();
        GetLocalTime(&mut t);
        let mut a = [0u16; 64];
        let mut b = [0u16; 64];
        GetTimeFormatEx(null(), 2, &t, null(), a.as_mut_ptr(), 64); // TIME_NOSECONDS
        GetDateFormatEx(null(), 1, &t, null(), b.as_mut_ptr(), 64, null()); // DATE_SHORTDATE
        (from_wide(&a), from_wide(&b))
    }

    unsafe fn power() -> (u8, bool, bool) {
        let mut s: PowerStatus = std::mem::zeroed();
        if GetSystemPowerStatus(&mut s) == 0 || s.flag == 128 || s.percent > 100 {
            return (255, false, false);
        }
        (s.percent, s.ac == 1, true)
    }

    /// The 5-second housekeeping: Game Mode, full-screen, clock, laptop battery, Explorer's taskbar.
    unsafe fn tick(hwnd: *mut c_void) {
        let quiet = gaming() || fullscreen_busy();
        let visible = IsWindowVisible(hwnd) != 0;
        if quiet && visible {
            ShowWindow(hwnd, 0);
        } else if !quiet && !visible {
            ShowWindow(hwnd, 4);
        }
        if quiet {
            return;
        }
        let tb = explorer_taskbar();
        if !tb.is_null() && IsWindowVisible(tb) != 0 {
            hide_native();
        }
        let (t, d) = clock_text();
        let clock = format!("{}\n{}", t, d);
        let bat = power();
        let changed = with(|st| {
            let c = st.clock != clock || st.battery != bat;
            st.clock = clock;
            st.battery = bat;
            c
        })
        .unwrap_or(false);
        if changed {
            render(hwnd);
        }
    }

    // ------------------------------------------------------------ painting

    struct Fonts {
        icon: *mut c_void,
        text: *mut c_void,
        small: *mut c_void,
    }

    unsafe fn text_w(dc: *mut c_void, font: *mut c_void, s: &[u16]) -> i32 {
        SelectObject(dc, font);
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut sz);
        sz.cx
    }

    /// Writes `s` inside `r`, centred up and down, left (0), centred (1) or right (2). Plain GDI
    /// (measure, then TextOut), so no User32 text call is involved.
    unsafe fn put(dc: *mut c_void, r: &RECT, s: &[u16], font: *mut c_void, align: u8) {
        if s.is_empty() {
            return;
        }
        SelectObject(dc, font);
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut sz);
        let x = match align {
            1 => r.left + (r.right - r.left - sz.cx) / 2,
            2 => r.right - sz.cx,
            _ => r.left,
        };
        let y = r.top + (r.bottom - r.top - sz.cy) / 2;
        TextOutW(dc, x, y, s.as_ptr(), s.len() as i32);
    }

    unsafe fn rrect(dc: *mut c_void, r: &RECT, color: u32, radius: i32) {
        let brush = CreateSolidBrush(color);
        let old_b = SelectObject(dc, brush);
        let old_p = SelectObject(dc, GetStockObject(8)); // NULL_PEN
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, old_p);
        SelectObject(dc, old_b);
        DeleteObject(brush);
    }

    /// A copy of what is on screen at this place (pixels 0x00RRGGBB). Layered windows, which includes
    /// the bar itself, are left out by Windows when copying like this.
    /// What is behind the dock, already frosted. Copied rarely and then remembered: copying it on every
    /// repaint would photograph the dock itself (a hovered, brighter dock goes into the next frame, which
    /// makes it brighter again, until it is white). The dock is hidden for a moment while it is copied.
    unsafe fn backdrop_for(hwnd: *mut c_void, x: i32, y: i32, w: i32, h: i32, reshow: &mut bool) -> Vec<u32> {
        type Cached = ((i32, i32, i32, i32), std::time::Instant, Vec<u32>);
        static CACHE: Mutex<Option<Cached>> = Mutex::new(None);
        if let Ok(c) = CACHE.lock() {
            if let Some((r, at, f)) = c.as_ref() {
                if *r == (x, y, w, h) && at.elapsed().as_secs() < 300 {
                    return f.clone();
                }
            }
        }
        ShowWindow(hwnd, 0); // SW_HIDE
        std::thread::sleep(std::time::Duration::from_millis(55));
        let shot = capture(x, y, w, h);
        *reshow = true;
        let f = shot
            .map(|px| frost(&px, w as usize, h as usize))
            .filter(|f| f.len() == (w * h) as usize && !mostly_black(f))
            .unwrap_or_else(|| aurora(w as usize, h as usize));
        if let Ok(mut c) = CACHE.lock() {
            *c = Some(((x, y, w, h), std::time::Instant::now(), f.clone()));
        }
        f
    }

    unsafe fn capture(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u32>> {
        if w <= 0 || h <= 0 || w > 16000 || h > 400 {
            return None;
        }
        let sdc = GetDC(null_mut());
        if sdc.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(sdc);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits: *mut c_void = null_mut();
        let dib = CreateDIBSection(mem, &bmi, 0, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(mem);
            ReleaseDC(null_mut(), sdc);
            return None;
        }
        let old = SelectObject(mem, dib);
        let ok = BitBlt(mem, 0, 0, w, h, sdc, x, y, 0x00CC_0020) != 0; // SRCCOPY
        let out = if ok { Some(std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).to_vec()) } else { None };
        SelectObject(mem, old);
        DeleteObject(dib);
        DeleteDC(mem);
        ReleaseDC(null_mut(), sdc);
        out
    }

    /// A pane of glass over a rounded area: white blended into what the bar already shows there, a bit
    /// stronger at the top, with a fine bright rim. `strength` is 0 to 255 at the top edge. Only used
    /// while the glass is on; returns false (nothing drawn) otherwise.
    unsafe fn glass_pane(r: &RECT, radius: i32, strength: u32) -> bool {
        let ptr = GLASS_BUF.load(Ordering::Relaxed);
        if ptr.is_null() {
            return false;
        }
        let (bw, bh) = (GLASS_W.load(Ordering::Relaxed) as i32, GLASS_H.load(Ordering::Relaxed) as i32);
        let (ox, oy) = (GLASS_OX.load(Ordering::Relaxed), GLASS_OY.load(Ordering::Relaxed));
        let h = (r.bottom - r.top).max(1);
        let rf = radius.max(0) as f64;
        let blend = |p: &mut u32, a: u32| {
            let mut out = *p & 0xFF00_0000;
            for shift in [16u32, 8, 0] {
                let c = (*p >> shift) & 0xFF;
                // Toward a cool, slightly blue white and never all the way, so a hovered button stays glass.
                let target: u32 = match shift {
                    16 => 236,
                    8 => 240,
                    _ => 255,
                };
                out |= (c + (target.saturating_sub(c)) * a / 255) << shift;
            }
            *p = out;
        };
        for row in 0..h {
            let y = r.top + row + oy;
            if y < 0 || y >= bh {
                continue;
            }
            let t = row as f64 / (h - 1).max(1) as f64;
            let dy = if row < radius {
                (radius - row) as f64 - 0.5
            } else if row >= h - radius {
                (row - (h - radius)) as f64 + 0.5
            } else {
                0.0
            };
            let inset = if dy > 0.0 { (rf - (rf * rf - dy * dy).max(0.0).sqrt()).round() as i32 } else { 0 };
            let a = (strength as f64 * (0.45 + 0.55 * (1.0 - t))) as u32;
            let edge_row = row == 0 || row == h - 1;
            let (x0, x1) = (r.left + inset, r.right - inset);
            for x in x0..x1 {
                let xx = x + ox;
                if xx < 0 || xx >= bw {
                    continue;
                }
                let at_edge = edge_row || x - x0 < 1 || x1 - 1 - x < 1;
                let p = &mut *ptr.add((y * bw + xx) as usize);
                blend(p, if at_edge { (a + 36).min(110) } else { a });
            }
        }
        true
    }

    /// A plain filled rectangle (GDI only).
    unsafe fn fill(dc: *mut c_void, r: &RECT, color: u32) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        let brush = CreateSolidBrush(color);
        let old = SelectObject(dc, brush);
        PatBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x00F0_0021); // PATCOPY
        SelectObject(dc, old);
        DeleteObject(brush);
    }

    /// A rounded shape filled top to bottom from one colour to another, line by line.
    unsafe fn grad_tile(dc: *mut c_void, r: &RECT, top: (u32, u32, u32), bot: (u32, u32, u32), radius: i32) {
        let h = (r.bottom - r.top).max(1);
        let rf = radius.max(0) as f64;
        for row in 0..h {
            let t = row as f64 / (h - 1).max(1) as f64;
            let mix = |a: u32, b: u32| (a as f64 + (b as f64 - a as f64) * t).round() as u32;
            let c = rgb(mix(top.0, bot.0), mix(top.1, bot.1), mix(top.2, bot.2));
            let dy = if row < radius {
                (radius - row) as f64 - 0.5
            } else if row >= h - radius {
                (row - (h - radius)) as f64 + 0.5
            } else {
                0.0
            };
            let inset = if dy > 0.0 { (rf - (rf * rf - dy * dy).max(0.0).sqrt()).round() as i32 } else { 0 };
            fill(dc, &RECT { left: r.left + inset, top: r.top + row, right: r.right - inset, bottom: r.top + row + 1 }, c);
        }
    }

    /// A one pixel outline around a rounded shape.
    unsafe fn outline(dc: *mut c_void, r: &RECT, color: u32, radius: i32) {
        let pen = CreatePen(0, 1, color);
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, GetStockObject(5)); // NULL_BRUSH
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(pen);
    }

    /// The four panes of the Windows logo, centred on (cx, cy).
    unsafe fn logo(dc: *mut c_void, cx: i32, cy: i32, pane: (i32, i32), colors: (u32, u32), radius: i32) {
        let (pane, gap) = pane;
        let (upper, lower) = colors;
        let total = 2 * pane + gap;
        let (lx, ly) = (cx - total / 2, cy - total / 2);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let r = RECT { left: lx + dx * (pane + gap), top: ly + dy * (pane + gap), right: lx + dx * (pane + gap) + pane, bottom: ly + dy * (pane + gap) + pane };
            rrect(dc, &r, if dy == 0 { upper } else { lower }, radius);
        }
    }

    fn rgb(r: u32, g: u32, b: u32) -> u32 {
        r | (g << 8) | (b << 16)
    }

    /// Draws the whole bar into a 32-bit picture and hands it to Windows. The background is the dark
    /// glass tint at the chosen opacity; everything the bar draws on it (icons, text, highlights) is
    /// fully solid. Returns false if it could not draw.
    unsafe fn render(hwnd: *mut c_void) -> bool {
        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rc);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 || w > 16000 || h > 400 {
            return false;
        }
        crate::crashlog::stage(30);
        let opacity = with(|st| st.cfg.opacity).unwrap_or(55);
        let screen_dc = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen_dc);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits: *mut c_void = null_mut();
        let dib = CreateDIBSection(mem, &bmi, 0, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(mem);
            ReleaseDC(null_mut(), screen_dc);
            return false;
        }
        crate::crashlog::stage(31);
        let old = SelectObject(mem, dib);
        let buf = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        let bg = bg_pixel(opacity);
        buf.fill(bg);
        SetBkMode(mem, 1);
        crate::crashlog::stage(32);
        // A floating dock: the window is the strip of screen that is reserved, the dock is a rounded
        // glass pill in the middle of it, only as wide as its contents. First a measuring pass at full
        // width, then the real drawing at the width that fits.
        let scale = with(|st| st.scale).unwrap_or(1.0);
        let (flush, align) = with(|st| (st.cfg.flush, st.cfg.align)).unwrap_or((false, 1));
        let gap = if flush { 0 } else { (DOCK_GAP * scale).round() as i32 };
        let dock_h = h - 2 * gap;
        let side = if flush { 0 } else { (24.0 * scale).round() as i32 };
        let full = (w - 2 * side).max(100);
        let (x_end, right_edge) = with(|st| draw(mem, full, dock_h, st)).unwrap_or((full, full));
        let mid = (14.0 * scale).round() as i32;
        let dw = if flush { full } else { (x_end + mid + (full - right_edge)).clamp(100, full) };
        buf.fill(bg);
        let ox = if flush { 0 } else { dock_x(align, w, dw, side) };
        let corner = if flush { 0 } else { (DOCK_ROUND * scale).round() as i32 };
        // Glass on: copy what is behind the dock, blur it, tint it, and paint that as the dock's floor.
        let glass_on = with(|st| st.cfg.blur).unwrap_or(false);
        let mut reshow = false;
        if glass_on {
            let backdrop = backdrop_for(hwnd, rc.left + ox, rc.top + gap, dw, dock_h, &mut reshow);
            for y in 0..dock_h {
                let row = ((gap + y) * w) as usize;
                for x in 0..dw {
                    buf[row + (ox + x) as usize] = glass_pixel(backdrop[(y * dw + x) as usize], opacity, y as usize, dock_h as usize);
                }
            }
            GLASS_W.store(w as u32, Ordering::Relaxed);
            GLASS_H.store(h as u32, Ordering::Relaxed);
            GLASS_OX.store(ox, Ordering::Relaxed);
            GLASS_OY.store(gap, Ordering::Relaxed);
            GLASS_BUF.store(buf.as_mut_ptr(), Ordering::Relaxed);
        }
        SetViewportOrgEx(mem, ox, gap, null_mut());
        let drawn = with(|st| {
            let r = draw(mem, dw, dock_h, st);
            for hit in st.hits.iter_mut() {
                hit.rect.left += ox;
                hit.rect.right += ox;
                hit.rect.top += gap;
                hit.rect.bottom += gap;
            }
            r
        });
        GLASS_BUF.store(null_mut(), Ordering::Relaxed);
        crate::crashlog::stage(33);
        if drawn.is_some() {
            // A fine edge around the pill, like the rim of a glass pane.
            let pen = CreatePen(0, 1, if glass_on { rgb(150, 152, 164) } else { rgb(86, 92, 120) });
            let old_pen = SelectObject(mem, pen);
            let old_brush = SelectObject(mem, GetStockObject(5)); // NULL_BRUSH
            let r = corner;
            RoundRect(mem, 0, 0, dw, dock_h, r, r);
            SelectObject(mem, old_brush);
            SelectObject(mem, old_pen);
            DeleteObject(pen);
        }
        SetViewportOrgEx(mem, 0, 0, null_mut());
        if glass_on {
            // The whole dock floor is opaque glass; GDI leaves the alpha of what it drew empty.
            for p in buf.iter_mut() {
                *p |= 0xFF00_0000;
            }
        } else {
            // Anything the bar drew differs from the background: make it fully solid.
            for p in buf.iter_mut() {
                if *p != bg {
                    *p |= 0xFF00_0000;
                }
            }
        }
        // The window is clipped to the pill, so clicks and the blur stop at its edge.
        let key = ((ox as i64) << 40) ^ ((dw as i64) << 20) ^ (dock_h as i64) ^ ((gap as i64) << 56) ^ ((corner as i64) << 48);
        if RGN_KEY.swap(key, Ordering::Relaxed) != key {
            let r = corner;
            let rgn = CreateRoundRectRgn(ox, gap, ox + dw + 1, gap + dock_h + 1, r, r);
            SetWindowRgn(hwnd, rgn, 1);
        }
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        crate::crashlog::stage(34);
        let ok = UpdateLayeredWindow(hwnd, screen_dc, null(), &size, mem, &src, 0, &blend, 2) != 0;
        if reshow {
            ShowWindow(hwnd, 8); // SW_SHOWNA: back on screen, without stealing focus
        }
        crate::crashlog::stage(35);
        SelectObject(mem, old);
        DeleteObject(dib);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen_dc);
        ok
    }

    /// The glass colour as a premultiplied 0xAARRGGBB pixel.
    fn bg_pixel(opacity: u8) -> u32 {
        let a = tint(opacity) >> 24;
        let (r, g, b) = (0x12u32, 0x14u32, 0x1Cu32);
        (a << 24) | ((r * a / 255) << 16) | ((g * a / 255) << 8) | (b * a / 255)
    }

    unsafe fn draw(dc: *mut c_void, w: i32, h: i32, st: &mut St) -> (i32, i32) {
        let s = st.scale;
        let px = |v: f64| (v * s).round() as i32;
        crate::crashlog::stage(40);
        let face_i = wide("Segoe MDL2 Assets");
        let face_t = wide("Segoe UI");
        let f = Fonts {
            icon: CreateFontW(-px(17.0), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, face_i.as_ptr()),
            text: CreateFontW(-px(14.0), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, face_t.as_ptr()),
            small: CreateFontW(-px(12.0), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, face_t.as_ptr()),
        };
        crate::crashlog::stage(41);
        st.hits.clear();
        let white = rgb(245, 247, 255);
        let dim = rgb(170, 176, 200);
        let hot = st.hot;
        let (cell_d, icon_d) = match st.cfg.size {
            0 => (40.0, 20.0),
            2 => (52.0, 28.0),
            _ => (46.0, 24.0),
        };
        let cell = px(cell_d);
        let pad = px(8.0);
        let ph = px(6.0);
        let round = px(10.0);

        // ---- right side, from the edge inwards
        let mut rx = w - pad;
        // show desktop sliver
        let r = RECT { left: rx - px(5.0), top: 0, right: rx, bottom: h };
        st.hits.push(Hit { rect: r, what: What::Desktop });
        let line = RECT { left: rx - px(2.0), top: px(10.0), right: rx - px(1.0), bottom: h - px(10.0) };
        rrect(dc, &line, rgb(120, 126, 150), 0);
        rx -= px(12.0);

        let hover_bg = rgb(70, 72, 84);
        // clock: time over date
        if st.cfg.clock {
            let (t, d) = {
                let mut it = st.clock.splitn(2, '\n');
                (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
            };
            let (tw, dw) = (t.encode_utf16().collect::<Vec<u16>>(), d.encode_utf16().collect::<Vec<u16>>());
            let cw = text_w(dc, f.text, &tw).max(text_w(dc, f.small, &dw));
            let crect = RECT { left: rx - cw - ph * 2, top: px(3.0), right: rx, bottom: h - px(3.0) };
            draw_button_bg(dc, st, &crect, What::Clock, hover_bg, round);
            SetTextColor(dc, white);
            crate::crashlog::stage(42);
            let tr = RECT { left: crect.left, top: crect.top + px(2.0), right: crect.right - ph, bottom: crect.top + h / 2 + px(2.0) };
            put(dc, &tr, &tw, f.text, 2);
            SetTextColor(dc, dim);
            let dr = RECT { left: crect.left, top: crect.top + h / 2 - px(6.0), right: crect.right - ph, bottom: crect.bottom };
            put(dc, &dr, &dw, f.small, 2);
            st.hits.push(Hit { rect: crect, what: What::Clock });
            rx = crect.left - px(4.0);
        }

        // the Super Agent, right beside the clock: a glass mic that opens the island and listens
        {
            let aw = px(34.0);
            let arect = RECT { left: rx - aw, top: px(3.0), right: rx, bottom: h - px(3.0) };
            draw_button_bg(dc, st, &arect, What::Agent, hover_bg, round);
            SetTextColor(dc, if hot == Some(What::Agent) { rgb(214, 170, 255) } else { rgb(186, 140, 255) });
            put(dc, &arect, &[0xE720u16], f.icon, 1);
            st.hits.push(Hit { rect: arect, what: What::Agent });
            rx = arect.left - px(4.0);
        }

        // quick settings: wifi and volume
        let qglyph: Vec<u16> = vec![0xE701, 0x20, 0xE767];
        let qw = text_w(dc, f.icon, &qglyph) + ph * 2;
        let qrect = RECT { left: rx - qw, top: px(3.0), right: rx, bottom: h - px(3.0) };
        draw_button_bg(dc, st, &qrect, What::Quick, hover_bg, round);
        SetTextColor(dc, white);
        crate::crashlog::stage(44);
        put(dc, &qrect, &qglyph, f.icon, 1);
        st.hits.push(Hit { rect: qrect, what: What::Quick });
        rx = qrect.left - px(4.0);

        // laptop battery
        if st.battery.0 <= 100 {
            let (p, ac, _) = st.battery;
            let txt: Vec<u16> = format!("{}%", p).encode_utf16().collect();
            let g: Vec<u16> = vec![if ac { 0xEA93 } else { 0xE83F }];
            let bw = text_w(dc, f.icon, &g) + px(5.0) + text_w(dc, f.text, &txt) + ph * 2;
            let brect = RECT { left: rx - bw, top: px(3.0), right: rx, bottom: h - px(3.0) };
            draw_button_bg(dc, st, &brect, What::Battery, hover_bg, round);
            SetTextColor(dc, if p <= 15 && !ac { rgb(255, 110, 110) } else { white });
            crate::crashlog::stage(45);
            let gr = RECT { left: brect.left + ph, top: brect.top, right: brect.right, bottom: brect.bottom };
            put(dc, &gr, &g, f.icon, 0);
            let xr = RECT { left: brect.right - ph - text_w(dc, f.text, &txt), top: brect.top, right: brect.right, bottom: brect.bottom };
            put(dc, &xr, &txt, f.text, 0);
            st.hits.push(Hit { rect: brect, what: What::Battery });
            rx = brect.left - px(4.0);
        }

        // wireless devices: picture and charge
        let list = LATEST.lock().map(|l| l.clone()).unwrap_or_default();
        for b in list.iter().rev() {
            let g: Vec<u16> = vec![glyph(&b.icon)];
            let txt: Vec<u16> = label(b).encode_utf16().collect();
            let bolt = b.charging;
            let gw = text_w(dc, f.icon, &g) + if bolt { text_w(dc, f.icon, &[0xE945]) } else { 0 };
            let bw = gw + px(5.0) + text_w(dc, f.text, &txt) + ph * 2;
            let brect = RECT { left: rx - bw, top: px(3.0), right: rx, bottom: h - px(3.0) };
            draw_button_bg(dc, st, &brect, What::Device, hover_bg, round);
            let low = b.percent <= 15 && !bolt;
            SetTextColor(dc, if low { rgb(255, 110, 110) } else { white });
            crate::crashlog::stage(46);
            let gr = RECT { left: brect.left + ph, top: brect.top, right: brect.right, bottom: brect.bottom };
            put(dc, &gr, &g, f.icon, 0);
            if bolt {
                let br = RECT { left: brect.left + ph + text_w(dc, f.icon, &g), top: brect.top, right: brect.right, bottom: brect.bottom };
                put(dc, &br, &[0xE945u16], f.icon, 0);
            }
            let xr = RECT { left: brect.right - ph - text_w(dc, f.text, &txt), top: brect.top, right: brect.right, bottom: brect.bottom };
            put(dc, &xr, &txt, f.text, 0);
            st.hits.push(Hit { rect: brect, what: What::Device });
            rx = brect.left - px(2.0);
        }
        let right_edge = rx - px(8.0);

        // ---- left side: Start, search, task view, then the apps
        let mut x = pad;
        let srect = RECT { left: x, top: px(3.0), right: x + cell, bottom: h - px(3.0) };
        crate::crashlog::stage(47);
        {
            let (cx, cy) = ((srect.left + srect.right) / 2, (srect.top + srect.bottom) / 2);
            let hov = hot == Some(What::Start);
            let tile = (cell - px(6.0)).min(h - px(8.0));
            let square = RECT { left: cx - tile / 2, top: cy - tile / 2, right: cx - tile / 2 + tile, bottom: cy - tile / 2 + tile };
            match st.cfg.start {
                1 => {
                    // The Windows logo itself: the glyph Windows uses for it, in Windows blue.
                    draw_button_bg(dc, st, &srect, What::Start, hover_bg, round);
                    // Four panes drawn by hand, so it looks right on every Windows font set.
                    let c = if hov { rgb(150, 214, 255) } else { rgb(104, 192, 255) };
                    logo(dc, cx, cy, (px(8.0), px(2.0)), (c, c), px(1.0));
                }
                3 => {
                    // The NEXORA N on its brand colours.
                    draw_button_bg(dc, st, &srect, What::Start, hover_bg, round);
                    let (a, b) = if hov { ((196, 112, 255), (255, 120, 186)) } else { ((176, 76, 255), (255, 92, 170)) };
                    let rad = px(10.0);
                    grad_tile(dc, &square, a, b, rad);
                    outline(dc, &square, rgb(226, 170, 255), rad);
                    let bold = CreateFontW(-px(17.0), 0, 0, 0, 800, 0, 0, 0, 1, 0, 0, 4, 0, face_t.as_ptr());
                    SetTextColor(dc, rgb(255, 255, 255));
                    put(dc, &square, &[78u16], bold, 1);
                    DeleteObject(bold);
                }
                2 => {
                    // A round glass orb.
                    let (a, b) = if hov { ((124, 204, 255), (128, 108, 255)) } else { ((92, 174, 255), (96, 100, 238)) };
                    grad_tile(dc, &square, a, b, tile / 2);
                    outline(dc, &square, rgb(160, 200, 255), tile / 2);
                    logo(dc, cx, cy, (px(7.0), px(2.0)), (rgb(255, 255, 255), rgb(226, 238, 255)), px(1.0));
                }
                _ => {
                    // A rounded glass tile with a soft highlight along its top edge.
                    let (a, b) = if hov { ((124, 204, 255), (128, 108, 255)) } else { ((92, 174, 255), (96, 100, 238)) };
                    let rad = px(12.0);
                    grad_tile(dc, &square, a, b, rad);
                    fill(dc, &RECT { left: square.left + rad, top: square.top + 1, right: square.right - rad, bottom: square.top + 2 }, rgb(196, 224, 255));
                    outline(dc, &square, rgb(150, 190, 255), rad);
                    logo(dc, cx, cy, (px(7.0), px(2.0)), (rgb(255, 255, 255), rgb(226, 238, 255)), px(1.0));
                }
            }
        }
        st.hits.push(Hit { rect: srect, what: What::Start });
        x += cell + px(4.0);

        // Search, in the form that was picked, made smaller when the screen is short of room.
        let room = right_edge - x - 3 * cell;
        let mut mode = st.cfg.search;
        let width_of = |m: u8| match m {
            3 => px(196.0),
            2 => px(112.0),
            1 => cell,
            _ => 0,
        };
        while mode > 0 && width_of(mode) > room {
            mode -= 1;
        }
        if mode > 0 {
            let sw = width_of(mode);
            let sr = if mode == 3 { RECT { left: x, top: px(6.0), right: x + sw, bottom: h - px(6.0) } } else { RECT { left: x, top: px(3.0), right: x + sw - px(2.0), bottom: h - px(3.0) } };
            let hov = hot == Some(What::Search);
            crate::crashlog::stage(50);
            if mode == 3 {
                // Frosted glass: lighter at the top, darker at the bottom, a bright edge and a highlight.
                let rad = (sr.bottom - sr.top) / 2;
                if !glass_pane(&sr, rad, if hov { 34 } else { 20 }) {
                    let (a, b) = if hov { ((96, 98, 112), (62, 64, 78)) } else { ((78, 80, 94), (48, 50, 62)) };
                    grad_tile(dc, &sr, a, b, rad);
                    fill(dc, &RECT { left: sr.left + rad, top: sr.top + 1, right: sr.right - rad, bottom: sr.top + 2 }, rgb(150, 154, 170));
                    outline(dc, &sr, rgb(120, 124, 140), rad);
                }
            } else {
                draw_button_bg(dc, st, &sr, What::Search, hover_bg, round);
            }
            SetTextColor(dc, if mode == 3 { rgb(196, 204, 228) } else { white });
            let g = [0xE721u16];
            let gw = text_w(dc, f.icon, &g);
            if mode == 1 {
                put(dc, &sr, &g, f.icon, 1);
            } else {
                let gr = RECT { left: sr.left + px(14.0), top: sr.top, right: sr.right, bottom: sr.bottom };
                put(dc, &gr, &g, f.icon, 0);
                let tr = RECT { left: sr.left + px(14.0) + gw + px(8.0), top: sr.top, right: sr.right, bottom: sr.bottom };
                put(dc, &tr, &"Search".encode_utf16().collect::<Vec<u16>>(), f.text, 0);
            }
            st.hits.push(Hit { rect: sr, what: What::Search });
            x += sw + px(4.0);
        }

        // Task view (Win+Tab), when it is switched on.
        if st.cfg.task_view && right_edge - x > 3 * cell {
            let tr = RECT { left: x, top: px(3.0), right: x + cell - px(2.0), bottom: h - px(3.0) };
            draw_button_bg(dc, st, &tr, What::TaskView, hover_bg, round);
            SetTextColor(dc, white);
            put(dc, &tr, &[0xE7C4u16], f.icon, 1);
            st.hits.push(Hit { rect: tr, what: What::TaskView });
            x += cell;
        }

        let mut shown = fit(right_edge - x, cell, st.items.len());
        let more = shown < st.items.len();
        if more {
            // Keep one button's room for the overflow menu.
            shown = fit(right_edge - x - cell, cell, st.items.len());
        }
        st.shown = shown;
        let isz = px(icon_d);
        for i in 0..shown {
            let rect = RECT { left: x, top: px(3.0), right: x + cell - px(2.0), bottom: h - px(3.0) };
            let it = &st.items[i];
            let active = it.hwnds.contains(&st.front);
            let running = !it.hwnds.is_empty();
            let hovered = hot == Some(What::App(i));
            if active {
                if !glass_pane(&rect, round / 2, 36) {
                    rrect(dc, &rect, rgb(76, 80, 96), round);
                }
            } else if hovered && !glass_pane(&rect, round / 2, 26) {
                rrect(dc, &rect, rgb(58, 60, 72), round);
            }
            let ico = st.item_icons.get(i).copied().unwrap_or(0);
            if ico != 0 {
                crate::crashlog::stage(48);
                crate::crashlog::detail(ico as u64);
                // Only a handle Windows itself recognises as an icon is drawn.
                let mut ii: ICONINFO = std::mem::zeroed();
                if GetIconInfo(ico as *mut c_void, &mut ii) != 0 {
                    if !ii.hbmMask.is_null() {
                        DeleteObject(ii.hbmMask);
                    }
                    if !ii.hbmColor.is_null() {
                        DeleteObject(ii.hbmColor);
                    }
                    crate::crashlog::stage(49);
                    DrawIconEx(dc, rect.left + (rect.right - rect.left - isz) / 2, rect.top + (rect.bottom - rect.top - isz) / 2 - px(2.0), ico as *mut c_void, isz, isz, 0, null_mut(), 3);
                }
            }
            if running {
                let dw = if active { px(16.0) } else { px(6.0) };
                let cx = (rect.left + rect.right) / 2;
                let dot = RECT { left: cx - dw / 2, top: rect.bottom - px(5.0), right: cx + dw / 2, bottom: rect.bottom - px(2.0) };
                rrect(dc, &dot, if active { rgb(120, 190, 255) } else { rgb(150, 156, 180) }, px(3.0));
            }
            st.hits.push(Hit { rect, what: What::App(i) });
            x += cell;
        }
        if more {
            let mr = RECT { left: x, top: px(3.0), right: x + cell - px(2.0), bottom: h - px(3.0) };
            draw_button_bg(dc, st, &mr, What::More, hover_bg, round);
            SetTextColor(dc, white);
            crate::crashlog::stage(51);
            put(dc, &mr, &[0xE712u16], f.icon, 1);
            st.hits.push(Hit { rect: mr, what: What::More });
            x += cell;
        }
        for font in [f.icon, f.text, f.small] {
            DeleteObject(font);
        }
        (x, right_edge)
    }

    unsafe fn draw_button_bg(dc: *mut c_void, st: &St, r: &RECT, what: What, color: u32, radius: i32) {
        if st.hot == Some(what) && !glass_pane(r, radius / 2, 30) {
            rrect(dc, r, color, radius);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(icon: &str, percent: u8) -> DeviceBattery {
        DeviceBattery { id: "x".into(), name: "x".into(), kind: "hid".into(), icon: icon.into(), percent, approx: false, wired: false, charging: false }
    }

    fn pin(lnk: &str, exe: &str) -> Pin {
        Pin { lnk: lnk.into(), exe: exe.into(), aumid: String::new() }
    }

    fn win(h: isize, exe: &str) -> Win {
        Win { hwnd: h, exe: exe.into(), alone: false, aumid: String::new() }
    }

    #[test]
    fn frost_keeps_flat_colour_and_softens_edges() {
        let flat = vec![0x00_40_80_C0u32; 30 * 20];
        assert!(frost(&flat, 30, 20).iter().all(|&p| p == 0x00_40_80_C0));
        // A bright stripe on a dark picture is spread out, never brighter than it was.
        let mut img = vec![0u32; 60 * 12];
        for y in 0..12 {
            for x in 28..32 {
                img[y * 60 + x] = 0x00FF_FFFF;
            }
        }
        let out = frost(&img, 60, 12);
        assert_eq!(out.len(), 60 * 12);
        assert!((out[6 * 60 + 20] & 0xFF) > 0, "light reaches next to the stripe");
        assert!((out[6 * 60 + 30] & 0xFF) < 0xFF, "the stripe itself is softened");
        assert!(frost(&[], 0, 0).is_empty());
    }

    #[test]
    fn glass_is_always_opaque_and_never_black_on_a_light_picture() {
        let p = glass_pixel(0x00FF_FFFF, 15, 0, 60);
        assert_eq!(p >> 24, 0xFF);
        assert!((p & 0xFF) > 0x60, "a light backdrop stays light at low tint");
        let d = glass_pixel(0, 90, 59, 60);
        assert_eq!(d >> 24, 0xFF);
        assert!((d & 0xFF) < 0x40);
    }

    #[test]
    fn dock_sits_where_asked() {
        assert_eq!(dock_x(1, 1000, 400, 24), 300);
        assert_eq!(dock_x(0, 1000, 400, 24), 24);
        assert_eq!(dock_x(2, 1000, 400, 24), 576);
        assert_eq!(dock_x(0, 300, 400, 24), 0);
        assert_eq!(align_code("left"), 0);
        assert_eq!(align_code("anything"), 1);
    }

    #[test]
    fn programs_get_readable_names() {
        assert_eq!(app_name("c:\\windows\\explorer.exe"), "File Explorer");
        assert_eq!(app_name("c:\\program files\\google\\chrome\\chrome.exe"), "Chrome");
        assert_eq!(app_name(""), "App");
    }

    #[test]
    fn black_copies_are_spotted_and_the_fallback_is_not_black() {
        assert!(mostly_black(&[0; 100]));
        assert!(mostly_black(&[]));
        assert!(!mostly_black(&[0x00C0_4020; 100]));
        let a = aurora(40, 10);
        assert_eq!(a.len(), 400);
        assert!(!mostly_black(&a));
    }

    #[test]
    fn labels_and_icons() {
        assert_eq!(label(&dev("mouse", 93)), "93%");
        assert_eq!(label(&dev("mouse", 250)), "100%");
        assert_eq!(glyph("headset"), 0xE7F6);
        assert_ne!(glyph("mouse"), glyph("keyboard"));
        assert_eq!(glyph("whatever"), 0xE83F);
    }

    fn blob_of(names: &[&str]) -> Vec<u8> {
        let mut b = vec![0x14, 0x00, 0x1F, 0x80, 0x00, 0x00];
        for n in names {
            b.extend_from_slice(&[0x32, 0x00, 0x00, 0x00]);
            b.extend(n.encode_utf16().flat_map(|u| u.to_le_bytes()));
            b.extend_from_slice(&[0, 0, 0, 0]);
        }
        b
    }

    #[test]
    fn names_for_the_overflow_menu() {
        assert_eq!(item_name("c:\\apps\\chrome.exe", "x"), "Chrome");
        assert_eq!(item_name("", "hwnd:5"), "Hwnd:5");
        assert!(blob_has(&blob_of(&["MSEdge"]), "msedge"));
        assert!(blob_has(b"..MSEdge..", "MSEdge"));
        assert!(!blob_has(b"nothing", "MSEdge"));
    }

    #[test]
    fn pins_follow_the_order_windows_keeps() {
        let names: Vec<String> = ["Alpha.lnk", "Google Chrome.lnk", "Chrome.lnk", "Zeta.lnk"].iter().map(|s| s.to_string()).collect();
        let blob = blob_of(&["Zeta.lnk", "Google Chrome.lnk", "Chrome.lnk", "Alpha.lnk"]);
        let order: Vec<&str> = order_pins(&names, &blob).iter().map(|&i| names[i].as_str()).collect();
        assert_eq!(order, ["Zeta.lnk", "Google Chrome.lnk", "Chrome.lnk", "Alpha.lnk"]);
    }

    #[test]
    fn a_short_name_is_not_taken_from_inside_a_longer_one() {
        let names: Vec<String> = ["Chrome.lnk".to_string(), "Google Chrome.lnk".to_string()].to_vec();
        let blob = blob_of(&["Google Chrome.lnk"]);
        let order: Vec<&str> = order_pins(&names, &blob).iter().map(|&i| names[i].as_str()).collect();
        assert_eq!(order, ["Google Chrome.lnk", "Chrome.lnk"]);
    }

    #[test]
    fn unknown_pins_keep_alphabetical_order_after_the_known_ones() {
        let names: Vec<String> = ["b.lnk", "a.lnk", "c.lnk"].iter().map(|s| s.to_string()).collect();
        let order: Vec<&str> = order_pins(&names, &blob_of(&["c.lnk"])).iter().map(|&i| names[i].as_str()).collect();
        assert_eq!(order, ["c.lnk", "a.lnk", "b.lnk"]);
        assert_eq!(order_pins(&names, &[]).len(), 3);
    }

    #[test]
    fn tint_keeps_the_opacity_and_never_goes_fully_clear() {
        assert_eq!(tint(100) >> 24, 255);
        assert_eq!(tint(0) >> 24, 1);
        assert_eq!(tint(50) >> 24, 127);
        assert_eq!(tint(200) >> 24, 255);
    }

    fn make_lnk(target: &str) -> Vec<u8> {
        let mut b = vec![0u8; 0x4C];
        b[0] = 0x4C;
        b[0x14] = 2; // HasLinkInfo only
        let base = target.as_bytes();
        let hdr = 0x1Cu32;
        let suffix_off = hdr + base.len() as u32 + 1;
        let size = suffix_off + 1;
        let mut info = Vec::new();
        info.extend_from_slice(&size.to_le_bytes());
        info.extend_from_slice(&hdr.to_le_bytes());
        info.extend_from_slice(&1u32.to_le_bytes());
        info.extend_from_slice(&0u32.to_le_bytes());
        info.extend_from_slice(&hdr.to_le_bytes());
        info.extend_from_slice(&0u32.to_le_bytes());
        info.extend_from_slice(&suffix_off.to_le_bytes());
        info.extend_from_slice(base);
        info.push(0);
        info.push(0);
        b.extend(info);
        b
    }

    #[test]
    fn reads_the_program_out_of_a_shortcut() {
        assert_eq!(lnk_target(&make_lnk("C:\\Apps\\a.exe")).as_deref(), Some("C:\\Apps\\a.exe"));
    }

    #[test]
    fn bad_shortcuts_give_nothing_instead_of_crashing() {
        assert_eq!(lnk_target(&[]), None);
        assert_eq!(lnk_target(&[1, 2, 3]), None);
        let mut cut = make_lnk("C:\\Apps\\a.exe");
        cut.truncate(0x50);
        assert_eq!(lnk_target(&cut), None);
        let mut junk = vec![0xFFu8; 200];
        junk[0] = 0x4C;
        junk[1] = 0;
        junk[2] = 0;
        junk[3] = 0;
        let _ = lnk_target(&junk);
    }

    #[test]
    fn pins_come_first_and_running_windows_join_their_pin() {
        let pins = vec![pin("a.lnk", "c:\\a.exe"), pin("b.lnk", "c:\\b.exe")];
        let wins = vec![win(10, "c:\\z.exe"), win(11, "c:\\b.exe"), win(12, "c:\\b.exe")];
        let mut order = Vec::new();
        let items = build_items(&pins, &wins, &mut order);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].hwnds, Vec::<isize>::new());
        assert_eq!(items[1].hwnds, vec![11, 12]);
        assert_eq!(items[2].exe, "c:\\z.exe");
        assert!(items[2].pin.is_none());
    }

    #[test]
    fn unpinned_apps_keep_the_order_they_opened_in() {
        let mut order = Vec::new();
        let first = build_items(&[], &[win(1, "c:\\x.exe"), win(2, "c:\\y.exe")], &mut order);
        assert_eq!(first[0].exe, "c:\\x.exe");
        // the z-order flips (y is now in front) but the buttons stay put
        let again = build_items(&[], &[win(2, "c:\\y.exe"), win(1, "c:\\x.exe"), win(3, "c:\\w.exe")], &mut order);
        assert_eq!(again.iter().map(|i| i.exe.as_str()).collect::<Vec<_>>(), vec!["c:\\x.exe", "c:\\y.exe", "c:\\w.exe"]);
        // a closed app leaves the order
        let gone = build_items(&[], &[win(3, "c:\\w.exe")], &mut order);
        assert_eq!(gone.len(), 1);
        assert_eq!(order, vec!["c:\\w.exe".to_string()]);
    }

    #[test]
    fn store_app_windows_are_never_merged() {
        let a = Win { hwnd: 1, exe: String::new(), alone: true, aumid: String::new() };
        let b = Win { hwnd: 2, exe: String::new(), alone: true, aumid: String::new() };
        let items = build_items(&[], &[a, b], &mut Vec::new());
        assert_eq!(items.len(), 2);
    }

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
    }

    #[test]
    fn store_apps_are_found_in_the_pin_list_in_order() {
        let mut blob = vec![0x14, 0x00, 0x1F, 0x80, 0x01];
        blob.extend(utf16("Chrome.lnk"));
        blob.extend_from_slice(&[0, 0, 0, 0, 0xFF, 0]);
        blob.extend(utf16("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"));
        blob.extend_from_slice(&[0, 0, 7]);
        blob.extend(utf16("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
        blob.extend_from_slice(&[0, 0]);
        blob.extend(utf16("5319275a.whatsappdesktop_cv1g1gvanyjgm!app"));
        let ids = aumids_in(&blob);
        assert_eq!(ids.len(), 2, "{ids:?}");
        assert_eq!(ids[0].1, "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App");
        assert_eq!(ids[1].1, "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App");
        assert!(ids[0].0 < ids[1].0);
    }

    #[test]
    fn plain_text_and_short_names_are_not_taken_for_store_apps() {
        let mut blob = utf16("Windows.Explorer");
        blob.extend(utf16("a!b"));
        blob.extend(utf16("Some_text!"));
        assert!(aumids_in(&blob).is_empty());
        assert!(aumids_in(&[]).is_empty());
    }

    #[test]
    fn a_store_app_window_joins_its_pin_and_is_named_from_its_id() {
        let id = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";
        let pin = Pin { lnk: format!("shell:AppsFolder\\{id}"), exe: String::new(), aumid: id.into() };
        let w = Win { hwnd: 5, exe: "c:\\program files\\windowsapps\\x\\wa.exe".into(), alone: false, aumid: id.to_lowercase() };
        let w2 = Win { hwnd: 6, exe: String::new(), alone: false, aumid: id.into() };
        let items = build_items(&[pin], &[w, w2], &mut Vec::new());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].hwnds, vec![5, 6]);
        assert_eq!(item_name("", &items[0].key), "Whatsappdesktop");
    }

    #[test]
    fn the_choices_in_settings_map_to_codes() {
        assert_eq!((search_code("hidden"), search_code("icon"), search_code("label"), search_code("box"), search_code("?")), (0, 1, 2, 3, 3));
        assert_eq!((start_code("glass"), start_code("logo"), start_code("orb"), start_code("nexora"), start_code("?")), (0, 1, 2, 3, 0));
        assert_eq!((size_code("small"), size_code("medium"), size_code("large"), size_code("?")), (0, 1, 2, 1));
    }

    #[test]
    fn clicks_do_the_expected_thing() {
        assert_eq!(click_act(&[], 5), Act::Launch);
        assert_eq!(click_act(&[7], 5), Act::Activate(7));
        assert_eq!(click_act(&[7], 7), Act::Minimize(7));
        assert_eq!(click_act(&[7, 8, 9], 8), Act::Activate(9));
        assert_eq!(click_act(&[7, 8, 9], 9), Act::Activate(7));
    }

    #[test]
    fn buttons_that_do_not_fit_are_dropped() {
        assert_eq!(fit(500, 50, 20), 10);
        assert_eq!(fit(500, 50, 3), 3);
        assert_eq!(fit(0, 50, 3), 0);
        assert_eq!(fit(100, 0, 3), 0);
    }

    #[test]
    fn the_cache_round_trips() {
        let list = vec![dev("mouse", 93), dev("headset", 30)];
        let s = serde_json::to_string(&list).unwrap();
        let back: Vec<DeviceBattery> = serde_json::from_str(&s).unwrap();
        assert_eq!(back, list);
    }
}
