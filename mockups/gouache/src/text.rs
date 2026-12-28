//! Glyph outlines to coverage, straight from the font file.
use ttf_parser::{Face, OutlineBuilder};

struct Pen {
    s: f32,
    ox: f32,
    oy: f32,
    at: (f32, f32),
    start: (f32, f32),
    lines: Vec<[f32; 4]>,
}
impl Pen {
    fn p(&self, x: f32, y: f32) -> (f32, f32) { (self.ox + x * self.s, self.oy - y * self.s) }
    fn to(&mut self, q: (f32, f32)) {
        self.lines.push([self.at.0, self.at.1, q.0, q.1]);
        self.at = q;
    }
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.at = self.p(x, y); self.start = self.at; }
    fn line_to(&mut self, x: f32, y: f32) { let q = self.p(x, y); self.to(q); }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.at, self.p(x1, y1), self.p(x, y));
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let u = 1.0 - t;
            self.to((a.0 * u * u + b.0 * 2.0 * u * t + c.0 * t * t, a.1 * u * u + b.1 * 2.0 * u * t + c.1 * t * t));
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.at, self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            let u = 1.0 - t;
            let f = |a: f32, b: f32, c: f32, d: f32| a * u * u * u + 3.0 * b * u * u * t + 3.0 * c * u * t * t + d * t * t * t;
            self.to((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    fn close(&mut self) { let s = self.start; self.to(s); }
}

pub struct Text { pub rgba: Vec<u8>, pub w: u32, pub h: u32 }

impl Text {
    pub fn new(w: u32, h: u32) -> Text { Text { rgba: vec![0; (w * h * 4) as usize], w, h } }
    /// One centred line; `y` is the baseline.
    pub fn line(&mut self, font: &[u8], text: &str, size: f32, cx: f32, y: f32, color: u32, track: f32) {
        let f = Face::parse(font, 0).unwrap();
        let s = size / f.units_per_em() as f32;
        let adv = |c: char| f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)).unwrap_or(0) as f32 * s + track;
        let total: f32 = text.chars().map(adv).sum::<f32>() - track;
        let mut pen = Pen { s, ox: cx - total * 0.5, oy: y, at: (0.0, 0.0), start: (0.0, 0.0), lines: vec![] };
        for c in text.chars() {
            if let Some(g) = f.glyph_index(c) { f.outline_glyph(g, &mut pen); }
            pen.ox += adv(c);
        }
        let (x0, x1) = ((cx - total * 0.5 - 4.0).max(0.0) as u32, ((cx + total * 0.5 + 4.0) as u32).min(self.w));
        let (y0, y1) = ((y - size).max(0.0) as u32, ((y + size * 0.4) as u32).min(self.h));
        const N: usize = 5;
        let wpx = (x1 - x0) as usize;
        for py in y0..y1 {
            let mut cov = vec![0f32; wpx];
            for sub in 0..N {
                let sy = py as f32 + (sub as f32 + 0.5) / N as f32;
                let mut xs: Vec<(f32, i32)> = pen.lines.iter().filter_map(|l| {
                    let (a, b) = (l[1], l[3]);
                    if (a <= sy) == (b <= sy) { return None; }
                    Some((l[0] + (l[2] - l[0]) * (sy - a) / (b - a), if a < b { 1 } else { -1 }))
                }).collect();
                xs.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut wind = 0;
                for k in 0..xs.len().saturating_sub(1) {
                    wind += xs[k].1;
                    if wind == 0 { continue; }
                    let (a, b) = (xs[k].0 - x0 as f32, xs[k + 1].0 - x0 as f32);
                    for px in a.max(0.0) as usize..(b.ceil().max(0.0) as usize).min(wpx) {
                        cov[px] += ((b.min(px as f32 + 1.0) - a.max(px as f32)).max(0.0)) / N as f32;
                    }
                }
            }
            for (i, c) in cov.iter().enumerate() {
                if *c <= 0.0 { continue; }
                let o = ((py * self.w + x0 + i as u32) * 4) as usize;
                self.rgba[o..o + 4].copy_from_slice(&[(color >> 16) as u8, (color >> 8) as u8, color as u8, (c.min(1.0) * 255.0) as u8]);
            }
        }
    }
}
