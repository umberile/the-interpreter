//! The interface: what the mouse and keys did this frame, where things are,
//! and the few widgets the game needs.

use interp_gfx::*;
use std::collections::HashMap;

pub const SERIF: FontId = FontId(0);
pub const MEDIUM: FontId = FontId(1);
pub const ITALIC: FontId = FontId(2);
pub const TYPED: FontId = FontId(3);
pub const HAND: FontId = FontId(4);

pub fn fonts() -> Vec<Font> {
    vec![
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Medium.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Italic.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/CourierPrime-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Kalam-Regular.ttf")),
    ]
}

pub mod ink {
    use interp_gfx::Color;
    pub const NIGHT: Color = Color::hex(0x12110e);
    pub const PANEL: Color = Color::hex(0x1c1a15);
    pub const RAISED: Color = Color::hex(0x28251e);
    pub const RULE: Color = Color::hex(0x443f33);
    pub const BONE: Color = Color::hex(0xd3c8b2);
    /// Words nobody has said yet. Neither language.
    pub const PLAIN: Color = Color::hex(0xb0a28b);
    pub const DIM: Color = Color::hex(0xa79d88);
    pub const FAINT: Color = Color::hex(0x7d7564);
    /// The colour of the picture, for buttons and marks.
    pub const AMBER: Color = Color::hex(0xd5821e);
    /// Haskan, the inspector's language: the white of paper.
    pub const HASKAN: Color = Color::hex(0xf4e8cc);
    /// Veluan, the prisoner's: amber.
    pub const VELUAN: Color = Color::hex(0xf0a03a);
    pub const RED: Color = Color::hex(0xf0452c);
    pub const PAPER: Color = Color::hex(0xe4d9bf);
    pub const TYPE: Color = Color::hex(0x2a241b);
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

pub struct Ui<'a> {
    pub c: Canvas,
    pub fonts: &'a [Font],
    pub input: Input,
    /// One design unit, in pixels. The design is 1600 by 900.
    pub u: f32,
    pub dt: f32,
    pub warm: &'a mut HashMap<u64, f32>,
    /// Set when something is still moving and another frame is wanted.
    pub moving: bool,
    /// Widgets under an open sheet do not react.
    pub blocked: bool,
    /// Everything that could be clicked this frame, for the tests.
    pub spots: Vec<(u64, Rect)>,
}

impl Ui<'_> {
    pub fn key(&self, k: Key) -> bool {
        !self.blocked && self.input.keys.contains(&k)
    }
    /// Move a mark along `n` buttons with two of the arrow keys.
    pub fn step(&self, at: &mut usize, n: usize, back: Key, on: Key) {
        if self.key(back) {
            *at = (*at + n - 1) % n;
        }
        if self.key(on) {
            *at = (*at + 1) % n;
        }
    }
    /// How far a page that is too long moves: wheel, arrows, and Page Up and Down.
    pub fn roll(&self, page: f32) -> f32 {
        let k = |k| self.key(k) as u8 as f32;
        self.u * (60.0 * (k(Key::Down) - k(Key::Up)) - 90.0 * self.input.wheel)
            + page * 0.85 * (k(Key::PageDown) - k(Key::PageUp))
    }
    pub fn style(&self, f: FontId, size: f32, c: Color) -> Style {
        Style::new(f, size * self.u, c)
    }
    pub fn lay(&self, spans: &[Span], w: f32, leading: f32) -> Layout {
        layout(self.fonts, spans, w, leading, Align::Left)
    }
    pub fn text(&mut self, t: &str, s: Style, x: f32, y: f32, w: f32) -> f32 {
        let l = layout(self.fonts, &[Span::new(t, s)], w, 1.36, Align::Left);
        self.c.text(&l, x, y);
        l.h
    }
    pub fn text_right(&mut self, t: &str, s: Style, right: f32, y: f32) -> f32 {
        let l = layout(self.fonts, &[Span::new(t, s)], 4000.0, 1.36, Align::Left);
        self.c.text(&l, right - l.w, y);
        l.w
    }
    pub fn text_center(&mut self, t: &str, s: Style, x: f32, y: f32, w: f32) -> f32 {
        let l = layout(self.fonts, &[Span::new(t, s)], w, 1.36, Align::Center);
        self.c.text(&l, x, y);
        l.h
    }
    pub fn over(&self, r: Rect) -> bool {
        !self.blocked && r.has(self.input.mouse.0, self.input.mouse.1)
    }
    pub fn clicked(&mut self, r: Rect) -> bool {
        self.clicked_as(0, r)
    }
    fn clicked_as(&mut self, id: u64, r: Rect) -> bool {
        if !self.blocked {
            self.spots.push((id, r));
        }
        self.input.clicked && self.over(r)
    }

    /// 0 to 1, easing towards `on`.
    pub fn warmth(&mut self, id: u64, on: bool) -> f32 {
        let v = self.warm.entry(id).or_insert(0.0);
        let goal = on as u8 as f32;
        let step = (self.dt * 9.0).min(1.0);
        *v += (goal - *v) * step;
        if (goal - *v).abs() > 0.01 {
            self.moving = true;
        } else {
            *v = goal;
        }
        *v
    }

    pub fn button(&mut self, id: u64, r: Rect, label: &str, hint: &str, strong: bool) -> bool {
        let hot = self.over(r);
        let w = self.warmth(id, hot);
        let base = if strong { Color::hex(0x5a4420) } else { ink::RAISED };
        let lit = if strong { Color::hex(0x7d5d28) } else { Color::hex(0x39342a) };
        self.c.round(r, base.mix(lit, w), 5.0 * self.u);
        self.c.outline(
            r,
            if strong { ink::AMBER.alpha(0.55 + 0.4 * w) } else { ink::RULE.mix(ink::DIM, w) },
            5.0 * self.u,
            self.u.max(1.0),
        );
        let s = self.style(MEDIUM, 18.0, ink::BONE);
        let h = self.style(SERIF, 14.0, ink::DIM);
        let gap = "   ";
        let mut spans = vec![Span::new(label, s)];
        if !hint.is_empty() {
            spans.push(Span::new(gap, h));
            spans.push(Span::new(hint, h));
        }
        let l = layout(self.fonts, &spans, r.w, 1.36, Align::Center);
        self.c.text(&l, r.x, r.y + (r.h - l.h) * 0.5);
        self.clicked_as(id, r)
    }
}

pub fn id(parts: &[u64]) -> u64 {
    parts.iter().fold(0xcbf2_9ce4_8422_2325, |h, p| (h ^ p).wrapping_mul(0x0000_0100_0000_01b3))
}
