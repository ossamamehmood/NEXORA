//! A small crash log. If NEXORA ever stops unexpectedly, the reason is written to `crash.log` in
//! NEXORA's data folder (a Rust panic with its place in the code, or a Windows error code and
//! address), so the cause can be found instead of guessed. It costs nothing while NEXORA runs.

#![cfg_attr(not(windows), allow(dead_code))]

use std::io::Write;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// Where the taskbar thread last was and the last window message it handled. Written to the log if it
/// ever faults, so the exact spot can be found.
static STAGE: AtomicU32 = AtomicU32::new(0);
static MSG: AtomicU32 = AtomicU32::new(0);
static DETAIL: AtomicU64 = AtomicU64::new(0);
/// The one thread that may be ended on a fault instead of the whole app (0 = none) and what to run first.
static GUARDED_TID: AtomicU32 = AtomicU32::new(0);
static ON_FAULT: AtomicUsize = AtomicUsize::new(0);

pub fn stage(n: u32) {
    STAGE.store(n, Ordering::Relaxed);
}

/// One more number worth knowing if the thread faults (for example the icon being drawn).
pub fn detail(v: u64) {
    DETAIL.store(v, Ordering::Relaxed);
}

pub fn message(m: u32) {
    MSG.store(m, Ordering::Relaxed);
}

/// If the calling thread hits a Windows fault (an access violation in some system call), only this
/// thread is ended, after `on_fault` ran, and NEXORA itself carries on.
#[cfg(windows)]
pub fn guard_this_thread(on_fault: fn()) {
    ON_FAULT.store(on_fault as usize, Ordering::SeqCst);
    GUARDED_TID.store(native::thread_id(), Ordering::SeqCst);
}

#[cfg(not(windows))]
pub fn guard_this_thread(_on_fault: fn()) {}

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
    use super::*;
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

    #[link(name = "kernel32")]
    extern "system" {
        fn SetUnhandledExceptionFilter(f: Option<unsafe extern "system" fn(*const ExceptionPointers) -> i32>) -> *mut c_void;
        fn GetCurrentThreadId() -> u32;
        fn ExitThread(code: u32) -> !;
        fn GetModuleHandleExW(flags: u32, addr: *const c_void, out: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, buf: *mut u16, len: u32) -> u32;
    }

    pub fn thread_id() -> u32 {
        // SAFETY: plain query.
        unsafe { GetCurrentThreadId() }
    }

    /// "name.dll+0x1234" for an address inside a loaded module.
    unsafe fn module_of(addr: *const c_void) -> String {
        let mut m: *mut c_void = std::ptr::null_mut();
        // FROM_ADDRESS | UNCHANGED_REFCOUNT
        if GetModuleHandleExW(0x4 | 0x2, addr, &mut m) == 0 || m.is_null() {
            return "unknown module".into();
        }
        let mut buf = [0u16; 260];
        let n = GetModuleFileNameW(m, buf.as_mut_ptr(), 260) as usize;
        let path = String::from_utf16_lossy(&buf[..n.min(260)]);
        let name = path.rsplit('\\').next().unwrap_or("?").to_string();
        format!("{}+{:#x}", name, addr as usize - m as usize)
    }

    unsafe extern "system" fn filter(p: *const ExceptionPointers) -> i32 {
        if p.is_null() || (*p).record.is_null() {
            return 0;
        }
        let r = &*(*p).record;
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        let what = if r.code == 0xC000_0005 && r.count >= 2 {
            format!(" ({} address {:#x})", if r.info[0] == 0 { "reading" } else if r.info[0] == 1 { "writing" } else { "running" }, r.info[1])
        } else {
            String::new()
        };
        super::note(&format!(
            "windows error {:#010x}{} at {} in thread '{}', taskbar stage {}, last message {:#x}, detail {:#x}",
            r.code,
            what,
            module_of(r.address),
            thread,
            STAGE.load(Ordering::Relaxed),
            MSG.load(Ordering::Relaxed),
            DETAIL.load(Ordering::Relaxed)
        ));
        let tid = GUARDED_TID.load(Ordering::SeqCst);
        if tid != 0 && tid == GetCurrentThreadId() {
            let f = ON_FAULT.load(Ordering::SeqCst);
            if f != 0 {
                // SAFETY: stored from a plain `fn()` in `guard_this_thread`.
                let f: fn() = std::mem::transmute(f);
                f();
            }
            super::note("only the taskbar thread was ended, NEXORA itself carries on");
            ExitThread(1);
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
