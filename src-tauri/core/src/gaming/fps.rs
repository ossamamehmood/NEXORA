//! Measured FPS: records real frame times from a running game with Microsoft's
//! open-source PresentMon (MIT, bundled and hash-checked), so Game Mode's effect
//! is shown with numbers from the user's own PC instead of promised.
//!
//! PresentMon reads Windows' own graphics events (ETW). It never injects into
//! the game, so it is safe with anti-cheat. Windows only allows it with
//! administrator rights.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::fsutil::{atomic_write, read_json_with_backup};

/// SHA-256 of the bundled PresentMon-2.6.0-x64.exe (from GameTechDev/PresentMon
/// v2.6.0). NEXORA refuses to run any other file.
pub const PRESENTMON_SHA256: &str = "b2a706bc6ad475749e3b7e3409263aa1e6906d45bdcf993f6dbc0f660188f1af";
pub const PRESENTMON_VERSION: &str = "2.6.0";
const MAX_SAVED: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FrameStats {
    pub frames: u32,
    pub seconds: f64,
    pub avg_fps: f64,
    /// 1% low: average FPS of the slowest 1% of frames.
    pub low1_fps: f64,
    pub median_ms: f64,
    pub p99_ms: f64,
    /// Frames that took more than twice the typical frame and longer than 1/60 s.
    pub hitches: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measurement {
    pub id: String,
    pub game: String,
    pub executable: String,
    pub taken_at: String,
    pub game_mode: bool,
    pub preset: Option<String>,
    pub stats: FrameStats,
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Frame-time statistics from a PresentMon CSV. Works with v1 (`msBetweenPresents`)
/// and v2 (`MsBetweenPresents` / `FrameTime`) columns. Rows for other processes are ignored.
pub fn stats_from_csv(csv: &str, process_id: Option<u32>) -> Option<FrameStats> {
    let mut lines = csv.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines.next()?.split(',').map(|h| h.trim().to_ascii_lowercase()).collect();
    let col = |names: &[&str]| names.iter().find_map(|n| header.iter().position(|h| h == n));
    let ft = col(&["msbetweenpresents", "frametime"])?;
    let pid_col = col(&["processid"]);
    let dropped_col = col(&["dropped"]);
    let mut times: Vec<f64> = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != header.len() {
            continue;
        }
        if let (Some(want), Some(c)) = (process_id, pid_col) {
            if f[c].trim().parse::<u32>().ok() != Some(want) {
                continue;
            }
        }
        if let Some(c) = dropped_col {
            if f[c].trim() == "1" {
                continue;
            }
        }
        if let Ok(ms) = f[ft].trim().parse::<f64>() {
            // Ignore nonsense values (first frame, paused game, loading screens > 1 s).
            if ms > 0.05 && ms < 1000.0 {
                times.push(ms);
            }
        }
    }
    if times.len() < 30 {
        return None;
    }
    let total_ms: f64 = times.iter().sum();
    let mut sorted = times.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = percentile(&sorted, 0.5);
    let p99 = percentile(&sorted, 0.99);
    let limit = (median * 2.0).max(1000.0 / 60.0);
    let hitches = times.iter().filter(|t| **t > limit).count() as u32;
    let worst_n = ((sorted.len() as f64) * 0.01).ceil().max(1.0) as usize;
    let worst_avg = sorted.iter().rev().take(worst_n).sum::<f64>() / worst_n as f64;
    let round1 = |v: f64| (v * 10.0).round() / 10.0;
    Some(FrameStats {
        frames: times.len() as u32,
        seconds: round1(total_ms / 1000.0),
        avg_fps: round1(times.len() as f64 * 1000.0 / total_ms),
        low1_fps: round1(1000.0 / worst_avg),
        median_ms: (median * 100.0).round() / 100.0,
        p99_ms: (p99 * 100.0).round() / 100.0,
        hitches,
    })
}

pub fn sha256_file(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().iter().map(|b| format!("{:02x}", b)).collect())
}

/// Checks the bundled PresentMon before it is ever run.
pub fn verify_presentmon(path: &Path) -> Result<(), String> {
    match sha256_file(path) {
        None => Err("The FPS meter (PresentMon) is missing from this copy of NEXORA. Reinstall NEXORA to get it back.".into()),
        Some(h) if h == PRESENTMON_SHA256 => Ok(()),
        Some(_) => Err("The FPS meter file doesn't match the one NEXORA ships, so it wasn't run. Reinstall NEXORA.".into()),
    }
}

/// Records `seconds` of frames from process `pid` after `delay` seconds, into `out`.
pub fn capture(presentmon: &Path, pid: u32, delay: u32, seconds: u32, out: &Path, elevated: bool) -> Result<(), String> {
    verify_presentmon(presentmon)?;
    let _ = std::fs::remove_file(out);
    // PresentMon's own messages go to a small log file next to the CSV, so a failure
    // can be explained with what it really said (and can never block on a full pipe).
    let log_path = out.with_extension("log");
    let log_file = std::fs::File::create(&log_path).ok();
    let session = format!("NEXORA_FPS_{}", std::process::id());
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(presentmon);
    cmd.args([
        "--process_id",
        &pid.to_string(),
        "--output_file",
        &out.to_string_lossy(),
        "--delay",
        &delay.to_string(),
        "--timed",
        &seconds.to_string(),
        "--terminate_after_timed",
        "--terminate_on_proc_exit",
        "--session_name",
        &session,
        "--v1_metrics",
        "--no_console_stats",
    ]);
    match log_file.and_then(|f| f.try_clone().ok().map(|c| (f, c))) {
        Some((a, b)) => {
            cmd.stdout(std::process::Stdio::from(a)).stderr(std::process::Stdio::from(b));
        }
        None => {
            cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // Above normal so the meter keeps up with a busy game, even while
        // Game Mode has NEXORA itself stepped back.
        const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
        cmd.creation_flags(CREATE_NO_WINDOW | ABOVE_NORMAL_PRIORITY_CLASS);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start the FPS meter: {}", e))?;
    let deadline = std::time::Instant::now() + Duration::from_secs((delay + seconds + 25) as u64);
    let result = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if out.exists() {
                    break Ok(());
                }
                let said = std::fs::read_to_string(&log_path).unwrap_or_default();
                break Err(explain_failure(&said, &status.to_string(), elevated));
            }
            Ok(None) => {
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err("The FPS meter took too long, so it was stopped.".into());
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    let _ = std::fs::remove_file(&log_path);
    result
}

/// Turns PresentMon's own output into a message that says what really went wrong.
/// "Administrator" is only blamed when NEXORA does not have those rights.
pub fn explain_failure(said: &str, status: &str, elevated: bool) -> String {
    let first = said.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let lower = said.to_ascii_lowercase();
    if !elevated && (lower.contains("access") || lower.contains("admin") || lower.contains("privilege")) {
        return "Windows only lets the FPS meter run with administrator rights. Restart NEXORA as administrator and try again.".into();
    }
    if lower.contains("access") && elevated {
        return format!(
            "Windows refused the FPS meter even though NEXORA has administrator rights. Close other FPS tools (MSI Afterburner, RTSS, Xbox Game Bar capture, other PresentMon windows), start the game again and retry. Details: {}",
            first.chars().take(160).collect::<String>()
        );
    }
    if first.is_empty() {
        format!("The FPS meter stopped without recording ({}). Keep the game in front and try again.", status)
    } else {
        format!("The FPS meter stopped: {}", first.chars().take(200).collect::<String>())
    }
}

/// Saved measurements (newest first), kept in NEXORA's data folder.
pub struct FpsStore {
    path: PathBuf,
}

impl FpsStore {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn list(&self) -> Vec<Measurement> {
        read_json_with_backup(&self.path).unwrap_or_default()
    }

    pub fn add(&self, m: Measurement) -> Result<(), String> {
        let mut all = self.list();
        all.insert(0, m);
        all.truncate(MAX_SAVED);
        self.write(&all)
    }

    pub fn clear(&self) -> Result<(), String> {
        self.write(&[])
    }

    fn write(&self, all: &[Measurement]) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let json = serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?;
        atomic_write(&self.path, &json).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn csv_v1(pid: u32, times: &[f64]) -> String {
        let mut s = String::from("Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,Dropped,TimeInSeconds,msInPresentAPI,msBetweenPresents,AllowsTearing,PresentMode,msUntilRenderComplete,msUntilDisplayed,msBetweenDisplayChange\n");
        let mut t = 0.0;
        for ms in times {
            t += ms / 1000.0;
            s.push_str(&format!("game.exe,{},0x1,DXGI,0,0,0,{:.4},0.1,{},1,Hardware: Independent Flip,1,2,{}\n", pid, t, ms, ms));
        }
        s
    }

    #[test]
    fn steady_sixty_fps() {
        let csv = csv_v1(10, &[16.667; 600]);
        let s = stats_from_csv(&csv, Some(10)).unwrap();
        assert_eq!(s.frames, 600);
        assert!((s.avg_fps - 60.0).abs() < 0.2, "{:?}", s);
        assert!((s.low1_fps - 60.0).abs() < 0.2);
        assert_eq!(s.hitches, 0);
    }

    #[test]
    fn one_percent_low_and_hitches() {
        let mut t = vec![10.0; 990];
        t.extend(vec![50.0; 10]);
        let csv = csv_v1(5, &t);
        let s = stats_from_csv(&csv, Some(5)).unwrap();
        assert_eq!(s.hitches, 10);
        assert!(s.low1_fps < 25.0 && s.low1_fps > 15.0, "{:?}", s);
        assert!(s.avg_fps > 90.0);
    }

    #[test]
    fn other_processes_and_dropped_are_ignored() {
        let mut csv = csv_v1(1, &[10.0; 100]);
        csv.push_str(&csv_v1(2, &[40.0; 100]).lines().skip(1).collect::<Vec<_>>().join("\n"));
        let s = stats_from_csv(&csv, Some(1)).unwrap();
        assert!((s.avg_fps - 100.0).abs() < 0.5);
        assert!(stats_from_csv("Application,ProcessID\n", None).is_none());
        assert!(stats_from_csv(&csv_v1(3, &[16.0; 10]), Some(3)).is_none(), "too few frames");
    }

    #[test]
    fn v2_frametime_column_works() {
        let mut s = String::from("Application,ProcessID,SwapChainAddress,PresentRuntime,CPUStartTime,FrameTime,CPUBusy\n");
        for _ in 0..200 {
            s.push_str("g.exe,9,0x1,DXGI,1.0,8.0,2.0\n");
        }
        let st = stats_from_csv(&s, Some(9)).unwrap();
        assert!((st.avg_fps - 125.0).abs() < 0.5);
    }

    #[test]
    fn admin_is_only_blamed_when_not_elevated() {
        let said = "error: failed to start trace session: Access is denied.";
        assert!(explain_failure(said, "1", false).contains("administrator rights"));
        let e = explain_failure(said, "1", true);
        assert!(!e.contains("Restart NEXORA as administrator"), "{}", e);
        assert!(e.contains("Access is denied"));
        assert!(explain_failure("", "exit code: 1", true).contains("stopped without recording"));
    }

    #[test]
    fn refuses_unknown_binary() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("PresentMon.exe");
        std::fs::write(&p, b"not presentmon").unwrap();
        assert!(verify_presentmon(&p).is_err());
        assert!(verify_presentmon(&dir.path().join("missing.exe")).is_err());
    }

    #[test]
    fn store_keeps_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let store = FpsStore::at(dir.path().join("fps.json"));
        let stats = stats_from_csv(&csv_v1(1, &[16.0; 100]), None).unwrap();
        for i in 0..3 {
            store
                .add(Measurement { id: i.to_string(), game: "G".into(), executable: "g.exe".into(), taken_at: "now".into(), game_mode: i % 2 == 0, preset: None, stats: stats.clone() })
                .unwrap();
        }
        let all = store.list();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].id, "2");
        store.clear().unwrap();
        assert!(store.list().is_empty());
    }
}
