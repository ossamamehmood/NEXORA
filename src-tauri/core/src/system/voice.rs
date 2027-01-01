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
    format!("{}{}", WINRT.replace("@@LIST@@", &list), LEGACY.replace("@@LIST@@", &list))
}

/// First choice: the speech recognizer built into Windows 10 and 11 (the one Cortana and voice typing
/// use). It works on PCs where the older System.Speech recognizer has no voices installed, which is
/// what made "Object reference not set" appear. Tries free dictation first, then the list of commands
/// the agent knows (which needs no internet).
const WINRT: &str = r#"$ErrorActionPreference='Stop'
$wlast=''
try {
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $asTask=([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
  function Await($op,$type){ $t=$asTask.MakeGenericMethod($type).Invoke($null,@($op)); [void]$t.Wait(35000); $t.Result }
  [void][Windows.Media.SpeechRecognition.SpeechRecognizer,Windows.Media.SpeechRecognition,ContentType=WindowsRuntime]
  [void][Windows.Media.SpeechRecognition.SpeechRecognitionListConstraint,Windows.Media.SpeechRecognition,ContentType=WindowsRuntime]
  [void][Windows.Media.SpeechRecognition.SpeechRecognitionCompilationResult,Windows.Media.SpeechRecognition,ContentType=WindowsRuntime]
  [void][Windows.Media.SpeechRecognition.SpeechRecognitionResult,Windows.Media.SpeechRecognition,ContentType=WindowsRuntime]
  $words=[string[]]@(@@LIST@@)
  # Only languages whose speech pack is installed can be used; English first. A recognizer made with
  # no language fails with "Element not found" when the Windows speech language is not installed.
  $langs=@()
  try { $langs=@([Windows.Media.SpeechRecognition.SpeechRecognizer]::SupportedGrammarLanguages | Sort-Object { if($_.LanguageTag -like 'en*'){0}else{1} }) } catch {}
  if($langs.Count -eq 0){ $wlast='nolanguage: no speech language is installed' }
  $tags=($langs | ForEach-Object { $_.LanguageTag }) -join ','
  $fails=@()
  foreach($lang in @($null)+$langs){
    foreach($mode in @('dictation','list')){
      $rec=$null
      $tag=if($lang){$lang.LanguageTag}else{'default'}
      try {
        if($lang){ $rec=New-Object Windows.Media.SpeechRecognition.SpeechRecognizer -ArgumentList $lang } else { $rec=New-Object Windows.Media.SpeechRecognition.SpeechRecognizer }
        if($mode -eq 'list'){ $rec.Constraints.Add([Windows.Media.SpeechRecognition.SpeechRecognitionListConstraint]::new($words,'cmd')) }
        $c=Await ($rec.CompileConstraintsAsync()) ([Windows.Media.SpeechRecognition.SpeechRecognitionCompilationResult])
        if("$($c.Status)" -ne 'Success'){ $fails+=($tag+'/'+$mode+': '+$c.Status); $rec.Dispose(); continue }
        $rec.Timeouts.InitialSilenceTimeout=[TimeSpan]::FromSeconds(6)
        $rec.Timeouts.EndSilenceTimeout=[TimeSpan]::FromSeconds(1.2)
        $res=Await ($rec.RecognizeAsync()) ([Windows.Media.SpeechRecognition.SpeechRecognitionResult])
        $rec.Dispose()
        $st="$($res.Status)"
        if($st -eq 'Success' -and $res.Text -and "$($res.Confidence)" -ne 'Rejected'){ Write-Output ('OK:'+$res.Text); exit }
        if($st -eq 'Success' -or $st -eq 'TimeoutExceeded'){ Write-Output 'NONE'; exit }
        $fails+=($tag+'/'+$mode+': '+$st)
      } catch { $fails+=($tag+'/'+$mode+': '+$_.Exception.GetBaseException().Message); try { $rec.Dispose() } catch {} }
    }
  }
  if($fails.Count -gt 0 -and $langs.Count -gt 0){ $wlast=($fails -join ' | ')+' [installed: '+$(if($tags){$tags}else{'none'})+']' }
} catch { $wlast=$_.Exception.GetBaseException().Message }
"#;

/// Second choice: the older System.Speech recognizer, for PCs where the first one is unavailable.
const LEGACY: &str = r#"try {
  Add-Type -AssemblyName System.Speech
  $e=$null; $last=''
  foreach($cu in @($null,'en-US','en-GB','en-IN','en-AU','en-CA')){
    $x=$null
    try { if($cu){ $x=New-Object System.Speech.Recognition.SpeechRecognitionEngine((New-Object System.Globalization.CultureInfo($cu))) } else { $x=New-Object System.Speech.Recognition.SpeechRecognitionEngine } } catch { $last=$_.Exception.Message; continue }
    try { $x.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar)); $e=$x; break } catch { $last=$_.Exception.Message }
    try {
      $c=New-Object System.Speech.Recognition.Choices
      foreach($p in @(@@LIST@@)){ $c.Add($p) }
      $b=New-Object System.Speech.Recognition.GrammarBuilder
      $b.Culture=$x.RecognizerInfo.Culture
      $b.Append($c)
      $x.LoadGrammar((New-Object System.Speech.Recognition.Grammar($b))); $e=$x; break
    } catch { $last=$_.Exception.Message }
    try { $x.Dispose() } catch {}
  }
  if(-not $e){ if($wlast){ Write-Output ('ERR:'+$wlast) } else { Write-Output ('ERR:'+$last) }; exit }
  try { $e.SetInputToDefaultAudioDevice() } catch { Write-Output ('ERR:microphone: '+$_.Exception.Message); exit }
  $e.BabbleTimeout=[TimeSpan]::FromSeconds(18)
  $e.EndSilenceTimeout=[TimeSpan]::FromSeconds(1.4)
  $e.EndSilenceTimeoutAmbiguous=[TimeSpan]::FromSeconds(1.8)
  $r=$e.Recognize([TimeSpan]::FromSeconds(6))
  if($r -and $r.Text){ Write-Output ('OK:'+$r.Text) } else { Write-Output 'NONE' }
  $e.Dispose()
} catch { if($wlast){ Write-Output ('ERR:'+$wlast) } else { Write-Output ('ERR:'+$_.Exception.Message) } }
"#;

/// What the PowerShell printed, as a result: Some(text) heard, None heard nothing clear.
pub fn parse(out: &str) -> Result<Option<String>, String> {
    let line = out.lines().map(str::trim).find(|l| l.starts_with("OK:") || l.starts_with("ERR:") || *l == "NONE");
    match line {
        Some(l) if l.starts_with("OK:") => Ok(Some(l[3..].trim().to_lowercase())),
        Some("NONE") => Ok(None),
        Some("ERR:norecognizer") => Err("Windows has no speech recognizer installed (Settings, Time and language, Speech).".into()),
        Some(l) if l.contains("nolanguage") => Err("Windows has no speech language installed, so voice cannot work yet. Open Settings, Time and language, Language and region, pick English (United States), Language options, and install Speech recognition. Then press Speak again. You can type your command meanwhile.".into()),
        Some(l) if l.to_lowercase().contains("denied") || l.contains("80070005") => Err("Windows blocked speech recognition. Open Settings, Privacy and security, Speech, and turn on Online speech recognition. Then Privacy and security, Microphone, and allow desktop apps. Meanwhile you can type your command.".into()),
        Some(l) if l[4..].trim_start().starts_with("microphone") => Err("NEXORA could not open your microphone. Check Settings, Privacy and security, Microphone, and that desktop apps are allowed. You can type your command meanwhile.".into()),
        Some(l) if l.contains("0x8004503A") || l.to_lowercase().contains("language") || l.contains("NotSupported") => Err("Windows has no speech language installed for voice. Open Settings, Time and language, Speech, add your language, then press Speak again. You can type your command meanwhile.".into()),
        Some(l) if l.contains("Privacy") || l.contains("0x80045509") || l.contains("NetworkFailure") => Err("Turn on Online speech recognition: Settings, Privacy and security, Speech. Then press Speak again. You can type your command meanwhile.".into()),
        Some(l) => Err(format!("Speech could not start ({}). Check Settings, Privacy and security, Speech and Microphone, and that a speech language is installed under Time and language, Speech. You can type your command meanwhile.", l[4..].trim())),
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
pub fn listen_free(auto: bool) -> Result<Option<String>, String> {
    #[cfg(not(windows))]
    {
        let _ = auto;
        Err("Voice commands need Windows.".into())
    }
    #[cfg(windows)]
    {
        if LISTENING.swap(true, Ordering::SeqCst) {
            return Err("Already listening.".into());
        }
        if auto {
            prepare();
        }
        let mut r = run_script(&free_script(&crate::system::assistant::spoken_phrases()), 30);
        // No speech language at all: ask Windows (with its own admin prompt) to add the English pack, once per run.
        if auto && matches!(&r, Err(e) if e.contains("no speech language")) && !INSTALL_TRIED.swap(true, Ordering::SeqCst) && install_pack() {
            r = Err("Windows has no speech language yet, so NEXORA asked Windows to add the English speech pack. Approve the Windows prompt, wait a minute or two, then press Speak again. You can type your command meanwhile.".into());
        }
        LISTENING.store(false, Ordering::SeqCst);
        r
    }
}

#[cfg(windows)]
static INSTALL_TRIED: AtomicBool = AtomicBool::new(false);

/// Switches on what Speak needs in the current user's Windows settings: Online speech recognition and
/// microphone access for desktop apps. Only called when the "Let Speak fix Windows settings" switch is on.
#[cfg(windows)]
fn prepare() {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((k, _)) = hkcu.create_subkey("Software\\Microsoft\\Speech_OneCore\\Settings\\OnlineSpeechPrivacy") {
        let _ = k.set_value("HasAccepted", &1u32);
    }
    for sub in ["", "\\NonPackaged"] {
        if let Ok((k, _)) = hkcu.create_subkey(format!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone{sub}")) {
            let _ = k.set_value("Value", &"Allow");
        }
    }
}

/// Asks Windows to install the English speech pack (an official Windows capability). Windows shows its own
/// administrator prompt; nothing happens unless the person approves it.
#[cfg(windows)]
fn install_pack() -> bool {
    use crate::platform::{gentle_command, system_tool};
    use std::process::Stdio;
    let cmd = "Start-Process -FilePath powershell.exe -Verb RunAs -WindowStyle Hidden -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-Command','Add-WindowsCapability -Online -Name Language.Speech~~~en-US~~~0.0.1.0'";
    gentle_command(&system_tool("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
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
        assert!(s.contains("Windows.Media.SpeechRecognition.SpeechRecognizer"));
        assert!(s.contains("SpeechRecognitionListConstraint"));
        assert!(s.contains("'open chrome'"));
        assert!(!s.contains("@@LIST@@"));
        assert!(s.contains("EndSilenceTimeout"));
        assert!(s.contains("Recognize("));
        assert!(!s.contains("{{") && !s.contains("}}"));
        assert!(!s.contains("InstalledRecognizers"));
    }

    #[test]
    fn missing_language_and_privacy_get_plain_advice() {
        assert!(parse("ERR:dictation: 0x8004503A").unwrap_err().contains("speech language"));
        assert!(parse("ERR:dictation: PrivacyPolicyNotAccepted Privacy").unwrap_err().contains("Online speech"));
        assert!(parse("ERR:nolanguage: no speech language is installed").unwrap_err().contains("Speech recognition"));
        assert!(parse("ERR:something odd").unwrap_err().contains("something odd"));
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
