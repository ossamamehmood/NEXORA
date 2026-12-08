use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, System, UpdateKind};

/// What NEXORA reads per process: CPU and memory every time, the executable path
/// and owner only once. Command lines, environments and disk counters are never
/// read, which keeps each refresh cheap.
fn light_refresh() -> ProcessRefreshKind {
    ProcessRefreshKind::new().with_cpu().with_memory().with_exe(UpdateKind::OnlyIfNotSet).with_user(UpdateKind::OnlyIfNotSet)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessItem {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_usage: f32,
    pub is_system_critical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealtimeMetrics {
    pub cpu_usage_pct: f32,
    pub used_memory_bytes: u64,
    pub total_memory_bytes: u64,
    pub processes_count: usize,
}

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Copy, Clone, Default, Debug)]
struct WinFileTime {
    dw_low_date_time: u32,
    dw_high_date_time: u32,
}

#[cfg(target_os = "windows")]
impl WinFileTime {
    fn to_u64(self) -> u64 {
        ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
    }
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(
        lp_idle_time: *mut WinFileTime,
        lp_kernel_time: *mut WinFileTime,
        lp_user_time: *mut WinFileTime,
    ) -> i32;
}

#[cfg(target_os = "windows")]
fn get_win_system_times() -> Option<(u64, u64, u64)> {
    let mut idle = WinFileTime::default();
    let mut kernel = WinFileTime::default();
    let mut user = WinFileTime::default();

    let success = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if success != 0 {
        Some((idle.to_u64(), kernel.to_u64(), user.to_u64()))
    } else {
        None
    }
}

struct TelemetryState {
    sys: System,
    #[cfg_attr(not(windows), allow(dead_code))]
    last_win_times: Option<(u64, u64, u64)>,
    last_sample_instant: Instant,
    cached_cpu_pct: f32,
}

static TELEMETRY_STATE: OnceLock<Mutex<TelemetryState>> = OnceLock::new();

fn get_telemetry_state() -> &'static Mutex<TelemetryState> {
    TELEMETRY_STATE.get_or_init(|| {
        // Only CPU and memory up front; processes are read on demand.
        let mut sys = System::new();
        sys.refresh_cpu_specifics(sysinfo::CpuRefreshKind::everything());
        sys.refresh_memory();

        #[cfg(target_os = "windows")]
        {
            let initial_times = get_win_system_times();
            // Perform a tiny 50ms baseline wait only once at cold engine startup
            std::thread::sleep(Duration::from_millis(50));
            let second_times = get_win_system_times();

            let initial_cpu = if let (Some((i1, k1, u1)), Some((i2, k2, u2))) = (initial_times, second_times) {
                let delta_kernel = k2.saturating_sub(k1);
                let delta_user = u2.saturating_sub(u1);
                let delta_idle = i2.saturating_sub(i1);
                let delta_total = delta_kernel + delta_user;
                if delta_total > 0 {
                    let busy = delta_total.saturating_sub(delta_idle);
                    ((busy as f64 / delta_total as f64) * 100.0).clamp(0.0, 100.0) as f32
                } else {
                    sys.global_cpu_info().cpu_usage()
                }
            } else {
                sys.global_cpu_info().cpu_usage()
            };

            Mutex::new(TelemetryState {
                sys,
                last_win_times: second_times,
                last_sample_instant: Instant::now(),
                cached_cpu_pct: initial_cpu,
            })
        }

        #[cfg(not(target_os = "windows"))]
        {
            Mutex::new(TelemetryState {
                sys,
                last_win_times: None,
                last_sample_instant: Instant::now(),
                cached_cpu_pct: 0.0,
            })
        }
    })
}

pub struct TelemetryEngine;

impl TelemetryEngine {
    pub fn get_cpu_usage() -> f32 {
        let mut state = match get_telemetry_state().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        let now = Instant::now();
        // If sampled less than 200ms ago, return the cached metric to avoid division jitter
        if now.duration_since(state.last_sample_instant) < Duration::from_millis(200) {
            return state.cached_cpu_pct;
        }

        #[cfg(target_os = "windows")]
        {
            if let Some(curr_times) = get_win_system_times() {
                if let Some(prev_times) = state.last_win_times {
                    let delta_kernel = curr_times.1.saturating_sub(prev_times.1);
                    let delta_user = curr_times.2.saturating_sub(prev_times.2);
                    let delta_idle = curr_times.0.saturating_sub(prev_times.0);
                    let delta_total = delta_kernel + delta_user;

                    if delta_total > 0 {
                        let busy = delta_total.saturating_sub(delta_idle);
                        let pct = ((busy as f64 / delta_total as f64) * 100.0).clamp(0.0, 100.0) as f32;
                        let rounded = (pct * 10.0).round() / 10.0;
                        state.cached_cpu_pct = rounded;
                    }
                }
                state.last_win_times = Some(curr_times);
                state.last_sample_instant = now;
                return state.cached_cpu_pct;
            }
        }

        state.sys.refresh_cpu();
        let fallback = state.sys.global_cpu_info().cpu_usage();
        state.cached_cpu_pct = fallback;
        state.last_sample_instant = now;
        fallback
    }

    pub fn get_metrics() -> RealtimeMetrics {
        let cpu_usage = Self::get_cpu_usage();

        let mut state = match get_telemetry_state().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        // The sidebar meter polls this every few seconds: memory only, no process walk.
        state.sys.refresh_memory();

        RealtimeMetrics {
            cpu_usage_pct: cpu_usage,
            used_memory_bytes: state.sys.used_memory(),
            total_memory_bytes: state.sys.total_memory(),
            processes_count: state.sys.processes().len(),
        }
    }

    pub fn get_processes_list() -> Vec<ProcessItem> {
        let mut state = match get_telemetry_state().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        state.sys.refresh_processes_specifics(light_refresh());
        state.sys.refresh_cpu();

        let mut list: Vec<ProcessItem> = state
            .sys
            .processes()
            .iter()
            .map(|(&pid, proc)| {
                let name = proc.name().to_string();
                let is_critical = ProcessMonitor::is_critical_process(&name);
                ProcessItem {
                    pid: pid.as_u32(),
                    name,
                    memory_bytes: proc.memory(),
                    cpu_usage: proc.cpu_usage(),
                    is_system_critical: is_critical,
                }
            })
            .collect();

        list.sort_by_key(|p| std::cmp::Reverse(p.memory_bytes));
        list
    }

    pub fn get_cpu_brand_and_cores() -> (String, usize) {
        let state = match get_telemetry_state().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        let brand = state
            .sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .unwrap_or_else(|| "Unknown Processor".into());
        let cores = state.sys.cpus().len();
        (brand, cores)
    }
}

pub struct ProcessMonitor;

impl ProcessMonitor {
    pub fn get_processes() -> Vec<ProcessItem> {
        TelemetryEngine::get_processes_list()
    }

    pub fn get_realtime_metrics() -> RealtimeMetrics {
        TelemetryEngine::get_metrics()
    }

    /// Ends a process the user picked. `expected_name` guards against PID reuse:
    /// if the PID now belongs to a different program, nothing is terminated.
    pub fn terminate_process(pid: u32, expected_name: Option<&str>) -> Result<bool, String> {
        let mut state = match get_telemetry_state().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        state.sys.refresh_processes_specifics(light_refresh());
        let own = std::process::id();
        let parent = state.sys.process(Pid::from_u32(own)).and_then(|p| p.parent()).map(|p| p.as_u32());
        if pid == own || Some(pid) == parent || pid <= 4 {
            return Err("NEXORA will not end itself or core system processes.".into());
        }
        let sys_pid = Pid::from_u32(pid);
        let proc_ = state.sys.process(sys_pid).ok_or_else(|| format!("Process {} has already exited", pid))?;
        let name = proc_.name().to_string();
        if let Some(expected) = expected_name {
            if !expected.eq_ignore_ascii_case(&name) {
                return Err(format!("PID {} now belongs to '{}', not '{}'. Nothing was closed.", pid, name, expected));
            }
        }
        if Self::is_critical_process(&name) {
            return Err(format!("'{}' is a protected Windows component and cannot be ended.", name));
        }
        if proc_.kill() {
            Ok(true)
        } else {
            Err(format!("Windows denied ending '{}'. It may need administrator rights.", name))
        }
    }

    /// Processes that must never be ended or throttled by NEXORA.
    pub fn is_critical_process(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        const CRITICAL: &[&str] = &[
            "system", "system idle process", "registry", "memory compression", "secure system",
            "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe",
            "lsaiso.exe", "svchost.exe", "fontdrvhost.exe", "dwm.exe", "explorer.exe", "sihost.exe",
            "ctfmon.exe", "taskhostw.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe",
            "searchhost.exe", "runtimebroker.exe", "audiodg.exe", "spoolsv.exe", "wudfhost.exe",
            "dllhost.exe", "conhost.exe", "msmpeng.exe", "nissrv.exe", "mpdefendercoreservice.exe",
            "securityhealthservice.exe", "securityhealthsystray.exe", "smartscreen.exe",
            "textinputhost.exe", "lockapp.exe", "logonui.exe", "userinit.exe", "wlanext.exe",
            "nexora.exe", "msedgewebview2.exe",
        ];
        CRITICAL.contains(&lower.as_str())
    }
}

/// Rich process facts used by Game Mode decisions.
#[derive(Debug, Clone)]
pub struct ProcessFacts {
    pub pid: u32,
    pub parent: Option<u32>,
    pub name: String,
    pub exe: String,
    pub start_time: u64,
    pub cpu_usage: f32,
    pub memory_bytes: u64,
    /// Runs under the same Windows account as NEXORA.
    pub same_user: bool,
}

impl TelemetryEngine {
    pub fn process_facts() -> Vec<ProcessFacts> {
        let mut state = match get_telemetry_state().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.sys.refresh_processes_specifics(light_refresh());
        let own_user = state.sys.process(Pid::from_u32(std::process::id())).and_then(|p| p.user_id().cloned());
        state
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| ProcessFacts {
                pid: pid.as_u32(),
                parent: p.parent().map(|x| x.as_u32()),
                name: p.name().to_string(),
                exe: p.exe().map(|e| e.to_string_lossy().to_string()).unwrap_or_default(),
                start_time: p.start_time(),
                cpu_usage: p.cpu_usage(),
                memory_bytes: p.memory(),
                same_user: match (&own_user, p.user_id()) {
                    (Some(a), Some(b)) => a == b,
                    _ => false,
                },
            })
            .collect()
    }

    /// Start time of a live process, used to confirm a PID still means the same program.
    pub fn process_identity(pid: u32) -> Option<(String, u64)> {
        let mut state = match get_telemetry_state().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let p = Pid::from_u32(pid);
        state.sys.refresh_process_specifics(p, light_refresh());
        state.sys.process(p).map(|x| (x.name().to_string(), x.start_time()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telemetry_metrics_are_realistic() {
        let cpu1 = TelemetryEngine::get_cpu_usage();
        assert!((0.0..=100.0).contains(&cpu1), "CPU usage must be between 0% and 100%");

        let metrics = TelemetryEngine::get_metrics();
        assert!(metrics.total_memory_bytes > 0, "Total memory must be > 0");
        assert!(metrics.used_memory_bytes > 0, "Used memory must be > 0");
        assert!(metrics.used_memory_bytes <= metrics.total_memory_bytes, "Used memory cannot exceed total memory");
        assert!(metrics.processes_count > 0, "Must detect running processes");
    }

    #[test]
    fn own_process_is_listed_as_same_user() {
        let me = std::process::id();
        let facts = TelemetryEngine::process_facts();
        let own = facts.iter().find(|f| f.pid == me).expect("own process must be listed");
        assert!(own.start_time > 0);
        #[cfg(windows)]
        assert!(own.same_user, "user ids must be available on Windows, or Game Mode would silently do nothing");
    }

    #[test]
    fn refuses_to_end_itself_or_on_name_mismatch() {
        assert!(ProcessMonitor::terminate_process(std::process::id(), None).is_err());
        assert!(ProcessMonitor::terminate_process(4, None).is_err());
        let facts = TelemetryEngine::process_facts();
        if let Some(other) = facts.iter().find(|f| f.pid != std::process::id() && f.pid > 4) {
            let r = ProcessMonitor::terminate_process(other.pid, Some("definitely-not-this-name.exe"));
            assert!(r.is_err(), "a name mismatch must never end a process");
        }
    }

    #[test]
    fn test_critical_process_protection() {
        assert!(ProcessMonitor::is_critical_process("explorer.exe"));
        assert!(ProcessMonitor::is_critical_process("svchost.exe"));
        assert!(ProcessMonitor::is_critical_process("System"));
        assert!(ProcessMonitor::is_critical_process("csrss.exe"));
        assert!(!ProcessMonitor::is_critical_process("notepad.exe"));
        assert!(!ProcessMonitor::is_critical_process("vlc.exe"));
    }
}
