//! Deep Uninstall: after an app's own uninstaller has run, find what it left
//! behind (folders and registry keys) and remove only what clearly belongs to it.
//!
//! Rules, in order of importance:
//! * Nothing is looked for until Windows no longer lists the app as installed.
//! * A leftover must match the app exactly: its recorded install folder, or a
//!   folder/key whose name equals the app's name (ignoring case, punctuation and
//!   version numbers), directly inside a known app-data location or inside the
//!   publisher's folder there.
//! * Generic names (Microsoft, Common Files, Google, Steam, ...) never match, and
//!   publisher folders themselves are never removed.
//! * Anything another installed app still uses, or that is a link/junction, is
//!   skipped.
//! * Folders go to the Recycle Bin. Registry keys are exported to a .reg backup
//!   first, so a double-click on the backup puts them back.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What NEXORA remembers about an app before its uninstaller runs.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AppFingerprint {
    pub id: String,
    pub name: String,
    pub publisher: String,
    /// InstallLocation, as the app recorded it.
    pub install_location: String,
    /// The uninstaller's and icon's folders. Only used when named after the app.
    pub own_dirs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Leftover {
    pub id: String,
    /// "folder" or "registry".
    pub kind: String,
    pub path: String,
    pub size_bytes: u64,
    pub reason: String,
    pub needs_admin: bool,
    /// Named after the app, so it's ticked by default. Others are listed for review.
    pub confident: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeftoverScan {
    pub app_name: String,
    pub items: Vec<Leftover>,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LeftoverResult {
    pub removed: usize,
    pub freed_bytes: u64,
    pub failed: Vec<String>,
    /// .reg file holding every registry key that was removed.
    pub backup_file: Option<String>,
}

/// Names that are shared by many apps and must never be treated as leftovers.
const GENERIC: &[&str] = &[
    "microsoft", "windows", "windowsapps", "commonfiles", "common", "programs", "program", "packages", "temp", "tmp", "cache", "caches", "data",
    "appdata", "local", "locallow", "roaming", "users", "public", "default", "system", "system32", "syswow64", "drivers", "installer",
    "google", "mozilla", "nvidia", "nvidiacorporation", "intel", "amd", "realtek", "apple", "adobe", "oracle", "java", "steam", "valve",
    "epicgames", "ubisoft", "electronicarts", "ea", "riotgames", "battlenet", "blizzard", "gog", "app", "apps", "update", "updater",
    "setup", "uninstall", "tools", "software", "classes", "policies", "wow6432node", "clients", "registeredapplications", "nexora",
    "packagecache", "msbuild", "dotnet", "reference assemblies", "referenceassemblies", "windowsdefender", "windowspowershell",
    "internetexplorer", "msedge", "edge", "onedrive", "teams", "office", "python", "nodejs", "git",
];

/// Lowercase letters and digits only, with version numbers, architecture and
/// edition words removed: "Foo Bar 2.1 (x64)" -> "foobar".
pub fn normalize_name(s: &str) -> String {
    let lowered = s.to_ascii_lowercase();
    let mut words: Vec<String> = lowered
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_matches('.').to_string())
        .filter(|w| !w.is_empty())
        .collect();
    const NOISE: &[&str] = &["x64", "x86", "64bit", "32bit", "64", "32", "bit", "version", "edition", "win64", "win32", "amd64", "arm64", "setup"];
    // Version numbers come after the name ("Foo 2.1"); a leading number is part of it ("7-Zip").
    let numeric = |w: &str| w.chars().all(|c| c.is_ascii_digit() || c == '.') || (w.len() > 1 && w.starts_with('v') && w[1..].chars().all(|c| c.is_ascii_digit() || c == '.'));
    words = words.into_iter().enumerate().filter(|(i, w)| !NOISE.contains(&w.as_str()) && !(*i > 0 && numeric(w))).map(|(_, w)| w).collect();
    words.concat().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn is_generic(norm: &str) -> bool {
    norm.len() < 4 || GENERIC.iter().any(|g| g.replace(' ', "") == norm)
}

/// The names an app's leftovers may carry: its full name and, for names that
/// start with the publisher ("Mozilla Firefox"), the name without it.
pub fn app_keys(name: &str, publisher: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let full = normalize_name(name);
    if !is_generic(&full) {
        keys.push(full.clone());
    }
    let first_pub_word = publisher.split_whitespace().next().map(normalize_name).unwrap_or_default();
    if first_pub_word.len() >= 3 {
        if let Some(rest) = full.strip_prefix(&first_pub_word) {
            if !is_generic(rest) && !keys.contains(&rest.to_string()) {
                keys.push(rest.to_string());
            }
        }
    }
    keys
}

/// Folder names the publisher may use as a parent: "Mozilla Corporation" -> "mozillacorporation", "mozilla".
pub fn publisher_keys(publisher: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let full = normalize_name(publisher);
    for suffix in ["", "corporation", "corp", "incorporated", "inc", "limited", "ltd", "llc", "gmbh", "co", "software", "technologies", "games", "studios"] {
        if let Some(base) = full.strip_suffix(suffix) {
            if base.len() >= 3 && !keys.contains(&base.to_string()) {
                keys.push(base.to_string());
            }
        }
    }
    keys
}

fn lower(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase()
}

fn is_link(p: &Path) -> bool {
    crate::security::SecurityValidator::is_reparse_point_or_symlink(p) || std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(true)
}

fn dir_size(p: &Path) -> u64 {
    walkdir::WalkDir::new(p)
        .follow_links(false)
        .into_iter()
        .take(200_000)
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// True if `dir` is, contains, or sits inside a path another installed app uses.
fn used_by_others(dir: &str, others: &[String]) -> bool {
    others.iter().any(|o| !o.is_empty() && (o == dir || o.starts_with(&format!("{}\\", dir)) || dir.starts_with(&format!("{}\\", o))))
}

/// Finds leftover folders under `roots` (Program Files, ProgramData, AppData, ...).
/// `others` are lowercase paths used by apps that are still installed, and
/// `other_names` their normalized names.
pub fn find_folders(fp: &AppFingerprint, roots: &[PathBuf], others: &[String], other_names: &[String]) -> Vec<Leftover> {
    let keys: Vec<String> = app_keys(&fp.name, &fp.publisher).into_iter().filter(|k| !other_names.contains(k)).collect();
    let pubs = publisher_keys(&fp.publisher);
    let root_set: Vec<String> = roots.iter().map(|r| lower(r)).collect();
    let mut found: HashMap<String, (PathBuf, String, bool)> = HashMap::new();

    let mut consider = |dir: PathBuf, reason: String, require_name: bool| {
        let l = lower(&dir);
        // Never a root itself, never outside the roots, never a link, never shared.
        let inside_root = root_set.iter().any(|r| l.starts_with(&format!("{}\\", r)));
        if !inside_root || root_set.contains(&l) || !dir.is_dir() || is_link(&dir) || used_by_others(&l, others) {
            return;
        }
        let leaf = dir.file_name().map(|n| normalize_name(&n.to_string_lossy())).unwrap_or_default();
        if is_generic(&leaf) || pubs.contains(&leaf) {
            return;
        }
        let named = keys.contains(&leaf);
        if require_name && !named {
            return;
        }
        let e = found.entry(l).or_insert((dir, reason, named));
        e.2 |= named;
    };

    // 1. The install folder the app recorded. Listed even if it's named
    //    differently, but then not ticked until you've looked at it.
    if !fp.install_location.trim().is_empty() {
        consider(PathBuf::from(fp.install_location.trim().trim_matches('"')), "The folder the app was installed to".into(), false);
    }
    // The uninstaller's and icon's folders: only when they carry the app's name.
    for d in &fp.own_dirs {
        if !d.trim().is_empty() {
            consider(PathBuf::from(d), "The app's own program folder".into(), true);
        }
    }
    // 2. Folders named after the app, directly in a root or inside its publisher's folder.
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_dir() || is_link(&p) {
                continue;
            }
            let n = normalize_name(&e.file_name().to_string_lossy());
            if keys.contains(&n) {
                consider(p.clone(), format!("Named after {} in {}", fp.name, root.display()), true);
            } else if pubs.contains(&n) {
                if let Ok(inner) = std::fs::read_dir(&p) {
                    for i in inner.flatten() {
                        let ip = i.path();
                        if ip.is_dir() && keys.contains(&normalize_name(&i.file_name().to_string_lossy())) {
                            consider(ip, format!("Named after {} in its publisher's folder", fp.name), true);
                        }
                    }
                }
            }
        }
    }

    let mut list: Vec<(String, PathBuf, String, bool)> = found.into_iter().map(|(k, (p, r, c))| (k, p, r, c)).collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    // Drop folders inside another found folder; removing the parent covers them.
    let keep: Vec<(String, PathBuf, String, bool)> = list.iter().filter(|(k, ..)| !list.iter().any(|(o, ..)| o != k && k.starts_with(&format!("{}\\", o)))).cloned().collect();
    keep.into_iter()
        .map(|(k, p, reason, confident)| {
            let needs_admin = k.contains("\\program files") || k.contains("\\programdata");
            let reason = if confident { reason } else { format!("{}. Its name differs from the app's, so check it first", reason) };
            Leftover { id: format!("dir:{}", k), kind: "folder".into(), path: p.to_string_lossy().to_string(), size_bytes: dir_size(&p), reason, needs_admin, confident }
        })
        .collect()
}

/// Registry keys named after the app under HKCU\Software and HKLM\SOFTWARE.
pub fn find_registry(fp: &AppFingerprint, other_names: &[String]) -> Vec<Leftover> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let keys: Vec<String> = app_keys(&fp.name, &fp.publisher).into_iter().filter(|k| !other_names.contains(k)).collect();
        let pubs = publisher_keys(&fp.publisher);
        let mut out = Vec::new();
        let hives = [("HKCU", "Software"), ("HKLM", "SOFTWARE"), ("HKLM", "SOFTWARE\\WOW6432Node")];
        for (hname, base) in hives {
            let root = winreg::RegKey::predef(if hname == "HKCU" { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE });
            let Ok(sw) = root.open_subkey(base) else { continue };
            for sub in sw.enum_keys().filter_map(|k| k.ok()) {
                let n = normalize_name(&sub);
                if is_generic(&n) {
                    continue;
                }
                if keys.contains(&n) {
                    out.push(Leftover { id: format!("reg:{}\\{}\\{}", hname, base, sub), kind: "registry".into(), path: format!("{}\\{}\\{}", hname, base, sub), size_bytes: 0, reason: format!("Settings key named after {}", fp.name), needs_admin: hname == "HKLM", confident: true });
                } else if pubs.contains(&n) {
                    if let Ok(pk) = sw.open_subkey(&sub) {
                        for inner in pk.enum_keys().filter_map(|k| k.ok()) {
                            if keys.contains(&normalize_name(&inner)) {
                                out.push(Leftover { id: format!("reg:{}\\{}\\{}\\{}", hname, base, sub, inner), kind: "registry".into(), path: format!("{}\\{}\\{}\\{}", hname, base, sub, inner), size_bytes: 0, reason: format!("Settings key in {}'s publisher key", fp.name), needs_admin: hname == "HKLM", confident: true });
                            }
                        }
                    }
                }
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        let _ = (fp, other_names);
        Vec::new()
    }
}

/// Where leftovers are looked for, from the current user's environment.
pub fn default_roots() -> Vec<PathBuf> {
    let mut r = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "APPDATA", "LOCALAPPDATA"] {
        if let Ok(v) = std::env::var(var) {
            r.push(PathBuf::from(v));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        r.push(PathBuf::from(&local).join("Programs"));
        if let Some(parent) = PathBuf::from(&local).parent() {
            r.push(parent.join("LocalLow"));
        }
    }
    r.retain(|p| p.is_dir());
    r.dedup();
    r
}

/// Keeps fingerprints taken before uninstalling and the last scan's findings.
#[derive(Default)]
pub struct LeftoverService {
    fingerprints: Mutex<HashMap<String, AppFingerprint>>,
    last: Mutex<Option<(String, Vec<Leftover>)>>,
}

impl LeftoverService {
    pub fn remember(&self, fp: AppFingerprint) {
        if let Ok(mut m) = self.fingerprints.lock() {
            m.insert(fp.id.clone(), fp);
        }
    }

    pub fn fingerprint(&self, app_id: &str) -> Option<AppFingerprint> {
        self.fingerprints.lock().ok().and_then(|m| m.get(app_id).cloned())
    }

    /// Scans for leftovers of an app that has been uninstalled.
    /// `others`/`other_names` describe the apps that are still installed.
    pub fn scan(&self, fp: &AppFingerprint, roots: &[PathBuf], others: &[String], other_names: &[String]) -> LeftoverScan {
        let mut items = find_folders(fp, roots, others, other_names);
        items.extend(find_registry(fp, other_names));
        let total_bytes = items.iter().map(|i| i.size_bytes).sum();
        if let Ok(mut l) = self.last.lock() {
            *l = Some((fp.id.clone(), items.clone()));
        }
        LeftoverScan { app_name: fp.name.clone(), items, total_bytes }
    }

    /// Removes the chosen leftovers. Only ids from the last scan of this app are
    /// accepted. Registry keys are backed up to `backup_dir` first.
    pub fn remove(&self, app_id: &str, ids: &[String], backup_dir: &Path) -> LeftoverResult {
        let last = self.last.lock().ok().and_then(|l| l.clone());
        let Some((scanned_app, items)) = last else {
            return LeftoverResult { failed: vec!["Scan for leftovers first.".into()], ..Default::default() };
        };
        if scanned_app != app_id {
            return LeftoverResult { failed: vec!["Scan for leftovers first.".into()], ..Default::default() };
        }
        let chosen: Vec<&Leftover> = items.iter().filter(|i| ids.contains(&i.id)).collect();
        let mut res = LeftoverResult::default();

        let reg: Vec<&&Leftover> = chosen.iter().filter(|i| i.kind == "registry").collect();
        if !reg.is_empty() {
            match backup_registry(&reg.iter().map(|i| i.path.clone()).collect::<Vec<_>>(), backup_dir, app_id) {
                Ok(file) => res.backup_file = Some(file),
                Err(e) => {
                    // Without a backup, no registry key is touched.
                    res.failed.extend(reg.iter().map(|i| format!("{}: {}", i.path, e)));
                }
            }
        }
        for item in chosen {
            let outcome = match item.kind.as_str() {
                "folder" => remove_folder(Path::new(&item.path)),
                "registry" if res.backup_file.is_some() => delete_registry_key(&item.path),
                _ => continue,
            };
            match outcome {
                Ok(()) => {
                    res.removed += 1;
                    res.freed_bytes += item.size_bytes;
                }
                Err(e) => res.failed.push(format!("{}: {}", item.path, e)),
            }
        }
        if let Ok(mut l) = self.last.lock() {
            *l = None;
        }
        res
    }
}

fn remove_folder(p: &Path) -> Result<(), String> {
    if !p.is_dir() {
        return Ok(()); // already gone
    }
    if is_link(p) {
        return Err("it's a link, so it was left alone".into());
    }
    #[cfg(windows)]
    {
        crate::platform::shell::recycle_file(&p.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        std::fs::remove_dir_all(p).map_err(|e| e.to_string())
    }
}

/// Exports every key to one .reg file with Windows' own reg.exe.
fn backup_registry(keys: &[String], dir: &Path, app_id: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        std::fs::create_dir_all(dir).map_err(|e| format!("couldn't create the backup folder: {}", e))?;
        let safe: String = app_id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(60).collect();
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let mut combined = String::from("Windows Registry Editor Version 5.00\r\n");
        for (i, k) in keys.iter().enumerate() {
            let part = dir.join(format!("{}-{}-{}.reg", stamp, safe, i));
            let ok = crate::platform::hidden_command(&crate::platform::system_tool("reg.exe"))
                .args(["export", k, &part.to_string_lossy(), "/y"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if !ok {
                return Err("couldn't back up the registry key, so it was kept".into());
            }
            // reg.exe writes UTF-16; merge the bodies into one file.
            let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
            let text = if bytes.starts_with(&[0xFF, 0xFE]) {
                String::from_utf16_lossy(&bytes[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect::<Vec<_>>())
            } else {
                String::from_utf8_lossy(&bytes).to_string()
            };
            combined.push_str(text.split_once('\n').map(|(_, body)| body).unwrap_or(""));
            let _ = std::fs::remove_file(&part);
        }
        let out = dir.join(format!("{}-{}.reg", stamp, safe));
        let mut utf16: Vec<u8> = vec![0xFF, 0xFE];
        for u in combined.encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(&out, utf16).map_err(|e| e.to_string())?;
        Ok(out.to_string_lossy().to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (keys, dir, app_id);
        Err("Only available on Windows".into())
    }
}

fn delete_registry_key(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        let (hive, rest) = path.split_once('\\').ok_or("bad key")?;
        let root = match hive {
            "HKCU" => winreg::RegKey::predef(HKEY_CURRENT_USER),
            "HKLM" => winreg::RegKey::predef(HKEY_LOCAL_MACHINE),
            _ => return Err("bad key".into()),
        };
        // Only keys one or two levels under Software can ever be deleted.
        let lower = rest.to_ascii_lowercase();
        let base_ok = ["software\\wow6432node\\", "software\\"].iter().find(|b| lower.starts_with(*b)).map(|b| rest[b.len()..].split('\\').count()).map(|depth| (1..=2).contains(&depth)).unwrap_or(false);
        if !base_ok {
            return Err("not a key NEXORA may remove".into());
        }
        let (parent, leaf) = rest.rsplit_once('\\').ok_or("bad key")?;
        let pk = root.open_subkey_with_flags(parent, KEY_ALL_ACCESS).map_err(|_| "needs administrator".to_string())?;
        pk.delete_subkey_all(leaf).map_err(|_| "needs administrator".to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Only available on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(name: &str, publisher: &str, own: &[&str]) -> AppFingerprint {
        AppFingerprint { id: "HKCU|x".into(), name: name.into(), publisher: publisher.into(), install_location: String::new(), own_dirs: own.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn names_normalize_without_versions_or_architecture() {
        assert_eq!(normalize_name("Foo Bar 2.1.0 (x64)"), "foobar");
        assert_eq!(normalize_name("Notepad++"), "notepad");
        assert_eq!(normalize_name("7-Zip 23.01 (x64 edition)"), "7zip");
        assert_eq!(normalize_name("SuperApp v3.2"), "superapp");
        assert_eq!(app_keys("Mozilla Thunderbird", "Mozilla"), vec!["mozillathunderbird".to_string(), "thunderbird".to_string()]);
        assert!(app_keys("App", "X").is_empty(), "too short to match safely");
        assert!(app_keys("Google", "Google LLC").is_empty(), "generic names never match");
        assert!(publisher_keys("Mozilla Corporation").contains(&"mozilla".to_string()));
    }

    #[test]
    fn finds_exact_leftovers_and_nothing_else() {
        let t = tempfile::tempdir().unwrap();
        let pf = t.path().join("Program Files");
        let appdata = t.path().join("AppData");
        for d in [pf.join("Super Notes"), pf.join("Super Notes Pro"), pf.join("Acme").join("Super Notes"), pf.join("Acme").join("Other Tool"), appdata.join("SuperNotes"), appdata.join("Common Files"), pf.join("Acme Super")] {
            std::fs::create_dir_all(&d).unwrap();
        }
        std::fs::write(appdata.join("SuperNotes").join("cache.bin"), vec![0u8; 1000]).unwrap();
        let roots = vec![pf.clone(), appdata.clone()];
        let found = find_folders(&fp("Super Notes 2.0", "Acme Inc", &[]), &roots, &[], &[]);
        let paths: Vec<String> = found.iter().map(|f| f.path.replace('\\', "/")).collect();
        assert!(paths.iter().any(|p| p.ends_with("Program Files/Super Notes")));
        assert!(paths.iter().any(|p| p.ends_with("Acme/Super Notes")));
        assert!(paths.iter().any(|p| p.ends_with("AppData/SuperNotes")));
        assert!(!paths.iter().any(|p| p.ends_with("Super Notes Pro")), "a different app with a longer name is not a match");
        assert!(!paths.iter().any(|p| p.ends_with("Acme")), "the publisher folder itself is never removed");
        assert!(!paths.iter().any(|p| p.ends_with("Other Tool")));
        assert!(!paths.iter().any(|p| p.ends_with("Common Files")));
        assert_eq!(found.iter().find(|f| f.path.ends_with("SuperNotes")).unwrap().size_bytes, 1000);
    }

    #[test]
    fn shared_folders_and_still_installed_names_are_skipped() {
        let t = tempfile::tempdir().unwrap();
        let pf = t.path().join("PF");
        std::fs::create_dir_all(pf.join("Super Notes").join("plugins")).unwrap();
        let roots = vec![pf.clone()];
        // Another installed app lives inside the folder: keep it.
        let other = lower(&pf.join("Super Notes").join("plugins"));
        assert!(find_folders(&fp("Super Notes", "", &[]), &roots, &[other], &[]).is_empty());
        // Another installed app has the same name (a second edition): keep it.
        assert!(find_folders(&fp("Super Notes", "", &[]), &roots, &[], &["supernotes".into()]).is_empty());
    }

    #[test]
    fn recorded_install_folder_must_still_be_inside_a_known_root() {
        let t = tempfile::tempdir().unwrap();
        let pf = t.path().join("PF");
        let outside = t.path().join("Elsewhere").join("X");
        std::fs::create_dir_all(pf.join("Odd Name Folder")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let roots = vec![pf.clone()];
        let mut f = fp("Zeta Writer", "", &[&outside.to_string_lossy(), &pf.to_string_lossy(), &pf.join("Odd Name Folder").to_string_lossy()]);
        assert!(find_folders(&f, &roots, &[], &[]).is_empty(), "icon/uninstaller folders need the app's name; roots and outside paths never count");
        f.install_location = pf.join("Odd Name Folder").to_string_lossy().to_string();
        let found = find_folders(&f, &roots, &[], &[]);
        assert_eq!(found.len(), 1);
        assert!(found[0].path.ends_with("Odd Name Folder"));
        assert!(!found[0].confident, "a differently named install folder is listed but not pre-ticked");
        f.install_location = outside.to_string_lossy().to_string();
        assert!(find_folders(&f, &roots, &[], &[]).is_empty(), "an install folder outside the known roots is never touched");
    }

    #[test]
    fn removal_only_accepts_items_from_the_last_scan() {
        let t = tempfile::tempdir().unwrap();
        let pf = t.path().join("PF");
        std::fs::create_dir_all(pf.join("Super Notes")).unwrap();
        std::fs::create_dir_all(pf.join("Keep Me")).unwrap();
        let svc = LeftoverService::default();
        let f = fp("Super Notes", "", &[]);
        let scan = svc.scan(&f, std::slice::from_ref(&pf), &[], &[]);
        assert_eq!(scan.items.len(), 1);
        let bogus = format!("dir:{}", lower(&pf.join("Keep Me")));
        let r = svc.remove(&f.id, &[scan.items[0].id.clone(), bogus], t.path());
        assert_eq!(r.removed, 1);
        assert!(!pf.join("Super Notes").exists());
        assert!(pf.join("Keep Me").exists());
        // A second call without a new scan does nothing.
        assert_eq!(svc.remove(&f.id, &[scan.items[0].id.clone()], t.path()).removed, 0);
    }
}
