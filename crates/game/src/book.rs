//! The pages around a night: the title, the introduction, the settings and the endings. All of them are
//! pages of the same printed book.

use crate::play::capital;
use crate::save::{Look, Settings};
use crate::ui::*;
use interp_gfx::*;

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
    /// Break a title and its paragraphs into pages that fit the window.
    pub fn set(ui: &Ui, title: &str, paras: &[&str]) -> Pages {
        let (w, h, f, u) = (ui.c.w, ui.c.h, ui.fit, ui.u);
        let col = (700.0 * u).min(w - (60.0 + 96.0) * f);
        let sheet_w = col + 96.0 * f + 40.0 * f.min(u);
        let tall = h - 48.0 * f;
        let sheet = Rect::new((w - sheet_w) * 0.5, 24.0 * f, sheet_w, tall);
        let inner = Rect::new((w - col) * 0.5, sheet.y + 48.0 * f, col, tall - 96.0 * f);
        let buttons = 58.0 * u.min(1.3 * f);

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

/// Turning pages. Returns true when the last one has been read and turned.
pub fn turn(ui: &mut Ui, at: Rect, page: &mut usize, pages: usize) -> bool {
    let size = ui.u;
    ui.u = size.min(ui.fit * 1.3);
    let u = ui.u;
    let h = at.h.min(46.0 * u);
    let wide = 230.0 * u;
    let on = Rect::new(at.right() - wide, at.bottom() - h, wide, h);
    let on = if *page == 0 { Rect { x: at.x + (at.w - wide) * 0.5, ..on } } else { on };
    let last = *page + 1 >= pages;
    let back = Rect::new(at.x, on.y, 130.0 * u, h);
    let back = *page > 0 && ui.button(id(&[106]), back, "Back", "", false);
    let mut done = false;
    if !last {
        if ui.button(id(&[105]), on, "Turn the page", "Enter", true) || ui.go() || ui.key(Key::Right) {
            *page += 1;
        }
    } else {
        done = ui.button(id(&[103]), on, "Sit down", "Enter", true) || ui.go();
    }
    if (back || ui.key(Key::Left)) && *page > 0 {
        *page -= 1;
    }
    ui.u = size;
    done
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

/// The settings. Returns true when it is done.
pub fn settings(ui: &mut Ui, set: &mut Settings, cursor: &mut Cursor, aloud: bool, room: bool) -> bool {
    // Its own size, so that the buttons stay put while the text size changes.
    let (w, h) = (ui.c.w, ui.c.h);
    let text = ui.u;
    ui.u = ui.fit * 1.12;
    let u = ui.u;
    let rows = 2.0 + aloud as u8 as f32 + room as u8 as f32;
    let tall = (330.0 + 62.0 * rows) * u;
    let r = Rect::new((w - 700.0 * u) * 0.5, (h - tall) * 0.5, 700.0 * u, tall);
    let r = ui.page(r, 281);
    let s = ui.style(FELL, 38.0, ink::TYPE);
    ui.text_center("Settings", s, r.x, r.y - 8.0 * u, r.w);
    ui.flourish(w * 0.5, r.y + 52.0 * u, 14.0 * u, ink::AMBER);
    let (left, right) = (r.x + 8.0 * u, r.right() - 8.0 * u);
    let label = ui.style(FELL, 23.0, ink::TYPE);
    let mut y = r.y + 88.0 * u;
    let b = 44.0 * u;
    ui.begin_menu(*cursor);

    // Minus, how much, plus. Gives what to add.
    let stepper = |ui: &mut Ui, n: u64, name: &str, now: &str, y: f32| -> i32 {
        ui.text(name, label, left, y + 7.0 * u, 300.0 * u);
        let less = ui.button(id(&[n]), Rect::new(right - 210.0 * u, y, b, b), "\u{2013}", "", false);
        let more = ui.button(id(&[n + 1]), Rect::new(right - b, y, b, b), "+", "", false);
        ui.text_center(now, label, right - 210.0 * u + b, y + 7.0 * u, 210.0 * u - 2.0 * b);
        more as i32 - less as i32
    };
    // Two ways, one of them ticked.
    let either = |ui: &mut Ui, n: u64, name: &str, ways: [(&str, bool); 2], y: f32| -> Option<usize> {
        ui.text(name, label, left, y + 7.0 * u, 260.0 * u);
        let mut hit = None;
        for (i, (way, on)) in ways.into_iter().enumerate() {
            let r = Rect::new(right - 356.0 * u + i as f32 * 184.0 * u, y, 172.0 * u, b);
            if ui.button(id(&[n, i as u64]), r, way, "", false) {
                hit = Some(i);
            }
            if on {
                let y = r.bottom() + 7.0 * u;
                ui.rule(r.x + 8.0 * u, r.right() - 8.0 * u, y, 4.5 * u, ink::AMBER, n as u32);
            }
        }
        hit
    };

    set.text = (set.text + 10 * stepper(ui, 121, "Text size", &format!("{} %", set.text), y)).clamp(70, 170);
    y += 58.0 * u;
    // Both languages, at the size they will have.
    let strip = Rect::new(left, y, right - left, 74.0 * u);
    ui.c.cut(strip, ink::INK, 1.4 * u, 14.0 * u, 291);
    ui.c.push_clip(strip);
    let size = 23.0 * text.min(ui.fit * 1.7);
    for (t, c, side) in [("I was here.", ink::VELUAN, -1.0), ("I was here.", ink::HASKAN, 1.0)] {
        let l = ui.lay(&[Span::new(t, Style::new(FELL, size, c))], strip.w, 1.2);
        let middle = strip.x + strip.w * (0.5 + 0.25 * side);
        ui.c.text(&l, middle - l.w * 0.5, strip.y + (strip.h - l.h) * 0.5);
        let end = middle + side * l.w * 0.5;
        ui.pointer(end, strip.y + strip.h * 0.5, side, size * 0.7, c);
    }
    ui.c.pop_clip();
    y += 90.0 * u;
    if room {
        let on = set.look == Look::Room;
        if let Some(i) = either(ui, 127, "Show", [("The room", on), ("Only words", !on)], y) {
            set.look = [Look::Room, Look::Text][i];
        }
        y += 62.0 * u;
    }
    if let Some(i) = either(ui, 123, "Window", [("In a window", !set.full), ("Full screen", set.full)], y) {
        set.full = i == 1;
    }
    y += 62.0 * u;
    if aloud {
        let now = if set.volume == 0 { "off".to_string() } else { format!("{} %", set.volume) };
        set.volume = (set.volume + 10 * stepper(ui, 125, "Volume", &now, y)).clamp(0, 100);
    }
    let done = Rect::new(r.x + (r.w - 220.0 * u) * 0.5, r.bottom() - 40.0 * u, 220.0 * u, 48.0 * u);
    let done = ui.button(id(&[124]), done, "Done", "Esc", true) || ui.key(Key::Escape);
    *cursor = ui.end_menu();
    done
}
