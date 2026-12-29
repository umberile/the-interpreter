//! A night being played: the talk so far, the line on the table, and what you
//! are about to say.

use crate::ui::*;
use crate::voices::{self, Cue, Saying, spoken};
use interp_gfx::*;
use interp_sim::mind::{too_long, too_short};
use interp_sim::trace::{Card, clock_text, seconds};
use interp_sim::*;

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

/// A click meant to hurry the talk along often lands just after it has ended. For
/// this many seconds after your choices appear, nothing can be said.
const READY: f32 = 0.5;

pub struct Play {
    pub night: Night,
    /// How many moments have been shown.
    seen: usize,
    /// Seconds into showing the latest one.
    into: f32,
    picks: Vec<Pick>,
    quiet: Option<u8>,
    reply: Option<u8>,
    /// The piece the arrow keys work on. One past the last is what you whisper.
    focus: usize,
    /// How long the choices have been on the table.
    rest: f32,
    /// Room kept free for what you could say, for each size it was asked for.
    rooms: Vec<((u32, u32), (f32, f32))>,
    /// How much of the window the choices took, for the tests.
    pub tall: f32,
    /// Which button of the menu Enter would press.
    at: usize,
    /// Why the night could not be saved.
    pub trouble: Option<String>,
    pub sheet: Sheet,
    scroll: f32,
    sheet_scroll: f32,
    /// How much of the papers is below the edge.
    sheet_below: f32,
    /// Empty room left on the page when everything fits.
    sheet_fits: f32,
    filter: usize,
    /// Papers put on the table since the folder was last opened.
    fresh_paper: bool,
    /// Whether anybody can be heard.
    pub aloud: bool,
    pub cues: Vec<Cue>,
    /// The voice of the moment being shown.
    saying: Option<Saying>,
    begun: Option<usize>,
}

pub fn language(who: Who) -> Color {
    match who {
        Who::Prisoner => ink::VELUAN,
        _ => ink::HASKAN,
    }
}

fn on_paper(who: Who) -> Color {
    match who {
        Who::Prisoner => Color::hex(0x8a4a04),
        _ => ink::TYPE,
    }
}

fn pronoun(who: Who) -> &'static str {
    if who == Who::Prisoner { "him" } else { "her" }
}
fn subject(who: Who) -> &'static str {
    if who == Who::Prisoner { "He" } else { "She" }
}

fn showing(s: Show) -> &'static str {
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

/// Split words so that names can be underlined: everyone hears those.
fn with_names<'a>(night: &Night, words: &'a str, style: Style) -> Vec<Span<'a>> {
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

fn joined(night: &Night, pieces: &[&Live], style: Style) -> (String, Style) {
    let _ = night;
    (pieces.iter().map(|p| p.words.as_str()).collect::<Vec<_>>().join(" "), style)
}

impl Play {
    pub fn new(night: Night) -> Play {
        let mut p = Play {
            seen: 0,
            into: 0.0,
            picks: vec![],
            quiet: None,
            reply: None,
            focus: 0,
            rest: 0.0,
            tall: 0.0,
            rooms: vec![],
            at: 0,
            trouble: None,
            sheet: Sheet::None,
            scroll: 0.0,
            sheet_scroll: 0.0,
            sheet_below: 0.0,
            sheet_fits: 0.0,
            filter: 0,
            fresh_paper: false,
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
        self.rest = 0.0;
        self.rooms.clear();
        self.quiet = None;
        self.reply = None;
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
        self.rest = 99.0;
    }
    pub fn set_picks(&mut self, p: &[Pick]) {
        self.picks = p.to_vec();
    }

    fn length(&self, m: &Moment) -> f32 {
        if let Some(s) = &self.saying {
            return s.seconds + 0.12;
        }
        match &m.what {
            Event::Said { pieces, .. } => 0.35 + pieces.iter().map(|p| p.beats as f32 * 0.075 + 0.18).sum::<f32>(),
            Event::Told { pieces, .. } => 0.5 + pieces.iter().map(|p| p.beats as f32).sum::<f32>() * 0.03,
            Event::Voice { words, .. } => 0.5 + words.beats as f32 * 0.03,
            Event::Did { .. } => 1.1,
            Event::Tape(_) => 1.0,
            Event::Shown { .. } => 1.4,
            Event::Silence { .. } => 1.5,
        }
    }

    pub fn choosing(&self) -> bool {
        self.seen >= self.night.moments.len() && self.night.current.is_some()
    }

    fn advance(&mut self, ui: &mut Ui, bar: f32) {
        if self.sheet != Sheet::None {
            return;
        }
        if self.seen < self.night.moments.len() {
            ui.moving = true;
            if self.aloud && self.begun != Some(self.seen) {
                self.begun = Some(self.seen);
                self.saying = voices::begin(&self.night, self.seen, &mut self.cues);
            } else {
                self.into += ui.dt;
            }
            // The buttons at the top work all the time.
            let click = ui.input.clicked && ui.input.mouse.1 >= bar;
            let skip = click || ui.key(Key::Enter) || ui.key(Key::Space);
            if skip || self.into >= self.length(&self.night.moments[self.seen]) {
                if matches!(self.night.moments[self.seen].what, Event::Shown { .. }) {
                    self.fresh_paper = true;
                }
                self.seen += 1;
                self.into = 0.0;
                self.saying = None;
                if skip {
                    self.hurry();
                    // A click hurries the talk along to your turn, nothing more.
                    self.seen = self.night.moments.len();
                    ui.input.clicked = false;
                    ui.input.keys.retain(|k| !matches!(k, Key::Enter | Key::Space));
                }
            }
        }
    }

    /// The rest goes by unheard, but the recorder is on or off as it should be.
    fn hurry(&mut self) {
        if !self.aloud {
            return;
        }
        self.cues.push(Cue::Hush);
        for m in &self.night.moments[self.seen..] {
            if let Event::Tape(on) = m.what {
                self.cues.push(Cue::Tape(on));
            }
        }
    }

    fn choice(&self) -> Option<Choice> {
        let c = self.night.current.as_ref()?;
        if c.replies.is_empty() {
            Some(Choice::Render { picks: self.picks.clone(), quiet: self.quiet })
        } else {
            self.reply.map(Choice::Answer)
        }
    }

    fn speak(&mut self) -> bool {
        let Some(c) = self.choice() else { return false };
        if self.night.choose(&c).is_err() {
            return false;
        }
        self.into = 0.0;
        self.scroll = 0.0;
        self.ready();
        true
    }

    // ---- one frame -----------------------------------------------------------

    pub fn frame(&mut self, ui: &mut Ui) -> Leave {
        let (w, h, u) = (ui.c.w, ui.c.h, ui.u);
        let mut leave = Leave::Stay;
        let open = self.sheet != Sheet::None;
        ui.blocked = open;
        let bar = 54.0 * u;
        self.advance(ui, bar);
        if self.choosing() && !open && self.rest < READY {
            self.rest += ui.dt;
            ui.moving = true;
        }

        let panel = if self.choosing() { self.panel(ui, &mut leave) } else { 120.0 * u };
        self.feed(ui, Rect::new(0.0, bar, w, h - bar - panel));
        if !self.choosing() {
            self.waiting(ui, Rect::new(0.0, h - panel, w, panel), &mut leave);
        }
        self.bar(ui, Rect::new(0.0, 0.0, w, bar));

        ui.blocked = false;
        if open {
            leave = self.sheet(ui);
        } else {
            if ui.key(Key::Char('n')) || ui.key(Key::Tab) {
                self.open(Sheet::Notebook);
            }
            if ui.key(Key::Char('f')) {
                self.open(Sheet::Folder);
            }
            if ui.key(Key::Escape) {
                self.open(Sheet::Menu);
            }
        }
        leave
    }

    pub fn open(&mut self, s: Sheet) {
        self.sheet = s;
        self.at = 0;
        self.sheet_scroll = 0.0;
        if s == Sheet::Folder {
            self.fresh_paper = false;
        }
    }

    fn bar(&mut self, ui: &mut Ui, r: Rect) {
        let u = ui.u;
        ui.c.fill(r, ink::PANEL);
        ui.c.fill(Rect::new(r.x, r.bottom() - u.max(1.0), r.w, u.max(1.0)), ink::RULE);
        let now = self.night.moments[..self.seen.min(self.night.moments.len())].last();
        let clock = now.map(|m| m.clock).unwrap_or(self.night.script().start_clock);
        let s = ui.style(TYPED, 22.0, ink::BONE);
        ui.text(&clock_text(clock), s, 28.0 * u, 13.0 * u, 200.0 * u);

        // The red light. Always in sight.
        let on = self.night.moments[..self.seen.min(self.night.moments.len())]
            .iter()
            .rev()
            .find_map(|m| match m.what {
                Event::Tape(on) => Some(on),
                _ => None,
            })
            .unwrap_or(false);
        let k = ui.warmth(id(&[1]), on);
        let (x, y) = (170.0 * u, r.h * 0.5);
        let dot = 13.0 * u;
        ui.c.glow(Rect::new(x - dot * 0.5, y - dot * 0.5, dot, dot), ink::RED.alpha(0.55 * k), dot * 0.5, dot * 0.9);
        ui.c.round(Rect::new(x - dot * 0.5, y - dot * 0.5, dot, dot), Color::hex(0x4a231c).mix(ink::RED, k), dot * 0.5);
        let s = ui.style(SERIF, 17.0, ink::FAINT.mix(ink::BONE, k));
        ui.text(
            if on { "The recorder is running" } else { "The recorder is off" },
            s,
            x + 16.0 * u,
            15.0 * u,
            400.0 * u,
        );

        let (bw, bh) = (150.0 * u, 36.0 * u);
        let y = (r.h - bh) * 0.5;
        let mut x = r.w - 24.0 * u - bw;
        if ui.button(id(&[2]), Rect::new(x, y, bw, bh), "Menu", "Esc", false) {
            self.open(Sheet::Menu);
        }
        x -= bw + 12.0 * u;
        if ui.button(id(&[3]), Rect::new(x, y, bw, bh), "Notebook", "N", false) {
            self.open(Sheet::Notebook);
        }
        if self.shown_items().next().is_some() {
            x -= bw + 12.0 * u;
            if ui.button(id(&[4]), Rect::new(x, y, bw, bh), "Papers", "F", self.fresh_paper) {
                self.open(Sheet::Folder);
            }
        }
    }

    fn shown_items(&self) -> impl Iterator<Item = usize> + '_ {
        self.night.moments[..self.seen.min(self.night.moments.len())].iter().filter_map(|m| match m.what {
            Event::Shown { item, .. } => Some(item),
            _ => None,
        })
    }

    /// The talk so far, newest at the bottom.
    fn feed(&mut self, ui: &mut Ui, r: Rect) {
        let u = ui.u;
        if ui.over(r) || ui.key(Key::PageUp) || ui.key(Key::PageDown) {
            self.scroll += ui.input.wheel * 90.0 * u;
            self.scroll += ui.key(Key::PageUp) as u8 as f32 * r.h * 0.8;
            self.scroll -= ui.key(Key::PageDown) as u8 as f32 * r.h * 0.8;
        }
        self.scroll = self.scroll.max(0.0);
        ui.c.push_clip(r);
        let column = (980.0 * u).min(r.w - 80.0 * u);
        let left = (r.w - column) * 0.5;
        let label = 128.0 * u;
        let (tx, tw) = (left + label, column - label);
        let mut y = r.bottom() - 26.0 * u + self.scroll;
        if self.night.turn == 0 && self.choosing() {
            // How to play, in the empty space before anything has been said.
            let tips = [
                "What they say comes to you in pieces. For each piece, choose what comes out: click, or use the arrow keys.",
                "The whole sentence is at the bottom, before you say it.",
                "Underlined names are heard by everyone, whatever you say. So is how long you talk.",
            ];
            // Where there is little room, one line that can be read beats three that cannot.
            let short = ["For each piece, choose what comes out: click, or use the arrow keys."];
            let ways = [(1.0, &tips[..]), (0.9, &tips[..]), (0.8, &tips[..]), (0.9, &short[..]), (0.7, &short[..])];
            for (n, (k, tips)) in ways.into_iter().enumerate() {
                let s = ui.style(SERIF, 19.0 * k, ink::DIM);
                let ls: Vec<Layout> = tips
                    .iter()
                    .map(|t| layout(ui.fonts, &[Span::new(t, s)], r.w - 80.0 * u, 1.4, Align::Center))
                    .collect();
                let gap = 12.0 * u * k;
                let all = ls.iter().map(|l| l.h + gap).sum::<f32>() - gap;
                if all > r.h - 14.0 * u && n < 4 {
                    continue;
                }
                let mut y = r.y + (r.h - all) * 0.5;
                for l in &ls {
                    ui.c.text(l, 40.0 * u, y);
                    y += l.h + gap;
                }
                break;
            }
        }
        // The line on the table is drawn below, not here.
        let end = if self.choosing() { self.seen - 1 } else { (self.seen + 1).min(self.night.moments.len()) };
        let mut reached_top = true;
        for i in (0..end).rev() {
            if y < r.y {
                reached_top = false;
                break;
            }
            let m = &self.night.moments[i];
            let part = if i == self.seen { (self.into / self.length(m)).min(1.0) } else { 1.0 };
            let voice = self.saying.as_ref().filter(|s| i == self.seen && !s.words.is_empty());
            let mut word = 0;
            let fade = if i == self.seen { (self.into * 4.0).min(1.0) } else { 1.0 };
            let old = ((end - 1 - i) as f32 / 9.0).min(0.38);
            ui.c.alpha = fade * (1.0 - old);
            match &m.what {
                Event::Said { by, to, pieces, .. } => {
                    let c = language(*by);
                    let s = ui.style(SERIF, 21.0, c);
                    let total: f32 = pieces.iter().map(|p| p.beats as f32 + 2.0).sum();
                    let mut spans = Vec::new();
                    let mut sum = 0.0;
                    let mut looks: Vec<String> = Vec::new();
                    for p in pieces {
                        // Pieces arrive one after another.
                        let mut a =
                            if i == self.seen { ((part * total * 1.15 - sum) / 3.0).clamp(0.0, 1.0) } else { 1.0 };
                        if let Some(v) = voice {
                            // With the voice, when there is one.
                            a = ((self.into - v.words[word.min(v.words.len() - 1)]) * 5.0 + 0.4).clamp(0.0, 1.0);
                            word += spoken(&p.words);
                        }
                        sum += p.beats as f32 + 2.0;
                        spans.extend(with_names(&self.night, &p.words, s.color(c.alpha(a))));
                        spans.push(Span::new(" ", s));
                        looks.extend(p.shows.iter().map(|x| format!("({}) ", showing(*x))));
                    }
                    let it = ui.style(ITALIC, 18.0, ink::DIM);
                    for l in &looks {
                        spans.push(Span::new(l, it));
                    }
                    let l = ui.lay(&spans, tw, 1.4);
                    let least = if *to == Who::Interpreter { 42.0 * u } else { 0.0 };
                    y -= l.h.max(least) + 16.0 * u;
                    ui.c.text(&l, tx, y);
                    let who = if *by == Who::Prisoner { "Prisoner" } else { "Inspector" };
                    let s = ui.style(MEDIUM, 15.0, c.alpha(0.85));
                    ui.text(who, s, left, y + 5.0 * u, label);
                    if *to == Who::Interpreter {
                        let s = ui.style(ITALIC, 14.0, ink::DIM);
                        ui.text("to you", s, left, y + 24.0 * u, label);
                    }
                }
                Event::Told { to, pieces, quiet, .. } => {
                    let c = language(*to);
                    let s = ui.style(SERIF, 21.0, c);
                    let all: Vec<&Live> = pieces.iter().collect();
                    let (words, s) = joined(&self.night, &all, s);
                    let it = ui.style(ITALIC, 19.0, ink::DIM);
                    let under;
                    let mut spans = if words.is_empty() {
                        vec![Span::new("You say nothing.", it)]
                    } else {
                        with_names(&self.night, &words, s)
                    };
                    if let Some(q) = quiet {
                        under = format!("  (Under your breath, to {}: {})", pronoun(to.other()), q.words);
                        spans.push(Span::new(&under, it));
                    }
                    let l = ui.lay(&spans, tw, 1.4);
                    y -= l.h + 16.0 * u;
                    ui.c.text(&l, tx, y);
                    let s = ui.style(MEDIUM, 15.0, ink::DIM);
                    ui.text("You", s, left, y + 5.0 * u, label);
                }
                Event::Voice { words, to, .. } => {
                    let s = ui.style(SERIF, 21.0, language(*to));
                    let l = ui.lay(&with_names(&self.night, &words.words, s), tw, 1.4);
                    y -= l.h + 16.0 * u;
                    ui.c.text(&l, tx, y);
                    let s = ui.style(MEDIUM, 15.0, ink::DIM);
                    ui.text("You", s, left, y + 5.0 * u, label);
                }
                Event::Did { text, .. } => {
                    let s = ui.style(ITALIC, 18.0, ink::DIM);
                    let l = ui.lay(&[Span::new(text, s)], tw, 1.36);
                    y -= l.h + 14.0 * u;
                    ui.c.text(&l, tx, y);
                }
                Event::Silence { who } => {
                    let s = ui.style(ITALIC, 18.0, ink::DIM);
                    let t = format!("{} says nothing.", subject(*who));
                    y -= 40.0 * u;
                    ui.text(&t, s, tx, y, tw);
                }
                Event::Tape(on) => {
                    let s = ui.style(ITALIC, 18.0, if *on { Color::hex(0xf0937f) } else { ink::DIM });
                    y -= 40.0 * u;
                    let t = if *on { "The recorder clicks on." } else { "The recorder clicks off." };
                    ui.text(t, s, tx, y, tw);
                }
                Event::Shown { item, .. } => {
                    let h = slip(ui, &self.night, *item, tx, None, tw.min(620.0 * u));
                    y -= h + 20.0 * u;
                    slip(ui, &self.night, *item, tx, Some(y), tw.min(620.0 * u));
                }
            }
        }
        ui.c.alpha = 1.0;
        if reached_top && y > r.y + 30.0 * u {
            self.scroll = (self.scroll - (y - r.y - 30.0 * u)).max(0.0);
        }
        ui.c.fade(Rect::new(0.0, r.y, r.w, 46.0 * u), ink::NIGHT, ink::NIGHT.alpha(0.0));
        ui.c.pop_clip();
    }

    fn waiting(&mut self, ui: &mut Ui, r: Rect, leave: &mut Leave) {
        let u = ui.u;
        if self.seen >= self.night.moments.len() && self.night.over() {
            let b = Rect::new((r.w - 260.0 * u) * 0.5, r.y + 24.0 * u, 260.0 * u, 50.0 * u);
            if ui.button(id(&[9]), b, "The night is over", "Enter", true) || ui.key(Key::Enter) || ui.key(Key::Space) {
                *leave = Leave::Ended;
            }
        } else {
            let s = ui.style(SERIF, 14.0, ink::FAINT);
            ui.text_center("click to hurry them along", s, r.x, r.bottom() - 34.0 * u, r.w);
        }
    }

    /// The line on the table. Returns how much height it takes.
    fn panel(&mut self, ui: &mut Ui, leave: &mut Leave) -> f32 {
        let full = ui.u;
        // Long lines get slightly smaller type rather than running off the screen.
        for k in [1.0, 0.94, 0.88, 0.82, 0.76] {
            ui.u = full * k;
            let h = self.panel_at(ui, None, leave);
            if h <= ui.c.h * 0.7 || k == 0.76 {
                self.tall = h;
                self.panel_at(ui, Some(ui.c.h - h), leave);
                ui.u = full;
                return h;
            }
        }
        unreachable!()
    }

    /// Measure when `top` is None, draw and react otherwise.
    fn panel_at(&mut self, ui: &mut Ui, top: Option<f32>, leave: &mut Leave) -> f32 {
        let cur = self.night.current.clone().unwrap();
        let u = ui.u;
        let w = ui.c.w;
        let draw = top.is_some();
        let y0 = top.unwrap_or(0.0);
        if draw {
            let r = Rect::new(0.0, y0, w, ui.c.h - y0);
            ui.c.fade(
                Rect::new(0.0, y0 - 30.0 * u, w, 30.0 * u),
                ink::NIGHT.alpha(0.0),
                Color::hex(0x0b0a08).alpha(0.7),
            );
            ui.c.fill(r, ink::PANEL);
            ui.c.fill(Rect::new(0.0, y0, w, (2.0 * u).max(1.0)), language(cur.by).alpha(0.7));
        }
        let wide = (1360.0 * u).min(w - 60.0 * u);
        let left = (w - wide) * 0.5;
        let mut y = y0 + 16.0 * u;

        // Who is talking, and how it looks.
        let mut head = String::from(match (cur.by, cur.to) {
            (Who::Prisoner, Who::Interpreter) => "The prisoner, to you, in Veluan",
            (Who::Prisoner, _) => "The prisoner, in Veluan",
            (_, Who::Interpreter) => "The inspector, to you",
            _ => "The inspector, in Haskan",
        });
        for s in cur.pieces.iter().filter_map(|p| p.text.as_ref()).flat_map(|t| &t.shows) {
            head += &format!(". {}", capital(showing(*s)));
        }
        if draw {
            let s = ui.style(MEDIUM, 15.0, language(cur.by).alpha(0.9));
            ui.text(&head, s, left, y, wide);
        }
        y += 28.0 * u;

        if !cur.replies.is_empty() {
            y = self.replies(ui, &cur, left, y, wide, draw, leave);
            return y - y0;
        }

        // One column for each piece.
        let n = cur.pieces.len().max(1) as f32;
        let gap = 22.0 * u;
        let col = ((wide - gap * (n - 1.0)) / n).min(560.0 * u);
        let start = left;
        let other = cur.by.other();
        let lit = language(other);
        let mut tall = 0.0f32;
        let heads: Vec<Layout> = cur
            .pieces
            .iter()
            .map(|p| match &p.text {
                Some(t) => {
                    let s = ui.style(SERIF, 22.0, language(cur.by));
                    ui.lay(&with_names(&self.night, &t.words, s), col - 20.0 * u, 1.34)
                }
                None => {
                    let s = ui.style(ITALIC, 20.0, ink::DIM);
                    ui.lay(&[Span::new("Something nobody said", s)], col - 20.0 * u, 1.34)
                }
            })
            .collect();
        let head_h = heads.iter().map(|l| l.h).fold(0.0, f32::max);
        for (i, p) in cur.pieces.iter().enumerate() {
            let x = start + i as f32 * (col + gap);
            let focused = i == self.focus;
            if draw {
                ui.c.text(&heads[i], x + 10.0 * u, y);
                let c = if focused { language(cur.by).alpha(0.8) } else { ink::RULE };
                ui.c.fill(Rect::new(x, y + head_h + 8.0 * u, col, (if focused { 2.0 * u } else { u }).max(1.0)), c);
            }
            let mut oy = y + head_h + 16.0 * u;
            for (k, pick) in p.picks().into_iter().enumerate() {
                let chosen = self.picks.get(i) == Some(&pick);
                let (tag, words) = match pick {
                    Pick::AsIs => ("", "As it is"),
                    Pick::Omit if p.text.is_none() => ("", "Add nothing"),
                    Pick::Omit => ("", "Leave it out"),
                    Pick::Soft => ("softer", p.soft.as_ref().unwrap().words.as_str()),
                    Pick::Sharp => ("sharper", p.sharp.as_ref().unwrap().words.as_str()),
                    Pick::Alt(a) => {
                        (if p.text.is_none() { "add" } else { "instead" }, p.alts[a as usize].words.as_str())
                    }
                };
                let c = if chosen { lit } else { ink::PLAIN };
                let s = ui.style(if tag.is_empty() { ITALIC } else { SERIF }, 18.0, c);
                let mut spans =
                    if tag.is_empty() { vec![Span::new(words, s)] } else { with_names(&self.night, words, s) };
                let t = ui.style(SERIF, 13.5, if chosen { lit.alpha(0.75) } else { ink::FAINT });
                let tagged = format!("   {tag}");
                if !tag.is_empty() {
                    spans.push(Span::new(&tagged, t));
                }
                let l = ui.lay(&spans, col - 24.0 * u, 1.3);
                let row = Rect::new(x, oy, col, l.h + 9.0 * u);
                if draw {
                    let hot = ui.over(row);
                    let warm = ui.warmth(id(&[20, cur.moment as u64, i as u64, k as u64]), hot);
                    if chosen {
                        ui.c.round(row, lit.alpha(0.055), 4.0 * u);
                        ui.c.round(Rect::new(row.x, row.y, 3.0 * u, row.h), lit, 1.5 * u);
                    } else if warm > 0.0 {
                        ui.c.round(row, ink::BONE.alpha(0.03 * warm), 4.0 * u);
                    }
                    ui.c.text(&l, x + 12.0 * u, oy + 4.5 * u);
                    if ui.clicked(row) {
                        self.focus = i;
                        self.picks[i] = pick;
                    }
                }
                oy += row.h + 2.0 * u;
            }
            tall = tall.max(oy);
        }
        y = tall + 12.0 * u;

        if !cur.quiet.is_empty() {
            let s = ui.style(ITALIC, 16.0, ink::DIM);
            let intro = format!("Under your breath, to {}:", pronoun(cur.by));
            let l = ui.lay(&[Span::new(&intro, s)], wide, 1.36);
            if draw {
                ui.c.text(&l, left, y + 5.0 * u);
                if self.focus == cur.pieces.len() {
                    let c = language(cur.by).alpha(0.8);
                    ui.c.fill(Rect::new(left, y + 32.0 * u, l.w, (2.0 * u).max(1.0)), c);
                }
            }
            let mut x = left + l.w + 16.0 * u;
            for k in 0..=cur.quiet.len() {
                let (q, words) =
                    if k == 0 { (None, "Nothing") } else { (Some(k as u8 - 1), cur.quiet[k - 1].words.as_str()) };
                let chosen = self.quiet == q;
                let s = ui.style(SERIF, 17.0, if chosen { language(cur.by) } else { ink::PLAIN });
                let l = ui.lay(&with_names(&self.night, words, s), wide, 1.36);
                if x + l.w + 20.0 * u > left + wide {
                    x = left;
                    y += 36.0 * u;
                }
                let r = Rect::new(x, y, l.w + 22.0 * u, 32.0 * u);
                if draw {
                    let hot = ui.over(r);
                    let warm = ui.warmth(id(&[30, cur.moment as u64, k as u64]), hot);
                    let c = if chosen { language(cur.by) } else { ink::RULE.mix(ink::DIM, warm) };
                    ui.c.outline(r, c, 5.0 * u, u.max(1.0));
                    ui.c.text(&l, x + 11.0 * u, y + 4.0 * u);
                    if ui.clicked(r) {
                        self.quiet = q;
                        self.focus = cur.pieces.len();
                    }
                }
                x += r.w + 10.0 * u;
            }
            y += 44.0 * u;
        }

        // What will come out of your mouth.
        let told: Vec<&Live> = cur.pieces.iter().zip(&self.picks).filter_map(|(p, k)| p.get(*k)).collect();
        let side = 300.0 * u;
        let say_w = wide - side - 40.0 * u;
        let s = ui.style(SERIF, 25.0, lit);
        let (words, s) = joined(&self.night, &told, s);
        let it = ui.style(ITALIC, 23.0, ink::DIM);
        let l = if words.is_empty() {
            ui.lay(&[Span::new("You say nothing at all.", it)], say_w, 1.36)
        } else {
            ui.lay(&with_names(&self.night, &words, s), say_w, 1.36)
        };
        let note = self.carries(&cur, &told);
        let nl = ui.lay(&[Span::new(&note, ui.style(ITALIC, 16.0, ink::DIM))], say_w, 1.36);
        let (room, nh) = self.room(ui, &cur, say_w);
        let block = (l.h.max(room) + nh + 38.0 * u).max(112.0 * u);
        if draw {
            ui.c.fill(Rect::new(left, y, wide, u.max(1.0)), ink::RULE);
            let s = ui.style(MEDIUM, 15.0, ink::DIM);
            ui.text(&format!("You tell {}", pronoun(other)), s, left, y + 10.0 * u, say_w);
            ui.c.text(&l, left, y + 34.0 * u);
            if !note.is_empty() {
                ui.c.text(&nl, left, y + 34.0 * u + l.h + 6.0 * u);
            }

            // Everyone can see how long it takes.
            let was: u32 = cur.pieces.iter().filter_map(|p| p.text.as_ref()).map(|t| t.beats).sum();
            let is: u32 = told.iter().map(|t| t.beats).sum();
            let x = left + wide - side;
            let most = was.max(is).max(12) as f32;
            for (k, (label, n, c)) in
                [(subject(cur.by), was, language(cur.by)), ("You", is, lit)].into_iter().enumerate()
            {
                let yy = y + (13.0 + k as f32 * 20.0) * u;
                // Red when your version is so short or long that anyone would wonder.
                let odd = k == 1 && (too_short(was, is) + too_long(was, is) > 0);
                let s = ui.style(SERIF, 13.5, if odd { Color::hex(0xf0937f) } else { ink::DIM });
                ui.text(label, s, x, yy - 3.0 * u, 60.0 * u);
                let room = side - 100.0 * u;
                ui.c.round(
                    Rect::new(x + 36.0 * u, yy + 5.0 * u, (room * n as f32 / most).max(2.0), 5.0 * u),
                    c.alpha(0.85),
                    2.5 * u,
                );
                ui.text_right(&format!("{} s", seconds(n)), s, x + side, yy - 3.0 * u);
            }
            let b = Rect::new(x, y + 60.0 * u, side, 46.0 * u);
            let label = if words.is_empty() { "Say nothing" } else { "Say it" };
            let able = self.rest >= READY;
            ui.c.alpha = 0.4 + 0.6 * (self.rest / READY).min(1.0);
            let hit = ui.button(id(&[40]), b, label, "Enter", true) || ui.key(Key::Enter) || ui.key(Key::Space);
            ui.c.alpha = 1.0;
            if hit && able {
                if self.speak() {
                    *leave = Leave::Spoke;
                }
                return y + block + 18.0 * u - y0;
            }
            self.keys(ui, &cur);
        }
        y + block + 18.0 * u - y0
    }

    /// Room for the longest thing you could say and the longest note under it, so that
    /// nothing on the page moves under the mouse while you choose.
    fn room(&mut self, ui: &Ui, cur: &Current, wide: f32) -> (f32, f32) {
        let key = (ui.u.to_bits(), wide.to_bits());
        if let Some((_, r)) = self.rooms.iter().find(|(k, _)| *k == key) {
            return *r;
        }
        let mut ways: Vec<Vec<Option<&Live>>> =
            cur.pieces.iter().map(|p| p.picks().into_iter().map(|k| p.get(k)).collect()).collect();
        while ways.iter().map(Vec::len).product::<usize>() > 1500 {
            // Too many to try: do without the shortest wording of the piece with most.
            let w = ways.iter_mut().max_by_key(|w| w.len()).unwrap();
            w.sort_by_key(|l| std::cmp::Reverse(l.map_or(usize::MAX, |l| l.words.len())));
            w.pop();
        }
        let (big, small) = (ui.style(SERIF, 25.0, ink::DIM), ui.style(ITALIC, 16.0, ink::DIM));
        let mut most = (0.0f32, 0.0f32);
        let mut notes: Vec<String> = Vec::new();
        for n in 0..ways.iter().map(Vec::len).product::<usize>() {
            let mut n = n;
            let mut told: Vec<&Live> = Vec::new();
            for w in &ways {
                told.extend(w[n % w.len()]);
                n /= w.len();
            }
            let (words, s) = joined(&self.night, &told, big);
            most.0 = most.0.max(ui.lay(&with_names(&self.night, &words, s), wide, 1.36).h);
            let note = self.carries(cur, &told);
            if !note.is_empty() && !notes.contains(&note) {
                most.1 = most.1.max(ui.lay(&[Span::new(&note, small)], wide, 1.36).h + 6.0 * ui.u);
                notes.push(note);
            }
        }
        self.rooms.push((key, most));
        most
    }

    /// Names cross the table whatever you do. Say which, when it matters.
    fn carries(&self, cur: &Current, told: &[&Live]) -> String {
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

    fn keys(&mut self, ui: &mut Ui, cur: &Current) {
        let n = cur.pieces.len();
        ui.step(&mut self.focus, n + !cur.quiet.is_empty() as usize, Key::Left, Key::Right);
        if self.focus >= n {
            // Under your breath: nothing, or one of these.
            let mut at = self.quiet.map_or(0, |q| q as usize + 1);
            ui.step(&mut at, cur.quiet.len() + 1, Key::Up, Key::Down);
            for i in 0..=cur.quiet.len().min(8) {
                if ui.key(Key::Char((b'1' + i as u8) as char)) {
                    at = i;
                }
            }
            self.quiet = at.checked_sub(1).map(|q| q as u8);
            return;
        }
        let picks = cur.pieces[self.focus].picks();
        let at = picks.iter().position(|p| *p == self.picks[self.focus]).unwrap_or(0);
        if ui.key(Key::Down) {
            self.picks[self.focus] = picks[(at + 1) % picks.len()];
        }
        if ui.key(Key::Up) {
            self.picks[self.focus] = picks[(at + picks.len() - 1) % picks.len()];
        }
        for (i, p) in picks.iter().enumerate().take(9) {
            if ui.key(Key::Char((b'1' + i as u8) as char)) {
                self.picks[self.focus] = *p;
            }
        }
    }

    /// Something said to you, that only you can answer.
    fn replies(
        &mut self,
        ui: &mut Ui,
        cur: &Current,
        left: f32,
        top: f32,
        wide: f32,
        draw: bool,
        leave: &mut Leave,
    ) -> f32 {
        let u = ui.u;
        let mut y = top;
        let s = ui.style(SERIF, 25.0, language(cur.by));
        let all: Vec<&Live> = cur.pieces.iter().filter_map(|p| p.text.as_ref()).collect();
        let (words, s) = joined(&self.night, &all, s);
        let l = ui.lay(&with_names(&self.night, &words, s), wide, 1.36);
        if draw {
            ui.c.text(&l, left, y);
        }
        y += l.h + 16.0 * u;

        // When a lie is caught, the game shows what caught it.
        if let Some(a) = self.night.accusations.iter().find(|a| a.moment == cur.moment) {
            let (a, b) = self.night.cards(a.by, &a.clash);
            y = evidence(ui, &a, &b, left, y, wide, draw) + 14.0 * u;
        }

        for (i, r) in cur.replies.iter().enumerate() {
            let chosen = self.reply == Some(i as u8);
            let c = if chosen { language(cur.by) } else { ink::PLAIN };
            let s = ui.style(SERIF, 20.0, c);
            let l = ui.lay(&with_names(&self.night, &r.words, s), wide - 340.0 * u, 1.34);
            let row = Rect::new(left, y, wide - 320.0 * u, l.h + 11.0 * u);
            if draw {
                let hot = ui.over(row);
                let warm = ui.warmth(id(&[50, cur.moment as u64, i as u64]), hot);
                if chosen {
                    ui.c.round(row, language(cur.by).alpha(0.055), 4.0 * u);
                    ui.c.round(Rect::new(row.x, row.y, 3.0 * u, row.h), language(cur.by), 1.5 * u);
                } else if warm > 0.0 {
                    ui.c.round(row, ink::BONE.alpha(0.03 * warm), 4.0 * u);
                }
                ui.c.text(&l, left + 14.0 * u, y + 5.5 * u);
                if ui.clicked(row) || ui.key(Key::Char((b'1' + i as u8) as char)) {
                    self.reply = Some(i as u8);
                }
            }
            y += row.h + 3.0 * u;
        }
        if draw {
            let n = cur.replies.len() as u8;
            if ui.key(Key::Down) {
                self.reply = Some(self.reply.map_or(0, |r| (r + 1) % n));
            }
            if ui.key(Key::Up) {
                self.reply = Some(self.reply.map_or(n - 1, |r| (r + n - 1) % n));
            }
            let b = Rect::new(left + wide - 300.0 * u, y - 50.0 * u, 300.0 * u, 46.0 * u);
            let ready = self.reply.is_some() && self.rest >= READY;
            ui.c.alpha = if ready { 1.0 } else { 0.4 };
            let hit = ui.button(id(&[41]), b, "Say it", "Enter", ready);
            ui.c.alpha = 1.0;
            if ready && (hit || ui.key(Key::Enter) || ui.key(Key::Space)) && self.speak() {
                *leave = Leave::Spoke;
            }
        }
        y + 22.0 * u
    }

    // ---- sheets over the game ------------------------------------------------

    fn sheet(&mut self, ui: &mut Ui) -> Leave {
        let (w, h, u) = (ui.c.w, ui.c.h, ui.u);
        ui.c.fill(Rect::new(0.0, 0.0, w, h), Color::hex(0x070605).alpha(0.72));
        let mut leave = Leave::Stay;
        let mut close = ui.key(Key::Escape);
        match self.sheet {
            Sheet::Notebook => {
                close |= ui.key(Key::Char('n')) || ui.key(Key::Tab);
                let r = Rect::new(
                    (w - (1320.0 * u).min(w - 60.0 * u)) * 0.5,
                    40.0 * u,
                    (1320.0 * u).min(w - 60.0 * u),
                    h - 80.0 * u,
                );
                close |= self.notebook(ui, r);
                close |= ui.input.clicked && !r.has(ui.input.mouse.0, ui.input.mouse.1);
            }
            Sheet::Folder => {
                close |= ui.key(Key::Char('f'));
                let rw = (760.0 * u).min(w - 200.0 * u);
                let r = Rect::new((w - rw - 166.0 * u) * 0.5, 40.0 * u, rw, h - 80.0 * u);
                self.papers(ui, r);
                let b = Rect::new(r.right() + 16.0 * u, r.y, 150.0 * u, 40.0 * u);
                close |= ui.button(id(&[63]), b, "Close", "F", false);
                close |= ui.input.clicked && !r.has(ui.input.mouse.0, ui.input.mouse.1);
            }
            Sheet::Menu => {
                let r = Rect::new((w - 420.0 * u) * 0.5, (h - 390.0 * u) * 0.5, 420.0 * u, 390.0 * u);
                ui.c.round(r, ink::PANEL, 8.0 * u);
                ui.c.outline(r, ink::RULE, 8.0 * u, u.max(1.0));
                let s = ui.style(SERIF, 26.0, ink::BONE);
                ui.text_center("The night waits", s, r.x, r.y + 24.0 * u, r.w);
                ui.step(&mut self.at, 4, Key::Up, Key::Down);
                let enter = ui.key(Key::Enter) || ui.key(Key::Space);
                let names =
                    [(60, "Go on", "Esc"), (61, "Leave for now", ""), (64, "Settings", ""), (62, "Quit the game", "")];
                for (k, (i, name, hint)) in names.into_iter().enumerate() {
                    let b = Rect::new(r.x + 50.0 * u, r.y + (82.0 + 60.0 * k as f32) * u, r.w - 100.0 * u, 48.0 * u);
                    let on = self.at == k;
                    let hint = if on && k > 0 { "Enter" } else { hint };
                    if ui.button(id(&[i]), b, name, hint, on) || (on && enter) {
                        match k {
                            0 => close = true,
                            1 => leave = Leave::Title,
                            2 => leave = Leave::Settings,
                            _ => leave = Leave::Quit,
                        }
                    }
                }
                let (note, c) = match &self.trouble {
                    None => ("The night is saved after everything you say.".to_string(), ink::DIM),
                    Some(why) => (format!("The night could not be saved. {why}"), Color::hex(0xf0937f)),
                };
                let s = ui.style(ITALIC, 15.0, c);
                ui.text_center(&note, s, r.x + 16.0 * u, r.bottom() - 54.0 * u, r.w - 32.0 * u);
            }
            Sheet::None => {}
        }
        if close {
            self.sheet = Sheet::None;
            // The second half of a double click must not say anything.
            self.rest = 0.0;
        }
        leave
    }

    fn papers(&mut self, ui: &mut Ui, r: Rect) {
        let u = ui.u;
        let items: Vec<usize> = {
            let mut v: Vec<usize> = self.shown_items().collect();
            v.dedup();
            v
        };
        self.sheet_scroll = (self.sheet_scroll + ui.roll(r.h)).clamp(0.0, self.sheet_below);
        ui.c.push_clip(r);
        let mut y = r.y - self.sheet_scroll;
        for i in items {
            y += slip(ui, &self.night, i, r.x, Some(y), r.w) + 24.0 * u;
        }
        ui.c.pop_clip();
        self.sheet_below = (y + self.sheet_scroll - r.y - r.h).max(0.0);
        self.sheet_scroll = self.sheet_scroll.min(self.sheet_below);
    }

    /// What was really said, and what you told each of them. Returns true to close.
    fn notebook(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let u = ui.u;
        ui.c.glow(r, Color::hex(0x000000).alpha(0.5), 6.0 * u, 18.0 * u);
        ui.c.round(r, ink::PAPER, 5.0 * u);
        let pad = 34.0 * u;
        let time = 74.0 * u;
        let inner = Rect::new(r.x + pad, r.y + 78.0 * u, r.w - 2.0 * pad, r.h - 96.0 * u);
        let col = (inner.w - time - 30.0 * u) * 0.5;
        let (xa, xb) = (inner.x + time, inner.x + time + col + 30.0 * u);

        let tabs = ["Everything", "What I told her", "What I told him"];
        let mut x = r.x + pad;
        for (i, t) in tabs.iter().enumerate() {
            let on = self.filter == i;
            let s = ui.style(HAND, 20.0, if on { ink::TYPE } else { ink::TYPE.alpha(0.5) });
            let l = ui.lay(&[Span::new(t, s)], 400.0 * u, 1.36);
            let b = Rect::new(x - 6.0 * u, r.y + 14.0 * u, l.w + 12.0 * u, 32.0 * u);
            ui.c.text(&l, x, r.y + 16.0 * u);
            if on {
                ui.c.stroke((x, b.bottom()), (x + l.w, b.bottom() - 1.0), 2.0 * u, ink::TYPE.alpha(0.7));
            }
            if ui.clicked(b) {
                self.filter = i;
                self.sheet_scroll = 0.0;
            }
            x += l.w + 34.0 * u;
        }
        if ui.key(Key::Left) || ui.key(Key::Right) {
            self.filter = (self.filter + if ui.key(Key::Right) { 1 } else { 2 }) % 3;
            self.sheet_scroll = 0.0;
        }
        let s = ui.style(TYPED, 15.0, ink::TYPE.alpha(0.65));
        ui.text("What was said", s, xa, r.y + 54.0 * u, col);
        ui.text("What you told them", s, xb, r.y + 54.0 * u, col);
        let close = Rect::new(r.right() - 64.0 * u, r.y + 12.0 * u, 48.0 * u, 34.0 * u);
        let s = ui.style(HAND, 18.0, ink::TYPE.alpha(if ui.over(close) { 1.0 } else { 0.6 }));
        ui.text("close", s, close.x, close.y, 60.0 * u);
        let closing = ui.clicked(close);

        self.sheet_scroll = (self.sheet_scroll - ui.roll(inner.h)).max(0.0);

        ui.c.push_clip(inner);
        // Short enough to fit: begin at the top of the page.
        let spare = if self.sheet_fits > 0.0 { self.sheet_fits } else { 0.0 };
        let mut y = inner.bottom() + self.sheet_scroll - spare;
        self.sheet_fits = 0.0;
        let mut ended = true;
        for m in (0..self.seen.min(self.night.moments.len())).rev() {
            if y < inner.y {
                ended = false;
                break;
            }
            let moment = &self.night.moments[m];
            let (of, to) = match &moment.what {
                Event::Told { of, to, .. } | Event::Voice { of, to, .. } => (*of, *to),
                _ => continue,
            };
            if (self.filter == 1 && to != Who::Inspector) || (self.filter == 2 && to != Who::Prisoner) {
                continue;
            }
            let said = &self.night.moments[of as usize];
            let Event::Said { by, to: said_to, pieces, .. } = &said.what else {
                continue;
            };
            // Lay out piece by piece so that each lie sits beside the truth.
            let mut rows: Vec<(Layout, Layout, bool)> = Vec::new();
            match &moment.what {
                Event::Told { picks, pieces: told, quiet, .. } => {
                    let mut told = told.iter();
                    let mut orig = pieces.iter();
                    // Openings have no original, so walk the choices and pull from both sides.
                    let openings = self.openings(of);
                    for (k, p) in picks.iter().enumerate() {
                        let o = if openings.get(k) == Some(&true) { None } else { orig.next() };
                        let t = if *p == Pick::Omit { None } else { told.next() };
                        if o.is_none() && t.is_none() {
                            continue;
                        }
                        let same = matches!(p, Pick::AsIs);
                        let so = ui.style(SERIF, 17.5, on_paper(*by));
                        let left = match o {
                            Some(o) => ui.lay(&with_names(&self.night, &o.words, so), col, 1.32),
                            None => ui.lay(
                                &[Span::new("(nothing)", ui.style(ITALIC, 16.0, ink::TYPE.alpha(0.5)))],
                                col,
                                1.32,
                            ),
                        };
                        let right = match t {
                            Some(t) => {
                                let c = on_paper(to).alpha(if same { 0.78 } else { 1.0 });
                                let s = ui.style(if same { SERIF } else { MEDIUM }, 17.5, c);
                                ui.lay(&with_names(&self.night, &t.words, s), col, 1.32)
                            }
                            None => ui.lay(
                                &[Span::new("left out", ui.style(ITALIC, 16.0, Color::hex(0xa0301c)))],
                                col,
                                1.32,
                            ),
                        };
                        rows.push((left, right, !same));
                    }
                    if let Some(q) = quiet {
                        let t = format!("Under my breath: {}", q.words);
                        let e = ui.lay(&[], col, 1.32);
                        let s = ui.style(ITALIC, 16.0, on_paper(*by));
                        rows.push((e, ui.lay(&[Span::new(&t, s)], col, 1.32), true));
                    }
                }
                Event::Voice { words, .. } => {
                    let all: Vec<&str> = pieces.iter().map(|p| p.words.as_str()).collect();
                    let all = all.join(" ");
                    let s = ui.style(SERIF, 17.5, on_paper(*by));
                    let a = ui.lay(&with_names(&self.night, &all, s), col, 1.32);
                    let s = ui.style(MEDIUM, 17.5, on_paper(to));
                    let b = ui.lay(&with_names(&self.night, &words.words, s), col, 1.32);
                    rows.push((a, b, false));
                }
                _ => {}
            }
            let h: f32 = rows.iter().map(|(a, b, _)| a.h.max(b.h) + 3.0 * u).sum::<f32>() + 18.0 * u;
            y -= h;
            ui.c.fill(Rect::new(inner.x, y, inner.w, u.max(1.0)), ink::TYPE.alpha(0.14));
            let s = ui.style(TYPED, 14.0, ink::TYPE.alpha(0.6));
            ui.text(&clock_text(said.clock), s, inner.x, y + 10.0 * u, time);
            let who = match (by, said_to) {
                (Who::Prisoner, Who::Interpreter) => "he, to me",
                (Who::Prisoner, _) => "he",
                (_, Who::Interpreter) => "she, to me",
                _ => "she",
            };
            let s = ui.style(HAND, 14.0, ink::TYPE.alpha(0.6));
            ui.text(who, s, inner.x, y + 25.0 * u, time);
            if moment.taped {
                let d = 8.0 * u;
                ui.c.round(Rect::new(inner.x + 46.0 * u, y + 13.0 * u, d, d), ink::RED, d * 0.5);
            }
            let mut yy = y + 8.0 * u;
            for (a, b, changed) in &rows {
                ui.c.text(a, xa, yy);
                if *changed {
                    let hh = a.h.max(b.h);
                    ui.c.round(
                        Rect::new(xb - 9.0 * u, yy + 4.0 * u, 2.5 * u, hh - 8.0 * u),
                        Color::hex(0xa0301c).alpha(0.7),
                        u,
                    );
                }
                ui.c.text(b, xb, yy);
                yy += a.h.max(b.h) + 3.0 * u;
            }
        }
        ui.c.pop_clip();
        if ended {
            let over = y + spare - inner.y;
            if over > 0.0 {
                self.sheet_fits = (over - self.sheet_scroll).max(0.0);
                self.sheet_scroll = (self.sheet_scroll - over).max(0.0);
                ui.moving |= (self.sheet_fits - spare).abs() > 0.5;
            }
        }
        closing
    }

    /// Which pieces of an earlier line were openings.
    fn openings(&self, of: u32) -> Vec<bool> {
        match &self.night.moments[of as usize].what {
            Event::Said { line, .. } => {
                self.night.script().lines[*line].pieces.iter().map(|p| p.text.is_none()).collect()
            }
            _ => vec![],
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A paper on the table. Measures when `y` is None.
fn slip(ui: &mut Ui, night: &Night, item: usize, x: f32, y: Option<f32>, w: f32) -> f32 {
    let u = ui.u;
    let i = &night.script().items[item];
    let pad = 22.0 * u;
    let mut out: Vec<(Layout, f32)> = Vec::new();
    let mut h = 18.0 * u;
    let title = ui.lay(&[Span::new(&i.title, ui.style(TYPED, 19.0, ink::TYPE))], w - 2.0 * pad, 1.3);
    let th = title.h;
    out.push((title, h));
    h += th + 2.0 * u;
    if !i.from.is_empty() {
        let l = ui.lay(&[Span::new(&i.from, ui.style(TYPED, 14.0, ink::TYPE.alpha(0.6)))], w - 2.0 * pad, 1.3);
        let lh = l.h;
        out.push((l, h));
        h += lh;
    }
    h += 10.0 * u;
    for e in &i.excerpts {
        let f = if i.how == How::Picture { ITALIC } else { TYPED };
        let l = ui.lay(&[Span::new(&e.words, ui.style(f, 17.0, ink::TYPE))], w - 2.0 * pad, 1.36);
        let lh = l.h;
        out.push((l, h));
        h += lh + 7.0 * u;
    }
    h += 12.0 * u;
    if let Some(y) = y {
        let r = Rect::new(x, y, w, h);
        ui.c.glow(r, Color::hex(0x000000).alpha(0.45), 2.0 * u, 10.0 * u);
        ui.c.round(r, ink::PAPER, 2.0 * u);
        for (l, dy) in &out {
            ui.c.text(l, x + pad, y + dy);
        }
    }
    h
}

/// Two slips of paper that cannot both be true. Returns the new y.
fn evidence(ui: &mut Ui, a: &[Card], b: &[Card], x: f32, y: f32, w: f32, draw: bool) -> f32 {
    let u = ui.u;
    let gap = 56.0 * u;
    let cw = (w - gap) * 0.5;
    let lay = |ui: &Ui, cards: &[Card]| -> (Vec<(Layout, Layout)>, f32) {
        let mut h = 14.0 * u;
        let mut v = Vec::new();
        for c in cards {
            let how = match c.clock {
                Some(t) => format!("{}, {}", c.how, clock_text(t)),
                None => c.how.clone(),
            };
            let how = if c.taped { format!("{how}, on tape") } else { how };
            let l = ui.lay(&[Span::new(&how, ui.style(TYPED, 14.5, ink::TYPE.alpha(0.7)))], cw - 36.0 * u, 1.3);
            let m = ui.lay(&[Span::new(&c.words, ui.style(MEDIUM, 19.0, ink::TYPE))], cw - 36.0 * u, 1.3);
            h += l.h + m.h + 10.0 * u;
            v.push((l, m));
        }
        (v, h + 4.0 * u)
    };
    let (la, ha) = lay(ui, a);
    let (lb, hb) = lay(ui, b);
    let h = ha.max(hb);
    let y0 = y + 26.0 * u;
    if draw {
        let s = ui.style(ITALIC, 16.0, Color::hex(0xf0937f));
        ui.text("What did not fit", s, x, y, w);
        for (list, x) in [(la, x), (lb, x + cw + gap)] {
            let r = Rect::new(x, y0, cw, h);
            ui.c.round(r, ink::PAPER, 2.0 * u);
            let mut yy = y0 + 12.0 * u;
            for (l, m) in &list {
                ui.c.text(l, x + 18.0 * u, yy);
                ui.c.text(m, x + 18.0 * u, yy + l.h);
                yy += l.h + m.h + 10.0 * u;
            }
        }
        // They do not meet.
        let (cx, cy, d) = (x + cw + gap * 0.5, y0 + h * 0.5, 11.0 * u);
        for s in [-1.0, 1.0] {
            ui.c.stroke((cx - d, cy - d * s), (cx + d, cy + d * s), 3.0 * u, ink::RED);
        }
    }
    y0 + h
}
