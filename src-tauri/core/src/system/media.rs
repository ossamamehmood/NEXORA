//! What is playing and the play, pause, next and previous buttons, through Windows' own media
//! controls (the same ones the volume flyout and the keyboard media keys use). It works with
//! Spotify, YouTube in a browser, the Windows media player and anything else that reports to
//! Windows. Nothing is recorded or sent anywhere: it only reads the title and artist on screen.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NowPlaying {
    /// Some app is reporting media to Windows.
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    /// Seconds played and total seconds (0 when the player does not say).
    pub pos: u32,
    pub len: u32,
}

/// The three buttons the island offers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Control {
    Toggle,
    Next,
    Previous,
}

impl Control {
    pub fn parse(s: &str) -> Option<Control> {
        match s {
            "toggle" => Some(Control::Toggle),
            "next" => Some(Control::Next),
            "previous" => Some(Control::Previous),
            _ => None,
        }
    }
}

/// Shortens text for a small pill, on character boundaries.
pub fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('\u{2026}');
    out
}

#[cfg(windows)]
mod win {
    use super::{clip, Control, NowPlaying};
    use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    fn session() -> Option<Session> {
        // SAFETY: plain COM initialisation for this thread; "already initialised" is fine.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let manager = Manager::RequestAsync().ok()?.join().ok()?;
        manager.GetCurrentSession().ok()
    }

    pub fn now() -> NowPlaying {
        let Some(s) = session() else { return NowPlaying::default() };
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|p| p == Status::Playing).unwrap_or(false);
        let (title, artist) = match s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) {
            Ok(p) => (p.Title().map(|t| t.to_string()).unwrap_or_default(), p.Artist().map(|t| t.to_string()).unwrap_or_default()),
            Err(_) => (String::new(), String::new()),
        };
        let secs = |t: windows::Foundation::TimeSpan| t.Duration / 10_000_000;
        let (pos, len) = s
            .GetTimelineProperties()
            .map(|t| {
                let start = t.StartTime().map(secs).unwrap_or(0);
                let p = t.Position().map(secs).unwrap_or(0) - start;
                let e = t.EndTime().map(secs).unwrap_or(0) - start;
                (p.clamp(0, 86_400 * 2) as u32, e.clamp(0, 86_400 * 2) as u32)
            })
            .unwrap_or((0, 0));
        NowPlaying { active: true, playing, title: clip(&title, 48), artist: clip(&artist, 40), pos, len }
    }

    pub fn control(c: Control) -> Result<(), String> {
        let s = session().ok_or_else(|| "Nothing is playing.".to_string())?;
        let done = match c {
            Control::Toggle => s.TryTogglePlayPauseAsync(),
            Control::Next => s.TrySkipNextAsync(),
            Control::Previous => s.TrySkipPreviousAsync(),
        }
        .and_then(|a| a.join())
        .map_err(|e| e.message())?;
        if done {
            Ok(())
        } else {
            Err("That player did not accept the button.".into())
        }
    }
}

/// What is playing right now (nothing active on other systems).
pub fn now_playing() -> NowPlaying {
    #[cfg(windows)]
    {
        win::now()
    }
    #[cfg(not(windows))]
    NowPlaying::default()
}

/// Presses play/pause, next or previous in whatever is playing.
pub fn control(c: Control) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::control(c)
    }
    #[cfg(not(windows))]
    {
        let _ = c;
        Err("Media controls need Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_parse_and_text_is_clipped_safely() {
        assert_eq!(Control::parse("toggle"), Some(Control::Toggle));
        assert_eq!(Control::parse("next"), Some(Control::Next));
        assert_eq!(Control::parse("previous"), Some(Control::Previous));
        assert_eq!(Control::parse("format c:"), None);
        assert_eq!(clip("  short  ", 10), "short");
        let long = "Sö".repeat(30);
        let c = clip(&long, 10);
        assert_eq!(c.chars().count(), 10);
        assert!(c.ends_with('\u{2026}'));
    }

    #[test]
    fn nothing_playing_by_default() {
        assert!(!NowPlaying::default().active);
    }
}
