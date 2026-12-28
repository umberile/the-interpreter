//! What can be opened over the night: your notebook, the papers, the menu. And papers themselves,
//! wherever they lie.

use crate::play::*;
use crate::ui::*;
use interp_gfx::*;
use interp_sim::trace::{Card, clock_text};
use interp_sim::*;

/// One exchange in the notebook: what lies in his column and what in hers.
struct Entry {
    clock: i32,
    taped: bool,
    /// Who spoke first.
    by: Who,
    /// Rows that belong together: his side, her side, and whether you made something of it.
    rows: Vec<(Option<Layout>, Option<Layout>, bool)>,
    h: f32,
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
            self.sheet = Sheet::None;
        }
        leave
    }

    fn menu(&mut self, ui: &mut Ui, leave: &mut Leave) -> bool {
        if self.look == crate::save::Look::Room {
            crate::room::foot_of_ink(ui);
        }
        let (w, h) = (ui.c.w, ui.c.h);
        ui.u = ui.u.min(ui.fit * 1.45);
        let u = ui.u;
        let r = Rect::new((w - 470.0 * u) * 0.5, (h - 470.0 * u) * 0.5, 470.0 * u, 470.0 * u);
        let r = ui.page(r, 301);
        let s = ui.style(FELL, 38.0, ink::TYPE);
        ui.text_center("The night waits", s, r.x, r.y - 4.0 * u, r.w);
        ui.flourish(w * 0.5, r.y + 62.0 * u, 17.0 * u, ink::AMBER);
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
        let s = ui.style(ITALIC, 15.0, ink::SOFT);
        ui.text_center("The night is saved after everything you say.", s, r.x, r.y + 341.0 * u, r.w);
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
        let (gap, edge) = (44.0 * ui.fit, 50.0 * ui.fit);
        let (top, room) = (34.0 * ui.fit, h - 118.0 * ui.fit);
        // Pages of columns of papers, never cut.
        let mut lay = |k: f32| -> (Vec<Vec<(usize, Rect)>>, bool) {
            ui.u = size * k;
            let columns =
                (((w - 2.0 * edge + gap) / (430.0 * ui.u + gap)) as usize).clamp(1, 3).min(items.len().max(1));
            let col = ((w - 2.0 * edge + gap) / columns as f32 - gap).min(620.0 * ui.u);
            let mut pages = vec![vec![]];
            let (mut c, mut y, mut fits) = (0, 0.0, true);
            for i in &items {
                let tall = slip(ui, &self.night, *i, 0.0, None, col, 0.0);
                fits &= tall <= room;
                if y > 0.0 && y + tall > room {
                    c += 1;
                    y = 0.0;
                }
                if c == columns {
                    pages.push(vec![]);
                    c = 0;
                }
                pages.last_mut().unwrap().push((*i, Rect::new(c as f32 * (col + gap), top + y, col, tall)));
                y += tall + 34.0 * ui.fit;
            }
            (pages, fits)
        };
        let mut pages = vec![];
        for k in [1.0, 0.9, 0.8, 0.7, 0.62, 0.55] {
            let (p, fits) = lay(k);
            pages = p;
            if fits {
                break;
            }
        }
        // The newest page is the one that opens.
        self.turn_pages(ui, pages.len());
        let page = &pages[pages.len() - 1 - self.page];
        let wide = page.iter().map(|(_, r)| r.right()).fold(0.0, f32::max);
        for (i, r) in page {
            slip(ui, &self.night, *i, r.x + (w - wide) * 0.5, Some(r.y), r.w, lie(*i));
        }
        ui.u = size.min(ui.fit * 1.3);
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
        let fu = size.min(ui.fit * 1.3);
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
            ui.c.gouge((spine, y - 13.0 * f), (spine, y + 13.0 * f), 7.0 * f, (0.2, 0.3), ink::TYPE, 410 + i);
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
        let mut entries = vec![];
        for k in [1.0, 0.92, 0.84, 0.76, 0.68, 0.6, 0.52] {
            ui.u = size * k;
            entries = self.entries(ui, his.w.min(hers.w) - 12.0 * f);
            if entries.iter().all(|e| e.h <= room) {
                break;
            }
        }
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
            for (i, (a, b, changed)) in e.rows.iter().enumerate() {
                let tall = a.as_ref().map_or(0.0, |l| l.h).max(b.as_ref().map_or(0.0, |l| l.h));
                for (l, x, to) in [(a, his.x, Who::Prisoner), (b, hers.x, Who::Inspector)] {
                    let Some(l) = l else { continue };
                    ui.c.text(l, x + 8.0 * f, yy);
                    // The stroke in the margin: this is yours, not theirs.
                    if *changed && to != e.by {
                        let x = x - 3.0 * f;
                        let seed = (n * 9 + i) as u32;
                        let (y0, y1) = (yy + 4.0 * f, yy + l.h - 3.0 * f);
                        ui.c.gouge((x, y0), (x, y1), 5.0 * f * k.min(1.4), (0.08, 0.2), ink::AMBER, seed);
                    }
                }
                if i == 0 {
                    // Whose words they were first.
                    let at = yy + a.as_ref().or(b.as_ref()).map_or(0.0, |l| l.rows[0].base) - 5.0 * u;
                    let side = -side(e.by);
                    ui.c.gouge(
                        (spine - side * 14.0 * f, at),
                        (spine + side * 17.0 * f, at),
                        6.5 * f,
                        (0.05, 0.8),
                        ink::TYPE,
                        431,
                    );
                }
                yy += tall + 2.0 * f;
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
            let n = ui.style(SERIF, 13.0, ink::QUIET);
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

    fn entries(&self, ui: &Ui, col: f32) -> Vec<Entry> {
        const SIZE: f32 = 19.0;
        let f = ui.fit;
        let mut out = vec![];
        for moment in self.so_far() {
            let (of, to) = match &moment.what {
                Event::Told { of, to, .. } | Event::Voice { of, to, .. } => (*of, *to),
                _ => continue,
            };
            if self.filter == 2 && !moment.taped {
                continue;
            }
            let said = &self.night.moments[of as usize];
            let Event::Said { by, pieces, .. } = &said.what else { continue };
            let by = *by;
            let write = |t: &str, c: Color| ui.lay(&with_names(&self.night, t, ui.style(HAND, SIZE, c)), col, 1.3);
            let aside = |t: &str| ui.lay(&[Span::new(t, ui.style(HAND, SIZE * 0.88, ink::SOFT))], col, 1.3);
            // Always his words first, then hers.
            let pair = |a: Option<Layout>, b: Option<Layout>| if by == Who::Prisoner { (a, b) } else { (b, a) };
            let mut rows = vec![];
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
                        let a = o.map(|o| write(&o.words, on_paper(by)));
                        let c = on_paper(to);
                        let b = match t {
                            Some(t) => write(&t.words, if same { c.mix(ink::PAPER, 0.18) } else { c }),
                            None => aside("(left out)"),
                        };
                        let (a, b) = pair(a, Some(b));
                        rows.push((a, b, !same));
                    }
                    if let Some(q) = quiet {
                        let t = format!("(under my breath) {}", q.words);
                        let (a, b) = pair(Some(write(&t, on_paper(by))), None);
                        rows.push((a, b, true));
                    }
                    if self.filter == 1 && !rows.iter().any(|r| r.2) {
                        continue;
                    }
                }
                Event::Voice { words, .. } => {
                    // Between the two of us. The other one heard nothing they could follow.
                    let all: Vec<&Live> = pieces.iter().collect();
                    let (a, b) = pair(Some(write(&joined(&all), on_paper(by))), None);
                    rows.push((a, b, false));
                    let t = format!("I said: {}", words.words);
                    let (a, b) = pair(Some(write(&t, on_paper(by))), None);
                    rows.push((a, b, false));
                    if self.filter == 1 {
                        continue;
                    }
                }
                _ => {}
            }
            let tall = |l: &Option<Layout>| l.as_ref().map_or(0.0, |l| l.h);
            let h = rows.iter().map(|(a, b, _)| tall(a).max(tall(b)) + 2.0 * f).sum::<f32>() + 14.0 * f;
            out.push(Entry { clock: said.clock, taped: moment.taped, by, rows, h: h.max(52.0 * ui.u.min(f * 1.3)) });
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

/// A paper on the table. Measures when `y` is None. Returns how tall it is.
pub fn slip(ui: &mut Ui, night: &Night, item: usize, x: f32, y: Option<f32>, w: f32, turn: f32) -> f32 {
    let u = ui.u;
    let i = &night.script().items[item];
    let make = make(i);
    let photo = make == Make::Photograph;
    let pad = (30.0 * u).min(w * 0.09);
    let inner = w - 2.0 * pad;
    let (title, from, body) = match make {
        Make::Typed => ((TYPED, 21.0), (TYPED, 15.0), (TYPED, 18.0)),
        Make::Form => ((FELL, 27.0), (FELL_ITALIC, 18.0), (SCRIPT, 23.0)),
        Make::Written => ((SCRIPT, 28.0), (SCRIPT, 19.0), (SCRIPT, 23.0)),
        Make::Photograph => ((FELL, 24.0), (FELL_ITALIC, 18.0), (FELL_ITALIC, 23.0)),
    };
    let style = |f: (FontId, f32), c: Color| Style::new(f.0, f.1 * u, c);
    let mut out: Vec<(Layout, f32)> = vec![];
    let mut lines: Vec<f32> = vec![];
    let mut h = pad * 0.85;
    let mut put = |ui: &Ui, t: &str, s: Style, leading: f32, align: Align, h: &mut f32| {
        let l = layout(ui.fonts, &[Span::new(t, s)], inner, leading, align);
        let tall = l.h;
        out.push((l, *h));
        *h += tall;
    };
    let align = if make == Make::Form { Align::Center } else { Align::Left };
    let head = capital(&i.title);
    if !photo {
        put(ui, &head, style(title, ink::TYPE), 1.2, align, &mut h);
        if !i.from.is_empty() {
            put(ui, &i.from, style(from, ink::SOFT), 1.25, align, &mut h);
        }
        h += 8.0 * u;
        if make == Make::Form {
            lines.push(h - 2.0 * u);
            h += 6.0 * u;
        }
    }
    let plate = h - 8.0 * u;
    let on_plate = if photo { ink::PAPER } else { ink::TYPE };
    if photo {
        h += 20.0 * u;
    }
    for e in &i.excerpts {
        put(ui, &e.words, style(body, on_plate), if make == Make::Typed { 1.36 } else { 1.2 }, Align::Left, &mut h);
        if make == Make::Form {
            lines.push(h + 1.0 * u);
        }
        h += 8.0 * u;
    }
    let mut dark = 0.0;
    if photo {
        h += 14.0 * u;
        dark = h - plate;
        h += 12.0 * u;
        put(ui, &head, style(title, ink::TYPE), 1.2, Align::Left, &mut h);
        if !i.from.is_empty() {
            put(ui, &i.from, style(from, ink::SOFT), 1.25, Align::Left, &mut h);
        }
    }
    h += pad * 0.75;
    let Some(y) = y else { return h };
    let r = Rect::new(x, y, w, h);
    let mid = (x + w * 0.5, y + h * 0.5);
    let seed = 500 + item as u32 * 20;
    ui.paper(r, turn, seed);
    let (sin, cos) = turn.sin_cos();
    let at = |px: f32, py: f32| {
        let (a, b) = (px - mid.0, py - mid.1);
        (mid.0 + a * cos - b * sin, mid.1 + a * sin + b * cos)
    };
    match make {
        Make::Photograph => {
            let plate = Rect::new(x + pad * 0.6, y + plate, w - pad * 1.2, dark);
            let c = (plate.x + plate.w * 0.5, plate.y + plate.h * 0.5);
            let to = at(c.0, c.1);
            let plate = Rect { x: plate.x + to.0 - c.0, y: plate.y + to.1 - c.1, ..plate };
            ui.c.cut_turned(plate, ink::INK, 1.2 * u, 14.0 * u, seed + 9, turn, (0.0, 0.0));
        }
        Make::Form => {
            for (k, dy) in lines.iter().enumerate() {
                let (a, b) = (at(x + pad, y + dy), at(x + w - pad, y + dy));
                let (c, wide) = if k == 0 { (ink::TYPE, 2.4) } else { (ink::FOLD, 1.3) };
                ui.c.gouge(a, b, (wide * u).max(1.0), (0.004, 0.008), c, seed + 10 + k as u32);
            }
        }
        _ => {}
    }
    for (l, dy) in &out {
        ui.c.text_turned(l, x + pad, y + dy, mid, turn);
    }
    h
}

/// The two things that cannot both be true, side by side: who said each, when, and what. Measures
/// when `y` is None. Returns how tall it is.
pub fn evidence(ui: &mut Ui, a: &[Card], b: &[Card], x: f32, y: Option<f32>, w: f32) -> f32 {
    let u = ui.u;
    let gap = 52.0 * u;
    let cw = ((w - gap) * 0.5).min(640.0 * u);
    let x = x + (w - gap) * 0.5 - cw;
    let pad = 26.0 * u;
    let lay = |ui: &Ui, cards: &[Card]| -> (Vec<(Layout, Layout, bool)>, f32) {
        let mut h = pad * 0.8;
        let mut v = vec![];
        for (n, c) in cards.iter().enumerate() {
            if n > 0 {
                h += 12.0 * u;
            }
            let how = match c.clock {
                Some(t) => format!("{}, at {}", c.how, clock_text(t)),
                None => c.how.clone(),
            };
            let s = ui.style(ITALIC, 18.0, ink::SOFT);
            let mut spans = vec![Span::new(&how, s)];
            if c.taped {
                spans.push(Span::new(", on tape", s.color(ink::WRONG)));
            }
            let l = ui.lay(&spans, cw - 2.0 * pad, 1.25);
            let m = ui.lay(&[Span::new(&c.words, ui.style(FELL, 29.0, ink::TYPE))], cw - 2.0 * pad, 1.2);
            h += l.h + m.h + 3.0 * u;
            v.push((l, m, c.taped));
        }
        (v, h + pad * 0.8)
    };
    let (la, ha) = lay(ui, a);
    let (lb, hb) = lay(ui, b);
    let h = ha.max(hb);
    let Some(y) = y else { return h };
    // Two halves that were never one sheet: the torn edges do not meet.
    for (k, (list, x, turn)) in [(la, x, -0.008), (lb, x + cw + gap, 0.006)].into_iter().enumerate() {
        let r = Rect::new(x, y, cw, h);
        let mid = (x + cw * 0.5, y + h * 0.5);
        let torn = if k == 0 { (0.0, 13.0 * u) } else { (13.0 * u, 0.0) };
        let seed = 801 + k as u32 * 40;
        ui.c.cut_turned(r.grow(4.0 * u), ink::INK, 1.5 * u, 16.0 * u, seed + 7, turn, torn);
        ui.c.cut_turned(r, ink::PAPER, 1.3 * u, 15.0 * u, seed + 7, turn, torn);
        let mut yy = y + pad * 0.8;
        for (n, (l, m, _)) in list.iter().enumerate() {
            if n > 0 {
                ui.c.gouge(
                    (x + pad, yy + 5.0 * u),
                    (x + cw * 0.5, yy + 5.0 * u),
                    1.6 * u,
                    (0.03, 0.3),
                    ink::FOLD,
                    seed + 3,
                );
                yy += 12.0 * u;
            }
            ui.c.text_turned(l, x + pad, yy, mid, turn);
            ui.c.text_turned(m, x + pad, yy + l.h + 3.0 * u, mid, turn);
            yy += l.h + m.h + 3.0 * u;
        }
    }
    h
}
