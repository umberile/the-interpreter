//! Settings and saved nights: small text files in the usual place for them.

use interp_sim::Choice;
use interp_sim::record::{decode, encode};
use std::path::PathBuf;

pub fn folder() -> PathBuf {
    if let Some(p) = std::env::var_os("INTERPRETER_SAVES") {
        return p.into();
    }
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from).map(|p| p.join("The Interpreter"));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|p| p.join("the-interpreter"));
    base.unwrap_or_else(|| PathBuf::from("."))
}

/// Write beside the old file and swap, so a crash never leaves half a save.
fn write(name: &str, text: &str) -> std::io::Result<()> {
    let dir = folder();
    std::fs::create_dir_all(&dir)?;
    let temp = dir.join(format!("{name}.new"));
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, dir.join(name))
}

pub fn store_night(content: u64, choices: &[Choice]) -> std::io::Result<()> {
    write("night.txt", &encode(content, choices))
}

/// What there was to go on with.
#[derive(PartialEq, Debug)]
pub enum Found {
    Nothing,
    Night(Vec<Choice>),
    /// Written for other content.
    Older,
    Damaged,
}

pub fn load_night(content: u64) -> Found {
    match std::fs::read(folder().join("night.txt")) {
        Ok(bytes) => judge(&String::from_utf8_lossy(&bytes), content),
        Err(_) => Found::Nothing,
    }
}

fn judge(text: &str, content: u64) -> Found {
    match decode(text) {
        Some((saved, _)) if saved != content => Found::Older,
        Some((_, choices)) if choices.is_empty() => Found::Nothing,
        Some((_, choices)) => Found::Night(choices),
        None => Found::Damaged,
    }
}

/// Keep a night that cannot be played, but out of the way.
pub fn set_aside() {
    let _ = std::fs::rename(folder().join("night.txt"), folder().join("night-old.txt"));
}

pub fn forget_night() {
    let _ = std::fs::remove_file(folder().join("night.txt"));
}

/// How a night is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// The room, with the page over it.
    Room,
    /// Words alone.
    Text,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Text size, in percent.
    pub text: i32,
    pub full: bool,
    /// Loudness, in percent.
    pub volume: i32,
    pub look: Look,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { text: 100, full: false, volume: 80, look: Look::Room }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        for l in std::fs::read_to_string(folder().join("settings.txt")).unwrap_or_default().lines() {
            match l.split_once(' ') {
                Some(("text", v)) => s.text = v.parse().unwrap_or(s.text).clamp(70, 170),
                Some(("full", v)) => s.full = v == "yes",
                Some(("look", v)) => s.look = if v == "text" { Look::Text } else { Look::Room },
                Some(("volume", v)) => s.volume = v.parse().unwrap_or(s.volume).clamp(0, 100),
                _ => {}
            }
        }
        s
    }
    pub fn store(&self) {
        let full = if self.full { "yes" } else { "no" };
        let look = if self.look == Look::Text { "text" } else { "room" };
        let all = format!("text {}\nfull {full}\nvolume {}\nlook {look}\n", self.text, self.volume);
        let _ = write("settings.txt", &all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use interp_sim::Pick;

    #[test]
    fn a_save_is_what_it_says_or_says_why_not() {
        let night = vec![Choice::Render { picks: vec![Pick::AsIs, Pick::Omit], quiet: None }, Choice::Answer(1)];
        let text = encode(7, &night);
        assert_eq!(judge(&text, 7), Found::Night(night));
        assert_eq!(judge(&text, 8), Found::Older);
        assert_eq!(judge(&encode(7, &[]), 7), Found::Nothing);
        for broken in ["", "\u{fffd}\u{1}x", "hello", &text[..8]] {
            assert!(!matches!(judge(broken, 7), Found::Older), "{broken:?}");
        }
    }
}
