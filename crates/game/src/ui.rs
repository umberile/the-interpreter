//! The interface: what the mouse and keys did this frame, where things are, and the few widgets the
//! game needs. Everything looks printed: rules, borders and buttons are cut by hand (`print.rs`).

use interp_gfx::*;
use std::collections::HashMap;

pub const SERIF: FontId = FontId(0);
pub const MEDIUM: FontId = FontId(1);
pub const ITALIC: FontId = FontId(2);
pub const TYPED: FontId = FontId(3);
/// Your own handwriting. Not the one on other people's papers, and the easiest of them to read.
pub const HAND: FontId = FontId(4);
/// Titles and captions.
pub const FELL: FontId = FontId(5);
pub const FELL_ITALIC: FontId = FontId(6);
/// Other people's handwriting.
pub const SCRIPT: FontId = FontId(7);

pub fn fonts() -> Vec<Font> {
    vec![
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Medium.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Italic.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/CourierPrime-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Kalam-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/IMFellEnglish-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/IMFellEnglish-Italic.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/LaBelleAurore-Regular.ttf")),
    ]
}

/// The inks. The test at the end of this file measures them.
pub mod ink {
    use interp_gfx::Color;
    /// The ground: printed black.
    pub const INK: Color = Color::hex(0x110e0d);
    pub const PAPER: Color = Color::hex(0xecddbd);
    /// Haskan, the inspector's language: the warm white of the paper.
    pub const HASKAN: Color = PAPER;
    /// Veluan, the prisoner's: the amber, a little lighter than in the picture so that it reads.
    pub const VELUAN: Color = Color::hex(0xe8952b);
    /// Words nobody has said yet, and the interface where it matters. Neither language.
    pub const PLAIN: Color = Color::hex(0xb0a28b);
    /// The same under the mouse.
    pub const BRIGHT: Color = Color::hex(0xf7eedb);
    /// The same for what is in his language.
    pub const BRIGHT_AMBER: Color = Color::hex(0xffc266);
    /// The rest of the interface.
    pub const QUIET: Color = Color::hex(0x8c806c);
    /// Lines that only divide.
    pub const RULE: Color = Color::hex(0x4c4337);
    /// The amber of the picture, for marks.
    pub const AMBER: Color = Color::hex(0xd5821e);
    /// The recorder, and things that go wrong.
    pub const RED: Color = Color::hex(0xf0523c);
    pub const LIGHT: Color = Color::hex(0xd92b1c);
    /// The light when it is off.
    pub const DARK_LIGHT: Color = Color::hex(0x4a231c);

    // On paper.
    pub const TYPE: Color = Color::hex(0x1b1613);
    pub const SOFT: Color = Color::hex(0x5c5040);
    pub const FOLD: Color = Color::hex(0xb9a785);
    /// The table, where nothing but papers is on it.
    pub const DARK_WOOD: Color = Color::hex(0x2a211a);
    pub const HERS: Color = TYPE;
    pub const HIS: Color = Color::hex(0x6b3805);
    pub const WRONG: Color = Color::hex(0xa32014);
}

/// The colours that go together on one ground.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ground {
    pub words: Color,
    pub soft: Color,
    pub rule: Color,
    /// The button Enter presses, and what is written on it.
    pub block: Color,
    pub on_block: Color,
}

impl Ground {
    pub const INK: Ground =
        Ground { words: ink::PLAIN, soft: ink::QUIET, rule: ink::RULE, block: ink::PLAIN, on_block: ink::INK };
    pub const PAPER: Ground =
        Ground { words: ink::TYPE, soft: ink::SOFT, rule: ink::SOFT, block: ink::TYPE, on_block: ink::PAPER };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Enter,
    Space,
    Escape,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Tab,
    Char(char),
    Bigger,
    Smaller,
    Full,
}

#[derive(Clone, Default)]
pub struct Input {
    pub mouse: (f32, f32),
    pub down: bool,
    pub clicked: bool,
    pub wheel: f32,
    pub keys: Vec<Key>,
}

/// Which button of a page the keys are on.
#[derive(Clone, Copy, Default, Debug)]
pub struct Cursor {
    pub at: usize,
    /// Seconds since anything was pressed, for a page that waits until the hand is calm.
    pub idle: f32,
    /// Where the mouse was, to know whether it moved.
    mouse: (f32, f32),
}

/// On no button at all.
pub const NOWHERE: usize = usize::MAX;

impl Cursor {
    /// Enter presses nothing until the keys or the mouse have gone to a button.
    pub fn nowhere() -> Cursor {
        Cursor { at: NOWHERE, ..Default::default() }
    }
    /// Up and down through rows. Returns the one it is on.
    pub fn walk(&mut self, ui: &mut Ui, rows: usize) -> usize {
        let back = ui.key(Key::Up);
        let on = ui.key(Key::Down) || ui.key(Key::Tab);
        self.at = (self.at.min(rows - 1) + on as usize + if back { rows - 1 } else { 0 }) % rows;
        ui.moving |= back || on;
        self.at
    }
    /// The mouse goes to a row by moving over it, but only by moving.
    pub fn touch(&mut self, ui: &mut Ui, row: usize, r: Rect) {
        if ui.over(r) && self.mouse != ui.input.mouse && self.at != row {
            self.at = row;
            ui.moving = true;
        }
    }
    /// All rows have been drawn.
    pub fn settle(&mut self, ui: &Ui) {
        self.mouse = ui.input.mouse;
    }
}

pub struct Ui<'a> {
    pub c: Canvas,
    pub fonts: &'a [Font],
    pub input: Input,
    /// One design unit, in pixels. The design is 900 high and 1600 wide, more or less.
    pub u: f32,
    /// The same before the player's text size.
    pub fit: f32,
    /// How large text is compared with everything else, 1 being the usual.
    pub text: f32,
    pub dt: f32,
    pub warm: &'a mut HashMap<u64, f32>,
    /// Set when something is still moving and another frame is wanted.
    pub moving: bool,
    /// Widgets under an open sheet do not react.
    pub blocked: bool,
    /// Everything that could be clicked this frame, for the tests.
    pub spots: Vec<(u64, Rect)>,
    pub ground: Ground,
    /// On a page of buttons: which one the keys are on, and how many there are so far.
    menu: Option<(Cursor, usize)>,
}

/// How large one design unit is in a window: before the player's text size, and with it. In a small
/// window letters stop shrinking before they become hard to read. A narrow window is not a small one:
/// lines break sooner there.
pub fn units(w: f32, h: f32, text: i32) -> (f32, f32) {
    let fit = (w / 1080.0).min(h / 900.0);
    (fit, fit.max(0.75) * text as f32 / 100.0)
}

impl<'a> Ui<'a> {
    pub fn new(
        w: f32,
        h: f32,
        fonts: &'a [Font],
        input: Input,
        text: i32,
        dt: f32,
        warm: &'a mut HashMap<u64, f32>,
    ) -> Ui<'a> {
        let (fit, u) = units(w, h, text);
        Ui {
            c: Canvas::new(w, h),
            fonts,
            input,
            u,
            fit,
            text: u / fit,
            dt,
            warm,
            moving: false,
            blocked: false,
            spots: vec![],
            ground: Ground::INK,
            menu: None,
        }
    }

    pub fn key(&self, k: Key) -> bool {
        !self.blocked && self.input.keys.contains(&k)
    }
    /// The first of these numbers that was pressed: 1 gives 0.
    pub fn number(&self, up_to: usize) -> Option<usize> {
        (0..up_to.min(9)).find(|i| self.key(Key::Char((b'1' + *i as u8) as char)))
    }
    pub fn go(&self) -> bool {
        self.key(Key::Enter) || self.key(Key::Space)
    }
    pub fn style(&self, f: FontId, size: f32, c: Color) -> Style {
        Style::new(f, size * self.u, c)
    }
    pub fn lay(&self, spans: &[Span], w: f32, leading: f32) -> Layout {
        layout(self.fonts, spans, w, leading, Align::Left)
    }
    /// The same with lines of about the same length.
    pub fn lay_even(&self, spans: &[Span], w: f32, leading: f32) -> Layout {
        layout_even(self.fonts, spans, w, leading, Align::Left)
    }
    /// The unit for what is always there: buttons, the clock. It grows with the text, but only so far
    /// that all of it still fits beside each other.
    pub fn small(&self) -> f32 {
        (self.fit.max(0.75) * self.text).min(self.fit * 1.3).min(self.c.w / 1230.0)
    }
    pub fn text(&mut self, t: &str, s: Style, x: f32, y: f32, w: f32) -> f32 {
        let l = layout(self.fonts, &[Span::new(t, s)], w, 1.36, Align::Left);
        self.c.text(&l, x, y);
        l.h
    }
    pub fn text_center(&mut self, t: &str, s: Style, x: f32, y: f32, w: f32) -> f32 {
        let l = layout(self.fonts, &[Span::new(t, s)], w, 1.36, Align::Center);
        self.c.text(&l, x, y);
        l.h
    }
    /// A line of text whose middle is at this height.
    pub fn text_beside(&mut self, spans: &[Span], x: f32, middle: f32) -> f32 {
        let l = layout(self.fonts, spans, 4000.0, 1.3, Align::Left);
        self.c.text(&l, x, middle - l.h * 0.5);
        l.w
    }
    pub fn over(&self, r: Rect) -> bool {
        !self.blocked && r.has(self.input.mouse.0, self.input.mouse.1)
    }
    pub fn clicked(&mut self, r: Rect) -> bool {
        self.clicked_as(0, r)
    }
    pub fn clicked_as(&mut self, id: u64, r: Rect) -> bool {
        if !self.blocked {
            self.spots.push((id, r));
        }
        self.input.clicked && self.over(r)
    }

    /// 0 to 1, easing towards `on`.
    pub fn warmth(&mut self, id: u64, on: bool) -> f32 {
        let v = self.warm.entry(id).or_insert(0.0);
        let goal = on as u8 as f32;
        let step = (self.dt * 14.0).min(1.0);
        *v += (goal - *v) * step;
        if (goal - *v).abs() > 0.01 {
            self.moving = true;
        } else {
            *v = goal;
        }
        *v
    }

    /// From here on, buttons are on a page of their own: arrow keys go from one to the next and
    /// Enter presses the one they are on.
    pub fn begin_menu(&mut self, cursor: Cursor) {
        self.menu = Some((cursor, 0));
    }
    pub fn end_menu(&mut self) -> Cursor {
        let Some((mut c, n)) = self.menu.take() else { return Cursor::default() };
        let back = self.key(Key::Up) || self.key(Key::Left);
        let on = self.key(Key::Down) || self.key(Key::Right) || self.key(Key::Tab);
        if n > 0 && c.at == NOWHERE {
            c.at = if on {
                0
            } else if back {
                n - 1
            } else {
                NOWHERE
            };
        } else if n > 0 {
            c.at = (c.at.min(n - 1) + if on { 1 } else { 0 } + if back { n - 1 } else { 0 }) % n;
        }
        self.moving |= back || on;
        c.mouse = self.input.mouse;
        c
    }

    /// A button. The one that Enter presses is a solid block; the others are words in a cut frame.
    /// On a page of buttons `strong` is worked out from where the keys are.
    pub fn button(&mut self, id: u64, r: Rect, label: &str, hint: &str, strong: bool) -> bool {
        let hot = self.over(r);
        let (mut strong, mut pressed) = (strong, false);
        if let Some((cursor, n)) = &mut self.menu {
            if hot && cursor.mouse != self.input.mouse {
                cursor.at = *n;
            }
            strong = cursor.at == *n;
            *n += 1;
            pressed = strong;
        }
        pressed &= self.go();
        let w = self.warmth(id, hot);
        let (g, u, seed) = (self.ground, self.u, id as u32);
        if strong {
            self.c.cut(r.grow(1.5 * u * w), g.block, 1.6 * u, 13.0 * u, seed);
        } else {
            self.frame(r, g.rule.mix(g.words, w), 1.8 * u, seed);
        }
        let (words, soft) = if strong { (g.on_block, g.on_block.alpha(0.82)) } else { (g.words, g.soft) };
        let s = self.style(FELL, 21.0, words);
        let h = self.style(SERIF, 14.0, soft);
        let mut spans = vec![Span::new(label, s)];
        if !hint.is_empty() {
            spans.push(Span::new("   ", h));
            spans.push(Span::new(hint, h));
        }
        let l = layout(self.fonts, &spans, r.w, 1.3, Align::Center);
        self.c.text(&l, r.x, r.y + (r.h - l.h) * 0.5);
        self.clicked_as(id, r) || pressed
    }

    /// Just words that can be clicked, with their key. Returns how wide it is and whether it was clicked.
    pub fn link(&mut self, id: u64, right: f32, middle: f32, label: &str, hint: &str, lit: bool) -> (f32, bool) {
        let g = self.ground;
        let u = self.u;
        let l = |ui: &Ui, c: Color| {
            let (s, h) = (ui.style(SERIF, 16.0, c), ui.style(SERIF, 14.0, g.soft));
            ui.lay(&[Span::new(label, s), Span::new("  ", h), Span::new(hint, h)], 4000.0, 1.3)
        };
        let size = l(self, g.soft);
        let r = Rect::new(right - size.w - 9.0 * u, middle - 15.0 * u, size.w + 18.0 * u, 30.0 * u);
        let hot = self.over(r);
        let w = self.warmth(id, hot);
        let l = l(self, if lit { g.words } else { g.soft.mix(g.words, w) });
        self.c.text(&l, r.x + 9.0 * u, middle - l.h * 0.5);
        if lit || w > 0.02 {
            let c = if lit { g.words } else { g.words.alpha(w) };
            let (a, b) = (r.x + 7.0 * u, r.right() - 7.0 * u);
            self.rule(a, b, middle + 13.0 * u, 2.2 * u, c, id as u32);
        }
        (r.w, self.clicked_as(id, r))
    }
}

pub fn id(parts: &[u64]) -> u64 {
    parts.iter().fold(0xcbf2_9ce4_8422_2325, |h, p| (h ^ p).wrapping_mul(0x0000_0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How light a colour is to an eye that sees no hue.
    fn light(c: Color) -> f32 {
        let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.0[0]) + 0.7152 * f(c.0[1]) + 0.0722 * f(c.0[2])
    }
    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (light(a).max(light(b)), light(a).min(light(b)));
        (a + 0.05) / (b + 0.05)
    }

    #[test]
    fn everything_can_be_read_and_the_languages_told_apart() {
        use ink::*;
        for (name, words, ground, least) in [
            ("Haskan", HASKAN, INK, 7.0),
            ("Veluan", VELUAN, INK, 7.0),
            ("choices", PLAIN, INK, 7.0),
            ("interface", QUIET, INK, 4.5),
            ("recorder", RED, INK, 4.5),
            ("Haskan button", INK, HASKAN, 7.0),
            ("Veluan button", INK, VELUAN, 7.0),
            ("Haskan on paper", HERS, PAPER, 7.0),
            ("Veluan on paper", HIS, PAPER, 7.0),
            ("interface on paper", SOFT, PAPER, 4.5),
            ("wrong on paper", WRONG, PAPER, 4.5),
        ] {
            let c = contrast(words, ground);
            println!("{name}: {c:.1} to 1");
            assert!(c >= least, "{name}: {c:.2}, needs {least}");
        }
        // Without hue: brightness alone keeps the inspector's words apart from everything else.
        for (name, a, b) in [
            ("the two languages", HASKAN, VELUAN),
            ("Haskan and the choices", HASKAN, PLAIN),
            ("Haskan and the interface", HASKAN, QUIET),
            ("the two languages on paper", HIS, HERS),
        ] {
            let c = contrast(a, b);
            println!("{name}: {c:.2} times as light");
            assert!(c >= 1.7, "{name}: only {c:.2}");
        }
    }

    #[test]
    fn every_font_has_every_letter_of_the_writing() {
        let fonts = fonts();
        let mut letters: Vec<char> = crate::content::FILES.iter().flat_map(|(_, t)| t.chars()).collect();
        letters.extend("+%.,:;()\u{2019}\u{2018}\u{201c}\u{201d}0123456789".chars());
        letters.sort();
        letters.dedup();
        for (i, f) in fonts.iter().enumerate() {
            let none: Vec<_> = letters.iter().filter(|c| !c.is_control() && !f.has(**c)).collect();
            assert!(none.is_empty(), "font {i} has no {none:?}");
        }
    }
}
