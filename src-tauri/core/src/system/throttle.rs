//! Smart background throttling: when the PC is overloaded, the app you're using
//! keeps its speed. Heavy background apps get Windows' own Efficiency mode and a
//! lower priority for a while, then everything goes back automatically when the
//! load drops (or after two minutes, or when you switch to that app).
//! Nothing is closed, and Windows, security and audio/call apps are never touched.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::monitoring::{ProcessFacts, TelemetryEngine};
use crate::platform::process::{self, Priority};

/// Apps that must stay smooth even in the background (sound, calls, streaming).
const NEVER: &[&str] = &[
    "obs64.exe", "obs32.exe", "discord.exe", "teams.exe", "ms-teams.exe", "zoom.exe", "skype.exe", "slack.exe", "spotify.exe", "vlc.exe",
    "foobar2000.exe", "musicbee.exe", "aimp.exe", "audiodg.exe", "streamlabs obs.exe", "nvidia broadcast.exe", "voicemeeter.exe", "voicemeeterpro.exe",
    "whatsapp.exe", "telegram.exe", "nexora.exe", "msedgewebview2.exe",
];

const HIGH_CPU: f32 = 85.0;
const LOW_CPU: f32 = 55.0;
/// A background app must use at least this much of one core to be slowed.
const HEAVY_PROCESS: f32 = 15.0;
const MAX_AT_ONCE: usize = 4;
const MAX_HOLD: Duration = Duration::from_secs(120);

#[derive(Clone)]
struct Held {
    name: String,
    start_time: u64,
    original: Priority,
    since: Instant,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThrottleStatus {
    pub enabled: bool,
    pub slowed_now: Vec<String>,
    pub times_helped: u64,
}

#[derive(Clone, Default)]
pub struct Throttle {
    enabled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    held: Arc<Mutex<HashMap<u32, Held>>>,
    helped: Arc<AtomicU64>,
}

/// Which processes to slow: heavy, ours, in the background, not protected.
pub fn pick(facts: &[ProcessFacts], foreground: Option<u32>, already: &[u32]) -> Vec<u32> {
    let fg_parent = foreground.and_then(|f| facts.iter().find(|p| p.pid == f)).and_then(|p| p.parent);
    let mut v: Vec<&ProcessFacts> = facts
        .iter()
        .filter(|f| f.same_user && f.cpu_usage >= HEAVY_PROCESS)
        .filter(|f| Some(f.pid) != foreground && f.parent != foreground && Some(f.pid) != fg_parent)
        .filter(|f| f.pid != std::process::id() && !already.contains(&f.pid))
        .filter(|f| !crate::gaming::is_protected_for_gaming(&f.name) && !NEVER.iter().any(|n| n.eq_ignore_ascii_case(&f.name)))
        .filter(|f| !f.exe.to_ascii_lowercase().replace('/', "\\").contains("\\windows\\"))
        .collect();
    v.sort_by(|a, b| b.cpu_usage.partial_cmp(&a.cpu_usage).unwrap_or(std::cmp::Ordering::Equal));
    v.into_iter().take(MAX_AT_ONCE.saturating_sub(already.len())).map(|f| f.pid).collect()
}

impl Throttle {
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
        if !on {
            self.restore_all();
        }
    }

    /// Game Mode does its own (stronger) version; pause while it's on.
    pub fn set_paused(&self, paused: bool) {
        if paused && !self.paused.swap(true, Ordering::Relaxed) {
            self.restore_all();
        } else if !paused {
            self.paused.store(false, Ordering::Relaxed);
        }
    }

    pub fn status(&self) -> ThrottleStatus {
        let held = self.held.lock().map(|h| h.values().map(|x| x.name.clone()).collect()).unwrap_or_default();
        ThrottleStatus { enabled: self.enabled.load(Ordering::Relaxed), slowed_now: held, times_helped: self.helped.load(Ordering::Relaxed) }
    }

    fn restore(&self, pid: u32, h: &Held) {
        // Only if it's still the same process (process ids get reused).
        if TelemetryEngine::process_identity(pid).map(|(_, s)| s == h.start_time).unwrap_or(false) {
            process::set_efficiency_mode(pid, false);
            process::set_priority(pid, h.original);
        }
    }

    pub fn restore_all(&self) {
        let all: Vec<(u32, Held)> = self.held.lock().map(|mut h| h.drain().collect()).unwrap_or_default();
        for (pid, h) in all {
            self.restore(pid, &h);
        }
    }

    /// One check. Cheap when the PC isn't busy: only the total CPU is read.
    pub fn tick(&self, high_streak: &mut u32, low_streak: &mut u32) {
        if !self.enabled.load(Ordering::Relaxed) || self.paused.load(Ordering::Relaxed) || !cfg!(windows) {
            return;
        }
        let cpu = TelemetryEngine::get_metrics().cpu_usage_pct;
        // On battery, step in earlier: busy background apps drain the battery fastest.
        let high = if super::battery::on_battery() { 65.0 } else { HIGH_CPU };
        *high_streak = if cpu >= high { *high_streak + 1 } else { 0 };
        *low_streak = if cpu <= LOW_CPU { *low_streak + 1 } else { 0 };
        let fg = crate::platform::foreground::foreground_pid();

        // Give back: load is down, the app came to the front, or it's been long enough.
        let release: Vec<(u32, Held)> = {
            let mut held = match self.held.lock() {
                Ok(h) => h,
                Err(_) => return,
            };
            let ids: Vec<u32> = held.iter().filter(|(pid, h)| *low_streak >= 4 || Some(**pid) == fg || h.since.elapsed() > MAX_HOLD).map(|(p, _)| *p).collect();
            ids.into_iter().filter_map(|p| held.remove(&p).map(|h| (p, h))).collect()
        };
        for (pid, h) in release {
            self.restore(pid, &h);
        }

        if *high_streak >= 2 {
            let already: Vec<u32> = self.held.lock().map(|h| h.keys().copied().collect()).unwrap_or_default();
            if already.len() >= MAX_AT_ONCE {
                return;
            }
            let facts = TelemetryEngine::process_facts();
            let picks = pick(&facts, fg, &already);
            for pid in picks {
                let Some(f) = facts.iter().find(|f| f.pid == pid) else { continue };
                let original = process::get_priority(pid).unwrap_or(Priority::Normal);
                // Never raise anything, and leave apps someone already set low.
                if matches!(original, Priority::Idle | Priority::BelowNormal) {
                    continue;
                }
                if process::set_priority(pid, Priority::BelowNormal) {
                    process::set_efficiency_mode(pid, true);
                    self.helped.fetch_add(1, Ordering::Relaxed);
                    if let Ok(mut h) = self.held.lock() {
                        h.insert(pid, Held { name: f.name.clone(), start_time: f.start_time, original, since: Instant::now() });
                    }
                }
            }
            *high_streak = 0;
        }
    }

    /// Runs every 3 s. `paused()` is checked first (e.g. Game Mode is on).
    pub fn start(&self, paused: impl Fn() -> bool + Send + 'static) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("nexora-throttle".into())
            .spawn(move || {
                let (mut hi, mut lo) = (0u32, 0u32);
                loop {
                    std::thread::sleep(Duration::from_secs(3));
                    me.set_paused(paused());
                    me.tick(&mut hi, &mut lo);
                }
            })
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(pid: u32, name: &str, exe: &str, cpu: f32, parent: Option<u32>) -> ProcessFacts {
        ProcessFacts { pid, parent, name: name.into(), exe: exe.into(), start_time: 1, cpu_usage: cpu, memory_bytes: 1, same_user: true }
    }

    #[test]
    fn picks_heavy_background_apps_only() {
        let facts = vec![
            f(1, "game.exe", "D:\\g\\game.exe", 90.0, None),
            f(2, "converter.exe", "C:\\Apps\\converter.exe", 60.0, None),
            f(3, "obs64.exe", "C:\\OBS\\obs64.exe", 40.0, None),
            f(4, "svchost.exe", "C:\\Windows\\System32\\svchost.exe", 50.0, None),
            f(5, "idle.exe", "C:\\Apps\\idle.exe", 2.0, None),
            f(6, "helper.exe", "D:\\g\\helper.exe", 30.0, Some(1)),
            f(7, "indexer.exe", "C:\\Apps\\indexer.exe", 25.0, None),
        ];
        let p = pick(&facts, Some(1), &[]);
        assert_eq!(p, vec![2, 7], "foreground, its children, protected, Windows and light apps are skipped");
        assert_eq!(pick(&facts, Some(1), &[2, 9, 10, 11]), Vec::<u32>::new(), "at most four at once");
    }
}
