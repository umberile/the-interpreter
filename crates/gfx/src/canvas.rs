//! A list of shapes and glyphs to draw this frame, in order.

use crate::font::Font;
use crate::text::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn grow(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cut(&self, o: Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        Rect::new(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Filled, with rounded corners and an edge that fades over `soft` pixels.
    Fill {
        rect: Rect,
        color: Color,
        round: f32,
        soft: f32,
    },
    /// Fades from the first colour at the top to the second at the bottom.
    Fade {
        rect: Rect,
        top: Color,
        bottom: Color,
    },
    Outline {
        rect: Rect,
        color: Color,
        round: f32,
        width: f32,
    },
    /// From one point to another.
    Stroke {
        from: (f32, f32),
        to: (f32, f32),
        width: f32,
        color: Color,
    },
    Glyph {
        font: FontId,
        glyph: u16,
        size: f32,
        x: f32,
        y: f32,
        color: Color,
        /// Leaning, in radians, clockwise.
        turn: f32,
    },
    /// A field cut by hand: its edges wander by up to `rough` pixels, the same way every time for
    /// the same `seed`. `grain` is how many pixels long a wobble is. `torn` makes the left and the
    /// right edge ragged by that many pixels more.
    Cut {
        rect: Rect,
        color: Color,
        rough: f32,
        grain: f32,
        turn: f32,
        torn: (f32, f32),
        seed: u32,
    },
    /// One stroke of the gouge. Each end runs out over that share of its length.
    Gouge {
        from: (f32, f32),
        to: (f32, f32),
        width: f32,
        ends: (f32, f32),
        color: Color,
        seed: u32,
    },
}

/// A line of text that was drawn, for tests: is it all there, and is it on top of another?
#[derive(Clone, Debug)]
pub struct Written {
    /// From the top of the tall letters to the bottom of the low ones.
    pub rect: Rect,
    pub clip: Rect,
    pub size: f32,
    /// How many shapes were drawn before it.
    pub order: usize,
    /// Everything drawn in one go shares a number.
    pub block: usize,
    /// It is in a part that scrolls, where a line may be half out of sight.
    pub scrolls: bool,
    /// A word of this text was too long for its line.
    pub broken: bool,
    /// The font has no such letter.
    pub missing: bool,
    pub words: String,
    /// The colour of most of its letters.
    pub color: Color,
}

#[derive(Clone, Debug)]
pub struct Batch {
    pub clip: Option<Rect>,
    pub shapes: Vec<Shape>,
}

pub struct Canvas {
    pub w: f32,
    pub h: f32,
    pub batches: Vec<Batch>,
    clips: Vec<Rect>,
    /// How many of the clips scroll.
    scrolling: usize,
    /// Everything drawn is multiplied by this.
    pub alpha: f32,
    pub shift: (f32, f32),
    pub written: Vec<Written>,
    /// Solid fields and when they were drawn: they hide what was there before.
    pub fields: Vec<(usize, Rect)>,
    count: usize,
    blocks: usize,
}

impl Canvas {
    pub fn new(w: f32, h: f32) -> Canvas {
        Canvas {
            w,
            h,
            batches: vec![Batch { clip: None, shapes: vec![] }],
            clips: vec![],
            scrolling: 0,
            alpha: 1.0,
            shift: (0.0, 0.0),
            written: vec![],
            fields: vec![],
            count: 0,
            blocks: 0,
        }
    }

    pub fn push_clip(&mut self, r: Rect) {
        let r = Rect { x: r.x + self.shift.0, y: r.y + self.shift.1, ..r };
        let r = match self.clips.last() {
            Some(o) => r.cut(*o),
            None => r.cut(Rect::new(0.0, 0.0, self.w, self.h)),
        };
        self.clips.push(r);
        self.batches.push(Batch { clip: Some(r), shapes: vec![] });
    }
    /// A clip around something that scrolls.
    pub fn push_scroll(&mut self, r: Rect) {
        self.scrolling += 1;
        self.push_clip(r);
    }
    pub fn pop_scroll(&mut self) {
        self.scrolling -= 1;
        self.pop_clip();
    }
    pub fn pop_clip(&mut self) {
        self.clips.pop();
        self.batches.push(Batch { clip: self.clips.last().copied(), shapes: vec![] });
    }

    fn add(&mut self, s: Shape) {
        self.count += 1;
        if let Shape::Fill { rect, color, soft: 0.0, .. } | Shape::Cut { rect, color, .. } = s {
            if color.0[3] > 0.95 {
                let r = self.clips.last().map_or(rect, |c| rect.cut(*c));
                self.fields.push((self.count, r));
            }
        }
        self.batches.last_mut().unwrap().shapes.push(s);
    }
    fn at(&self, r: Rect) -> Rect {
        Rect { x: r.x + self.shift.0, y: r.y + self.shift.1, ..r }
    }

    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.round(rect, color, 0.0);
    }
    pub fn round(&mut self, rect: Rect, color: Color, round: f32) {
        let s = Shape::Fill { rect: self.at(rect), color: color.alpha(self.alpha), round, soft: 0.0 };
        self.add(s);
    }
    pub fn glow(&mut self, rect: Rect, color: Color, round: f32, soft: f32) {
        let s = Shape::Fill { rect: self.at(rect), color: color.alpha(self.alpha), round, soft };
        self.add(s);
    }
    pub fn fade(&mut self, rect: Rect, top: Color, bottom: Color) {
        let s = Shape::Fade { rect: self.at(rect), top: top.alpha(self.alpha), bottom: bottom.alpha(self.alpha) };
        self.add(s);
    }
    pub fn outline(&mut self, rect: Rect, color: Color, round: f32, width: f32) {
        let s = Shape::Outline { rect: self.at(rect), color: color.alpha(self.alpha), round, width };
        self.add(s);
    }
    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Color) {
        let (dx, dy) = self.shift;
        let s = Shape::Stroke {
            from: (from.0 + dx, from.1 + dy),
            to: (to.0 + dx, to.1 + dy),
            width,
            color: color.alpha(self.alpha),
        };
        self.add(s);
    }

    pub fn cut(&mut self, rect: Rect, color: Color, rough: f32, grain: f32, seed: u32) {
        self.cut_turned(rect, color, rough, grain, seed, 0.0, (0.0, 0.0));
    }
    #[allow(clippy::too_many_arguments)]
    pub fn cut_turned(
        &mut self,
        rect: Rect,
        color: Color,
        rough: f32,
        grain: f32,
        seed: u32,
        turn: f32,
        torn: (f32, f32),
    ) {
        let (rect, color) = (self.at(rect), color.alpha(self.alpha));
        self.add(Shape::Cut { rect, color, rough, grain, turn, torn, seed });
    }
    pub fn gouge(&mut self, from: (f32, f32), to: (f32, f32), width: f32, ends: (f32, f32), color: Color, seed: u32) {
        let (dx, dy) = self.shift;
        let (from, to) = ((from.0 + dx, from.1 + dy), (to.0 + dx, to.1 + dy));
        self.add(Shape::Gouge { from, to, width, ends, color: color.alpha(self.alpha), seed });
    }

    fn note(&mut self, l: &Layout, x: f32, y: f32) {
        let clip = self.clips.last().copied().unwrap_or(Rect::new(0.0, 0.0, self.w, self.h));
        self.blocks += 1;
        for r in l.rows.iter().filter(|r| r.w > 0.0) {
            let mut words = String::new();
            let mut word = None;
            let mut inks: Vec<(Color, usize)> = vec![];
            for g in l.glyphs.iter().filter(|g| g.y == r.base) {
                if word.is_some_and(|w| w != g.word) {
                    words.push(' ');
                }
                word = Some(g.word);
                words.push(g.letter);
                match inks.iter_mut().find(|i| i.0 == g.color) {
                    Some(i) => i.1 += 1,
                    None => inks.push((g.color, 1)),
                }
            }
            let rect = self.at(Rect::new(x + r.x, y + r.base - 0.68 * r.size, r.w, 0.88 * r.size));
            self.written.push(Written {
                rect,
                clip,
                size: r.size,
                order: self.count,
                block: self.blocks,
                scrolls: self.scrolling > 0,
                broken: l.broken > 0,
                missing: l.glyphs.iter().any(|g| g.glyph == 0),
                words,
                color: inks.iter().max_by_key(|i| i.1).map_or(Color::hex(0), |i| i.0),
            });
        }
    }

    /// Pricks in a row under some words: a mark that cannot be taken for a stroke.
    fn dots(&mut self, m: &Mark, color: Color, at: impl Fn(f32, f32) -> (f32, f32)) {
        let d = (m.h * 0.062).max(1.6);
        let n = (m.w / (d * 2.5)).round().max(1.0);
        for i in 0..n as usize {
            let (x, y) = at(m.x + m.w * (i as f32 + 0.5) / n, m.base + m.h * 0.125);
            let rect = Rect::new(x - d * 0.5, y - d * 0.5, d, d);
            self.count += 1;
            let s = Shape::Fill { rect, color, round: d * 0.5, soft: 0.0 };
            self.batches.last_mut().unwrap().shapes.push(s);
        }
    }

    /// Text on something that does not lie straight: turned about `pivot`.
    pub fn text_turned(&mut self, l: &Layout, x: f32, y: f32, pivot: (f32, f32), turn: f32) {
        self.note(l, x, y);
        let (sin, cos) = turn.sin_cos();
        let (px, py) = (pivot.0 + self.shift.0, pivot.1 + self.shift.1);
        let (x, y) = (x + self.shift.0 - px, y + self.shift.1 - py);
        let at = |gx: f32, gy: f32| {
            let (a, b) = (x + gx, y + gy);
            (px + a * cos - b * sin, py + a * sin + b * cos)
        };
        for m in &l.marks {
            if let Some(c) = m.under {
                self.dots(m, c.alpha(self.alpha), at);
            }
        }
        for g in &l.glyphs {
            let (x, y) = at(g.x, g.y);
            let color = g.color.alpha(self.alpha);
            self.add(Shape::Glyph { font: g.font, glyph: g.glyph, size: g.size, x, y, color, turn });
        }
    }

    pub fn text(&mut self, l: &Layout, x: f32, y: f32) {
        self.text_as(l, x, y, |g| g.color);
    }

    /// The same words in other colours: how letters appear one after another.
    pub fn text_as(&mut self, l: &Layout, x: f32, y: f32, color: impl Fn(&Placed) -> Color) {
        self.note(l, x, y);
        for m in &l.marks {
            let first = l.glyphs.iter().find(|g| g.y == m.base && g.x >= m.x - 0.5).map(&color);
            if let (Some(_), Some(c)) = (m.under, first) {
                let (x, y) = (x + self.shift.0, y + self.shift.1);
                self.dots(m, c.alpha(self.alpha), |a, b| (x + a, y + b));
            }
        }
        let (dx, dy) = self.shift;
        for g in &l.glyphs {
            let s = Shape::Glyph {
                font: g.font,
                glyph: g.glyph,
                size: g.size,
                x: x + g.x + dx,
                y: y + g.y + dy,
                color: color(g).alpha(self.alpha),
                turn: 0.0,
            };
            self.add(s);
        }
    }

    /// Lay out and draw in one go. Returns the height used.
    pub fn write(&mut self, fonts: &[Font], text: &str, style: Style, x: f32, y: f32, w: f32) -> f32 {
        let l = layout(fonts, &[Span::new(text, style)], w, 1.35, Align::Left);
        self.text(&l, x, y);
        l.h
    }
}
