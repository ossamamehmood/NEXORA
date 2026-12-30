//! Listening for one spoken command, offline, using the speech recognizer that ships
//! with Windows (System.Speech). It only starts when the person asks (a button press),
//! listens for a few seconds, matches against a fixed list of phrases the app sends,
//! and then exits. Nothing records, nothing is saved and nothing leaves the PC.

#[cfg(windows)]
use std::sync::atomic::Ordering;
use std::sync::atomic::AtomicBool;

#[cfg_attr(not(windows), allow(dead_code))]
static LISTENING: AtomicBool = AtomicBool::new(false);

const MAX_PHRASES: usize = 2000;
const MAX_LEN: usize = 48;

/// Keeps only plain lowercase words, so a phrase can never be anything but words.
pub fn clean(phrases: &[String]) -> Vec<String> {
    let mut out: Vec<String> = phrases
        .iter()
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty() && p.len() <= MAX_LEN && p.chars().all(|c| c.is_ascii_lowercase() || c == ' ' || c == '\''))
        .collect();
    out.sort();
    out.dedup();
    out.truncate(MAX_PHRASES);
    out
}

/// The PowerShell that listens once. Phrases are plain words (see `clean`), so quoting them is safe.
const ENGINE: &str = "$e=$null; foreach($c in @($null,'en-US','en-GB','en-IN','en-AU','en-CA')){ try { if($c){ $e=New-Object System.Speech.Recognition.SpeechRecognitionEngine((New-Object System.Globalization.CultureInfo($c))) } else { $e=New-Object System.Speech.Recognition.SpeechRecognitionEngine } ; if($e){ break } } catch { $e=$null } }; if(-not $e){ Write-Output 'ERR:norecognizer'; exit }";

pub fn script(phrases: &[String]) -> String {
    let list = phrases.iter().map(|p| format!("'{}'", p.replace('\'', "''"))).collect::<Vec<_>>().join(",");
    format!(
        "$ErrorActionPreference='Stop'\n\
         try {{\n\
         Add-Type -AssemblyName System.Speech\n\
         {ENGINE}\n\
         $c=New-Object System.Speech.Recognition.Choices\n\
         foreach($p in @({list})){{ $c.Add($p) }}\n\
         $b=New-Object System.Speech.Recognition.GrammarBuilder\n\
         $b.Culture=$e.RecognizerInfo.Culture\n\
         $b.Append($c)\n\
         $e.LoadGrammar((New-Object System.Speech.Recognition.Grammar($b)))\n\
         $e.SetInputToDefaultAudioDevice()\n\
         $r=$e.Recognize([TimeSpan]::FromSeconds(7))\n\
         if($r -and $r.Confidence -ge 0.6){{ Write-Output ('OK:'+$r.Text) }} else {{ Write-Output 'NONE' }}\n\
         $e.Dispose()\n\
         }} catch {{ Write-Output ('ERR:'+$_.Exception.Message) }}\n"
    )
}

/// The PowerShell that listens once to anything said (the Windows dictation grammar), for as long
/// as the person is speaking, up to about twenty seconds. Used by the Speak button. On PCs where
/// Windows refuses the dictation grammar ("Access is denied"), it falls back to a list of the
/// commands the agent knows, so Speak still works for "open Chrome" and the like.
pub fn free_script(phrases: &[String]) -> String {
    let list = clean(phrases).iter().map(|p| format!("'{}'", p.replace('\'', "''"))).collect::<Vec<_>>().join(",");
    format!(
        "$ErrorActionPreference='Stop'\n\
         try {{\n\
         Add-Type -AssemblyName System.Speech\n\
         $e=$null; $last='no speech recognizer found'\n\
         foreach($cu in @($null,'en-US','en-GB','en-IN','en-AU','en-CA')){{\n\
           $x=$null\n\
           try {{ if($cu){{ $x=New-Object System.Speech.Recognition.SpeechRecognitionEngine((New-Object System.Globalization.CultureInfo($cu))) }} else {{ $x=New-Object System.Speech.Recognition.SpeechRecognitionEngine }} }} catch {{ $last=$_.Exception.Message; continue }}\n\
           try {{ $x.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar)); $e=$x; break }} catch {{ $last=$_.Exception.Message }}\n\
           try {{\n\
             $c=New-Object System.Speech.Recognition.Choices\n\
             foreach($p in @({list})){{ $c.Add($p) }}\n\
             $b=New-Object System.Speech.Recognition.GrammarBuilder\n\
             $b.Culture=$x.RecognizerInfo.Culture\n\
             $b.Append($c)\n\
             $x.LoadGrammar((New-Object System.Speech.Recognition.Grammar($b))); $e=$x; break\n\
           }} catch {{ $last=$_.Exception.Message }}\n\
           try {{ $x.Dispose() }} catch {{}}\n\
         }}\n\
         if(-not $e){{ Write-Output ('ERR:'+$last); exit }}\n\
         try {{ $e.SetInputToDefaultAudioDevice() }} catch {{ Write-Output ('ERR:microphone: '+$_.Exception.Message); exit }}\n\
         $e.BabbleTimeout=[TimeSpan]::FromSeconds(18)\n\
         $e.EndSilenceTimeout=[TimeSpan]::FromSeconds(1.4)\n\
         $e.EndSilenceTimeoutAmbiguous=[TimeSpan]::FromSeconds(1.8)\n\
         $r=$e.Recognize([TimeSpan]::FromSeconds(6))\n\
         if($r -and $r.Text){{ Write-Output ('OK:'+$r.Text) }} else {{ Write-Output 'NONE' }}\n\
         $e.Dispose()\n\
         }} catch {{ Write-Output ('ERR:'+$_.Exception.Message) }}\n"
    )
}

/// What the PowerShell printed, as a result: Some(text) heard, None heard nothing clear.
pub fn parse(out: &str) -> Result<Option<String>, String> {
    let line = out.lines().map(str::trim).find(|l| l.starts_with("OK:") || l.starts_with("ERR:") || *l == "NONE");
    match line {
        Some(l) if l.starts_with("OK:") => Ok(Some(l[3..].trim().to_lowercase())),
        Some("NONE") => Ok(None),
        Some("ERR:norecognizer") => Err("Windows has no speech recognizer installed (Settings, Time and language, Speech).".into()),
        Some(l) if l.to_lowercase().contains("denied") || l.contains("80070005") => Err("Windows blocked speech recognition. Open Settings, Privacy and security, Speech, and turn on Online speech recognition. Then Privacy and security, Microphone, and allow desktop apps. Meanwhile you can type your command.".into()),
        Some(l) if l[4..].trim_start().starts_with("microphone") => Err("NEXORA could not open your microphone. Check Settings, Privacy and security, Microphone, and that desktop apps are allowed. You can type your command meanwhile.".into()),
        Some(l) => Err(format!("The microphone or Windows speech failed: {}", l[4..].trim())),
        None => Err("Windows speech did not answer.".into()),
    }
}

#[allow(dead_code)]
fn utf16_base64(s: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for ch in bytes.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Listens once. Blocks for up to about ten seconds, so call it from a worker thread.
pub fn listen(phrases: &[String]) -> Result<Option<String>, String> {
    #[cfg(not(windows))]
    {
        let _ = phrases;
        Err("Voice commands need Windows.".into())
    }
    #[cfg(windows)]
    {
        let phrases = clean(phrases);
        if phrases.is_empty() {
            return Err("No commands to listen for.".into());
        }
        if LISTENING.swap(true, Ordering::SeqCst) {
            return Err("Already listening.".into());
        }
        let r = run(&phrases);
        LISTENING.store(false, Ordering::SeqCst);
        r
    }
}

/// Listens once to anything said, with no fixed list. Blocks for up to about half a minute,
/// so call it from a worker thread. Only runs when the person presses Speak.
pub fn listen_free() -> Result<Option<String>, String> {
    #[cfg(not(windows))]
    {
        Err("Voice commands need Windows.".into())
    }
    #[cfg(windows)]
    {
        if LISTENING.swap(true, Ordering::SeqCst) {
            return Err("Already listening.".into());
        }
        let r = run_script(&free_script(&crate::system::assistant::spoken_phrases()), 30);
        LISTENING.store(false, Ordering::SeqCst);
        r
    }
}

#[cfg(windows)]
fn run(phrases: &[String]) -> Result<Option<String>, String> {
    run_script(&script(phrases), 20)
}

#[cfg(windows)]
fn run_script(script: &str, limit_secs: u64) -> Result<Option<String>, String> {
    use crate::platform::{gentle_command, system_tool};
    use std::io::Read;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    // The script can hold thousands of phrases, far more than a command line allows (os error 206),
    // so it goes in a temporary file that is removed afterwards.
    let path_buf = std::env::temp_dir().join(format!("nexora-voice-{}-{}.ps1", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(script.as_bytes());
        std::fs::write(&path_buf, bytes).map_err(|e| e.to_string())?;
    }
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _cleanup = Cleanup(path_buf.clone());
    let path = path_buf.to_string_lossy().to_string();
    let mut child = gentle_command(&system_tool("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Sta", "-ExecutionPolicy", "Bypass", "-File", &path])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > Duration::from_secs(limit_secs) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Windows speech took too long.".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(80)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let mut text = String::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut text);
    }
    parse(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_words_get_through() {
        let c = clean(&["Open Explorer".into(), "open explorer".into(), "rm -rf; x".into(), "it's fine".into(), "$(calc)".into(), "".into(), "a".repeat(80)]);
        assert_eq!(c, vec!["it's fine".to_string(), "open explorer".to_string()]);
    }

    #[test]
    fn the_script_lists_every_phrase_quoted() {
        let s = script(&["open explorer".into(), "what's up".into()]);
        assert!(s.contains("'open explorer','what''s up'"));
        assert!(s.contains("Recognize([TimeSpan]::FromSeconds(7))"));
    }

    #[test]
    fn free_listening_uses_dictation_and_ends_by_itself() {
        let s = free_script(&["open chrome".into()]);
        assert!(s.contains("DictationGrammar"));
        assert!(s.contains("'open chrome'"));
        assert!(s.contains("EndSilenceTimeout"));
        assert!(s.contains("Recognize("));
        assert!(!s.contains("{{") && !s.contains("}}"));
        assert!(!s.contains("InstalledRecognizers"));
    }

    #[test]
    fn answers_are_read_back() {
        assert_eq!(parse("OK:Open Explorer\r\n"), Ok(Some("open explorer".into())));
        assert_eq!(parse("NONE\r\n"), Ok(None));
        assert!(parse("ERR:norecognizer").unwrap_err().contains("speech recognizer"));
        assert!(parse("ERR:boom").unwrap_err().contains("boom"));
        assert!(parse("").is_err());
    }

    #[test]
    fn base64_matches_a_known_value() {
        // "A" in UTF-16LE is 41 00, which is "QQA=" in base64.
        assert_eq!(utf16_base64("A"), "QQA=");
        assert_eq!(utf16_base64("Hi"), "SABpAA==");
    }
}
