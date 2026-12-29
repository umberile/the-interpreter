//! The look of a print: marks, rules, frames and papers, all cut by hand and the same on every frame.

use crate::ui::*;
use interp_gfx::*;

impl Ui<'_> {
    /// A line across the page that runs out at both ends.
    pub fn rule(&mut self, x0: f32, x1: f32, y: f32, width: f32, c: Color, seed: u32) {
        let run = (width * 7.0 / (x1 - x0).abs().max(1.0)).min(0.45);
        self.c.gouge((x0, y), (x1, y), width.max(1.0), (run, run * 1.6), c, seed);
    }

    /// Four strokes that do not quite meet.
    pub fn frame(&mut self, r: Rect, c: Color, width: f32, seed: u32) {
        let w = width.max(1.0);
        let o = w * 0.8;
        let e = |long: f32| (w * 1.2 / long.max(1.0), w * 2.2 / long.max(1.0));
        let (a, b) = (e(r.w), e(r.h));
        self.c.gouge((r.x - o, r.y), (r.right() + o, r.y), w, a, c, seed);
        self.c.gouge((r.right(), r.y - o), (r.right(), r.bottom() + o), w, b, c, seed + 1);
        self.c.gouge((r.right() + o, r.bottom()), (r.x - o, r.bottom()), w, a, c, seed + 2);
        self.c.gouge((r.x, r.bottom() + o), (r.x, r.y - o), w, b, c, seed + 3);
    }

    /// The cut mark beside a caption. It points at the person whose language it is: `side` is
    /// -1 for the left and 1 for the right. `x` is where the words end.
    pub fn pointer(&mut self, x: f32, middle: f32, side: f32, size: f32, c: Color) {
        let from = x + side * size * 0.55;
        let to = from + side * size * 1.75;
        self.c.gouge((from, middle), (to, middle - size * 0.03), size * 0.24, (0.05, 0.86), c, 41);
    }

    /// The mark of the answer that is chosen: a square notch, where the others have their number.
    pub fn notch(&mut self, x: f32, middle: f32, c: Color) {
        let d = 10.5 * self.u;
        self.c.cut(Rect::new(x - d * 0.5, middle - d * 0.5, d, d), c, 0.8 * self.u, 5.0 * self.u, 91);
    }

    /// Everything from here down is ink. The block was cut away by hand along the edge, so strokes of
    /// black reach up into the picture, but none higher than `highest`.
    pub fn shore(&mut self, y: f32, highest: f32) {
        let f = self.fit;
        let (w, h) = (self.c.w, self.c.h);
        let r = Rect::new(-30.0 * f, y, w + 60.0 * f, h - y + 30.0 * f);
        self.c.cut(r, ink::INK, 5.0 * f, 34.0 * f, 5);
        let mut x = -20.0 * f;
        let mut i = 0u32;
        while x < w + 20.0 * f {
            let wild = |k: u32| (i.wrapping_mul(2654435761).wrapping_add(k.wrapping_mul(40503)) >> 7) % 1009;
            let wild = |k: u32| wild(k) as f32 / 1009.0;
            let long = (7.0 + 30.0 * wild(1) * wild(2)) * f;
            let lean = (wild(3) - 0.5) * 16.0 * f;
            let top = (y - long).max(highest);
            self.c.gouge((x, y + 7.0 * f), (x + lean, top), (5.0 + 8.0 * wild(4)) * f, (0.0, 0.85), ink::INK, 700 + i);
            x += (9.0 + 21.0 * wild(5)) * f;
            i += 1;
        }
    }

    /// A sheet of paper lying on the ink, with a black contour as the picture has.
    pub fn paper(&mut self, r: Rect, turn: f32, seed: u32) {
        let u = self.u;
        self.c.cut_turned(r.grow(3.5 * u), ink::INK, 1.5 * u, 16.0 * u, seed + 7, turn, (0.0, 0.0));
        self.c.cut_turned(r, ink::PAPER, 1.3 * u, 15.0 * u, seed, turn, (0.0, 0.0));
    }

    /// A page of the book: paper, and a double border inside it. Returns the room for the text.
    pub fn page(&mut self, r: Rect, seed: u32) -> Rect {
        let u = self.fit;
        self.c.cut(r.grow(4.0 * u), ink::INK, 1.5 * u, 20.0 * u, seed + 7);
        self.c.cut(r, ink::PAPER, 1.6 * u, 19.0 * u, seed);
        self.frame(r.grow(-15.0 * u), ink::TYPE, 3.4 * u, seed + 11);
        self.frame(r.grow(-22.0 * u), ink::TYPE, 1.2 * u, seed + 17);
        self.ground = Ground::PAPER;
        r.grow(-(22.0 + 26.0) * u)
    }

    /// A short ornament under a heading: a lamp's light, cut in five strokes.
    pub fn flourish(&mut self, x: f32, y: f32, size: f32, c: Color) {
        self.c.gouge((x, y), (x - size * 3.0, y), size * 0.16, (0.02, 0.9), c, 61);
        self.c.gouge((x, y), (x + size * 3.0, y), size * 0.16, (0.02, 0.9), c, 62);
        for (i, a) in [-0.62f32, 0.0, 0.62].into_iter().enumerate() {
            let (s, k) = a.sin_cos();
            let from = (x + s * size * 0.28, y + size * 0.24);
            self.c.gouge(from, (x + s * size * 1.25, y + k * size * 1.05), size * 0.17, (0.1, 0.75), c, 63 + i as u32);
        }
    }
}
