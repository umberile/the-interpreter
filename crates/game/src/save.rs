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

pub fn store_night(content: u64, choices: &[Choice]) {
    if let Err(e) = write("night.txt", &encode(content, choices)) {
        eprintln!("could not save: {e}");
    }
}

/// A saved night, unless there is none or the writing has changed since.
pub fn load_night(content: u64) -> Option<Vec<Choice>> {
    let text = std::fs::read_to_string(folder().join("night.txt")).ok()?;
    let (saved, choices) = decode(&text)?;
    (saved == content && !choices.is_empty()).then_some(choices)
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
