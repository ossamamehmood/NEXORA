//! Broken shortcuts: `.lnk` files on your Desktop and in your Start menu whose
//! program or file no longer exists (usually left behind by an uninstall).
//!
//! Only shortcuts that point at a local path on a drive that is present are
//! judged. Shortcuts to network shares, removable drives, Store apps, MSI
//! "advertised" entries or special folders are never called broken. Removal
//! sends the shortcut to the Recycle Bin, and only after checking again that its
//! target is still missing.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use walkdir::WalkDir;

use super::RecycleResult;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BrokenShortcut {
    pub path: String,
    pub name: String,
    pub target: String,
    /// "Desktop" or "Start menu".
    pub place: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShortcutScan {
    pub items: Vec<BrokenShortcut>,
    pub checked: usize,
}

/// Most `.lnk` files read in one scan, and the largest one read.
const MAX_SHORTCUTS: usize = 5_000;
const MAX_LNK_BYTES: u64 = 64 * 1024;

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn c_str(b: &[u8], i: usize) -> Option<String> {
    let rest = b.get(i..)?;
    let end = rest.iter().position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&rest[..end]).to_string())
}
fn c_wstr(b: &[u8], i: usize) -> Option<String> {
    let rest = b.get(i..)?;
    let words: Vec<u16> = (0..rest.len() / 2).map(|k| u16::from_le_bytes([rest[2 * k], rest[2 * k + 1]])).take_while(|&w| w != 0).collect();
    Some(String::from_utf16_lossy(&words))
}

/// The local target path of a Shell Link (MS-SHLLINK), if it has one we can judge.
pub fn lnk_target(b: &[u8]) -> Option<String> {
    // Header: size 0x4C and the fixed link CLSID's first bytes.
    if u32_at(b, 0)? != 0x4C || b.get(4..8)? != [0x01, 0x14, 0x02, 0x00] {
        return None;
    }
    let flags = u32_at(b, 0x14)?;
    const HAS_ID_LIST: u32 = 0x1;
    const HAS_LINK_INFO: u32 = 0x2;
    const HAS_DARWIN_ID: u32 = 0x1000; // MSI advertised shortcut: Windows Installer repairs these
    if flags & HAS_DARWIN_ID != 0 || flags & HAS_LINK_INFO == 0 {
        return None;
    }
    let mut pos = 0x4C;
    if flags & HAS_ID_LIST != 0 {
        pos += 2 + u16_at(b, pos)? as usize;
    }
    let info = pos;
    let header_size = u32_at(b, info + 4)? as usize;
    let info_flags = u32_at(b, info + 8)?;
    if info_flags & 0x1 == 0 {
        return None; // no local path (network share)
    }
    let suffix_off = u32_at(b, info + 24)? as usize;
    let (base, suffix) = if header_size >= 0x24 {
        let base_w = u32_at(b, info + 28)? as usize;
        let suffix_w = u32_at(b, info + 32)? as usize;
        (c_wstr(b, info + base_w)?, if suffix_w > 0 { c_wstr(b, info + suffix_w).unwrap_or_default() } else { String::new() })
    } else {
        let base_off = u32_at(b, info + 16)? as usize;
        (c_str(b, info + base_off)?, c_str(b, info + suffix_off).unwrap_or_default())
    };
    let target = if suffix.is_empty() { base } else { format!("{}\\{}", base.trim_end_matches('\\'), suffix) };
    // Only plain "X:\..." paths are judged.
    let t = target.as_bytes();
    (t.len() > 3 && t[0].is_ascii_alphabetic() && t[1] == b':' && t[2] == b'\\' && !target.contains('%')).then_some(target)
}

/// The target is on a drive that's here but the file or folder itself is gone.
fn target_missing(target: &str) -> bool {
    let root = format!("{}\\", &target[..2]);
    Path::new(&root).is_dir() && std::fs::symlink_metadata(target).is_err()
}

fn places() -> Vec<(PathBuf, &'static str)> {
    let mut v = Vec::new();
    if let Some(d) = dirs::desktop_dir() {
        v.push((d, "Desktop"));
    }
    if let Some(r) = dirs::config_dir() {
        v.push((r.join("Microsoft").join("Windows").join("Start Menu").join("Programs"), "Start menu"));
    }
    v
}

pub fn find() -> ShortcutScan {
    let mut out = ShortcutScan::default();
    for (root, place) in places() {
        if !root.is_dir() {
            continue;
        }
        let walker = WalkDir::new(&root).max_depth(4).follow_links(false).into_iter().filter_entry(|e| !e.path_is_symlink());
        for e in walker.filter_map(|e| e.ok()) {
            if out.checked >= MAX_SHORTCUTS {
                break;
            }
            let p = e.path();
            let is_lnk = p.extension().map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false);
            if !is_lnk || !e.file_type().is_file() || e.metadata().map(|m| m.len() > MAX_LNK_BYTES).unwrap_or(true) {
                continue;
            }
            out.checked += 1;
            let Ok(bytes) = std::fs::read(p) else { continue };
            let Some(target) = lnk_target(&bytes) else { continue };
            if target_missing(&target) {
                out.items.push(BrokenShortcut {
                    path: p.to_string_lossy().to_string(),
                    name: p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                    target,
                    place: place.to_string(),
                });
            }
        }
    }
    out.items.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Remembers the last scan so only shortcuts it found can be removed.
#[derive(Default)]
pub struct ShortcutService {
    last: Mutex<HashMap<String, String>>,
}

impl ShortcutService {
    pub fn remember(&self, scan: &ShortcutScan) {
        if let Ok(mut m) = self.last.lock() {
            *m = scan.items.iter().map(|i| (i.path.clone(), i.target.clone())).collect();
        }
    }

    /// Recycles chosen shortcuts from the last scan whose target is still missing.
    pub fn recycle(&self, paths: &[String]) -> RecycleResult {
        let known = self.last.lock().map(|m| m.clone()).unwrap_or_default();
        let roots: Vec<PathBuf> = places().into_iter().filter_map(|(r, _)| r.canonicalize().ok()).collect();
        let mut r = RecycleResult::default();
        for p in paths.iter().take(1_000) {
            let Some(target) = known.get(p) else {
                r.refused.push(format!("{} was not part of the last scan", p));
                continue;
            };
            let path = Path::new(p);
            let still_lnk = std::fs::symlink_metadata(path).map(|m| m.is_file() && !crate::security::FileFlags::from_metadata(&m).is_link_like()).unwrap_or(false);
            let inside = path.parent().and_then(|d| d.canonicalize().ok()).map(|d| roots.iter().any(|root| d.starts_with(root))).unwrap_or(false);
            let same_target = std::fs::read(path).ok().and_then(|b| lnk_target(&b)).as_deref() == Some(target.as_str());
            if !still_lnk || !inside || crate::platform::exact::link_in_chain(path, None) {
                r.refused.push(format!("{} moved or changed since the scan", p));
                continue;
            }
            if !same_target || !target_missing(target) {
                r.refused.push(format!("{} works again, so it was kept", p));
                continue;
            }
            match crate::platform::shell::recycle_file(p) {
                Ok(()) => r.recycled += 1,
                Err(e) => r.refused.push(format!("{}: {}", p, e)),
            }
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal shell link with LinkInfo pointing at `path` (ANSI local base path).
    fn lnk(path: &str, flags_extra: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x4C];
        b[0..4].copy_from_slice(&0x4Cu32.to_le_bytes());
        b[4..8].copy_from_slice(&[0x01, 0x14, 0x02, 0x00]);
        b[0x14..0x18].copy_from_slice(&(0x2 | flags_extra).to_le_bytes());
        let base = path.as_bytes();
        let header = 0x1Cu32;
        let base_off = header;
        let suffix_off = base_off + base.len() as u32 + 1;
        let size = suffix_off + 1;
        let mut info = Vec::new();
        for v in [size, header, 1u32, 0, base_off, 0, suffix_off] {
            info.extend_from_slice(&v.to_le_bytes());
        }
        info.extend_from_slice(base);
        info.push(0);
        info.push(0);
        b.extend(info);
        b
    }

    #[test]
    fn reads_local_targets_and_ignores_the_rest() {
        assert_eq!(lnk_target(&lnk("C:\\Program Files\\Old\\old.exe", 0)).as_deref(), Some("C:\\Program Files\\Old\\old.exe"));
        assert_eq!(lnk_target(&lnk("C:\\x.exe", 0x1000)), None, "MSI advertised shortcuts are never judged");
        assert_eq!(lnk_target(&lnk("%windir%\\x.exe", 0)), None);
        assert_eq!(lnk_target(b"not a shortcut"), None);
        assert_eq!(lnk_target(&lnk("C:\\x.exe", 0)[..0x50]), None, "truncated files are ignored");
    }
}
