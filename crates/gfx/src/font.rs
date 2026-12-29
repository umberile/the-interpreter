//! Reads glyph outlines from font files and turns them into coverage bitmaps.

use std::collections::HashMap;
use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

pub struct Font {
    face: Face<'static>,
    em: f32,
    pub ascent: f32,
    pub descent: f32,
    glyphs: HashMap<char, u16>,
    kerning: std::cell::RefCell<HashMap<(u16, u16), f32>>,
}

/// A glyph drawn at one size, as coverage from 0 to 255.
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    /// From the pen position to the top left pixel.
    pub left: i32,
    pub top: i32,
    pub data: Vec<u8>,
}

impl Font {
    pub fn new(data: &'static [u8]) -> Font {
        let face = Face::parse(data, 0).expect("a font file is broken");
        let em = face.units_per_em() as f32;
        Font {
            em,
            ascent: face.ascender() as f32 / em,
            descent: -face.descender() as f32 / em,
            glyphs: HashMap::new(),
            kerning: Default::default(),
            face,
        }
    }

    pub fn glyph(&self, c: char) -> u16 {
        if let Some(g) = self.glyphs.get(&c) {
            return *g;
        }
        self.face.glyph_index(c).map(|g| g.0).unwrap_or(0)
    }
    pub fn has(&self, c: char) -> bool {
        self.face.glyph_index(c).is_some()
    }

    /// In ems.
    pub fn advance(&self, g: u16) -> f32 {
        self.face.glyph_hor_advance(GlyphId(g)).unwrap_or(0) as f32 / self.em
    }

    /// Space added between two glyphs, in ems.
    pub fn kern(&self, a: u16, b: u16) -> f32 {
        if let Some(k) = self.kerning.borrow().get(&(a, b)) {
            return *k;
        }
        let k = self.find_kern(GlyphId(a), GlyphId(b)) / self.em;
        self.kerning.borrow_mut().insert((a, b), k);
        k
    }

    fn find_kern(&self, a: GlyphId, b: GlyphId) -> f32 {
        if let Some(gpos) = self.face.tables().gpos {
            for f in gpos.features {
                if f.tag != Tag::from_bytes(b"kern") {
                    continue;
                }
                for l in f.lookup_indices {
                    let Some(lookup) = gpos.lookups.get(l) else { continue };
                    for sub in lookup.subtables.into_iter::<PositioningSubtable>() {
                        let PositioningSubtable::Pair(p) = sub else { continue };
                        let Some(i) = p.coverage().get(a) else { continue };
                        let hit = match p {
                            PairAdjustment::Format1 { sets, .. } => sets.get(i).and_then(|s| s.get(b)),
                            PairAdjustment::Format2 { classes, matrix, .. } => {
                                matrix.get((classes.0.get(a), classes.1.get(b)))
                            }
                        };
                        if let Some((first, _)) = hit {
                            if first.x_advance != 0 {
                                return first.x_advance as f32;
                            }
                        }
                    }
                }
                return 0.0;
            }
        }
        if let Some(kern) = self.face.tables().kern {
            for t in kern.subtables {
                if t.horizontal && !t.variable {
                    if let Some(k) = t.glyphs_kerning(a, b) {
                        return k as f32;
                    }
                }
            }
        }
        0.0
    }

    /// Draw a glyph at `px` pixels per em, moved right and down by `shift` of a pixel and
    /// turned clockwise by `turn` radians about the pen position.
    pub fn raster(&self, g: u16, px: f32, shift: (f32, f32), turn: f32) -> Option<Bitmap> {
        let bb = self.face.glyph_bounding_box(GlyphId(g))?;
        let s = px / self.em;
        let (sin, cos) = turn.sin_cos();
        // Upwards is positive here, as in the font.
        let turned = |x: f32, y: f32| (x * cos + y * sin + shift.0, y * cos - x * sin - shift.1);
        let corners = [(bb.x_min, bb.y_min), (bb.x_max, bb.y_min), (bb.x_min, bb.y_max), (bb.x_max, bb.y_max)]
            .map(|(x, y)| turned(x as f32 * s, y as f32 * s));
        let least = |f: fn(&(f32, f32)) -> f32| corners.iter().map(f).fold(f32::MAX, f32::min).floor() as i32 - 1;
        let most = |f: fn(&(f32, f32)) -> f32| corners.iter().map(f).fold(f32::MIN, f32::max).ceil() as i32 + 1;
        let (left, right) = (least(|c| c.0), most(|c| c.0));
        let (bottom, top) = (least(|c| c.1), most(|c| c.1));
        let (w, h) = ((right - left) as usize, (top - bottom) as usize);
        if w == 0 || h == 0 || w > 2000 || h > 2000 {
            return None;
        }
        let mut pen = Pen {
            s,
            dx: shift.0 - left as f32,
            dy: top as f32 + shift.1,
            sin,
            cos,
            area: Area::new(w, h),
            at: (0.0, 0.0),
            start: (0.0, 0.0),
        };
        self.face.outline_glyph(GlyphId(g), &mut pen)?;
        Some(Bitmap { w, h, left, top: -top, data: pen.area.finish() })
    }
}

struct Pen {
    s: f32,
    dx: f32,
    dy: f32,
    sin: f32,
    cos: f32,
    area: Area,
    at: (f32, f32),
    start: (f32, f32),
}

impl Pen {
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (x * self.s, y * self.s);
        (x * self.cos + y * self.sin + self.dx, self.dy - y * self.cos + x * self.sin)
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.map(x, y);
        self.start = self.at;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.map(x, y);
        self.area.line(self.at, p);
        self.at = p;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.at, self.map(x1, y1), self.map(x, y));
        let bend = (a.0 - 2.0 * b.0 + c.0).hypot(a.1 - 2.0 * b.1 + c.1);
        let n = ((bend * 1.5).sqrt().ceil() as usize).clamp(1, 24);
        let mut from = a;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let p = (u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1);
            self.area.line(from, p);
            from = p;
        }
        self.at = c;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.at, self.map(x1, y1), self.map(x2, y2), self.map(x, y));
        let bend =
            (a.0 - 2.0 * b.0 + c.0).hypot(a.1 - 2.0 * b.1 + c.1) + (b.0 - 2.0 * c.0 + d.0).hypot(b.1 - 2.0 * c.1 + d.1);
        let n = ((bend * 2.0).sqrt().ceil() as usize).clamp(1, 32);
        let mut from = a;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            let p = (k0 * a.0 + k1 * b.0 + k2 * c.0 + k3 * d.0, k0 * a.1 + k1 * b.1 + k2 * c.1 + k3 * d.1);
            self.area.line(from, p);
            from = p;
        }
        self.at = d;
    }
    fn close(&mut self) {
        self.area.line(self.at, self.start);
        self.at = self.start;
    }
}

/// Exact area coverage. Every edge adds how much it covers of each pixel it
/// passes; summing along a row turns that into how much of each pixel is inside.
struct Area {
    w: usize,
    h: usize,
    cells: Vec<f32>,
}

impl Area {
    fn new(w: usize, h: usize) -> Area {
        Area { w, h, cells: vec![0.0; w * h + 2] }
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32)) {
        if a.1 == b.1 {
            return;
        }
        let (dir, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
        let slope = (b.0 - a.0) / (b.1 - a.1);
        let mut x = a.0;
        if a.1 < 0.0 {
            x -= a.1 * slope;
        }
        let first = a.1.max(0.0) as usize;
        for y in first..self.h.min(b.1.ceil() as usize) {
            let row = y * self.w;
            let dy = ((y + 1) as f32).min(b.1) - (y as f32).max(a.1);
            let next = x + slope * dy;
            let d = dy * dir;
            let (x0, x1) = if x < next { (x, next) } else { (next, x) };
            let x0f = x0.floor();
            let i = x0f.max(0.0) as usize;
            let x1c = x1.ceil();
            if x1c as i32 <= x0f as i32 + 1 {
                let mid = 0.5 * (x + next) - x0f;
                self.cells[row + i] += d * (1.0 - mid);
                self.cells[row + i + 1] += d * mid;
            } else {
                let s = 1.0 / (x1 - x0);
                let f0 = x0 - x0f;
                let a0 = 0.5 * s * (1.0 - f0) * (1.0 - f0);
                let f1 = x1 - x1c + 1.0;
                let am = 0.5 * s * f1 * f1;
                self.cells[row + i] += d * a0;
                if x1c as i32 == x0f as i32 + 2 {
                    self.cells[row + i + 1] += d * (1.0 - a0 - am);
                } else {
                    let a1 = s * (1.5 - f0);
                    self.cells[row + i + 1] += d * (a1 - a0);
                    let last = x1c as usize;
                    for c in i + 2..last - 1 {
                        self.cells[row + c] += d * s;
                    }
                    let a2 = a1 + (last - i - 3) as f32 * s;
                    self.cells[row + last - 1] += d * (1.0 - a2 - am);
                }
                self.cells[row + x1c as usize] += d * am;
            }
            x = next;
        }
    }

    fn finish(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h);
        let mut sum = 0.0;
        for c in &self.cells[..self.w * self.h] {
            sum += c;
            out.push((sum.abs().min(1.0) * 255.0 + 0.5) as u8);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_covers_what_it_should() {
        let mut a = Area::new(6, 6);
        let p = [(1.0, 1.0), (4.5, 1.0), (4.5, 3.0), (1.0, 3.0)];
        for i in 0..4 {
            a.line(p[i], p[(i + 1) % 4]);
        }
        let d = a.finish();
        assert_eq!(d[6 + 1], 255);
        assert_eq!(d[6 + 3], 255);
        assert_eq!(d[6 + 4], 128);
        assert_eq!(d[6 + 5], 0);
        assert_eq!(d[0], 0);
        assert_eq!(d[3 * 6 + 1], 0);
    }

    #[test]
    fn letters_have_ink_and_no_leaks() {
        let f = Font::new(include_bytes!("../../../assets/fonts/Spectral-Regular.ttf"));
        for c in "aQgé&8.".chars() {
            for px in [9.0, 17.3, 44.0] {
                let b = f.raster(f.glyph(c), px, (0.25, 0.0), 0.0).unwrap();
                assert!(b.data.iter().any(|x| *x > 100), "{c} at {px}");
                // The last column of every row is empty: the outline closed.
                for y in 0..b.h {
                    assert!(b.data[y * b.w + b.w - 1] < 4, "{c} at {px} leaks");
                }
            }
        }
    }

    #[test]
    fn a_leaning_letter_has_as_much_ink() {
        let f = Font::new(include_bytes!("../../../assets/fonts/Spectral-Regular.ttf"));
        let ink = |b: &Bitmap| b.data.iter().map(|x| *x as f32).sum::<f32>();
        for c in "aQg&8.".chars() {
            let a = f.raster(f.glyph(c), 40.0, (0.0, 0.0), 0.0).unwrap();
            let b = f.raster(f.glyph(c), 40.0, (0.5, 0.25), 0.04).unwrap();
            assert!((ink(&a) / ink(&b) - 1.0).abs() < 0.01, "{c}: {} and {}", ink(&a), ink(&b));
        }
    }

    #[test]
    fn pairs_are_kerned() {
        let f = Font::new(include_bytes!("../../../assets/fonts/Spectral-Regular.ttf"));
        assert!(f.kern(f.glyph('A'), f.glyph('V')) < 0.0);
        assert_eq!(f.kern(f.glyph('n'), f.glyph('n')), 0.0);
    }
}
