//! A small crash log. If NEXORA ever stops unexpectedly, the reason is written to `crash.log` in
//! NEXORA's data folder (a Rust panic with its place in the code, or a Windows error code and
//! address), so the cause can be found instead of guessed. It costs nothing while NEXORA runs.

use std::io::Write;

fn log_path() -> std::path::PathBuf {
    nexora_core::data_dir().join("crash.log")
}

/// One line, with the time, at the end of the log. The file is cut when it grows past 64 KB.
pub fn note(line: &str) {
    let _ = std::fs::create_dir_all(nexora_core::data_dir());
    let p = log_path();
    if std::fs::metadata(&p).map(|m| m.len() > 64 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&p);
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "[{}] v{} {}", secs, env!("CARGO_PKG_VERSION"), line);
    }
}

pub fn install() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            String::new()
        };
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        note(&format!("panic in thread '{}' at {}: {}", thread, place, msg));
    }));
    #[cfg(windows)]
    native::install();
}

#[cfg(windows)]
mod native {
    use std::ffi::c_void;

    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        next: *mut ExceptionRecord,
        address: *mut c_void,
        count: u32,
        info: [usize; 15],
    }

    #[repr(C)]
    struct ExceptionPointers {
        record: *const ExceptionRecord,
        context: *const c_void,
    }

    extern "system" {
        fn SetUnhandledExceptionFilter(f: Option<unsafe extern "system" fn(*const ExceptionPointers) -> i32>) -> *mut c_void;
    }

    unsafe extern "system" fn filter(p: *const ExceptionPointers) -> i32 {
        if !p.is_null() && !(*p).record.is_null() {
            let r = &*(*p).record;
            let thread = std::thread::current().name().unwrap_or("?").to_string();
            super::note(&format!("windows error {:#010x} at {:p} in thread '{}'", r.code, r.address, thread));
        }
        0 // EXCEPTION_CONTINUE_SEARCH: Windows carries on as it would have
    }

    pub fn install() {
        // SAFETY: registers a plain callback; it only writes a line to a file.
        unsafe {
            SetUnhandledExceptionFilter(Some(filter));
        }
    }
}
