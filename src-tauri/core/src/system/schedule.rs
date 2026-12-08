//! Weekly care: an optional Windows Task Scheduler entry that opens NEXORA once a
//! week and starts a Smart scan. Off by default. Nothing is cleaned until the user
//! reviews the results and clicks, and no NEXORA process runs in between.

use crate::platform::{hidden_command, system_tool};

pub const TASK_NAME: &str = "NEXORA\\Weekly care";
pub const DAYS: &[&str] = &["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];

/// Arguments for `schtasks /Create`, validated so nothing unexpected reaches the command line.
pub fn create_args(exe: &str, day: &str, hour: u8) -> Result<Vec<String>, String> {
    let day = day.to_ascii_uppercase();
    if !DAYS.contains(&day.as_str()) {
        return Err("Pick a day of the week.".into());
    }
    if hour > 23 {
        return Err("Pick an hour between 0 and 23.".into());
    }
    if exe.is_empty() || exe.contains('"') || !exe.to_ascii_lowercase().ends_with(".exe") {
        return Err("NEXORA couldn't find its own program file.".into());
    }
    Ok(vec![
        "/Create".into(),
        "/TN".into(),
        TASK_NAME.into(),
        "/TR".into(),
        format!("\"{}\" --care", exe),
        "/SC".into(),
        "WEEKLY".into(),
        "/D".into(),
        day,
        "/ST".into(),
        format!("{:02}:00", hour),
        "/RL".into(),
        "LIMITED".into(),
        "/F".into(),
    ])
}

/// Creates (or updates) the weekly task for this copy of NEXORA.
pub fn enable(day: &str, hour: u8) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = create_args(&exe.to_string_lossy(), day, hour)?;
    let out = hidden_command(&system_tool("schtasks.exe")).args(&args).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if msg.is_empty() { "Task Scheduler didn't accept the weekly care task.".into() } else { msg })
    }
}

/// Removes the weekly task. Not having one is fine.
pub fn disable() -> Result<(), String> {
    if !exists() {
        return Ok(());
    }
    let out = hidden_command(&system_tool("schtasks.exe")).args(["/Delete", "/TN", TASK_NAME, "/F"]).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn exists() -> bool {
    hidden_command(&system_tool("schtasks.exe")).args(["/Query", "/TN", TASK_NAME]).output().map(|o| o.status.success()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_are_validated() {
        let a = create_args("C:\\Users\\A\\AppData\\Local\\NEXORA\\nexora.exe", "sun", 19).unwrap();
        assert!(a.contains(&"SUN".to_string()));
        assert!(a.contains(&"19:00".to_string()));
        assert!(a.iter().any(|x| x.ends_with("nexora.exe\" --care")));
        assert!(create_args("C:\\x\\nexora.exe", "funday", 3).is_err());
        assert!(create_args("C:\\x\\nexora.exe", "MON", 24).is_err());
        assert!(create_args("C:\\x\" & calc \"\\nexora.exe", "MON", 3).is_err());
        assert!(create_args("C:\\x\\script.bat", "MON", 3).is_err());
    }
}
