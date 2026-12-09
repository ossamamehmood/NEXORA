//! Live progress for long Windows tools (DISM, System File Checker, Optimize
//! drives), so time-left estimates follow what the tool itself reports.

use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

fn table() -> &'static Mutex<HashMap<String, f32>> {
    static T: OnceLock<Mutex<HashMap<String, f32>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Records progress (0..=1) for a task. Never goes backwards while the task runs.
pub fn set(task: &str, fraction: f32) {
    if let Ok(mut t) = table().lock() {
        let f = fraction.clamp(0.0, 1.0);
        let e = t.entry(task.to_string()).or_insert(0.0);
        if f > *e {
            *e = f;
        }
    }
}

pub fn get(task: &str) -> Option<f32> {
    table().lock().ok().and_then(|t| t.get(task).copied())
}

pub fn clear(task: &str) {
    if let Ok(mut t) = table().lock() {
        t.remove(task);
    }
}

/// The last percentage in a chunk of tool output: "[====  42.5%  ]",
/// "Verification 63% complete.", "Retrim: 10% complete...".
pub fn last_percent(text: &str) -> Option<f32> {
    let b = text.as_bytes();
    let mut found = None;
    for (i, &c) in b.iter().enumerate() {
        if c != b'%' {
            continue;
        }
        let mut j = i;
        while j > 0 && (b[j - 1].is_ascii_digit() || b[j - 1] == b'.' || b[j - 1] == b',') {
            j -= 1;
        }
        if j < i {
            if let Ok(v) = text[j..i].replace(',', ".").parse::<f32>() {
                if (0.0..=100.0).contains(&v) {
                    found = Some(v / 100.0);
                }
            }
        }
    }
    found
}

/// Runs a tool, reading its output as it comes and turning reported percentages
/// into progress between `from` and `to`. Output from SFC is UTF-16 when piped,
/// so NUL bytes are dropped before parsing. Returns (success, all output).
pub fn run_streaming(mut cmd: Command, task: &str, from: f32, to: f32, mut map: impl FnMut(&str, f32) -> Option<f32>) -> std::io::Result<(bool, String)> {
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut out = child.stdout.take().ok_or_else(|| std::io::Error::other("no output"))?;
    let mut all = String::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = out.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let clean: Vec<u8> = buf[..n].iter().copied().filter(|&c| c != 0).collect();
        let chunk = String::from_utf8_lossy(&clean).to_string();
        for piece in chunk.split(['\r', '\n']) {
            if let Some(p) = last_percent(piece) {
                if let Some(f) = map(piece, p) {
                    set(task, from + (to - from) * f);
                }
            }
        }
        if all.len() < 64 * 1024 {
            all.push_str(&chunk);
        }
    }
    let ok = child.wait()?.success();
    Ok((ok, all))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tool_percentages() {
        assert_eq!(last_percent("[==========                 18.3%                          ]"), Some(0.183));
        assert_eq!(last_percent("Verification 63% complete."), Some(0.63));
        assert_eq!(last_percent("Retrim:  10% complete..."), Some(0.10));
        assert_eq!(last_percent("no numbers here"), None);
        assert_eq!(last_percent("weird 250%"), None);
    }

    #[test]
    fn progress_never_goes_back() {
        set("t_test", 0.5);
        set("t_test", 0.2);
        assert_eq!(get("t_test"), Some(0.5));
        clear("t_test");
        assert_eq!(get("t_test"), None);
    }
}
