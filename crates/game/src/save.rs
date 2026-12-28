//! Settings and saved nights: small text files in the usual place for them.

use interp_sim::*;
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

pub fn encode(content: u64, choices: &[Choice]) -> String {
    let mut out = format!("interpreter 1\ncontent {content:016x}\n");
    for c in choices {
        match c {
            Choice::Answer(i) => out += &format!("answer {i}\n"),
            Choice::Render { picks, quiet } => {
                out += "say";
                for p in picks {
                    out += &match p {
                        Pick::AsIs => " as".to_string(),
                        Pick::Soft => " soft".to_string(),
                        Pick::Sharp => " sharp".to_string(),
                        Pick::Omit => " out".to_string(),
                        Pick::Alt(i) => format!(" {i}"),
                    };
                }
                if let Some(q) = quiet {
                    out += &format!(" quiet {q}");
                }
                out += "\n";
            }
        }
    }
    out
}

pub fn decode(text: &str) -> Option<(u64, Vec<Choice>)> {
    let mut lines = text.lines();
    if lines.next()? != "interpreter 1" {
        return None;
    }
    let content = u64::from_str_radix(lines.next()?.strip_prefix("content ")?, 16).ok()?;
    let mut out = Vec::new();
    for l in lines {
        let mut w = l.split(' ');
        match w.next()? {
            "answer" => out.push(Choice::Answer(w.next()?.parse().ok()?)),
            "say" => {
                let (mut picks, mut quiet) = (vec![], None);
                while let Some(x) = w.next() {
                    match x {
                        "as" => picks.push(Pick::AsIs),
                        "soft" => picks.push(Pick::Soft),
                        "sharp" => picks.push(Pick::Sharp),
                        "out" => picks.push(Pick::Omit),
                        "quiet" => quiet = Some(w.next()?.parse().ok()?),
                        n => picks.push(Pick::Alt(n.parse().ok()?)),
                    }
                }
                out.push(Choice::Render { picks, quiet });
            }
            _ => return None,
        }
    }
    Some((content, out))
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Text size, in percent.
    pub text: i32,
    pub full: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { text: 100, full: false }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        for l in std::fs::read_to_string(folder().join("settings.txt")).unwrap_or_default().lines() {
            match l.split_once(' ') {
                Some(("text", v)) => s.text = v.parse().unwrap_or(s.text).clamp(70, 170),
                Some(("full", v)) => s.full = v == "yes",
                _ => {}
            }
        }
        s
    }
    pub fn store(&self) {
        let _ = write("settings.txt", &format!("text {}\nfull {}\n", self.text, if self.full { "yes" } else { "no" }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_night_comes_back_the_same() {
        let c = vec![
            Choice::Render { picks: vec![Pick::AsIs, Pick::Soft, Pick::Sharp, Pick::Omit, Pick::Alt(2)], quiet: None },
            Choice::Answer(3),
            Choice::Render { picks: vec![Pick::Omit], quiet: Some(1) },
        ];
        assert_eq!(decode(&encode(77, &c)), Some((77, c)));
        assert_eq!(decode("something else"), None);
        assert_eq!(decode("interpreter 1\ncontent zz"), None);
        assert_eq!(decode("interpreter 1\ncontent 00\nsay 1 2 quiet"), None);
    }
}
