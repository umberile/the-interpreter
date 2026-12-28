//! Captions: glyph outlines from an OFL font, filled by a small scanline rasteriser.
use ttf_parser::{Face, OutlineBuilder};
struct O { p: Vec<[(f32, f32); 2]>, s: (f32, f32), c: (f32, f32), k: f32, ox: f32, oy: f32 }
impl O { fn t(&self, x: f32, y: f32) -> (f32, f32) { (self.ox + x * self.k, self.oy - y * self.k) } }
impl OutlineBuilder for O {
    fn move_to(&mut self, x: f32, y: f32) { self.c = self.t(x, y); self.s = self.c; }
    fn line_to(&mut self, x: f32, y: f32) { let n = self.t(x, y); self.p.push([self.c, n]); self.c = n; }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { let (p0, p1, p2) = (self.c, self.t(a, b), self.t(x, y)); for i in 1..=8 { let t = i as f32 / 8.0; let u = 1.0 - t; let n = (u * u * p0.0 + 2. * u * t * p1.0 + t * t * p2.0, u * u * p0.1 + 2. * u * t * p1.1 + t * t * p2.1); self.p.push([self.c, n]); self.c = n; } }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { let (p0, p1, p2, p3) = (self.c, self.t(a, b), self.t(c, d), self.t(x, y)); for i in 1..=10 { let t = i as f32 / 10.0; let u = 1.0 - t; let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d; let n = (f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)); self.p.push([self.c, n]); self.c = n; } }
    fn close(&mut self) { let s = self.s; self.p.push([self.c, s]); self.c = s; }
}
pub fn width(font: &[u8], s: &str, px: f32) -> f32 { let f = Face::parse(font, 0).unwrap(); let k = px / f.units_per_em() as f32; s.chars().map(|c| f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)).unwrap_or(0) as f32 * k).sum() }
/// Draw into an RGBA image: r = coverage, g = colour index (0 paper, 255 amber).
pub fn draw(img: &mut [u8], w: usize, h: usize, font: &[u8], s: &str, px: f32, mut x: f32, y: f32, col: u8) {
    let f = Face::parse(font, 0).unwrap(); let k = px / f.units_per_em() as f32;
    let mut o = O { p: vec![], s: (0., 0.), c: (0., 0.), k, ox: 0., oy: y };
    for c in s.chars() { if let Some(g) = f.glyph_index(c) { o.ox = x; f.outline_glyph(g, &mut o); x += f.glyph_hor_advance(g).unwrap_or(0) as f32 * k; } }
    const SS: usize = 5;
    let (y0, y1) = ((y - px * 1.1).max(0.) as usize, ((y + px * 0.4) as usize).min(h));
    for py in y0..y1 { let mut cov = vec![0f32; w];
        for sy in 0..SS { let fy = py as f32 + (sy as f32 + 0.5) / SS as f32; let mut xs: Vec<(f32, i32)> = vec![];
            for e in &o.p { let (a, b) = (e[0], e[1]); if (a.1 <= fy) != (b.1 <= fy) { xs.push((a.0 + (fy - a.1) / (b.1 - a.1) * (b.0 - a.0), if b.1 > a.1 { 1 } else { -1 })); } }
            xs.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut wn = 0;
            for i in 0..xs.len().saturating_sub(1) { wn += xs[i].1; if wn != 0 { let (a, b) = (xs[i].0.max(0.), xs[i + 1].0.min(w as f32)); let mut q = a as usize; while (q as f32) < b && q < w { cov[q] += ((q as f32 + 1.0).min(b) - (q as f32).max(a)).max(0.) / SS as f32; q += 1; } } }
        }
        for q in 0..w { if cov[q] > 0.003 { let i = (py * w + q) * 4; img[i] = (cov[q].min(1.) * 255.) as u8; img[i + 1] = col; img[i + 3] = 255; } }
    }
}

/// A single tapered cut from (x, y) running `l` pixels sideways, `w` half thick at its root.
pub fn wedge(img: &mut [u8], w: usize, h: usize, x: f32, y: f32, l: f32, hw: f32, col: u8) {
    let (x0, x1) = (x.min(x + l) as usize, x.max(x + l) as usize);
    for px in x0..x1.min(w) { let t = ((px as f32 + 0.5 - x) / l).clamp(0.0, 1.0); let r = hw * (t / 0.12).min(1.0).sqrt() * (1.0 - t).powf(0.8); let c = y - 3.0 * t * t;
        for py in (y - hw - 5.0) as usize..((y + hw + 5.0) as usize).min(h) { let a = (r - (py as f32 + 0.5 - c).abs() + 0.5).clamp(0.0, 1.0); if a > 0.0 { let i = (py * w + px) * 4; img[i] = (a * 255.0) as u8; img[i + 1] = col; img[i + 3] = 255; } } }
}
