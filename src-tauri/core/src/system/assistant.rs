//! The agent's brain: understands what was said or typed and does it on Windows.
//!
//! No AI model, no account, no key and nothing online. A sentence is cut into steps by plain
//! rules (open an app, a Windows setting, a folder or a website, search, press a shortcut, type
//! some text), and each step is carried out through the normal Windows shell and keyboard, the
//! same way you would do it by hand.
//!
//! What it will never do: shut down, restart, sign out, delete or format anything. Words the
//! person spoke are never run as a command: an app is only ever started from a fixed list, from a
//! shortcut found in the Start menu, or from the Apps list Windows itself keeps.

/// One thing to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// A place or action from the agent's fixed list (see `agent`).
    Id(&'static str),
    /// Something the Windows shell opens: a program, a settings page, a folder or a web address.
    /// `name` is how to look for it in the Start menu if Windows cannot open `what` directly.
    Open { what: String, name: String },
    /// An app found by its name in the Start menu.
    App(String),
    /// A keyboard shortcut: the keys are held together, then let go.
    Keys(Vec<u8>),
    /// Text typed into the window that was just opened (or the one in front).
    Type(String),
    /// Something the agent answers itself.
    Info(Info),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Info {
    Time,
    Date,
}

/// What a sentence turned into.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub steps: Vec<Step>,
    /// Short phrases for what is being done ("opening Chrome"), in order.
    pub said: Vec<String>,
    /// Parts of the sentence that were not understood.
    pub missed: Vec<String>,
    /// Set when the request is one the agent never does.
    pub refused: Option<String>,
}

impl Plan {
    /// True when the sentence meant something to the agent (so the caller need not guess further).
    pub fn known(&self) -> bool {
        !self.steps.is_empty() || self.refused.is_some()
    }

    /// What the agent says back.
    pub fn reply(&self) -> String {
        if let Some(r) = &self.refused {
            return r.clone();
        }
        if self.said.is_empty() {
            return "I didn't understand that one. Try: open Chrome, open Notepad and write hello, or open Bluetooth settings.".into();
        }
        let mut s = join_said(&self.said);
        if !self.missed.is_empty() {
            s.push_str(&format!(" I couldn't work out: {}.", self.missed.join(", ")));
        }
        s
    }
}

fn join_said(said: &[String]) -> String {
    let mut out = match said.len() {
        0 => String::new(),
        1 => said[0].clone(),
        n => format!("{} and {}", said[..n - 1].join(", "), said[n - 1]),
    };
    if let Some(f) = out.get(..1) {
        let up = f.to_uppercase();
        out.replace_range(..1, &up);
    }
    out.push('.');
    out
}

// ------------------------------------------------------------------ the tables

enum Dest {
    Id(&'static str),
    Open(&'static str),
    Keys(&'static [u8]),
    Info(Info),
}

struct Entry {
    phrases: &'static [&'static str],
    dest: Dest,
    say: &'static str,
}

macro_rules! e {
    ($p:expr, $d:expr, $s:expr) => {
        Entry { phrases: $p, dest: $d, say: $s }
    };
}

const WIN: u8 = 0x5B;
const CTRL: u8 = 0x11;
const SHIFT: u8 = 0x10;

static ENTRIES: &[Entry] = &[
    // ---- places and Windows tools the agent already knows
    e!(&["downloads", "download folder", "downloads folder"], Dest::Id("downloads"), "opening Downloads"),
    e!(&["desktop folder", "desktop"], Dest::Id("desktop"), "opening the Desktop folder"),
    e!(&["documents", "documents folder", "my documents"], Dest::Id("documents"), "opening Documents"),
    e!(&["pictures", "pictures folder", "my pictures"], Dest::Id("pictures"), "opening Pictures"),
    e!(&["videos", "videos folder", "my videos"], Dest::Id("videos"), "opening Videos"),
    e!(&["music", "music folder", "my music"], Dest::Id("music"), "opening Music"),
    e!(&["this pc", "my computer", "computer", "my drives", "drives"], Dest::Id("thispc"), "opening This PC"),
    e!(&["recycle bin", "bin", "trash", "the bin"], Dest::Id("recyclebin"), "opening the Recycle Bin"),
    e!(&["task manager", "taskmgr", "processes"], Dest::Id("taskmgr"), "opening Task Manager"),
    e!(&["startup apps", "startup programs", "startup"], Dest::Id("startup"), "opening startup apps"),
    e!(&["storage", "storage settings", "storage sense", "disk space"], Dest::Id("storage"), "opening storage settings"),
    e!(&["windows update", "updates", "check for updates", "check for windows updates", "update windows"], Dest::Id("updates"), "opening Windows Update"),
    e!(&["bluetooth", "bluetooth settings", "bluetooth devices"], Dest::Id("bluetooth"), "opening Bluetooth settings"),
    e!(&["calculator", "calc"], Dest::Id("calc"), "opening Calculator"),
    e!(&["screenshot", "take a screenshot", "take screenshot", "snipping tool", "snip", "screen capture", "capture screen", "capture the screen"], Dest::Id("snip"), "getting the screenshot tool ready"),
    e!(&["notepad", "note pad", "text editor"], Dest::Id("notepad"), "opening Notepad"),
    e!(&["file explorer", "explorer", "windows explorer", "files", "file manager"], Dest::Id("explorer"), "opening File Explorer"),
    e!(&["control panel"], Dest::Id("control"), "opening Control Panel"),
    e!(&["device manager"], Dest::Id("devmgr"), "opening Device Manager"),
    e!(&["paint", "ms paint"], Dest::Id("paint"), "opening Paint"),
    e!(&["camera", "webcam"], Dest::Id("camera"), "opening the Camera"),
    e!(&["display settings", "display", "screen settings", "resolution", "brightness", "screen resolution"], Dest::Id("display"), "opening display settings"),
    e!(&["sound settings", "sound", "audio settings", "audio"], Dest::Id("sound"), "opening sound settings"),
    e!(&["wifi", "wi-fi", "wi fi", "wifi settings", "internet", "internet settings", "network", "network settings"], Dest::Id("wifi"), "opening Wi-Fi settings"),
    e!(&["installed apps", "apps settings", "apps and features", "uninstall apps", "programs"], Dest::Id("apps"), "opening installed apps"),
    e!(&["default apps"], Dest::Id("defaults"), "opening default apps"),
    e!(&["personalization", "personalisation", "personalize", "personalise"], Dest::Id("personalize"), "opening personalization"),
    e!(&["about this pc", "about", "pc specs", "system specs", "specs", "about my pc"], Dest::Id("about"), "opening About this PC"),
    e!(&["battery settings", "battery saver", "battery"], Dest::Id("batterysettings"), "opening battery settings"),
    e!(&["night light"], Dest::Id("nightlight"), "opening night light settings"),
    // ---- actions
    e!(&["lock the pc", "lock pc", "lock my pc", "lock the computer", "lock computer", "lock the screen", "lock screen", "lock my computer", "lock"], Dest::Id("lock"), "locking your PC"),
    e!(&["mute", "unmute", "mute the sound", "mute volume", "toggle mute", "mute the volume", "mute my pc"], Dest::Id("mute"), "toggling mute"),
    e!(&["volume up", "louder", "turn it up", "increase volume", "raise volume", "turn up the volume", "volume higher", "more volume"], Dest::Id("volup"), "turning the volume up"),
    e!(&["volume down", "quieter", "turn it down", "decrease volume", "lower volume", "turn down the volume", "volume lower", "less volume"], Dest::Id("voldown"), "turning the volume down"),
    e!(&["show desktop", "show the desktop", "minimize everything", "minimise everything", "minimize all", "minimize all windows", "minimise all windows", "hide all windows", "clear the screen"], Dest::Id("showdesktop"), "showing the desktop"),
    e!(&["start menu", "start", "windows menu", "windows key"], Dest::Keys(&[WIN]), "opening the Start menu"),
    e!(&["search windows", "windows search", "search"], Dest::Keys(&[WIN, 0x53]), "opening Windows search"),
    e!(&["task view", "all windows", "show all windows", "overview"], Dest::Keys(&[WIN, 0x09]), "showing all your windows"),
    e!(&["switch window", "switch windows", "next window", "alt tab"], Dest::Keys(&[0x12, 0x09]), "switching windows"),
    e!(&["quick settings", "action center", "control center"], Dest::Keys(&[WIN, 0x41]), "opening quick settings"),
    e!(&["notifications panel", "notification center", "notifications"], Dest::Keys(&[WIN, 0x4E]), "opening notifications"),
    e!(&["widgets"], Dest::Keys(&[WIN, 0x57]), "opening widgets"),
    e!(&["emoji", "emoji panel", "emojis"], Dest::Keys(&[WIN, 0xBE]), "opening the emoji panel"),
    e!(&["clipboard history", "clipboard"], Dest::Keys(&[WIN, 0x56]), "opening clipboard history"),
    e!(&["run dialog", "run box", "run command"], Dest::Keys(&[WIN, 0x52]), "opening the Run box"),
    e!(&["copy", "copy that", "copy this"], Dest::Keys(&[CTRL, 0x43]), "copying"),
    e!(&["paste", "paste that", "paste it"], Dest::Keys(&[CTRL, 0x56]), "pasting"),
    e!(&["cut", "cut that"], Dest::Keys(&[CTRL, 0x58]), "cutting"),
    e!(&["select all", "select everything"], Dest::Keys(&[CTRL, 0x41]), "selecting everything"),
    e!(&["undo", "undo that"], Dest::Keys(&[CTRL, 0x5A]), "undoing"),
    e!(&["redo", "redo that"], Dest::Keys(&[CTRL, 0x59]), "redoing"),
    e!(&["save", "save it", "save the file", "save this"], Dest::Keys(&[CTRL, 0x53]), "saving"),
    e!(&["new tab", "open new tab", "open a new tab"], Dest::Keys(&[CTRL, 0x54]), "opening a new tab"),
    e!(&["press enter", "enter", "hit enter"], Dest::Keys(&[0x0D]), "pressing Enter"),
    e!(&["press escape", "escape"], Dest::Keys(&[0x1B]), "pressing Escape"),
    e!(&["press tab", "tab"], Dest::Keys(&[0x09]), "pressing Tab"),
    e!(&["play", "pause", "play pause", "play music", "pause music", "resume music", "resume", "stop music"], Dest::Keys(&[0xB3]), "toggling play and pause"),
    e!(&["next song", "next track", "skip song", "skip", "next"], Dest::Keys(&[0xB0]), "skipping to the next track"),
    e!(&["previous song", "previous track", "last song", "go back a song"], Dest::Keys(&[0xB1]), "going back a track"),
    e!(&["screenshot of the screen", "print screen", "full screenshot"], Dest::Keys(&[WIN, SHIFT, 0x53]), "taking a screenshot"),
    e!(&["what time is it", "whats the time", "what is the time", "time", "tell me the time", "current time", "what time"], Dest::Info(Info::Time), "checking the time"),
    e!(&["what is the date", "whats the date", "what day is it", "date", "todays date", "what is todays date", "whats todays date", "what date is it"], Dest::Info(Info::Date), "checking the date"),
    // ---- programs found by the shell (App Paths or the PATH)
    e!(&["chrome", "google chrome"], Dest::Open("chrome"), "opening Chrome"),
    e!(&["firefox", "mozilla firefox", "mozilla", "fire fox"], Dest::Open("firefox"), "opening Firefox"),
    e!(&["edge", "microsoft edge"], Dest::Open("msedge"), "opening Edge"),
    e!(&["brave", "brave browser"], Dest::Open("brave"), "opening Brave"),
    e!(&["opera", "opera gx"], Dest::Open("opera"), "opening Opera"),
    e!(&["vivaldi"], Dest::Open("vivaldi"), "opening Vivaldi"),
    e!(&["word", "microsoft word", "ms word"], Dest::Open("winword"), "opening Word"),
    e!(&["excel", "microsoft excel", "ms excel"], Dest::Open("excel"), "opening Excel"),
    e!(&["powerpoint", "power point", "microsoft powerpoint"], Dest::Open("powerpnt"), "opening PowerPoint"),
    e!(&["outlook", "microsoft outlook"], Dest::Open("outlook"), "opening Outlook"),
    e!(&["onenote", "one note"], Dest::Open("onenote"), "opening OneNote"),
    e!(&["vs code", "visual studio code", "vscode", "code editor"], Dest::Open("code"), "opening VS Code"),
    e!(&["terminal", "windows terminal"], Dest::Open("wt"), "opening Windows Terminal"),
    e!(&["command prompt", "cmd", "command line"], Dest::Open("cmd"), "opening Command Prompt"),
    e!(&["powershell", "power shell"], Dest::Open("powershell"), "opening PowerShell"),
    e!(&["wordpad", "word pad"], Dest::Open("wordpad"), "opening WordPad"),
    e!(&["registry editor", "regedit", "registry"], Dest::Open("regedit"), "opening the Registry Editor"),
    e!(&["services"], Dest::Open("services.msc"), "opening Services"),
    e!(&["disk management"], Dest::Open("diskmgmt.msc"), "opening Disk Management"),
    e!(&["event viewer"], Dest::Open("eventvwr.msc"), "opening Event Viewer"),
    e!(&["resource monitor"], Dest::Open("resmon"), "opening Resource Monitor"),
    e!(&["system information", "system info", "msinfo"], Dest::Open("msinfo32"), "opening System Information"),
    e!(&["disk cleanup"], Dest::Open("cleanmgr"), "opening Disk Cleanup"),
    e!(&["on screen keyboard", "onscreen keyboard", "screen keyboard"], Dest::Open("osk"), "opening the on-screen keyboard"),
    e!(&["magnifier", "magnify"], Dest::Open("magnify"), "opening the Magnifier"),
    e!(&["narrator"], Dest::Open("narrator"), "opening Narrator"),
    // ---- Windows apps with their own address
    e!(&["settings", "windows settings", "setting", "pc settings"], Dest::Open("ms-settings:"), "opening Windows Settings"),
    e!(&["photos", "photo app", "photos app", "gallery"], Dest::Open("ms-photos:"), "opening Photos"),
    e!(&["microsoft store", "store", "app store", "windows store"], Dest::Open("ms-windows-store:"), "opening the Microsoft Store"),
    e!(&["clock", "alarms", "alarm", "timer", "stopwatch", "alarms and clock"], Dest::Open("ms-clock:"), "opening Clock"),
    e!(&["calendar", "outlook calendar"], Dest::Open("outlookcal:"), "opening Calendar"),
    e!(&["game bar", "xbox game bar"], Dest::Open("ms-gamebar:"), "opening the Game Bar"),
    e!(&["windows security", "security", "virus protection", "defender", "windows defender", "antivirus"], Dest::Open("windowsdefender:"), "opening Windows Security"),
    // ---- more Windows settings pages
    e!(&["notification settings"], Dest::Open("ms-settings:notifications"), "opening notification settings"),
    e!(&["power and sleep", "power settings", "sleep settings", "power plan", "power options", "power"], Dest::Open("ms-settings:powersleep"), "opening power settings"),
    e!(&["airplane mode", "flight mode"], Dest::Open("ms-settings:network-airplanemode"), "opening airplane mode"),
    e!(&["vpn", "vpn settings"], Dest::Open("ms-settings:network-vpn"), "opening VPN settings"),
    e!(&["proxy", "proxy settings"], Dest::Open("ms-settings:network-proxy"), "opening proxy settings"),
    e!(&["ethernet", "ethernet settings"], Dest::Open("ms-settings:network-ethernet"), "opening Ethernet settings"),
    e!(&["hotspot", "mobile hotspot"], Dest::Open("ms-settings:network-mobilehotspot"), "opening the mobile hotspot"),
    e!(&["printers", "printer settings", "printer", "scanners", "printers and scanners"], Dest::Open("ms-settings:printers"), "opening printers"),
    e!(&["mouse settings", "mouse", "mouse pointer", "cursor settings"], Dest::Open("ms-settings:mousetouchpad"), "opening mouse settings"),
    e!(&["touchpad", "touchpad settings"], Dest::Open("ms-settings:devices-touchpad"), "opening touchpad settings"),
    e!(&["keyboard settings", "typing settings", "typing"], Dest::Open("ms-settings:typing"), "opening typing settings"),
    e!(&["usb settings", "usb"], Dest::Open("ms-settings:usb"), "opening USB settings"),
    e!(&["autoplay"], Dest::Open("ms-settings:autoplay"), "opening AutoPlay settings"),
    e!(&["accounts", "account settings", "your info", "my account"], Dest::Open("ms-settings:yourinfo"), "opening your account settings"),
    e!(&["sign in options", "signin options", "password settings", "windows hello", "pin settings"], Dest::Open("ms-settings:signinoptions"), "opening sign-in options"),
    e!(&["email accounts", "email and accounts"], Dest::Open("ms-settings:emailandaccounts"), "opening email accounts"),
    e!(&["date and time", "time and date", "time settings", "date settings", "clock settings", "time zone", "timezone"], Dest::Open("ms-settings:dateandtime"), "opening date and time settings"),
    e!(&["language settings", "language", "region", "region settings", "languages"], Dest::Open("ms-settings:regionlanguage"), "opening language settings"),
    e!(&["speech settings", "speech", "voice settings"], Dest::Open("ms-settings:speech"), "opening speech settings"),
    e!(&["privacy", "privacy settings"], Dest::Open("ms-settings:privacy"), "opening privacy settings"),
    e!(&["microphone settings", "microphone privacy", "microphone", "mic settings"], Dest::Open("ms-settings:privacy-microphone"), "opening microphone privacy settings"),
    e!(&["camera settings", "camera privacy"], Dest::Open("ms-settings:privacy-webcam"), "opening camera privacy settings"),
    e!(&["location settings", "location privacy", "location"], Dest::Open("ms-settings:privacy-location"), "opening location settings"),
    e!(&["background", "desktop background", "wallpaper", "change wallpaper", "background settings", "change background"], Dest::Open("ms-settings:personalization-background"), "opening background settings"),
    e!(&["colors", "colours", "accent color", "dark mode", "light mode", "color settings", "colour settings", "dark theme", "light theme"], Dest::Open("ms-settings:colors"), "opening color settings"),
    e!(&["lock screen settings"], Dest::Open("ms-settings:lockscreen"), "opening lock screen settings"),
    e!(&["themes", "theme settings", "change theme", "theme"], Dest::Open("ms-settings:themes"), "opening themes"),
    e!(&["fonts", "font settings"], Dest::Open("ms-settings:fonts"), "opening fonts"),
    e!(&["taskbar settings", "taskbar"], Dest::Open("ms-settings:taskbar"), "opening taskbar settings"),
    e!(&["start settings"], Dest::Open("ms-settings:personalization-start"), "opening Start settings"),
    e!(&["backup", "backup settings", "windows backup"], Dest::Open("ms-settings:backup"), "opening backup settings"),
    e!(&["recovery", "reset this pc", "reset pc", "recovery options"], Dest::Open("ms-settings:recovery"), "opening recovery options"),
    e!(&["troubleshoot", "troubleshooter", "troubleshooters", "troubleshoot settings"], Dest::Open("ms-settings:troubleshoot"), "opening troubleshooters"),
    e!(&["activation", "windows activation"], Dest::Open("ms-settings:activation"), "opening activation settings"),
    e!(&["developer settings", "for developers", "developer mode"], Dest::Open("ms-settings:developers"), "opening developer settings"),
    e!(&["gaming", "game settings", "gaming settings"], Dest::Open("ms-settings:gaming-gamebar"), "opening gaming settings"),
    e!(&["game mode settings", "windows game mode"], Dest::Open("ms-settings:gaming-gamemode"), "opening Game Mode settings"),
    e!(&["accessibility", "ease of access", "accessibility settings"], Dest::Open("ms-settings:easeofaccess"), "opening accessibility settings"),
    e!(&["focus assist", "focus settings", "do not disturb", "focus"], Dest::Open("ms-settings:quiethours"), "opening focus settings"),
    e!(&["multitasking", "snap windows", "snap settings"], Dest::Open("ms-settings:multitasking"), "opening multitasking settings"),
    e!(&["clipboard settings"], Dest::Open("ms-settings:clipboard"), "opening clipboard settings"),
    e!(&["optional features", "windows features"], Dest::Open("ms-settings:optionalfeatures"), "opening optional features"),
    e!(&["data usage"], Dest::Open("ms-settings:datausage"), "opening data usage"),
    // ---- folders
    e!(&["appdata", "app data"], Dest::Open("shell:AppData"), "opening AppData"),
    e!(&["startup folder"], Dest::Open("shell:Startup"), "opening the Startup folder"),
    e!(&["program files"], Dest::Open("shell:ProgramFiles"), "opening Program Files"),
    e!(&["user folder", "home folder", "my user folder", "profile folder"], Dest::Open("shell:Profile"), "opening your user folder"),
    // ---- websites
    e!(&["youtube", "you tube"], Dest::Open("https://www.youtube.com"), "opening YouTube"),
    e!(&["gmail", "my email", "my emails", "email", "emails", "inbox"], Dest::Open("https://mail.google.com"), "opening Gmail"),
    e!(&["google", "google search"], Dest::Open("https://www.google.com"), "opening Google"),
    e!(&["google drive", "drive"], Dest::Open("https://drive.google.com"), "opening Google Drive"),
    e!(&["google docs", "docs"], Dest::Open("https://docs.google.com"), "opening Google Docs"),
    e!(&["google sheets", "sheets"], Dest::Open("https://sheets.google.com"), "opening Google Sheets"),
    e!(&["google slides", "slides"], Dest::Open("https://slides.google.com"), "opening Google Slides"),
    e!(&["google calendar"], Dest::Open("https://calendar.google.com"), "opening Google Calendar"),
    e!(&["google maps", "maps", "map"], Dest::Open("https://www.google.com/maps"), "opening Google Maps"),
    e!(&["google translate", "translate", "translator"], Dest::Open("https://translate.google.com"), "opening Google Translate"),
    e!(&["facebook"], Dest::Open("https://www.facebook.com"), "opening Facebook"),
    e!(&["instagram"], Dest::Open("https://www.instagram.com"), "opening Instagram"),
    e!(&["twitter"], Dest::Open("https://x.com"), "opening X"),
    e!(&["linkedin", "linked in"], Dest::Open("https://www.linkedin.com"), "opening LinkedIn"),
    e!(&["github", "git hub"], Dest::Open("https://github.com"), "opening GitHub"),
    e!(&["reddit"], Dest::Open("https://www.reddit.com"), "opening Reddit"),
    e!(&["netflix"], Dest::Open("https://www.netflix.com"), "opening Netflix"),
    e!(&["whatsapp web"], Dest::Open("https://web.whatsapp.com"), "opening WhatsApp Web"),
    e!(&["chatgpt", "chat gpt"], Dest::Open("https://chatgpt.com"), "opening ChatGPT"),
    e!(&["claude", "claude ai"], Dest::Open("https://claude.ai"), "opening Claude"),
    e!(&["amazon"], Dest::Open("https://www.amazon.com"), "opening Amazon"),
    e!(&["wikipedia"], Dest::Open("https://www.wikipedia.org"), "opening Wikipedia"),
    e!(&["twitch"], Dest::Open("https://www.twitch.tv"), "opening Twitch"),
    e!(&["tiktok", "tik tok"], Dest::Open("https://www.tiktok.com"), "opening TikTok"),
    e!(&["pinterest"], Dest::Open("https://www.pinterest.com"), "opening Pinterest"),
    e!(&["upwork"], Dest::Open("https://www.upwork.com"), "opening Upwork"),
    e!(&["fiverr"], Dest::Open("https://www.fiverr.com"), "opening Fiverr"),
    e!(&["canva"], Dest::Open("https://www.canva.com"), "opening Canva"),
    e!(&["figma"], Dest::Open("https://www.figma.com"), "opening Figma"),
    e!(&["notion"], Dest::Open("https://www.notion.so"), "opening Notion"),
    e!(&["nexora website", "nexora site"], Dest::Open("https://nexorabeta.vercel.app"), "opening the NEXORA website"),
];

/// Words that start a request. Longest first, so "take me to" wins over "take".
const VERBS: &[&str] = &[
    "take me to", "bring up", "pull up", "fire up", "switch to", "let me see", "go to", "show me", "launch", "start", "open", "run", "show", "visit", "load", "check", "display", "begin",
];

/// Said at the front of a sentence out of politeness; skipped.
const POLITE: &[&str] = &[
    "hey nexora ", "hey nex ", "hey mira ", "hey agent ", "hey ", "okay ", "ok ", "please ", "nexora ", "nex ", "mira ", "agent ", "can you ", "could you ", "would you ", "will you ", "i want you to ", "i would like you to ", "i want to ", "i would like to ", "i need you to ", "i need to ", "go ahead and ", "just ", "kindly ", "now ",
];

/// Words that mean the request is one the agent never does.
const NEVER: &[&str] = &["shutdown", "shut down", "restart", "reboot", "sign out", "signout", "log off", "logoff", "format", "delete", "erase", "wipe", "turn off the pc", "turn off the computer", "power off", "hibernate", "kill"];

// ------------------------------------------------------------------ small helpers

/// Lowercase words only: letters, digits and the dots and dashes inside words ("wi-fi", "a.com").
fn norm(s: &str) -> String {
    let chars: Vec<char> = s.to_lowercase().chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        let inner = i > 0 && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric()) && chars[i - 1].is_alphanumeric();
        if c.is_alphanumeric() || (inner && (c == '.' || c == '-')) {
            out.push(c);
        } else if c != '\'' && c != '’' {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has_phrase(text: &str, phrase: &str) -> bool {
    text == phrase || format!(" {text} ").contains(&format!(" {phrase} "))
}

/// Percent-encodes `s` for a web address or search query.
/// Everything the agent knows how to be told, as spoken phrases ("chrome", "open chrome", ...), for
/// the fallback of the Speak listener when Windows refuses free dictation.
pub fn spoken_phrases() -> Vec<String> {
    let mut out = Vec::new();
    for e in ENTRIES {
        for p in e.phrases {
            out.push((*p).to_string());
            out.push(format!("open {p}"));
        }
    }
    out
}

pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn title(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn step_of(e: &Entry) -> Step {
    match &e.dest {
        Dest::Id(id) => Step::Id(id),
        Dest::Open(w) => Step::Open { what: (*w).into(), name: e.phrases[0].into() },
        Dest::Keys(k) => Step::Keys(k.to_vec()),
        Dest::Info(i) => Step::Info(*i),
    }
}

/// The entry whose phrase is exactly `t`.
fn exact(t: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.phrases.contains(&t))
}

/// The entry with the longest phrase found inside `t`.
fn contained(t: &str) -> Option<&'static Entry> {
    ENTRIES
        .iter()
        .flat_map(|e| e.phrases.iter().map(move |p| (e, *p)))
        .filter(|(_, p)| p.len() >= 4 && has_phrase(t, p))
        .max_by_key(|(_, p)| p.len())
        .map(|(e, _)| e)
}

/// `t` without its leading request word, and whether there was one.
fn strip_verb(t: &str) -> (&str, bool) {
    for v in VERBS {
        if t == *v {
            return ("", true);
        }
        if let Some(rest) = t.strip_prefix(v).and_then(|r| r.strip_prefix(' ')) {
            return (rest, true);
        }
    }
    (t, false)
}

fn strip_filler(t: &str) -> String {
    let mut s = t.to_string();
    loop {
        let before = s.clone();
        for a in ["the ", "my ", "a ", "an ", "up ", "me ", "to "] {
            if let Some(r) = s.strip_prefix(a) {
                s = r.to_string();
            }
        }
        for a in [" app", " application", " program", " window", " please", " for me", " now", " thanks", " folder please", " software"] {
            if let Some(r) = s.strip_suffix(a) {
                s = r.to_string();
            }
        }
        if s == before {
            return s;
        }
    }
}

fn drive_letter(t: &str) -> Option<char> {
    let w: Vec<&str> = t.split(' ').collect();
    let one = |s: &str| {
        let mut c = s.chars();
        match (c.next(), c.next()) {
            (Some(l), None) if l.is_ascii_lowercase() => Some(l),
            _ => None,
        }
    };
    match w.as_slice() {
        ["drive", l] | ["local", "disk", l] | ["disk", l] => one(l),
        [l, "drive"] => one(l),
        _ => None,
    }
}

fn domain(t: &str) -> Option<String> {
    let d = t.replace(" dot ", ".");
    if d.contains(' ') || !d.contains('.') {
        return None;
    }
    let labels: Vec<&str> = d.split('.').collect();
    let tld = labels.last()?;
    let ok = labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic());
    ok.then_some(d)
}

const ENGINES: &[&str] = &["youtube", "google", "bing", "amazon", "wikipedia", "github", "reddit", "maps", "google maps", "duckduckgo"];

fn search_url(engine: &str, q: &str) -> (String, &'static str) {
    let q = encode(q);
    match engine {
        "youtube" => (format!("https://www.youtube.com/results?search_query={q}"), "YouTube"),
        "bing" => (format!("https://www.bing.com/search?q={q}"), "Bing"),
        "amazon" => (format!("https://www.amazon.com/s?k={q}"), "Amazon"),
        "wikipedia" => (format!("https://en.wikipedia.org/w/index.php?search={q}"), "Wikipedia"),
        "github" => (format!("https://github.com/search?q={q}"), "GitHub"),
        "reddit" => (format!("https://www.reddit.com/search/?q={q}"), "Reddit"),
        "maps" | "google maps" => (format!("https://www.google.com/maps/search/{q}"), "Google Maps"),
        "duckduckgo" => (format!("https://duckduckgo.com/?q={q}"), "DuckDuckGo"),
        _ => (format!("https://www.google.com/search?q={q}"), "Google"),
    }
}

/// "search for cats on youtube", "look up rust", "find my invoice": a web search or a file search.
fn search_step(p: &str) -> Option<(Step, String)> {
    const FILES: &[&str] = &["search my computer for", "search my pc for", "search my files for", "find files named", "find file named", "find a file named", "find file called", "find files called", "find the file", "find file", "find files", "find"];
    const WEB: &[&str] = &["search the web for", "search web for", "search for", "search up", "look up", "lookup", "search", "google"];
    let strip = |list: &[&str]| list.iter().find_map(|pre| p.strip_prefix(pre).and_then(|r| r.strip_prefix(' ')).map(str::to_string));
    if let Some(q) = strip(FILES) {
        let q = q.trim_start_matches("named ").trim_start_matches("called ").trim().to_string();
        if q.is_empty() {
            return None;
        }
        let what = format!("search-ms:displayname=Search%20Results&query={}", encode(&q));
        return Some((Step::Open { what, name: "search".into() }, format!("searching your PC for {q}")));
    }
    let (mut q, mut engine) = (strip(WEB), String::new());
    if q.is_none() {
        // "play lofi on youtube"
        if let Some(r) = p.strip_prefix("play ").and_then(|r| r.strip_suffix(" on youtube")) {
            q = Some(r.to_string());
            engine = "youtube".into();
        }
    }
    let mut q = q?;
    for en in ENGINES {
        if let Some(r) = q.strip_prefix(&format!("{en} for ")) {
            engine = (*en).into();
            q = r.to_string();
            break;
        }
        for join in [" on ", " in ", " from ", " at "] {
            if let Some(r) = q.strip_suffix(&format!("{join}{en}")) {
                engine = (*en).into();
                q = r.to_string();
                break;
            }
        }
    }
    let q = q.trim().to_string();
    if q.is_empty() {
        return None;
    }
    let (url, site) = search_url(&engine, &q);
    Some((Step::Open { what: url, name: "browser".into() }, format!("searching {site} for {q}")))
}

/// Could `t` be the start of a command of its own? Decides whether "and" splits a sentence.
fn starts_command(t: &str) -> bool {
    let (rest, verb) = strip_verb(t);
    verb || exact(t).is_some() || exact(&strip_filler(rest)).is_some() || search_step(t).is_some()
}

/// One piece of a sentence: a step and the short phrase for it.
fn parse_part(p: &str, inherit: bool) -> Option<(Step, String)> {
    if let Some(e) = exact(p) {
        return Some((step_of(e), e.say.into()));
    }
    if let Some(found) = search_step(p) {
        return Some(found);
    }
    let (rest, verb) = strip_verb(p);
    let rest = strip_filler(rest);
    if rest.is_empty() {
        return None;
    }
    if let Some(e) = exact(&rest) {
        return Some((step_of(e), e.say.into()));
    }
    if let Some(l) = drive_letter(&rest) {
        let up = l.to_ascii_uppercase();
        return Some((Step::Open { what: format!("{up}:\\"), name: format!("drive {l}") }, format!("opening drive {up}")));
    }
    if verb || inherit {
        if let Some(d) = domain(&rest) {
            return Some((Step::Open { what: format!("https://{d}"), name: "browser".into() }, format!("opening {d}")));
        }
        if let Some(e) = contained(&rest) {
            return Some((step_of(e), e.say.into()));
        }
    }
    if verb && rest.split(' ').count() <= 4 {
        return Some((Step::App(rest.clone()), format!("opening {}", title(&rest))));
    }
    None
}

/// Splits a sentence at "and", "then" and "after that", but only where a new command follows.
fn split_commands(head: &str) -> Vec<String> {
    let words: Vec<&str> = head.split(' ').filter(|w| !w.is_empty()).collect();
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    let mut i = 0;
    while i < words.len() {
        let sep = match (words[i], words.get(i + 1).copied()) {
            ("and", Some("then")) | ("after", Some("that")) => 2,
            ("and", _) | ("then", _) | ("also", _) => 1,
            _ => 0,
        };
        if sep > 0 && !parts.last().is_some_and(|p| p.is_empty()) {
            let after = words[i + sep..].join(" ");
            if starts_command(&after) {
                parts.push(Vec::new());
                i += sep;
                continue;
            }
        }
        parts.last_mut().expect("one part always exists").push(words[i]);
        i += 1;
    }
    parts.into_iter().map(|p| p.join(" ")).filter(|p| !p.is_empty()).collect()
}

fn is_word_char(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

/// Where the typing starts: the first "write", "type" or "dictate" standing as a word of its own.
fn typing_split(raw: &str) -> (&str, Option<&str>) {
    let low = raw.to_ascii_lowercase();
    let bytes = low.as_bytes();
    let mut best: Option<(usize, usize)> = None;
    for kw in ["write", "type", "dictate"] {
        let mut from = 0;
        while let Some(at) = low[from..].find(kw) {
            let s = from + at;
            let e = s + kw.len();
            let before = s == 0 || !is_word_char(bytes[s - 1]);
            let after = e >= bytes.len() || !is_word_char(bytes[e]);
            if before && after {
                match best {
                    Some((b, _)) if b <= s => {}
                    _ => best = Some((s, e)),
                }
                break;
            }
            from = e;
        }
    }
    match best {
        Some((s, e)) => (&raw[..s], Some(&raw[e..])),
        None => (raw, None),
    }
}

/// The text to type: the lead-in words are dropped, "new line" becomes a line break and the first
/// letter of each line is a capital (speech comes back in lower case).
pub fn clean_text(rest: &str) -> String {
    let mut s = rest.trim();
    loop {
        let low = s.to_ascii_lowercase();
        let mut cut = 0;
        for lead in ["this: ", "this:", "that: ", "that:", "down ", "this ", "that ", "the following ", "the text ", "the words ", "a note saying ", "a note ", "a message saying ", "saying ", "in it ", "into it ", "in there ", "there ", "it ", ": ", ":", ", ", ",", "- ", "-", "for me "] {
            if low.starts_with(lead) {
                cut = lead.len();
                break;
            }
        }
        if cut == 0 {
            break;
        }
        s = s[cut..].trim_start();
    }
    let s = s.trim().trim_matches(|c| c == '"' || c == '“' || c == '”').trim();
    let words: Vec<&str> = s.split_whitespace().collect();
    let mut out = String::new();
    let mut cap = true;
    let mut glue = true;
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let next = words.get(i + 1).map(|n| n.to_ascii_lowercase());
        let lw = w.to_ascii_lowercase();
        if (lw == "new" || lw == "next") && matches!(next.as_deref(), Some("line")) {
            out.push('\n');
            cap = true;
            glue = true;
            i += 2;
            continue;
        }
        if lw == "new" && matches!(next.as_deref(), Some("paragraph")) {
            out.push_str("\n\n");
            cap = true;
            glue = true;
            i += 2;
            continue;
        }
        if !glue {
            out.push(' ');
        }
        if cap {
            let mut c = w.chars();
            if let Some(f) = c.next() {
                out.extend(f.to_uppercase());
                out.push_str(c.as_str());
            }
        } else {
            out.push_str(w);
        }
        cap = false;
        glue = false;
        i += 1;
    }
    out.trim_end().to_string()
}

fn strip_polite(mut raw: &str) -> &str {
    raw = raw.trim();
    loop {
        let low = raw.to_ascii_lowercase();
        match POLITE.iter().find(|p| low.starts_with(**p)) {
            Some(p) => raw = raw[p.len()..].trim_start(),
            None => break,
        }
    }
    raw
}

/// Turns a sentence into steps.
pub fn plan(text: &str) -> Plan {
    let mut plan = Plan::default();
    let raw = strip_polite(text);
    if raw.is_empty() {
        return plan;
    }
    // Typing: everything after "write" or "type" is the text, not more commands.
    let (head, typed) = typing_split(raw);
    let head_text = head.replace(',', " and ");
    let mut head_n = norm(&head_text);
    // "open notepad and" (then "write ...") ends in a joining word: drop it.
    while let Some(r) = head_n.strip_suffix(" and").or_else(|| head_n.strip_suffix(" then")) {
        head_n = r.to_string();
    }
    if NEVER.iter().any(|w| has_phrase(&head_n, w)) {
        plan.refused = Some("I never shut down, restart, sign out or delete things, so nothing gets lost. You can do that one yourself.".into());
        return plan;
    }
    if head_n.contains("nexora") || head_n.contains("super agent") {
        // About NEXORA itself: the buddy's own commands handle that.
        return plan;
    }
    for (i, part) in split_commands(&head_n).iter().enumerate() {
        match parse_part(part, i > 0) {
            Some((step, say)) => {
                plan.steps.push(step);
                plan.said.push(say);
            }
            None => plan.missed.push(part.clone()),
        }
    }
    if let Some(t) = typed {
        let t = clean_text(t);
        if t.is_empty() {
            plan.missed.push("what to write".into());
        } else {
            plan.said.push(if plan.steps.is_empty() { "typing that for you".into() } else { "typing your text".into() });
            plan.steps.push(Step::Type(t.chars().take(4000).collect()));
        }
    }
    if plan.steps.is_empty() {
        plan.said.clear();
    }
    plan
}

// ------------------------------------------------------------------ finding apps

/// The best Start menu entry for a spoken app name: an exact name first, then a name that starts
/// with it, then one that holds all its words (the shortest wins). Returns an index into `names`.
pub fn best_match(name: &str, names: &[String]) -> Option<usize> {
    let want = norm(name);
    if want.is_empty() {
        return None;
    }
    let words: Vec<&str> = want.split(' ').collect();
    names
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let n = norm(n);
            let rank = if n == want {
                0
            } else if n.starts_with(&want) || words.iter().all(|w| has_phrase(&n, w)) {
                1
            } else {
                return None;
            };
            Some((rank, n.len(), i))
        })
        .min()
        .map(|(_, _, i)| i)
}

// ------------------------------------------------------------------ doing it

/// Carries the plan out. Returns what to say.
pub fn run(plan: &Plan) -> Result<String, String> {
    #[cfg(windows)]
    {
        exec::run(plan)
    }
    #[cfg(not(windows))]
    {
        let _ = plan;
        Err("Windows only.".into())
    }
}

#[cfg(windows)]
mod exec {
    use super::*;
    use crate::platform::shell::shell_open;
    use crate::platform::{hidden_command, system_tool};
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    type Hwnd = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyInput {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        data: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }
    #[repr(C)]
    union InputData {
        ki: KeyInput,
        mi: MouseInput,
    }
    #[repr(C)]
    struct Input {
        kind: u32,
        u: InputData,
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: unsafe extern "system" fn(Hwnd, isize) -> i32, lp: isize) -> i32;
        fn IsWindowVisible(h: Hwnd) -> i32;
        fn GetWindowTextLengthW(h: Hwnd) -> i32;
        fn GetClassNameW(h: Hwnd, buf: *mut u16, n: i32) -> i32;
        fn GetWindowThreadProcessId(h: Hwnd, pid: *mut u32) -> u32;
        fn GetWindowLongW(h: Hwnd, idx: i32) -> i32;
        fn GetWindow(h: Hwnd, cmd: u32) -> Hwnd;
        fn SetForegroundWindow(h: Hwnd) -> i32;
        fn GetForegroundWindow() -> Hwnd;
        fn IsIconic(h: Hwnd) -> i32;
        fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
        fn SendInput(n: u32, inputs: *const Input, size: i32) -> u32;
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmGetWindowAttribute(h: Hwnd, attr: u32, value: *mut c_void, size: u32) -> i32;
    }

    fn pause(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    unsafe extern "system" fn collect(h: Hwnd, lp: isize) -> i32 {
        let out = &mut *(lp as *mut Vec<isize>);
        if IsWindowVisible(h) == 0 || GetWindowTextLengthW(h) == 0 {
            return 1;
        }
        let ex = GetWindowLongW(h, -20) as u32;
        let appwin = ex & 0x0004_0000 != 0;
        if (!GetWindow(h, 4).is_null() && !appwin) || ex & 0x80 != 0 {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, 14, &mut cloaked as *mut u32 as *mut c_void, 4);
        if cloaked != 0 {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == std::process::id() {
            return 1;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, cls.as_mut_ptr(), 64);
        let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        if matches!(class.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "NexoraBar" | "Windows.UI.Core.CoreWindow") {
            return 1;
        }
        out.push(h as isize);
        1
    }

    /// Visible program windows, front to back, never NEXORA's own.
    fn windows() -> Vec<isize> {
        let mut v: Vec<isize> = Vec::new();
        // SAFETY: the callback only reads windows and pushes into the vector we pass.
        unsafe {
            EnumWindows(collect, &mut v as *mut Vec<isize> as isize);
        }
        v
    }

    fn bring_forward(h: isize) -> bool {
        let hw = h as Hwnd;
        // SAFETY: plain window calls on a handle we just enumerated; a stale handle just fails.
        unsafe {
            if IsIconic(hw) != 0 {
                ShowWindow(hw, 9);
            }
            // A tap on Alt lets this process take the front, as Windows allows for the program the
            // person just used.
            keybd_event(0x12, 0, 0, 0);
            keybd_event(0x12, 0, 2, 0);
            for _ in 0..12 {
                SetForegroundWindow(hw);
                pause(60);
                if GetForegroundWindow() == hw {
                    return true;
                }
            }
        }
        false
    }

    fn press(keys: &[u8]) {
        // SAFETY: ordinary keyboard events, the same a keyboard sends.
        unsafe {
            for &k in keys {
                keybd_event(k, 0, 0, 0);
            }
            for &k in keys.iter().rev() {
                keybd_event(k, 0, 2, 0);
            }
        }
    }

    /// Types `text` into whatever has the keyboard focus, letter by letter as Unicode.
    fn type_text(text: &str) {
        let key = |vk: u16, scan: u16, flags: u32| Input { kind: 1, u: InputData { ki: KeyInput { vk, scan, flags, time: 0, extra: 0 } } };
        let mut batch: Vec<Input> = Vec::new();
        let flush = |b: &mut Vec<Input>| {
            if !b.is_empty() {
                // SAFETY: an array of well-formed INPUT records, and its real size.
                unsafe {
                    SendInput(b.len() as u32, b.as_ptr(), std::mem::size_of::<Input>() as i32);
                }
                b.clear();
                pause(12);
            }
        };
        for u in text.encode_utf16() {
            match u {
                0x0A => {
                    batch.push(key(0x0D, 0, 0));
                    batch.push(key(0x0D, 0, 2));
                }
                0x0D => {}
                0x09 => {
                    batch.push(key(0x09, 0, 0));
                    batch.push(key(0x09, 0, 2));
                }
                _ => {
                    batch.push(key(0, u, 4));
                    batch.push(key(0, u, 4 | 2));
                }
            }
            if batch.len() >= 40 {
                flush(&mut batch);
            }
        }
        flush(&mut batch);
    }

    fn app_paths_has(exe: &str) -> bool {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        let sub = format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe}");
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().any(|root| RegKey::predef(*root).open_subkey(&sub).is_ok())
    }

    /// True when Windows can start `what`: an address, a path, or a program it can find.
    fn can_start(what: &str) -> bool {
        if what.contains(':') || what.contains('\\') {
            return true;
        }
        let exe = if what.contains('.') { what.to_string() } else { format!("{what}.exe") };
        if app_paths_has(&exe) {
            return true;
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        let sys = std::env::var_os("SystemRoot").map(std::path::PathBuf::from);
        std::env::split_paths(&path).chain(sys.clone()).chain(sys.map(|s| s.join("System32"))).any(|d| d.join(&exe).exists())
    }

    fn start_menu_entries() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for var in ["ProgramData", "APPDATA"] {
            let Some(base) = std::env::var_os(var) else { continue };
            let dir = std::path::PathBuf::from(base).join("Microsoft\\Windows\\Start Menu\\Programs");
            for e in walkdir::WalkDir::new(dir).max_depth(4).into_iter().flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let low = stem.to_lowercase();
                    if !["uninstall", "readme", "help", "documentation", "release notes"].iter().any(|w| low.contains(w)) {
                        out.push((stem, p.to_string_lossy().into_owned()));
                    }
                }
            }
        }
        out
    }

    /// Store apps and anything else the Start menu lists, as Windows itself reports them.
    fn start_apps() -> Vec<(String, String)> {
        let out = hidden_command(&system_tool("WindowsPowerShell\\v1.0\\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-Command", "Get-StartApps | ForEach-Object { $_.Name + '|' + $_.AppID }"])
            .output();
        let Ok(out) = out else { return Vec::new() };
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.rsplit_once('|'))
            .map(|(n, id)| (n.trim().to_string(), id.trim().to_string()))
            .filter(|(n, id)| !n.is_empty() && !id.is_empty())
            .collect()
    }

    fn open_app(name: &str) -> Result<(), String> {
        let menu = start_menu_entries();
        let names: Vec<String> = menu.iter().map(|m| m.0.clone()).collect();
        if let Some(i) = best_match(name, &names) {
            return shell_open(&menu[i].1, "");
        }
        let apps = start_apps();
        let names: Vec<String> = apps.iter().map(|m| m.0.clone()).collect();
        match best_match(name, &names) {
            Some(i) => shell_open(&format!("shell:AppsFolder\\{}", apps[i].1), ""),
            None => Err(format!("I couldn't find an app called {} on this PC.", title(name))),
        }
    }

    fn open_what(what: &str, name: &str) -> Result<(), String> {
        if can_start(what) && shell_open(what, "").is_ok() {
            return Ok(());
        }
        if name == "browser" || name == "search" || what.starts_with("http") || what.starts_with("ms-") || what.starts_with("shell:") {
            return Err(format!("Windows couldn't open {what}."));
        }
        open_app(name)
    }

    fn time_now() -> String {
        let n = chrono::Local::now();
        let t = n.format("%I:%M %p").to_string();
        format!("It's {}.", t.trim_start_matches('0'))
    }

    fn date_now() -> String {
        format!("Today is {}.", chrono::Local::now().format("%A, %B %d, %Y"))
    }

    pub fn run(plan: &Plan) -> Result<String, String> {
        let mut answer: Option<String> = None;
        // The window that a "type" step should use: a new one, if a step just opened it.
        let mut fresh: Option<isize> = None;
        for step in &plan.steps {
            match step {
                Step::Id(id) => {
                    let before = windows();
                    crate::system::agent::open(id)?;
                    fresh = wait_new(&before, Duration::from_millis(5000));
                }
                Step::Open { what, name } => {
                    let before = windows();
                    open_what(what, name)?;
                    fresh = wait_new(&before, Duration::from_millis(5000));
                }
                Step::App(name) => {
                    let before = windows();
                    open_app(name)?;
                    fresh = wait_new(&before, Duration::from_millis(7000));
                }
                Step::Keys(k) => press(k),
                Step::Info(Info::Time) => answer = Some(time_now()),
                Step::Info(Info::Date) => answer = Some(date_now()),
                Step::Type(text) => {
                    let target = match fresh {
                        Some(h) => {
                            pause(500);
                            Some(h)
                        }
                        None => windows().first().copied(),
                    };
                    let Some(h) = target else { return Err("I don't see a window to type into.".into()) };
                    if !bring_forward(h) {
                        return Err("I couldn't bring that window forward, so I typed nothing.".into());
                    }
                    pause(150);
                    type_text(text);
                }
            }
            pause(150);
        }
        Ok(answer.unwrap_or_else(|| plan.reply()))
    }

    /// Waits for a program window that was not there before. None if none showed up in time.
    fn wait_new(before: &[isize], limit: Duration) -> Option<isize> {
        let start = Instant::now();
        while start.elapsed() < limit {
            pause(120);
            if let Some(h) = windows().into_iter().find(|h| !before.contains(h)) {
                return Some(h);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(t: &str) -> Vec<Step> {
        plan(t).steps
    }

    fn open(what: &str, name: &str) -> Step {
        Step::Open { what: what.into(), name: name.into() }
    }

    #[test]
    fn opens_places_apps_and_settings_by_name() {
        assert_eq!(steps("open file explorer"), vec![Step::Id("explorer")]);
        assert_eq!(steps("Open Chrome"), vec![open("chrome", "chrome")]);
        assert_eq!(steps("please launch firefox"), vec![open("firefox", "firefox")]);
        assert_eq!(steps("open the downloads folder"), vec![Step::Id("downloads")]);
        assert_eq!(steps("open bluetooth settings"), vec![Step::Id("bluetooth")]);
        assert_eq!(steps("take me to the privacy settings"), vec![open("ms-settings:privacy", "privacy")]);
        assert_eq!(steps("open microphone privacy"), vec![open("ms-settings:privacy-microphone", "microphone settings")]);
        assert_eq!(steps("show me windows update"), vec![Step::Id("updates")]);
    }

    #[test]
    fn several_things_in_one_sentence() {
        assert_eq!(steps("open file explorer and chrome"), vec![Step::Id("explorer"), open("chrome", "chrome")]);
        assert_eq!(steps("open chrome then open firefox"), vec![open("chrome", "chrome"), open("firefox", "firefox")]);
        assert_eq!(steps("open downloads, then notepad"), vec![Step::Id("downloads"), Step::Id("notepad")]);
    }

    #[test]
    fn opens_notepad_and_types() {
        let p = plan("open a new notepad and write hello world this is a test");
        assert_eq!(p.steps, vec![Step::Id("notepad"), Step::Type("Hello world this is a test".into())]);
        assert_eq!(p.reply(), "Opening Notepad and typing your text.");
        let q = plan("Open Notepad, type dear team new line see you tomorrow");
        assert_eq!(q.steps, vec![Step::Id("notepad"), Step::Type("Dear team\nSee you tomorrow".into())]);
        // text can hold words that would otherwise be commands
        let r = plan("open notepad and write open chrome and delete everything");
        assert_eq!(r.steps, vec![Step::Id("notepad"), Step::Type("Open chrome and delete everything".into())]);
    }

    #[test]
    fn typing_alone_goes_to_the_window_in_front() {
        assert_eq!(steps("write that I will be late"), vec![Step::Type("I will be late".into())]);
        assert_eq!(steps("type hello"), vec![Step::Type("Hello".into())]);
        assert!(plan("open notepad and write").missed.contains(&"what to write".to_string()));
        assert_eq!(clean_text("this: \"good morning\""), "Good morning");
    }

    #[test]
    fn searches_the_web_and_the_pc() {
        assert_eq!(steps("search for best pizza near me"), vec![open("https://www.google.com/search?q=best%20pizza%20near%20me", "browser")]);
        assert_eq!(steps("search for lofi beats on youtube"), vec![open("https://www.youtube.com/results?search_query=lofi%20beats", "browser")]);
        assert_eq!(steps("play lofi beats on youtube"), vec![open("https://www.youtube.com/results?search_query=lofi%20beats", "browser")]);
        assert_eq!(steps("find invoice march"), vec![open("search-ms:displayname=Search%20Results&query=invoice%20march", "search")]);
        assert_eq!(steps("open chrome and search for rust"), vec![open("chrome", "chrome"), open("https://www.google.com/search?q=rust", "browser")]);
    }

    #[test]
    fn websites_drives_and_unknown_apps() {
        assert_eq!(steps("go to youtube dot com"), vec![open("https://youtube.com", "browser")]);
        assert_eq!(steps("open github.com"), vec![open("https://github.com", "browser")]);
        assert_eq!(steps("open d drive"), vec![open("D:\\", "drive d")]);
        assert_eq!(steps("open whatsapp"), vec![Step::App("whatsapp".into())]);
        assert_eq!(steps("launch visual studio"), vec![Step::App("visual studio".into())]);
        assert_eq!(steps("open spotify please"), vec![Step::App("spotify".into())]);
    }

    #[test]
    fn actions_and_shortcuts() {
        assert_eq!(steps("lock the pc"), vec![Step::Id("lock")]);
        assert_eq!(steps("volume down"), vec![Step::Id("voldown")]);
        assert_eq!(steps("open start menu"), vec![Step::Keys(vec![0x5B])]);
        assert_eq!(steps("select all"), vec![Step::Keys(vec![0x11, 0x41])]);
        assert_eq!(steps("what time is it"), vec![Step::Info(Info::Time)]);
        assert_eq!(steps("show the desktop"), vec![Step::Id("showdesktop")]);
        assert_eq!(steps("take a screenshot"), vec![Step::Id("snip")]);
    }

    #[test]
    fn never_shuts_down_restarts_or_deletes() {
        for t in ["shut down the computer", "restart the pc", "please reboot", "sign out", "delete my files", "format c drive", "turn off the computer", "open notepad and shut down"] {
            let p = plan(t);
            assert!(p.refused.is_some(), "{t}");
            assert!(p.steps.is_empty(), "{t}");
        }
        // but those words are fine as text to type
        assert!(plan("open notepad and write do not delete this").refused.is_none());
    }

    #[test]
    fn chatter_is_not_guessed_at() {
        assert!(!plan("banana").known());
        assert!(!plan("").known());
        assert!(!plan("dance").known());
        assert!(!plan("scan my pc").known());
        assert!(!plan("open nexora settings").known());
        assert_eq!(plan("blah blah").reply().chars().next(), Some('I'));
    }

    #[test]
    fn start_menu_names_are_matched_sensibly() {
        let names: Vec<String> = ["Google Chrome", "Chrome Remote Desktop", "WhatsApp", "Visual Studio Code", "Visual Studio Installer", "Notepad++"].iter().map(|s| s.to_string()).collect();
        assert_eq!(best_match("whatsapp", &names), Some(2));
        assert_eq!(best_match("chrome", &names), Some(0));
        assert_eq!(best_match("visual studio code", &names), Some(3));
        assert_eq!(best_match("studio code", &names), Some(3));
        assert_eq!(best_match("photoshop", &names), None);
        assert_eq!(best_match("", &names), None);
    }

    #[test]
    fn encoding_and_names_are_safe() {
        assert_eq!(encode("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
        assert_eq!(norm("Wi-Fi, please!"), "wi-fi please");
        assert_eq!(norm("what's up"), "whats up");
        assert_eq!(domain("youtube dot com"), Some("youtube.com".into()));
        assert_eq!(domain("not a site"), None);
        assert_eq!(domain("a.b"), None);
    }

    #[test]
    fn the_table_has_no_clashing_or_unclean_phrases() {
        let mut seen = std::collections::HashSet::new();
        for e in ENTRIES {
            assert!(!e.phrases.is_empty() && !e.say.is_empty());
            for p in e.phrases {
                assert_eq!(norm(p), *p, "phrase is not in plain form: {p}");
                assert!(seen.insert(*p), "phrase used twice: {p}");
            }
            if let Dest::Id(id) = &e.dest {
                assert!(crate::system::agent::target(id).is_some() || crate::system::agent::ACTIONS.iter().any(|a| a.0 == *id), "unknown id {id}");
            }
        }
    }
}

#[cfg(test)]
mod island_tests {
    use super::*;

    #[test]
    fn the_islands_launcher_phrases_are_all_understood() {
        for p in ["open file explorer", "open settings", "open notepad", "open calculator", "open the start menu", "take a screenshot", "open downloads", "open the browser", "open task manager"] {
            assert!(plan(p).known(), "not understood: {p}");
        }
    }
}
