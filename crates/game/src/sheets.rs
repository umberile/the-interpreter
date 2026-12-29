//! What can be opened over the night: your notebook, the papers, the menu. And papers themselves,
//! wherever they lie.

use crate::play::*;
use crate::save::Look;
use crate::ui::*;
use interp_gfx::*;
use interp_sim::trace::clock_text;
use interp_sim::*;
use std::rc::Rc;

/// One exchange in the notebook: what was said, what you made of it and how it was taken.
pub struct Entry {
    clock: i32,
    taped: bool,
    rows: Vec<Row>,
    h: f32,
}

/// What stands beside each other, his side first.
pub struct Row {
    sides: [Option<Layout>; 2],
    /// On this side you made something of it.
    yours: Option<usize>,
}

/// Which page of the notebook belongs to whom.
fn page_of(who: Who) -> usize {
    (who == Who::Inspector) as usize
}

pub const FILTERS: [&str; 3] = ["Everything", "What I changed", "What is on tape"];

impl Play {
    pub(crate) fn open_sheet(&mut self, ui: &mut Ui) -> Leave {
        let mut leave = Leave::Stay;
        let mut close = ui.key(Key::Escape);
        match self.sheet {
            Sheet::Notebook => close |= self.notebook(ui) || ui.key(Key::Char('n')) || ui.key(Key::Tab),
            Sheet::Folder => close |= self.papers(ui) || ui.key(Key::Char('f')),
            Sheet::Menu => close |= self.menu(ui, &mut leave),
            Sheet::None => {}
        }
        if close {
            self.close();
        }
        leave
    }

    fn menu(&mut self, ui: &mut Ui, leave: &mut Leave) -> bool {
        if self.look == Look::Room {
            crate::room::foot_of_ink(ui);
        }
        let (w, h) = (ui.c.w, ui.c.h);
        ui.u = ui.small();
        let u = ui.u;
        // Between the two of them, if there is room.
        let mut middle = w * 0.5;
        let (note, c) = match &self.trouble {
            None => ("The night is saved after everything you say.".to_string(), ink::SOFT),
            Some(why) => (format!("The night could not be saved. {} You can go on.", in_words(why)), ink::WRONG),
        };
        let margin = 48.0 * ui.fit;
        let note = &[Span::new(&note, ui.style(ITALIC, 15.0, c))];
        let note = layout(ui.fonts, note, 470.0 * u - 2.0 * margin, 1.36, Align::Center);
        let tall = 341.0 * u + note.h + 2.0 * margin;
        let mut y = (h - tall) * 0.5;
        if self.look == Look::Room {
            middle += h * 0.03;
            // Or below them.
            let v = crate::room::View::of(w, h, ui.text);
            y = y.max((v.faces + 6.0 * ui.fit).min(h - tall - 14.0 * ui.fit));
        }
        let r = Rect::new(middle - 235.0 * u, y, 470.0 * u, tall);
        let r = ui.page(r, 301);
        let s = ui.style(FELL, 38.0, ink::TYPE);
        ui.text_center("The night waits", s, r.x, r.y - 4.0 * u, r.w);
        ui.flourish(middle, r.y + 62.0 * u, 17.0 * u, ink::AMBER);
        ui.begin_menu(self.cursor);
        let b = |i: f32| Rect::new(r.x + 38.0 * u, r.y + (100.0 + i * 60.0) * u, r.w - 76.0 * u, 48.0 * u);
        let close = ui.button(id(&[60]), b(0.0), "Go on", "Esc", true);
        if ui.button(id(&[64]), b(1.0), "Settings", "", false) {
            *leave = Leave::Settings;
        }
        if ui.button(id(&[61]), b(2.0), "Leave for now", "", false) {
            *leave = Leave::Title;
        }
        if ui.button(id(&[62]), b(3.0), "Quit the game", "", false) {
            *leave = Leave::Quit;
        }
        self.cursor = ui.end_menu();
        ui.c.text(&note, r.x, r.y + 341.0 * u);
        close
    }

    /// Everything on the table, as many side by side as fit. Returns true to close.
    fn papers(&mut self, ui: &mut Ui) -> bool {
        let size = ui.u;
        let (w, h) = (ui.c.w, ui.c.h);
        let mut items: Vec<usize> = vec![];
        for i in self.shown_items() {
            if !items.contains(&i) {
                items.push(i);
            }
        }
        // The table, in long cuts along the grain.
        for i in 0..11u32 {
            let y = h * (0.06 + 0.088 * i as f32);
            let from = w * [0.02, 0.31, 0.12, 0.55, 0.05, 0.42, 0.2, 0.63, 0.08, 0.36, 0.5][i as usize];
            let long = w * [0.34, 0.5, 0.28, 0.4, 0.45, 0.3, 0.52, 0.33, 0.38, 0.55, 0.27][i as usize];
            ui.c.gouge((from, y), (from + long, y + 6.0 * ui.fit), 4.0 * ui.fit, (0.3, 0.6), ink::DARK_WOOD, 470 + i);
        }
        let (gap, edge) = (48.0 * ui.fit, 50.0 * ui.fit);
        let (top, room) = (34.0 * ui.fit, h - 34.0 * ui.fit - 84.0 * ui.small());
        // Pages of columns of papers, never cut.
        let mut lay = |k: f32, shape: f32| -> (Vec<Vec<(usize, Rect)>>, bool) {
            ui.u = size * k;
            let columns =
                (((w - 2.0 * edge + gap) / (430.0 * ui.u + gap)) as usize).clamp(1, 3).min(items.len().max(1));
            let col = ((w - 2.0 * edge + gap) / columns as f32 - gap).min(560.0 * ui.u);
            let mut pages = vec![vec![]];
            let (mut c, mut y, mut fits) = (0, 0.0, true);
            for i in &items {
                let tall = slip(ui, &self.night, *i, 0.0, None, col, 0.0, shape);
                fits &= tall <= room;
                if y > 0.0 && y + tall > room {
                    c += 1;
                    y = 0.0;
                }
                if c == columns {
                    pages.push(vec![]);
                    c = 0;
                }
                pages.last_mut().unwrap().push((*i, Rect::new(c as f32 * (col + gap), y, col, tall)));
                y += tall + 40.0 * ui.fit;
            }
            (pages, fits)
        };
        let mut found = (vec![], 0.0);
        for (k, shape) in
            [(1.0, 1.0), (1.0, 0.7), (1.0, 0.0), (0.9, 0.0), (0.8, 0.0), (0.7, 0.0), (0.62, 0.0), (0.55, 0.0)]
        {
            let (p, fits) = lay(k, shape);
            found = (p, shape);
            if fits {
                break;
            }
        }
        let (pages, shape) = found;
        // The newest page is the one that opens.
        self.turn_pages(ui, pages.len());
        let page = &pages[pages.len() - 1 - self.page];
        let wide = page.iter().map(|(_, r)| r.right()).fold(0.0, f32::max);
        for (i, r) in page {
            // Each column stands in the middle of the table.
            let tall = page.iter().filter(|(_, o)| o.x == r.x).map(|(_, o)| o.bottom()).fold(0.0, f32::max);
            let y = top + r.y + (room - tall).max(0.0) * 0.45;
            slip(ui, &self.night, *i, r.x + (w - wide) * 0.5, Some(y), r.w, lie(*i), shape);
        }
        ui.u = ui.small();
        let close = self.page_foot(ui, h - 34.0 * ui.u, 40.0 * ui.fit, w - 40.0 * ui.fit, pages.len(), "F");
        ui.u = size;
        close
    }

    /// Keys and wheel that turn pages. `page` counts backwards from the newest.
    fn turn_pages(&mut self, ui: &Ui, pages: usize) {
        let back = ui.key(Key::Left) || ui.key(Key::PageUp) || ui.key(Key::Up) || ui.input.wheel >= 0.5;
        let on = ui.key(Key::Right) || ui.key(Key::PageDown) || ui.key(Key::Down) || ui.input.wheel <= -0.5;
        self.page = (self.page + back as usize).min(pages.max(1) - 1);
        self.page = self.page.saturating_sub(on as usize);
    }

    /// Earlier, later, and close. Returns true to close.
    fn page_foot(&mut self, ui: &mut Ui, middle: f32, left: f32, right: f32, pages: usize, key: &str) -> bool {
        let u = ui.u;
        let bh = 42.0 * u;
        let b = |x: f32, w: f32| Rect::new(x, middle - bh * 0.5, w * u, bh);
        if self.page + 1 < pages && ui.button(id(&[65]), b(left, 150.0), "Earlier", "\u{2190}", false) {
            self.page += 1;
        }
        let later = left + 166.0 * u;
        if self.page > 0 && ui.button(id(&[66]), b(later, 150.0), "Later", "\u{2192}", false) {
            self.page -= 1;
        }
        ui.button(id(&[63]), b(right - 150.0 * u, 150.0), "Close", key, true) || ui.go()
    }

    // ---- the notebook ------------------------------------------------------------

    /// What each of them has said and been told: his column is what he knows, hers what she knows.
    /// Returns true to close.
    fn notebook(&mut self, ui: &mut Ui) -> bool {
        let size = ui.u;
        let (w, h) = (ui.c.w, ui.c.h);
        let fu = ui.small();
        let r = Rect::new(22.0 * ui.fit, 16.0 * ui.fit, w - 44.0 * ui.fit, h - 16.0 * ui.fit - 66.0 * fu);
        let r = Rect { w: r.w.min(1720.0 * ui.fit), x: (w - r.w.min(1720.0 * ui.fit)) * 0.5, ..r };
        if let Some(i) = ui.number(3) {
            (self.filter, self.page) = (i, 0);
        }

        // Two open pages, and the thread that holds them together.
        let f = ui.fit;
        ui.c.cut(r.grow(3.0 * f), ink::INK, 1.5 * f, 20.0 * f, 407);
        ui.c.cut(Rect { w: r.w * 0.5, ..r }, ink::PAPER, 1.8 * f, 21.0 * f, 401);
        ui.c.cut(Rect { w: r.w * 0.5, x: r.x + r.w * 0.5, ..r }, ink::PAPER, 1.8 * f, 21.0 * f, 402);
        let spine = r.x + r.w * 0.5;
        ui.c.gouge((spine, r.y), (spine, r.bottom()), 3.0 * f, (0.01, 0.01), ink::TYPE, 403);
        for i in 0..5 {
            let y = r.y + r.h * (0.1 + 0.2 * i as f32);
            ui.c.gouge((spine, y - 13.0 * f), (spine, y + 13.0 * f), 5.0 * f, (0.15, 0.15), ink::TYPE, 410 + i);
        }
        ui.ground = Ground::PAPER;

        // His side of the table on the left, hers on the right.
        let pad = 30.0 * f;
        let time = 66.0 * fu;
        let gutter = 26.0 * f;
        let his = Rect::new(r.x + pad + time, r.y, spine - gutter - r.x - pad - time, r.h);
        let hers = Rect::new(spine + gutter + 6.0 * f, r.y, r.right() - pad - spine - gutter - 6.0 * f, r.h);
        ui.u = fu;
        let u = ui.u;
        for (t, x, c) in
            [("What he said, what I told him", his.x, ink::HIS), ("What she said, what I told her", hers.x, ink::HERS)]
        {
            let s = ui.style(HAND, 21.0, c);
            ui.text(t, s, x, r.y + 14.0 * f, his.w);
        }
        let head = r.y + 14.0 * f + 32.0 * u;
        ui.rule(r.x + pad, spine - gutter, head, 1.8 * f, ink::SOFT, 404);
        ui.rule(hers.x, r.right() - pad, head, 1.8 * f, ink::SOFT, 405);

        let (top, room) = (head + 7.0 * f, r.bottom() - 14.0 * f - head - 7.0 * f);
        // A whole night takes a while to lay out, and it only changes when something is added to it.
        let col = his.w.min(hers.w) - 12.0 * f;
        let key = [
            self.so_far().len() as u32,
            self.night.choices.len() as u32,
            self.filter as u32,
            size.to_bits(),
            col.to_bits(),
            room.to_bits(),
        ];
        if self.notes.as_ref().is_none_or(|n| n.0 != key) {
            let mut entries = vec![];
            for k in [1.0, 0.92, 0.84, 0.76, 0.68, 0.6, 0.52] {
                ui.u = size * k;
                entries = self.entries(ui, col);
                if entries.iter().all(|e| e.h <= room) {
                    break;
                }
            }
            self.notes = Some((key, Rc::new(entries)));
        }
        let entries = self.notes.as_ref().unwrap().1.clone();
        // Whole entries on every page, the newest at the end of the last one.
        let mut pages: Vec<(usize, usize)> = vec![];
        let mut end = entries.len();
        while end > 0 {
            let mut sum = 0.0;
            let from = (0..end)
                .rev()
                .take_while(|i| {
                    sum += entries[*i].h;
                    sum <= room || *i == end - 1
                })
                .last()
                .unwrap();
            pages.push((from, end));
            end = from;
        }
        self.turn_pages(ui, pages.len());
        ui.u = fu;
        if entries.is_empty() {
            let t = ["Nothing yet.", "Nothing. Everything as it was said.", "Nothing."][self.filter];
            let s = ui.style(HAND, 22.0, ink::SOFT);
            ui.text(t, s, his.x, top + 10.0 * f, his.w);
        }
        let mut y = top;
        for (n, e) in pages.get(self.page).map(|p| &entries[p.0..p.1]).unwrap_or(&[]).iter().enumerate() {
            if n > 0 {
                ui.rule(r.x + pad, spine - gutter, y, 1.2 * f, ink::FOLD, 420 + n as u32);
                ui.rule(hers.x, r.right() - pad, y, 1.2 * f, ink::FOLD, 440 + n as u32);
            }
            let s = ui.style(HAND, 17.0, ink::SOFT);
            ui.text(&clock_text(e.clock), s, r.x + pad, y + 8.0 * u, time);
            if e.taped {
                let d = 10.0 * u;
                ui.c.round(Rect::new(r.x + pad + 14.0 * u, y + 36.0 * u, d, d), ink::LIGHT, d * 0.5);
            }
            let k = size / fu;
            let mut yy = y + 7.0 * f;
            for (i, row) in e.rows.iter().enumerate() {
                for (side, x) in [his.x, hers.x].into_iter().enumerate() {
                    let Some(l) = &row.sides[side] else { continue };
                    ui.c.text(l, x + 8.0 * f, yy);
                    // The stroke in the margin: this is yours, not theirs.
                    if row.yours == Some(side) {
                        let x = x - 3.0 * f;
                        let seed = (n * 9 + i) as u32;
                        let (y0, y1) = (yy + 4.0 * f, yy + l.h - 3.0 * f);
                        ui.c.gouge((x, y0), (x, y1), 5.0 * f * k.min(1.4), (0.08, 0.2), ink::AMBER, seed);
                    }
                }
                yy += row.sides.iter().flatten().map(|l| l.h).fold(0.0, f32::max) + 2.0 * f;
            }
            y += e.h;
        }

        // Below the pages: which lines, and the way out.
        ui.ground = Ground::INK;
        let middle = h - 34.0 * fu;
        let mut x = w * 0.5 - 250.0 * u;
        for (i, t) in FILTERS.iter().enumerate() {
            let on = self.filter == i;
            let s = ui.style(SERIF, 17.0, if on { ink::PLAIN } else { ink::QUIET });
            let n = ui.style(SERIF, 14.0, ink::QUIET);
            let l = ui.lay(&[Span::new(&(i + 1).to_string(), n), Span::new("  ", n), Span::new(t, s)], 4000.0, 1.3);
            let b = Rect::new(x - 8.0 * u, middle - 18.0 * u, l.w + 16.0 * u, 36.0 * u);
            let k = ui.warmth(id(&[70, i as u64]), ui.over(b) || on);
            ui.c.text(&l, x, middle - l.h * 0.5);
            if k > 0.0 {
                ui.rule(x, x + l.w, middle + 14.0 * u, 2.4 * u, ink::PLAIN.alpha(k), i as u32);
            }
            if ui.clicked_as(id(&[70, i as u64]), b) {
                (self.filter, self.page) = (i, 0);
            }
            x += l.w + 34.0 * u;
        }
        let close = self.page_foot(ui, middle, r.x + 4.0 * f, r.right() - 4.0 * f, pages.len(), "N");
        ui.u = size;
        close
    }

    /// Everything that was said and done so far, exchange by exchange.
    fn entries(&self, ui: &Ui, col: f32) -> Vec<Entry> {
        const SIZE: f32 = 23.0;
        let f = ui.fit;
        let write = |lead: &str, t: &str, who: Who| {
            let mut spans = vec![Span::new(lead, ui.style(HAND, SIZE, ink::SOFT))];
            spans.extend(with_names(&self.night, t, ui.style(HAND, SIZE, on_paper(who))));
            ui.lay(&spans, col, 1.12)
        };
        let aside = |t: &str, c: Color| ui.lay(&[Span::new(t, ui.style(HAND, SIZE * 0.92, c))], col, 1.12);
        let on = |who: Who, l: Layout| {
            let mut sides = [None, None];
            sides[page_of(who)] = Some(l);
            Row { sides, yours: None }
        };
        let mut out: Vec<Entry> = vec![];
        // Whether the last exchange is one of those that are shown.
        let mut shown = false;
        for moment in self.so_far() {
            let mut rows = vec![];
            match &moment.what {
                Event::Told { of, to, picks, pieces: told, quiet } => {
                    let Event::Said { by, pieces, .. } = &self.night.moments[*of as usize].what else { continue };
                    let mut told = told.iter();
                    let mut orig = pieces.iter();
                    // Openings have no original, so walk the choices and pull from both sides.
                    let openings = self.openings(*of);
                    let mut lead = "I said: ";
                    for (k, p) in picks.iter().enumerate() {
                        let o = if openings.get(k) == Some(&true) { None } else { orig.next() };
                        let t = if *p == Pick::Omit { None } else { told.next() };
                        if o.is_none() && t.is_none() {
                            continue;
                        }
                        let mut row =
                            on(*to, t.map_or_else(|| aside("(left out)", ink::SOFT), |t| write(lead, &t.words, *to)));
                        if t.is_some() {
                            lead = "";
                        }
                        row.sides[page_of(*by)] = o.map(|o| write("", &o.words, *by));
                        row.yours = (*p != Pick::AsIs).then_some(page_of(*to));
                        rows.push(row);
                    }
                    if let Some(q) = quiet {
                        let mut row = on(*by, write("I said, under my breath: ", &q.words, *by));
                        row.yours = Some(page_of(*by));
                        rows.push(row);
                    }
                    shown = match self.filter {
                        1 => rows.iter().any(|r| r.yours.is_some()),
                        2 => moment.taped,
                        _ => true,
                    };
                }
                Event::Voice { of, to, words } => {
                    // Between the two of us. The other one heard nothing they could follow.
                    let Event::Said { by, pieces, .. } = &self.night.moments[*of as usize].what else { continue };
                    rows.push(on(*by, write("", &joined(&pieces.iter().collect::<Vec<_>>()), *by)));
                    rows.push(on(*to, write("I said: ", &words.words, *to)));
                    shown = self.filter == 0 || self.filter == 2 && moment.taped;
                }
                // How it was taken belongs to what was said before it.
                Event::Did { who, text, .. } if shown => rows.push(on(*who, aside(text, ink::SOFT))),
                Event::Silence { who } if shown => rows.push(on(*who, aside(&silence(*who), ink::SOFT))),
                Event::Tape(is_on) if shown || self.filter == 2 => {
                    rows.push(on(Who::Inspector, aside(click(*is_on), ink::WRONG)));
                }
                _ => {}
            }
            if rows.is_empty() || matches!(moment.what, Event::Told { .. } | Event::Voice { .. }) && !shown {
                continue;
            }
            let h = |r: &Row| r.sides.iter().flatten().map(|l| l.h).fold(0.0, f32::max) + 2.0 * f;
            let tall: f32 = rows.iter().map(h).sum();
            let of = match moment.what {
                Event::Told { of, .. } | Event::Voice { of, .. } => Some(of),
                _ => None,
            };
            match (of, out.last_mut()) {
                (None, Some(e)) if shown => {
                    e.rows.extend(rows);
                    e.h += tall;
                }
                _ => {
                    let clock = of.map_or(moment.clock, |m| self.night.moments[m as usize].clock);
                    let h = (tall + 14.0 * f).max(52.0 * ui.u.min(f * 1.3));
                    out.push(Entry { clock, taped: moment.taped, rows, h });
                }
            }
        }
        out
    }
}

// ---- papers ------------------------------------------------------------------------

/// How a paper came to be written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Make {
    Typed,
    /// A printed form, filled in by hand.
    Form,
    Written,
    Photograph,
}

/// The content does not say yet, so its title has to.
pub fn make(i: &Item) -> Make {
    let t = i.title.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if i.how == How::Picture {
        Make::Photograph
    } else if has(&["note", "slip", "diary", "postcard", "by hand"]) {
        Make::Written
    } else if has(&["receipt", "form", "register", "page", "ledger", "card", "pass", "certificate", "list"]) {
        Make::Form
    } else {
        Make::Typed
    }
}

/// How far from straight a paper lies, in radians: always the same for the same paper.
pub fn lie(item: usize) -> f32 {
    [-0.013, 0.010, -0.008, 0.015, -0.017, 0.007][item % 6]
}

/// What a paper with a word cut in two counts as when it is measured, so that nobody settles for it.
const BROKEN: f32 = 1e5;

/// A paper on the table. Measures when `y` is None. Returns how tall it is. `shape` is how much of a
/// whole sheet it is: 1 leaves it as tall as such a paper is, 0 cuts it off below the words.
#[allow(clippy::too_many_arguments)]
pub fn slip(ui: &mut Ui, night: &Night, item: usize, x: f32, y: Option<f32>, w: f32, turn: f32, shape: f32) -> f32 {
    let u = ui.u;
    let i = &night.script().items[item];
    let make = make(i);
    let photo = make == Make::Photograph;
    let pad = (30.0 * u).min(w * 0.09);
    // Room for the holes it hangs by in its file, and for the frame of a form.
    let (left, inner) = match make {
        Make::Typed => (pad + 16.0 * u, w - 2.0 * pad - 16.0 * u),
        Make::Form => (pad + 8.0 * u, w - 2.0 * pad - 16.0 * u),
        _ => (pad, w - 2.0 * pad),
    };
    let (title, from, body, ratio) = match make {
        Make::Typed => ((TYPED, 21.0), (TYPED, 15.0), (TYPED, 18.0), 1.12),
        Make::Form => ((FELL, 28.0), (FELL_ITALIC, 18.0), (SCRIPT, 24.0), 0.92),
        Make::Written => ((SCRIPT, 28.0), (SCRIPT, 19.0), (SCRIPT, 24.0), 0.8),
        Make::Photograph => ((FELL, 24.0), (FELL_ITALIC, 18.0), (FELL_ITALIC, 24.0), 0.84),
    };
    let style = |f: (FontId, f32), c: Color| Style::new(f.0, f.1 * u, c);
    let mut out: Vec<(Layout, f32)> = vec![];
    let mut lines: Vec<f32> = vec![];
    let mut h = pad * if make == Make::Form { 1.1 } else { 0.85 };
    let mut put = |ui: &Ui, t: &str, s: Style, leading: f32, align: Align, h: &mut f32| {
        let l = layout(ui.fonts, &[Span::new(t, s)], inner, leading, align);
        let at = *h;
        *h += l.h;
        let bases: Vec<f32> = l.rows.iter().map(|r| at + r.base).collect();
        out.push((l, at));
        bases
    };
    let align = if make == Make::Form { Align::Center } else { Align::Left };
    let head = capital(&i.title);
    if !photo {
        put(ui, &head, style(title, ink::TYPE), 1.2, align, &mut h);
        if !i.from.is_empty() {
            put(ui, &i.from, style(from, ink::SOFT), 1.25, align, &mut h);
        }
        if make != Make::Written {
            h += 8.0 * u;
            lines.push(h);
        }
        h += 14.0 * u;
    }
    let plate = h - 8.0 * u;
    let on_plate = if photo { ink::PAPER } else { ink::TYPE };
    if photo {
        h += 20.0 * u;
    }
    let step = body.1 * 1.3 * u;
    for e in &i.excerpts {
        let leading = if make == Make::Typed { 1.36 } else { 1.3 };
        let bases = put(ui, &e.words, style(body, on_plate), leading, Align::Left, &mut h);
        if matches!(make, Make::Form | Make::Written) {
            lines.extend(bases.iter().map(|b| b + 5.0 * u));
        }
        h += 8.0 * u;
    }
    let mut dark = 0.0;
    if photo {
        h += 14.0 * u;
        // The picture takes whatever a whole print would leave for it.
        let foot = 12.0 * u + 1.2 * title.1 * u + 1.25 * from.1 * u + pad * 0.75;
        h = h.max(w * ratio * shape - foot);
        dark = h - plate;
        h += 12.0 * u;
        put(ui, &head, style(title, ink::TYPE), 1.2, Align::Left, &mut h);
        if !i.from.is_empty() {
            put(ui, &i.from, style(from, ink::SOFT), 1.25, Align::Left, &mut h);
        }
    }
    h += pad * if make == Make::Form { 1.0 } else { 0.75 };
    h = h.max(w * ratio * shape);
    let broken = out.iter().any(|(l, _)| l.broken > 0);
    let Some(y) = y else { return if broken { h + BROKEN } else { h } };
    let r = Rect::new(x, y, w, h);
    let mid = (x + w * 0.5, y + h * 0.5);
    let seed = 500 + item as u32 * 40;
    let (sin, cos) = turn.sin_cos();
    let at = |px: f32, py: f32| {
        let (a, b) = (px - mid.0, py - mid.1);
        (mid.0 + a * cos - b * sin, mid.1 + a * sin + b * cos)
    };
    let stroke = |ui: &mut Ui, a: (f32, f32), b: (f32, f32), wide: f32, c: Color, seed: u32| {
        ui.c.gouge(at(a.0, a.1), at(b.0, b.1), (wide * u).max(1.0), (0.004, 0.008), c, seed);
    };
    ui.paper(r, turn, seed);
    match make {
        Make::Photograph => {
            let plate = Rect::new(x + pad * 0.6, y + plate, w - pad * 1.2, dark);
            let c = (plate.x + plate.w * 0.5, plate.y + plate.h * 0.5);
            let to = at(c.0, c.1);
            let plate = Rect { x: plate.x + to.0 - c.0, y: plate.y + to.1 - c.1, ..plate };
            ui.c.cut_turned(plate, ink::INK, 1.2 * u, 14.0 * u, seed + 9, turn, (0.0, 0.0));
        }
        Make::Typed => {
            stroke(ui, (x + left, y + lines[0]), (x + left + inner, y + lines[0]), 1.8, ink::TYPE, seed + 10);
            for k in [0.5 - 0.17 / ratio, 0.5 + 0.17 / ratio] {
                let d = 11.0 * u;
                let c = at(x + 20.0 * u, y + h * k);
                ui.c.round(Rect::new(c.0 - d * 0.5, c.1 - d * 0.5, d, d), ink::INK, d * 0.5);
            }
        }
        Make::Form => {
            let o = 14.0 * u;
            let (l, t, r, b) = (x + o, y + o, x + w - o, y + h - o);
            for (k, (p, q)) in
                [((l, t), (r, t)), ((r, t), (r, b)), ((r, b), (l, b)), ((l, b), (l, t))].into_iter().enumerate()
            {
                stroke(ui, p, q, 2.2, ink::TYPE, seed + 12 + k as u32);
            }
            stroke(ui, (l, y + lines[0]), (r, y + lines[0]), 2.2, ink::TYPE, seed + 10);
            // Lines to write on, whether they were used or not.
            let mut dy = *lines.last().unwrap();
            while dy + 1.4 * step < h - o {
                dy += step;
                lines.push(dy);
            }
            for (k, dy) in lines.iter().enumerate().skip(1) {
                stroke(ui, (x + left, y + dy), (x + left + inner, y + dy), 1.3, ink::FOLD, seed + 16 + k as u32);
            }
        }
        Make::Written => {
            let mut dy = lines.last().copied().unwrap_or(h);
            while dy + 1.2 * step < h {
                dy += step;
                lines.push(dy);
            }
            for (k, dy) in lines.iter().enumerate() {
                stroke(ui, (x + pad * 0.3, y + dy), (x + w - pad * 0.3, y + dy), 1.3, ink::FOLD, seed + 16 + k as u32);
            }
        }
    }
    for (l, dy) in &out {
        ui.c.text_turned(l, x + left, y + dy, mid, turn);
    }
    h
}

/// What it is that does not fit, in a few words, as a heading for the two papers.
fn clash_in_words(night: &Night, by: Who, c: &Clash) -> String {
    let (she, her) = (subject(by).to_lowercase(), pronoun(by));
    let he = subject(by.other()).to_lowercase();
    match (c.kind, &c.slot) {
        (ClashKind::Facts, Some(s)) => format!("Two answers about {}", night.script().world.gloss(s)),
        (ClashKind::Facts, None) => "Two things that cannot both be so".into(),
        (ClashKind::Name, _) => "A name you left out".into(),
        (ClashKind::Added, _) => format!("A name {he} did not say"),
        (ClashKind::Short, _) => format!("Much shorter than what {he} said"),
        (ClashKind::Long, _) => format!("Much longer than what {he} said"),
        (ClashKind::Look, _) => format!("What {she} saw, and what you told {her}"),
        (ClashKind::Astray, _) => format!("Not an answer to what {she} asked"),
        (ClashKind::Misquote, _) => format!("Something {she} never said"),
        (ClashKind::Denial, _) => format!("You told {her} {he} said it. Now {he} says {he} did not."),
        (ClashKind::MineName, _) => format!("Not the names {she} said"),
        (ClashKind::MineLength, _) => format!("Not as long as {she} spoke"),
        (ClashKind::Sidetalk, _) => "Something you did not explain".into(),
        (ClashKind::Excuse, _) => "The same excuse twice".into(),
    }
}

/// Which of the words on a paper are the ones that clash: the value they name, if it can be found and
/// is not the same on both papers. Otherwise all of them.
fn clashing(night: &Night, c: &Clash, side: usize, words: &str) -> (usize, usize) {
    let all = (0, words.len());
    let (Some(a), Some(b)) = (&c.a, &c.b) else { return all };
    if a.not || b.not || a.value == b.value {
        return all;
    }
    let Value::Atom(value) = [a, b][side].value else { return all };
    let info = night.script().world.info(value);
    // "the mill", or just "mill".
    let last = info.display.rsplit(' ').next().unwrap_or("");
    let low = words.to_lowercase();
    std::iter::once(info.display.as_str())
        .chain(info.names.iter().map(String::as_str))
        .chain(std::iter::once(last))
        .filter(|n| n.len() > 2 && low.len() == words.len())
        .find_map(|n| {
            let at = low.find(&n.to_lowercase())?;
            let ends = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            let whole = ends(low[..at].chars().next_back()) && ends(low[at + n.len()..].chars().next());
            whole.then_some((at, at + n.len()))
        })
        .unwrap_or(all)
}

/// What caught you: a heading, and under it the two things that do not fit, side by side: who said
/// each, when, and what. `large` is the size of what was said. They are put down one after the other
/// and then the words that clash are underlined, as `t` goes from 0 to 1. Measures when `y` is None.
/// Returns how tall it is.
#[allow(clippy::too_many_arguments)]
pub fn evidence(
    ui: &mut Ui,
    night: &Night,
    accused: &Accusation,
    x: f32,
    y: Option<f32>,
    w: f32,
    large: f32,
    t: f32,
) -> f32 {
    let u = ui.u;
    let clash = &accused.clash;
    let (a, b) = night.cards(accused.by, clash);
    let gap = 44.0 * u;
    let cw = ((w - gap) * 0.5).min(700.0 * u);
    let x = x + (w - gap) * 0.5 - cw;
    let pad = 28.0 * u;
    let inner = cw - 2.0 * pad;
    let head = clash_in_words(night, accused.by, clash);
    let head = layout_even(
        ui.fonts,
        &[Span::new(&head, ui.style(FELL, (large * 0.62).max(25.0), ink::PLAIN))],
        2.0 * cw + gap - 20.0 * u,
        1.2,
        Align::Center,
    );
    let above = 10.0 * u + head.h + 9.0 * u;
    // Who it was, when, and what was said.
    type Lines = Vec<(Layout, Option<(Layout, bool)>, Layout)>;
    let lay = |ui: &Ui, side: usize| -> (Lines, f32) {
        let mut h = pad * 0.7;
        let mut v = vec![];
        for (n, c) in [&a, &b][side].iter().enumerate() {
            if n > 0 {
                h += 16.0 * u;
            }
            let clock = c.clock.map(|t| {
                let s = ui.style(FELL, 25.0, ink::TYPE);
                let mut spans = vec![Span::new("on tape   ", ui.style(ITALIC, 18.0, ink::WRONG))];
                if !c.taped {
                    spans.clear();
                }
                let t = clock_text(t);
                spans.push(Span::new(&t, s));
                (ui.lay(&spans, inner, 1.2), c.taped)
            });
            let taken = clock.as_ref().map_or(0.0, |(l, taped)| l.w + if *taped { 40.0 } else { 20.0 } * u);
            let how = ui.lay(&[Span::new(&c.how, ui.style(ITALIC, 20.0, ink::SOFT))], inner - taken, 1.25);
            let (from, to) = clashing(night, clash, side, &c.words);
            let s = ui.style(FELL, large, ink::TYPE);
            let spans = [
                Span::new(&c.words[..from], s),
                Span { tag: 1, ..Span::new(&c.words[from..to], s) },
                Span::new(&c.words[to..], s),
            ];
            let words = ui.lay_even(&spans, inner, 1.26);
            h += how.h.max(clock.as_ref().map_or(0.0, |c| c.0.h)) + words.h + 2.0 * u;
            v.push((how, clock, words));
        }
        (v, h + pad * 0.85)
    };
    let (la, ha) = lay(ui, 0);
    let (lb, hb) = lay(ui, 1);
    let h = ha.max(hb);
    let Some(y) = y else { return above + h };
    let left = x + 10.0 * u;
    ui.c.text_as(&head, left, y + 10.0 * u, |g| g.color.alpha((t * 5.0).min(1.0)));
    let y = y + above;
    // Two halves that were never one sheet: the torn edges do not meet.
    for (k, (list, x, turn)) in [(la, x, -0.010f32), (lb, x + cw + gap, 0.008)].into_iter().enumerate() {
        let down = ((t - 0.45 * k as f32) / 0.14).clamp(0.0, 1.0);
        if down == 0.0 {
            continue;
        }
        // It lands: quick, and only the last bit of the way.
        let y = y + (1.0 - down) * (1.0 - down) * 26.0 * u;
        let r = Rect::new(x, y, cw, h);
        let mid = (x + cw * 0.5, y + h * 0.5);
        let (sin, cos) = turn.sin_cos();
        let at = |px: f32, py: f32| {
            let (a, b) = (px - mid.0, py - mid.1);
            (mid.0 + a * cos - b * sin, mid.1 + a * sin + b * cos)
        };
        let torn = if k == 0 { (0.0, 13.0 * u) } else { (13.0 * u, 0.0) };
        let seed = 801 + k as u32 * 40;
        ui.c.cut_turned(r, ink::PAPER, 1.3 * u, 15.0 * u, seed + 7, turn, torn);
        let pencil = ((t - 0.72 - 0.14 * k as f32) / 0.14).clamp(0.0, 1.0);
        let left = x + pad;
        let mut yy = y + pad * 0.7;
        for (n, (how, clock, words)) in list.iter().enumerate() {
            if n > 0 {
                let y = yy + 5.0 * u;
                ui.c.gouge(at(left, y), at(left + inner * 0.4, y), 1.8 * u, (0.03, 0.3), ink::FOLD, seed + 3);
                yy += 16.0 * u;
            }
            let mut head = how.h;
            // Everything on the first line stands on one height.
            let base = clock.as_ref().map_or(how.rows[0].base, |c| c.0.rows[0].base.max(how.rows[0].base));
            ui.c.text_turned(how, left, yy + base - how.rows[0].base, mid, turn);
            if let Some((l, taped)) = clock {
                let cx = left + inner - l.w;
                ui.c.text_turned(l, cx, yy + base - l.rows[0].base, mid, turn);
                if *taped {
                    let d = 11.0 * u;
                    let c = at(cx - 14.0 * u, yy + base - 6.0 * u);
                    ui.c.round(Rect::new(c.0 - d * 0.5, c.1 - d * 0.5, d, d), ink::LIGHT, d * 0.5);
                }
                head = head.max(l.h);
            }
            yy += head + 2.0 * u;
            ui.c.text_turned(words, left, yy, mid, turn);
            // A red pencil under the words that clash, and only those.
            for (i, m) in words.boxes(1).enumerate().filter(|_| pencil > 0.0) {
                let y = yy + m.base + 0.235 * large * u;
                let (a, b) = (left + m.x - 3.0 * u, left + m.x + m.w * pencil + 5.0 * u);
                let c = seed + 11 + (n * 5 + i) as u32;
                ui.c.gouge(at(a, y + 1.0 * u), at(b, y - 1.5 * u), 0.085 * large * u, (0.02, 0.12), ink::LIGHT, c);
            }
            yy += words.h;
        }
    }
    above + h
}
