//! A night being played: which moments have been shown, what is about to be said, and the keys.
//! How it looks is in `room.rs` and `text.rs`; what can be opened over it is in `sheets.rs`.

use crate::save::Look;
use crate::ui::*;
use crate::voices::{self, Cue, Saying};
use interp_gfx::*;
use interp_sim::*;
use interp_sound::Noises;
use std::cell::Cell;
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
    /// Seconds into showing the latest one.
    pub into: f32,
    /// Seconds this night has been in sight, and which night it is: no two have the same number, not even
    /// the same night taken up again. For the people in the room, who live between the moments too.
    pub(crate) time: f64,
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
    /// Seconds before a press counts again. It was meant for what was there before.
    pub(crate) calm: f32,
    /// Where the player is looking, -1 to 1 across and down. It follows the mouse while the two of them
    /// talk and holds still while there is something to read and choose.
    pub(crate) glance: (f32, f32),
    /// How small the lines had to be to fit: found once for each line, window and text size.
    pub(crate) fitted: Cell<([u32; 5], crate::room::Fit)>,
    /// The notebook as it was laid out last, and for what.
    pub(crate) notes: Option<([u32; 6], Rc<Vec<crate::sheets::Entry>>)>,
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
}

static NIGHTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Seconds that a page has to be there before a press can mean it.
const CALM: f32 = 0.5;
/// Seconds between two presses that belong together: whoever is still hammering is not reading.
const HASTE: f32 = 0.3;
/// Seconds that something they do has to be on the page before it can be passed over.
const NOTICED: f32 = 0.4;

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
            time: 0.0,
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
    #[cfg(test)]
    pub fn set_choice(&mut self, c: &Choice) {
        match c {
            Choice::Render { picks, quiet } => (self.picks, self.quiet) = (picks.clone(), *quiet),
            Choice::Answer(i) => self.reply = Some(*i),
        }
    }
    pub fn set_focus(&mut self, stop: usize) {
        self.focus = stop;
    }

    /// How long a moment stays before the next one, in seconds.
    pub fn length(&self, m: &Moment) -> f32 {
        if let Some(s) = &self.saying {
            return s.seconds + 0.12;
        }
        match &m.what {
            Event::Said { pieces, .. } => 0.35 + pieces.iter().map(|p| p.beats as f32 * 0.075 + 0.18).sum::<f32>(),
            Event::Told { pieces, .. } => 0.5 + pieces.iter().map(|p| p.beats as f32).sum::<f32>() * 0.03,
            Event::Voice { words, .. } => 0.5 + words.beats as f32 * 0.03,
            Event::Did { text, .. } => reading(text),
            Event::Tape(_) | Event::Silence { .. } => reading(""),
            Event::Shown { .. } => 1.4,
        }
    }

    /// When each word of a moment comes, counted from its beginning. The words of `pieces` only.
    pub fn arrivals(&self, m: &Moment, pieces: &[Live]) -> Vec<Vec<f32>> {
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
        let (mut t, each, gap) =
            if matches!(m.what, Event::Said { .. }) { (0.12, 0.075, 0.18) } else { (0.0, 0.022, 0.0) };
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

    fn advance(&mut self, ui: &mut Ui) {
        if self.sheet != Sheet::None || self.still {
            return;
        }
        self.time += ui.dt as f64;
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
        if self.seen >= len {
            // A press that was meant to hurry them along must not say a line nobody has read.
            if self.calm > 0.0 {
                self.calm -= ui.dt;
                ui.moving = true;
                if press && self.calm > 0.0 {
                    self.calm = self.calm.max(HASTE);
                    Self::swallow(ui);
                }
            }
            return;
        }
        if self.aloud && self.begun != Some(self.seen) {
            self.begun = Some(self.seen);
            self.saying = voices::begin(&self.night, self.seen, &mut self.cues);
        } else {
            self.into += ui.dt;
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
        }
        if !skip && (paper || self.into < self.length(&self.night.moments[self.seen])) {
            ui.moving = !paper || self.into < least;
            return;
        }
        // One press, one moment.
        if skip {
            self.hurry(self.seen + 1);
        }
        self.fresh_paper |= matches!(self.night.moments[self.seen].what, Event::Shown { .. });
        self.seen += 1;
        self.into = 0.0;
        self.saying = None;
        self.calm = CALM;
    }

    /// This press has done what it was for.
    fn swallow(ui: &mut Ui) {
        ui.input.clicked = false;
        ui.input.keys.retain(|k| !matches!(k, Key::Enter | Key::Space));
    }

    /// The rest goes by unheard, but the recorder is on or off as it should be.
    fn hurry(&mut self, to: usize) {
        if !self.aloud {
            return;
        }
        self.cues.push(Cue::Hush);
        for m in &self.night.moments[self.seen..to] {
            if let Event::Tape(on) = m.what {
                self.cues.push(Cue::Tape(on));
            }
        }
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

    /// Left and right go from piece to piece, up and down through what it could become.
    pub(crate) fn choose_with_keys(&mut self, ui: &Ui, cur: &Current) {
        let n = self.stops(cur);
        if ui.key(Key::Left) {
            self.focus = (self.focus + n - 1) % n;
        }
        if ui.key(Key::Right) {
            self.focus = (self.focus + 1) % n;
        }
        self.focus = self.focus.min(n - 1);
        let options = self.options(cur, self.focus);
        let at = options.iter().position(|o| o.chosen);
        let len = options.len();
        let next = if ui.key(Key::Down) {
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
        if self.sheet != Sheet::None {
            return self.open_sheet(ui);
        }
        self.advance(ui);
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

    pub fn open(&mut self, s: Sheet) {
        self.sheet = s;
        self.page = 0;
        self.cursor = Cursor::default();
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
    /// Whether the recorder is running, as far as the page has come.
    pub fn taping(&self) -> bool {
        let last = self.so_far().iter().rev().find_map(|m| match m.what {
            Event::Tape(on) => Some(on),
            _ => None,
        });
        last.unwrap_or(false)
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
        let (was, is) = self.beats(cur);
        let odd = self.odd(cur).is_some();
        let most = was.max(is).max(20) as f32;
        for (k, (who, n, c)) in
            [(subject(cur.by), was, language(cur.by)), ("You", is, language(cur.by.other()))].into_iter().enumerate()
        {
            let y = middle + (k as f32 * 20.0 - 10.0) * u;
            // Red when your version is so short or long that anyone would wonder.
            let s = ui.style(SERIF, 15.0, if k == 1 && odd { ink::RED } else { ink::QUIET });
            ui.text_beside(&[Span::new(who, s)], x, y);
            let seconds = format!("{} s", interp_sim::trace::seconds(n));
            let l = ui.lay(&[Span::new(&seconds, s)], 200.0 * u, 1.3);
            ui.c.text(&l, x + 66.0 * u - l.w, y - l.h * 0.5);
            let long = 130.0 * u * n as f32 / most;
            if n > 0 {
                let (x, y) = (x + 76.0 * u, y + u);
                ui.c.gouge((x, y), (x + long, y), 5.0 * u, (0.03, 0.12), c, 71 + k as u32);
            }
        }
        LENGTHS * u
    }
}

/// How wide the two strokes are with their numbers.
pub const LENGTHS: f32 = 206.0;

pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
