//! Clutter: old installers and archives left in Downloads. Review only; the
//! user picks what goes, and it goes to the Recycle Bin so it can come back.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::security::{FileFlags, SecurityValidator};
use crate::storage::duplicates::RecycleResult;

const KINDS: &[&str] = &["exe", "msi", "msix", "msixbundle", "appx", "zip", "7z", "rar", "iso", "img", "cab"];
const MIN_SIZE: u64 = 5 * 1024 * 1024;
const MIN_AGE: Duration = Duration::from_secs(14 * 86_400);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClutterItem {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub kind: String,
    pub age_days: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClutterScan {
    pub folder: String,
    pub items: Vec<ClutterItem>,
    pub total_bytes: u64,
}

#[derive(Default)]
pub struct ClutterService {
    last: Mutex<HashMap<String, u64>>,
}

pub fn find_installers(dir: &Path) -> ClutterScan {
    let now = SystemTime::now();
    let mut items = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let Ok(meta) = fs::symlink_metadata(e.path()) else { continue };
            let flags = FileFlags::from_metadata(&meta);
            if !meta.is_file() || flags.is_link_like() || flags.cloud_placeholder || meta.len() < MIN_SIZE {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let Some(kind) = name.rsplit_once('.').map(|(_, x)| x.to_ascii_lowercase()) else { continue };
            if !KINDS.contains(&kind.as_str()) {
                continue;
            }
            let age = meta.modified().ok().and_then(|m| now.duration_since(m).ok()).unwrap_or_default();
            if age < MIN_AGE {
                continue;
            }
            items.push(ClutterItem { path: e.path().to_string_lossy().to_string(), name, size: meta.len(), kind, age_days: age.as_secs() / 86_400 });
        }
    }
    items.sort_by_key(|i| std::cmp::Reverse(i.size));
    let total_bytes = items.iter().map(|i| i.size).sum();
    ClutterScan { folder: dir.to_string_lossy().to_string(), items, total_bytes }
}

impl ClutterService {
    pub fn remember(&self, scan: &ClutterScan) {
        if let Ok(mut l) = self.last.lock() {
            *l = scan.items.iter().map(|i| (i.path.clone(), i.size)).collect();
        }
    }

    pub fn recycle(&self, paths: &[String]) -> RecycleResult {
        let known = self.last.lock().map(|l| l.clone()).unwrap_or_default();
        let mut r = RecycleResult::default();
        for p in paths {
            let Some(size) = known.get(p) else {
                r.refused.push(format!("{} was not part of the last scan", p));
                continue;
            };
            let unchanged = fs::symlink_metadata(p).map(|m| m.is_file() && m.len() == *size).unwrap_or(false);
            if !unchanged {
                r.refused.push(format!("{} changed or moved since the scan", p));
                continue;
            }
            if let crate::security::ValidationResult::Blocked(why) = SecurityValidator::validate_user_file(Path::new(p)) {
                r.refused.push(format!("{}: {}", p, why));
                continue;
            }
            match crate::platform::shell::recycle_file(p) {
                Ok(()) => {
                    r.recycled += 1;
                    r.freed_bytes += size;
                }
                Err(e) => r.refused.push(format!("{}: {}", p, e)),
            }
        }
        if let Ok(mut l) = self.last.lock() {
            l.retain(|k, _| Path::new(k).exists());
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(dir: &Path, name: &str, size: usize, days_old: u64) {
        let p = dir.join(name);
        fs::write(&p, vec![0u8; size]).unwrap();
        let t = SystemTime::now() - Duration::from_secs(days_old * 86_400);
        let f = fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(t).unwrap();
    }

    #[test]
    fn finds_only_old_big_installers() {
        let d = tempfile::tempdir().unwrap();
        let big = MIN_SIZE as usize + 1;
        make(d.path(), "old-setup.exe", big, 40);
        make(d.path(), "new-setup.exe", big, 1);
        make(d.path(), "small.msi", 10, 40);
        make(d.path(), "photo.jpg", big, 40);
        let s = find_installers(d.path());
        assert_eq!(s.items.len(), 1);
        assert_eq!(s.items[0].name, "old-setup.exe");
        assert!(s.items[0].age_days >= 39);
    }

    #[test]
    fn recycle_refuses_unknown_and_changed_files() {
        let d = tempfile::tempdir().unwrap();
        let big = MIN_SIZE as usize + 1;
        make(d.path(), "a.zip", big, 40);
        let svc = ClutterService::default();
        svc.remember(&find_installers(d.path()));
        let stranger = d.path().join("b.zip").to_string_lossy().to_string();
        let r = svc.recycle(&[stranger]);
        assert_eq!(r.recycled, 0);
        assert_eq!(r.refused.len(), 1);
        let a = d.path().join("a.zip");
        fs::write(&a, b"changed").unwrap();
        let r = svc.recycle(&[a.to_string_lossy().to_string()]);
        assert_eq!(r.recycled, 0);
        assert!(a.exists());
    }
}
