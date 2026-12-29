//! Authored gouge marks. Each mark is a thin ribbon laid on a surface and bent with it. The lamp decides how
//! wide it is cut, so a mark swells in the light, thins as the form turns and is gone in the shade.
use crate::sdf::*;
use glam::Vec3;

pub const CUT: f32 = 0.0; // a cut: amber, or paper where the light is strong
pub const INK: f32 = 1.0; // a black line left standing
pub const EDGE: f32 = 2.0; // a cut that keeps some width even in poor light
pub const WHITE: f32 = 3.0; // a cut straight to paper
pub const DARK: f32 = 4.0; // a cut that only exists where there is no light: the drawing inside the black

#[derive(Default, Clone)]
pub struct Ribs {
    pub raw: Raw,
    pub st: Vec<[f32; 2]>,
    pub a: Vec<[f32; 4]>,
    count: u32,
    pub bind: Vec<u32>,
}
crate::keep::kept!(Ribs { raw, st, a, count, bind });

pub type F<'a> = &'a (dyn Fn(Vec3) -> f32 + Sync);
/// Drop a point onto the surface.
pub fn settle(f: F, mut p: Vec3) -> (Vec3, Vec3) {
    let mut n = Vec3::Y;
    for _ in 0..12 {
        let d = f(p);
        n = grad(f, p, 0.05).normalize_or(n);
        p -= n * d.clamp(-1.5, 1.5) * 0.9;
        if d.abs() < 0.01 {
            break;
        }
    }
    (p, grad(f, p, 0.35).normalize_or(n))
}
fn at(g: &[Vec3], t: f32) -> Vec3 {
    let m = g.len() - 1;
    let x = t.clamp(0.0, 1.0) * m as f32;
    let i = (x as usize).min(m - 1);
    let u = x - i as f32;
    let (a, b, c, d) = (g[i.saturating_sub(1)], g[i], g[i + 1], g[(i + 2).min(m)]);
    ((b * 2.0) + (c - a) * u + (a * 2.0 - b * 5.0 + c * 4.0 - d) * u * u + (b * 3.0 - a - c * 3.0 + d) * u * u * u)
        * 0.5
}
/// Width along a mark: the tool goes in quickly, swells, and is drawn out long.
pub fn swell(s: f32, peak: f32) -> f32 {
    if s < peak { ss(0.0, 1.0, s / peak).powf(0.6) } else { (1.0 - ((s - peak) / (1.0 - peak)).powf(1.5)).max(0.0) }
}

impl Ribs {
    pub fn next_seed(&self) -> f32 {
        self.count as f32 * 1.37 + 0.5
    }
    /// Tie every mark to the nearest vertex of the surface it is cut into, so it takes that point's light and movement.
    pub fn tie(&mut self, to: &Raw) {
        let h = 0.8;
        let key = |p: Vec3| ((p.x / h).floor() as i32, (p.y / h).floor() as i32, (p.z / h).floor() as i32);
        let mut m: std::collections::HashMap<(i32, i32, i32), Vec<u32>> = Default::default();
        for (i, p) in to.pos.iter().enumerate() {
            m.entry(key(*p)).or_default().push(i as u32);
        }
        self.bind = self
            .raw
            .pos
            .iter()
            .map(|p| {
                let k = key(*p);
                let mut b = (0u32, 1e9f32);
                for x in -1..=1 {
                    for y in -1..=1 {
                        for z in -1..=1 {
                            if let Some(l) = m.get(&(k.0 + x, k.1 + y, k.2 + z)) {
                                for i in l {
                                    let d = (to.pos[*i as usize] - *p).length_squared();
                                    if d < b.1 {
                                        b = (*i, d);
                                    }
                                }
                            }
                        }
                    }
                }
                b.0
            })
            .collect();
    }
    /// Points already on the surface, with normals and half widths.
    pub fn lay(&mut self, q: &[(Vec3, Vec3, f32)], mode: f32) {
        let b = self.raw.pos.len() as u32;
        let k = q.len();
        let seed = self.next_seed();
        self.count += 1;
        let mut len = 0.0;
        for i in 0..k {
            let t = (q[(i + 1).min(k - 1)].0 - q[i.saturating_sub(1)].0).normalize_or(Vec3::X);
            let (p, n, w) = q[i];
            if i > 0 {
                len += (p - q[i - 1].0).length();
            }
            let s = n.cross(t).normalize_or(Vec3::X);
            let r = w * 1.25 + 0.05;
            for e in [-1.0f32, 1.0] {
                self.raw.pos.push(p + n * 0.06 + s * r * e);
                self.raw.nrm.push(n);
                self.st.push([r * e, len]);
                self.a.push([1.0, w, mode, seed % 61.0]); // half a float has no room for more
            }
            if i > 0 {
                let c = b + i as u32 * 2;
                self.raw.idx.extend_from_slice(&[c - 2, c - 1, c, c, c - 1, c + 1]);
            }
        }
    }
    /// One mark along a guide, dropped onto `f`.
    pub fn mark(&mut self, f: F, g: &[Vec3], w: f32, mode: f32, peak: f32) {
        let l: f32 = g.windows(2).map(|x| (x[1] - x[0]).length()).sum();
        let n = ((l / 0.7) as usize).clamp(5, 26);
        let q: Vec<_> = (0..=n)
            .map(|i| {
                let s = i as f32 / n as f32;
                let (p, m) = settle(f, at(g, s));
                (p, m, w * swell(s, peak))
            })
            .collect();
        // where the guide jumps over a hollow there is nothing to cut: the mark stops and starts again
        let step = l / n as f32;
        let whole = |a: Vec3, b: Vec3| (b - a).length() < step * 2.2 && f((a + b) * 0.5).abs() < 0.3;
        let mut from = 0;
        for i in 1..=q.len() {
            if i == q.len() || !whole(q[i - 1].0, q[i].0) {
                if i - from > 2 {
                    self.lay(&q[from..i], mode);
                }
                from = i;
            }
        }
    }
    /// A family of marks between two guides. `w` is the range of half widths, `loose` how unevenly they start and end.
    pub fn fan(&mut self, f: F, a: &[Vec3], b: &[Vec3], n: usize, w: (f32, f32), loose: f32, mode: f32) {
        for k in 0..n {
            let s = self.next_seed();
            let t = (k as f32 + 0.5 + (hash(s) - 0.5) * 0.7) / n as f32;
            let g: Vec<Vec3> = (0..=6)
                .map(|i| {
                    let x = i as f32 / 6.0;
                    at(a, x).lerp(at(b, x), t)
                })
                .collect();
            let (s0, s1) = (hash(s + 3.1) * loose, 1.0 - hash(s + 7.7) * loose);
            let g: Vec<Vec3> = (0..=6).map(|i| at(&g, mix(s0, s1, i as f32 / 6.0))).collect();
            self.mark(f, &g, mix(w.0, w.1, hash(s + 5.3).powf(1.6)), mode, 0.2 + 0.25 * hash(s + 1.9));
        }
    }
}
