//! The night as it looks in the room: the print fills the window and the page is set over the ink at
//! its foot. While somebody speaks, their words stand below the hands on their side of it. When it is
//! your turn the ink comes up as far as it must, and never as far as the faces.

use crate::play::*;
use crate::save::Look;
use crate::ui::*;
use interp_gfx::*;
use interp_sim::*;

/// Stands after the pieces of a line where something of your own can go.
const OF_YOUR_OWN: &str = "add something";

/// Where the print of the room goes, and what in it must stay in sight. All of it follows from the size
/// of the window and of the text, so nothing in the picture moves while a night is played.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    /// Part of the window's height that is dark below the table. This is what `Stage::lower` wants.
    pub lower: f32,
    /// Where the style study's still picture has to lie to show the same.
    pub picture: Rect,
    /// Nothing may cover the picture above this line while you are choosing: the faces end here.
    pub faces: f32,
    /// Nothing may cover it above this line while anybody speaks or reacts: the hands end here.
    pub hands: f32,
    /// The page ends here. In a tall window that is well above the edge, so that it stays together.
    pub foot: f32,
}

impl View {
    // The stage's own measures, in centimetres at the distance of the two people: the top of the clock,
    // the near edge of the table, and how much has to be in sight across. See `interp_stage::window`.
    const TOP: f32 = 53.0;
    const FRONT: f32 = -5.0;
    const WIDE: f32 = 114.0;
    /// How much of the room the still picture shows from top to bottom.
    const STILL: f32 = 72.5;
    /// How far down the faces and the hands reach.
    pub const FACES: f32 = 17.8;
    pub const HANDS: f32 = -5.4;

    /// `text` is the player's text size, 1 being the usual. Whoever needs large letters gets more ink
    /// to put them on: the picture is printed smaller, always the same for the same settings.
    pub fn of(w: f32, h: f32, text: f32) -> View {
        let lower = (0.35 + 0.29 * (text - 1.0)).clamp(0.24, 0.55);
        let mut high = (View::TOP - View::FRONT) / (1.0 - lower);
        let more = (View::WIDE * h / w - high).max(0.0);
        high += more;
        let (top, scale) = (View::TOP + more * 0.3, h / high);
        let at = |cm: f32| (top - cm) * scale;
        let tall = View::STILL * scale;
        let wide = tall * 16.0 / 9.0;
        let hands = at(View::HANDS);
        // As much ink as a long line needs, and the rest below it.
        let fit = units(w, h, 100).0;
        let need = (250.0 + 190.0 * text) * fit;
        View {
            lower,
            picture: Rect::new((w - wide) * 0.5, at(View::TOP), wide, tall),
            faces: at(View::FACES),
            hands,
            foot: h - (h - hands - need).max(0.0),
        }
    }
}

/// What the stage has to know to print the room behind the page.
pub struct Scene<'a> {
    pub view: View,
    pub night: &'a Night,
    /// Which night this is.
    pub number: u64,
    /// How many moments are over; the next one is going on now.
    pub seen: usize,
    /// Seconds since it began, or since it is your turn, and how it sounds, if somebody can be heard.
    pub into: f32,
    pub saying: Option<&'a crate::voices::Saying>,
    /// Where the player is looking, -1 to 1 across and down.
    pub glance: (f32, f32),
    /// How far the picture is inked over, 0 to 1: a menu is open.
    pub veil: f32,
}

/// A caption: words, whose side they are on, and the mark beside them.
struct Caption {
    words: Layout,
    /// How many of the words only say whose they are.
    lead: usize,
    side: f32,
    mark: Option<Color>,
    size: f32,
    /// When each word comes, if they are still coming.
    times: Option<Vec<f32>>,
    /// How strongly it is printed, 0 to 1.
    strong: f32,
}

/// What is over is still there, but it does not ask to be read again: this is the time to look up.
const OVER: f32 = 0.6;

/// The ink at the foot of the picture, where captions stand.
pub fn foot_of_ink(ui: &mut Ui) {
    let v = View::of(ui.c.w, ui.c.h, ui.text);
    ui.shore(v.hands + 5.0 * ui.fit, v.hands);
}

/// Room kept free beside a caption for its mark, and at the edges of the window.
const MARK: f32 = 72.0;
const EDGE: f32 = 26.0;
const CAPTION: f32 = 30.0;
const LEADING: f32 = 1.24;
/// What was said on the two papers when a lie is caught: larger than anything else in the night.
const EVIDENCE: f32 = 1.7;
/// Room for the number or the mark in front of a choice, between two rows, and between two columns.
const LEAD: f32 = 36.0;
const ROW: f32 = 8.0;
const GAP: f32 = 40.0;
/// Room above the first line on the ink, and between what was said, the choices and what you say.
const PAD: f32 = 12.0;
const BETWEEN: f32 = 9.0;
/// How high above the edge the page ends, and where the middle of the row at its foot is: the clock, the button and
/// what can be opened. There is air between the two, so that nobody presses the button instead of reading.
const FOOT: f32 = 60.0;
const FEET: f32 = 26.0;
/// Room around what is said under the breath, for the frame that says it can be pressed.
const UNDER: f32 = 14.0;
/// Seconds after which your own words step back, however long you talk.
const HUSHED: f32 = 1.1;

/// How the page for a turn was made to fit.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Fit {
    /// All letters are this large, compared with what the player asked for.
    all: f32,
    /// The two sentences are this large on top of that.
    large: f32,
    /// Lines may be this much longer than one likes to read them.
    wide: f32,
    /// Only the rows of the line around the piece in question are shown, not all of it.
    around: bool,
}

/// How much wider than one likes it, and the room at the sides of a wide window.
const WIDER: [f32; 4] = [1.0, 1.15, 1.3, 1.45];

/// One of the choices, laid out.
struct Choice {
    opt: Opt,
    words: Layout,
    /// Where its row begins, from the corner of all of them, and how much of the page belongs to it.
    at: (f32, f32),
    w: f32,
    h: f32,
}

/// What the lower part holds when it is your turn, measured but not yet drawn.
struct Turn {
    wide: f32,
    cards: f32,
    stir: Option<Layout>,
    line: Caption,
    /// Which rows of the line are shown, and how many it has.
    rows: (usize, usize, usize),
    options: Vec<Choice>,
    options_w: f32,
    options_h: f32,
    said: Option<Caption>,
    said_h: f32,
    under: Option<Layout>,
    under_h: f32,
    note: Layout,
    note_h: f32,
    h: f32,
}

impl Play {
    pub(crate) fn room(&mut self, ui: &mut Ui, leave: &mut Leave) {
        let v = View::of(ui.c.w, ui.c.h, ui.text);
        if self.choosing() {
            self.your_turn(ui, &v, leave);
        } else {
            self.listening(ui, &v, leave);
        }
    }

    pub fn scene(&self, w: f32, h: f32, text: f32) -> Scene<'_> {
        Scene {
            view: View::of(w, h, text),
            night: &self.night,
            number: self.number,
            seen: self.seen,
            into: self.into,
            saying: self.saying.as_ref(),
            glance: self.glance,
            veil: if self.sheet == Sheet::Menu { 0.45 } else { 0.0 },
        }
    }

    // ---- captions --------------------------------------------------------------

    /// How wide a caption may be. Smaller letters may run a little further across a wide window.
    fn caption_width(ui: &Ui, all: f32, wide: f32) -> f32 {
        (ui.c.w - 2.0 * EDGE * ui.fit - MARK * ui.u).min(1240.0 * wide * ui.u / all.sqrt())
    }

    /// The words before the first word that say whose it is.
    fn lead<'a>(ui: &Ui, words: &'a str, size: f32) -> [Span<'a>; 2] {
        let s = ui.style(ITALIC, size * 0.6, ink::PLAIN);
        [Span::new(words, s), Span::new("   ", s)]
    }

    /// What stands before the first words of a line. Which language it is, is said once for each of them;
    /// after that the colour says it.
    fn before(&self, moment: usize, (by, to): (Who, Who)) -> Option<String> {
        let spoke = |m: &Moment| matches!(m.what, Event::Said { by: b, .. } if b == by);
        let language = if by == Who::Prisoner { "Veluan" } else { "Haskan" };
        match (to == Who::Interpreter, self.night.moments[..moment].iter().any(spoke)) {
            (true, _) => Some(to_you(by).into()),
            (_, false) => Some(format!("{}, in {language}", subject(by))),
            _ => None,
        }
    }

    /// A line as it was said, in pieces. `tagged` numbers them from 1 so that they can be found again.
    #[allow(clippy::too_many_arguments)]
    fn line(
        &self,
        ui: &Ui,
        moment: usize,
        (by, to): (Who, Who),
        pieces: &[Option<&Live>],
        size: f32,
        w: f32,
        tagged: bool,
    ) -> Caption {
        let s = ui.style(FELL, size, language(by));
        let soft = ui.style(FELL_ITALIC, size * 0.8, ink::PLAIN);
        let mut spans: Vec<Span> = vec![];
        let mut lead = 0;
        let before = self.before(moment, (by, to));
        if let Some(b) = &before {
            spans.extend(Self::lead(ui, b, size));
            lead = b.split(' ').count();
        }
        let looks: Vec<String> =
            pieces.iter().flatten().flat_map(|p| p.shows.iter()).map(|x| format!("({})", showing(*x))).collect();
        for (i, p) in pieces.iter().enumerate() {
            if i > 0 {
                spans.push(Span::new("   ", s));
            }
            let mut v = match p {
                Some(p) => with_names(&self.night, &p.words, s),
                None => {
                    // Nobody has said it. It is easily missed, so it says what it is for.
                    let added = tagged && self.picks().get(i).is_some_and(|k| *k != Pick::Omit);
                    let c = if added { language(by.other()) } else { ink::PLAIN };
                    let small = ui.style(FELL_ITALIC, size * 0.8, c);
                    vec![Span::new("+", s.color(c)), Span::new(" ", small), Span::new(OF_YOUR_OWN, small)]
                }
            };
            for s in &mut v {
                s.tag = if tagged { i as u32 + 1 } else { 0 };
            }
            spans.extend(v);
        }
        for l in &looks {
            spans.push(Span::new("  ", soft));
            spans.push(Span::new(l, soft));
        }
        let words = ui.lay_even(&spans, w, LEADING);
        Caption { words, lead, side: side(by), mark: Some(language(by)), size, times: None, strong: 1.0 }
    }

    /// The caption for a moment. One that is too long for the space is shown a few pieces at a time.
    fn caption(&self, ui: &Ui, i: usize, w: f32, room: f32, large: f32) -> Option<Caption> {
        let m = &self.night.moments[i];
        let now = i == self.seen;
        let plain = |ui: &Ui, t: &str, c: Color, side: f32| {
            let s = ui.style(FELL_ITALIC, 26.0, c);
            let words = ui.lay_even(&[Span::new(t, s)], w, LEADING);
            Caption { words, lead: 0, side, mark: None, size: 0.0, times: None, strong: self.noted(i) }
        };
        let mut c = match &m.what {
            Event::Said { by, to, pieces, .. } => {
                let times = self.arrivals(pieces);
                let all: Vec<Option<&Live>> = pieces.iter().map(Some).collect();
                let (mut size, mut pages) = (large, vec![]);
                for k in [1.0, 0.93, 0.87, 0.81, 0.75, 0.68, 0.6, 0.52] {
                    size = large * k;
                    let tall = |a: usize, b: usize| self.line(ui, i, (*by, *to), &all[a..b], size, w, false).words.h;
                    pages = vec![(0, 0)];
                    let mut fits = true;
                    for i in 0..all.len() {
                        let page = pages.last_mut().unwrap();
                        if page.1 > page.0 && tall(page.0, i + 1) > room {
                            pages.push((i, i + 1));
                        } else {
                            page.1 = i + 1;
                        }
                        fits &= tall(i, i + 1) <= room;
                    }
                    if fits {
                        break;
                    }
                }
                let page = if now {
                    // The one that is being said.
                    let begun = |p: &&(usize, usize)| times[p.0].first().is_none_or(|t| *t <= self.into);
                    *pages.iter().rev().find(begun).unwrap_or(&pages[0])
                } else if pages.len() == 1 {
                    pages[0]
                } else {
                    return None;
                };
                let line = self.line(ui, i, (*by, *to), &all[page.0..page.1], size, w, false);
                Caption { times: now.then(|| times[page.0..page.1].concat()), ..line }
            }
            Event::Told { to, pieces, quiet, .. } => {
                let all: Vec<&Live> = pieces.iter().collect();
                let text = joined(&all);
                if text.is_empty() && quiet.is_none() {
                    return Some(Caption { strong: 1.0, ..plain(ui, "You say nothing.", ink::PLAIN, side(*to)) });
                }
                let own = quiet.as_ref().map(|q| (to.other(), q.words.as_str()));
                self.yours(ui, *to, &text, own, w, room)
            }
            Event::Voice { to, words, .. } => self.yours(ui, *to, &words.words, None, w, room),
            Event::Did { who, text, .. } => plain(ui, text, ink::PLAIN, side(*who)),
            Event::Silence { who } => plain(ui, &silence(*who), ink::PLAIN, side(*who)),
            Event::Tape(on) => plain(ui, click(*on), ink::RED, 0.0),
            Event::Shown { .. } => return None,
        };
        if matches!(m.what, Event::Told { .. } | Event::Voice { .. }) {
            // You know what you said. As soon as it is said, it steps back.
            let since =
                if now { self.into - self.saying.as_ref().map_or(HUSHED, |s| s.seconds.min(HUSHED)) } else { 9.0 };
            c.strong = 1.0 - (1.0 - OVER) * (since * 2.5).clamp(0.0, 1.0);
        }
        Some(c)
    }

    /// Your own words: slanted, in the language of whoever they are for. They are there at once: you know
    /// what you said, and this is the time to look up.
    fn yours(&self, ui: &Ui, to: Who, text: &str, own: Option<(Who, &str)>, w: f32, room: f32) -> Caption {
        let mut out = None;
        for k in [1.0, 0.93, 0.87, 0.81, 0.75, 0.68, 0.6, 0.52] {
            let size = CAPTION * k;
            let mut spans: Vec<Span> = vec![];
            if !text.is_empty() {
                spans.extend(Self::lead(ui, you_tell(to), size));
                spans.extend(with_names(&self.night, text, ui.style(FELL_ITALIC, size, language(to))));
            }
            let breath;
            if let Some((who, q)) = own {
                breath = format!("{}under your breath, to {}", if text.is_empty() { "" } else { "   " }, pronoun(who));
                spans.extend(Self::lead(ui, &breath, size));
                spans.extend(with_names(&self.night, q, ui.style(FELL_ITALIC, size * 0.86, language(who))));
            }
            let words = ui.lay_even(&spans, w, LEADING);
            let fits = words.h <= room;
            let lead = if text.is_empty() { 0 } else { you_tell(to).split(' ').count() };
            let side = if text.is_empty() { side(to.other()) } else { side(to) };
            let mark = if text.is_empty() { None } else { Some(language(to)) };
            out = Some(Caption { words, lead, side, mark, size, times: None, strong: 1.0 });
            if fits {
                break;
            }
        }
        out.unwrap()
    }

    /// Where a caption begins: near the middle, as in a book of plates, but always on its own side of it.
    fn left_of(ui: &Ui, c: &Caption) -> f32 {
        let u = ui.u;
        let mark = |on: bool| EDGE * ui.fit + if on && c.mark.is_some() { MARK * u } else { 0.0 };
        let x = (ui.c.w - c.words.w) * 0.5 + c.side * 70.0 * u;
        x.min(ui.c.w - mark(c.side > 0.0) - c.words.w).max(mark(c.side < 0.0))
    }

    /// Print a caption. Its words appear when they are spoken.
    fn print(&self, ui: &mut Ui, c: &Caption, y: f32) -> f32 {
        let x = Self::left_of(ui, c);
        let into = self.into;
        ui.c.text_as(&c.words, x, y, |g| match (&c.times, (g.word as usize).checked_sub(c.lead)) {
            (Some(t), Some(word)) if !t.is_empty() => {
                g.color.alpha(((into - t[word.min(t.len() - 1)]) * 14.0).clamp(0.0, 1.0))
            }
            _ => g.color.alpha(c.strong),
        });
        if let (Some(color), Some(r)) = (c.mark, c.words.rows.first()) {
            let end = if c.side < 0.0 { x + r.x } else { x + r.x + r.w };
            ui.pointer(end, y + r.base - c.size * ui.u * 0.24, c.side, c.size * ui.u, color.alpha(c.strong));
        }
        x
    }

    /// How they took what you said last: small, above the line that came after it. On one row if there
    /// is a way, and then the latest of it matters most. The notebook keeps all of it.
    fn stirred(&self, ui: &Ui, said: usize, w: f32) -> Option<Layout> {
        let s = ui.style(FELL_ITALIC, 20.0, ink::QUIET);
        let all: Vec<(String, Style)> = self
            .stir(said)
            .iter()
            .map(|m| match &m.what {
                Event::Did { text, .. } => (text.clone(), s),
                Event::Silence { who } => (silence(*who), s),
                Event::Tape(on) => (click(*on).to_string(), s),
                _ => (String::new(), s),
            })
            .collect();
        (0..all.len()).find_map(|from| {
            let mut spans = vec![];
            for (i, (t, s)) in all[from..].iter().enumerate() {
                spans.extend((i > 0).then_some(Span::new("   ", *s)));
                spans.push(Span::new(t, *s));
            }
            let l = ui.lay_even(&spans, w, LEADING);
            (l.lines == 1 || from + 1 == all.len()).then_some(l)
        })
    }

    /// Above a line, beginning where it begins.
    fn print_small(ui: &mut Ui, l: &Layout, x: f32, y: f32) {
        let edge = EDGE * ui.fit;
        let x = x.min(ui.c.w - edge - l.w).max(edge);
        ui.c.text(l, x, y);
    }

    fn listening(&mut self, ui: &mut Ui, v: &View, leave: &mut Leave) {
        foot_of_ink(ui);
        if let Some(item) = self.paper_up() {
            self.hold_up(ui, v, item);
            return;
        }
        let u = ui.u;
        let foot = self.foot(ui, v) - 46.0 * ui.small();
        // What was said last, by them or by you, and what that did. Once you have spoken, the line you spoke for
        // is gone: there is nothing to read again and two faces to look at.
        let (top, room) = (v.hands + PAD * u, foot - v.hands - PAD * u);
        let last = self.seen.min(self.night.moments.len() - 1);
        let said = |i: &usize| {
            matches!(self.night.moments[*i].what, Event::Said { .. } | Event::Told { .. } | Event::Voice { .. })
        };
        let first = (0..=last).rev().find(said).unwrap_or(0);
        // The line on the table is set as it will stand when it is your turn, so that nothing jumps then.
        let mut set = (Self::caption_width(ui, 1.0, 1.0), CAPTION);
        if let Some(cur) = self.night.current.clone().filter(|c| c.moment as usize == last && first == last) {
            let bottom = v.foot - FOOT * ui.small();
            self.fit_turn(ui, &cur, bottom - v.faces, bottom - v.hands);
            let f = self.fitted.get().1;
            if !f.around {
                ui.u = u * f.all;
                set = (Self::caption_width(ui, f.all, f.wide), CAPTION * f.all * f.large);
                ui.u = u;
            }
        }
        let (wide, large) = set;
        let stir = self.stirred(ui, first, wide);
        let mut captions: Vec<Caption> = vec![];
        let mut h = 0.0;
        let above = stir.as_ref().map_or(0.0, |l| l.h);
        for i in (first..=last).rev() {
            // The one that is going on comes first; the others stay as long as there is room.
            let room = if i == last && i == first { room - above } else { room };
            let Some(c) = self.caption(ui, i, wide, room, large) else { continue };
            let more = c.words.h + if captions.is_empty() { 0.0 } else { 5.0 * u };
            if h + more > room && !captions.is_empty() {
                break;
            }
            h += more;
            captions.push(c);
        }
        let mut y = top;
        if let (Some(l), Some(c)) = (&stir, captions.last().filter(|_| h + above <= room)) {
            let x = Self::left_of(ui, c);
            Self::print_small(ui, l, x, y);
            y += l.h;
        }
        let many = captions.len();
        for (n, c) in captions.iter_mut().rev().enumerate() {
            if n + 1 < many {
                c.strong = OVER;
            }
            self.print(ui, c, y);
            y += c.words.h + 5.0 * u;
        }
        if self.seen >= self.night.moments.len() && self.night.over() {
            let size = ui.u;
            ui.u = ui.small();
            let u = ui.u;
            let b = Rect::new((ui.c.w - 270.0 * u) * 0.5, v.foot - 50.0 * u, 270.0 * u, 42.0 * u);
            if ui.button(id(&[9]), b, "The night is over", "Enter", true) || ui.go() {
                *leave = Leave::Ended;
            }
            ui.u = size;
        }
    }

    /// The last row of the page: the clock and the light, and the buttons that are always there.
    /// Returns where the page ends.
    fn foot(&mut self, ui: &mut Ui, v: &View) -> f32 {
        let size = ui.u;
        // Set apart from the text, so that large text has the room it needs.
        ui.u = ui.small();
        let u = ui.u;
        let middle = v.foot - FEET * u;
        // In a very wide window they stay near the rest of the page.
        let half = (ui.c.w * 0.5).min(ui.c.h * 0.95);
        self.clock_and_light(ui, ui.c.w * 0.5 - half + 30.0 * u, middle);
        self.always(ui, ui.c.w * 0.5 + half - 22.0 * u, middle);
        if !self.choosing() && !self.night.over() && self.paper_up().is_none() {
            self.how_to_go_on(ui, (self.clock_end, self.links.x), middle);
        }
        ui.u = size;
        v.foot
    }

    /// Whoever does not know that the talk can be hurried waits for all of it. Said until it was done once.
    pub(crate) fn how_to_go_on(&self, ui: &mut Ui, (from, to): (f32, f32), middle: f32) {
        if self.hurried || self.night.turn - self.sat_down > 4 {
            return;
        }
        let u = ui.u;
        let l = ui.lay(
            &[Span::new("Space or a click goes on at once", ui.style(ITALIC, 15.0, ink::QUIET))],
            900.0 * u,
            1.3,
        );
        let x = ((ui.c.w - l.w) * 0.5).max(from + 16.0 * u);
        if x + l.w <= to - 8.0 * u {
            ui.c.text(&l, x, middle - l.h * 0.5);
        }
    }

    /// A paper that has just been put on the table, between the two of them, until you put it down.
    fn hold_up(&mut self, ui: &mut Ui, v: &View, item: usize) {
        let size = ui.u;
        let w = ui.c.w;
        let foot = self.foot(ui, v) - 58.0 * ui.small();
        // The gap between the tips of the two noses, a little left of the middle and hardly wider than a sheet.
        let p = v.picture;
        let middle = w * 0.5 - p.h * 0.027;
        let high = p.y + p.h * 0.05;
        // A whole sheet between the faces if possible, that hides neither of them. With letters too large
        // for that, one below the faces, and over the picture only when the text is very long.
        let between = [1.4, 1.25, 1.1, 1.0, 0.9].into_iter().flat_map(|k| [1.0, 0.6, 0.0].map(|s| (k, 0.53, s, high)));
        let below = [1.0, 0.9, 0.8]
            .into_iter()
            .flat_map(|k| [0.76, 0.92, 1.1, 1.3, 1.5].map(|wide| (k, wide)))
            .flat_map(|(k, wide)| [0.6, 0.0].map(|s| (k, wide, s, v.faces)));
        let over = [0.9, 0.8, 0.7, 0.62, 0.55]
            .into_iter()
            .flat_map(|k| [0.64, 0.76, 0.92, 1.1, 1.3].map(|wide| (k, wide, 0.0, high)));
        let mut found = None;
        for (k, wide, shape, top) in between.chain(below).chain(over) {
            ui.u = size * k;
            let wide = (p.h * wide).min(w * 0.9);
            // Not a column of single words.
            if wide < 290.0 * ui.u && wide < w * 0.8 {
                continue;
            }
            let tall = crate::sheets::slip(ui, &self.night, item, 0.0, None, wide, 0.0, shape);
            found = Some((wide, tall, shape, top, ui.u));
            if tall <= foot - top - 14.0 * ui.fit {
                break;
            }
        }
        if let Some((wide, tall, shape, top, u)) = found {
            ui.u = u;
            let x = (middle - wide * 0.5).min(w - wide - 20.0 * ui.fit).max(20.0 * ui.fit);
            let y = top + (foot - top - 14.0 * ui.fit - tall).max(0.0) * 0.4;
            crate::sheets::slip(ui, &self.night, item, x, Some(y), wide, crate::sheets::lie(item), shape);
        }
        ui.u = ui.small();
        let u = ui.u;
        // Any click puts it down; this says so.
        let b = Rect::new((w - 230.0 * u) * 0.5, v.foot - (FEET + 19.0) * u, 230.0 * u, 38.0 * u);
        ui.button(id(&[8]), b, "Go on", "Enter", true);
        ui.u = size;
    }

    // ---- your turn ---------------------------------------------------------------

    fn your_turn(&mut self, ui: &mut Ui, v: &View, leave: &mut Leave) {
        let cur = self.night.current.clone().unwrap();
        let size = ui.u;
        self.choose_with_keys(ui, &cur);
        let bottom = v.foot - FOOT * ui.small();
        // As large as it can be without touching the faces, and below the hands if it can be.
        let (t, k) = self.fit_turn(ui, &cur, bottom - v.faces, bottom - v.hands);
        ui.u = size * k;
        // It comes up quickly, once, carrying the line that was just said.
        let eased = 1.0 - (1.0 - if t.cards > 0.0 { self.rise * 5.0 } else { self.rise }.min(1.0)).powi(3);
        // The ink never begins below the hands, and a short line stays where it was said.
        let rest = (bottom - t.h).min(v.hands);
        let y0 = rest + (v.hands - rest) * (1.0 - eased);
        ui.shore(y0 + 5.0 * ui.fit * (y0 >= v.hands - 1.0) as u8 as f32, v.faces);
        ui.c.push_clip(Rect::new(0.0, 0.0, ui.c.w, bottom + 0.5));
        self.draw_turn(ui, &cur, &t, y0);
        ui.c.pop_clip();
        ui.u = size;
        self.foot(ui, v);
        self.say_it(ui, &cur, v.foot, leave);
    }

    /// Everything for your turn, as large as it can be in this much height, and how large that is.
    /// If it can be done without much, it stays below the `low` limit.
    fn fit_turn(&self, ui: &mut Ui, cur: &Current, limit: f32, low: f32) -> (Turn, f32) {
        let size = ui.u;
        // What fits is found once for each line. Letters never grow back while you choose.
        let key = [cur.moment, ui.c.w.to_bits(), ui.c.h.to_bits(), size.to_bits(), limit.to_bits()];
        let known = self.fitted.get();
        if known.0 == key && known.1.all > 0.0 {
            ui.u = size * known.1.all;
            let t = self.measure(ui, cur, known.1);
            ui.u = size;
            return (t, known.1.all);
        }
        let tried = |ui: &mut Ui, all: f32, large: f32, wide: f32, around: bool| {
            ui.u = size * all;
            let f = Fit { all, large, wide, around };
            (self.measure(ui, cur, f), f)
        };
        // Below the hands: longer lines first, then a little smaller letters.
        let whole = [(1.0, 0), (0.93, 0), (1.0, 1), (0.93, 1), (1.0, 2), (0.93, 2), (1.0, 3), (0.93, 3)];
        let less = [(0.87, 1), (0.87, 2), (0.87, 3)];
        for (large, i) in whole.into_iter().chain(less) {
            if i > 0 && Self::as_wide_as_can_be(ui, size, WIDER[i - 1]) && large >= 0.9 {
                continue;
            }
            let (t, f) = tried(ui, 1.0, large, WIDER[i], false);
            if t.h <= low {
                self.fitted.set((key, f));
                ui.u = size;
                return (t, f.all);
            }
        }
        // It has to come up over the hands. Then as little as it can.
        let faces = [1.0, 0.96, 0.92, 0.88, 0.84].map(|a| (a, 0.87, false));
        // Rather than smaller letters than that, only the part of the line that is being worked on.
        let around =
            [(1.0, 1.0), (1.0, 0.93), (1.0, 0.87), (0.96, 0.93), (0.96, 0.87), (0.92, 0.93), (0.88, 0.95), (0.84, 1.0)];
        let last = (0..36).map(|i| (0.86 - 0.02 * i as f32, 0.87, true));
        let mut out = None;
        for (a, l, around) in faces.into_iter().chain(around.map(|(a, l)| (a, l, true))).chain(last) {
            let mut best: Option<(Turn, Fit)> = None;
            for (i, wide) in WIDER.into_iter().enumerate() {
                if i > 0 && Self::as_wide_as_can_be(ui, size * a, WIDER[i - 1]) {
                    break;
                }
                let t = tried(ui, a, l, wide, around);
                if best.as_ref().is_none_or(|b| t.0.h < b.0.h - 1.0) {
                    best = Some(t);
                }
            }
            let (t, f) = best.unwrap();
            self.fitted.set((key, f));
            let fits = t.h <= limit;
            out = Some((t, f.all));
            if fits {
                break;
            }
        }
        ui.u = size;
        out.unwrap()
    }

    /// Whether lines this much longer than one likes already go from edge to edge.
    fn as_wide_as_can_be(ui: &mut Ui, u: f32, wide: f32) -> bool {
        let was = std::mem::replace(&mut ui.u, u);
        let all = Self::caption_width(ui, 1.0, wide) == Self::caption_width(ui, 1.0, 99.0);
        ui.u = was;
        all && ui.c.w - 88.0 * ui.fit <= 1500.0 * wide * u
    }

    /// The same without a picture, for lines that are too long to have all their choices side by side.
    /// Returns how tall it is.
    pub(crate) fn turn_on_ink(&mut self, ui: &mut Ui, cur: &Current, limit: f32, leave: &mut Leave) -> f32 {
        let size = ui.u;
        let bottom = ui.c.h - FOOT * ui.small();
        let limit = limit - (ui.c.h - bottom) - 12.0 * ui.fit;
        let (t, k) = self.fit_turn(ui, cur, limit, limit);
        ui.u = size * k;
        let y0 = bottom - t.h;
        let top = y0 - 12.0 * ui.fit;
        ui.c.fill(Rect::new(0.0, top, ui.c.w, ui.c.h - top), ink::INK);
        ui.rule(20.0 * ui.fit, ui.c.w - 20.0 * ui.fit, top + 2.0 * ui.fit, 3.0 * ui.fit, language(cur.by), 13);
        self.draw_turn(ui, cur, &t, y0);
        ui.u = size;
        self.say_it(ui, cur, ui.c.h, leave);
        ui.c.h - top
    }

    fn measure(&self, ui: &mut Ui, cur: &Current, fit: Fit) -> Turn {
        let u = ui.u;
        let large = CAPTION * fit.large;
        let wide = (ui.c.w - 88.0 * ui.fit).min(1500.0 * fit.wide * u / fit.all.sqrt());
        let caption_w = Self::caption_width(ui, fit.all, fit.wide);
        let stops = self.stops(cur);
        let mut h = PAD * u;
        // When a lie is caught, the game shows what caught it, and nothing beside that.
        let mut cards = 0.0;
        let mut stir = None;
        if let Some(a) = self.night.accusations.iter().find(|a| a.moment == cur.moment) {
            let size = large * EVIDENCE / ui.text.max(1.0).sqrt();
            cards = crate::sheets::evidence(ui, &self.night, a, 0.0, None, wide, size, 1.0) + 16.0 * u;
            h = cards;
        } else {
            stir = match self.tip(cur) {
                Some(t) => Some(ui.lay_even(&[Span::new(t, ui.style(ITALIC, 18.0, ink::PLAIN))], caption_w, LEADING)),
                None => self.stirred(ui, cur.moment as usize, caption_w),
            };
            h += stir.as_ref().map_or(0.0, |l| l.h);
        }

        let pieces: Vec<Option<&Live>> = cur.pieces.iter().map(|p| p.text.as_ref()).collect();
        // The marks that say there is more of the line stand opposite the speaker's.
        let line_w = caption_w - if fit.around { 38.0 * u } else { 0.0 };
        let of = cur.moment as usize;
        let mut line = self.line(ui, of, (cur.by, cur.to), &pieces, large, line_w, cur.replies.is_empty());
        let mut rows = (0, line.words.lines, line.words.lines);
        if fit.around && cur.pieces.len() > 1 && cur.replies.is_empty() {
            // The same number of rows for every piece, so that nothing below them moves.
            let row_of = |m: &Mark| line.words.rows.iter().position(|r| r.base == m.base).unwrap_or(0);
            let span = |stop: usize| {
                let mut at = line.words.boxes(stop as u32 + 1).map(row_of);
                let first = at.next().unwrap_or(0);
                (first, at.last().unwrap_or(first) + 1)
            };
            let spans: Vec<(usize, usize)> = (0..cur.pieces.len()).map(span).collect();
            let show = spans.iter().map(|(a, b)| b - a).max().unwrap_or(1).max(2).min(rows.2);
            let from = spans.get(self.focus).map_or(rows.2, |s| s.0).min(rows.2 - show);
            rows = (from, from + show, rows.2);
            line.words = line.words.slice(rows.0, rows.1);
        }
        h += line.words.h + BETWEEN * u;

        let (options, options_w, options_h) = self.arrange(ui, cur, wide, stops);
        h += options_h + BETWEEN * u;

        let mut out = Turn {
            wide,
            cards,
            stir,
            line,
            rows,
            options,
            options_w,
            options_h,
            said: None,
            said_h: 0.0,
            under: None,
            under_h: 0.0,
            note: Layout::default(),
            note_h: 0.0,
            h,
        };
        if !cur.replies.is_empty() {
            return out;
        }

        // The whole sentence. Room is kept for the longest it could become.
        let other = cur.by.other();
        // Each piece can be found again in it.
        let sentence = |ui: &Ui, pieces: &[Option<&Live>]| {
            let s = ui.style(FELL_ITALIC, large, language(other));
            let mut spans: Vec<Span> = Self::lead(ui, you_tell(other), large).into();
            for (i, p) in pieces.iter().enumerate() {
                let Some(p) = p.filter(|p| !p.words.is_empty()) else { continue };
                if spans.len() > 2 {
                    spans.push(Span::new(" ", s));
                }
                spans.extend(with_names(&self.night, &p.words, s).into_iter().map(|w| Span { tag: i as u32 + 1, ..w }));
            }
            ui.lay_even(&spans, caption_w, LEADING)
        };
        let told = self.told(cur);
        let nothing = joined(&told).is_empty();
        let words = if nothing {
            let s = ui.style(FELL_ITALIC, large * 0.9, ink::PLAIN);
            ui.lay(&[Span::new("You say nothing at all.", s)], caption_w, LEADING / 0.9)
        } else {
            let each: Vec<Option<&Live>> = cur.pieces.iter().zip(self.picks()).map(|(p, k)| p.get(*k)).collect();
            sentence(ui, &each)
        };
        let longest: Vec<Option<&Live>> = cur
            .pieces
            .iter()
            .map(|p| p.picks().into_iter().filter_map(|k| p.get(k)).max_by_key(|l| l.words.len()))
            .collect();
        out.said_h = words.h.max(sentence(ui, &longest).h);
        let mark = (!nothing).then_some(language(other));
        out.said = Some(Caption { words, lead: 0, side: side(other), mark, size: large, times: None, strong: 1.0 });
        if !cur.quiet.is_empty() {
            let all = |q: Option<&Live>| self.under(ui, cur, q, caption_w, large);
            out.under_h = cur.quiet.iter().map(|q| all(Some(q)).h).fold(all(None).h, f32::max) + UNDER * u;
            out.under = Some(all(self.quiet.map(|q| &cur.quiet[q as usize])));
        }

        // What everybody heard anyway, if there are names about.
        let world = &self.night.script().world;
        let any = cur
            .pieces
            .iter()
            .flat_map(|p| p.picks().into_iter().filter_map(|k| p.get(k)))
            .any(|l| !world.names_in(&l.words).is_empty());
        if any {
            let mut note = self.carries(cur, &told);
            if note.is_empty() && self.first_name(cur) {
                note = "Names with dots under them are heard by everyone, whatever you say.".into();
            }
            let soft = ui.style(ITALIC, 17.0, ink::PLAIN);
            out.note = ui.lay(&[Span::new(&note, soft)], caption_w, LEADING);
            out.note_h = out.note.h.max(17.0 * LEADING * u) + 2.0 * u;
        }
        out.h += out.said_h + out.under_h + out.note_h;
        out
    }

    /// Every choice of the piece in question, in columns. They take the same height for every piece, so
    /// that nothing moves when you go from one to the next. Returns how wide and how tall they are.
    fn arrange(&self, ui: &Ui, cur: &Current, wide: f32, stops: usize) -> (Vec<Choice>, f32, f32) {
        let u = ui.u;
        let lit = if cur.replies.is_empty() { language(cur.by.other()) } else { language(cur.by) };
        let lay = |stop: usize, w: f32| -> Vec<(Opt, Layout)> {
            let lit = if stop >= cur.pieces.len() { language(cur.by) } else { lit };
            let one = |o: Opt| {
                let own = matches!(o.does, Does::Pick(Pick::AsIs | Pick::Omit) | Does::Quiet(None));
                let s = ui.style(if own { ITALIC } else { SERIF }, 20.0, if o.chosen { lit } else { ink::PLAIN });
                let mut spans = if own { vec![Span::new(&o.words, s)] } else { with_names(&self.night, &o.words, s) };
                let t = ui.style(ITALIC, 15.0, ink::QUIET);
                if !o.tag.is_empty() {
                    spans.push(Span::new("  ", t));
                    spans.push(Span::new(o.tag, t));
                }
                let l = ui.lay(&spans, w, LEADING);
                (o, l)
            };
            self.options(cur, stop).into_iter().map(one).collect()
        };
        let now = self.focus.min(stops - 1);
        let tall = |v: &[(Opt, Layout)]| -> Vec<f32> { v.iter().map(|(_, l)| l.h + ROW * u).collect() };

        // Columns only as wide as what is in them, in as few rows as fit, but never all in one row: up
        // and down go through them.
        let single: Vec<Vec<(Opt, Layout)>> = (0..stops).map(|s| lay(s, wide - LEAD * u)).collect();
        let columns = |v: &[(Opt, Layout)], rows: usize| -> Vec<f32> {
            v.chunks(rows).map(|c| c.iter().map(|(_, l)| l.w).fold(0.0, f32::max) + LEAD * u).collect()
        };
        let across = |c: &[f32]| c.iter().sum::<f32>() + GAP * u * (c.len() - 1) as f32;
        let most = single.iter().map(Vec::len).max().unwrap_or(1);
        let rows = (2..=most.max(2)).find(|r| single.iter().all(|v| across(&columns(v, *r)) <= wide));
        let flat = single.iter().flatten().all(|(_, l)| l.lines == 1);
        let row = single.iter().flat_map(|v| tall(v)).fold(0.0, f32::max);

        // Or columns of equal width in which long ones are broken.
        let equal = |n: usize| (wide - GAP * u * (n - 1) as f32) / n as f32;
        let mut best = (f32::MAX, 1);
        for n in 1..=3 {
            let mut worst = 0.0f32;
            for stop in 0..stops {
                let v = lay(stop, equal(n) - LEAD * u);
                let broken: usize = v.iter().map(|(_, l)| l.broken).sum();
                worst = worst.max(in_columns(&tall(&v), n).1 + broken as f32 * 1e4);
            }
            // Another column has to earn its place.
            if worst < best.0 - 4.0 * u {
                best = (worst, n);
            }
        }
        if let (Some(rows), true) = (rows, flat) {
            let h = rows.min(most) as f32 * row;
            // Whole lines are worth a little height.
            if h <= best.0 + row * 1.25 {
                let v = single.into_iter().nth(now).unwrap();
                let c = columns(&v, rows);
                let place = |i: usize| {
                    let before = &c[..i / rows];
                    (before.iter().sum::<f32>() + GAP * u * before.len() as f32, (i % rows) as f32 * row)
                };
                let w = across(&c);
                let one = |(i, (opt, words))| Choice { opt, words, at: place(i), w: c[i / rows], h: row };
                return (v.into_iter().enumerate().map(one).collect(), w, h);
            }
        }
        let (h, n) = best;
        let v = lay(now, equal(n) - LEAD * u);
        let (place, _) = in_columns(&tall(&v), n);
        // Short choices stand together in the middle and not far apart.
        let widest = v.iter().map(|(_, l)| l.w).fold(0.0, f32::max) + LEAD * u;
        let used = place.iter().map(|p| p.0 + 1).max().unwrap_or(1) as f32;
        let w = widest * used + GAP * u * (used - 1.0);
        let at = |p: &(usize, f32)| (p.0 as f32 * (widest + GAP * u), p.1);
        let one = |((opt, words), p): ((Opt, Layout), &(usize, f32))| {
            let h = words.h + ROW * u;
            Choice { opt, words, at: at(p), w: widest, h }
        };
        (v.into_iter().zip(&place).map(one).collect(), w, h)
    }

    /// What you add for the speaker alone: an item of its own below the sentence. The first time there is one,
    /// who hears it and who sees it stands beside it.
    fn under(&self, ui: &Ui, cur: &Current, q: Option<&Live>, w: f32, large: f32) -> Layout {
        let s = ui.style(ITALIC, large * 0.66, language(cur.by));
        let small = ui.style(SERIF, large * 0.47, ink::QUIET);
        let label = format!("Under your breath, to {}", pronoun(cur.by));
        let mut spans = vec![Span { tag: 1, ..Span::new(&label, s) }];
        spans.extend([Span { tag: 1, ..Span::new("  W", small) }, Span::new("      ", s)]);
        let told;
        if let Some(q) = q {
            spans.extend(with_names(&self.night, &q.words, ui.style(FELL_ITALIC, large * 0.84, language(cur.by))));
        } else if self.first_whisper(cur) {
            told = who_hears(cur.by);
            spans.push(Span::new(&told, ui.style(ITALIC, large * 0.6, ink::PLAIN)));
        }
        ui.lay(&spans, w, LEADING)
    }

    /// Whether nothing could be said under the breath before this line.
    pub(crate) fn first_whisper(&self, cur: &Current) -> bool {
        let lines = &self.night.script().lines;
        let could = |m: &Moment| matches!(m.what, Event::Said { line, .. } if !lines[line].quiet.is_empty());
        !self.night.moments[..cur.moment as usize].iter().any(could)
    }

    /// How this works, once, before the first line.
    fn tip(&self, cur: &Current) -> Option<&'static str> {
        // In the other look it stands above, where the lines go.
        let first = self.night.turn == 0 && cur.replies.is_empty() && self.look == Look::Room;
        first.then_some("Left and right choose a piece, up and down what it becomes. Or use the mouse. Then say it.")
    }

    /// Whether this is the first line with a name in it.
    fn first_name(&self, cur: &Current) -> bool {
        let world = &self.night.script().world;
        let named = |l: &Live| !world.names_in(&l.words).is_empty();
        let has = |m: &Moment| matches!(&m.what, Event::Said { pieces, .. } if pieces.iter().any(named));
        let before = self.night.moments[..cur.moment as usize].iter().any(has);
        !before && cur.pieces.iter().filter_map(|p| p.text.as_ref()).any(named)
    }

    fn draw_turn(&mut self, ui: &mut Ui, cur: &Current, t: &Turn, y0: f32) {
        let u = ui.u;
        let mut y = y0 + if t.cards > 0.0 { t.cards } else { PAD * u };
        if let Some(a) = self.night.accusations.iter().find(|a| a.moment == cur.moment) {
            let size = t.line.size * EVIDENCE / ui.text.max(1.0).sqrt();
            let left = (ui.c.w - t.wide) * 0.5;
            crate::sheets::evidence(ui, &self.night, a, left, Some(y0), t.wide, size, self.rise);
        }
        if let Some(l) = &t.stir {
            let x = Self::left_of(ui, &t.line);
            Self::print_small(ui, l, x, y);
            y += l.h;
        }
        let x = self.print(ui, &t.line, y);
        if cur.replies.is_empty() {
            self.pieces(ui, cur, t, x, y);
        }
        y += t.line.words.h + BETWEEN * u;

        let x0 = (ui.c.w - t.options_w) * 0.5;
        let mut hit = None;
        self.places = t.options.iter().map(|o| o.at).collect();
        for (i, Choice { opt, words, at, w, h }) in t.options.iter().enumerate() {
            // All of its row belongs to it, not only the words.
            let r = Rect::new(x0 + at.0, y + at.1, *w, *h);
            let hot = ui.over(r) && !opt.chosen;
            let name = id(&[20, cur.moment as u64, self.focus as u64, i as u64]);
            let k = ui.warmth(name, hot);
            let (tx, ty) = (r.x + LEAD * u, r.y + ROW * 0.5 * u);
            if opt.chosen {
                let c = words.glyphs.first().map_or(ink::PLAIN, |g| g.color);
                ui.notch(tx - 18.0 * u, ty + words.rows[0].base - 6.0 * u, c);
            } else {
                let s = ui.style(SERIF, 15.0, ink::QUIET.mix(ink::BRIGHT, k));
                let n = ui.lay(&[Span::new(&(i + 1).to_string(), s)], 90.0 * u, LEADING);
                ui.c.text(&n, tx - 14.0 * u - n.w, ty + words.rows[0].base - n.rows[0].base);
            }
            ui.c.text_as(words, tx, ty, |g| g.color.mix(ink::BRIGHT, k));
            // Not while it is still below the window, coming up.
            if r.bottom() <= ui.c.h && ui.clicked_as(name, r) {
                hit = Some(opt.does);
            }
        }
        if let Some(does) = hit {
            self.take(self.focus, does);
        }
        y += t.options_h + BETWEEN * u;

        let Some(said) = &t.said else { return };
        let x = self.print(ui, said, y);
        self.pieces_said(ui, cur, said, x, y);
        y += t.said_h;
        if let Some(l) = &t.under {
            // On the side of the one who hears it.
            let own = Caption {
                words: l.clone(),
                side: side(cur.by),
                mark: None,
                lead: 0,
                size: 0.0,
                times: None,
                strong: 1.0,
            };
            let x = Self::left_of(ui, &own);
            let y = y + UNDER * 0.5 * u;
            ui.c.text(l, x, y);
            let stop = cur.pieces.len();
            let first =
                l.boxes(1).fold((f32::MAX, 0.0f32, l.marks[0]), |(a, b, m), n| (a.min(n.x), b.max(n.x + n.w), m));
            let (from, to, m) = first;
            let r = Rect::new(x + from - 9.0 * u, y + m.y - 1.0 * u, to - from + 18.0 * u, m.h + 1.0 * u);
            let on = self.focus == stop;
            let k = ui.warmth(id(&[22, cur.moment as u64]), ui.over(r) && !on);
            let c = if on { language(cur.by) } else { ink::QUIET.mix(ink::BRIGHT, k) };
            ui.frame(r, c, if on { 3.0 } else { 1.7 } * u, 77);
            let all = Rect::new(r.x, r.y, r.w.max(l.w + 9.0 * u), (l.h + 2.0 * u).max(r.h));
            if all.bottom() <= ui.c.h && ui.clicked(all) {
                self.go_to(stop);
            }
        }
        y += t.under_h;
        // Under the sentence it belongs to.
        if t.note.glyphs.is_empty() {
            return;
        }
        let x = Self::left_of(ui, said);
        Self::print_small(ui, &t.note, x, y);
    }

    /// The marks on the line itself, as a printer's reader makes them: which piece is being worked on,
    /// which are struck out, and which will come out as something else.
    fn pieces(&mut self, ui: &mut Ui, cur: &Current, t: &Turn, x: f32, y: f32) {
        let u = ui.u;
        let line = &t.line;
        let l = &line.words;
        let theirs = language(cur.by);
        let yours = language(cur.by.other());
        let many = self.stops(cur) > 1;
        for (stop, piece) in cur.pieces.iter().enumerate() {
            let lines = Self::strokes(l, stop, x, y);
            let pick = self.picks()[stop];
            let out = pick == Pick::Omit && piece.text.is_some();
            let changed = !out && pick != Pick::AsIs && pick != Pick::Omit;
            let hot = lines.iter().any(|(r, _)| ui.over(r.grow(4.0 * u)));
            let k = ui.warmth(id(&[21, cur.moment as u64, stop as u64]), hot && stop != self.focus);
            let c = if piece.text.is_none() { ink::PLAIN } else { theirs };
            for (i, (r, base)) in lines.iter().enumerate() {
                let seed = (stop * 7 + i) as u32;
                let under = base + line.size * 0.36 * u;
                let mut from = r.x - 4.0 * u;
                if out {
                    let y = base - line.size * 0.22 * u;
                    let (a, b) = ((r.x - 5.0 * u, y + 1.2 * u), (r.right() + 5.0 * u, y - 1.2 * u));
                    ui.c.gouge(a, b, 3.0 * u, (0.02, 0.06), yours, seed + 300);
                }
                if changed && i == 0 {
                    ui.c.gouge((from, under), (from + 22.0 * u, under), 6.0 * u, (0.04, 0.5), yours, seed + 330);
                    from += 25.0 * u;
                }
                if stop == self.focus && many && r.right() > from {
                    ui.rule(from, r.right() + 5.0 * u, under, 4.6 * u, c, seed);
                }
                let mut hit = r.grow(2.0 * u);
                hit.x -= 5.0 * u;
                hit.w += 10.0 * u;
                if ui.clicked(hit) {
                    self.go_to(stop);
                }
            }
            Self::lighten(ui, l, stop, x, y, k);
        }
        // A small cut between two pieces on the same line.
        let marks: Vec<&Mark> = l.marks.iter().filter(|m| m.tag > 0).collect();
        for w in marks.windows(2) {
            if w[0].tag != w[1].tag && w[0].y == w[1].y {
                let at = x + (w[0].x + w[0].w + w[1].x) * 0.5;
                let base = y + w[0].base;
                let (a, b) = ((at + 4.0 * u, base - 17.0 * u), (at - 5.0 * u, base + 5.0 * u));
                ui.c.gouge(a, b, 2.4 * u, (0.1, 0.6), ink::QUIET, w[0].tag + 30);
            }
        }
        // There is more of the line above or below: opposite the speaker's mark.
        let (from, to, all) = t.rows;
        for (more, row, way) in [(from > 0, 0, -1.0f32), (to < all, to - from - 1, 1.0)] {
            if !more {
                continue;
            }
            let r = l.rows[row];
            let at = if line.side < 0.0 { x + l.w + 26.0 * u } else { x - 26.0 * u };
            let middle = y + r.y + r.h * 0.5;
            let hit = Rect::new(at - 16.0 * u, middle - 14.0 * u, 32.0 * u, 28.0 * u);
            let k = ui.warmth(id(&[23, cur.moment as u64, row as u64]), ui.over(hit));
            let c = ink::QUIET.mix(ink::PLAIN, k);
            for s in [-1.0f32, 1.0] {
                let (a, b) = ((at, middle + 6.0 * u * way), (at + s * 10.0 * u, middle - 4.0 * u * way));
                ui.c.gouge(a, b, 3.4 * u, (0.05, 0.5), c, 350 + (s > 0.0) as u32);
            }
            if ui.clicked(hit) {
                let last = cur.pieces.len() - 1;
                self.go_to(if way < 0.0 { self.focus.saturating_sub(1) } else { (self.focus + 1).min(last) });
            }
        }
    }

    /// Where a piece stands in a text, one box for each line of it, with the height its letters stand on.
    fn strokes(l: &Layout, stop: usize, x: f32, y: f32) -> Vec<(Rect, f32)> {
        // Names inside a piece are boxes of their own; one stroke goes under each line of it.
        let mut lines: Vec<(Rect, f32)> = vec![];
        for m in l.boxes(stop as u32 + 1) {
            let r = Rect::new(x + m.x, y + m.y, m.w, m.h);
            match lines.last_mut() {
                Some((o, _)) if (o.y - r.y).abs() < 1.0 => o.w = r.right() - o.x,
                _ => lines.push((r, y + m.base)),
            }
        }
        lines
    }

    /// The mouse is on a piece: its letters light up, and no stroke, because that is under the one at work.
    fn lighten(ui: &mut Ui, l: &Layout, stop: usize, x: f32, y: f32, k: f32) {
        if k <= 0.0 {
            return;
        }
        let boxes: Vec<Mark> = l.boxes(stop as u32 + 1).copied().collect();
        let on = |g: &&Placed| boxes.iter().any(|m| m.base == g.y && g.x >= m.x - 0.5 && g.x < m.x + m.w);
        // In the same language still: amber does not turn white.
        let lit = |c: Color| if c.0[..3] == ink::VELUAN.0[..3] { ink::BRIGHT_AMBER } else { ink::BRIGHT };
        let glyphs = l.glyphs.iter().filter(on).map(|g| Placed { color: lit(g.color).alpha(k), ..*g }).collect();
        ui.c.text(&Layout { glyphs, ..Default::default() }, x, y);
    }

    /// The same piece is marked in what you are going to say, and can be taken up there as well.
    fn pieces_said(&mut self, ui: &mut Ui, cur: &Current, said: &Caption, x: f32, y: f32) {
        let u = ui.u;
        let many = self.stops(cur) > 1;
        for stop in 0..cur.pieces.len() {
            let lines = Self::strokes(&said.words, stop, x, y);
            let hot = lines.iter().any(|(r, _)| ui.over(r.grow(2.0 * u)));
            let name = id(&[24, cur.moment as u64, stop as u64]);
            let k = ui.warmth(name, hot && stop != self.focus);
            Self::lighten(ui, &said.words, stop, x, y, k);
            for (i, (r, base)) in lines.iter().enumerate() {
                if stop == self.focus && many {
                    let under = base + said.size * 0.33 * u;
                    let c = language(cur.by.other());
                    ui.rule(r.x - 4.0 * u, r.right() + 5.0 * u, under, 3.0 * u, c, (stop * 7 + i) as u32 + 400);
                }
                if r.bottom() + 2.0 * u <= ui.c.h && ui.clicked_as(name, r.grow(2.0 * u)) {
                    self.go_to(stop);
                }
            }
        }
    }

    /// How long it takes, and the button.
    fn say_it(&mut self, ui: &mut Ui, cur: &Current, foot: f32, leave: &mut Leave) {
        let size = ui.u;
        ui.u = ui.small();
        let (w, u) = (ui.c.w, ui.u);
        let (middle, bw) = (foot - FEET * u, 190.0 * u);
        // The button is where it was on the turn before, whatever stands in front of it: in the middle, or a
        // little further on in a window too narrow for the strokes and what they are.
        let gap = 26.0 * u;
        let before = self.clock_end + (14.0 + 118.0 + LENGTHS) * u + 1.5 * gap;
        let x = ((w - bw) * 0.5).max(before);
        if cur.replies.is_empty() {
            let x = x - gap - LENGTHS * u;
            let free = (x - gap * 0.5 - self.clock_end - 14.0 * u).min(250.0 * u);
            let l = self.about_lengths(ui, cur, free, Align::Right);
            ui.c.text(&l, x - gap * 0.5 - free, middle - l.h * 0.5);
            self.lengths(ui, cur, x, middle);
        }
        let b = Rect::new(x, middle - 19.0 * u, bw, 38.0 * u);
        if self.say_button(ui, cur, b) {
            *leave = Leave::Spoke;
        }
        ui.u = size;
    }

    /// The one button that says it, in both looks. Returns whether something was said.
    pub(crate) fn say_button(&mut self, ui: &mut Ui, cur: &Current, b: Rect) -> bool {
        let (label, ready, to) = if cur.replies.is_empty() {
            let nothing = self.told(cur).is_empty();
            (if nothing { "Say nothing" } else { "Say it" }, true, cur.by.other())
        } else if self.reply.is_some() {
            ("Say it", true, cur.by)
        } else {
            ("Choose an answer", false, cur.by)
        };
        ui.ground.block = language(to);
        let n = if cur.replies.is_empty() { 40 } else { 41 };
        // As long as a press would not say it, it does not look as if it would.
        let strong = ready && self.meant();
        let hit = ui.button(id(&[n]), b, label, if ready { "Enter" } else { "" }, strong);
        ui.ground = Ground::INK;
        if !(ready && (hit || ui.go())) {
            return false;
        }
        if self.meant() {
            return self.speak();
        }
        // Whoever is still hammering is not reading.
        self.steady = 0.0;
        false
    }
}

/// What a whisper in the language of one of them means.
pub fn who_hears(who: Who) -> String {
    format!("{} alone understands it. But {} sees that you whisper.", subject(who), subject(who.other()).to_lowercase())
}

/// Fill columns one after another so that the tallest is as short as it can be. Gives the column and
/// height of each entry, and how tall it all is.
pub fn in_columns(heights: &[f32], columns: usize) -> (Vec<(usize, f32)>, f32) {
    let fill = |limit: f32| {
        let (mut c, mut y) = (0, 0.0);
        let mut place = vec![];
        for h in heights {
            if y > 0.0 && y + h > limit + 0.01 {
                c += 1;
                y = 0.0;
            }
            place.push((c, y));
            y += h;
        }
        (place, c + 1)
    };
    // The answer is the height of some run of entries.
    let mut limits: Vec<f32> =
        (0..heights.len()).flat_map(|i| (i..heights.len()).map(move |j| heights[i..=j].iter().sum())).collect();
    limits.sort_by(f32::total_cmp);
    let tallest = heights.iter().copied().fold(0.0, f32::max);
    for limit in limits.into_iter().filter(|l| *l >= tallest - 0.01) {
        let (place, used) = fill(limit);
        if used <= columns {
            return (place, limit);
        }
    }
    (vec![], 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_as_short_as_they_can_be() {
        let (place, h) = in_columns(&[10.0, 10.0, 30.0, 10.0, 10.0], 2);
        assert_eq!(h, 50.0);
        assert_eq!(place.iter().map(|p| p.0).max(), Some(1));
        assert_eq!(in_columns(&[10.0; 6], 3).1, 20.0);
        assert_eq!(in_columns(&[10.0; 6], 1).1, 60.0);
        assert_eq!(in_columns(&[], 3).1, 0.0);
    }

    /// Hands and table are half of what the two of them say. The page may only cover them when a line is so
    /// long that it cannot be helped, and then not by much.
    #[test]
    fn the_page_stays_below_the_hands() {
        use interp_sim::players::{self, Dice, Player};
        let fonts = fonts();
        let script = crate::trial::writing();
        let mut turns = vec![];
        for (who, seed) in [(Player::Honest, 0), (Player::Occasional, 1), (Player::Reckless, 2), (Player::Random, 3)] {
            let mut d = Dice::new(seed);
            let mut n = Night::new(script.clone());
            while n.current.is_some() {
                turns.push(n.clone());
                let c = players::choose(who, &n, &mut d);
                n.choose(&c).unwrap();
            }
        }
        for (w, h, text, most) in [
            (1920.0, 1080.0, 100, 0.15),
            (1366.0, 768.0, 100, 0.15),
            (3440.0, 1440.0, 100, 0.15),
            (1920.0, 1080.0, 70, 0.1),
            (1920.0, 1080.0, 130, 0.5),
        ] {
            let mut warm = Default::default();
            let mut ui = Ui::new(w, h, &fonts, Input::default(), text, 0.0, &mut warm);
            let v = View::of(w, h, ui.text);
            let bottom = v.foot - FOOT * ui.small();
            let over: Vec<f32> = turns
                .iter()
                .map(|n| {
                    let mut p = Play::new(n.clone());
                    p.look = Look::Room;
                    let cur = n.current.as_ref().unwrap();
                    let (t, _) = p.fit_turn(&mut ui, cur, bottom - v.faces, bottom - v.hands);
                    (t.h - (bottom - v.hands)).max(0.0) / h
                })
                .collect();
            let covered = over.iter().filter(|o| **o > 0.0).count();
            let deep = over.iter().copied().fold(0.0, f32::max);
            println!("{w} by {h}, text {text}: {covered} of {} turns, at most {:.0} %", over.len(), deep * 100.0);
            assert!(
                covered as f32 <= most * over.len() as f32,
                "{w} by {h}, text {text}: {covered} turns cover the hands"
            );
        }
    }
}
