//! The pages around a night: the title, the introduction, the settings and the endings. All of them are
//! pages of the same printed book.

use crate::play::{MEANT, capital, in_words, joined, on_paper, pronoun};
use crate::save::{Look, Settings};
use crate::ui::*;
use interp_gfx::*;
use interp_sim::trace::clock_text;
use interp_sim::*;

/// One thing on a page: a laid out text, what it is, and how far it stands from the one before.
struct Block {
    text: Layout,
    gap: f32,
    initial: Option<char>,
}

/// A text set as pages of a book, in the order it is read.
pub struct Pages {
    pages: Vec<Vec<(Layout, f32, Option<char>)>>,
    /// Where the type goes.
    pub inner: Rect,
    sheet: Rect,
    buttons: f32,
    title_h: f32,
}

const BODY: f32 = 24.0;
const LEADING: f32 = 1.36;
/// Lines that the first letter is tall.
const DROP: usize = 3;

impl Pages {
    /// How wide the type is set.
    fn column(ui: &Ui) -> f32 {
        (700.0 * ui.u).min(ui.c.w - (60.0 + 96.0) * ui.fit)
    }

    /// Break a title and its paragraphs into pages that fit the window.
    pub fn set(ui: &Ui, title: &str, paras: &[&str]) -> Pages {
        Pages::with(ui, title, paras, 0.0)
    }
    /// The same with more room at the foot.
    fn with(ui: &Ui, title: &str, paras: &[&str], more: f32) -> Pages {
        let (w, h, f, u) = (ui.c.w, ui.c.h, ui.fit, ui.u);
        let col = Pages::column(ui);
        let sheet_w = col + 96.0 * f + 40.0 * f.min(u);
        let tall = h - 48.0 * f;
        let sheet = Rect::new((w - sheet_w) * 0.5, 24.0 * f, sheet_w, tall);
        let inner = Rect::new((w - col) * 0.5, sheet.y + 48.0 * f, col, tall - 96.0 * f);
        let buttons = 58.0 * u.min(1.3 * f) + more;

        let head = ui.style(FELL, 44.0, ink::TYPE);
        let head = layout(ui.fonts, &[Span::new(title, head)], col, 1.15, Align::Center);
        let title_h = head.h;
        let mut blocks = vec![Block { text: head, gap: 0.0, initial: None }];
        let body = ui.style(FELL, BODY, ink::TYPE);
        for (i, p) in paras.iter().enumerate() {
            // The first letter stands in a block of its own, as deep as a few lines.
            let first = p.chars().next().filter(|c| i == 0 && c.is_alphabetic());
            let deep = DROP as f32 * BODY * LEADING * u;
            let (text, initial) = match first {
                Some(c) => {
                    let rest = &p[c.len_utf8()..];
                    let l = layout_beside(
                        ui.fonts,
                        &[Span::new(rest, body)],
                        col,
                        LEADING,
                        Align::Left,
                        (DROP, deep + 5.0 * u),
                    );
                    if l.lines >= DROP { (l, first) } else { (ui.lay(&[Span::new(p, body)], col, LEADING), None) }
                }
                None => (ui.lay(&[Span::new(p, body)], col, LEADING), None),
            };
            blocks.push(Block { text, gap: if i == 0 { 46.0 * u } else { 13.0 * u }, initial });
        }

        let room = inner.h - buttons;
        let mut pages: Vec<Vec<(Layout, f32, Option<char>)>> = vec![vec![]];
        let mut y = 0.0;
        for b in blocks {
            let mut from = 0;
            let rows = b.text.rows.len();
            while from < rows {
                let page = pages.last_mut().unwrap();
                let gap = if page.is_empty() { 0.0 } else { b.gap };
                let fits =
                    (from + 1..=rows).rev().find(|to| y + gap + b.text.slice(from, *to).h <= room).unwrap_or(from);
                // No single lines at the foot of a page, and the first letter stays with its lines.
                let least = if b.initial.is_some() && from == 0 { DROP } else { 2 }.min(rows - from);
                if fits < from + least && !page.is_empty() {
                    pages.push(vec![]);
                    y = 0.0;
                    continue;
                }
                let to = fits.max(from + 1);
                let part = b.text.slice(from, to);
                let h = part.h;
                page.push((part, y + gap, b.initial.filter(|_| from == 0)));
                y += gap + h;
                from = to;
                if from < rows {
                    pages.push(vec![]);
                    y = 0.0;
                }
            }
        }
        // A few words do not need a whole sheet around them.
        let (mut sheet, mut inner) = (sheet, inner);
        if pages.len() == 1 {
            let spare = (room - y - 34.0 * u).max(0.0).min(tall * 0.42);
            (sheet.y, sheet.h) = (sheet.y + spare * 0.5, sheet.h - spare);
            (inner.y, inner.h) = (inner.y + spare * 0.5, inner.h - spare);
        }
        Pages { pages, inner, sheet, buttons, title_h }
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Draw one page. Returns where its buttons go: a row at the foot.
    pub fn draw(&self, ui: &mut Ui, n: usize) -> Rect {
        let u = ui.u;
        ui.page(self.sheet, 211 + n as u32 * 3);
        let r = self.inner;
        for (l, y, initial) in &self.pages[n.min(self.pages.len() - 1)] {
            let y = r.y + y;
            ui.c.text(l, r.x, y);
            let Some(c) = initial else { continue };
            // Cut like the picture: a black block, its amber plate a little out of place.
            let deep = DROP as f32 * BODY * LEADING * u;
            let b = Rect::new(r.x, y + 4.0 * u, deep - 5.0 * u, deep - 5.0 * u);
            ui.c.cut(Rect { x: b.x - 4.0 * u, y: b.y + 4.0 * u, ..b }, ink::AMBER, 1.4 * u, 12.0 * u, 223);
            ui.c.cut(b, ink::INK, 1.4 * u, 12.0 * u, 221);
            let s = ui.style(FELL, BODY * 3.6, ink::PAPER);
            let l = ui.lay(&[Span::new(&capital(&c.to_string()), s)], deep * 3.0, 1.0);
            let base = b.y + b.h * 0.5 + 0.335 * s.size;
            ui.c.text(&l, b.x + (b.w - l.w) * 0.5, base - l.rows[0].base);
        }
        if n == 0 {
            ui.flourish(r.x + r.w * 0.5, r.y + self.title_h + 17.0 * u, 14.0 * u, ink::AMBER);
        }
        Rect::new(r.x, r.bottom() - self.buttons + 12.0 * ui.fit, r.w, self.buttons - 12.0 * ui.fit)
    }
}

/// What was done with the page of a book.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turned {
    Stay,
    /// Back from the first page.
    Back,
    /// On from the last one.
    On,
}

/// The buttons at the foot of a page, the keys and the wheel that do the same. `out` is whether one can go
/// back from the first page, and `last` is what stands on the button of the last one. A press that was not
/// `meant` for this page turns nothing.
fn leaf(ui: &mut Ui, at: Rect, page: &mut usize, pages: usize, out: bool, last: &str, meant: bool) -> Turned {
    let size = ui.u;
    ui.u = ui.small();
    let u = ui.u;
    let h = at.h.min(46.0 * u);
    let wide = 230.0 * u;
    let first = *page == 0;
    let on = Rect::new(at.right() - wide, at.bottom() - h, wide, h);
    let on = if first && !out { Rect { x: at.x + (at.w - wide) * 0.5, ..on } } else { on };
    let is_last = *page + 1 >= pages;
    let back = Rect::new(at.x, on.y, 130.0 * u, h);
    let back = (!first || out) && ui.button(id(&[106]), back, "Back", if first { "Esc" } else { "" }, false);
    let back = back || ui.key(Key::Left) || ui.key(Key::PageUp) || ui.input.wheel >= 0.5;
    let mut done = Turned::Stay;
    if !is_last {
        let on = ui.button(id(&[105]), on, "Turn the page", "Enter", meant) || ui.go();
        if on && meant || ui.key(Key::Right) || ui.key(Key::PageDown) || ui.input.wheel <= -0.5 {
            *page += 1;
        }
    } else if (ui.button(id(&[103]), on, last, "Enter", meant) || ui.go()) && meant {
        done = Turned::On;
    }
    if back && !first {
        *page -= 1;
    } else if first && out && (back && ui.input.wheel < 0.5 || ui.key(Key::Escape)) {
        done = Turned::Back;
    }
    ui.u = size;
    done
}

/// The introduction. `waiting` is the time on the clock of a night that was left and not finished: whoever
/// begins another loses it, and has to know that before.
pub fn introduction(ui: &mut Ui, title: &str, paras: &[&str], page: &mut usize, waiting: Option<i32>) -> Turned {
    let note = waiting.map(|t| {
        let t = format!("You left a night at {}. It is gone as soon as you say something in this one.", clock_text(t));
        layout(ui.fonts, &[Span::new(&t, ui.style(ITALIC, 18.0, ink::WRONG))], Pages::column(ui), 1.3, Align::Center)
    });
    let room = note.as_ref().map_or(0.0, |l| l.h + 4.0 * ui.u);
    let pages = Pages::with(ui, title, paras, room);
    *page = (*page).min(pages.len() - 1);
    let foot = pages.draw(ui, *page);
    if let Some(l) = note.filter(|_| *page + 1 == pages.len()) {
        ui.c.text(&l, foot.x, foot.y);
    }
    leaf(ui, Rect { y: foot.y + room, h: foot.h - room, ..foot }, page, pages.len(), true, "Sit down", true)
}

/// How a night came to its end: what you did with what was said, and where it turned.
#[derive(Clone, PartialEq, Debug)]
pub struct Account {
    /// Pieces: passed on as they were, changed, left out, and made up.
    pub same: usize,
    pub changed: usize,
    pub left_out: usize,
    pub added: usize,
    /// How much of what you said was to be heard by one of them only.
    pub whispers: usize,
    pub turned: Option<Turning>,
}

/// The last thing you said after which the night was going to end as it did.
#[derive(Clone, PartialEq, Debug)]
pub struct Turning {
    /// How many times you had spoken before.
    pub before: usize,
    pub clock: i32,
    /// Whom you told it, and whether it was your own answer.
    pub to: Who,
    pub own: bool,
    pub words: String,
    /// It ended as it would have if every word had been passed on as it was. Only this could have changed that.
    pub could: bool,
}

impl Account {
    /// It plays the night to its end some sixty times: a twentieth of a second. Once is enough.
    pub fn of(night: &Night) -> Account {
        let mut out = Account { same: 0, changed: 0, left_out: 0, added: 0, whispers: 0, turned: None };
        let script = night.script();
        for m in &night.moments {
            let Event::Told { of, picks, quiet, .. } = &m.what else { continue };
            let Event::Said { line, .. } = &night.moments[*of as usize].what else { continue };
            for (piece, pick) in script.lines[*line].pieces.iter().zip(picks) {
                match (piece.text.is_some(), pick) {
                    (true, Pick::AsIs) => out.same += 1,
                    (true, Pick::Omit) => out.left_out += 1,
                    (true, _) => out.changed += 1,
                    (false, Pick::Omit) => {}
                    (false, _) => out.added += 1,
                }
            }
            out.whispers += quiet.is_some() as usize;
        }
        out.turned = turning(night);
        out
    }

    /// The first of it in words.
    pub fn words(&self) -> String {
        let all = self.same + self.changed + self.left_out;
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let mut t = match (self.changed, self.left_out) {
            (0, 0) => format!("They said {all} thing{} to each other, and you passed on all of it as it was.", s(all)),
            (0, l) if l == all => format!("They said {all} thing{} to each other. You passed on none of it.", s(all)),
            (c, l) => {
                let same = if self.same == 0 { "none".into() } else { self.same.to_string() };
                let mut parts = vec![format!("You passed on {same} of {all} things as they were")];
                parts.extend((c > 0).then(|| format!("changed {c}")));
                parts.extend((l > 0).then(|| format!("left out {l}")));
                let last = parts.pop().unwrap();
                format!("{} and {last}.", parts.join(", "))
            }
        };
        let mut more = vec![];
        more.extend((self.added > 0).then(|| format!("added {} thing{} nobody had said", self.added, s(self.added))));
        more.extend((self.whispers > 0).then(|| {
            let times = if self.whispers == 1 { "once".into() } else { format!("{} times", self.whispers) };
            format!("whispered {times}")
        }));
        if !more.is_empty() {
            t += &format!(" You {}.", more.join(" and "));
        }
        t
    }
}

/// How it ends from here if every word is passed on as it is.
fn ends(mut n: Night) -> Option<usize> {
    while let Some(c) = n.faithful() {
        if n.choose(&c).is_err() {
            break;
        }
    }
    n.ending
}

fn turning(night: &Night) -> Option<Turning> {
    let script = std::sync::Arc::new(night.script().clone());
    let mut n = Night::new(script);
    let mut on_the_way = vec![];
    let mut before = ends(n.clone());
    let mut found = None;
    for (i, c) in night.choices.iter().enumerate() {
        on_the_way.push(n.clone());
        n.choose(c).ok()?;
        let after = ends(n.clone());
        if after != before {
            found = Some(i);
        }
        before = after;
    }
    // Nothing they were told turned it. Then it is the answer of your own that could have.
    let could = found.is_none();
    let found = found.or_else(|| {
        let others = |(i, n): (usize, &Night)| {
            let replies = n.current.as_ref()?.replies.len();
            let other = (0..replies).filter(|r| {
                let mut n = n.clone();
                Choice::Answer(*r as u8) != night.choices[i]
                    && n.choose(&Choice::Answer(*r as u8)).is_ok()
                    && ends(n) != night.ending
            });
            Some((other.count(), std::cmp::Reverse(i))).filter(|o| o.0 > 0)
        };
        on_the_way.iter().enumerate().filter_map(others).max().map(|o| o.1.0)
    })?;
    let at = on_the_way[found].moments.len();
    let m = &night.moments[at];
    let (to, own, words) = match &m.what {
        Event::Told { to, pieces, .. } => (*to, false, joined(&pieces.iter().collect::<Vec<_>>())),
        Event::Voice { to, words, .. } => (*to, true, words.words.clone()),
        _ => return None,
    };
    Some(Turning { before: found, clock: m.clock, to, own, words, could })
}

/// What somebody wants to do when a night is over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    Stay,
    /// From the beginning.
    Again,
    /// Back to when you had spoken so many times.
    Moment(usize),
    Notebook,
    Leave,
}

/// How a night ends, and on the last page what you had to do with it and what can be done now. The hand that
/// hurried them along may still be on the key: a page turns only for somebody who has not pressed anything for
/// a while, and on the last one nothing is chosen until somebody chooses.
pub fn ending(ui: &mut Ui, night: &Night, account: &Account, page: &mut usize, cursor: &mut Cursor) -> After {
    let title = night.ending.and_then(|e| night.script().endings.get(e)).map_or("", |e| e.title.as_str());
    let pages = Pages::set(ui, title, &night.ending_text());
    let all = pages.len() + 1;
    *page = (*page).min(all - 1);
    let notebook = ui.key(Key::Char('n'));
    let leave = ui.key(Key::Escape);
    let mut after = After::Stay;
    if *page < pages.len() {
        let foot = pages.draw(ui, *page);
        let (here, meant) = (*page, cursor.idle >= MEANT);
        leaf(ui, foot, page, all, false, "", meant);
        let pressed = ui.input.clicked || ui.go();
        cursor.at = NOWHERE;
        cursor.idle = if pressed || *page != here { 0.0 } else { cursor.idle + ui.dt };
        // Until a press can turn it, the button does not look as if it could.
        ui.moving |= !meant || pressed;
    } else {
        after = reckoning(ui, account, page, cursor);
    }
    match () {
        _ if after != After::Stay => after,
        _ if notebook => After::Notebook,
        _ if leave => After::Leave,
        _ => After::Stay,
    }
}

fn reckoning(ui: &mut Ui, account: &Account, page: &mut usize, cursor: &mut Cursor) -> After {
    let body = |ui: &Ui, k: f32, t: &str, f: FontId, c: Color, w: f32| {
        layout(ui.fonts, &[Span::new(t, ui.style(f, BODY * k, c))], w, LEADING, Align::Center)
    };
    let (w, h) = (ui.c.w, ui.c.h);
    let col = Pages::column(ui);
    let small = ui.small();
    let mut texts = vec![];
    let size = ui.u;
    let row = 58.0 * small;
    let mut buttons = vec![];
    if let Some(t) = &account.turned {
        buttons.push((113, format!("Go back to {}", clock_text(t.clock)), "", After::Moment(t.before)));
    }
    buttons.push((110, "The same night from the beginning".into(), "", After::Again));
    buttons.push((111, "Read the notebook".into(), "N", After::Notebook));
    buttons.push((112, "Leave".into(), "Esc", After::Leave));
    let margin = 48.0 * ui.fit;
    let feet = buttons.len() as f32 * row + 14.0 * small;
    let mut tall = 0.0;
    // Large letters give way before anything runs off the page.
    for k in [1.0, 0.92, 0.84, 0.76, 0.68, 0.6, 0.52] {
        ui.u = size * k;
        texts = vec![(body(ui, 1.0, &account.words(), FELL, ink::TYPE, col), 0.0)];
        if let Some(t) = &account.turned {
            let said = match (t.own, t.words.is_empty()) {
                (true, _) => "you answered:".to_string(),
                (_, true) => format!("you told {} nothing at all.", pronoun(t.to)),
                _ => format!("you told {}:", pronoun(t.to)),
            };
            texts.push((body(ui, 1.0, &format!("At {} {said}", clock_text(t.clock)), FELL, ink::TYPE, col), 30.0));
            if !t.words.is_empty() {
                let words = format!("\u{201c}{}\u{201d}", t.words);
                texts.push((body(ui, 1.25, &words, FELL_ITALIC, on_paper(t.to), col), 6.0));
            }
            let turned = if t.could {
                "Another answer, and the night would have ended in another way."
            } else {
                "That is where the night turned."
            };
            texts.push((body(ui, 1.0, turned, FELL, ink::TYPE, col), 6.0));
        }
        tall = texts.iter().map(|(l, gap)| l.h + gap * ui.u).sum();
        if tall + feet + 2.0 * margin + 80.0 * ui.u + 40.0 * ui.fit <= h {
            break;
        }
    }
    let k = ui.u;
    let sheet_h = tall + feet + 2.0 * margin + 80.0 * k;
    let sheet = Rect::new(
        (w - col) * 0.5 - margin - 10.0 * ui.fit,
        (h - sheet_h) * 0.5,
        col + 2.0 * margin + 20.0 * ui.fit,
        sheet_h,
    );
    let r = ui.page(sheet, 227);
    ui.flourish(r.x + r.w * 0.5, r.y + 4.0 * k, 17.0 * k, ink::AMBER);
    let mut y = r.y + 56.0 * k;
    for (l, gap) in &texts {
        y += gap * k;
        ui.c.text(l, (w - col) * 0.5, y);
        y += l.h;
    }
    ui.u = small;
    let u = small;
    let back = Rect::new(r.x, r.bottom() - 50.0 * u, 100.0 * u, 46.0 * u);
    let back = ui.button(id(&[106]), back, "Back", "", false);
    // Whoever has not pressed anything for a while may press the first one.
    if ui.input.clicked || !ui.input.keys.is_empty() {
        cursor.idle = 0.0;
    }
    cursor.idle += ui.dt;
    if cursor.at == NOWHERE {
        ui.moving = true;
        if cursor.idle > 2.0 {
            cursor.at = 0;
        }
    }
    ui.begin_menu(*cursor);
    let mut after = After::Stay;
    let wide = (400.0 * u).min(r.w);
    let mut y = r.bottom() - 50.0 * u - (buttons.len() - 1) as f32 * row;
    for (n, label, hint, what) in buttons {
        if ui.button(id(&[n]), Rect::new((w - wide) * 0.5, y, wide, 46.0 * u), &label, hint, false) {
            after = what;
        }
        y += row;
    }
    *cursor = ui.end_menu();
    ui.u = size;
    if after == After::Stay && (back || ui.key(Key::PageUp) || ui.input.wheel >= 0.5) {
        *page -= 1;
    }
    after
}

/// On the title page: in how many ways a night has ended so far, of how many. Nothing before the first.
pub fn ways(ui: &mut Ui, seen: usize, all: usize, y: f32) {
    if seen == 0 || all == 0 {
        return;
    }
    let u = ui.u;
    let (d, step) = (9.0 * u, 20.0 * u);
    let s = ui.style(SERIF, 15.0, ink::QUIET);
    let l = ui.lay(&[Span::new(&format!("{seen} of {all} endings"), s)], 400.0 * u, 1.3);
    let mut x = (ui.c.w - step * all as f32 - l.w - 6.0 * u) * 0.5;
    for i in 0..all {
        let r = Rect::new(x, y - d * 0.5, d, d);
        if i < seen {
            ui.c.cut(r, ink::AMBER, 0.8 * u, 5.0 * u, 500 + i as u32);
        } else {
            ui.frame(r, ink::QUIET, 1.4 * u, 500 + i as u32);
        }
        x += step;
    }
    ui.c.text(&l, x + 6.0 * u, y - l.h * 0.5);
}

/// The title page: a lamp, its light, and the name of the game. Returns where the buttons begin.
pub fn title(ui: &mut Ui) -> f32 {
    let (w, h, u) = (ui.c.w, ui.c.h, ui.u);
    let x = w * 0.5;
    // In a tall window the lamp hangs lower.
    let page = h.min(w * 0.8);
    let top = (h - page) * 0.35;
    lamp(ui, x, top + page * 0.105, page / 900.0);
    // Two plates that do not quite meet: one word, in both colours.
    let size = (118.0 * u).min(w * 0.125);
    let y = top + page * 0.42;
    let lay = |ui: &Ui, c: Color| {
        layout(ui.fonts, &[Span::new("The Interpreter", Style::new(FELL, size, c))], w, 1.0, Align::Center)
    };
    let (amber, white) = (lay(ui, ink::AMBER), lay(ui, ink::PAPER));
    let written = ui.c.written.len();
    ui.c.text(&amber, -size * 0.045, y + size * 0.035);
    ui.c.written.truncate(written);
    ui.c.text(&white, 0.0, y);
    let s = ui.style(FELL_ITALIC, 25.0, ink::PLAIN);
    ui.text_center("One room. Two languages. Only you speak both.", s, 0.0, y + size * 1.12, w);
    y + size * 1.12 + 74.0 * u
}

/// While the room is still being cut. Usually that is over before anybody has read the introduction.
pub fn inking(ui: &mut Ui, done: f32) {
    let (w, h) = (ui.c.w, ui.c.h);
    ui.u = ui.small();
    let u = ui.u;
    let s = ui.style(FELL_ITALIC, 26.0, ink::PLAIN);
    ui.text_center("The room is being printed.", s, 0.0, h * 0.5 - 40.0 * u, w);
    let long = 300.0 * u;
    let x = (w - long) * 0.5;
    ui.rule(x, x + long, h * 0.5 + 16.0 * u, 1.8 * u, ink::RULE, 402);
    ui.rule(x, x + long * done.clamp(0.02, 1.0), h * 0.5 + 16.0 * u, 5.0 * u, ink::AMBER, 401);
}

/// The lamp over the table and the light it throws, as the picture has it.
fn lamp(ui: &mut Ui, x: f32, y: f32, f: f32) {
    let c = &mut ui.c;
    c.gouge((x - 4.0 * f, -4.0), (x - 1.0 * f, y - 22.0 * f), 2.6 * f, (0.0, 0.5), ink::AMBER, 231);
    c.gouge((x + 5.0 * f, -4.0), (x + 3.0 * f, y - 26.0 * f), 1.8 * f, (0.0, 0.5), ink::AMBER, 232);
    c.gouge((x - 122.0 * f, y + 2.0 * f), (x + 124.0 * f, y - 3.0 * f), 27.0 * f, (0.42, 0.5), ink::AMBER, 233);
    c.gouge((x - 74.0 * f, y + 1.0 * f), (x + 72.0 * f, y), 27.0 * f, (0.45, 0.5), ink::PAPER, 234);
    for i in 0..7 {
        let at = x + (i as f32 - 3.0) * 9.0 * f;
        c.gouge((at, y - 15.0 * f), (at + 1.0, y - 27.0 * f), 2.4 * f, (0.0, 0.8), ink::AMBER, 240 + i);
    }
    // Light, in strokes that never quite repeat.
    for i in 0..21u32 {
        let a = (i as f32 - 10.0) / 10.0 * 1.22;
        let wild = |k: u32| ((i * 7 + k * 13).wrapping_mul(2654435761) % 97) as f32 / 97.0;
        let (s, k) = a.sin_cos();
        let near = (74.0 + 34.0 * wild(1)) * f + 60.0 * f * s.abs();
        let far = near + (120.0 + 95.0 * wild(2)) * f * (1.0 - 0.25 * s.abs()) + 90.0 * f * s.abs();
        let wide = (5.0 + 6.5 * wild(3)) * f;
        c.gouge(
            (x + s * near * 1.25, y + k * near),
            (x + s * far * 1.25, y + k * far),
            wide,
            (0.22, 0.5),
            ink::AMBER,
            250 + i,
        );
    }
}

/// Below the settings, when they are not going to be there the next time. `why` is what the system said.
pub fn settings_not_kept(ui: &mut Ui, why: &str) {
    let size = ui.u;
    ui.u = ui.small();
    let s = ui.style(ITALIC, 16.0, ink::RED);
    let t = format!("The settings could not be saved. {} They hold until you leave.", in_words(why));
    ui.text_center(&t, s, 0.0, ui.c.h - 38.0 * ui.u, ui.c.w);
    ui.u = size;
}

/// The settings: one row each. Up and down go from row to row, left and right change what is there, and
/// with the mouse everything can be clicked. Returns true when it is done.
pub fn settings(ui: &mut Ui, set: &mut Settings, cursor: &mut Cursor, aloud: bool, room: bool) -> bool {
    // Its own size, so that the buttons stay put while the text size changes.
    let (w, h) = (ui.c.w, ui.c.h);
    let text = ui.u;
    ui.u = (ui.fit * 1.12).min(w / 720.0);
    let u = ui.u;
    let rows = 2 + room as usize + aloud as usize;
    let tall = (330.0 + 62.0 * rows as f32) * u;
    let r = Rect::new((w - 700.0 * u) * 0.5, (h - tall) * 0.5, 700.0 * u, tall);
    let r = ui.page(r, 281);
    let s = ui.style(FELL, 38.0, ink::TYPE);
    ui.text_center("Settings", s, r.x, r.y - 8.0 * u, r.w);
    ui.flourish(w * 0.5, r.y + 52.0 * u, 14.0 * u, ink::AMBER);
    let (left, right) = (r.x + 8.0 * u, r.right() - 8.0 * u);
    let label = ui.style(FELL, 23.0, ink::TYPE);
    let b = 44.0 * u;
    let at = cursor.walk(ui, rows + 1);
    let turned = ui.key(Key::Right) as i32 - ui.key(Key::Left) as i32;

    // The name of a row. The one the keys are on is marked, and says what the keys do there.
    let mut n = 0;
    let mut begin = |ui: &mut Ui, cursor: &mut Cursor, name: &str, controls: f32, y: f32| -> i32 {
        let row = Rect::new(left - 14.0 * u, y - 6.0 * u, right - left + 28.0 * u, b + 12.0 * u);
        cursor.touch(ui, n, row);
        let on = at == n;
        n += 1;
        ui.text(name, label, left, y + 7.0 * u, 180.0 * u);
        if on {
            ui.c.gouge(
                (left - 25.0 * u, y + 23.0 * u),
                (left - 7.0 * u, y + 22.0 * u),
                6.0 * u,
                (0.5, 0.1),
                ink::AMBER,
                295,
            );
            let s = ui.style(SERIF, 17.0, ink::SOFT);
            let l = ui.lay(&[Span::new("\u{2190} \u{2192}", s)], 90.0 * u, 1.2);
            ui.c.text(&l, right - controls - l.w - 16.0 * u, y + 22.0 * u - l.h * 0.5);
        }
        if on { turned } else { 0 }
    };
    // Minus, how much, plus. Gives what to add.
    let stepper = |ui: &mut Ui, n: u64, now: &str, y: f32| -> i32 {
        let less = ui.button(id(&[n]), Rect::new(right - 210.0 * u, y, b, b), "\u{2013}", "", false);
        let more = ui.button(id(&[n + 1]), Rect::new(right - b, y, b, b), "+", "", false);
        ui.text_center(now, label, right - 210.0 * u + b, y + 7.0 * u, 210.0 * u - 2.0 * b);
        more as i32 - less as i32
    };
    // Two ways, one of them marked. Gives the one that is wanted.
    let either = |ui: &mut Ui, n: u64, ways: [&str; 2], now: usize, keys: i32, y: f32| -> usize {
        let mut now = (now as i32 + keys).clamp(0, 1) as usize;
        for (i, way) in ways.into_iter().enumerate() {
            let r = Rect::new(right - 356.0 * u + i as f32 * 184.0 * u, y, 172.0 * u, b);
            if ui.button(id(&[n, i as u64]), r, way, "", false) {
                now = i;
            }
        }
        let x = right - 356.0 * u + now as f32 * 184.0 * u;
        ui.rule(x + 8.0 * u, x + 164.0 * u, y + b + 7.0 * u, 4.5 * u, ink::AMBER, n as u32);
        now
    };

    let mut y = r.y + 88.0 * u;
    let by = begin(ui, cursor, "Text size", 210.0 * u, y);
    let by = by + stepper(ui, 121, &format!("{} %", set.text), y);
    set.text = (set.text + 10 * by).clamp(70, 170);
    y += 58.0 * u;
    // Both languages, at the size they will have.
    let strip = Rect::new(left, y, right - left, 74.0 * u);
    ui.c.cut(strip, ink::INK, 1.4 * u, 14.0 * u, 291);
    ui.c.push_clip(strip);
    let size = 30.0 * text.min(ui.fit * 1.5);
    for (t, c, side) in [("I was here.", ink::VELUAN, -1.0), ("I was here.", ink::HASKAN, 1.0)] {
        let l = ui.lay(&[Span::new(t, Style::new(FELL, size, c))], strip.w, 1.2);
        let middle = strip.x + strip.w * (0.5 + 0.23 * side);
        ui.c.text(&l, middle - l.w * 0.5, strip.y + (strip.h - l.h) * 0.5);
        let end = middle + side * l.w * 0.5;
        ui.pointer(end, strip.y + strip.h * 0.5, side, size * 0.6, c);
    }
    ui.c.pop_clip();
    y += 90.0 * u;
    if room {
        let keys = begin(ui, cursor, "Show", 356.0 * u, y);
        let now = (set.look == Look::Text) as usize;
        set.look = [Look::Room, Look::Text][either(ui, 127, ["The room", "Only words"], now, keys, y)];
        y += 62.0 * u;
    }
    let keys = begin(ui, cursor, "Window", 356.0 * u, y);
    set.full = either(ui, 123, ["In a window", "Full screen"], set.full as usize, keys, y) == 1;
    y += 62.0 * u;
    if aloud {
        let by = begin(ui, cursor, "Volume", 210.0 * u, y);
        let now = if set.volume == 0 { "off".to_string() } else { format!("{} %", set.volume) };
        set.volume = (set.volume + 10 * (by + stepper(ui, 125, &now, y))).clamp(0, 100);
    }
    let done = Rect::new(r.x + (r.w - 220.0 * u) * 0.5, r.bottom() - 40.0 * u, 220.0 * u, 48.0 * u);
    cursor.touch(ui, rows, done);
    let last = at == rows;
    let done = ui.button(id(&[124]), done, "Done", "Esc", last) || last && ui.go() || ui.key(Key::Escape);
    cursor.settle(ui);
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use interp_sim::players::{self, Player};
    use std::collections::HashMap;

    const SIZES: [(f32, f32, i32); 7] = [
        (960.0, 600.0, 170),
        (960.0, 600.0, 100),
        (1280.0, 720.0, 170),
        (1920.0, 1080.0, 100),
        (1920.0, 1080.0, 70),
        (3440.0, 1440.0, 170),
        (1080.0, 1400.0, 170),
    ];

    fn page<T>((w, h, text): (f32, f32, i32), dt: f32, keys: &[Key], draw: impl FnOnce(&mut Ui) -> T) -> (T, Canvas) {
        let fonts = fonts();
        let mut warm = HashMap::new();
        let input = Input { mouse: (-9.0, -9.0), keys: keys.to_vec(), ..Default::default() };
        let mut ui = Ui::new(w, h, &fonts, input, text, dt, &mut warm);
        let out = draw(&mut ui);
        for (_, r) in &ui.spots {
            assert!(r.x >= -1.0 && r.right() <= w + 1.0 && r.y >= -1.0 && r.bottom() <= h + 1.0, "{r:?}, {w} by {h}");
        }
        (out, ui.c)
    }

    fn whole(c: &Canvas, what: &str, size: (f32, f32, i32)) {
        let faults = crate::trial::faults(c);
        assert!(faults.is_empty(), "{what}, {size:?}: {faults:#?}");
    }

    #[test]
    fn settings_that_are_lost_say_so() {
        for size in SIZES {
            let mut set = Settings { text: size.2, ..Default::default() };
            let (_, c) = page(size, 0.0, &[], |ui| {
                settings(ui, &mut set, &mut Cursor::default(), true, true);
                settings_not_kept(ui, "Permission denied (os error 13)");
            });
            whole(&c, "the settings", size);
            assert!(c.written.iter().any(|t| t.words.contains("could not be saved")));
        }
    }

    #[test]
    fn the_first_pages_say_what_is_lost() {
        let script = crate::trial::writing();
        let paras: Vec<&str> = script.intro.iter().map(String::as_str).collect();
        for size in SIZES {
            for waiting in [None, Some(20 * 60 + 41)] {
                let (mut n, mut said) = (0, false);
                loop {
                    let mut at = n;
                    let draw = |ui: &mut Ui| introduction(ui, &script.title, &paras, &mut at, waiting);
                    let (_, c) = page(size, 0.0, &[], draw);
                    whole(&c, "the introduction", size);
                    said |= c.written.iter().any(|t| t.words.contains("20.41"));
                    assert!(c.written.iter().any(|t| t.words.starts_with("Back")), "there is a way back, {size:?}");
                    let (t, _) =
                        page(size, 0.0, &[Key::Enter], |ui| introduction(ui, &script.title, &paras, &mut at, waiting));
                    if t == Turned::On {
                        break;
                    }
                    assert_eq!(at, n + 1);
                    n = at;
                }
                assert_eq!(said, waiting.is_some());
                let mut at = 0;
                let (t, _) =
                    page(size, 0.0, &[Key::Escape], |ui| introduction(ui, &script.title, &paras, &mut at, None));
                assert_eq!(t, Turned::Back);
            }
        }
    }

    #[test]
    fn the_end_of_a_night_says_what_you_did_and_waits() {
        let script = crate::trial::writing();
        let mut turned = 0;
        for (who, seed) in [
            (Player::Honest, 0),
            (Player::Silent, 0),
            (Player::Reckless, 1),
            (Player::Random, 2),
            (Player::Occasional, 3),
        ] {
            let night = players::play(&script, who, seed);
            let account = Account::of(&night);
            println!(
                "{who:?}: {} {:?}",
                account.words(),
                account.turned.as_ref().map(|t| (t.before, t.clock, t.could))
            );
            if let Some(t) = &account.turned {
                turned += 1;
                // Everything up to there can be played again.
                Night::replay(script.clone(), &night.choices[..t.before]).unwrap();
                assert!(t.before < night.choices.len());
            }
            for size in SIZES {
                let (mut at, mut cursor) = (0, Cursor::default());
                // Whoever leans on Enter stays on the page that says how it ended.
                let lean = |at: &mut usize, cursor: &mut Cursor| {
                    for _ in 0..60 {
                        let keys = [Key::Enter];
                        let (a, c) = page(size, 0.1, &keys, |ui| ending(ui, &night, &account, at, cursor));
                        whole(&c, "the ending", size);
                        assert_eq!(a, After::Stay);
                    }
                    assert_eq!(cursor.at, NOWHERE);
                };
                lean(&mut at, &mut cursor);
                assert_eq!(at, 0, "nobody has read that page");
                // Whoever reads comes to the last page, and leaning on Enter does nothing there either.
                let pages = page(size, 0.0, &[], |ui| {
                    let title = &script.endings[night.ending.unwrap()].title;
                    Pages::set(ui, title, &night.ending_text()).len()
                })
                .0;
                for n in 1..=pages {
                    for keys in [&[][..], &[], &[Key::Enter], &[Key::Enter]] {
                        page(size, 0.7, keys, |ui| ending(ui, &night, &account, &mut at, &mut cursor));
                    }
                    assert_eq!(at, n, "one press, one page");
                }
                lean(&mut at, &mut cursor);
                let last = at;
                // Later the first button is there for Enter.
                let mut step =
                    |keys: &[Key]| page(size, 0.5, keys, |ui| ending(ui, &night, &account, &mut at, &mut cursor)).0;
                for _ in 0..6 {
                    assert_eq!(step(&[]), After::Stay);
                }
                let first = account.turned.as_ref().map_or(After::Again, |t| After::Moment(t.before));
                assert_eq!(step(&[Key::Enter]), first);
                step(&[Key::Up]);
                assert_eq!(step(&[Key::Enter]), first, "up from the first is not the last");
                (0..5).for_each(|_| assert_eq!(step(&[Key::Down]), After::Stay));
                assert_eq!(step(&[Key::Enter]), After::Leave);
                assert_eq!(step(&[Key::Char('n')]), After::Notebook);
                step(&[Key::PageUp]);
                assert_eq!(at, last - 1, "and one can turn back");
            }
        }
        assert!(turned >= 3, "only {turned} nights say where they turned");
    }
}
