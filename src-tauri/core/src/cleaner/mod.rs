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
pub mod winapp2;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

pub use rules::{CleanerRule, ExcludeSpec, RiskLevel, TargetSpec};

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
    pub source: String,
    pub warning: Option<String>,
    /// The app that owns this cache is open right now, so files it's using will be skipped.
    #[serde(default)]
    pub app_open: bool,
}

/// Sent after each rule during a scan.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScanProgress {
    pub rules_done: usize,
    pub rules_total: usize,
    pub files_found: usize,
    pub bytes_found: u64,
    /// The rule that just finished.
    pub current: String,
    pub elapsed_ms: u64,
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
    /// True when the user pressed Stop; work done before that point stands.
    pub cancelled: bool,
}

/// Progress for one category during a clean.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanProgress {
    pub rule_id: String,
    pub files_done: usize,
    pub bytes_done: u64,
    pub total_files: usize,
    pub total_bytes: u64,
    pub finished: bool,
}

/// One rule's scan result plus every file it claimed.
type RuleScan = (ScanCategoryResult, Vec<(String, Fingerprint)>);

#[derive(Debug, Clone)]
struct Fingerprint {
    size: u64,
    modified_ms: u64,
    rule_id: String,
    root: PathBuf,
    /// The rule folder as resolved at scan time. If it resolves anywhere else at
    /// clean time (for example it was swapped for a junction), nothing in it is touched.
    root_real: Option<PathBuf>,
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
    /// Set by the Stop button; cleared at the start of every clean.
    pub cancel: AtomicBool,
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
        Self::scan_with_progress(rules, exclusions, &mut |_| {})
    }

    /// Like [`scan`], reporting after each rule so the UI can show progress and
    /// a time estimate.
    pub fn scan_with_progress(rules: &[CleanerRule], exclusions: &[String], progress: &mut dyn FnMut(&ScanProgress)) -> (ScanSummary, ScanSession) {
        let start = Instant::now();
        let now = SystemTime::now();
        let mut categories = Vec::new();
        let mut session_files = HashMap::new();
        let mut total_files = 0usize;
        let mut total_bytes = 0u64;

        // Rules are scanned side by side on a few threads (never more than 3, and
        // never more than half the processor), each in Windows' background mode.
        let workers = std::thread::available_parallelism().map(|n| (n.get() / 2).clamp(1, 3)).unwrap_or(1).min(rules.len().max(1));
        let mut results: Vec<Option<RuleScan>> = (0..rules.len()).map(|_| None).collect();
        {
            let next = std::sync::atomic::AtomicUsize::new(0);
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::scope(|scope| {
                for _ in 0..workers {
                    let tx = tx.clone();
                    let next = &next;
                    scope.spawn(move || {
                        let _bg = crate::platform::process::BackgroundMode::enter();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(rule) = rules.get(i) else { break };
                            if tx.send((i, Self::scan_rule(rule, exclusions, now))).is_err() {
                                break;
                            }
                        }
                    });
                }
                drop(tx);
                let (mut files_seen, mut bytes_seen) = (0usize, 0u64);
                for (n, (i, r)) in rx.into_iter().enumerate() {
                    let done = n + 1;
                    files_seen += r.0.file_count;
                    bytes_seen += r.0.total_size;
                    progress(&ScanProgress {
                        rules_done: done,
                        rules_total: rules.len(),
                        files_found: files_seen,
                        bytes_found: bytes_seen,
                        current: r.0.name.clone(),
                        elapsed_ms: start.elapsed().as_millis() as u64,
                    });
                    results[i] = Some(r);
                }
            });
        }
        // Which caches belong to apps that are open right now (one quick process list).
        let running: std::collections::HashSet<String> = crate::monitoring::TelemetryEngine::process_facts().into_iter().map(|f| f.name.to_ascii_lowercase()).collect();
        // Merge in rule order: a file two rules both match belongs to the first one.
        for (mut cat, files) in results.into_iter().flatten() {
            let mut dropped_bytes = 0u64;
            let mut dropped = 0usize;
            for (key, fp) in files {
                match session_files.entry(key) {
                    std::collections::hash_map::Entry::Occupied(e) => {
                        dropped += 1;
                        dropped_bytes += fp.size;
                        cat.files.retain(|f| &f.path != e.key());
                    }
                    std::collections::hash_map::Entry::Vacant(v) => {
                        v.insert(fp);
                    }
                }
            }
            cat.app_open = cat.file_count > 0 && rules::owner_processes(&cat.rule_id).iter().any(|p| running.contains(*p));
            cat.file_count -= dropped;
            cat.total_size -= dropped_bytes;
            total_files += cat.file_count;
            total_bytes += cat.total_size;
            categories.push(cat);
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
    /// Scans one rule. Each call is independent, so rules can be scanned side by side.
    fn scan_rule(rule: &CleanerRule, exclusions: &[String], now: SystemTime) -> RuleScan {
        let mut local: HashMap<String, Fingerprint> = HashMap::new();
        let mut all: Vec<CandidateFile> = Vec::new();
        let mut size_sum = 0u64;
        let mut skipped_protected = 0usize;

        // Built-in rules walk whole folders with extension/prefix filters;
        // community rules have precise targets with their own patterns.
        let specs: Vec<(PathBuf, usize, Option<Vec<String>>)> = if rule.targets.is_empty() {
            rule.target_paths.iter().map(|p| (p.clone(), MAX_DEPTH, None)).collect()
        } else {
            rule.targets.iter().map(|t| (t.root.clone(), if t.recurse { MAX_DEPTH } else { 1 }, Some(t.patterns.clone()))).collect()
        };

        for (root, depth, patterns) in &specs {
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
            let root_real = root.canonicalize().ok();

            let walker = WalkDir::new(root)
                .max_depth(*depth)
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
                let key = p.to_string_lossy().to_string();
                if local.contains_key(&key) {
                    continue; // already claimed by an earlier rule
                }
                let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let wanted = match patterns {
                    Some(pats) => pats.iter().any(|pat| winapp2::glob(pat, &name)),
                    None => rule.matches_file_name(&name),
                };
                if !wanted || rule.excludes.iter().any(|x| x.matches(p)) {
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
                size_sum += size;
                local.insert(
                    key.clone(),
                    Fingerprint { size, modified_ms: modified_ms(&meta), rule_id: rule.id.clone(), root: root.clone(), root_real: root_real.clone() },
                );
                all.push(CandidateFile { path: key, size, rule_id: rule.id.clone(), risk_level: rule.risk_level.clone() });
            }
        }

        let file_count = all.len();
        all.sort_by_key(|f| std::cmp::Reverse(f.size));
        all.truncate(MAX_FILES_LISTED_PER_RULE);
        let cat = ScanCategoryResult {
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
            source: if rule.source.is_empty() { "builtin".into() } else { rule.source.clone() },
            warning: rule.warning.clone(),
            app_open: false,
        };
        (cat, local.into_iter().collect())
    }

    pub fn clean(session: &ScanSession, rule_ids: &[String], file_paths: &[String], quarantine_root: Option<&Path>) -> CleanResult {
        Self::clean_with_progress(session, rule_ids, file_paths, quarantine_root, &mut |_| {}, &AtomicBool::new(false))
    }

    /// Like [`clean`], reporting progress per category and stopping between
    /// files when `cancel` is set. Files already handled stay handled.
    pub fn clean_with_progress(
        session: &ScanSession,
        rule_ids: &[String],
        file_paths: &[String],
        quarantine_root: Option<&Path>,
        progress: &mut dyn FnMut(&CleanProgress),
        cancel: &AtomicBool,
    ) -> CleanResult {
        let mut result = CleanResult::default();

        let mut selected: Vec<(&String, &Fingerprint)> = Vec::new();
        // (sorted below for progress reporting)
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

        // Group by category, in the order the user chose them, so progress reads naturally.
        let order = |id: &str| rule_ids.iter().position(|r| r == id).unwrap_or(usize::MAX);
        selected.sort_by(|a, b| order(&a.1.rule_id).cmp(&order(&b.1.rule_id)).then_with(|| a.0.cmp(b.0)));
        let mut per_rule: HashMap<&str, (usize, u64)> = HashMap::new();
        for (_, fp) in &selected {
            let e = per_rule.entry(fp.rule_id.as_str()).or_default();
            e.0 += 1;
            e.1 += fp.size;
        }
        let mut current: Option<String> = None;
        let mut done = (0usize, 0u64);
        let mut tick = 0usize;

        for (path_str, fp) in selected {
            if cancel.load(Ordering::Relaxed) {
                result.cancelled = true;
                break;
            }
            if current.as_deref() != Some(fp.rule_id.as_str()) {
                if let Some(prev) = current.take() {
                    let (n, b) = per_rule.get(prev.as_str()).copied().unwrap_or_default();
                    progress(&CleanProgress { rule_id: prev, files_done: done.0, bytes_done: done.1, total_files: n, total_bytes: b, finished: true });
                }
                current = Some(fp.rule_id.clone());
                done = (0, 0);
            }
            done.0 += 1;
            done.1 += fp.size;
            tick += 1;
            if tick.is_multiple_of(150) {
                let (n, b) = per_rule.get(fp.rule_id.as_str()).copied().unwrap_or_default();
                progress(&CleanProgress { rule_id: fp.rule_id.clone(), files_done: done.0, bytes_done: done.1, total_files: n, total_bytes: b, finished: false });
            }
            let p = Path::new(path_str);
            let root_real = match Self::verify_before_removal(p, fp, &mut canonical_roots) {
                Verify::Ok(r) => r,
                Verify::Gone => continue,
                Verify::Changed => {
                    result.changed_since_scan += 1;
                    continue;
                }
                Verify::Blocked(reason) => {
                    result.errors.push(format!("Blocked {}: {}", path_str, reason));
                    continue;
                }
            };

            if let Some(dir) = &batch_dir {
                let item_id = uuid::Uuid::new_v4().to_string();
                let dest = dir.join(format!("{}.bin", item_id));
                let moved = crate::platform::exact::move_exact(p, &root_real, &dest).is_ok();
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
                match crate::platform::exact::delete_exact(p, &root_real) {
                    Ok(_) => {
                        result.cleaned_files += 1;
                        result.cleaned_bytes += fp.size;
                    }
                    Err(_) => result.skipped_files += 1,
                }
            }
        }

        if let Some(prev) = current.take() {
            let (n, b) = per_rule.get(prev.as_str()).copied().unwrap_or_default();
            progress(&CleanProgress { rule_id: prev, files_done: done.0, bytes_done: done.1, total_files: n, total_bytes: b, finished: !result.cancelled });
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
        if let Err(r) = crate::security::hard_floor(p) {
            return Verify::Blocked(r);
        }
        // Resolve the real parent folder: if any folder on the way was swapped for
        // a junction or symlink since the scan, it will resolve outside the root.
        let root_real = roots.entry(fp.root.clone()).or_insert_with(|| fp.root.canonicalize().ok()).clone();
        // The rule folder must still resolve where it did during the scan.
        if root_real.is_none() || root_real != fp.root_real {
            return Verify::Blocked("the cleaning location changed since the scan".into());
        }
        let parent_real = p.parent().and_then(|d| d.canonicalize().ok());
        match (root_real, parent_real) {
            (Some(r), Some(d)) if d.starts_with(&r) => Verify::Ok(r),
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
    /// Safe to remove; carries the resolved rule folder for the final, exact check.
    Ok(PathBuf),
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
            category: "Test".into(),
            target_paths: vec![root.to_path_buf()],
            extensions: ext.iter().map(|s| s.to_string()).collect(),
            enabled_by_default: true,
            ..Default::default()
        }
    }

    fn write(p: &Path, data: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let mut f = fs::File::create(p).unwrap();
        f.write_all(data).unwrap();
    }

    #[test]
    fn scan_reports_progress_after_each_rule() {
        let root = tempfile::tempdir().unwrap();
        write(&root.path().join("a.tmp"), b"aaaa");
        write(&root.path().join("b.log"), b"bb");
        let mut r2 = test_rule(root.path(), &["log"]);
        r2.id = "second".into();
        let rules = [test_rule(root.path(), &["tmp"]), r2];
        let mut seen = Vec::new();
        let (summary, _) = CleanerEngine::scan_with_progress(&rules, &[], &mut |p| seen.push(p.clone()));
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].rules_done, 1);
        assert_eq!(seen[1].rules_done, 2);
        assert_eq!(seen[1].rules_total, 2);
        assert_eq!(seen[1].files_found, summary.total_files);
        assert_eq!(seen[1].bytes_found, 6);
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
    fn community_style_targets_respect_patterns_depth_and_excludes() {
        let root = tempfile::tempdir().unwrap();
        write(&root.path().join("a.log"), b"1");
        write(&root.path().join("keep.log"), b"1");
        write(&root.path().join("b.txt"), b"1");
        write(&root.path().join("sub/c.log"), b"1");
        let rule = CleanerRule {
            id: "w2:test".into(),
            targets: vec![TargetSpec { root: root.path().to_path_buf(), patterns: vec!["*.log".into()], recurse: false }],
            excludes: vec![ExcludeSpec { root: root.path().to_path_buf(), pattern: Some("keep.*".into()), whole_tree: false }],
            ..Default::default()
        };
        let (s, _) = CleanerEngine::scan(std::slice::from_ref(&rule), &[]);
        assert_eq!(s.total_files, 1, "only a.log: not recursive, keep.log excluded, b.txt unmatched");
        let mut deep = rule;
        deep.targets[0].recurse = true;
        let (s, _) = CleanerEngine::scan(&[deep], &[]);
        assert_eq!(s.total_files, 2);
    }

    #[test]
    fn progress_is_reported_and_stop_is_honoured() {
        let root = tempfile::tempdir().unwrap();
        for i in 0..20 {
            write(&root.path().join(format!("f{i}.tmp")), b"x");
        }
        let (_, session) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        let mut events = Vec::new();
        let res = CleanerEngine::clean_with_progress(&session, &["test_rule".into()], &[], None, &mut |p| events.push(p.clone()), &AtomicBool::new(false));
        assert_eq!(res.cleaned_files, 20);
        assert!(events.last().unwrap().finished);
        assert_eq!(events.last().unwrap().total_files, 20);

        for i in 0..5 {
            write(&root.path().join(format!("g{i}.tmp")), b"x");
        }
        let (_, session) = CleanerEngine::scan(&[test_rule(root.path(), &[])], &[]);
        let stop = AtomicBool::new(true);
        let res = CleanerEngine::clean_with_progress(&session, &["test_rule".into()], &[], None, &mut |_| {}, &stop);
        assert!(res.cancelled);
        assert_eq!(res.cleaned_files, 0);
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

    #[cfg(unix)]
    #[test]
    fn a_rule_folder_swapped_for_a_link_after_the_scan_is_not_cleaned() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("AMD");
        let victim_dir = base.path().join("victim");
        write(&root.join("x.tmp"), b"same");
        write(&victim_dir.join("x.tmp"), b"same");
        let rule = test_rule(&root, &["tmp"]);
        let (_, session) = CleanerEngine::scan(&[rule], &[]);
        // Swap the whole rule folder for a link to the victim's folder.
        std::fs::rename(&root, base.path().join("AMD_old")).unwrap();
        std::os::unix::fs::symlink(&victim_dir, &root).unwrap();
        let res = CleanerEngine::clean(&session, &["test_rule".into()], &[], None);
        assert_eq!(res.cleaned_files, 0);
        assert!(victim_dir.join("x.tmp").exists(), "the victim's file must survive");
    }

}
