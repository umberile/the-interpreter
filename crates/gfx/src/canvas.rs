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
    },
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
    /// Everything drawn is multiplied by this.
    pub alpha: f32,
    pub shift: (f32, f32),
}

impl Canvas {
    pub fn new(w: f32, h: f32) -> Canvas {
        Canvas {
            w,
            h,
            batches: vec![Batch { clip: None, shapes: vec![] }],
            clips: vec![],
            alpha: 1.0,
            shift: (0.0, 0.0),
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
    pub fn pop_clip(&mut self) {
        self.clips.pop();
        self.batches.push(Batch { clip: self.clips.last().copied(), shapes: vec![] });
    }

    fn add(&mut self, s: Shape) {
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

    pub fn text(&mut self, l: &Layout, x: f32, y: f32) {
        for m in &l.marks {
            if let Some(c) = m.under {
                let y = (y + m.base + m.h * 0.09).round() + 0.5;
                self.stroke((x + m.x, y), (x + m.x + m.w, y), (m.h * 0.035).max(1.0), c.alpha(0.8));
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
                color: g.color.alpha(self.alpha),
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
