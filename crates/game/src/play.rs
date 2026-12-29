//! A night being played: which moments have been shown, what is about to be said, and the keys.
//! How it looks is in `room.rs` and `text.rs`; what can be opened over it is in `sheets.rs`.

use crate::save::Look;
use crate::ui::*;
use crate::voices::{self, Cue, Saying};
use interp_gfx::*;
use interp_sim::*;
use interp_sound::{MOUTHS, Noises};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sheet {
    None,
    Notebook,
    Folder,
    Menu,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leave {
    Stay,
    Title,
    Settings,
    Quit,
    Ended,
    Spoke,
}

pub struct Play {
    pub night: Night,
    /// How the night is shown. Both looks share everything in this file.
    pub look: Look,
    /// How many moments have been shown.
    pub seen: usize,
    /// Seconds into showing the latest one, or into waiting for you: the two of them live on meanwhile.
    pub into: f32,
    /// Which night this is: no two have the same number, not even the same night taken up again.
    pub(crate) number: u64,
    picks: Vec<Pick>,
    pub(crate) quiet: Option<u8>,
    pub(crate) reply: Option<u8>,
    /// Which piece the keys are on. One past the last piece is what you say under your breath.
    pub(crate) focus: usize,
    pub sheet: Sheet,
    pub(crate) scroll: f32,
    /// How many pages back an open sheet is turned.
    pub(crate) page: usize,
    /// Which lines the notebook shows.
    pub(crate) filter: usize,
    pub(crate) cursor: Cursor,
    /// Papers put on the table since the folder was last opened.
    pub(crate) fresh_paper: bool,
    /// How far the page has come up since it became your turn, 0 to 1.
    pub(crate) rise: f32,
    /// Seconds before a click counts again. It was meant for what was there before.
    pub(crate) calm: f32,
    /// Seconds since anybody pressed anything that was not meant for this page.
    pub(crate) steady: f32,
    /// Something was done on this turn: a piece, a choice. Whoever does that is here and reading.
    pub(crate) touched: bool,
    /// Where the mouse was when it became your turn.
    rest: (f32, f32),
    /// After a page was opened or closed: the second half of a double click is not meant for what is there now.
    turned: f32,
    /// Whether a press has hurried anybody along in this sitting, and at which turn the sitting began.
    pub(crate) hurried: bool,
    pub(crate) sat_down: i32,
    /// Where the player is looking, -1 to 1 across and down. It follows the mouse while the two of them
    /// talk and holds still while there is something to read and choose.
    pub(crate) glance: (f32, f32),
    /// How small the lines had to be to fit: found once for each line, window and text size.
    pub(crate) fitted: Cell<([u32; 5], crate::room::Fit)>,
    /// The notebook as it was laid out last, and for what.
    pub(crate) notes: Option<([u32; 6], Rc<Vec<crate::sheets::Entry>>)>,
    /// Where the choices stood last, one after another.
    pub(crate) places: Vec<(f32, f32)>,
    /// How long it takes to say a line, by which one it is and your picks. Found once, because it has to be said
    /// for that.
    takes: RefCell<HashMap<(u32, Option<Vec<Pick>>), f32>>,
    /// Where the buttons that are always there were: a click on them does not hurry anybody.
    pub(crate) links: Rect,
    /// Where the clock and the word beside the light end.
    pub(crate) clock_end: f32,
    /// For pictures and tests: time stands still.
    still: bool,
    /// Why the night could not be saved, if it could not.
    pub trouble: Option<String>,
    /// Whether anybody can be heard.
    pub aloud: bool,
    pub cues: Vec<Cue>,
    /// The voice of the moment being shown.
    pub(crate) saying: Option<Saying>,
    begun: Option<usize>,
    /// What the ears believe about the recorder.
    motor: Option<bool>,
}

static NIGHTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Seconds that a page has to be there before a click can mean it.
const CALM: f32 = 0.5;
/// Seconds without a press before one can mean "say it". What is said cannot be taken back, and the hand that
/// hurries them along lies on the same key.
pub const MEANT: f32 = 1.2;
/// Seconds that something they do has to be there before it can be passed over.
const NOTICED: f32 = 0.7;
/// Seconds that they do it before the page says so: first the eyes, then the words.
const NOTE: f32 = 0.35;
/// Seconds of your own voice before it goes under: for what is passed on word for word, at the beginning and
/// after words of your own, and for those.
const HUM: (f32, f32) = (1.1, 0.5);
const OWN: f32 = 2.6;
/// Seconds that what they do begins before your last word is over.
const TAIL: f32 = 0.6;
/// Seconds that it takes to say a syllable, where nobody can be heard: the mean of all lines.
const BEAT: f32 = 0.29;

/// How long it takes to look at the face and read this. It stays above the next line as well.
pub fn reading(words: &str) -> f32 {
    (0.6 + 0.22 * words.split_whitespace().count() as f32).max(2.0)
}

/// The colour of somebody's language, on ink.
pub fn language(who: Who) -> Color {
    match who {
        Who::Prisoner => ink::VELUAN,
        _ => ink::HASKAN,
    }
}

/// The same on paper.
pub fn on_paper(who: Who) -> Color {
    match who {
        Who::Prisoner => ink::HIS,
        _ => ink::HERS,
    }
}

/// Which side of the table somebody sits on: -1 is the left.
pub fn side(who: Who) -> f32 {
    match who {
        Who::Prisoner => -1.0,
        Who::Inspector => 1.0,
        Who::Interpreter => 0.0,
    }
}

pub fn pronoun(who: Who) -> &'static str {
    if who == Who::Prisoner { "him" } else { "her" }
}
pub fn subject(who: Who) -> &'static str {
    if who == Who::Prisoner { "He" } else { "She" }
}

pub fn showing(s: Show) -> &'static str {
    match s {
        Show::Weeping => "weeping",
        Show::Laughing => "laughing",
        Show::Nodding => "nodding",
        Show::Headshake => "shaking his head",
        Show::Trembling => "his hands are shaking",
        Show::Anger => "angry",
        Show::Pointing => "pointing",
    }
}

/// What stands before your own words, so that nobody has to guess whose they are and who hears them.
pub fn you_tell(who: Who) -> &'static str {
    if who == Who::Prisoner { "You tell him" } else { "You tell her" }
}
/// The same before something said to you alone.
pub fn to_you(who: Who) -> &'static str {
    if who == Who::Prisoner { "He, to you" } else { "She, to you" }
}

/// Nobody says anything, and that is an answer too.
pub fn silence(who: Who) -> String {
    format!("{} says nothing.", subject(who))
}
pub fn click(on: bool) -> &'static str {
    if on { "The recorder clicks on." } else { "The recorder clicks off." }
}

/// Split words so that names can be marked: everyone hears those.
pub fn with_names<'a>(night: &Night, words: &'a str, style: Style) -> Vec<Span<'a>> {
    let world = &night.script().world;
    let mut names: Vec<&str> =
        world.names_in(words).iter().flat_map(|a| world.info(*a).names.iter().map(String::as_str)).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut out = Vec::new();
    let mut rest = words;
    loop {
        let hit = names
            .iter()
            .filter_map(|n| {
                let i = rest.find(n)?;
                let before = rest[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
                let after = rest[i + n.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
                (before && after).then_some((i, n.len()))
            })
            .min_by_key(|(i, l)| (*i, std::cmp::Reverse(*l)));
        match hit {
            Some((i, l)) => {
                if i > 0 {
                    out.push(Span::new(&rest[..i], style));
                }
                let mut s = Span::new(&rest[i..i + l], style);
                s.under = true;
                out.push(s);
                rest = &rest[i + l..];
            }
            None => {
                if !rest.is_empty() {
                    out.push(Span::new(rest, style));
                }
                return out;
            }
        }
    }
}

pub fn joined(pieces: &[&Live]) -> String {
    pieces.iter().map(|p| p.words.as_str()).collect::<Vec<_>>().join(" ")
}

/// What one line of the choices does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Pick(Pick),
    Quiet(Option<u8>),
    Reply(u8),
}

/// One thing you could say.
#[derive(Clone, Debug)]
pub struct Opt {
    pub does: Does,
    pub words: String,
    /// What it is compared with what was said: "softer", "instead".
    pub tag: &'static str,
    pub chosen: bool,
}

impl Play {
    pub fn new(night: Night) -> Play {
        let mut p = Play {
            look: Look::Text,
            seen: 0,
            into: 0.0,
            number: NIGHTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            picks: vec![],
            quiet: None,
            reply: None,
            focus: 0,
            sheet: Sheet::None,
            scroll: 0.0,
            page: 0,
            filter: 0,
            cursor: Cursor::default(),
            fresh_paper: false,
            rise: 0.0,
            calm: 0.0,
            steady: 0.0,
            touched: false,
            rest: (0.0, 0.0),
            turned: 0.0,
            hurried: false,
            sat_down: night.turn,
            places: vec![],
            takes: RefCell::default(),
            glance: (0.0, 0.0),
            fitted: Cell::default(),
            notes: None,
            links: Rect::default(),
            clock_end: 0.0,
            still: false,
            trouble: None,
            aloud: false,
            cues: vec![],
            saying: None,
            begun: None,
            motor: None,
            night,
        };
        // Coming back to a saved night: everything already said is on the page.
        p.seen = p.night.moments.len().saturating_sub(1);
        if p.night.choices.is_empty() {
            p.seen = 0;
        }
        p.ready();
        p
    }

    /// Put the default choice on the table for the current line.
    fn ready(&mut self) {
        self.focus = 0;
        self.quiet = None;
        self.reply = None;
        self.rise = 0.0;
        self.calm = CALM;
        self.touched = false;
        self.places.clear();
        self.picks = match &self.night.current {
            Some(c) => {
                self.focus = c.pieces.iter().position(|p| p.text.is_some()).unwrap_or(0);
                c.pieces.iter().map(|p| if p.text.is_some() { Pick::AsIs } else { Pick::Omit }).collect()
            }
            None => vec![],
        };
    }

    /// For pictures and tests: show everything at once.
    pub fn settle(&mut self) {
        self.seen = self.night.moments.len();
        self.into = 99.0;
        self.rise = 1.0;
        self.calm = 0.0;
        self.steady = 99.0;
    }
    /// For pictures and tests: the same night with everything shown.
    pub fn again(&self) -> Play {
        let mut p = Play::new(self.night.clone());
        p.settle();
        (p.picks, p.focus) = (self.picks.clone(), self.focus);
        p
    }
    /// For pictures and tests: stop in the middle of a moment.
    pub fn pause_at(&mut self, moment: usize, into: f32) {
        self.seen = moment;
        self.into = into;
        self.still = true;
    }
    /// For pictures: stop while the page is still coming up, 0 to 1.
    pub fn pause_rise(&mut self, rise: f32) {
        self.rise = rise;
        self.still = true;
    }
    pub(crate) fn picks(&self) -> &[Pick] {
        &self.picks
    }
    pub fn set_picks(&mut self, p: &[Pick]) {
        self.picks = p.to_vec();
    }
    pub fn set_choice(&mut self, c: &Choice) {
        self.touched = true;
        match c {
            Choice::Render { picks, quiet } => (self.picks, self.quiet) = (picks.clone(), *quiet),
            Choice::Answer(i) => self.reply = Some(*i),
        }
    }
    pub fn set_focus(&mut self, stop: usize) {
        self.focus = stop;
    }

    /// How long a moment stays before the next one, in seconds.
    pub fn length(&self, i: usize) -> f32 {
        let what = &self.night.moments[i].what;
        let heard = self.saying.as_ref().map(|s| s.seconds);
        match what {
            Event::Said { pieces, .. } => {
                let silent = 0.35 + pieces.iter().map(|p| p.beats as f32 * 0.075 + 0.18).sum::<f32>();
                // The last of a line is silence. Nobody has to wait for it before they may answer.
                let rest = if i + 1 == self.night.moments.len() { 0.25 } else { 0.0 };
                heard.map_or(silent, |s| s + 0.12 - rest)
            }
            Event::Told { pieces, quiet, .. } => {
                let beats = pieces.iter().chain(quiet).map(|p| p.beats).sum::<u32>();
                heard.unwrap_or(0.5 + beats as f32 * 0.03).max(TAIL + 0.4) + self.landing(i)
            }
            Event::Voice { words, .. } => {
                heard.unwrap_or(0.5 + words.beats as f32 * 0.03).max(TAIL + 0.4) + self.landing(i)
            }
            Event::Did { text, .. } => reading(text),
            Event::Tape(_) | Event::Silence { .. } => reading(""),
            Event::Shown { .. } => 1.4,
        }
    }

    /// How long nobody says anything after you did. Whatever your words did to the two of them is on their
    /// faces now, and nothing else on the screen moves. The more they did, the longer it takes.
    fn landing(&self, i: usize) -> f32 {
        let both = [Who::Prisoner, Who::Inspector].map(|w| self.night.mind(w));
        let noticed = both.iter().any(|m| m.clashes.iter().any(|c| c.found as usize == i));
        let felt = both.iter().any(|m| m.feelings.iter().any(|f| f.moment as usize == i && f.by != 0));
        // What they do about it does not wait until they have thought it over.
        let next = self.night.moments.get(i + 1).map(|m| &m.what);
        let does = matches!(next, Some(Event::Did { .. } | Event::Silence { .. } | Event::Tape(_)));
        let t = match (noticed, felt, does) {
            (true, _, false) => 1.5,
            (true, _, true) => 0.6,
            (_, true, false) => 1.1,
            (_, _, false) => 0.7,
            _ => return -TAIL,
        };
        // Where there are no faces there is less to see.
        if self.look == Look::Room { t } else { t * 0.5 }
    }

    /// How long it takes to say a line, as it is heard: theirs, or with your picks what you make of it.
    fn takes(&self, cur: &Current, yours: Option<&[Pick]>) -> f32 {
        let pieces: Vec<Live> = match yours {
            Some(_) => self.told(cur).into_iter().cloned().collect(),
            None => cur.pieces.iter().filter_map(|p| p.text.clone()).collect(),
        };
        let by_beats = pieces.iter().map(|p| p.beats).sum::<u32>() as f32 * BEAT;
        if !self.aloud {
            return by_beats;
        }
        let key = (cur.moment, yours.map(|p| p.to_vec()));
        if let Some(t) = self.takes.borrow().get(&key) {
            return *t;
        }
        // Somebody has to say it to know. Nobody hears it.
        let t = match yours {
            Some(picks) => {
                let what = Event::Told { of: 0, to: cur.by.other(), picks: picks.to_vec(), pieces, quiet: None };
                let mut n = self.night.clone();
                n.moments.push(Moment { clock: n.clock, taped: false, cause: None, what });
                voices::begin(&n, n.moments.len() - 1, &mut vec![])
            }
            None => voices::begin(&self.night, cur.moment as usize, &mut vec![]),
        };
        let t = t.map_or(by_beats, |s| s.seconds);
        self.takes.borrow_mut().insert(key, t);
        t
    }

    /// When each word of a moment comes, counted from its beginning. The words of `pieces` only.
    pub fn arrivals(&self, pieces: &[Live]) -> Vec<Vec<f32>> {
        if let Some(v) = self.saying.as_ref().filter(|v| !v.words.is_empty()) {
            // With the voice. A dash on its own is not a word to the voice.
            let mut n = 0;
            return pieces
                .iter()
                .map(|p| {
                    let words = p.words.split_whitespace();
                    words
                        .map(|w| {
                            let t = v.words[n.min(v.words.len() - 1)];
                            n += w.contains(char::is_alphanumeric) as usize;
                            t
                        })
                        .collect()
                })
                .collect();
        }
        let (mut t, each, gap) = (0.12, 0.075, 0.18);
        pieces
            .iter()
            .map(|p| {
                let long = p.beats as f32 * each;
                let n = p.words.split_whitespace().count().max(1) as f32;
                let v = (0..n as usize).map(|i| t + long * i as f32 / n).collect();
                t += long + gap;
                v
            })
            .collect()
    }

    pub fn choosing(&self) -> bool {
        self.seen >= self.night.moments.len() && self.night.current.is_some()
    }
    /// A lie was caught, and it is your turn to answer for it.
    pub fn caught(&self) -> bool {
        self.choosing()
            && self.night.current.as_ref().is_some_and(|c| self.night.accusations.iter().any(|a| a.moment == c.moment))
    }

    /// In the room a paper stays up until it has been put down.
    pub(crate) fn paper_up(&self) -> Option<usize> {
        match self.night.moments.get(self.seen).map(|m| &m.what) {
            Some(Event::Shown { item, .. }) if self.look == Look::Room => Some(*item),
            _ => None,
        }
    }

    /// Whether a press can mean "say it": something was done on this turn, or the page has been there for a
    /// while and nobody was hammering.
    pub(crate) fn meant(&self) -> bool {
        self.touched || self.steady.min(self.into) >= MEANT
    }

    fn advance(&mut self, ui: &mut Ui) {
        if self.sheet != Sheet::None || self.still {
            return;
        }
        let (x, y) = (ui.input.mouse.0 / ui.c.w * 2.0 - 1.0, ui.input.mouse.1 / ui.c.h * 2.0 - 1.0);
        if self.look == Look::Room && !self.choosing() && x.abs() <= 1.0 && y.abs() <= 1.0 {
            let k = 1.0 - (-ui.dt * 3.0).exp();
            self.glance.0 += (x - self.glance.0) * k;
            self.glance.1 += (y - self.glance.1) * k;
        }
        if self.choosing() && self.rise < 1.0 {
            // When a lie is caught, the two papers are put down one after the other.
            let caught = self.caught();
            let was = self.rise;
            self.rise = (was + ui.dt / if caught { 1.1 } else { 0.2 }).min(1.0);
            ui.moving = true;
            for (n, at) in [0.0, 0.45].into_iter().enumerate() {
                if caught && self.aloud && was <= at && self.rise > at {
                    self.cues.push(Cue::Noise { which: Noises::Paper, take: n as u32, pan: 0.2 });
                }
            }
        }
        let on_links = self.links.has(ui.input.mouse.0, ui.input.mouse.1);
        let press = (ui.input.clicked && !on_links) || ui.go();
        let len = self.night.moments.len();
        self.steady += ui.dt;
        if self.seen >= len {
            self.into += ui.dt;
            // Until a press can say it, the button does not look as if it could.
            ui.moving |= !self.meant();
            if self.calm > 0.0 {
                self.calm -= ui.dt;
                ui.moving = true;
                // A click that was meant to hurry them along must not choose what comes up under the mouse.
                let (x, y) = (ui.input.mouse.0 - self.rest.0, ui.input.mouse.1 - self.rest.1);
                if ui.input.clicked && !on_links && x.hypot(y) < 8.0 * ui.fit {
                    self.steady = 0.0;
                    ui.input.clicked = false;
                }
            }
            return;
        }
        if self.aloud && self.begun != Some(self.seen) {
            self.begun = Some(self.seen);
            self.saying = voices::begin(&self.night, self.seen, &mut self.cues);
            self.pass_over();
        } else {
            // By what has really been heard, if there is something to hear.
            let heard = self.saying.as_ref().and_then(|s| s.heard());
            self.into = heard.map_or(self.into + ui.dt, |t| t.max(self.into));
        }
        let paper = self.paper_up().is_some();
        ui.moving = true;
        // How they take it is all there is to go by, so it cannot be passed over unseen.
        let least = match self.night.moments[self.seen].what {
            Event::Did { .. } | Event::Tape(_) | Event::Silence { .. } => NOTICED,
            Event::Shown { .. } if paper => CALM,
            _ => 0.0,
        };
        let skip = press && self.into >= least;
        if press {
            Self::swallow(ui);
            self.steady = 0.0;
        }
        if !skip && (paper || self.into < self.length(self.seen)) {
            ui.moving = !paper || self.into < least;
            return;
        }
        // One press, one moment.
        if skip {
            self.hurried |= !paper;
            self.cues.extend(self.aloud.then_some(Cue::Hush));
        }
        self.fresh_paper |= matches!(self.night.moments[self.seen].what, Event::Shown { .. });
        self.seen += 1;
        self.into = 0.0;
        self.saying = None;
        self.calm = CALM;
        self.rest = ui.input.mouse;
    }

    /// This press has done what it was for.
    fn swallow(ui: &mut Ui) {
        ui.input.clicked = false;
        ui.input.keys.retain(|k| !matches!(k, Key::Enter | Key::Space));
    }

    /// What you pass on word for word has just been heard and read twice. Of that you begin to speak, and the
    /// rest goes under while everybody looks at everybody. What is your own is heard whole.
    fn pass_over(&mut self) {
        let said;
        let (whose, pieces): (Vec<Whose>, _) = match &self.night.moments[self.seen].what {
            Event::Told { picks, pieces, .. } => {
                let whose = |p: &Pick| if *p == Pick::AsIs { Whose::Theirs } else { Whose::Yours };
                (picks.iter().filter(|p| **p != Pick::Omit).map(whose).collect(), pieces)
            }
            Event::Voice { words, .. } => {
                said = vec![words.clone()];
                (vec![Whose::Yours], &said)
            }
            _ => return,
        };
        let (Some(s), Some(Cue::Speak { samples, .. })) = (&mut self.saying, self.cues.last_mut()) else { return };
        if whose.len() != pieces.len() {
            return;
        }
        // From when to when each piece is said.
        let mut n = 0;
        let mut parts: Vec<(f32, f32, Whose)> = vec![];
        for (p, whose) in pieces.iter().zip(whose) {
            let words = voices::spoken(&p.words);
            if words > 0 {
                let Some(t) = s.words.get(n) else { return };
                parts.push((*t, 0.0, whose));
            }
            n += words;
        }
        // A whisper comes after the rest.
        parts.extend(s.breath.map(|b| (b, 0.0, Whose::Breath)));
        for i in 0..parts.len() {
            parts[i].1 = parts.get(i + 1).map_or(s.seconds, |p| p.0);
        }
        let kept = kept(&parts, &s.words);
        if kept.iter().map(|k| k.1 - k.0).sum::<f32>() > s.seconds - 0.8 {
            return;
        }
        *samples = samples.excerpt(&kept);
        s.seconds = samples.seconds();
        s.mouth.resize((s.seconds * MOUTHS as f32) as usize, Default::default());
    }

    // ---- what you are about to say --------------------------------------------

    /// How many places there are to choose at: every piece, and what you add under your breath.
    pub(crate) fn stops(&self, cur: &Current) -> usize {
        if cur.replies.is_empty() { cur.pieces.len() + !cur.quiet.is_empty() as usize } else { 1 }
    }

    /// Everything that can be said at one of them.
    pub(crate) fn options(&self, cur: &Current, stop: usize) -> Vec<Opt> {
        if !cur.replies.is_empty() {
            let say = |(i, r): (usize, &Live)| Opt {
                does: Does::Reply(i as u8),
                words: r.words.clone(),
                tag: "",
                chosen: self.reply == Some(i as u8),
            };
            return cur.replies.iter().enumerate().map(say).collect();
        }
        let Some(p) = cur.pieces.get(stop) else {
            let q =
                |i: Option<u8>, words: String| Opt { does: Does::Quiet(i), words, tag: "", chosen: self.quiet == i };
            let mut v = vec![q(None, format!("Nothing to {}", pronoun(cur.by)))];
            v.extend(cur.quiet.iter().enumerate().map(|(i, l)| q(Some(i as u8), l.words.clone())));
            return v;
        };
        p.picks()
            .into_iter()
            .map(|pick| {
                let (tag, words) = match pick {
                    Pick::AsIs => ("", "As it is"),
                    Pick::Omit if p.text.is_none() => ("", "Add nothing"),
                    Pick::Omit => ("", "Leave it out"),
                    Pick::Soft => ("softer", p.soft.as_ref().unwrap().words.as_str()),
                    Pick::Sharp => ("sharper", p.sharp.as_ref().unwrap().words.as_str()),
                    Pick::Alt(a) => {
                        (if p.text.is_none() { "added" } else { "instead" }, p.alts[a as usize].words.as_str())
                    }
                };
                Opt { does: Does::Pick(pick), words: words.into(), tag, chosen: self.picks.get(stop) == Some(&pick) }
            })
            .collect()
    }

    pub(crate) fn take(&mut self, stop: usize, does: Does) {
        self.focus = stop;
        self.touched = true;
        match does {
            Does::Pick(p) => self.picks[stop] = p,
            Does::Quiet(q) => self.quiet = q,
            Does::Reply(r) => self.reply = Some(r),
        }
    }

    /// What will come out of your mouth, piece by piece.
    pub(crate) fn told<'a>(&self, cur: &'a Current) -> Vec<&'a Live> {
        cur.pieces.iter().zip(&self.picks).filter_map(|(p, k)| p.get(*k)).collect()
    }

    fn choice(&self) -> Option<Choice> {
        let c = self.night.current.as_ref()?;
        if c.replies.is_empty() {
            Some(Choice::Render { picks: self.picks.clone(), quiet: self.quiet })
        } else {
            self.reply.map(Choice::Answer)
        }
    }

    pub(crate) fn speak(&mut self) -> bool {
        let Some(c) = self.choice() else { return false };
        if self.night.choose(&c).is_err() {
            return false;
        }
        self.into = 0.0;
        self.scroll = 0.0;
        self.ready();
        true
    }

    /// Left and right go from piece to piece, up and down through what it could become. An answer has no
    /// pieces: there they go to what stands beside it.
    pub(crate) fn choose_with_keys(&mut self, ui: &Ui, cur: &Current) {
        let n = self.stops(cur);
        let across = ui.key(Key::Right) as i32 - ui.key(Key::Left) as i32;
        let answer = !cur.replies.is_empty();
        if across != 0 && !answer {
            self.go_to((self.focus + (n as i32 + across) as usize) % n);
        }
        if ui.key(Key::Char(WHISPER)) && !cur.quiet.is_empty() {
            self.go_to(cur.pieces.len());
        }
        self.focus = self.focus.min(n - 1);
        let options = self.options(cur, self.focus);
        let at = options.iter().position(|o| o.chosen);
        let len = options.len();
        let next = if across != 0 && answer {
            Some(at.map_or(0, |i| beside(&self.places, i, across as f32)))
        } else if ui.key(Key::Down) {
            Some(at.map_or(0, |i| (i + 1) % len))
        } else if ui.key(Key::Up) {
            Some(at.map_or(len - 1, |i| (i + len - 1) % len))
        } else {
            ui.number(len)
        };
        if let Some(i) = next {
            self.take(self.focus, options[i].does);
        }
    }

    /// Work on another piece.
    pub(crate) fn go_to(&mut self, stop: usize) {
        self.focus = stop;
        self.touched = true;
    }

    /// Names cross the table whatever you do. Say which, when it matters.
    pub(crate) fn carries(&self, cur: &Current, told: &[&Live]) -> String {
        let world = &self.night.script().world;
        let names = |v: &mut dyn Iterator<Item = &Live>| -> Vec<Atom> {
            let mut out: Vec<Atom> = v.flat_map(|l| world.names_in(&l.words)).collect();
            out.sort();
            out.dedup();
            out
        };
        let was = names(&mut cur.pieces.iter().filter_map(|p| p.text.as_ref()));
        let is = names(&mut told.iter().copied());
        let list = |v: Vec<&Atom>| v.iter().map(|a| world.info(**a).names[0].clone()).collect::<Vec<_>>().join(" and ");
        let dropped: Vec<&Atom> = was.iter().filter(|a| !is.contains(a)).collect();
        let added: Vec<&Atom> = is.iter().filter(|a| !was.contains(a)).collect();
        let (they, them) = (subject(cur.by.other()), pronoun(cur.by));
        let mut out = String::new();
        if !dropped.is_empty() {
            out += &format!("{they} heard {them} say {}. ", list(dropped));
        }
        if !added.is_empty() {
            out += &format!("{} will hear you say {}.", subject(cur.by), list(added));
        }
        out
    }

    // ---- one frame -----------------------------------------------------------

    pub fn frame(&mut self, ui: &mut Ui) -> Leave {
        // Whoever opens a page in the middle of a line finds the line where it was.
        if let Some(s) = &self.saying {
            s.hold(self.sheet != Sheet::None);
        }
        if self.turned > 0.0 {
            self.turned -= ui.dt;
            ui.moving = true;
            ui.input.clicked = false;
        }
        if self.sheet != Sheet::None {
            return self.open_sheet(ui);
        }
        self.advance(ui);
        let tape = self.taping();
        if self.aloud && self.motor != Some(tape) {
            self.motor = Some(tape);
            self.cues.push(Cue::Tape(tape));
        }
        let mut leave = Leave::Stay;
        match self.look {
            Look::Room => self.room(ui, &mut leave),
            Look::Text => self.page_of_text(ui, &mut leave),
        }
        if ui.key(Key::Char('n')) || ui.key(Key::Tab) {
            self.open(Sheet::Notebook);
        }
        if ui.key(Key::Char('f')) && self.shown_items().next().is_some() {
            self.open(Sheet::Folder);
        }
        if ui.key(Key::Escape) {
            self.open(Sheet::Menu);
        }
        leave
    }

    /// Back to the table. The press that did this was not meant for what is underneath.
    pub(crate) fn close(&mut self) {
        self.sheet = Sheet::None;
        (self.calm, self.turned, self.steady) = (CALM, CALM, 0.0);
    }

    pub fn open(&mut self, s: Sheet) {
        self.sheet = s;
        self.page = 0;
        self.cursor = Cursor::default();
        self.turned = CALM;
        if s == Sheet::Folder {
            self.fresh_paper = false;
        }
    }

    /// The moments that have been shown, the one going on included.
    pub(crate) fn so_far(&self) -> &[Moment] {
        &self.night.moments[..(self.seen + 1).min(self.night.moments.len())]
    }
    /// What the two of them did between what you said and the line that begins at this moment.
    pub(crate) fn stir(&self, said: usize) -> &[Moment] {
        let quiet = |m: &Moment| !matches!(m.what, Event::Did { .. } | Event::Silence { .. } | Event::Tape(_));
        let from = self.night.moments[..said].iter().rposition(quiet).map_or(0, |i| i + 1);
        &self.night.moments[from..said]
    }
    /// How long after the moment in which the recorder is switched begins its key goes down. If she has just been
    /// seen to do it, it is down.
    fn key_down(&self, i: usize) -> f32 {
        let beats = &self.night.script().beats;
        let does_it = |m: &Moment| matches!(&m.what, Event::Did { beat, .. } if beats[*beat].does == "tape");
        if self.night.moments[i.saturating_sub(2)..i].iter().any(does_it) { 0.0 } else { voices::KEY }
    }
    /// Whether the recorder is running, as far as the page has come.
    pub fn taping(&self) -> bool {
        // While her hand is still on its way, it is as it was.
        let early = |i: usize| i == self.seen && self.into < self.key_down(i);
        let last = self.so_far().iter().enumerate().rev().find_map(|(i, m)| match m.what {
            Event::Tape(on) => Some(on != early(i)),
            _ => None,
        });
        last.unwrap_or(false)
    }
    /// How much of a note about what they do can be seen by now. They do it first.
    pub(crate) fn noted(&self, i: usize) -> f32 {
        if i < self.seen {
            return 1.0;
        }
        let after =
            if matches!(self.night.moments[i].what, Event::Tape(_)) { self.key_down(i).max(NOTE) } else { NOTE };
        ((self.into - after) * 7.0).clamp(0.0, 1.0)
    }
    pub(crate) fn clock(&self) -> i32 {
        self.so_far().last().map(|m| m.clock).unwrap_or(self.night.script().start_clock)
    }

    pub(crate) fn shown_items(&self) -> impl Iterator<Item = usize> + '_ {
        self.so_far().iter().filter_map(|m| match m.what {
            Event::Shown { item, .. } => Some(item),
            _ => None,
        })
    }

    /// Which pieces of an earlier line were openings.
    pub(crate) fn openings(&self, of: u32) -> Vec<bool> {
        match &self.night.moments[of as usize].what {
            Event::Said { line, .. } => {
                self.night.script().lines[*line].pieces.iter().map(|p| p.text.is_none()).collect()
            }
            _ => vec![],
        }
    }

    /// The buttons that are always there. Returns how much room they take from the right.
    pub(crate) fn always(&mut self, ui: &mut Ui, right: f32, middle: f32) -> f32 {
        let u = ui.u;
        let mut x = right;
        for (n, label, hint, sheet) in
            [(2, "Menu", "Esc", Sheet::Menu), (3, "Notebook", "N", Sheet::Notebook), (4, "Papers", "F", Sheet::Folder)]
        {
            if sheet == Sheet::Folder && self.shown_items().next().is_none() {
                continue;
            }
            let lit = sheet == Sheet::Folder && self.fresh_paper;
            let (w, hit) = ui.link(id(&[n]), x, middle, label, hint, lit);
            if hit {
                self.open(sheet);
            }
            x -= w + 6.0 * u;
        }
        self.links = Rect::new(x, middle - 20.0 * u, right - x, 40.0 * u);
        right - x
    }

    /// The clock, and the red light. Always in sight. Remembers where it ends.
    pub(crate) fn clock_and_light(&mut self, ui: &mut Ui, x: f32, middle: f32) {
        let u = ui.u;
        let s = ui.style(FELL, 21.0, ink::PLAIN);
        let w = ui.text_beside(&[Span::new(&interp_sim::trace::clock_text(self.clock()), s)], x, middle);
        let on = self.taping();
        let k = on as u8 as f32;
        let d = 13.0 * u;
        let x = x + w + 20.0 * u;
        ui.c.round(Rect::new(x, middle - d * 0.5, d, d), ink::DARK_LIGHT.mix(ink::LIGHT, k), d * 0.5);
        let (words, c) = if on { ("Recording", ink::RED) } else { ("Not recording", ink::QUIET) };
        let s = ui.style(SERIF, 15.0, c);
        let x = x + d + 9.0 * u;
        self.clock_end = x + ui.text_beside(&[Span::new(words, s)], x, middle);
        if self.trouble.is_some() {
            // Why is in the menu. That it is so has to be seen before the night is left.
            let x = self.clock_end + 18.0 * u;
            self.clock_end = x + ui.text_beside(&[Span::new("Not saved", s.color(ink::RED))], x, middle);
        }
    }

    /// Whether the time you take is so far from theirs that anyone would wonder, and what to call that.
    pub(crate) fn odd(&self, cur: &Current) -> Option<String> {
        use interp_sim::mind::{too_long, too_short};
        let (was, is) = self.beats(cur);
        let what = match (too_short(was, is), too_long(was, is)) {
            (0, 0) => return None,
            (0, _) => "longer",
            _ => "shorter",
        };
        Some(format!("Much {what} than what {} said", subject(cur.by).to_lowercase()))
    }
    fn beats(&self, cur: &Current) -> (u32, u32) {
        let was = cur.pieces.iter().filter_map(|p| p.text.as_ref()).map(|t| t.beats).sum();
        (was, self.told(cur).iter().map(|t| t.beats).sum())
    }

    /// What the two strokes are.
    pub(crate) fn about_lengths(&self, ui: &Ui, cur: &Current, w: f32, align: Align) -> Layout {
        let (words, c) = match self.odd(cur) {
            Some(t) => (t, ink::RED),
            None if self.night.turn < 3 => ("Everyone hears how long you talk".into(), ink::PLAIN),
            None => ("How long it takes to say".into(), ink::QUIET),
        };
        layout(ui.fonts, &[Span::new(&words, ui.style(ITALIC, 15.0, c))], w, 1.25, align)
    }

    /// How long they talked and how long you will: everyone at the table can tell. Returns its width.
    pub(crate) fn lengths(&self, ui: &mut Ui, cur: &Current, x: f32, middle: f32) -> f32 {
        let u = ui.u;
        let (was, is) = (self.takes(cur, None), self.takes(cur, Some(&self.picks)));
        let odd = self.odd(cur).is_some();
        let most = was.max(is).max(4.0);
        for (k, (who, n, c)) in
            [(subject(cur.by), was, language(cur.by)), ("You", is, language(cur.by.other()))].into_iter().enumerate()
        {
            let y = middle + (k as f32 * 20.0 - 10.0) * u;
            // Red when your version is so short or long that anyone would wonder.
            let s = ui.style(SERIF, 15.0, if k == 1 && odd { ink::RED } else { ink::QUIET });
            ui.text_beside(&[Span::new(who, s)], x, y);
            let seconds = format!("{:.0} s", if n > 0.0 { n.max(1.0) } else { 0.0 });
            let l = ui.lay(&[Span::new(&seconds, s)], 200.0 * u, 1.3);
            ui.c.text(&l, x + 66.0 * u - l.w, y - l.h * 0.5);
            let long = 130.0 * u * n / most;
            if n > 0.0 {
                let (x, y) = (x + 76.0 * u, y + u);
                ui.c.gouge((x, y), (x + long, y), 5.0 * u, (0.03, 0.12), c, 71 + k as u32);
            }
        }
        LENGTHS * u
    }
}

/// Whose words you are saying.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Whose {
    Theirs,
    Yours,
    /// Under your breath.
    Breath,
}

/// Which part of a voice is heard: from when, to when, and how long it takes to go under at the end. `parts`
/// are the pieces, from when to when and whose they are; `words` is when each word begins.
fn kept(parts: &[(f32, f32, Whose)], words: &[f32]) -> Vec<(f32, f32, f32)> {
    let mut out: Vec<(f32, f32, f32)> = vec![];
    let mut i = 0;
    while i < parts.len() {
        let whose = parts[i].2;
        let to = (i..parts.len()).take_while(|k| parts[*k].2 == whose).last().unwrap();
        // The breath before the first word belongs to it.
        let (from, end) = (if i == 0 { 0.0 } else { parts[i].0 - 0.05 }, parts[to].1);
        let end = if to + 1 < parts.len() { end - 0.05 } else { end };
        let hum = match (whose, i) {
            (Whose::Yours, _) => OWN,
            (Whose::Breath, _) => 99.0,
            (_, 0) => HUM.0,
            _ => HUM.1,
        };
        // Not in the middle of a word, unless it is a long one.
        let word = words.iter().copied().find(|t| *t > from + hum).unwrap_or(end).min(from + hum + 0.7);
        out.push(if word + 0.6 >= end { (from, end, 0.0) } else { (from, word, 0.45) });
        i = to + 1;
    }
    out
}

/// The choice that stands beside this one on the left or on the right: in the nearest column there is, at the
/// nearest height.
fn beside(places: &[(f32, f32)], i: usize, way: f32) -> usize {
    let Some(at) = places.get(i) else { return i };
    let far = |p: &(f32, f32)| ((p.0 - at.0) * way, (p.1 - at.1).abs());
    let there = places.iter().enumerate().filter(|(_, p)| far(p).0 > 1.0);
    there.min_by(|a, b| far(a.1).partial_cmp(&far(b.1)).unwrap()).map_or(i, |p| p.0)
}

/// Why something could not be written, for somebody who plays and does not program.
pub(crate) fn in_words(why: &str) -> String {
    let (text, number) = why.split_once(" (os error ").unwrap_or((why, ""));
    // Linux and Windows have numbers of their own for the same thing.
    match number.trim_end_matches(')') {
        "28" | "39" | "112" => "The disk is full.".into(),
        "1" | "5" | "13" | "30" => "Its folder cannot be written to.".into(),
        _ => format!("{}.", text.trim_end_matches('.')),
    }
}

/// The key for what you add under your breath.
pub const WHISPER: char = 'w';

/// How wide the two strokes are with their numbers.
pub const LENGTHS: f32 = 206.0;

pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use interp_sim::players::{self, Dice, Player};

    /// How somebody reads: words a minute, seconds of thought for a line, for a piece, for a click and for an
    /// accusation, how much of what they could say they look at once they know how it goes, and the notebook.
    struct Reader(f32, f32, f32, f32, f32, f32, f32);
    const QUICK: Reader = Reader(240.0, 1.5, 0.6, 0.5, 3.0, 0.6, 0.0);
    const MIDDLE: Reader = Reader(220.0, 3.0, 0.9, 0.7, 6.0, 1.0, 50.0);

    impl Reader {
        fn read(&self, words: f32) -> f32 {
            words / self.0 * 60.0
        }
        /// Seconds from when it is their turn until they say this.
        fn turn(&self, p: &Play, cur: &Current, choice: &Choice, honest: bool) -> f32 {
            let turn = p.night.choices.len();
            let mut t = 0.7 + self.1 + if p.caught() { self.4 } else { 0.0 };
            let Choice::Render { picks, .. } = choice else {
                return t + self.read(cur.replies.iter().map(|q| count(&q.words)).sum()) + self.3 + self.1 * 0.3;
            };
            let mut words = cur.quiet.iter().map(|q| count(&q.words)).sum::<f32>();
            for piece in &cur.pieces {
                for k in piece.picks() {
                    let n = piece.get(k).map_or(0.0, |l| count(&l.words)) + 1.0;
                    let known = matches!(k, Pick::AsIs | Pick::Omit);
                    words += if !known {
                        n
                    } else if turn < 3 {
                        3.0
                    } else {
                        0.0
                    };
                }
            }
            let stops = cur.pieces.len() + !cur.quiet.is_empty() as usize;
            t += if turn < 5 { 1.0 } else { self.5 } * (self.read(words) + self.2 * stops as f32);
            t += self.3 * picks.iter().filter(|k| **k != Pick::AsIs).count() as f32;
            t + if honest { 0.0 } else { self.read(count(&joined(&p.told(cur)))) * 0.7 }
        }
    }

    /// The seconds of a night: their voices, yours, the looks after yours, what they do, and then what the two
    /// readers take for the papers, for everything they could say, and for the first and last page.
    #[derive(Clone, Copy, Default, Debug)]
    struct Spent {
        theirs: f32,
        yours: f32,
        /// Your voice if it said every word.
        whole: f32,
        looks: f32,
        does: f32,
        papers: [f32; 2],
        reading: [f32; 2],
        pages: [f32; 2],
    }

    fn count(s: &str) -> f32 {
        s.split_whitespace().count() as f32
    }

    /// Play a night at the table and look at the clock. Nobody presses anything before it is time.
    fn sit(script: &std::sync::Arc<Script>, who: Player, seed: u64) -> Spent {
        const DT: f32 = 0.05;
        let fonts = fonts();
        let mut warm = HashMap::new();
        let mut frame = |p: &mut Play, dt: f32, key: Option<Key>| {
            let input = Input { mouse: (-9.0, -9.0), keys: key.into_iter().collect(), ..Default::default() };
            p.advance(&mut Ui::new(1600.0, 900.0, &fonts, input, 100, dt, &mut warm));
        };
        let both = |f: &dyn Fn(&Reader) -> f32| [f(&QUICK), f(&MIDDLE)];
        let add = |a: &mut [f32; 2], b: [f32; 2]| (0..2).for_each(|i| a[i] += b[i]);
        let mut t = Spent::default();
        let mut d = Dice::new(seed);
        let mut p = Play::new(Night::new(script.clone()));
        (p.look, p.aloud) = (Look::Room, true);
        while !p.night.over() || p.seen < p.night.moments.len() {
            if p.choosing() {
                let cur = p.night.current.clone().unwrap();
                let choice = players::choose(who, &p.night, &mut d);
                let honest = p.night.faithful().as_ref() == Some(&choice);
                p.set_choice(&choice);
                add(&mut t.reading, both(&|r| r.turn(&p, &cur, &choice, honest)));
                assert!(p.speak());
            } else if let Some(i) = p.paper_up() {
                let i = &script.items[i];
                let long = count(&i.title) + count(&i.from) + i.excerpts.iter().map(|e| count(&e.words)).sum::<f32>();
                add(&mut t.papers, both(&|r| r.read(long) + 2.0));
                p.into = 9.0;
                frame(&mut p, 0.0, Some(Key::Enter));
            } else {
                let (i, new) = (p.seen, p.begun != Some(p.seen));
                frame(&mut p, DT, None);
                let talking = p.saying.as_ref().is_some_and(|s| p.into < s.seconds);
                match p.night.moments[i].what {
                    Event::Said { .. } => t.theirs += DT,
                    Event::Told { .. } | Event::Voice { .. } => {
                        if new {
                            t.whole += voices::begin(&p.night, i, &mut vec![]).map_or(0.5, |s| s.seconds + 0.12);
                        }
                        *if talking { &mut t.yours } else { &mut t.looks } += DT;
                    }
                    _ => t.does += DT,
                }
            }
            p.cues.clear();
        }
        let intro: f32 = script.intro.iter().map(|s| count(s)).sum();
        let end: f32 = p.night.ending_text().iter().map(|s| count(s)).sum();
        t.pages = both(&|r| r.read(intro + end) + 10.0 + r.6);
        t
    }

    /// Nobody waits long for words they have just read, and there is always time to look at the two of them.
    #[test]
    fn a_night_has_the_right_length() {
        let script = crate::trial::writing();
        let nights = [(Player::Occasional, 0), (Player::Reckless, 1), (Player::Random, 2), (Player::Honest, 0)];
        let all: Vec<Spent> = std::thread::scope(|s| {
            let script = &script;
            let hands: Vec<_> = nights.iter().map(|(p, n)| s.spawn(move || sit(script, *p, *n))).collect();
            hands.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mean = |f: &dyn Fn(&Spent) -> f32| all.iter().map(f).sum::<f32>() / all.len() as f32;
        let (yours, whole, looks) = (mean(&|t| t.yours), mean(&|t| t.whole), mean(&|t| t.looks));
        let does = mean(&|t| t.does);
        println!(
            "seconds: their voices {:.0}, yours {yours:.0} of {whole:.0}, looks {looks:.0}, what they do {does:.0}",
            mean(&|t| t.theirs)
        );
        for (i, name) in ["quick", "middle"].into_iter().enumerate() {
            let one = |t: &Spent| t.theirs + t.yours + t.looks + t.does + t.papers[i] + t.reading[i] + t.pages[i];
            for (t, (who, _)) in all.iter().zip(&nights) {
                println!(
                    "{name}, {who:?}: {:.1} minutes; theirs {:.0}, yours {:.0}, looks {:.0}, does {:.0}, choosing {:.0}",
                    one(t) / 60.0,
                    t.theirs,
                    t.yours,
                    t.looks,
                    t.does,
                    t.reading[i]
                );
            }
            let mut long: Vec<f32> = all.iter().map(|t| one(t) / 60.0).collect();
            println!(
                "{name}: papers {:.0} s, choices {:.0} s, first and last page and notebook {:.0} s; honest {:.1} minutes",
                mean(&|t| t.papers[i]),
                mean(&|t| t.reading[i]),
                mean(&|t| t.pages[i]),
                long.last().unwrap()
            );
            long.sort_by(f32::total_cmp);
            println!("{name}: {:.1} to {:.1} to {:.1} minutes", long[0], long[long.len() / 2], long[long.len() - 1]);
        }
        assert!(yours < 0.6 * whole, "your own voice says everything again");
        // What they do about your words comes while the last of them fade, so most of the looking is done then.
        assert!(looks > 8.0 && looks + does > 100.0, "there is no time to look at them");
    }

    /// The nights of this file are looked at one frame at a time.
    struct Table {
        play: Play,
        fonts: Vec<Font>,
        warm: HashMap<u64, f32>,
        size: (f32, f32, i32),
        spots: Vec<(u64, Rect)>,
        canvas: Option<Canvas>,
    }
    impl Table {
        fn new(night: Night, look: Look, size: (f32, f32, i32)) -> Table {
            let mut play = Play::new(night);
            play.look = look;
            play.settle();
            Table { play, fonts: fonts(), warm: HashMap::new(), size, spots: vec![], canvas: None }
        }
        fn frame(&mut self, dt: f32, input: Input) -> Leave {
            let (w, h, text) = self.size;
            let mut ui = Ui::new(w, h, &self.fonts, input, text, dt, &mut self.warm);
            let leave = self.play.frame(&mut ui);
            self.spots = std::mem::take(&mut ui.spots);
            self.canvas = Some(ui.c);
            leave
        }
        fn key(&mut self, k: Key) -> Leave {
            self.frame(0.02, Input { mouse: (-9.0, -9.0), keys: vec![k], ..Default::default() })
        }
        fn click(&mut self, n: u64) -> Leave {
            let (_, r) = *self.spots.iter().find(|s| s.0 == id(&[n])).expect("no such button");
            let mouse = (r.x + r.w * 0.5, r.y + r.h * 0.5);
            self.frame(0.02, Input { mouse, clicked: true, ..Default::default() })
        }
        fn wait(&mut self, seconds: f32) {
            for _ in 0..(seconds / 0.02).round() as usize {
                self.frame(0.02, Input { mouse: (-9.0, -9.0), ..Default::default() });
            }
        }
    }

    /// The first turn of some night that has what you ask for.
    fn turn_with(f: impl Fn(&Current) -> bool) -> Night {
        let script = crate::trial::writing();
        for seed in 0..60 {
            let mut d = Dice::new(seed);
            let mut n = Night::new(script.clone());
            while let Some(c) = &n.current {
                if f(c) {
                    return n;
                }
                let c = players::choose(Player::Random, &n, &mut d);
                n.choose(&c).unwrap();
            }
        }
        panic!("no such turn in sixty nights");
    }
    const SIZE: (f32, f32, i32) = (1600.0, 900.0, 100);

    #[test]
    fn the_second_half_of_a_double_click_does_nothing() {
        for look in [Look::Room, Look::Text] {
            let mut t = Table::new(turn_with(|c| c.replies.is_empty()), look, SIZE);
            for (button, sheet, close) in [(3, Sheet::Notebook, 63), (2, Sheet::Menu, 60)] {
                t.wait(1.0);
                t.click(button);
                assert_eq!(t.play.sheet, sheet);
                t.frame(0.02, Input::default());
                t.click(close);
                assert_eq!(t.play.sheet, sheet, "closed by the same double click");
                t.wait(1.0);
                t.click(close);
                assert_eq!(t.play.sheet, Sheet::None);
                t.frame(0.02, Input::default());
                t.click(2);
                assert_eq!(t.play.sheet, Sheet::None, "the menu opened by the same double click");
            }
        }
    }

    #[test]
    fn answers_beside_each_other_are_reached_with_left_and_right() {
        let mut t = Table::new(turn_with(|c| c.replies.len() > 3), Look::Room, SIZE);
        t.key(Key::Down);
        let places = t.play.places.clone();
        assert_eq!(t.play.reply, Some(0));
        t.key(Key::Right);
        let now = t.play.reply.unwrap() as usize;
        assert!(places[now].0 > places[0].0 && places[now].1 == places[0].1, "{places:?}: {now}");
        t.key(Key::Left);
        assert_eq!(t.play.reply, Some(0));
        t.key(Key::Left);
        assert_eq!(t.play.reply, Some(0), "there is nothing further to the left");
    }

    #[test]
    fn a_whisper_has_a_key_of_its_own() {
        for look in [Look::Room, Look::Text] {
            let night = turn_with(|c| c.replies.is_empty() && !c.quiet.is_empty());
            let mut t = Table::new(night, look, SIZE);
            t.key(Key::Char(WHISPER));
            t.key(Key::Down);
            assert_eq!(t.play.quiet, Some(0));
        }
    }

    /// Every piece can be taken up in what you are going to say as well, and all of the row of a choice is it.
    #[test]
    fn whole_rows_and_the_sentence_below_can_be_clicked() {
        let mut t = Table::new(turn_with(|c| c.pieces.len() > 2 && c.replies.is_empty()), Look::Room, SIZE);
        t.wait(0.1);
        let moment = t.play.night.current.as_ref().unwrap().moment as u64;
        let corner = |t: &Table, n: &[u64]| {
            let r = t.spots.iter().find(|s| s.0 == id(n)).expect("nothing to click").1;
            Input { mouse: (r.right() - 2.0, r.bottom() - 2.0), clicked: true, ..Default::default() }
        };
        let input = corner(&t, &[24, moment, 2]);
        t.frame(0.02, input);
        assert_eq!(t.play.focus, 2);
        let leave_out = t.play.options(t.play.night.current.as_ref().unwrap(), 2);
        let n = leave_out.iter().position(|o| o.does == Does::Pick(Pick::Omit)).unwrap();
        t.wait(0.1);
        let input = corner(&t, &[20, moment, 2, n as u64]);
        t.frame(0.02, input);
        assert_eq!(t.play.picks()[2], Pick::Omit);
    }

    #[test]
    fn a_night_that_cannot_be_kept_says_so_on_the_page() {
        for size in [(960.0, 600.0, 170), (960.0, 600.0, 100), (1920.0, 1080.0, 70), (1366.0, 768.0, 130), SIZE] {
            for look in [Look::Room, Look::Text] {
                let night = turn_with(|c| c.pieces.len() > 2 && c.replies.is_empty());
                let mut t = Table::new(night, look, size);
                t.play.trouble = Some("No space left on device (os error 28)".into());
                for sheet in [Sheet::None, Sheet::Menu] {
                    t.play.sheet = sheet;
                    t.wait(0.5);
                    let c = t.canvas.as_ref().unwrap();
                    let faults = crate::trial::faults(c);
                    assert!(faults.is_empty(), "{size:?}, {look:?}, {sheet:?}: {faults:#?}");
                    let words = if sheet == Sheet::Menu { "disk is full" } else { "Not saved" };
                    assert!(c.written.iter().any(|t| t.words.contains(words)), "{size:?}, {look:?}, {sheet:?}");
                }
            }
        }
        assert_eq!(in_words("There is not enough space on the disk. (os error 112)"), "The disk is full.");
        assert_eq!(in_words("Something else. (os error 7)"), "Something else.");
    }

    /// What stands beside the button is what will be heard, and a page that is opened stops the voice.
    #[test]
    fn the_seconds_are_those_that_are_heard() {
        let mut t = Table::new(turn_with(|c| c.pieces.len() > 2 && c.replies.is_empty()), Look::Room, SIZE);
        t.play.aloud = true;
        t.wait(1.0);
        let cur = t.play.night.current.clone().unwrap();
        for pick in [Pick::AsIs, Pick::Soft, Pick::Sharp, Pick::Omit] {
            let mut picks = vec![Pick::AsIs; cur.pieces.len()];
            if cur.pieces[1].get(pick).is_none() && pick != Pick::Omit {
                continue;
            }
            picks[1] = pick;
            t.play.picks = picks.clone();
            let mut n = t.play.night.clone();
            n.choose(&Choice::Render { picks: picks.clone(), quiet: None }).unwrap();
            let told =
                (cur.moment as usize..n.moments.len()).find(|i| matches!(n.moments[*i].what, Event::Told { .. }));
            let heard = voices::begin(&n, told.unwrap(), &mut vec![]).unwrap().seconds;
            assert!((t.play.takes(&cur, Some(&picks)) - heard).abs() < 0.01, "{pick:?}");
        }
        t.play.picks = vec![Pick::AsIs; cur.pieces.len()];
        t.play.cues.clear();
        t.key(Key::Down);
        t.key(Key::Enter);
        t.wait(0.2);
        let voice = |c: &Cue| if let Cue::Speak { samples, .. } = c { Some(samples.needle.clone()) } else { None };
        let needle = t.play.cues.iter().find_map(voice).expect("nobody speaks");
        assert!(!needle.held());
        t.key(Key::Char('n'));
        t.wait(0.1);
        assert!(needle.held(), "the voice goes on behind the notebook");
        let at = t.play.into;
        t.wait(3.0);
        assert_eq!(t.play.into, at);
        t.key(Key::Char('n'));
        t.wait(0.1);
        assert!(!needle.held());
    }

    #[test]
    fn your_own_words_are_heard_and_theirs_only_begin() {
        let words: Vec<f32> = (0..20).map(|i| i as f32 * 0.4).collect();
        let long = |parts: &[(f32, f32, Whose)]| kept(parts, &words).iter().map(|k| k.1 - k.0).sum::<f32>();
        assert!(long(&[(0.0, 8.0, Whose::Theirs)]) < 1.9);
        assert!(long(&[(0.0, 2.0, Whose::Yours)]) > 1.99);
        assert!(long(&[(0.0, 4.0, Whose::Theirs), (4.0, 6.0, Whose::Yours)]) > 3.0);
        assert!(long(&[(0.0, 4.0, Whose::Theirs), (4.0, 8.0, Whose::Breath)]) > 5.0);
        // Two pieces that are passed on as they are go under once and not twice.
        assert_eq!(kept(&[(0.0, 4.0, Whose::Theirs), (4.0, 8.0, Whose::Theirs)], &words).len(), 1);
    }
}
