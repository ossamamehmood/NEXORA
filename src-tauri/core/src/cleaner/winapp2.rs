//! Community cleaning rules in the Winapp2.ini format (the format CCleaner,
//! BleachBit and FluentCleaner read). NEXORA ships the community database from
//! the Winapp2 project (CC BY-SA 4.0, see `THIRD-PARTY-NOTICES.md`).
//!
//! NEXORA is stricter than other Winapp2 readers:
//! * `RegKey` lines are ignored: NEXORA never edits the registry.
//! * `REMOVESELF` never removes folders, only the matching files.
//! * Rules that would sweep a whole profile, AppData, ProgramData, Windows or
//!   a drive recursively are dropped, and any rule touching Documents,
//!   Desktop, Pictures, Music or Videos is dropped.
//! * Every file found still goes through the normal safety validator and the
//!   scan-session checks, exactly like built-in rules.
//! * Community rules are always off until the user ticks them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::rules::{CleanerRule, ExcludeSpec, RiskLevel, TargetSpec};

/// The bundled database. Updated from https://github.com/MoscaDotTo/Winapp2.
pub const BUNDLED: &str = include_str!("../../data/winapp2.ini");

#[derive(Debug, Clone, Default, PartialEq)]
pub struct W2Entry {
    pub name: String,
    pub lang_sec_ref: Option<u32>,
    pub section: Option<String>,
    pub detect: Vec<String>,
    pub detect_file: Vec<String>,
    pub special_detect: Vec<String>,
    pub warning: Option<String>,
    pub default: bool,
    pub file_keys: Vec<W2FileKey>,
    pub excludes: Vec<W2Exclude>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct W2FileKey {
    pub path: String,
    pub patterns: Vec<String>,
    pub recurse: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct W2Exclude {
    pub whole_tree: bool,
    pub path: String,
    pub pattern: Option<String>,
}

/// Parses Winapp2.ini text. Unknown keys are ignored; malformed lines are skipped.
pub fn parse(text: &str) -> Vec<W2Entry> {
    let mut out = Vec::new();
    let mut cur: Option<W2Entry> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(e) = cur.take() {
                out.push(e);
            }
            let name = line[1..line.len() - 1].trim().trim_end_matches('*').trim().to_string();
            cur = Some(W2Entry { name, ..Default::default() });
            continue;
        }
        let Some(e) = cur.as_mut() else { continue };
        let Some((k, v)) = line.split_once('=') else { continue };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().to_string();
        let base = key.trim_end_matches(|c: char| c.is_ascii_digit());
        match base {
            "langsecref" => e.lang_sec_ref = val.parse().ok(),
            "section" => e.section = Some(val),
            "detect" => e.detect.push(val),
            "detectfile" => e.detect_file.push(val),
            "specialdetect" => e.special_detect.push(val),
            "warning" => e.warning = Some(val),
            "default" => e.default = val.eq_ignore_ascii_case("true"),
            "filekey" => {
                let parts: Vec<&str> = val.split('|').collect();
                let path = parts.first().map(|s| s.trim().to_string()).unwrap_or_default();
                let mut patterns: Vec<String> = Vec::new();
                let mut recurse = false;
                for p in parts.iter().skip(1) {
                    let p = p.trim();
                    match p.to_ascii_uppercase().as_str() {
                        "RECURSE" | "REMOVESELF" => recurse = true,
                        "" => {}
                        _ => patterns.extend(p.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty())),
                    }
                }
                if patterns.is_empty() {
                    patterns.push("*".into());
                }
                if !path.is_empty() {
                    e.file_keys.push(W2FileKey { path, patterns, recurse });
                }
            }
            "excludekey" => {
                let parts: Vec<&str> = val.split('|').collect();
                if parts.len() >= 2 {
                    let kind = parts[0].trim().to_ascii_uppercase();
                    if kind == "FILE" || kind == "PATH" {
                        e.excludes.push(W2Exclude {
                            whole_tree: kind == "PATH",
                            path: parts[1].trim().to_string(),
                            pattern: parts.get(2).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                        });
                    }
                }
            }
            _ => {} // RegKey, DetectOS and anything else: ignored on purpose
        }
    }
    if let Some(e) = cur {
        out.push(e);
    }
    out
}

/// Case-insensitive wildcard match with `*` and `?`. `*.*` matches every name,
/// as it does on Windows.
pub fn glob(pattern: &str, name: &str) -> bool {
    let pat = if pattern == "*.*" { "*" } else { pattern };
    let p: Vec<char> = pat.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Folder variables Winapp2 uses, resolved for the current user.
pub fn current_vars() -> HashMap<String, String> {
    let mut m = HashMap::new();
    let mut add = |k: &str, v: Option<PathBuf>| {
        if let Some(v) = v {
            m.insert(k.to_ascii_lowercase(), v.to_string_lossy().trim_end_matches(['\\', '/']).to_string());
        }
    };
    let env = |k: &str| std::env::var(k).ok().map(PathBuf::from);
    add("appdata", dirs::config_dir());
    add("localappdata", dirs::data_local_dir());
    add("locallowappdata", dirs::home_dir().map(|h| h.join("AppData").join("LocalLow")));
    add("userprofile", dirs::home_dir());
    let known = |k| Some(PathBuf::from(crate::platform::known_folder(k)));
    add("programdata", known(crate::platform::Known::ProgramData));
    add("commonappdata", known(crate::platform::Known::ProgramData));
    add("allusersprofile", known(crate::platform::Known::ProgramData));
    add("programfiles", known(crate::platform::Known::ProgramFiles));
    add("programfiles(x86)", known(crate::platform::Known::ProgramFilesX86));
    add("programfilesx86", known(crate::platform::Known::ProgramFilesX86));
    add("commonprogramfiles", env("CommonProgramFiles"));
    add("systemroot", Some(PathBuf::from(crate::platform::windows_dir())));
    add("windir", Some(PathBuf::from(crate::platform::windows_dir())));
    add("system", Some(PathBuf::from(crate::platform::windows_dir()).join("System32")));
    add("temp", Some(std::env::temp_dir()));
    add("tmp", Some(std::env::temp_dir()));
    add("systemdrive", Some(PathBuf::from(format!("{}\\", crate::platform::system_drive()))));
    m
}

const PERSONAL_VARS: &[&str] = &["%documents%", "%desktop%", "%pictures%", "%music%", "%videos%", "%mydocuments%"];
const BROAD_VARS: &[&str] = &["userprofile", "appdata", "localappdata", "locallowappdata", "programdata", "commonappdata", "systemroot", "windir", "systemdrive", "programfiles", "programfiles(x86)", "programfilesx86", "allusersprofile"];

/// Expands `%Var%` tokens. Returns None when a token is unknown or personal.
pub fn expand(raw: &str, vars: &HashMap<String, String>) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    if PERSONAL_VARS.iter().any(|p| lower.contains(p)) {
        return None;
    }
    let mut out = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        let key = after[..end].to_ascii_lowercase();
        let val = vars.get(&key)?;
        out.push_str(val);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    let mut s = out.replace('/', "\\");
    while s.contains("\\\\") && !s.starts_with("\\\\") {
        s = s.replace("\\\\", "\\");
    }
    Some(s.trim_end_matches('\\').to_string())
}

/// True when a path goes through a personal folder (outside AppData).
fn touches_personal(path: &str) -> bool {
    let segs: Vec<String> = path.split(['\\', '/']).map(|s| s.to_ascii_lowercase()).collect();
    if segs.iter().any(|s| s == "appdata") {
        return false;
    }
    segs.iter().any(|s| {
        ["documents", "desktop", "pictures", "music", "videos", "downloads", "saved games", "my documents"].contains(&s.as_str())
            || s.starts_with("onedrive")
            || s.starts_with("dropbox")
    })
}

/// True when the expanded path is one of the broad roots that must never be swept recursively.
fn is_broad_root(path: &str, vars: &HashMap<String, String>) -> bool {
    let p = path.trim_end_matches('\\').to_ascii_lowercase();
    if p.len() <= 3 {
        return true; // a drive root
    }
    BROAD_VARS.iter().filter_map(|k| vars.get(*k)).any(|v| v.trim_end_matches('\\').eq_ignore_ascii_case(&p))
}

/// Resolves wildcard folder segments (`Chrome*\User Data\*\Cache`) into real folders.
pub fn resolve_dirs(path: &str) -> Vec<PathBuf> {
    let parts: Vec<&str> = path.split('\\').collect();
    let mut current: Vec<PathBuf> = vec![PathBuf::new()];
    for (i, seg) in parts.iter().enumerate() {
        let mut next = Vec::new();
        for base in &current {
            if i == 0 {
                // Drive ("C:") or a leading root on non-Windows test paths.
                let first = if seg.ends_with(':') { format!("{}\\", seg) } else if seg.is_empty() { "/".into() } else { seg.to_string() };
                next.push(PathBuf::from(first));
                continue;
            }
            if seg.is_empty() {
                next.push(base.clone());
            } else if seg.contains('*') || seg.contains('?') {
                if let Ok(rd) = std::fs::read_dir(base) {
                    for e in rd.flatten() {
                        let is_real_dir = std::fs::symlink_metadata(e.path()).map(|m| m.is_dir()).unwrap_or(false);
                        if is_real_dir && glob(seg, &e.file_name().to_string_lossy()) {
                            next.push(e.path());
                        }
                    }
                }
            } else {
                next.push(base.join(seg));
            }
        }
        current = next;
        if current.is_empty() || current.len() > 256 {
            return Vec::new();
        }
    }
    current
}

fn exists_with_wildcards(path: &str) -> bool {
    // The last segment may be a file; check parent folders with wildcards then the leaf.
    let (dir, leaf) = match path.rsplit_once('\\') {
        Some(x) => x,
        None => return false,
    };
    resolve_dirs(dir).into_iter().any(|d| {
        if leaf.contains('*') || leaf.contains('?') {
            std::fs::read_dir(&d).map(|rd| rd.flatten().any(|e| glob(leaf, &e.file_name().to_string_lossy()))).unwrap_or(false)
        } else {
            d.join(leaf).exists()
        }
    })
}

#[cfg(windows)]
fn registry_exists(spec: &str) -> bool {
    use winreg::enums::*;
    let (key, value) = match spec.split_once('|') {
        Some((k, v)) => (k, Some(v)),
        None => (spec, None),
    };
    let (hive, sub) = match key.split_once('\\') {
        Some(x) => x,
        None => return false,
    };
    let root = match hive.to_ascii_uppercase().as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => winreg::RegKey::predef(HKEY_CURRENT_USER),
        "HKLM" | "HKEY_LOCAL_MACHINE" => winreg::RegKey::predef(HKEY_LOCAL_MACHINE),
        "HKCR" | "HKEY_CLASSES_ROOT" => winreg::RegKey::predef(HKEY_CLASSES_ROOT),
        "HKU" | "HKEY_USERS" => winreg::RegKey::predef(HKEY_USERS),
        _ => return false,
    };
    match root.open_subkey(sub.trim_end_matches('\\')) {
        Ok(k) => value.map(|v| k.get_raw_value(v).is_ok()).unwrap_or(true),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
fn registry_exists(_spec: &str) -> bool {
    false
}

fn special_detect_path(code: &str) -> Option<&'static str> {
    Some(match code.to_ascii_uppercase().as_str() {
        "DET_CHROME" => "%LocalAppData%\\Google\\Chrome\\User Data",
        "DET_FIREFOX" => "%AppData%\\Mozilla\\Firefox",
        "DET_EDGE" => "%LocalAppData%\\Microsoft\\Edge\\User Data",
        "DET_OPERA" => "%AppData%\\Opera Software\\Opera Stable",
        "DET_THUNDERBIRD" => "%AppData%\\Thunderbird",
        "DET_WINSTORE" => "%LocalAppData%\\Packages",
        _ => return None,
    })
}

fn detected(e: &W2Entry, vars: &HashMap<String, String>) -> bool {
    if e.detect.iter().any(|d| registry_exists(d)) {
        return true;
    }
    if e.detect_file.iter().filter_map(|d| expand(d, vars)).any(|p| exists_with_wildcards(&p)) {
        return true;
    }
    e.special_detect.iter().filter_map(|c| special_detect_path(c)).filter_map(|p| expand(p, vars)).any(|p| Path::new(&p).exists())
}

fn category(e: &W2Entry) -> String {
    let named = match e.lang_sec_ref {
        Some(3021) => "Applications",
        Some(3022) => "Internet",
        Some(3023) => "Multimedia",
        Some(3024) => "Utilities",
        Some(3025) | Some(3006) => "Windows",
        Some(3026) => "Firefox",
        Some(3027) => "Opera",
        Some(3029) => "Google Chrome",
        Some(3030) => "Thunderbird",
        Some(3031) => "Windows Store",
        Some(n) if (3032..=3044).contains(&n) => "Browsers",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_string();
    }
    e.section.clone().unwrap_or_else(|| "Applications".into())
}

fn slug(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// Converts entries into NEXORA rules for apps present on this PC, applying
/// NEXORA's extra restrictions. Entries left with no usable target are dropped.
pub fn to_rules(entries: &[W2Entry], vars: &HashMap<String, String>, check_detection: bool) -> Vec<CleanerRule> {
    let mut rules = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for e in entries {
        if check_detection && !detected(e, vars) {
            continue;
        }
        let mut targets = Vec::new();
        for fk in &e.file_keys {
            let Some(path) = expand(&fk.path, vars) else { continue };
            if touches_personal(&path) {
                continue;
            }
            if fk.recurse && is_broad_root(&path, vars) {
                continue;
            }
            let roots = if check_detection { resolve_dirs(&path) } else { vec![PathBuf::from(&path)] };
            for root in roots {
                if fk.recurse && is_broad_root(&root.to_string_lossy(), vars) {
                    continue;
                }
                targets.push(TargetSpec { root, patterns: fk.patterns.clone(), recurse: fk.recurse });
            }
        }
        if targets.is_empty() {
            continue;
        }
        let excludes = e
            .excludes
            .iter()
            .filter_map(|x| {
                let path = expand(&x.path, vars)?;
                Some(ExcludeSpec { root: PathBuf::from(path), pattern: x.pattern.clone(), whole_tree: x.whole_tree })
            })
            .collect();
        let mut id = format!("w2:{}", slug(&e.name));
        while !seen.insert(id.clone()) {
            id.push('_');
        }
        rules.push(CleanerRule {
            id,
            name: e.name.clone(),
            description: format!("Community rule from Winapp2 for {}", e.name),
            category: format!("Community · {}", category(e)),
            risk_level: if e.warning.is_some() { RiskLevel::High } else { RiskLevel::Medium },
            target_paths: Vec::new(),
            extensions: Vec::new(),
            name_prefixes: Vec::new(),
            min_age_hours: 0,
            enabled_by_default: false,
            requires_admin: false,
            after_effect: e.warning.clone().unwrap_or_else(|| "Removes this app's leftover cache, log or temp files. NEXORA's safety rules still apply to every file.".into()),
            targets,
            excludes,
            source: "winapp2".into(),
            warning: e.warning.clone(),
        });
    }
    rules
}

/// Community rules for apps installed on this PC, parsed once per run.
pub fn community_rules() -> Vec<CleanerRule> {
    static PARSED: OnceLock<Vec<W2Entry>> = OnceLock::new();
    let entries = PARSED.get_or_init(|| parse(BUNDLED));
    to_rules(entries, &current_vars(), true)
}

pub fn bundled_entry_count() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| parse(BUNDLED).len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r"
; comment
[Example App *]
LangSecRef=3021
DetectFile=%LocalAppData%\Example
Warning=Removes saved sessions
FileKey1=%LocalAppData%\Example\Cache|*.tmp;*.log|RECURSE
FileKey2=%LocalAppData%\Example|*.bak
FileKey3=%UserProfile%|*.log|RECURSE
FileKey4=%Documents%\Example|*
RegKey1=HKCU\Software\Example
ExcludeKey1=FILE|%LocalAppData%\Example\Cache\|keep.tmp
ExcludeKey2=PATH|%LocalAppData%\Example\Cache\Profiles\

[Second *]
Section=Games
Detect=HKCU\Software\Second
FileKey1=%Temp%\Second|REMOVESELF
";

    fn vars() -> HashMap<String, String> {
        let mut m = HashMap::new();
        m.insert("localappdata".into(), "C:\\Users\\U\\AppData\\Local".into());
        m.insert("userprofile".into(), "C:\\Users\\U".into());
        m.insert("appdata".into(), "C:\\Users\\U\\AppData\\Roaming".into());
        m.insert("temp".into(), "C:\\Users\\U\\AppData\\Local\\Temp".into());
        m
    }

    #[test]
    fn parses_entries_keys_and_flags() {
        let e = parse(SAMPLE);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].name, "Example App");
        assert_eq!(e[0].file_keys.len(), 4);
        assert_eq!(e[0].file_keys[0].patterns, vec!["*.tmp", "*.log"]);
        assert!(e[0].file_keys[0].recurse);
        assert!(!e[0].file_keys[1].recurse);
        assert_eq!(e[0].excludes.len(), 2);
        assert!(e[0].excludes[1].whole_tree);
        assert_eq!(e[1].file_keys[0].patterns, vec!["*"]);
        assert!(e[1].file_keys[0].recurse, "REMOVESELF implies the folder's contents");
    }

    #[test]
    fn glob_matches_windows_style() {
        assert!(glob("*.tmp", "A.TMP"));
        assert!(glob("*.*", "noext"));
        assert!(glob("favicons*", "Favicons-journal"));
        assert!(glob("f_??????", "f_00001a"));
        assert!(!glob("*.log", "a.log.txt"));
        assert!(glob("*", ""));
    }

    #[test]
    fn expand_refuses_unknown_and_personal_vars() {
        let v = vars();
        assert_eq!(expand("%LocalAppData%\\X\\", &v).as_deref(), Some("C:\\Users\\U\\AppData\\Local\\X"));
        assert!(expand("%Documents%\\X", &v).is_none());
        assert!(expand("%NotAVar%\\X", &v).is_none());
    }

    #[test]
    fn broad_recursive_sweeps_and_personal_keys_are_dropped() {
        let rules = to_rules(&parse(SAMPLE), &vars(), false);
        let r = &rules[0];
        assert!(r.id.starts_with("w2:"));
        assert!(!r.enabled_by_default, "community rules are always opt-in");
        assert_eq!(r.risk_level, RiskLevel::High, "rules with warnings are marked high risk");
        let roots: Vec<String> = r.targets.iter().map(|t| t.root.to_string_lossy().to_string()).collect();
        assert!(roots.iter().any(|p| p.ends_with("Example\\Cache")));
        assert!(!roots.iter().any(|p| p == "C:\\Users\\U"), "recursive sweep of the profile must be dropped");
        assert!(!roots.iter().any(|p| p.contains("Documents")));
        assert_eq!(r.excludes.len(), 2);
    }

    #[test]
    fn bundled_database_parses_thousands_of_entries() {
        let n = bundled_entry_count();
        assert!(n > 3000, "bundled Winapp2 should have thousands of entries, got {n}");
        let entries = parse(BUNDLED);
        assert!(entries.iter().all(|e| !e.name.is_empty()));
        // Nothing in the bundled set may survive with a personal-folder target.
        let rules = to_rules(&entries, &current_vars(), false);
        for r in &rules {
            for t in &r.targets {
                let s = t.root.to_string_lossy().to_ascii_lowercase();
                assert!(!s.contains("\\documents\\") && !s.ends_with("\\documents"), "{}: {}", r.name, s);
            }
        }
    }
}
