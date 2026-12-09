//! Deleting or moving exactly the file that was checked.
//!
//! A path can change between a check and the delete: someone who can write to a
//! folder being cleaned could swap a subfolder for a junction right after the
//! check, and a path-based delete would then follow it. So on Windows NEXORA
//! opens the file once (never following a final link), confirms on that open
//! handle where the file really is, that it is a plain file and has no other hard
//! links, and then deletes or renames that same handle. Whatever happens to the
//! path afterwards, only the checked object is touched.

use std::path::Path;

/// Normalised for comparison: `\\?\` dropped, backslashes, no trailing slash, lower case.
fn norm(p: &str) -> String {
    let s = p.strip_prefix("\\\\?\\").unwrap_or(p).replace('/', "\\");
    s.trim_end_matches('\\').to_lowercase()
}

/// `inner` is `root` itself or somewhere below it.
pub fn is_within(inner: &str, root: &str) -> bool {
    let (i, r) = (norm(inner), norm(root));
    !r.is_empty() && (i == r || i.starts_with(&format!("{}\\", r)) || (!cfg!(windows) && i.starts_with(&format!("{}/", r))))
}

/// Deletes `path`, but only if the file it names right now really lies inside
/// `root_real` (an already resolved folder).
pub fn delete_exact(path: &Path, root_real: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let f = win::open_checked(path, root_real, false)?;
        win::dispose(&f)
    }
    #[cfg(not(windows))]
    {
        check_parent(path, root_real)?;
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}

/// Moves `path` to `dest` (a quarantine file), with the same guarantee. Across
/// drives the content is copied from the checked handle and that handle is then
/// deleted, so the copy and the delete are always the same file.
pub fn move_exact(path: &Path, root_real: &Path, dest: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let f = win::open_checked(path, root_real, true)?;
        if win::rename(&f, dest).is_ok() {
            return Ok(());
        }
        // Different drive: copy from the open handle, then delete it.
        let mut src = &f;
        let mut out = std::fs::File::create(dest).map_err(|e| e.to_string())?;
        if let Err(e) = std::io::copy(&mut src, &mut out) {
            drop(out);
            let _ = std::fs::remove_file(dest);
            return Err(e.to_string());
        }
        drop(out);
        win::dispose(&f).inspect_err(|_| {
            let _ = std::fs::remove_file(dest);
        })
    }
    #[cfg(not(windows))]
    {
        check_parent(path, root_real)?;
        if crate::cleaner::move_file(path, dest) {
            Ok(())
        } else {
            Err("couldn't move the file".into())
        }
    }
}

#[cfg(not(windows))]
fn check_parent(path: &Path, root_real: &Path) -> Result<(), String> {
    let parent = path.parent().and_then(|p| p.canonicalize().ok()).ok_or("the folder is gone")?;
    if is_within(&parent.to_string_lossy(), &root_real.to_string_lossy()) {
        Ok(())
    } else {
        Err("resolves outside the cleaning location".into())
    }
}

/// True if any existing folder on the way to `path` (below `stop_at`, if given)
/// is a junction, symbolic link or other reparse point.
pub fn link_in_chain(path: &Path, stop_at: Option<&Path>) -> bool {
    let mut cur = path.parent();
    while let Some(dir) = cur {
        if let Some(stop) = stop_at {
            if norm(&dir.to_string_lossy()) == norm(&stop.to_string_lossy()) {
                break;
            }
        }
        if dir.parent().is_none() {
            break; // the drive root
        }
        if let Ok(m) = std::fs::symlink_metadata(dir) {
            if crate::security::FileFlags::from_metadata(&m).is_link_like() {
                return true;
            }
        }
        cur = dir.parent();
    }
    false
}

#[cfg(windows)]
mod win {
    use super::is_within;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::path::Path;

    type Handle = *mut c_void;
    const DELETE: u32 = 0x0001_0000;
    const FILE_READ_ATTRIBUTES: u32 = 0x0080;
    const GENERIC_READ: u32 = 0x8000_0000;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const SHARE_ALL: u32 = 0x7;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    const FILE_RENAME_INFO_CLASS: i32 = 3;
    const FILE_DISPOSITION_INFO_CLASS: i32 = 4;

    #[repr(C)]
    #[derive(Default)]
    struct ByHandleFileInformation {
        attributes: u32,
        creation: [u32; 2],
        access: [u32; 2],
        write: [u32; 2],
        volume_serial: u32,
        size_high: u32,
        size_low: u32,
        links: u32,
        index_high: u32,
        index_low: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *const c_void, disposition: u32, flags: u32, template: Handle) -> Handle;
        fn GetFinalPathNameByHandleW(h: Handle, buf: *mut u16, len: u32, flags: u32) -> u32;
        fn GetFileInformationByHandle(h: Handle, info: *mut ByHandleFileInformation) -> i32;
        fn SetFileInformationByHandle(h: Handle, class: i32, info: *const c_void, size: u32) -> i32;
    }

    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    /// Opens the file itself (a final link is opened as a link, not followed) and
    /// checks, on the handle, that it's a plain single-link file inside `root_real`.
    pub fn open_checked(path: &Path, root_real: &Path, read: bool) -> Result<std::fs::File, String> {
        let access = DELETE | FILE_READ_ATTRIBUTES | SYNCHRONIZE | if read { GENERIC_READ } else { 0 };
        let name = wide(path);
        // SAFETY: valid NUL-terminated wide string; the handle is owned by the File below.
        let h = unsafe { CreateFileW(name.as_ptr(), access, SHARE_ALL, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, std::ptr::null_mut()) };
        if h.is_null() || h as isize == -1 {
            return Err("in use or not accessible".into());
        }
        // SAFETY: h is a valid, owned file handle.
        let file = unsafe { std::fs::File::from_raw_handle(h as _) };
        let mut info = ByHandleFileInformation::default();
        // SAFETY: valid handle and correctly sized struct.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle() as Handle, &mut info) } == 0 {
            return Err("couldn't read the file's details".into());
        }
        if info.attributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Err("not a regular file".into());
        }
        if info.links != 1 {
            return Err("the file has other hard links, so it's left alone".into());
        }
        let mut buf = vec![0u16; 1024];
        // SAFETY: valid handle and buffer of the stated length.
        let n = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle() as Handle, buf.as_mut_ptr(), buf.len() as u32, 0) } as usize;
        if n == 0 || n >= buf.len() {
            return Err("couldn't confirm where the file is".into());
        }
        let real = String::from_utf16_lossy(&buf[..n]);
        if !is_within(&real, &root_real.to_string_lossy()) {
            return Err("resolves outside the cleaning location".into());
        }
        Ok(file)
    }

    /// Marks the open file for deletion (it goes when the handle closes).
    pub fn dispose(file: &std::fs::File) -> Result<(), String> {
        let delete: u8 = 1;
        // SAFETY: FILE_DISPOSITION_INFO is a single BOOLEAN.
        let ok = unsafe { SetFileInformationByHandle(file.as_raw_handle() as Handle, FILE_DISPOSITION_INFO_CLASS, &delete as *const u8 as *const c_void, 1) };
        if ok == 0 {
            Err("in use or read-only".into())
        } else {
            Ok(())
        }
    }

    /// Renames the open file to `dest` (same drive only).
    pub fn rename(file: &std::fs::File, dest: &Path) -> Result<(), String> {
        let name: Vec<u16> = dest.as_os_str().encode_wide().collect();
        // FILE_RENAME_INFO: flags (4) + padding (4) + RootDirectory (8) + FileNameLength (4) + FileName.
        let header = 20usize;
        let mut buf = vec![0u8; header + name.len() * 2 + 2];
        let len = (name.len() * 2) as u32;
        buf[16..20].copy_from_slice(&len.to_le_bytes());
        for (i, c) in name.iter().enumerate() {
            buf[header + i * 2..header + i * 2 + 2].copy_from_slice(&c.to_le_bytes());
        }
        // SAFETY: buffer laid out as FILE_RENAME_INFO for 64-bit Windows, with
        // ReplaceIfExists = 0 and no root directory handle.
        let ok = unsafe { SetFileInformationByHandle(file.as_raw_handle() as Handle, FILE_RENAME_INFO_CLASS, buf.as_ptr() as *const c_void, buf.len() as u32) };
        if ok == 0 {
            Err("couldn't move the file".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containment_is_by_whole_folder_names() {
        assert!(is_within("\\\\?\\C:\\AMD\\x.tmp", "\\\\?\\C:\\AMD"));
        assert!(is_within("C:\\amd\\Sub\\x.tmp", "\\\\?\\C:\\AMD"));
        assert!(!is_within("C:\\AMDX\\x.tmp", "C:\\AMD"));
        assert!(!is_within("C:\\Users\\A\\canary.txt", "C:\\AMD"));
    }

    #[test]
    fn deletes_only_inside_the_resolved_root() {
        let root = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let f = root.path().join("a.tmp");
        std::fs::write(&f, b"x").unwrap();
        let o = other.path().join("a.tmp");
        std::fs::write(&o, b"x").unwrap();
        let real = root.path().canonicalize().unwrap();
        assert!(delete_exact(&o, &real).is_err(), "a file outside the root is refused");
        assert!(o.exists());
        delete_exact(&f, &real).unwrap();
        assert!(!f.exists());
    }
}
