//! In-app updates from the project's own GitHub releases.
//!
//! * One HTTPS request to the GitHub releases API, only when the user allows it.
//!   Nothing about the PC is sent.
//! * Downloads are only accepted from this repository's release URLs.
//! * The installer is checked against the SHA-256 listed in the same release's
//!   `SHA256SUMS.txt` before it is run. A mismatch deletes the file.
//! * The installer runs with its normal window, so the user sees every step.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const REPO: &str = "ossamamehmood/NEXORA";
const API_LATEST: &str = "https://api.github.com/repos/ossamamehmood/NEXORA/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/ossamamehmood/NEXORA/releases/download/";
/// Installers are a few MB; anything far larger is not ours.
const MAX_INSTALLER_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: String,
    pub page_url: String,
    pub installer_url: String,
    pub installer_size: u64,
    pub sums_url: String,
    pub published_at: String,
    /// True when this copy was installed with NEXORA's setup, so the update can
    /// install quietly in the same folder and restart NEXORA. Portable copies and
    /// MSI installs open the release page instead.
    #[serde(default)]
    pub in_place: bool,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

/// "v2.10.1" -> (2, 10, 1). Pre-release suffixes are ignored.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    let a = it.next()??;
    let b = it.next().unwrap_or(Some(0))?;
    let c = it.next().unwrap_or(Some(0))?;
    Some((a, b, c))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(a), Some(b)) if a > b)
}

/// Only this repository's release downloads are ever fetched. The URL must be
/// exactly `<prefix><tag>/<file>` with plain characters, so encoded tricks such as
/// `%2e%2e` (which URL parsers turn into `..`) or backslashes can never leave
/// this repository.
pub fn trusted_download(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(DOWNLOAD_PREFIX) else { return false };
    let mut parts = rest.split('/');
    let (Some(tag), Some(file), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    let plain = |s: &str| !s.is_empty() && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'));
    plain(tag) && plain(file)
}

/// The download URL belongs to the release of `version` (tag `v<version>`).
fn for_version(url: &str, version: &str) -> bool {
    url.strip_prefix(DOWNLOAD_PREFIX).and_then(|r| r.split('/').next()).map(|t| t.trim_start_matches(['v', 'V']) == version).unwrap_or(false)
}

/// Turns the API response into an update, if it is newer and complete.
pub fn interpret(json: &str, current: &str) -> Result<Option<UpdateInfo>, String> {
    let r: RawRelease = serde_json::from_str(json).map_err(|_| "GitHub sent an unexpected reply.".to_string())?;
    if r.draft || r.prerelease || !is_newer(&r.tag_name, current) {
        return Ok(None);
    }
    let version = r.tag_name.trim_start_matches(['v', 'V']).to_string();
    let setup_name = format!("NEXORA_{}_x64-setup.exe", version);
    let setup = r.assets.iter().find(|a| a.name == setup_name);
    let sums = r.assets.iter().find(|a| a.name == "SHA256SUMS.txt");
    let (Some(setup), Some(sums)) = (setup, sums) else {
        // A release without its installer or checksums isn't offered.
        return Ok(None);
    };
    if !trusted_download(&setup.browser_download_url) || !trusted_download(&sums.browser_download_url) {
        return Err("The update's download link isn't from NEXORA's GitHub releases, so it was ignored.".into());
    }
    Ok(Some(UpdateInfo {
        version,
        current: current.to_string(),
        notes: r.body.unwrap_or_default().chars().take(4000).collect(),
        page_url: if r.html_url.starts_with("https://github.com/ossamamehmood/NEXORA/") { r.html_url } else { format!("https://github.com/{}/releases/latest", REPO) },
        installer_url: setup.browser_download_url.clone(),
        installer_size: setup.size,
        sums_url: sums.browser_download_url.clone(),
        published_at: r.published_at.unwrap_or_default(),
        in_place: false,
    }))
}

/// Finds the expected hash for `file` in a `sha256sum`-style list.
pub fn expected_hash(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut parts = l.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == file && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&format!("NEXORA/{} (update check)", env!("CARGO_PKG_VERSION")))
        .redirects(5)
        .build()
}

/// Asks GitHub for the latest release. `Ok(None)` means you're up to date.
pub fn check(current: &str) -> Result<Option<UpdateInfo>, String> {
    let resp = agent()
        .get(API_LATEST)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(403 | 429, _) => "GitHub is rate-limiting update checks right now. Try again later.".to_string(),
            ureq::Error::Status(404, _) => "No releases are published yet.".to_string(),
            _ => "Couldn't reach GitHub to check for updates. Check your connection.".to_string(),
        })?;
    let body = resp.into_string().map_err(|_| "GitHub's reply couldn't be read.".to_string())?;
    interpret(&body, current).map(|o| {
        o.map(|mut i| {
            i.in_place = installed_with_setup();
            i
        })
    })
}

/// NEXORA's setup leaves `uninstall.exe` next to `nexora.exe`; portable and MSI copies don't.
pub fn installed_with_setup() -> bool {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("uninstall.exe").is_file())).unwrap_or(false)
}

/// Downloads the installer into `dir`, verifies its SHA-256 and returns its path.
/// `progress(done, total)` is called as bytes arrive.
pub fn download(info: &UpdateInfo, dir: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf, String> {
    if !trusted_download(&info.installer_url) || !trusted_download(&info.sums_url) {
        return Err("Refusing to download from outside NEXORA's GitHub releases.".into());
    }
    // Only a newer release, and only that release's own installer and checksums.
    if !is_newer(&info.version, crate::APP_VERSION) || !for_version(&info.installer_url, &info.version) || !for_version(&info.sums_url, &info.version) {
        return Err("That isn't a newer NEXORA release, so nothing was downloaded.".into());
    }
    let file_name = format!("NEXORA_{}_x64-setup.exe", info.version);
    let sums = agent().get(&info.sums_url).call().map_err(|_| "Couldn't download the checksum list.".to_string())?.into_string().map_err(|_| "The checksum list couldn't be read.".to_string())?;
    let expected = expected_hash(&sums, &file_name).ok_or("The release has no checksum for its installer, so it wasn't downloaded.")?;

    std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't create the download folder: {}", e))?;
    let path = dir.join(&file_name);
    let resp = agent().get(&info.installer_url).call().map_err(|_| "The download failed. Check your connection and try again.".to_string())?;
    let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok()).unwrap_or(info.installer_size);
    if total > MAX_INSTALLER_BYTES {
        return Err("The installer is unexpectedly large, so it wasn't downloaded.".into());
    }
    let mut reader = resp.into_reader().take(MAX_INSTALLER_BYTES + 1);
    let mut out = std::fs::File::create(&path).map_err(|e| format!("Couldn't save the installer: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|_| "The download was interrupted.".to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| format!("Couldn't save the installer: {}", e))?;
        done += n as u64;
        if done > MAX_INSTALLER_BYTES {
            drop(out);
            let _ = std::fs::remove_file(&path);
            return Err("The installer is unexpectedly large, so it was discarded.".into());
        }
        progress(done, total.max(done));
    }
    out.flush().ok();
    drop(out);
    let actual = format!("{:x}", hasher.finalize());
    if actual != expected {
        let _ = std::fs::remove_file(&path);
        return Err("The download didn't match its published checksum, so it was deleted and nothing was installed.".into());
    }
    Ok(path)
}

/// Starts the verified installer with its normal window. The caller then exits
/// NEXORA so the installer can replace it.
pub fn launch_installer(path: &Path) -> Result<(), String> {
    let name_ok = path.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("NEXORA_") && n.ends_with("_x64-setup.exe")).unwrap_or(false);
    if !name_ok || !path.is_file() {
        return Err("The installer file is missing.".into());
    }
    // /S: no windows or questions. /UPDATE: keep shortcuts and settings, reuse the
    // install folder recorded by the previous setup. /R: start NEXORA again when done.
    std::process::Command::new(path).args(["/S", "/UPDATE", "/R"]).spawn().map(|_| ()).map_err(|e| format!("Couldn't start the installer: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = r#"{"tag_name":"v2.4.0","body":"Notes","html_url":"https://github.com/ossamamehmood/NEXORA/releases/tag/v2.4.0","draft":false,"prerelease":false,"published_at":"2026-12-10T00:00:00Z","assets":[
        {"name":"NEXORA_2.4.0_x64-setup.exe","browser_download_url":"https://github.com/ossamamehmood/NEXORA/releases/download/v2.4.0/NEXORA_2.4.0_x64-setup.exe","size":3000000},
        {"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/ossamamehmood/NEXORA/releases/download/v2.4.0/SHA256SUMS.txt","size":300}]}"#;

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("v2.10.0", "2.9.9"));
        assert!(is_newer("2.3.0", "2.2.0"));
        assert!(!is_newer("v2.2.0", "2.2.0"));
        assert!(!is_newer("2.1.9", "2.2.0"));
        assert!(!is_newer("garbage", "2.2.0"));
        assert_eq!(parse_version("v3"), Some((3, 0, 0)));
        assert_eq!(parse_version("2.3.0-beta.1"), Some((2, 3, 0)));
    }

    #[test]
    fn offers_only_newer_complete_releases() {
        let u = interpret(RELEASE, "2.3.0").unwrap().unwrap();
        assert_eq!(u.version, "2.4.0");
        assert!(u.installer_url.ends_with("NEXORA_2.4.0_x64-setup.exe"));
        assert!(interpret(RELEASE, "2.4.0").unwrap().is_none(), "same version is not an update");
        let no_sums = RELEASE.replace("SHA256SUMS.txt", "other.txt");
        assert!(interpret(&no_sums, "2.3.0").unwrap().is_none(), "no checksums, no update");
        let pre = RELEASE.replace("\"prerelease\":false", "\"prerelease\":true");
        assert!(interpret(&pre, "2.3.0").unwrap().is_none());
    }

    #[test]
    fn foreign_download_links_are_refused() {
        let evil = RELEASE.replace("https://github.com/ossamamehmood/NEXORA/releases/download/v2.4.0/NEXORA_2.4.0_x64-setup.exe", "https://evil.example/NEXORA_2.4.0_x64-setup.exe");
        assert!(interpret(&evil, "2.3.0").is_err());
        assert!(!trusted_download("https://github.com/someone/NEXORA/releases/download/v1/x.exe"));
        assert!(!trusted_download("https://github.com/ossamamehmood/NEXORA/releases/download/../../x.exe"));
        assert!(trusted_download("https://github.com/ossamamehmood/NEXORA/releases/download/v2.4.0/SHA256SUMS.txt"));
    }

    #[test]
    fn checksum_lines_are_matched_exactly() {
        let sums = format!("{}  NEXORA_2.4.0_x64-setup.exe\n{}  NEXORA_2.4.0_Portable_x64.zip\n", "A".repeat(64), "b".repeat(64));
        assert_eq!(expected_hash(&sums, "NEXORA_2.4.0_x64-setup.exe"), Some("a".repeat(64)));
        assert_eq!(expected_hash(&sums, "NEXORA_2.4.0_x64-setup.ex"), None);
        assert_eq!(expected_hash("short  NEXORA_2.4.0_x64-setup.exe", "NEXORA_2.4.0_x64-setup.exe"), None);
    }

    #[test]
    fn download_urls_cannot_leave_the_repository() {
        let p = DOWNLOAD_PREFIX;
        assert!(trusted_download(&format!("{}v2.9.0/NEXORA_2.9.0_x64-setup.exe", p)));
        for bad in [
            format!("{}%2e%2e/%2e%2e/%2e%2e/%2e%2e/evil/repo/releases/download/v9/NEXORA_9.0.0_x64-setup.exe", p),
            format!("{}v9/..%2fx/NEXORA_9.0.0_x64-setup.exe", p),
            format!("{}v9\\..\\x/NEXORA_9.0.0_x64-setup.exe", p),
            format!("{}v9/NEXORA.exe?x=1", p),
            format!("{}v9/a/b", p),
            "https://github.com/evil/NEXORA/releases/download/v9/NEXORA_9.0.0_x64-setup.exe".to_string(),
        ] {
            assert!(!trusted_download(&bad), "{} must be refused", bad);
        }
    }

    #[test]
    fn download_refuses_older_or_mismatched_releases() {
        let mk = |v: &str, tag: &str| UpdateInfo {
            version: v.into(),
            current: crate::APP_VERSION.into(),
            notes: String::new(),
            page_url: String::new(),
            installer_url: format!("{}{}/NEXORA_{}_x64-setup.exe", DOWNLOAD_PREFIX, tag, v),
            installer_size: 1,
            sums_url: format!("{}{}/SHA256SUMS.txt", DOWNLOAD_PREFIX, tag),
            published_at: String::new(),
            in_place: true,
        };
        let dir = std::env::temp_dir();
        // An older release (rollback) is refused before any network access.
        assert!(download(&mk("1.0.0", "v1.0.0"), &dir, &mut |_, _| {}).is_err());
        // A version that doesn't match its download tag is refused too.
        assert!(download(&mk("99.0.0", "v1.0.0"), &dir, &mut |_, _| {}).is_err());
    }

}
