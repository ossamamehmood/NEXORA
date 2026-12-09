//! Duplicate finder: size grouping, then a 4 KB pre-hash, then a full SHA-256
//! (the same three-stage idea Czkawka popularised; this is NEXORA's own code).
//! Removing copies is optional, goes to the Recycle Bin (undoable), and always
//! keeps at least one copy of every group.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use walkdir::WalkDir;

use crate::security::{FileFlags, SecurityValidator};

/// Files smaller than this are ignored: tiny duplicates are noise, not space.
pub const MIN_DUPLICATE_SIZE: u64 = 16 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub file_size: u64,
    pub sha256_hash: String,
    pub file_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateScanResult {
    pub total_examined_files: usize,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub potential_reclaimable_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecycleResult {
    pub recycled: usize,
    pub freed_bytes: u64,
    pub refused: Vec<String>,
}

pub struct DuplicateFinder;

impl DuplicateFinder {
    pub fn find_duplicates(target_dir: &Path) -> Result<DuplicateScanResult, String> {
        if !target_dir.is_dir() {
            return Err("Target directory does not exist".into());
        }
        let mut size_map: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        let mut total_examined_files = 0;

        let walker = WalkDir::new(target_dir).max_depth(8).follow_links(false).into_iter().filter_entry(|e| {
            e.depth() == 0
                || fs::symlink_metadata(e.path())
                    .map(|m| {
                        let f = FileFlags::from_metadata(&m);
                        !(f.is_link_like() || f.cloud_placeholder)
                    })
                    .unwrap_or(false)
        });
        for entry in walker.filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            // Never read cloud-only files: hashing them would download them.
            let flags = FileFlags::from_metadata(&meta);
            if flags.is_link_like() || flags.cloud_placeholder {
                continue;
            }
            let size = meta.len();
            if size >= MIN_DUPLICATE_SIZE {
                total_examined_files += 1;
                size_map.entry(size).or_default().push(entry.into_path());
            }
        }

        let mut duplicate_groups = Vec::new();
        let mut potential_reclaimable_bytes = 0u64;
        for (size, paths) in size_map {
            if paths.len() < 2 {
                continue;
            }
            let mut prehash_map: HashMap<String, Vec<PathBuf>> = HashMap::new();
            for path in paths {
                if let Ok(h) = Self::compute_prehash(&path) {
                    prehash_map.entry(h).or_default().push(path);
                }
            }
            for (_, candidates) in prehash_map {
                if candidates.len() < 2 {
                    continue;
                }
                let mut full: HashMap<String, Vec<String>> = HashMap::new();
                for path in candidates {
                    if let Ok(h) = Self::compute_full_sha256(&path) {
                        full.entry(h).or_default().push(path.to_string_lossy().to_string());
                    }
                }
                for (hash, mut matching) in full {
                    if matching.len() > 1 {
                        matching.sort();
                        potential_reclaimable_bytes += size * (matching.len() as u64 - 1);
                        duplicate_groups.push(DuplicateGroup { file_size: size, sha256_hash: hash, file_paths: matching });
                    }
                }
            }
        }
        duplicate_groups.sort_by_key(|g| std::cmp::Reverse(g.file_size * (g.file_paths.len() as u64 - 1)));
        Ok(DuplicateScanResult { total_examined_files, duplicate_groups, potential_reclaimable_bytes })
    }

    fn compute_prehash(path: &Path) -> Result<String, std::io::Error> {
        let mut file = File::open(path)?;
        let mut buffer = [0u8; 4096];
        let n = file.read(&mut buffer)?;
        let mut hasher = Sha256::new();
        hasher.update(&buffer[..n]);
        Ok(format!("{:x}", hasher.finalize()))
    }

    pub(crate) fn compute_full_sha256(path: &Path) -> Result<String, std::io::Error> {
        let mut file = File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 256 * 1024];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }
}

/// Remembers the last duplicate scan so only its files can be acted on.
#[derive(Default)]
pub struct DuplicateService {
    last: Mutex<Vec<DuplicateGroup>>,
}

impl DuplicateService {
    pub fn remember(&self, result: &DuplicateScanResult) {
        if let Ok(mut l) = self.last.lock() {
            *l = result.duplicate_groups.clone();
        }
    }

    /// Checks a removal request: every path must come from the last scan, be
    /// unchanged in size, pass the user-file validator, and each group must
    /// keep at least one copy. Returns the approved paths with their sizes.
    pub fn plan(&self, paths: &[String]) -> (Vec<(String, u64)>, Vec<String>) {
        let groups = self.last.lock().map(|g| g.clone()).unwrap_or_default();
        let mut approved = Vec::new();
        let mut refused = Vec::new();
        for g in &groups {
            let wanted: Vec<&String> = g.file_paths.iter().filter(|p| paths.contains(p)).collect();
            if wanted.is_empty() {
                continue;
            }
            // A copy only counts as kept if it is still on disk, unchanged in size.
            // A copy only counts as kept if it is still there with exactly the same
            // content (checked again now, byte for byte via SHA-256), so removing the
            // others can never lose the last copy of anything.
            let same = |p: &String| {
                fs::symlink_metadata(p).map(|m| m.is_file() && m.len() == g.file_size).unwrap_or(false)
                    && DuplicateFinder::compute_full_sha256(Path::new(p)).map(|h| h == g.sha256_hash).unwrap_or(false)
            };
            let keep = g.file_paths.iter().filter(|p| !wanted.contains(p)).find(|p| same(p)).map(|_| 1).unwrap_or(0);
            let mut allowed = wanted.len();
            if keep == 0 {
                allowed -= 1; // always keep one copy
                refused.push(format!("Kept {} so one copy of this file remains", wanted[wanted.len() - 1]));
            }
            for p in wanted.into_iter().take(allowed) {
                let path = Path::new(p);
                let ok_meta = fs::symlink_metadata(path)
                    .map(|m| m.is_file() && m.len() == g.file_size && FileFlags::from_metadata(&m).cleanable())
                    .unwrap_or(false);
                if !ok_meta || !same(p) {
                    refused.push(format!("{} changed or moved since the scan", p));
                } else if let crate::security::ValidationResult::Blocked(r) = SecurityValidator::validate_user_file(path) {
                    refused.push(format!("{}: {}", p, r));
                } else if crate::platform::exact::link_in_chain(path, None) {
                    // A folder on the way was swapped for a junction or link after the scan.
                    refused.push(format!("{}: a folder on the way became a link since the scan", p));
                } else {
                    approved.push((p.clone(), g.file_size));
                }
            }
        }
        for p in paths {
            if !groups.iter().any(|g| g.file_paths.contains(p)) {
                refused.push(format!("{} was not part of the last duplicate scan", p));
            }
        }
        (approved, refused)
    }

    pub fn recycle(&self, paths: &[String]) -> RecycleResult {
        let (approved, mut refused) = self.plan(paths);
        let mut result = RecycleResult::default();
        for (p, size) in approved {
            match crate::platform::shell::recycle_file(&p) {
                Ok(()) => {
                    result.recycled += 1;
                    result.freed_bytes += size;
                }
                Err(e) => refused.push(format!("{}: {}", p, e)),
            }
        }
        result.refused = refused;
        if let Ok(mut l) = self.last.lock() {
            for g in l.iter_mut() {
                g.file_paths.retain(|p| Path::new(p).exists());
            }
            l.retain(|g| g.file_paths.len() > 1);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(seed: u8) -> Vec<u8> {
        vec![seed; (MIN_DUPLICATE_SIZE as usize) + 10]
    }

    #[test]
    fn never_removes_the_last_copy_or_a_changed_file() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.bin");
        let b = d.path().join("b.bin");
        fs::write(&a, big(7)).unwrap();
        fs::write(&b, big(7)).unwrap();
        let svc = DuplicateService::default();
        svc.remember(&DuplicateFinder::find_duplicates(d.path()).unwrap());
        let (a, b) = (a.to_string_lossy().to_string(), b.to_string_lossy().to_string());
        // Asking to remove both keeps one.
        let (ok, refused) = svc.plan(&[a.clone(), b.clone()]);
        assert_eq!(ok.len(), 1);
        assert!(!refused.is_empty());
        // If the kept copy was edited (same size, new content), the other one stays too.
        let mut changed = big(7);
        changed[5] = 9;
        fs::write(&b, changed).unwrap();
        let (ok, _) = svc.plan(std::slice::from_ref(&a));
        assert!(ok.is_empty(), "the only original left must not be removed");
    }

    #[test]
    fn finds_exact_duplicates_only() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.bin"), big(1)).unwrap();
        fs::write(d.path().join("b.bin"), big(1)).unwrap();
        fs::create_dir(d.path().join("sub")).unwrap();
        fs::write(d.path().join("sub/c.bin"), big(1)).unwrap();
        fs::write(d.path().join("d.bin"), big(2)).unwrap();
        fs::write(d.path().join("tiny1"), b"same").unwrap();
        fs::write(d.path().join("tiny2"), b"same").unwrap();
        let r = DuplicateFinder::find_duplicates(d.path()).unwrap();
        assert_eq!(r.duplicate_groups.len(), 1);
        assert_eq!(r.duplicate_groups[0].file_paths.len(), 3);
        assert_eq!(r.potential_reclaimable_bytes, 2 * (MIN_DUPLICATE_SIZE + 10));
    }

    #[test]
    fn plan_always_keeps_one_copy_and_refuses_strangers() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.bin");
        let b = d.path().join("b.bin");
        let other = d.path().join("other.bin");
        fs::write(&a, big(7)).unwrap();
        fs::write(&b, big(7)).unwrap();
        fs::write(&other, big(9)).unwrap();
        let svc = DuplicateService::default();
        svc.remember(&DuplicateFinder::find_duplicates(d.path()).unwrap());
        let all = vec![a.to_string_lossy().to_string(), b.to_string_lossy().to_string(), other.to_string_lossy().to_string()];
        let (ok, refused) = svc.plan(&all);
        assert_eq!(ok.len(), 1, "one of two copies may go");
        assert!(refused.iter().any(|r| r.contains("one copy")));
        assert!(refused.iter().any(|r| r.contains("not part of the last duplicate scan")));
    }

    #[test]
    fn plan_refuses_changed_files() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.bin");
        let b = d.path().join("b.bin");
        fs::write(&a, big(3)).unwrap();
        fs::write(&b, big(3)).unwrap();
        let svc = DuplicateService::default();
        svc.remember(&DuplicateFinder::find_duplicates(d.path()).unwrap());
        fs::write(&a, b"now different").unwrap();
        let (ok, _) = svc.plan(&[a.to_string_lossy().to_string()]);
        assert!(ok.is_empty());
    }

    #[test]
    fn plan_keeps_one_when_the_other_copy_vanished() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.bin");
        let b = d.path().join("b.bin");
        let c = d.path().join("c.bin");
        for p in [&a, &b, &c] {
            fs::write(p, big(7)).unwrap();
        }
        let r = DuplicateFinder::find_duplicates(d.path()).unwrap();
        let svc = DuplicateService::default();
        svc.remember(&r);
        // The copy the user meant to keep is deleted outside NEXORA.
        fs::remove_file(&c).unwrap();
        let want = vec![a.to_string_lossy().to_string(), b.to_string_lossy().to_string()];
        let (approved, _) = svc.plan(&want);
        assert_eq!(approved.len(), 1, "one of the two remaining copies must be kept");
    }
}
