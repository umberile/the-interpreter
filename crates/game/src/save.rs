//! Settings, the saved night and the endings somebody has seen: small text files in the usual place for them.
//!
//! ```text
//! night.txt         the night that can be gone on with, or the last one that ended
//! night-before.txt  the same without the last thing that was said, if the first cannot be read any more
//! night-old.txt     what was in the way of a new night: of another version, or damaged
//! settings.txt      endings.txt
//! running           held by the game while it runs
//! ```

use interp_sim::Choice;
use interp_sim::record::{encode, read};
use std::fs::{self, File};
use std::io::{ErrorKind, Result, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The last of a night could not be stored: whoever says that everything is saved has to look here.
pub static AT_RISK: AtomicBool = AtomicBool::new(false);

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

/// Where the two people are kept once they have been sculpted. That is large and can be made again, so on Windows it
/// does not go where some companies copy everything over the network whenever somebody signs in.
pub fn people() -> PathBuf {
    let here = cfg!(windows) && std::env::var_os("INTERPRETER_SAVES").is_none();
    let local = std::env::var_os("LOCALAPPDATA").filter(|_| here).map(|p| PathBuf::from(p).join("The Interpreter"));
    local.unwrap_or_else(folder).join("people.bin")
}

/// On Windows whatever looks at new files, a virus scanner for one, can hold a file for a moment.
fn patiently(mut f: impl FnMut() -> Result<()>) -> Result<()> {
    for _ in 0..if cfg!(windows) { 8 } else { 0 } {
        match f() {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => std::thread::sleep(Duration::from_millis(15)),
            done => return done,
        }
    }
    f()
}

/// Write beside the old file, wait until it is on the disk, and only then swap them. Whoever pulls the plug
/// finds the old file or the new one, never half of one.
pub fn write(name: &str, bytes: &[u8]) -> Result<()> {
    let dir = folder();
    fs::create_dir_all(&dir)?;
    let temp = dir.join(format!("{name}.new"));
    let written = File::create(&temp).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    let done = written.and_then(|()| patiently(|| fs::rename(&temp, dir.join(name))));
    if done.is_err() {
        // A full disk has no room for what is left of it.
        let _ = fs::remove_file(&temp);
    }
    done
}

// ---- the night ---------------------------------------------------------------------

/// Keep a night. What was there stays beside it, unless it is the same.
pub fn store_night(content: u64, choices: &[Choice]) -> Result<()> {
    let (dir, text) = (folder(), encode(content, choices));
    let now = dir.join("night.txt");
    match fs::read(&now) {
        Ok(old) if old == text.as_bytes() => return Ok(()),
        Ok(old) if matches!(judge(&old, content), Found::Night { lost: false, .. }) => {
            // Without waiting for the disk: that is a second net under the first.
            let _ = fs::write(dir.join("night-before.txt"), old);
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        // Nobody can go on with it here, but it is somebody's night.
        _ => drop(fs::rename(&now, dir.join("night-old.txt"))),
    }
    write("night.txt", text.as_bytes())
}

/// What there was to go on with.
#[derive(PartialEq, Debug)]
pub enum Found {
    Nothing,
    /// `lost`: there was more, and it could not be read.
    Night {
        choices: Vec<Choice>,
        lost: bool,
    },
    /// Written for other content.
    Older,
    /// By a game that keeps its nights in another way.
    Newer,
    Damaged,
}

pub fn load_night(content: u64) -> Found {
    let file = |name: &str| fs::read(folder().join(name)).map(|b| judge(&b, content));
    let found = match file("night.txt") {
        Err(e) if e.kind() == ErrorKind::NotFound => return Found::Nothing,
        Err(_) => Found::Damaged,
        Ok(f) => f,
    };
    let good = match &found {
        Found::Night { lost: false, .. } | Found::Nothing | Found::Older | Found::Newer => return found,
        Found::Night { choices, .. } => choices.len(),
        Found::Damaged => 0,
    };
    // One of the two has more of it.
    match file("night-before.txt") {
        Ok(Found::Night { choices, .. }) if choices.len() > good => Found::Night { choices, lost: true },
        _ => found,
    }
}

fn judge(bytes: &[u8], content: u64) -> Found {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    match lines.next().and_then(|l| l.strip_prefix("interpreter ")).and_then(|n| n.trim().parse::<u32>().ok()) {
        Some(1) => {}
        Some(2..) => return Found::Newer,
        _ => return Found::Damaged,
    }
    let saved = lines.next().and_then(|l| l.strip_prefix("content ")).map(|n| u64::from_str_radix(n.trim(), 16));
    match saved {
        Some(Ok(saved)) if saved == content => {}
        Some(Ok(_)) => return Found::Older,
        _ => return Found::Damaged,
    }
    // Everything up to the first line that is not one. The last of them has an end too, or it was longer.
    let mut choices = vec![];
    let mut lost = false;
    for l in lines.filter(|l| !l.trim().is_empty()) {
        match read(l) {
            Some(c) => choices.push(c),
            None => {
                lost = true;
                break;
            }
        }
    }
    if !lost && !text.ends_with(['\n', '\r']) {
        lost = choices.pop().is_some();
    }
    match (choices.is_empty(), lost) {
        (true, true) => Found::Damaged,
        (true, false) => Found::Nothing,
        _ => Found::Night { choices, lost },
    }
}

// ---- endings -----------------------------------------------------------------------

/// Which endings have been seen, by their names in the writing.
pub fn endings() -> Vec<String> {
    let text = fs::read_to_string(folder().join("endings.txt")).unwrap_or_default();
    text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

pub fn saw_ending(name: &str) {
    let mut all = endings();
    if !all.iter().any(|e| e == name) {
        all.push(name.to_string());
        let _ = write("endings.txt", (all.join("\n") + "\n").as_bytes());
    }
}

// ---- one game at a time ------------------------------------------------------------

/// Held as long as the game runs. The system lets go of it whatever way the game ends.
static HELD: Mutex<Option<File>> = Mutex::new(None);

/// Make sure that no other copy of the game writes over this one's night. False if one is running.
pub fn alone() -> bool {
    let _ = fs::create_dir_all(folder());
    let file = File::options().create(true).truncate(false).write(true).open(folder().join("running"));
    match file.map(|f| (f.try_lock(), f)) {
        Ok((Err(fs::TryLockError::WouldBlock), _)) => false,
        Ok((Ok(()), f)) => {
            *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(f);
            true
        }
        // It cannot be told, and that is no reason not to play.
        _ => true,
    }
}

/// This one is done for. Whoever is told to start the game again must be able to.
pub fn let_go() {
    *HELD.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

// ---- settings ----------------------------------------------------------------------

/// How a night is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// The room, with the page over it.
    Room,
    /// Words alone.
    Text,
}

/// Where the window was, in pixels: its corner with the frame, and what is inside the frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub at: (i32, i32),
    pub size: (u32, u32),
    /// It filled the screen. Then this is where it goes when it does not.
    pub most: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Text size, in percent.
    pub text: i32,
    pub full: bool,
    /// Loudness, in percent.
    pub volume: i32,
    pub look: Look,
    pub place: Option<Place>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { text: 100, full: false, volume: 80, look: Look::Room, place: None }
    }
}

impl Settings {
    pub fn load() -> Settings {
        Settings::read(&fs::read_to_string(folder().join("settings.txt")).unwrap_or_default())
    }
    fn read(text: &str) -> Settings {
        let mut s = Settings::default();
        for l in text.lines() {
            match l.trim().split_once(' ') {
                Some(("text", v)) => s.text = v.parse().unwrap_or(s.text).clamp(70, 170),
                Some(("full", v)) => s.full = v == "yes",
                Some(("look", v)) => s.look = if v == "text" { Look::Text } else { Look::Room },
                Some(("volume", v)) => s.volume = v.parse().unwrap_or(s.volume).clamp(0, 100),
                Some(("window", v)) => {
                    let mut n = v.split_whitespace().map_while(|n| n.parse::<i32>().ok());
                    if let (Some(x), Some(y), Some(w @ 100..), Some(h @ 100..)) =
                        (n.next(), n.next(), n.next(), n.next())
                    {
                        s.place = Some(Place { at: (x, y), size: (w as u32, h as u32), most: v.ends_with("most") });
                    }
                }
                _ => {}
            }
        }
        s
    }
    fn written(&self) -> String {
        let full = if self.full { "yes" } else { "no" };
        let look = if self.look == Look::Text { "text" } else { "room" };
        let mut all = format!("text {}\nfull {full}\nvolume {}\nlook {look}\n", self.text, self.volume);
        if let Some(p) = self.place {
            let most = if p.most { " most" } else { "" };
            all += &format!("window {} {} {} {}{most}\n", p.at.0, p.at.1, p.size.0, p.size.1);
        }
        all
    }
    pub fn store(&self) -> Result<()> {
        write("settings.txt", self.written().as_bytes())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use interp_sim::Pick;

    /// A folder for one test. The place for saves belongs to the whole program, so only one test may have it.
    pub fn in_a_folder(name: &str, f: impl FnOnce(&std::path::Path)) {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("interpreter-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // No other test of this program asks for the folder.
        unsafe { std::env::set_var("INTERPRETER_SAVES", &dir) };
        f(&dir);
        unsafe { std::env::remove_var("INTERPRETER_SAVES") };
        let _ = fs::remove_dir_all(&dir);
    }
    fn night(n: usize) -> Vec<Choice> {
        let say = Choice::Render { picks: vec![Pick::AsIs, Pick::Omit], quiet: None };
        (0..n).map(|i| if i % 2 == 0 { say.clone() } else { Choice::Answer(i as u8) }).collect()
    }
    fn whole(n: usize) -> Found {
        Found::Night { choices: night(n), lost: false }
    }

    #[test]
    fn a_save_is_what_it_says_or_says_why_not() {
        let text = encode(7, &night(2));
        assert_eq!(judge(text.as_bytes(), 7), whole(2));
        assert_eq!(judge(text.replace('\n', "\r\n").as_bytes(), 7), whole(2), "by an editor of Windows");
        assert_eq!(judge(format!("\u{feff}{text}").as_bytes(), 7), whole(2));
        assert_eq!(judge(text.as_bytes(), 8), Found::Older);
        assert_eq!(judge(text.replace("interpreter 1", "interpreter 2").as_bytes(), 7), Found::Newer);
        assert_eq!(judge(encode(7, &[]).as_bytes(), 7), Found::Nothing);
        for broken in [&b""[..], b"\xff\x01x", b"hello", &text.as_bytes()[..8], &[0; 300], &text.as_bytes()[..20]] {
            assert_eq!(judge(broken, 7), Found::Damaged, "{broken:?}");
        }
        // What was good before the damage is kept.
        let torn = [encode(7, &night(5)).as_bytes(), &[0; 40]].concat();
        assert_eq!(judge(&torn, 7), Found::Night { choices: night(5), lost: true });
    }

    #[test]
    fn whatever_happens_to_the_file_most_of_the_night_is_there() {
        in_a_folder("torn", |dir| {
            assert_eq!(load_night(7), Found::Nothing);
            for n in 1..=6 {
                store_night(7, &night(n)).unwrap();
                assert_eq!(load_night(7), whole(n));
            }
            store_night(7, &night(6)).unwrap();
            let file = dir.join("night.txt");
            let good = fs::read(&file).unwrap();
            // The plug was pulled: zeros, nothing, half of it, a folder in its place.
            for bad in [
                vec![0; good.len()],
                vec![],
                good[..60].to_vec(),
                good[..good.len() - 3].to_vec(),
                good[..good.len() - 1].to_vec(),
            ] {
                fs::write(&file, bad).unwrap();
                assert_eq!(load_night(7), Found::Night { choices: night(5), lost: true });
            }
            fs::remove_file(&file).unwrap();
            fs::create_dir(&file).unwrap();
            assert_eq!(load_night(7), Found::Night { choices: night(5), lost: true });
            // And going on puts everything in order again.
            store_night(7, &night(7)).unwrap();
            assert_eq!(load_night(7), whole(7));
            assert!(dir.join("night-old.txt").is_dir());
        });
    }

    #[test]
    fn a_night_of_another_version_is_put_aside_and_not_lost() {
        in_a_folder("aside", |dir| {
            store_night(1, &night(4)).unwrap();
            assert_eq!(load_night(2), Found::Older);
            assert_eq!(load_night(1), whole(4), "looking at it does nothing to it");
            store_night(2, &night(1)).unwrap();
            assert_eq!(load_night(2), whole(1));
            assert_eq!(fs::read_to_string(dir.join("night-old.txt")).unwrap(), encode(1, &night(4)));
        });
    }

    #[test]
    fn only_one_game_at_a_time() {
        in_a_folder("alone", |_| {
            assert!(alone(), "there is no other");
            assert!(!alone(), "there is one already");
            let_go();
            assert!(alone(), "and now there is not");
            let_go();
        });
    }

    #[test]
    fn what_was_set_and_seen_is_there_again() {
        in_a_folder("set", |_| {
            assert_eq!(Settings::load(), Settings::default());
            for place in [None, Some(Place { at: (-1900, 20), size: (1100, 640), most: true })] {
                let s = Settings { text: 130, full: true, volume: 0, look: Look::Text, place };
                s.store().unwrap();
                assert_eq!(Settings::load(), s);
            }
            assert_eq!(Settings::read("window 1 2 3 4\ntext 9999").text, 170);
            assert_eq!(Settings::read("window 1 2 3 4\n").place, None, "that is no window");
            assert!(endings().is_empty());
            for e in ["one", "two", "one"] {
                saw_ending(e);
            }
            assert_eq!(endings(), ["one", "two"]);
        });
    }
}
