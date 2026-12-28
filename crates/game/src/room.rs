//! The night as it looks in the room: the print fills the window and the page is set over the ink at
//! its foot. While somebody speaks, their words stand low in the picture on their side of it. When it
//! is your turn the ink comes up as far as it must, and never as far as the faces.

use crate::play::*;
use crate::ui::*;
use interp_gfx::*;
use interp_sim::*;

/// Where the print of the room goes, and what in it must stay in sight.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub picture: Rect,
    /// Nothing may cover the picture above this line while you are choosing: the faces end here.
    pub faces: f32,
    /// Nothing may cover it above this line while anybody speaks or reacts: the hands end here.
    pub hands: f32,
}

impl View {
    /// How far down the picture the faces and the hands reach, as shares of its height.
    pub const FACES: f32 = 0.485;
    pub const HANDS: f32 = 0.805;
    /// The narrowest picture that has both of them in it. A taller window gets more ink below.
    pub const NARROWEST: f32 = 1.5;

    /// `text` is the player's text size, 1 being the usual. Whoever needs large letters gets more ink
    /// to put them on: the picture is printed a little smaller, always the same for the same settings.
    pub fn of(w: f32, h: f32, text: f32) -> View {
        let share = 1.0 - 0.24 * ((text - 1.0) / 0.7).clamp(0.0, 1.0);
        let picture = Rect::new(0.0, 0.0, w, (h * share).min(w / View::NARROWEST));
        View { picture, faces: picture.h * View::FACES, hands: picture.h * View::HANDS }
    }
}

/// What the stage has to know to print the room behind the page. The still picture that stands in for
/// it uses only the view.
#[allow(dead_code)]
pub struct Scene<'a> {
    pub view: View,
    pub night: &'a Night,
    /// How many moments are over; the next one is going on now.
    pub seen: usize,
    /// Seconds since it began, how long it takes, and when each of its words comes.
    pub into: f32,
    pub length: f32,
    pub words: Vec<f32>,
    /// The two of them are waiting for you.
    pub choosing: bool,
    /// She has caught you, and both papers are on the table.
    pub caught: bool,
    pub taping: bool,
    /// Where the player is looking, -1 to 1 across and down.
    pub glance: (f32, f32),
}

/// A caption: words, whose side they are on, and the mark beside them.
struct Caption {
    words: Layout,
    side: f32,
    mark: Option<Color>,
    size: f32,
    /// When each word comes, if they are still coming.
    times: Option<Vec<f32>>,
}

/// The ink at the foot of the picture, where captions stand.
pub fn foot_of_ink(ui: &mut Ui) {
    let v = View::of(ui.c.w, ui.c.h, ui.text);
    let y = v.hands + 5.0 * ui.fit;
    let r = Rect::new(-30.0 * ui.fit, y, ui.c.w + 60.0 * ui.fit, ui.c.h - y + 30.0 * ui.fit);
    ui.c.cut(r, ink::INK, 3.0 * ui.fit, 46.0 * ui.fit, 5);
}

/// Room kept free beside a caption for its mark.
const MARK: f32 = 78.0;
const CAPTION: f32 = 30.0;
/// What was said on the two papers when a lie is caught: larger than anything else in the night.
const EVIDENCE: f32 = 1.7;

/// What the lower part holds when it is your turn, measured but not yet drawn.
struct Turn {
    wide: f32,
    line: Caption,
    cards: f32,
    columns: usize,
    options: Vec<(Opt, Layout)>,
    options_h: f32,
    said: Option<Caption>,
    under: Option<Caption>,
    said_h: f32,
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
        let now = self.night.moments.get(self.seen);
        Scene {
            view: View::of(w, h, text),
            night: &self.night,
            seen: self.seen,
            into: self.into,
            length: now.map_or(0.0, |m| self.length(m)),
            words: match now.map(|m| (m, &m.what)) {
                Some((m, Event::Said { pieces, .. } | Event::Told { pieces, .. })) => self.arrivals(m, pieces).concat(),
                Some((m, Event::Voice { words, .. })) => self.arrivals(m, std::slice::from_ref(words)).concat(),
                _ => vec![],
            },
            choosing: self.choosing(),
            caught: self.caught(),
            taping: self.taping(),
            glance: self.glance,
        }
    }

    // ---- captions --------------------------------------------------------------

    /// A line as it was said, in pieces. `tagged` numbers them from 1 so that they can be found again.
    fn line(&self, ui: &Ui, by: Who, pieces: &[Option<&Live>], size: f32, w: f32, tagged: bool) -> Layout {
        let s = ui.style(FELL, size, language(by));
        let soft = ui.style(FELL_ITALIC, size * 0.8, ink::PLAIN);
        let mut spans: Vec<Span> = vec![];
        let looks: Vec<String> =
            pieces.iter().flatten().flat_map(|p| p.shows.iter()).map(|x| format!("({})", showing(*x))).collect();
        for (i, p) in pieces.iter().enumerate() {
            if i > 0 {
                spans.push(Span::new("   ", s));
            }
            let mut v = match p {
                Some(p) => with_names(&self.night, &p.words, s),
                None => vec![Span::new("+", s.color(ink::PLAIN))],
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
        if tagged && self.night.current.as_ref().is_some_and(|c| !c.quiet.is_empty()) {
            spans.push(Span::new("   ", soft));
            let mut s = Span::new("under your breath", soft);
            s.tag = pieces.len() as u32 + 1;
            spans.push(s);
        }
        ui.lay(&spans, w, 1.24)
    }

    /// The caption for a moment. One that is too long for the space is shown a few pieces at a time.
    fn caption(&self, ui: &Ui, i: usize, w: f32, room: f32) -> Option<Caption> {
        let m = &self.night.moments[i];
        let now = i == self.seen;
        let plain = |ui: &Ui, t: &str, c: Color, side: f32| {
            let s = ui.style(FELL_ITALIC, 25.0, c);
            Caption { words: ui.lay(&[Span::new(t, s)], w, 1.24), side, mark: None, size: 0.0, times: None }
        };
        Some(match &m.what {
            Event::Said { by, pieces, .. } => {
                let times = self.arrivals(m, pieces);
                let all: Vec<Option<&Live>> = pieces.iter().map(Some).collect();
                let (mut size, mut pages) = (CAPTION, vec![]);
                for k in [1.0, 0.92, 0.84, 0.76, 0.68, 0.6, 0.52] {
                    size = CAPTION * k;
                    let tall = |a: usize, b: usize| self.line(ui, *by, &all[a..b], size, w, false).h;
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
                let words = self.line(ui, *by, &all[page.0..page.1], size, w, false);
                let times = now.then(|| times[page.0..page.1].concat());
                Caption { words, side: side(*by), mark: Some(language(*by)), size, times }
            }
            Event::Told { to, pieces, quiet, .. } => {
                let all: Vec<&Live> = pieces.iter().collect();
                let text = joined(&all);
                if text.is_empty() && quiet.is_none() {
                    return Some(plain(ui, "You say nothing.", ink::PLAIN, side(*to)));
                }
                let times = now.then(|| self.arrivals(m, pieces).concat());
                let own = quiet.as_ref().map(|q| (to.other(), q.words.as_str()));
                self.yours(ui, *to, &text, own, w, room, times)
            }
            Event::Voice { to, words, .. } => {
                let times = now.then(|| self.arrivals(m, std::slice::from_ref(words)).concat());
                self.yours(ui, *to, &words.words, None, w, room, times)
            }
            Event::Did { who, text, .. } => plain(ui, text, ink::PLAIN, side(*who)),
            Event::Silence { who } => plain(ui, &format!("{} says nothing.", subject(*who)), ink::PLAIN, side(*who)),
            Event::Tape(on) => {
                plain(ui, if *on { "The recorder clicks on." } else { "The recorder clicks off." }, ink::RED, 0.0)
            }
            Event::Shown { .. } => return None,
        })
    }

    /// Your own words: slanted, in the language of whoever they are for.
    #[allow(clippy::too_many_arguments)]
    fn yours(
        &self,
        ui: &Ui,
        to: Who,
        text: &str,
        own: Option<(Who, &str)>,
        w: f32,
        room: f32,
        times: Option<Vec<f32>>,
    ) -> Caption {
        let (mut words, mut size) = (Layout::default(), CAPTION);
        for k in [1.0, 0.92, 0.84, 0.76, 0.68, 0.6, 0.52] {
            size = CAPTION * k;
            let mut spans = with_names(&self.night, text, ui.style(FELL_ITALIC, size, language(to)));
            if let Some((who, q)) = own {
                spans.push(Span::new("   ", ui.style(FELL_ITALIC, size * 0.8, ink::PLAIN)));
                spans.extend(with_names(&self.night, q, ui.style(FELL_ITALIC, size * 0.86, language(who))));
            }
            words = ui.lay(&spans, w, 1.24);
            if words.h <= room {
                break;
            }
        }
        Caption { words, side: side(to), mark: Some(language(to)), size, times }
    }

    /// Print a caption. Its words appear when they are spoken.
    fn print(&self, ui: &mut Ui, c: &Caption, y: f32) -> f32 {
        let u = ui.u;
        let (w, edge) = (ui.c.w, 26.0 * ui.fit + if c.mark.is_some() { MARK * u } else { 0.0 });
        // Near the middle, as in a book of plates, but always on its own side of it.
        let x = (w - c.words.w) * 0.5 + c.side * 70.0 * u;
        let x = x.min(w - edge - c.words.w).max(edge);
        let into = self.into;
        ui.c.text_as(&c.words, x, y, |g| match &c.times {
            Some(t) if !t.is_empty() => {
                let t = t[(g.word as usize).min(t.len() - 1)];
                g.color.alpha(((into - t) * 14.0).clamp(0.0, 1.0))
            }
            _ => g.color,
        });
        if let Some(color) = c.mark {
            let r = c.words.rows[0];
            let end = if c.side < 0.0 { x + r.x } else { x + r.x + r.w };
            ui.pointer(end, y + r.base - r.size * 0.24, c.side, c.size * u, color);
        }
        x
    }

    fn listening(&mut self, ui: &mut Ui, v: &View, leave: &mut Leave) {
        foot_of_ink(ui);
        if let Some(item) = self.paper_up() {
            self.hold_up(ui, v, item);
            return;
        }
        let u = ui.u;
        let foot = self.foot(ui, false);
        let over = self.seen >= self.night.moments.len();
        // What was said last, what you made of it, and what that did.
        let (top, room) = (v.hands + 12.0 * ui.fit, foot - v.hands - 14.0 * ui.fit);
        let last = self.seen.min(self.night.moments.len() - 1);
        let said = |i: &usize| matches!(self.night.moments[*i].what, Event::Said { .. });
        let first = (0..=last).rev().find(said).unwrap_or(0);
        let wide = ui.c.w - 2.0 * (MARK * u + 26.0 * ui.fit);
        let wide = wide.min(1240.0 * u);
        let mut captions: Vec<Caption> = vec![];
        let mut h = 0.0;
        for i in (first..=last).rev() {
            let Some(c) = self.caption(ui, i, wide, room) else { continue };
            let more = c.words.h + if captions.is_empty() { 0.0 } else { 5.0 * u };
            if h + more > room && !captions.is_empty() {
                break;
            }
            h += more;
            captions.push(c);
        }
        let mut y = top;
        for c in captions.iter().rev() {
            self.print(ui, c, y);
            y += c.words.h + 5.0 * u;
        }
        if over && self.night.over() {
            let size = (ui.u, ui.fit * 1.3);
            ui.u = size.0.min(size.1);
            let u = ui.u;
            let b = Rect::new((ui.c.w - 270.0 * u) * 0.5, ui.c.h - 50.0 * u, 270.0 * u, 42.0 * u);
            if ui.button(id(&[9]), b, "The night is over", "Enter", true) || ui.go() {
                *leave = Leave::Ended;
            }
            ui.u = size.0;
        }
    }

    /// The last line of the page: the clock and the light, and the buttons that are always there.
    /// Returns where it begins.
    fn foot(&mut self, ui: &mut Ui, tall: bool) -> f32 {
        let size = ui.u;
        // Set apart from the text, so that large text has the room it needs.
        ui.u = size.min(ui.fit * 1.3);
        let (w, h, u) = (ui.c.w, ui.c.h, ui.u);
        let middle = h - 28.0 * u;
        self.clock_and_light(ui, 30.0 * u, middle);
        self.always(ui, w - 22.0 * u, middle);
        ui.u = size;
        h - if tall { 58.0 } else { 46.0 } * u
    }

    /// A paper that has just been put on the table, between the two of them, until you put it down.
    fn hold_up(&mut self, ui: &mut Ui, v: &View, item: usize) {
        let size = ui.u;
        let (w, h) = (ui.c.w, ui.c.h);
        let foot = self.foot(ui, true);
        // The gap between the two faces, a little right of the middle.
        let p = v.picture;
        let middle = p.x + p.w * 0.5 + p.h * 0.035;
        let (top, room) = (p.h * 0.05, foot - p.h * 0.05 - 14.0 * ui.fit);
        // A whole sheet if possible, that hides neither a face nor a hand; more of it only for a long text.
        let mut found = (0.0, 0.0, 0.0);
        let narrow = [1.4, 1.25, 1.1, 1.0, 0.9].into_iter().flat_map(|k| [1.0, 0.6, 0.0].map(|shape| (k, 0.53, shape)));
        let wide = [0.9, 0.8, 0.7, 0.62, 0.55].into_iter().flat_map(|k| [0.64, 0.76, 0.92, 1.1].map(|w| (k, w, 0.0)));
        for (k, wide, shape) in narrow.chain(wide) {
            ui.u = size * k;
            let wide = (p.h * wide).min(w * 0.9);
            let tall = crate::sheets::slip(ui, &self.night, item, 0.0, None, wide, 0.0, shape);
            found = (wide, tall, shape);
            if tall <= room {
                break;
            }
        }
        let x = (middle - found.0 * 0.5).min(w - found.0 - 20.0 * ui.fit).max(20.0 * ui.fit);
        let y = top + (room - found.1).max(0.0) * 0.4;
        crate::sheets::slip(ui, &self.night, item, x, Some(y), found.0, crate::sheets::lie(item), found.2);
        ui.u = size.min(ui.fit * 1.3);
        let u = ui.u;
        // Any click puts it down; this says so.
        ui.button(
            id(&[8]),
            Rect::new((w - 230.0 * u) * 0.5, h - 50.0 * u, 230.0 * u, 42.0 * u),
            "Go on",
            "Enter",
            true,
        );
        ui.u = size;
    }

    // ---- your turn ---------------------------------------------------------------

    fn your_turn(&mut self, ui: &mut Ui, v: &View, leave: &mut Leave) {
        let cur = self.night.current.clone().unwrap();
        let size = ui.u;
        self.choose_with_keys(ui, &cur);
        let foot_h = 58.0 * size.min(ui.fit * 1.3);
        let bottom = ui.c.h - foot_h;
        // As large as it can be without touching the faces.
        let (t, k) = self.fit_turn(ui, &cur, bottom - v.faces);
        ui.u = size * k;
        let u = ui.u;
        // It comes up quickly, once, carrying the line that was just said.
        let eased = 1.0 - (1.0 - if t.cards > 0.0 { self.rise * 5.0 } else { self.rise }.min(1.0)).powi(3);
        // The ink never begins below the hands, and a short line stays where it was said.
        let rest = (bottom - t.h).min(v.hands + 12.0 * ui.fit - 14.0 * u);
        let y0 = rest + (v.hands - rest).max(0.0) * (1.0 - eased);
        let ground = Rect::new(-30.0 * u, y0, ui.c.w + 60.0 * u, ui.c.h - y0 + 30.0 * u);
        if t.cards == 0.0 {
            ui.c.cut(ground, ink::INK, 4.0 * ui.fit, 46.0 * ui.fit, 5);
        } else {
            let y = (y0 + t.cards * 0.62).min(v.hands + 5.0 * ui.fit);
            ui.c.cut(Rect { y, h: ui.c.h - y + 30.0 * u, ..ground }, ink::INK, 4.0 * ui.fit, 46.0 * ui.fit, 5);
        }
        ui.c.push_clip(Rect::new(0.0, 0.0, ui.c.w, bottom + 0.5));
        self.draw_turn(ui, &cur, &t, y0);
        ui.c.pop_clip();
        ui.u = size;
        self.foot(ui, true);
        self.say_it(ui, &cur, leave);
    }

    /// Everything for your turn, as large as it can be in this much height, and how large that is.
    fn fit_turn(&self, ui: &mut Ui, cur: &Current, limit: f32) -> (Turn, f32) {
        let size = ui.u;
        // The two sentences give way first, so that the choices stay as large as they can.
        const SIZES: [(f32, f32); 14] = [
            (1.0, 1.0),
            (1.0, 0.93),
            (1.0, 0.86),
            (1.0, 0.8),
            (0.95, 0.8),
            (0.9, 0.8),
            (0.85, 0.8),
            (0.8, 0.8),
            (0.75, 0.8),
            (0.7, 0.8),
            (0.65, 0.8),
            (0.6, 0.8),
            (0.55, 0.8),
            (0.5, 0.8),
        ];
        // Letters never grow back while you choose.
        let key = [cur.moment, ui.c.w.to_bits(), ui.c.h.to_bits(), size.to_bits(), limit.to_bits()];
        let known = self.fitted.get();
        let mut at = if known.0 == key { known.1 } else { 0 };
        loop {
            let (k, large) = SIZES[at];
            ui.u = size * k;
            let t = self.measure(ui, cur, CAPTION * large, k);
            if t.h <= limit || at + 1 == SIZES.len() {
                self.fitted.set((key, at));
                ui.u = size;
                return (t, k);
            }
            at += 1;
        }
    }

    /// The same without a picture, for lines that are too long to have all their choices side by side.
    /// Returns how tall it is.
    pub(crate) fn turn_on_ink(&mut self, ui: &mut Ui, cur: &Current, limit: f32, leave: &mut Leave) -> f32 {
        let size = ui.u;
        let bottom = ui.c.h - 58.0 * size.min(ui.fit * 1.3);
        let (t, k) = self.fit_turn(ui, cur, limit - (ui.c.h - bottom) - 12.0 * ui.fit);
        ui.u = size * k;
        let y0 = bottom - t.h;
        let top = y0 - 12.0 * ui.fit;
        ui.c.fill(Rect::new(0.0, top, ui.c.w, ui.c.h - top), ink::INK);
        ui.rule(20.0 * ui.fit, ui.c.w - 20.0 * ui.fit, top + 2.0 * ui.fit, 3.0 * ui.fit, language(cur.by), 13);
        self.draw_turn(ui, cur, &t, y0);
        ui.u = size;
        self.say_it(ui, cur, leave);
        ui.c.h - top
    }

    fn margin(ui: &Ui) -> f32 {
        44.0 * ui.fit
    }

    fn measure(&self, ui: &mut Ui, cur: &Current, large: f32, k: f32) -> Turn {
        let u = ui.u;
        let margin = Self::margin(ui);
        // Smaller letters may run a little further across a wide window.
        let more = u / k.sqrt();
        let wide = (ui.c.w - 2.0 * margin).min(1500.0 * more);
        let caption_w = (ui.c.w - 2.0 * (MARK * u + 26.0 * ui.fit)).min(1240.0 * more);
        let pieces: Vec<Option<&Live>> = cur.pieces.iter().map(|p| p.text.as_ref()).collect();
        let line = Caption {
            words: self.line(ui, cur.by, &pieces, large, caption_w, cur.replies.is_empty()),
            side: side(cur.by),
            mark: Some(language(cur.by)),
            size: large,
            times: None,
        };
        let mut h = 14.0 * u;
        // When a lie is caught, the game shows what caught it.
        let mut cards = 0.0;
        if let Some(a) = self.night.accusations.iter().find(|a| a.moment == cur.moment) {
            let (a, b) = self.night.cards(a.by, &a.clash);
            cards = crate::sheets::evidence(ui, &a, &b, 0.0, None, wide, large * EVIDENCE, 1.0) + 20.0 * u;
            h = cards;
        }
        h += line.words.h + 14.0 * u;

        // The choices of the piece in question. The room they take is the same for every piece, so
        // that nothing moves when you go from one to the next.
        let stops = self.stops(cur);
        let lit = if cur.replies.is_empty() { language(cur.by.other()) } else { language(cur.by) };
        let lay = |ui: &Ui, stop: usize, columns: usize| -> Vec<(Opt, Layout)> {
            let w = Self::column(wide, columns, u) - LEAD * u;
            let options = self.options(cur, stop);
            let lit = if stop >= cur.pieces.len() { language(cur.by) } else { lit };
            options
                .into_iter()
                .map(|o| {
                    let quiet = o.does == Does::Quiet(None);
                    let own = matches!(o.does, Does::Pick(Pick::AsIs | Pick::Omit)) || quiet;
                    let s = ui.style(if own { ITALIC } else { SERIF }, 20.0, if o.chosen { lit } else { ink::PLAIN });
                    let mut spans =
                        if own { vec![Span::new(&o.words, s)] } else { with_names(&self.night, &o.words, s) };
                    let t = ui.style(ITALIC, 15.0, ink::QUIET);
                    if !o.tag.is_empty() {
                        spans.push(Span::new("  ", t));
                        spans.push(Span::new(o.tag, t));
                    }
                    let l = ui.lay(&spans, w, 1.24);
                    (o, l)
                })
                .collect()
        };
        let mut best = (f32::MAX, 1);
        for columns in 1..=3 {
            let mut worst = 0.0f32;
            for stop in 0..stops {
                let v = lay(ui, stop, columns);
                let broken: usize = v.iter().map(|(_, l)| l.broken).sum();
                let heights: Vec<f32> = v.iter().map(|(_, l)| l.h + ROW * u).collect();
                worst = worst.max(in_columns(&heights, columns).1 + broken as f32 * 1e4);
            }
            // Another column has to earn its place.
            if worst < best.0 - 4.0 * u {
                best = (worst, columns);
            }
        }
        let (options_h, columns) = best;
        let options = lay(ui, self.focus.min(stops - 1), columns);
        h += options_h + 12.0 * u;

        let mut out = Turn {
            wide,
            line,
            cards,
            columns,
            options,
            options_h,
            said: None,
            under: None,
            said_h: 0.0,
            note: Layout::default(),
            note_h: 0.0,
            h,
        };
        if !cur.replies.is_empty() {
            return out;
        }

        // The whole sentence. Room is kept for the longest it could become.
        let other = cur.by.other();
        let sentence = |ui: &Ui, text: &str| {
            let s = ui.style(FELL_ITALIC, large, language(other));
            ui.lay(&with_names(&self.night, text, s), caption_w, 1.24)
        };
        let told = self.told(cur);
        let text = joined(&told);
        let words = if text.is_empty() {
            ui.lay(
                &[Span::new("You say nothing at all.", ui.style(FELL_ITALIC, large * 0.9, ink::PLAIN))],
                caption_w,
                1.24,
            )
        } else {
            sentence(ui, &text)
        };
        let longest: Vec<&Live> = cur
            .pieces
            .iter()
            .filter_map(|p| p.picks().into_iter().filter_map(|k| p.get(k)).max_by_key(|l| l.words.len()))
            .collect();
        out.said_h = words.h.max(sentence(ui, &joined(&longest)).h);
        let mark = (!text.is_empty()).then_some(language(other));
        out.said = Some(Caption { words, side: side(other), mark, size: large, times: None });
        if !cur.quiet.is_empty() {
            let tallest =
                cur.quiet.iter().map(|q| self.under(ui, cur, q, caption_w, large).words.h).fold(0.0, f32::max);
            out.under = self.quiet.map(|q| self.under(ui, cur, &cur.quiet[q as usize], caption_w, large));
            out.said_h += tallest + 2.0 * u;
        }

        // What everybody heard anyway. Before the first answer, how this works.
        let soft = ui.style(ITALIC, 17.0, ink::PLAIN);
        let mut note = self.carries(cur, &told);
        if note.is_empty() {
            note = self.tip(cur).to_string();
        }
        out.note = ui.lay(&[Span::new(&note, soft)], caption_w, 1.24);
        // Whether there could be one, or some other choice would bring one.
        let world = &self.night.script().world;
        let any = cur
            .pieces
            .iter()
            .flat_map(|p| p.picks().into_iter().filter_map(|k| p.get(k)))
            .any(|l| !world.names_in(&l.words).is_empty());
        let one = ui.lay(&[Span::new("X", soft)], caption_w, 1.24).h;
        out.note_h = if any || !note.is_empty() { out.note.h.max(one) + 4.0 * u } else { 0.0 };
        out.h += out.said_h + out.note_h + 8.0 * u;
        out
    }

    /// What you say to the speaker under your breath, below the sentence.
    fn under(&self, ui: &Ui, cur: &Current, q: &Live, w: f32, large: f32) -> Caption {
        let size = large * 0.84;
        let s = ui.style(FELL_ITALIC, size, language(cur.by));
        let words = ui.lay(&with_names(&self.night, &q.words, s), w, 1.24);
        Caption { words, side: side(cur.by), mark: Some(language(cur.by)), size, times: None }
    }

    /// Said once, when it is first needed.
    fn tip(&self, cur: &Current) -> &'static str {
        let world = &self.night.script().world;
        let named = |l: &Live| !world.names_in(&l.words).is_empty();
        let has = |m: &Moment| matches!(&m.what, Event::Said { pieces, .. } if pieces.iter().any(named));
        if self.night.turn == 0 {
            return "Choose what each piece becomes, with the mouse or the arrow keys. Then say it.";
        }
        let before = self.night.moments[..cur.moment as usize].iter().any(has);
        if !before && cur.pieces.iter().filter_map(|p| p.text.as_ref()).any(named) {
            return "Underlined names are heard by everyone, whatever you say.";
        }
        if self.night.turn == 1 {
            return "Everyone can hear how long you talk, too.";
        }
        ""
    }

    fn column(wide: f32, columns: usize, u: f32) -> f32 {
        (wide - GAP * u * (columns - 1) as f32) / columns as f32
    }

    fn draw_turn(&mut self, ui: &mut Ui, cur: &Current, t: &Turn, y0: f32) {
        let u = ui.u;
        let wide = t.wide;
        let left = (ui.c.w - wide) * 0.5;
        let mut y = y0 + if t.cards > 0.0 { t.cards } else { 14.0 * u };
        if let Some(a) = self.night.accusations.iter().find(|a| a.moment == cur.moment) {
            let (a, b) = self.night.cards(a.by, &a.clash);
            crate::sheets::evidence(ui, &a, &b, left, Some(y0), wide, t.line.size * EVIDENCE, self.rise);
        }

        let x = self.print(ui, &t.line, y);
        let stops = self.stops(cur);
        if cur.replies.is_empty() && stops > 1 {
            self.pieces(ui, cur, &t.line, x, y, stops);
        }
        y += t.line.words.h + 14.0 * u;

        // Down one column and then the next.
        let col = Self::column(wide, t.columns, u);
        let heights: Vec<f32> = t.options.iter().map(|(_, l)| l.h + ROW * u).collect();
        let (place, _) = in_columns(&heights, t.columns);
        let used = place.iter().map(|p| p.0 + 1).max().unwrap_or(1);
        let widest = t.options.iter().map(|(_, l)| l.w).fold(0.0, f32::max) + LEAD * u;
        // Short choices stand together in the middle and not far apart.
        let step = (col + GAP * u).min(widest + GAP * 1.6 * u);
        let x0 = left + (wide - step * used as f32 + (step - widest).min(GAP * 1.6 * u)) * 0.5;
        let mut hit = None;
        for (i, ((o, l), (c, dy))) in t.options.iter().zip(&place).enumerate() {
            let r = Rect::new(x0 + *c as f32 * step, y + dy, widest.min(col), heights[i]);
            let hot = ui.over(r) && !o.chosen;
            let k = ui.warmth(id(&[20, cur.moment as u64, self.focus as u64, i as u64]), hot);
            let (tx, ty) = (r.x + LEAD * u, r.y + ROW * 0.5 * u);
            let middle = ty + l.rows[0].base - 6.0 * u;
            if o.chosen {
                let c = l.glyphs.first().map_or(ink::PLAIN, |g| g.color);
                ui.c.gouge((tx - 7.0 * u, middle), (tx - 31.0 * u, middle), 5.5 * u, (0.04, 0.8), c, 91);
            } else {
                let s = ui.style(SERIF, 14.0, ink::QUIET);
                let n = ui.lay(&[Span::new(&(i + 1).to_string(), s)], 90.0 * u, 1.24);
                ui.c.text(&n, tx - 14.0 * u - n.w, ty + l.rows[0].base - n.rows[0].base);
            }
            ui.c.text(l, tx, ty);
            if k > 0.0 {
                let y = ty + l.rows.last().unwrap().base + 6.5 * u;
                let c = ink::PLAIN.alpha(k);
                ui.rule(tx - 2.0 * u, tx + l.rows.last().unwrap().w + 4.0 * u, y, 2.0 * u, c, i as u32);
            }
            // Not while it is still below the window, coming up.
            if r.bottom() <= ui.c.h && ui.clicked(r) {
                hit = Some(o.does);
            }
        }
        if let Some(does) = hit {
            self.take(self.focus, does);
        }
        y += t.options_h + 12.0 * u;

        if let Some(said) = &t.said {
            self.print(ui, said, y);
            if let Some(under) = &t.under {
                self.print(ui, under, y + said.words.h + 2.0 * u);
            }
            y += t.said_h + 4.0 * u;
            // Under the sentence it belongs to.
            let l = &t.note;
            let edge = 26.0 * ui.fit;
            let x = ((ui.c.w - l.w) * 0.5 + said.side * 70.0 * u).min(ui.c.w - edge - l.w).max(edge);
            ui.c.text(l, x, y);
        }
    }

    /// The marks on the line itself: which piece is being worked on, and that the others can be.
    fn pieces(&mut self, ui: &mut Ui, cur: &Current, line: &Caption, x: f32, y: f32, stops: usize) {
        let u = ui.u;
        let l = &line.words;
        for stop in 0..stops {
            let boxes: Vec<Mark> = l.boxes(stop as u32 + 1).copied().collect();
            // Names inside a piece are boxes of their own; one stroke goes under each line of it.
            let mut lines: Vec<Rect> = vec![];
            for m in &boxes {
                let r = Rect::new(x + m.x, y + m.y, m.w, m.h);
                match lines.last_mut() {
                    Some(o) if (o.y - r.y).abs() < 1.0 => o.w = r.right() - o.x,
                    _ => lines.push(r),
                }
            }
            let hot = lines.iter().any(|r| ui.over(r.grow(4.0 * u)));
            let k = ui.warmth(id(&[21, cur.moment as u64, stop as u64]), hot && stop != self.focus);
            let on = stop == self.focus;
            for (i, r) in lines.iter().enumerate() {
                let c = if stop >= cur.pieces.len() || cur.pieces[stop].text.is_none() {
                    ink::PLAIN
                } else {
                    language(cur.by)
                };
                let yy = y + boxes.iter().find(|m| (y + m.y - r.y).abs() < 1.0).unwrap().base + line.size * 0.31 * u;
                let seed = stop as u32 * 7 + i as u32;
                if on {
                    ui.rule(r.x - 4.0 * u, r.right() + 5.0 * u, yy, 4.6 * u, c, seed);
                } else if k > 0.0 {
                    ui.rule(r.x, r.right(), yy, 2.2 * u, c.alpha(k), seed);
                }
                let mut hit = r.grow(2.0 * u);
                hit.x -= 5.0 * u;
                hit.w += 10.0 * u;
                if ui.clicked(hit) {
                    self.focus = stop;
                }
            }
        }
        // A small cut between two pieces on the same line.
        let marks: Vec<&Mark> = l.marks.iter().filter(|m| m.tag > 0).collect();
        for w in marks.windows(2) {
            if w[0].tag != w[1].tag && w[0].y == w[1].y {
                let at = x + (w[0].x + w[0].w + w[1].x) * 0.5;
                let base = y + w[0].base;
                ui.c.gouge(
                    (at + 4.0 * u, base - 17.0 * u),
                    (at - 5.0 * u, base + 5.0 * u),
                    2.4 * u,
                    (0.1, 0.6),
                    ink::QUIET,
                    w[0].tag + 30,
                );
            }
        }
    }

    /// How long it takes, and the button.
    fn say_it(&mut self, ui: &mut Ui, cur: &Current, leave: &mut Leave) {
        let size = ui.u;
        ui.u = size.min(ui.fit * 1.3);
        let (w, u) = (ui.c.w, ui.u);
        let (middle, bw) = (ui.c.h - 28.0 * u, 190.0 * u);
        let (label, ready, to) = if cur.replies.is_empty() {
            let nothing = self.told(cur).is_empty();
            (if nothing { "Say nothing" } else { "Say it" }, true, cur.by.other())
        } else {
            ("Say it", self.reply.is_some(), cur.by)
        };
        let mut x = (w - bw) * 0.5;
        if cur.replies.is_empty() {
            // Beside each other in the middle.
            let lengths = 206.0 * u;
            x = (w - bw - lengths - 26.0 * u) * 0.5;
            self.lengths(ui, cur, x, middle);
            x += lengths + 26.0 * u;
        }
        let b = Rect::new(x, middle - 21.0 * u, bw, 42.0 * u);
        ui.ground.block = language(to);
        let hit = ui.button(id(&[if cur.replies.is_empty() { 40 } else { 41 }]), b, label, "Enter", ready);
        ui.ground = Ground::INK;
        ui.u = size;
        if ready && (hit || ui.go()) && self.speak() {
            *leave = Leave::Spoke;
        }
    }
}

/// Room for the number or the mark in front of a choice, between two rows, and between two columns.
const LEAD: f32 = 36.0;
const ROW: f32 = 9.0;
const GAP: f32 = 34.0;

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
}
