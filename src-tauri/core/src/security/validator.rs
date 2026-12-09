//! Path safety rules. Every destructive file operation in NEXORA passes through
//! [`SecurityValidator::validate_target_path`] immediately before it runs.
//!
//! The rules are deny-by-default for anything that looks like the operating
//! system, installed programs, personal files or secrets. Protected roots come
//! from the running Windows installation (`%SystemRoot%`, `%ProgramFiles%`,
//! known folders) so a system installed on `D:` is protected the same way.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ValidationResult {
    Safe,
    Blocked(String),
}

impl ValidationResult {
    pub fn is_safe(&self) -> bool {
        matches!(self, ValidationResult::Safe)
    }
}

/// Windows locations resolved once per process.
#[derive(Debug, Clone)]
pub struct WinRoots {
    /// e.g. `C:\WINDOWS`
    pub windir: String,
    /// `C:\PROGRAM FILES`, `C:\PROGRAM FILES (X86)`, ...
    pub program_files: Vec<String>,
    /// `C:\PROGRAMDATA`
    pub program_data: String,
    /// Known personal folders, including redirected ones (`D:\DOCS`).
    pub personal: Vec<String>,
    /// NEXORA's own data directory (quarantine lives here).
    pub nexora_data: String,
}

impl WinRoots {
    pub fn detect() -> Self {
        let env = |k: &str, d: &str| normalize(&std::env::var(k).unwrap_or_else(|_| d.to_string())).unwrap_or_else(|| d.to_uppercase());
        let windir = normalize(&crate::platform::windows_dir()).unwrap_or_else(|| "C:\\WINDOWS".into());
        // Windows' own answer first; environment values are only added (never
        // trusted alone), so a changed variable can only protect more, never less.
        let known = |k| normalize(&crate::platform::known_folder(k));
        let mut program_files: Vec<String> = [known(crate::platform::Known::ProgramFiles), known(crate::platform::Known::ProgramFilesX86)].into_iter().flatten().collect();
        program_files.extend([
            env("ProgramFiles", "C:\\Program Files"),
            env("ProgramFiles(x86)", "C:\\Program Files (x86)"),
            env("ProgramW6432", "C:\\Program Files"),
        ]);
        program_files.sort();
        program_files.dedup();
        let program_data = known(crate::platform::Known::ProgramData).unwrap_or_else(|| env("ProgramData", "C:\\ProgramData"));
        let mut personal = Vec::new();
        for d in [
            dirs::document_dir(),
            dirs::desktop_dir(),
            dirs::picture_dir(),
            dirs::video_dir(),
            dirs::audio_dir(),
            dirs::download_dir(),
            dirs::public_dir(),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(n) = normalize(&d.to_string_lossy()) {
                personal.push(n);
            }
        }
        let nexora_data = normalize(&crate::data_dir().to_string_lossy()).unwrap_or_default();
        Self { windir, program_files, program_data, personal, nexora_data }
    }

    /// Fixed roots for unit tests.
    pub fn for_tests() -> Self {
        Self {
            windir: "C:\\WINDOWS".into(),
            program_files: vec!["C:\\PROGRAM FILES".into(), "C:\\PROGRAM FILES (X86)".into()],
            program_data: "C:\\PROGRAMDATA".into(),
            personal: vec!["D:\\MY DOCS".into()],
            nexora_data: "C:\\USERS\\U\\APPDATA\\LOCAL\\NEXORA".into(),
        }
    }
}

fn roots() -> &'static WinRoots {
    static ROOTS: OnceLock<WinRoots> = OnceLock::new();
    ROOTS.get_or_init(WinRoots::detect)
}

/// Normalizes a Windows path for comparison: forward slashes become
/// backslashes, the `\\?\` prefix is removed, trailing separators are trimmed
/// and the result is upper-cased. Returns `None` for paths NEXORA refuses to
/// reason about at all (UNC/network shares, device namespaces, relative paths).
pub fn normalize(raw: &str) -> Option<String> {
    let mut s = raw.trim().replace('/', "\\");
    if s.is_empty() {
        return None;
    }
    let upper_probe = s.to_uppercase();
    if upper_probe.starts_with("\\\\?\\UNC\\") || upper_probe.starts_with("\\\\.\\") {
        return None;
    }
    if upper_probe.starts_with("\\\\?\\") {
        s = s[4..].to_string();
    }
    if s.starts_with("\\\\") {
        return None; // network share
    }
    let bytes = s.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' {
        return None; // not an absolute drive path
    }
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    // Collapse duplicate separators.
    while s.contains("\\\\") {
        s = s.replace("\\\\", "\\");
    }
    Some(s.to_uppercase())
}

/// The last line of defence, checked right before anything is deleted or moved to
/// the Recycle Bin, whatever feature asked: Windows' own folders, boot and paging
/// files, drive roots and the top of the main folders are never touched.
pub fn hard_floor(path: &Path) -> Result<(), String> {
    let raw = path.to_string_lossy();
    if raw.contains('*') || raw.contains('?') {
        return Err("wildcards are never accepted".into());
    }
    let Some(p) = normalize(&raw) else {
        // Not a local drive path: only allowed off Windows (tests, Linux dev).
        return if cfg!(windows) { Err("not a local drive path".into()) } else { Ok(()) };
    };
    if p.len() <= 3 {
        return Err("a drive root".into());
    }
    let rest = &p[3..]; // after "C:\"
    // Windows ignores trailing dots and spaces in folder names and resolves "..",
    // so "C:\Windows.\System32" or "C:\Temp\..\Windows" would slip past the
    // name checks below. Such paths never come from NEXORA's own scans.
    if rest.split('\\').any(|c| c == ".." || c == "." || (c.len() > 1 && (c.ends_with('.') || c.ends_with(' ')))) {
        return Err("an unusual path form".into());
    }
    const NEVER_UNDER: &[&str] = &[
        "WINDOWS\\SYSTEM32", "WINDOWS\\SYSWOW64", "WINDOWS\\WINSXS", "WINDOWS\\BOOT", "WINDOWS\\SYSTEM", "WINDOWS\\SERVICING",
        "WINDOWS\\ASSEMBLY", "WINDOWS\\MICROSOFT.NET", "WINDOWS\\FONTS", "WINDOWS\\INF", "WINDOWS\\SYSTEMAPPS", "WINDOWS\\SYSTEMRESOURCES",
        "WINDOWS\\IMMERSIVECONTROLPANEL", "WINDOWS\\SHELLEXPERIENCES", "WINDOWS\\GLOBALIZATION", "WINDOWS\\REGISTRATION",
        "SYSTEM VOLUME INFORMATION", "$RECYCLE.BIN", "BOOT", "EFI", "RECOVERY", "$WINDOWS.~BT", "$WINDOWS.~WS", "$WINREAGENT",
    ];
    for n in NEVER_UNDER {
        if rest == *n || rest.starts_with(&format!("{}\\", n)) {
            return Err(format!("inside a protected Windows folder ({})", n));
        }
    }
    const NEVER_EXACT: &[&str] = &[
        "WINDOWS", "PROGRAM FILES", "PROGRAM FILES (X86)", "PROGRAMDATA", "USERS", "USERS\\PUBLIC", "USERS\\DEFAULT", "WINDOWS\\TEMP",
        "BOOTMGR", "BOOTNXT", "PAGEFILE.SYS", "HIBERFIL.SYS", "SWAPFILE.SYS", "DUMPSTACK.LOG", "DUMPSTACK.LOG.TMP",
    ];
    if NEVER_EXACT.contains(&rest) {
        return Err("a core Windows file or folder".into());
    }
    // A user's profile folder itself (C:\Users\Name) and its AppData roots.
    let parts: Vec<&str> = rest.split('\\').collect();
    if parts.first() == Some(&"USERS") && (parts.len() == 2 || (parts.len() == 3 && parts[2] == "APPDATA") || (parts.len() == 4 && parts[2] == "APPDATA")) {
        return Err("a user profile folder".into());
    }
    Ok(())
}

fn under(path: &str, root: &str) -> bool {
    !root.is_empty() && (path == root || (path.starts_with(root) && path.as_bytes().get(root.len()) == Some(&b'\\')))
}

const PERSONAL_FOLDER_NAMES: &[&str] = &[
    "DOCUMENTS", "DESKTOP", "PICTURES", "VIDEOS", "MUSIC", "DOWNLOADS", "SAVED GAMES",
    "CONTACTS", "FAVORITES", "LINKS", "SEARCHES", "3D OBJECTS",
];
const PERSONAL_FOLDER_PREFIXES: &[&str] = &["ONEDRIVE", "DROPBOX", "GOOGLE DRIVE", "ICLOUD", "BOX SYNC", "MEGA"];
const SECRET_DIR_NAMES: &[&str] = &[".SSH", ".GNUPG", ".GIT", ".AWS", ".AZURE", ".KUBE", ".DOCKER"];
const TOP_LEVEL_SYSTEM: &[&str] = &[
    "BOOT", "EFI", "RECOVERY", "SYSTEM VOLUME INFORMATION", "$RECYCLE.BIN", "$WINDOWS.~BT",
    "$WINDOWS.~WS", "$WINREAGENT", "WINDOWS.OLD", "CONFIG.MSI", "MSOCACHE", "PERFLOGS",
];
/// Exact file names (upper-case) that hold credentials, browser profiles or OS state.
const PROTECTED_FILE_NAMES: &[&str] = &[
    "LOGIN DATA", "LOGIN DATA FOR ACCOUNT", "COOKIES", "WEB DATA", "LOCAL STATE", "BOOKMARKS",
    "PREFERENCES", "SECURE PREFERENCES", "HISTORY", "FAVICONS", "TOP SITES", "SHORTCUTS",
    "KEY3.DB", "KEY4.DB", "LOGINS.JSON", "COOKIES.SQLITE", "PLACES.SQLITE", "CERT9.DB",
    "FORMHISTORY.SQLITE", "PERMISSIONS.SQLITE", "NTUSER.DAT", "NTUSER.INI", "USRCLASS.DAT",
    "PAGEFILE.SYS", "SWAPFILE.SYS", "HIBERFIL.SYS", "WALLET.DAT", "ID_RSA", "ID_ED25519",
    "ID_ECDSA", "ID_DSA", "DESKTOP.INI",
];
/// Extensions that are never junk, whatever folder they sit in.
const PROTECTED_EXTENSIONS: &[&str] = &[
    "KDBX", "KDB", "PST", "OST", "PFX", "P12", "PEM", "KEY", "PPK", "OVPN", "GPG", "ASC",
    "VHD", "VHDX", "VMDK", "VDI", "QCOW2", "SYS", "WIM", "ESD", "LNK", "URL",
];

pub struct SecurityValidator;

impl SecurityValidator {
    /// Checks a path against every NEXORA protection rule for the running system.
    pub fn validate_target_path(path: &Path) -> ValidationResult {
        #[cfg(windows)]
        {
            Self::validate_windows(&path.to_string_lossy(), roots())
        }
        #[cfg(not(windows))]
        {
            let _ = roots;
            Self::validate_posix(path)
        }
    }

    /// Rules for a file the user explicitly picked (for example a duplicate copy
    /// sent to the Recycle Bin). Personal folders are allowed; the system,
    /// programs, secrets and NEXORA's own data stay protected.
    pub fn validate_user_file(path: &Path) -> ValidationResult {
        #[cfg(windows)]
        {
            Self::validate_windows_opts(&path.to_string_lossy(), roots(), true)
        }
        #[cfg(not(windows))]
        {
            Self::validate_posix(path)
        }
    }

    /// Windows rules, testable on any platform with injected roots.
    pub fn validate_windows(raw: &str, roots: &WinRoots) -> ValidationResult {
        Self::validate_windows_opts(raw, roots, false)
    }

    pub fn validate_windows_opts(raw: &str, roots: &WinRoots, allow_personal: bool) -> ValidationResult {
        use ValidationResult::Blocked;
        if raw.trim().is_empty() {
            return Blocked("Path is empty".into());
        }
        let p = match normalize(raw) {
            Some(p) => p,
            None => return Blocked("Only local absolute drive paths can be cleaned (no network, device or relative paths)".into()),
        };
        let comps: Vec<&str> = p.split('\\').collect();
        if comps.iter().any(|c| *c == ".." || *c == ".") {
            return Blocked("Path traversal ('..') is prohibited".into());
        }
        if comps.iter().skip(1).any(|c| c.contains(':')) {
            return Blocked("Alternate data streams are not cleanable".into());
        }
        if comps.len() <= 1 || (comps.len() == 2 && comps[1].is_empty()) {
            return Blocked("Root drive modification is strictly prohibited".into());
        }
        if TOP_LEVEL_SYSTEM.contains(&comps[1]) {
            return Blocked(format!("Protected system folder '{}'", comps[1]));
        }

        // Windows directory: only a few well-known junk areas are allowed.
        if under(&p, &roots.windir) {
            let allowed = ["TEMP", "SOFTWAREDISTRIBUTION\\DOWNLOAD", "LOGS\\CBS", "LOGS\\DISM", "LOGS\\WINDOWSUPDATE"];
            let ok = allowed.iter().any(|a| {
                let sub = format!("{}\\{}", roots.windir, a);
                under(&p, &sub) && p != sub
            });
            if !ok {
                return Blocked("The Windows system directory is protected".into());
            }
        }
        for pf in &roots.program_files {
            if under(&p, pf) {
                return Blocked("Installed program folders are protected".into());
            }
        }
        if under(&p, &roots.program_data) {
            let allowed = ["MICROSOFT\\WINDOWS\\WER\\REPORTARCHIVE", "MICROSOFT\\WINDOWS\\WER\\REPORTQUEUE"];
            let ok = allowed.iter().any(|a| {
                let sub = format!("{}\\{}", roots.program_data, a);
                under(&p, &sub) && p != sub
            });
            if !ok {
                return Blocked("ProgramData is protected".into());
            }
        }
        if under(&p, &roots.nexora_data) {
            return Blocked("NEXORA's own data and quarantine are managed separately".into());
        }
        for personal in roots.personal.iter().filter(|_| !allow_personal) {
            if under(&p, personal) {
                return Blocked("Personal folders are protected".into());
            }
        }
        if comps.len() >= 3 && comps[1] == "USERS" {
            let profile = comps[2];
            if ["DEFAULT", "DEFAULT USER", "PUBLIC", "ALL USERS"].contains(&profile) {
                return Blocked(format!("Shared profile '{}' is protected", profile));
            }
        }
        let in_appdata = comps.contains(&"APPDATA");
        if !in_appdata && !allow_personal {
            for c in &comps[1..] {
                if PERSONAL_FOLDER_NAMES.contains(c) || PERSONAL_FOLDER_PREFIXES.iter().any(|pre| c.starts_with(pre)) {
                    return Blocked(format!("User personal folder '{}' is protected", c));
                }
            }
        }
        for c in &comps[1..] {
            if SECRET_DIR_NAMES.contains(c) {
                return Blocked(format!("Credential/repository folder '{}' is protected", c));
            }
        }

        let file = comps.last().copied().unwrap_or("");
        let base = file
            .trim_end_matches("-JOURNAL")
            .trim_end_matches("-WAL")
            .trim_end_matches("-SHM");
        if PROTECTED_FILE_NAMES.contains(&base) || base.starts_with("NTUSER.DAT") || base.starts_with("USRCLASS.DAT") {
            return Blocked("Credential, browser profile or system state file is protected".into());
        }
        if let Some(ext) = file.rsplit_once('.').map(|(_, e)| e) {
            if PROTECTED_EXTENSIONS.contains(&ext) {
                return Blocked(format!("Files of type .{} are never treated as junk", ext.to_lowercase()));
            }
        }
        ValidationResult::Safe
    }

    /// Non-Windows rules (used by tests and CI on Linux).
    #[cfg(not(windows))]
    pub fn validate_posix(path: &Path) -> ValidationResult {
        use ValidationResult::Blocked;
        let s = path.to_string_lossy();
        if s.trim().is_empty() {
            return Blocked("Path is empty".into());
        }
        if !path.is_absolute() {
            return Blocked("Relative paths are not allowed".into());
        }
        if path.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::CurDir)) {
            return Blocked("Path traversal ('..') is prohibited".into());
        }
        if s == "/" {
            return Blocked("Root modification is strictly prohibited".into());
        }
        for pre in ["/bin", "/boot", "/dev", "/etc", "/lib", "/lib64", "/proc", "/sbin", "/sys", "/usr", "/var/lib", "/root/.ssh"] {
            if s == pre || s.starts_with(&format!("{}/", pre)) {
                return Blocked(format!("System path '{}' is protected", pre));
            }
        }
        ValidationResult::Safe
    }

    /// Back-compat helper: true for symlinks, junctions and other reparse points.
    pub fn is_reparse_point_or_symlink(path: &Path) -> bool {
        std::fs::symlink_metadata(path)
            .map(|m| FileFlags::from_metadata(&m).is_link_like())
            .unwrap_or(false)
    }
}

/// File attributes relevant to safety decisions.
#[derive(Debug, Clone, Copy, Default)]
pub struct FileFlags {
    pub symlink: bool,
    pub reparse: bool,
    pub cloud_placeholder: bool,
    pub system: bool,
    pub readonly: bool,
}

impl FileFlags {
    pub fn from_metadata(meta: &std::fs::Metadata) -> Self {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const READONLY: u32 = 0x1;
            const SYSTEM: u32 = 0x4;
            const REPARSE: u32 = 0x400;
            const OFFLINE: u32 = 0x1000;
            const RECALL_ON_OPEN: u32 = 0x40000;
            const RECALL_ON_DATA_ACCESS: u32 = 0x400000;
            let a = meta.file_attributes();
            FileFlags {
                symlink: meta.file_type().is_symlink(),
                reparse: a & REPARSE != 0,
                cloud_placeholder: a & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0,
                system: a & SYSTEM != 0,
                readonly: a & READONLY != 0,
            }
        }
        #[cfg(not(windows))]
        {
            FileFlags {
                symlink: meta.file_type().is_symlink(),
                readonly: meta.permissions().readonly(),
                ..Default::default()
            }
        }
    }

    pub fn is_link_like(&self) -> bool {
        self.symlink || self.reparse
    }

    /// Whether a file with these flags may ever be cleaned.
    pub fn cleanable(&self) -> bool {
        !(self.symlink || self.reparse || self.cloud_placeholder || self.system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(p: &str) -> ValidationResult {
        SecurityValidator::validate_windows(p, &WinRoots::for_tests())
    }
    fn blocked(p: &str) -> bool {
        !v(p).is_safe()
    }

    #[test]
    fn normalize_handles_prefixes_and_slashes() {
        assert_eq!(normalize("c:/Users/A/AppData/").as_deref(), Some("C:\\USERS\\A\\APPDATA"));
        assert_eq!(normalize("\\\\?\\C:\\Temp").as_deref(), Some("C:\\TEMP"));
        assert_eq!(normalize("\\\\server\\share\\x"), None);
        assert_eq!(normalize("\\\\?\\UNC\\server\\share"), None);
        assert_eq!(normalize("\\\\.\\PhysicalDrive0"), None);
        assert_eq!(normalize("relative\\path"), None);
        assert_eq!(normalize("C:\\a\\\\b").as_deref(), Some("C:\\A\\B"));
    }

    #[test]
    fn blocks_every_drive_root_and_top_level_system_folders() {
        for p in ["C:\\", "D:\\", "z:/", "C:", "C:\\Boot\\bcd", "D:\\System Volume Information\\x", "C:\\$Recycle.Bin\\S-1\\a", "C:\\Windows.old\\x", "E:\\EFI\\Microsoft"] {
            assert!(blocked(p), "{p} must be blocked");
        }
    }

    #[test]
    fn windows_dir_only_allows_known_junk_areas() {
        assert!(blocked("C:\\Windows\\System32\\calc.exe"));
        assert!(blocked("C:\\Windows\\SysWOW64\\a.dll"));
        assert!(blocked("C:\\Windows\\WinSxS\\x"));
        assert!(blocked("C:\\Windows\\Temp")); // the folder itself
        assert!(blocked("C:\\Windows\\explorer.exe"));
        assert!(blocked("C:\\Windows\\TempX\\a.tmp")); // prefix trick
        assert!(v("C:\\Windows\\Temp\\setup123.tmp").is_safe());
        assert!(v("C:\\Windows\\SoftwareDistribution\\Download\\abc\\x.cab").is_safe());
        assert!(v("C:\\Windows\\Logs\\CBS\\CbsPersist_1.cab").is_safe());
    }

    #[test]
    fn blocks_program_files_and_programdata() {
        assert!(blocked("C:\\Program Files\\Common Files\\x.dll"));
        assert!(blocked("C:\\Program Files (x86)\\Steam\\steam.exe"));
        assert!(blocked("C:\\ProgramData\\Microsoft\\Windows Defender\\x"));
        assert!(v("C:\\ProgramData\\Microsoft\\Windows\\WER\\ReportArchive\\a\\Report.wer").is_safe());
    }

    #[test]
    fn blocks_personal_folders_including_redirected() {
        for p in [
            "C:\\Users\\User\\Documents\\Financial.xlsx",
            "C:\\Users\\User\\Desktop\\Important.pdf",
            "C:\\Users\\User\\Pictures\\Family.png",
            "C:\\Users\\User\\Downloads\\setup.tmp",
            "C:\\Users\\User\\OneDrive - Contoso\\a.tmp",
            "C:\\Users\\User\\Saved Games\\x.sav",
            "D:\\My Docs\\notes.tmp",
            "C:\\Users\\Public\\x.tmp",
            "C:\\Users\\Default\\AppData\\Local\\Temp\\a.tmp",
        ] {
            assert!(blocked(p), "{p} must be blocked");
        }
    }

    #[test]
    fn appdata_named_like_personal_folder_is_still_cleanable() {
        assert!(v("C:\\Users\\U\\AppData\\Local\\Temp\\Downloads\\a.tmp").is_safe());
    }

    #[test]
    fn blocks_secrets_and_browser_profiles() {
        for p in [
            "C:\\Users\\U\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Login Data",
            "C:\\Users\\U\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Login Data-journal",
            "C:\\Users\\U\\AppData\\Local\\Microsoft\\Edge\\User Data\\Default\\Network\\Cookies",
            "C:\\Users\\U\\AppData\\Roaming\\Mozilla\\Firefox\\Profiles\\x\\key4.db",
            "C:\\Users\\U\\AppData\\Local\\Temp\\vault.kdbx",
            "C:\\Users\\U\\AppData\\Local\\Temp\\mail.pst",
            "C:\\Users\\U\\.ssh\\known_hosts",
            "C:\\Users\\U\\AppData\\Local\\Temp\\repo\\.git\\index",
            "C:\\Users\\U\\NTUSER.DAT",
            "C:\\Users\\U\\AppData\\Local\\Microsoft\\Windows\\UsrClass.dat.LOG1",
            "C:\\pagefile.sys",
            "C:\\hiberfil.sys",
            "C:\\Users\\U\\AppData\\Local\\Temp\\disk.vhdx",
        ] {
            assert!(blocked(p), "{p} must be blocked");
        }
    }

    #[test]
    fn blocks_traversal_streams_and_network() {
        assert!(blocked("C:\\Users\\U\\AppData\\Local\\Temp\\..\\..\\Documents"));
        assert!(blocked("C:\\Users\\U\\AppData\\Local\\Temp\\a.tmp:secret"));
        assert!(blocked("\\\\nas\\share\\a.tmp"));
        assert!(blocked(""));
        assert!(blocked("   "));
    }

    #[test]
    fn user_file_mode_allows_personal_but_not_system() {
        let r = WinRoots::for_tests();
        let u = |p: &str| SecurityValidator::validate_windows_opts(p, &r, true).is_safe();
        assert!(u("C:\\Users\\U\\Downloads\\setup (1).exe"));
        assert!(u("D:\\My Docs\\copy.jpg"));
        assert!(!u("C:\\Windows\\System32\\a.dll"));
        assert!(!u("C:\\Program Files\\App\\a.exe"));
        assert!(!u("C:\\Users\\U\\Documents\\vault.kdbx"));
        assert!(!u("C:\\Users\\Public\\x.jpg"));
    }

    #[test]
    fn blocks_nexora_own_data() {
        assert!(blocked("C:\\Users\\U\\AppData\\Local\\NEXORA\\Quarantine\\x.bin"));
    }

    #[test]
    fn hard_floor_protects_windows_core() {
        if !cfg!(windows) {
            // normalize() only understands drive paths; the rules are the same on every OS.
        }
        let no = |p: &str| hard_floor(Path::new(p)).is_err();
        for p in [
            "C:\\", "D:\\", "C:\\Windows", "C:\\Windows\\System32\\drivers\\etc\\hosts", "c:/windows/winsxs/x.dll", "C:\\pagefile.sys",
            "C:\\Program Files", "C:\\ProgramData", "C:\\Users", "C:\\Users\\Sam", "C:\\Users\\Sam\\AppData\\Local", "C:\\Boot\\BCD",
            "C:\\System Volume Information\\x", "C:\\$Recycle.Bin\\S-1", "C:\\Windows\\Fonts\\arial.ttf", "C:\\Temp\\*.log",
        ] {
            assert!(no(p), "{} must be refused", p);
        }
        for p in [
            "C:\\Windows\\Temp\\a.tmp", "C:\\Users\\Sam\\AppData\\Local\\Temp\\x.tmp", "C:\\Users\\Sam\\Downloads\\dup.zip",
            "C:\\Program Files\\OldApp", "D:\\Games\\copy.iso",
        ] {
            assert!(!no(p), "{} should be allowed by the floor", p);
        }
    }

    #[test]
    fn allows_real_junk() {
        for p in [
            "C:\\Users\\U\\AppData\\Local\\Temp\\sample_cache.tmp",
            "C:\\Users\\U\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache\\Cache_Data\\f_000001",
            "C:\\Users\\U\\AppData\\Local\\D3DSCache\\abc\\x.idx",
            "C:\\Users\\U\\AppData\\Local\\CrashDumps\\app.exe.123.dmp",
            "D:\\Users\\U\\AppData\\Local\\Temp\\x.log",
        ] {
            assert!(v(p).is_safe(), "{p} should be cleanable: {:?}", v(p));
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn posix_rules() {
        use std::path::Path;
        assert!(!SecurityValidator::validate_target_path(Path::new("/")).is_safe());
        assert!(!SecurityValidator::validate_target_path(Path::new("/etc/passwd")).is_safe());
        assert!(!SecurityValidator::validate_target_path(Path::new("relative")).is_safe());
        assert!(!SecurityValidator::validate_target_path(Path::new("/tmp/../etc")).is_safe());
        assert!(SecurityValidator::validate_target_path(Path::new("/tmp/x.tmp")).is_safe());
    }
}
