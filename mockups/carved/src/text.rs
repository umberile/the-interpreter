//! Glyph outlines to coverage, and the two small drawings that are printed on things.
use crate::sdf::*;
use glam::{Vec2, Vec3, vec2};
use ttf_parser::{Face, OutlineBuilder};

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// premultiplied rgba
    pub px: Vec<[f32; 4]>,
}
impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[0.0; 4]; w * h] }
    }
    fn over(&mut self, x: usize, y: usize, c: Vec3, a: f32) {
        let p = &mut self.px[y * self.w + x];
        for k in 0..3 {
            p[k] = p[k] * (1.0 - a) + c[k] * a;
        }
        p[3] = p[3] * (1.0 - a) + a;
    }
    pub fn fill(&mut self, f: impl Fn(Vec2) -> (Vec3, f32)) {
        for y in 0..self.h {
            for x in 0..self.w {
                let (c, a) = f(vec2(x as f32 + 0.5, y as f32 + 0.5));
                if a > 0.0 {
                    self.over(x, y, c, a.min(1.0));
                }
            }
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.px.iter().flat_map(|p| p.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)).collect()
    }
}

struct Pen {
    s: f32,
    o: Vec2,
    at: Vec2,
    start: Vec2,
    seg: Vec<(Vec2, Vec2)>,
}
impl Pen {
    fn p(&self, x: f32, y: f32) -> Vec2 {
        self.o + vec2(x, -y) * self.s
    }
    fn line(&mut self, b: Vec2) {
        self.seg.push((self.at, b));
        self.at = b;
    }
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.p(x, y);
        self.start = self.at;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let b = self.p(x, y);
        self.line(b);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, c, b) = (self.at, self.p(x1, y1), self.p(x, y));
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            self.line(a.lerp(c, t).lerp(c.lerp(b, t), t));
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, c, d, b) = (self.at, self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        for i in 1..=14 {
            let t = i as f32 / 14.0;
            let (e, f, g) = (a.lerp(c, t), c.lerp(d, t), d.lerp(b, t));
            self.line(e.lerp(f, t).lerp(f.lerp(g, t), t));
        }
    }
    fn close(&mut self) {
        let s = self.start;
        self.line(s);
    }
}

pub fn width(font: &[u8], text: &str, size: f32) -> f32 {
    let f = Face::parse(font, 0).expect("font");
    let s = size / f.units_per_em() as f32;
    text.chars().map(|c| f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)).unwrap_or(0) as f32 * s).sum()
}

/// Draws one line with its baseline at `at`; returns coverage so a halo can be made from it.
pub fn line(cv: &mut Canvas, font: &[u8], text: &str, size: f32, at: Vec2, col: Vec3, alpha: f32) {
    let f = Face::parse(font, 0).expect("font");
    let mut pen = Pen { s: size / f.units_per_em() as f32, o: at, at, start: at, seg: vec![] };
    for c in text.chars() {
        let g = f.glyph_index(c).expect("glyph");
        f.outline_glyph(g, &mut pen);
        pen.o.x += f.glyph_hor_advance(g).unwrap_or(0) as f32 * pen.s;
    }
    let (y0, y1) = ((at.y - size).max(0.0) as usize, ((at.y + size * 0.4) as usize).min(cv.h));
    const SUB: usize = 6;
    let mut cov = vec![0f32; cv.w];
    for y in y0..y1 {
        cov.fill(0.0);
        for s in 0..SUB {
            let sy = y as f32 + (s as f32 + 0.5) / SUB as f32;
            let mut xs: Vec<(f32, i32)> = pen
                .seg
                .iter()
                .filter(|(a, b)| (a.y <= sy) != (b.y <= sy))
                .map(|(a, b)| (a.x + (b.x - a.x) * (sy - a.y) / (b.y - a.y), if b.y > a.y { 1 } else { -1 }))
                .collect();
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wind = 0;
            for w in xs.windows(2) {
                wind += w[0].1;
                if wind != 0 {
                    let (a, b) = (w[0].0.max(0.0), w[1].0.min(cv.w as f32));
                    let mut x = a.floor() as usize;
                    while (x as f32) < b {
                        cov[x] += (b.min(x as f32 + 1.0) - a.max(x as f32)).max(0.0) / SUB as f32;
                        x += 1;
                    }
                }
            }
        }
        for x in 0..cv.w {
            if cov[x] > 0.0 {
                cv.over(x, y, col, cov[x].min(1.0) * alpha);
            }
        }
    }
}

/// Decal sheet, 1024 x 512: clock face on the left, the photograph on the right.
pub fn decals(font: &[u8]) -> (Vec<u8>, u32, u32) {
    let (w, h) = (1024usize, 512usize);
    let mut cv = Canvas::new(w, h);
    let c = vec2(256.0, 256.0);
    cv.fill(|p| {
        if p.x >= 512.0 {
            return (Vec3::ZERO, 0.0);
        }
        let d = p - c;
        let r = d.length();
        let age = 0.94 + 0.05 * noise((p * 0.012).extend(1.0)) - 0.10 * smoothstep(170.0, 256.0, r);
        let mut k = Vec3::new(0.86, 0.82, 0.70) * age;
        let a = d.x.atan2(-d.y).to_degrees().rem_euclid(360.0);
        let near = |step: f32| ((a + step * 0.5).rem_euclid(step) - step * 0.5).abs().to_radians() * r;
        let ink = Vec3::new(0.10, 0.09, 0.08);
        let tick = |half: f32, r0: f32, r1: f32, step: f32| smoothstep(half + 0.8, half - 0.8, near(step)) * smoothstep(r0 - 1.0, r0 + 1.0, r) * smoothstep(r1 + 1.0, r1 - 1.0, r);
        k = mix3(k, ink, tick(1.8, 222.0, 238.0, 6.0).max(tick(5.0, 208.0, 238.0, 30.0)));
        (k, 1.0)
    });
    for i in 1..=12 {
        let a = (i as f32 * 30.0).to_radians();
        let s = i.to_string();
        let size = 58.0;
        let p = c + vec2(a.sin(), -a.cos()) * 172.0;
        line(&mut cv, font, &s, size, p + vec2(-width(font, &s, size) * 0.5, size * 0.33), Vec3::new(0.10, 0.09, 0.08), 1.0);
    }
    // twenty to twelve
    cv.fill(|p| {
        if p.x >= 512.0 {
            return (Vec3::ZERO, 0.0);
        }
        let hand = |deg: f32, len: f32, wd: f32| {
            let a = deg.to_radians();
            let e = vec2(a.sin(), -a.cos());
            let d = p - c;
            let t = d.dot(e).clamp(-34.0, len);
            smoothstep(wd + 1.0, wd - 1.0, (d - e * t).length() + (t / len).max(0.0) * wd * 0.45)
        };
        let k = hand(350.0, 118.0, 9.0).max(hand(240.0, 190.0, 6.5)).max(smoothstep(15.0, 13.0, (p - c).length()));
        (Vec3::new(0.07, 0.06, 0.06), k)
    });
    // photograph: a grey morning, a wooden landing, two boats drawn up, posts with nets hung to dry
    cv.fill(|p| {
        if p.x < 512.0 {
            return (Vec3::ZERO, 0.0);
        }
        let u = vec2((p.x - 512.0) / 512.0, p.y / 512.0);
        let n = |x: f32, y: f32, s: f32| noise(Vec3::new(u.x * x, u.y * y, s));
        let mut g = mix(0.72, 0.58, u.y * 1.6) + 0.05 * n(4.0, 9.0, 1.0);
        let hills = 0.30 + 0.05 * n(5.0, 0.0, 2.0) + 0.02 * n(17.0, 0.0, 3.0);
        g = mix(g, 0.44, smoothstep(hills - 0.004, hills + 0.004, u.y));
        if u.y > 0.40 {
            g = 0.56 + 0.12 * n(9.0, 60.0, 4.0) * smoothstep(0.4, 0.7, u.y);
        }
        let shore = 0.72 + 0.03 * n(6.0, 0.0, 5.0) - 0.10 * u.x;
        g = mix(g, 0.34 + 0.12 * n(40.0, 40.0, 6.0), smoothstep(shore - 0.01, shore + 0.01, u.y));
        // landing
        let pier = (u.x - 0.30 - (u.y - 0.45) * 0.9).abs() - 0.02 - (u.y - 0.44) * 0.16;
        if u.y > 0.44 && u.y < 0.80 {
            g = mix(g, 0.26 + 0.06 * (u.y * 160.0).sin().signum(), smoothstep(0.004, -0.004, pier));
        }
        // boats
        for (cx, cy, s) in [(0.70, 0.66, 1.0f32), (0.86, 0.60, 0.72)] {
            let (x, y) = ((u.x - cx) / (0.13 * s), (u.y - cy) / (0.045 * s));
            let hull = (x.abs().powf(2.6) + (y - 0.1).max(0.0).powf(2.0) + ((-y - 0.35 - 0.5 * x * x).max(0.0) * 6.0)) - 1.0;
            g = mix(g, 0.13 + 0.10 * smoothstep(0.1, -0.5, y), smoothstep(0.05, -0.05, hull));
            let mast = (u.x - cx).abs() < 0.004 && u.y < cy && u.y > cy - 0.24 * s;
            if mast {
                g = 0.16;
            }
        }
        // net posts and hanging nets
        for i in 0..4 {
            let x = 0.06 + i as f32 * 0.085;
            if (u.x - x).abs() < 0.0045 && u.y > 0.47 && u.y < 0.80 {
                g = 0.14;
            }
        }
        if u.x > 0.06 && u.x < 0.315 {
            let k = ((u.x - 0.06) / 0.085).rem_euclid(1.0) - 0.5;
            let top = 0.50 + 0.035 * (0.25 - k * k) * 4.0;
            let mesh = ((u.x + u.y) * 150.0).sin().abs().min(((u.x - u.y) * 150.0).sin().abs());
            if u.y > top && u.y < 0.71 {
                g = mix(g, 0.22, 0.35 + 0.45 * smoothstep(0.35, 0.1, mesh));
            }
        }
        let vig = 1.0 - 0.35 * (u - vec2(0.5, 0.5)).length_squared() * 2.0;
        g = (g * vig + 0.03 * noise((p * 0.9).extend(9.0))).clamp(0.05, 0.9);
        (Vec3::new(g * 1.02, g * 0.98, g * 0.90), 1.0)
    });
    (cv.bytes(), w as u32, h as u32)
}
