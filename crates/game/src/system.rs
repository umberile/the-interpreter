//! The few things asked of the system directly: a box with a message, the part of a screen that is free, the
//! window of another copy of the game, and a note about what went wrong.

use crate::save;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::{self, ThreadId};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use winit::monitor::MonitorHandle;

/// What Windows knows the game's window by.
#[cfg(windows)]
pub const CLASS: &str = "The Interpreter's window";

/// A piece of the desktop, in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area {
    pub at: (i32, i32),
    pub size: (u32, u32),
}

#[cfg(windows)]
mod windows {
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    #[derive(Default)]
    pub struct MonitorInfo {
        pub size: u32,
        pub all: [i32; 4],
        pub work: [i32; 4],
        pub flags: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
        pub fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
        pub fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        pub fn IsWindowVisible(window: isize) -> i32;
        pub fn IsIconic(window: isize) -> i32;
        pub fn ShowWindow(window: isize, how: i32) -> i32;
        pub fn SetForegroundWindow(window: isize) -> i32;
    }
    /// Ends in a zero, as Windows wants it.
    pub fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
    }
}

/// A box with words for the player. Returns when it has been closed.
pub fn message(text: &str) {
    eprintln!("{text}");
    #[cfg(windows)]
    {
        use windows::*;
        let (text, title) = (wide(text), wide("The Interpreter"));
        // Both strings live until the box is closed. An error, and in front of everything else.
        unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10 | 0x1_0000) };
    }
}

/// The part of a screen that no taskbar covers.
pub fn free(m: &MonitorHandle) -> Area {
    #[cfg(windows)]
    {
        use winit::platform::windows::MonitorHandleExtWindows;
        let mut i = windows::MonitorInfo { size: size_of::<windows::MonitorInfo>() as u32, ..Default::default() };
        // It is as large as it says it is.
        if unsafe { windows::GetMonitorInfoW(m.hmonitor(), &mut i) } != 0 {
            let [l, t, r, b] = i.work;
            if r > l && b > t {
                return Area { at: (l, t), size: ((r - l) as u32, (b - t) as u32) };
            }
        }
    }
    let (p, s) = (m.position(), m.size());
    Area { at: (p.x, p.y), size: (s.width, s.height) }
}

/// Bring the window of the game that is running already to the front.
pub fn bring_forward() {
    #[cfg(windows)]
    {
        use windows::*;
        let class = wide(CLASS);
        // One that is still being made cannot be seen yet, and will be in front by itself.
        unsafe {
            let w = FindWindowW(class.as_ptr(), std::ptr::null());
            if w != 0 && IsWindowVisible(w) != 0 {
                if IsIconic(w) != 0 {
                    ShowWindow(w, 9);
                }
                SetForegroundWindow(w);
            }
        }
    }
}

// ---- notes about what went wrong ---------------------------------------------------

/// What draws, for the notes.
static CARD: Mutex<String> = Mutex::new(String::new());
/// How many notes were written since the game began.
static NOTES: AtomicU32 = AtomicU32::new(0);

pub fn drawing_with(card: &str) {
    *CARD.lock().unwrap_or_else(PoisonError::into_inner) = card.to_string();
}

pub fn card() -> String {
    CARD.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The day and the time of day, as the rest of the world counts it.
fn date(since: Duration) -> String {
    let (days, s) = ((since.as_secs() / 86400) as i64, since.as_secs() % 86400);
    // The years are counted from a first of March, so that a leap day is the last of its year.
    let z = days + 719_468;
    let (era, day) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (d, m) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    let y = year + era * 400 + (m <= 2) as i64;
    format!("{y}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", s / 3600, s / 60 % 60, s % 60)
}

/// Write down something that went wrong, after what is there already.
pub fn note(what: &str) {
    use std::io::Write;
    eprintln!("{what}");
    // Whatever goes wrong with every picture is known after a few of them.
    if NOTES.fetch_add(1, Ordering::Relaxed) >= 20 {
        return;
    }
    let when = date(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default());
    let card = Some(card()).filter(|c| !c.is_empty()).unwrap_or("nothing drawn yet".into());
    let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    let text = format!("{when}\nThe Interpreter {}, {system}, {card}\n{what}\n\n", env!("CARGO_PKG_VERSION"));
    let path = notes();
    let _ = std::fs::create_dir_all(save::folder());
    let long = std::fs::metadata(&path).is_ok_and(|m| m.len() > 200_000);
    let file = std::fs::File::options().create(true).append(!long).write(true).truncate(long).open(path);
    let _ = file.and_then(|mut f| f.write_all(text.as_bytes()));
}

fn notes() -> std::path::PathBuf {
    save::folder().join("crash.txt")
}

/// Say that it is over, and where the reason is written down.
pub fn farewell(why: &str) {
    save::let_go();
    let place = notes();
    let place = if place.exists() { format!("\n\nWhat happened is in\n{}", place.display()) } else { String::new() };
    message(&format!("{why}{place}"));
}

/// Write down what makes the game fall over, and if that is the end of it, tell the player. Only the thread of the
/// window can end the game: what goes wrong on another is dealt with there. With `aloud` in a box, which a build
/// machine could not close.
pub fn catch_crashes(aloud: bool) {
    let window: ThreadId = thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        let thread = thread::current();
        note(&format!("{info}\non the thread {}", thread.name().unwrap_or("without a name")));
        if thread.id() == window && aloud {
            let saved = if save::AT_RISK.load(Ordering::Relaxed) {
                "What you said last could not be saved, the night before it is."
            } else {
                "Your night is saved."
            };
            farewell(&format!("The game had to stop. {saved} Please start it again."));
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_has_the_right_day() {
        for (s, d) in [
            (0, "1970-01-01 00:00:00 UTC"),
            (951_782_399, "2000-02-28 23:59:59 UTC"),
            (951_782_400, "2000-02-29 00:00:00 UTC"),
            (1_709_251_199, "2024-02-29 23:59:59 UTC"),
            (1_798_520_401, "2026-12-29 05:00:01 UTC"),
            (4_102_444_800, "2100-01-01 00:00:00 UTC"),
        ] {
            assert_eq!(date(Duration::from_secs(s)), d);
        }
    }
}
