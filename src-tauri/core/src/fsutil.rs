//! Small file-system helpers shared across modules.

use std::fs;
use std::io::Write;
use std::path::Path;

/// Writes `contents` to `path` atomically: write a sibling temp file, flush it to
/// disk, keep the previous version as `.bak`, then rename into place. A crash at
/// any point leaves either the old file or the new one, never a torn write.
pub fn atomic_write(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(contents)?;
        f.sync_all()?;
    }
    if path.exists() {
        let bak = path.with_extension("bak");
        let _ = fs::copy(path, &bak);
    }
    fs::rename(&tmp, path)
}

/// Reads a JSON document written by [`atomic_write`], falling back to the `.bak`
/// copy when the main file is missing or unreadable.
pub fn read_json_with_backup<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let parse = |p: &Path| -> Option<T> {
        let text = fs::read_to_string(p).ok()?;
        serde_json::from_str(&text).ok()
    };
    parse(path).or_else(|| parse(&path.with_extension("bak")))
}

/// Modified time in milliseconds since the Unix epoch (0 when unavailable).
pub fn modified_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_round_trip_and_backup() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("store.json");
        atomic_write(&p, br#"{"a":1}"#).unwrap();
        atomic_write(&p, br#"{"a":2}"#).unwrap();
        let v: serde_json::Value = read_json_with_backup(&p).unwrap();
        assert_eq!(v["a"], 2);
        // Corrupt main file: backup must be used.
        fs::write(&p, b"{not json").unwrap();
        let v: serde_json::Value = read_json_with_backup(&p).unwrap();
        assert_eq!(v["a"], 1);
    }
}
