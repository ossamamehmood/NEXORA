//! Scan and clean engine.
//!
//! Safety model:
//! * A scan produces a [`ScanSession`] that records every candidate file with
//!   its size, modified time and the rule root it was found under.
//! * Cleaning accepts only paths from the most recent session. Each file is
//!   re-checked right before removal: still a regular file, not a link or
//!   cloud placeholder, unchanged since the scan, still inside its rule root
//!   (after resolving the real parent folder) and still passing the validator.
//! * By default files are moved to a restorable quarantine, not deleted.

pub mod rules;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

pub use rules::{CleanerRule, RiskLevel};

use crate::fsutil::modified_ms;
use crate::security::{FileFlags, SecurityValidator};

const MAX_DEPTH: usize = 10;
const MAX_FILES_PER_RULE: usize = 200_000;
const MAX_FILES_LISTED_PER_RULE: usize = 2_000;
const SESSION_TTL: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateFile {
    pub path: String,
    pub size: u64,
    pub rule_id: String,
    pub risk_level: RiskLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanCategoryResult {
    pub rule_id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub after_effect: String,
    pub risk_level: RiskLevel,
    pub requires_admin: bool,
    pub enabled_by_default: bool,
    pub file_count: usize,
    pub total_size: u64,
    /// Up to 2,000 largest files for preview. `file_count` is the true total.
    pub files: Vec<CandidateFile>,
    pub skipped_protected: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub scan_id: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub categories: Vec<ScanCategoryResult>,
    pub scan_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantinedItemInfo {
    pub id: String,
    pub original_path: String,
    pub quarantined_path: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CleanResult {
    pub cleaned_files: usize,
    pub cleaned_bytes: u64,
    /// Files in use or protected by Windows permissions.
    pub skipped_files: usize,
    /// Files that changed since the scan and were left alone.
    pub changed_since_scan: usize,
    pub errors: Vec<String>,
    pub quarantine_id: Option<String>,
    pub quarantined_items: Vec<QuarantinedItemInfo>,
}

#[derive(Debug, Clone)]
struct Fingerprint {
    size: u64,
    modified_ms: u64,
    rule_id: String,
    root: PathBuf,
}

#[derive(Debug)]
pub struct ScanSession {
    pub id: String,
    created: Instant,
    files: HashMap<String, Fingerprint>,
}

/// Holds the latest scan session. Managed as application state.
#[derive(Default)]
pub struct CleanerService {
    session: Mutex<Option<ScanSession>>,
}

pub struct CleanerEngine;

fn is_excluded(path: &Path, exclusions: &[String]) -> bool {
    if exclusions.is_empty() {
        return false;
    }
    let s = path.to_string_lossy().replace('/', "\\").to_lowercase();
    exclusions.iter().any(|e| {
        let e = e.replace('/', "\\").trim_end_matches('\\').to_lowercase();
        !e.is_empty() && (s == e || s.starts_with(&format!("{}\\", e)))
    })
}

impl CleanerEngine {
    /// Scans the given built-in rules. Only reads metadata; never modifies anything.
    pub fn scan(rules: &[CleanerRule], exclusions: &[String]) -> (ScanSummary, ScanSession) {
        let start = Instant::now();
        let now = SystemTime::now();
        let mut categories = Vec::new();
        let mut session_files = HashMap::new();
        let mut total_files = 0usize;
        let mut total_bytes = 0u64;

        for rule in rules {
            let mut all: Vec<CandidateFile> = Vec::new();
            let mut size_sum = 0u64;
            let mut skipped_protected = 0usize;

            for root in &rule.target_paths {
                let root_meta = match fs::symlink_metadata(root) {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                // Never scan a root that is itself a link or junction.
                if !root_meta.is_dir() || FileFlags::from_metadata(&root_meta).is_link_like() {
                    continue;
                }
                if !SecurityValidator::validate_target_path(&root.join("probe.tmp")).is_safe() {
                    continue;
                }

                let walker = WalkDir::new(root)
                    .max_depth(MAX_DEPTH)
                    .follow_links(false)
                    .into_iter()
                    .filter_entry(|e| {
                        // Do not descend into junctions, symlinked folders or cloud placeholders.
                        e.depth() == 0
                            || fs::symlink_metadata(e.path())
                                .map(|m| {
                                    let f = FileFlags::from_metadata(&m);
                                    !(f.is_link_like() || f.cloud_placeholder)
                                })
                                .unwrap_or(false)
                    });

                for entry in walker.filter_map(|e| e.ok()) {
                    if all.len() >= MAX_FILES_PER_RULE {
                        break;
                    }
                    let p = entry.path();
                    let meta = match fs::symlink_metadata(p) {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    if !meta.is_file() {
                        continue;
                    }
                    let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    if !rule.matches_file_name(&name) {
                        continue;
                    }
                    if !FileFlags::from_metadata(&meta).cleanable()
                        || is_excluded(p, exclusions)
                        || !SecurityValidator::validate_target_path(p).is_safe()
                    {
                        skipped_protected += 1;
                        continue;
                    }
                    if rule.min_age_hours > 0 {
                        let young = meta
                            .modified()
                            .ok()
                            .and_then(|m| now.duration_since(m).ok())
                            .map(|age| age < Duration::from_secs(rule.min_age_hours * 3600))
                            .unwrap_or(true);
                        if young {
                            continue;
                        }
                    }
                    let size = meta.len();
                    let key = p.to_string_lossy().to_string();
                    size_sum += size;
                    session_files.insert(
                        key.clone(),
                        Fingerprint { size, modified_ms: modified_ms(&meta), rule_id: rule.id.clone(), root: root.clone() },
                    );
                    all.push(CandidateFile { path: key, size, rule_id: rule.id.clone(), risk_level: rule.risk_level.clone() });
                }
            }

            let file_count = all.len();
            all.sort_by_key(|f| std::cmp::Reverse(f.size));
            all.truncate(MAX_FILES_LISTED_PER_RULE);
            total_files += file_count;
            total_bytes += size_sum;
            categories.push(ScanCategoryResult {
                rule_id: rule.id.clone(),
                name: rule.name.clone(),
                category: rule.category.clone(),
                description: rule.description.clone(),
                after_effect: rule.after_effect.clone(),
                risk_level: rule.risk_level.clone(),
                requires_admin: rule.requires_admin,
                enabled_by_default: rule.enabled_by_default,
                file_count,
                total_size: size_sum,
                files: all,
                skipped_protected,
            });
        }

        let id = uuid::Uuid::new_v4().to_string();
        let summary = ScanSummary {
            scan_id: id.clone(),
            total_files,
            total_bytes,
            categories,
            scan_duration_ms: start.elapsed().as_millis() as u64,
        };
        (summary, ScanSession { id, created: Instant::now(), files: session_files })
    }

    /// Cleans files that belong to the given session. `rule_ids` selects whole
    /// categories; `file_paths` selects individual files. Unknown paths are refused.
    pub fn clean(session: &ScanSession, rule_ids: &[String], file_paths: &[String], quarantine_root: Option<&Path>) -> CleanResult {
        let mut result = CleanResult::default();

        let mut selected: Vec<(&String, &Fingerprint)> = Vec::new();
        for (path, fp) in &session.files {
            if rule_ids.iter().any(|r| r == &fp.rule_id) {
                selected.push((path, fp));
            }
        }
        for path in file_paths {
            match session.files.get_key_value(path) {
                Some(kv) => {
                    if !rule_ids.iter().any(|r| r == &kv.1.rule_id) {
                        selected.push(kv);
                    }
                }
                None => result.errors.push(format!("Refused (not part of this scan): {}", path)),
            }
        }

        let batch_dir = quarantine_root.map(|q| {
            let id = uuid::Uuid::new_v4().to_string();
            result.quarantine_id = Some(id.clone());
            q.join(id)
        });
        if let Some(dir) = &batch_dir {
            if let Err(e) = fs::create_dir_all(dir) {
                result.errors.push(format!("Could not create quarantine folder: {}", e));
                return result;
            }
        }

        let mut canonical_roots: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();

        for (path_str, fp) in selected {
            let p = Path::new(path_str);
            match Self::verify_before_removal(p, fp, &mut canonical_roots) {
                Verify::Ok => {}
                Verify::Gone => continue,
                Verify::Changed => {
                    result.changed_since_scan += 1;
                    continue;
                }
                Verify::Blocked(reason) => {
                    result.errors.push(format!("Blocked {}: {}", path_str, reason));
                    continue;
                }
            }

            if let Some(dir) = &batch_dir {
                let item_id = uuid::Uuid::new_v4().to_string();
                let dest = dir.join(format!("{}.bin", item_id));
                let moved = move_file(p, &dest);
                if moved {
                    result.cleaned_files += 1;
                    result.cleaned_bytes += fp.size;
                    result.quarantined_items.push(QuarantinedItemInfo {
                        id: item_id,
                        original_path: path_str.clone(),
                        quarantined_path: dest.to_string_lossy().to_string(),
                        file_size: fp.size,
                    });
                } else {
                    result.skipped_files += 1;
                }
            } else {
                match fs::remove_file(p) {
                    Ok(_) => {
                        result.cleaned_files += 1;
                        result.cleaned_bytes += fp.size;
                    }
                    Err(_) => result.skipped_files += 1,
                }
            }
        }

        if let Some(dir) = &batch_dir {
            // Manifest next to the files so a restore is possible even if the app store is lost.
            if let Ok(json) = serde_json::to_vec_pretty(&result.quarantined_items) {
                let _ = crate::fsutil::atomic_write(&dir.join("manifest.json"), &json);
            }
            if result.quarantined_items.is_empty() {
                let _ = fs::remove_dir_all(dir);
                result.quarantine_id = None;
            }
        }
        result
    }

    fn verify_before_removal(p: &Path, fp: &Fingerprint, roots: &mut HashMap<PathBuf, Option<PathBuf>>) -> Verify {
        let meta = match fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(_) => return Verify::Gone,
        };
        if !meta.is_file() || !FileFlags::from_metadata(&meta).cleanable() {
            return Verify::Blocked("no longer a regular file".into());
        }
        if meta.len() != fp.size || modified_ms(&meta) != fp.modified_ms {
            return Verify::Changed;
        }
        if let crate::security::ValidationResult::Blocked(r) = SecurityValidator::validate_target_path(p) {
            return Verify::Blocked(r);
        }
        // Resolve the real parent folder: if any folder on the way was swapped for
        // a junction or symlink since the scan, it will resolve outside the root.
        let root_real = roots.entry(fp.root.clone()).or_insert_with(|| fp.root.canonicalize().ok()).clone();
        let parent_real = p.parent().and_then(|d| d.canonicalize().ok());
        match (root_real, parent_real) {
            (Some(r), Some(d)) if d.starts_with(&r) => Verify::Ok,
            _ => Verify::Blocked("resolves outside the cleaning location".into()),
        }
    }
}

/// Moves a file, falling back to copy + delete across volumes. If the original
/// cannot be removed (in use), the copy is discarded so nothing is duplicated.
pub(crate) fn move_file(src: &Path, dest: &Path) -> bool {
    if fs::rename(src, dest).is_ok() {
        return true;
    }
    if fs::copy(src, dest).is_err() {
        return false;
    }
    if fs::remove_file(src).is_ok() {
        true
    } else {
        let _ = fs::remove_file(dest);
        false
    }
}

enum Verify {
    Ok,
    Gone,
    Changed,
    Blocked(String),
}

impl CleanerService {
    pub fn store(&self, session: ScanSession) {
        if let Ok(mut s) = self.session.lock() {
            *s = Some(session);
        }
    }

    /// Runs `f` with the session if `scan_id` is the latest and not expired.
    pub fn with_session<T>(&self, scan_id: &str, f: impl FnOnce(&ScanSession) -> T) -> Result<T, String> {
        let guard = self.session.lock().map_err(|_| "Cleaner state is unavailable".to_string())?;
        match guard.as_ref() {
            Some(s) if s.id == scan_id && s.created.elapsed() < SESSION_TTL => Ok(f(s)),
            Some(s) if s.id == scan_id => Err("This scan is more than 30 minutes old. Please scan again.".into()),
            _ => Err("This scan is no longer current. Please scan again.".into()),
        }
    }

    pub fn clear(&self) {
        if let Ok(mut s) = self.session.lock() {
            *s = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn test_rule(root: &Path, ext: &[&str]) -> CleanerRule {
        CleanerRule {
            id: "test_rule".into(),
            name: "Test".into(),
            description: String::new(),
            category: "Test".into(),
            risk_level: RiskLevel::Low,
            target_paths: vec![root.to_path_buf()],
            extensions: ext.iter().map(|s| s.to_string()).collect(),
            name_prefixes: vec![],
            min_age_hours: 0,
            enabled_by_default: true,
            requires_admin: false,
            after_effect: String::new(),
        }
    }

    fn write(p: &Path, data: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let mut f = fs::File::create(p).unwrap();
        f.write_all(data).unwrap();
    }

    #[test]
    fn scan_then_quarantine_then_files_are_recoverable() {
        let root = tempfile::tempdir().unwrap();
        let q = tempfile::tempdir().unwrap();
        write(&root.path().join("a.tmp"), b"aaaa");
        write(&root.path().join("sub/b.tmp"), b"bb");
        write(&root.path().join("keep.txt"), b"keep");

        let rule = test_rule(root.path(), &["tmp"]);
        let (summary, session) = CleanerEngine::scan(&[rule], &[]);
        assert_eq!(summary.total_files, 2);
        assert_eq!(summary.total_bytes, 6);

        let res = CleanerEngine::clean(&session, &["test_rule".into()], &[], Some(q.path()));
        assert_eq!(res.cleaned_files, 2);
        assert_eq!(res.cleaned_bytes, 6);
        assert!(root.path().join("keep.txt").exists());
        assert!(!root.path().join("a.tmp").exists());
        for item in &res.quarantined_items {
            assert!(Path::new(&item.quarantined_path).exists());
        }
        assert!(q.path().join(res.quarantine_id.unwrap()).join("manifest.json").exists());
    }

    #[test]
    fn refuses_paths_not_in_the_scan() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(&root.path().join("a.tmp"), b"a");
        let victim = outside.path().join("important.tmp");
        write(&victim, b"precious");

        let (_, session) = CleanerEngine::scan(&[test_rule(root.path(), &["tmp"])], &[]);
        let res = CleanerEngine::clean(&session, &[], &[victim.to_string_lossy().to_string()], None);
        assert_eq!(res.cleaned_files, 0);
        assert!(victim.exists());
        assert!(res.errors[0].contains("not part of this scan"));
    }

    #[test]
    fn skips_files_changed_after_scan() {
        let root = tempfile::tempdir().unwrap();
        let f = root.path().join("a.tmp");
        write(&f, b"a");
        let (_, session) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        write(&f, b"now much bigger content");
        let res = CleanerEngine::clean(&session, &["test_rule".into()], &[], None);
        assert_eq!(res.cleaned_files, 0);
        assert_eq!(res.changed_since_scan, 1);
        assert!(f.exists());
    }

    #[test]
    fn honours_exclusions() {
        let root = tempfile::tempdir().unwrap();
        write(&root.path().join("keepme/a.tmp"), b"a");
        write(&root.path().join("b.tmp"), b"b");
        let excl = vec![root.path().join("keepme").to_string_lossy().to_string()];
        let (summary, _) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &excl);
        assert_eq!(summary.total_files, 1);
    }

    #[cfg(unix)]
    #[test]
    fn never_follows_symlinked_folders_out_of_the_root() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(&outside.path().join("secret.tmp"), b"secret");
        std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.tmp"), root.path().join("file_link.tmp")).unwrap();
        let (summary, _) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        assert_eq!(summary.total_files, 0);
        assert!(outside.path().join("secret.tmp").exists());
    }

    #[cfg(unix)]
    #[test]
    fn folder_swapped_for_symlink_after_scan_is_blocked() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(&root.path().join("sub/x.tmp"), b"x");
        write(&outside.path().join("x.tmp"), b"x");
        let (_, session) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        // Attacker swaps the folder for a link to another location with an identical file.
        fs::remove_dir_all(root.path().join("sub")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("sub")).unwrap();
        // Make modified time match is unlikely; either way it must not delete outside.
        let _ = CleanerEngine::clean(&session, &["test_rule".into()], &[], None);
        assert!(outside.path().join("x.tmp").exists());
    }

    #[test]
    fn service_rejects_stale_scan_ids() {
        let svc = CleanerService::default();
        let root = tempfile::tempdir().unwrap();
        let (s1, sess1) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        svc.store(sess1);
        let (_, sess2) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        svc.store(sess2);
        assert!(svc.with_session(&s1.scan_id, |_| ()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_junctions_are_never_followed() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(&outside.path().join("secret.tmp"), b"secret");
        let link = root.path().join("junction");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(outside.path())
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J failed");
        write(&root.path().join("real.tmp"), b"junk");
        let (summary, session) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        assert_eq!(summary.total_files, 1, "only the real file may be found");
        let _ = CleanerEngine::clean(&session, &["test_rule".into()], &[], None);
        assert!(outside.path().join("secret.tmp").exists());
        assert!(link.exists(), "the junction itself is left alone");
    }

    #[cfg(windows)]
    #[test]
    fn windows_real_system_paths_are_blocked() {
        let root = std::env::var("SystemRoot").unwrap();
        for p in [format!("{}\\System32\\kernel32.dll", root), format!("{}\\explorer.exe", root)] {
            assert!(!SecurityValidator::validate_target_path(Path::new(&p)).is_safe(), "{p}");
        }
        let pf = std::env::var("ProgramFiles").unwrap();
        assert!(!SecurityValidator::validate_target_path(Path::new(&format!("{}\\x\\a.tmp", pf))).is_safe());
        if let Some(docs) = dirs::document_dir() {
            assert!(!SecurityValidator::validate_target_path(&docs.join("a.tmp")).is_safe());
        }
        let temp = std::env::temp_dir().join("nexora_probe.tmp");
        assert!(SecurityValidator::validate_target_path(&temp).is_safe(), "user temp must stay cleanable: {:?}", temp);
    }

    #[cfg(windows)]
    #[test]
    fn windows_readonly_and_locked_files_are_skipped_not_forced() {
        let root = tempfile::tempdir().unwrap();
        let locked = root.path().join("locked.tmp");
        write(&locked, b"in use");
        let _handle = {
            use std::os::windows::fs::OpenOptionsExt;
            fs::OpenOptions::new().read(true).share_mode(0).open(&locked).unwrap()
        };
        let (_, session) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        let res = CleanerEngine::clean(&session, &["test_rule".into()], &[], None);
        assert_eq!(res.cleaned_files, 0);
        assert!(locked.exists());
    }
}
