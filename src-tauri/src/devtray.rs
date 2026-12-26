//! Battery icons in the notification area (by the clock): one small icon per wireless device with
//! its picture (headphones, mouse, keyboard, controller) and its charge as a number.
//!
//! Lightweight by design: one thread that sleeps, wakes every 20 seconds, and only does work when a
//! refresh is due (controllers and Logitech devices every 90 seconds, Bluetooth every 5 minutes), never
//! during Game Mode. The icons are drawn here from a tiny built-in font, no images are stored.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use nexora_core::system::devices::{self, DeviceBattery};
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::Db;

const SIZE: usize = 32;
const MAX_ICONS: usize = 6;

const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

fn glyph(icon: &str) -> [&'static str; 9] {
    match icon {
        "headset" => ["...#####...", "..#.....#..", ".#.......#.", ".#.......#.", "##.......##", "###.....###", "###.....###", "###.....###", "##.......##"],
        "mouse" => ["...#####...", "..###.###..", "..###.###..", "..###.###..", "..#######..", "..#######..", "..#######..", "...#####...", "....###...."],
        "keyboard" => ["...........", "###########", "#.#.#.#.#.#", "###########", "#.#.#.#.#.#", "###########", "#.#######.#", "###########", "..........."],
        "controller" => ["..#######..", ".#########.", "##.#####.##", "#...###.#.#", "##.#####.##", "#####.#####", "####...####", "###.....###", "##.......##"],
        _ => ["...........", ".#########.", ".#.......##", ".#.......##", ".#.......##", ".#.......##", ".#########.", "...........", "..........."],
    }
}

/// The colour of the number: red at 15% or less, amber to 30%, blue while charging, green otherwise.
pub fn level_color(percent: u8, charging: bool) -> [u8; 3] {
    if charging {
        [90, 170, 255]
    } else if percent <= 15 {
        [255, 90, 90]
    } else if percent <= 30 {
        [255, 190, 70]
    } else {
        [90, 230, 150]
    }
}

/// A 32x32 RGBA icon: dark rounded square, the device picture on top, the number below.
pub fn render(icon: &str, percent: u8, charging: bool) -> Vec<u8> {
    let mut px = vec![0u8; SIZE * SIZE * 4];
    let mut put = |x: usize, y: usize, c: [u8; 4]| {
        if x < SIZE && y < SIZE {
            let i = (y * SIZE + x) * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    };
    // Rounded background.
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = ((x as i32 - 15).abs().max(0) - 9, (y as i32 - 15).abs().max(0) - 9);
            let corner = dx > 0 && dy > 0 && dx * dx + dy * dy > 49;
            let edge = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            if !corner && !edge {
                put(x, y, [24, 24, 36, 235]);
            }
        }
    }
    // Picture, doubled: 22 x 18, starting at (5, 1).
    for (gy, row) in glyph(icon).iter().enumerate() {
        for (gx, ch) in row.chars().enumerate() {
            if ch == '#' {
                for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    put(5 + gx * 2 + ox, 2 + gy * 2 + oy, [235, 235, 250, 255]);
                }
            }
        }
    }
    // Number, doubled: each digit 6 x 10, centred in the bottom 10 rows.
    let text = percent.min(100).to_string();
    let width = text.len() * 6 + (text.len() - 1) * 2;
    let mut x0 = (SIZE - width) / 2;
    let col = level_color(percent, charging);
    for ch in text.chars() {
        let d = ch.to_digit(10).unwrap_or(0) as usize;
        for (ry, bits) in DIGITS[d].iter().enumerate() {
            for rx in 0..3 {
                if bits & (0b100 >> rx) != 0 {
                    for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        put(x0 + rx * 2 + ox, 21 + ry * 2 + oy, [col[0], col[1], col[2], 255]);
                    }
                }
            }
        }
        x0 += 8;
    }
    px
}

fn tray_id(name: &str) -> String {
    let mut h: u32 = 2166136261;
    for b in name.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    format!("dev-{:08x}", h)
}

fn tooltip(b: &DeviceBattery) -> String {
    format!("{}: {}{}%{}", b.name, if b.approx { "about " } else { "" }, b.percent, if b.charging { " (charging)" } else { "" })
}

/// Puts the icons for `list` in the tray and removes the ones that are no longer wanted.
fn sync(app: &AppHandle, list: Vec<DeviceBattery>, shown: &mut HashSet<String>) {
    let list: Vec<DeviceBattery> = list.into_iter().filter(|b| !b.wired).take(MAX_ICONS).collect();
    let wanted: HashSet<String> = list.iter().map(|b| tray_id(&b.name)).collect();
    let gone: Vec<String> = shown.difference(&wanted).cloned().collect();
    let handle = app.clone();
    let items: Vec<(String, String, Vec<u8>)> = list.iter().map(|b| (tray_id(&b.name), tooltip(b), render(&b.icon, b.percent, b.charging))).collect();
    *shown = wanted;
    let _ = app.run_on_main_thread(move || {
        for id in gone {
            let _ = handle.remove_tray_by_id(&id);
        }
        for (id, tip, rgba) in items {
            let img = Image::new_owned(rgba, SIZE as u32, SIZE as u32);
            if let Some(t) = handle.tray_by_id(&id) {
                let _ = t.set_icon(Some(img));
                let _ = t.set_tooltip(Some(&tip));
            } else {
                let _ = TrayIconBuilder::with_id(id.as_str())
                    .icon(img)
                    .tooltip(&tip)
                    .on_tray_icon_event(|tray, e| {
                        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                            let app = tray.app_handle();
                            crate::background::show_window(app);
                            let _ = app.emit("launch-intent", serde_json::json!({ "page": "devices", "wait_pid": null, "care": false, "tray": false }));
                        }
                    })
                    .build(&handle);
            }
        }
    });
}

pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("device-tray".into())
        .spawn(move || {
            let mut shown: HashSet<String> = HashSet::new();
            let mut bluetooth: Vec<DeviceBattery> = Vec::new();
            let (mut last_native, mut last_bt): (Option<Instant>, Option<Instant>) = (None, None);
            let started = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(20));
                let Some(db) = app.try_state::<Db>() else { continue };
                if !db.get_settings().device_tray {
                    if !shown.is_empty() {
                        sync(&app, Vec::new(), &mut shown);
                    }
                    last_native = None;
                    continue;
                }
                if started.elapsed() < Duration::from_secs(40) || crate::background::is_gaming(&app) {
                    continue;
                }
                let native_due = last_native.is_none_or(|t| t.elapsed() >= Duration::from_secs(90));
                if !native_due {
                    continue;
                }
                last_native = Some(Instant::now());
                if last_bt.is_none_or(|t| t.elapsed() >= Duration::from_secs(300)) {
                    last_bt = Some(Instant::now());
                    bluetooth = devices::bluetooth_batteries();
                }
                let mut all = devices::native_batteries();
                for b in &bluetooth {
                    if !all.iter().any(|x| x.name == b.name) {
                        all.push(b.clone());
                    }
                }
                sync(&app, all, &mut shown);
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(px: &[u8], x: usize, y: usize) -> [u8; 4] {
        let i = (y * SIZE + x) * 4;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    }

    #[test]
    fn icons_are_square_rgba_and_not_blank() {
        for icon in ["headset", "mouse", "keyboard", "controller", "other"] {
            for p in [0u8, 7, 42, 100] {
                let px = render(icon, p, false);
                assert_eq!(px.len(), SIZE * SIZE * 4);
                assert!(px.chunks(4).filter(|c| c[3] == 255).count() > 60, "{} {}", icon, p);
                assert_eq!(at(&px, 0, 0)[3], 0, "corners stay see-through");
            }
        }
    }

    #[test]
    #[ignore]
    fn dump_preview() {
        let mut sheet = vec![60u8; 5 * SIZE * SIZE * 4 * 4];
        let w = 5 * SIZE;
        for (n, (icon, p)) in [("headset", 78u8), ("mouse", 24), ("keyboard", 100), ("controller", 9), ("other", 55)].iter().enumerate() {
            let px = render(icon, *p, false);
            for y in 0..SIZE { for x in 0..SIZE {
                let s = (y * SIZE + x) * 4; let d = (y * w + n * SIZE + x) * 4;
                let a = px[s + 3] as u32;
                for c in 0..3 { sheet[d + c] = ((px[s + c] as u32 * a + 60 * (255 - a)) / 255) as u8; }
                sheet[d + 3] = 255;
            } }
        }
        let mut ppm = format!("P6\n{} {}\n255\n", w, SIZE).into_bytes();
        for i in 0..w * SIZE { ppm.extend_from_slice(&sheet[i * 4..i * 4 + 3]); }
        std::fs::write("/tmp/icons.ppm", ppm).unwrap();
    }

    #[test]
    fn number_colour_tracks_the_level() {
        assert_eq!(level_color(10, false), [255, 90, 90]);
        assert_eq!(level_color(25, false), [255, 190, 70]);
        assert_eq!(level_color(80, false), [90, 230, 150]);
        assert_eq!(level_color(10, true), [90, 170, 255]);
    }

    #[test]
    fn ids_are_stable_and_distinct() {
        assert_eq!(tray_id("MX Master 3"), tray_id("MX Master 3"));
        assert_ne!(tray_id("MX Master 3"), tray_id("WH-1000XM4"));
    }
}
