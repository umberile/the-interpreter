//! The light on a face is designed, not measured per pixel. For a ring of lamp directions the head is lit
//! once at start-up (soft planes, a real cast shadow), and then edited the way a carver would: small
//! features are ironed out, black specks and light specks are removed, so what is left is a few large
//! connected shapes. At run time a face only blends between the nearest four of these plates.
use crate::sdf::*;
use glam::Vec3;

/// A coarse copy of a distance function, for cheap shadow rays.
pub struct Vol {
    lo: Vec3,
    h: f32,
    n: [usize; 3],
    d: Vec<f32>,
}
impl Vol {
    pub fn new(lo: Vec3, hi: Vec3, h: f32, f: &(dyn Fn(Vec3) -> f32 + Sync)) -> Vol {
        let s = ((hi - lo) / h).ceil();
        let n = [s.x as usize + 1, s.y as usize + 1, s.z as usize + 1];
        let mut d = vec![0f32; n[0] * n[1] * n[2]];
        let sl = n[0] * n[1];
        let c = n[2].div_ceil(crate::work::threads());
        std::thread::scope(|sc| {
            for (k, ch) in d.chunks_mut(sl * c).enumerate() {
                sc.spawn(move || {
                    for (i, e) in ch.iter_mut().enumerate() {
                        let i = i + k * sl * c;
                        *e = f(lo + v((i % n[0]) as f32, (i / n[0] % n[1]) as f32, (i / sl) as f32) * h);
                    }
                });
            }
        });
        Vol { lo, h, n, d }
    }
    pub fn at(&self, p: Vec3) -> f32 {
        let q = (p - self.lo) / self.h;
        let hi = v(self.n[0] as f32 - 1.001, self.n[1] as f32 - 1.001, self.n[2] as f32 - 1.001);
        let c = q.clamp(Vec3::ZERO, hi);
        let out = (q - c).length() * self.h;
        let (x, y, z) = (c.x as usize, c.y as usize, c.z as usize);
        let f = c - v(x as f32, y as f32, z as f32);
        let g = |a: usize, b: usize, e: usize| self.d[((z + e) * self.n[1] + y + b) * self.n[0] + x + a];
        let l = |b: usize, e: usize| mix(g(0, b, e), g(1, b, e), f.x);
        mix(mix(l(0, 0), l(1, 0), f.y), mix(l(0, 1), l(1, 1), f.y), f.z) + out
    }
    /// 0 = fully shaded, 1 = open. `k` sets how soft the edge is.
    pub fn shadow(&self, o: Vec3, l: Vec3, k: f32) -> f32 {
        let mut t = 0.35;
        let mut r = 1.0f32;
        for _ in 0..34 {
            let d = self.at(o + l * t);
            r = r.min(0.5 + 0.5 * k * d / t);
            if r < 0.02 || t > 24.0 {
                break;
            }
            t += d.clamp(0.22, 2.0);
        }
        ss(0.0, 1.0, r)
    }
}

pub struct Graph {
    pub off: Vec<u32>,
    pub to: Vec<u32>,
    pub area: Vec<f32>,
}
impl Graph {
    pub fn new(r: &Raw) -> Graph {
        let n = r.pos.len();
        let mut e: Vec<(u32, u32)> = Vec::with_capacity(r.idx.len() * 2);
        let mut area = vec![0f32; n];
        for t in r.idx.chunks_exact(3) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                e.push((t[a], t[b]));
                e.push((t[b], t[a]));
            }
            let (a, b, c) = (r.pos[t[0] as usize], r.pos[t[1] as usize], r.pos[t[2] as usize]);
            let s = (b - a).cross(c - a).length() / 6.0;
            for i in t {
                area[*i as usize] += s;
            }
        }
        e.sort_unstable();
        e.dedup();
        let mut off = vec![0u32; n + 1];
        for (a, _) in &e {
            off[*a as usize + 1] += 1;
        }
        for i in 0..n {
            off[i + 1] += off[i];
        }
        Graph { off, to: e.into_iter().map(|x| x.1).collect(), area }
    }
    pub fn near(&self, i: usize) -> &[u32] {
        &self.to[self.off[i] as usize..self.off[i + 1] as usize]
    }
    pub fn smooth<T: Copy + std::ops::Add<Output = T> + std::ops::Mul<f32, Output = T>>(
        &self,
        x: &mut Vec<T>,
        times: usize,
    ) {
        for _ in 0..times {
            let y = x.clone();
            for i in 0..x.len() {
                let nb = self.near(i);
                if nb.is_empty() {
                    continue;
                }
                let mut s = y[nb[0] as usize];
                for j in &nb[1..] {
                    s = s + y[*j as usize];
                }
                x[i] = y[i] * 0.4 + s * (0.6 / nb.len() as f32);
            }
        }
    }
    /// Remove patches on the wrong side of `level` that are smaller than `min` square centimetres.
    pub fn despeckle(&self, x: &mut [f32], level: f32, below: bool, min: f32) {
        let side = |t: f32| (t < level) == below;
        let mut seen = vec![false; x.len()];
        let mut st = vec![];
        let mut comp = vec![];
        for s in 0..x.len() {
            if seen[s] || !side(x[s]) {
                continue;
            }
            seen[s] = true;
            st.push(s as u32);
            comp.clear();
            let mut a = 0.0;
            while let Some(i) = st.pop() {
                comp.push(i);
                a += self.area[i as usize];
                for j in self.near(i as usize) {
                    if !seen[*j as usize] && side(x[*j as usize]) {
                        seen[*j as usize] = true;
                        st.push(*j);
                    }
                }
            }
            if a < min {
                for i in &comp {
                    x[*i as usize] = level + if below { 0.02 } else { -0.02 };
                }
            }
        }
    }
}

pub const AZ: usize = 13;
pub const EL: usize = 4;
const AZ0: f32 = -108.0;
const DAZ: f32 = 18.0;
const EL0: f32 = -10.0;
const DEL: f32 = 22.0;
pub struct Plates {
    n: usize,
    t: Vec<u8>,
}
crate::keep::kept!(Plates { n, t });
pub struct Mix {
    l: [(usize, f32); 4],
}
impl Plates {
    /// `edit` is the carver's hand: it may change the tone of a point once it is known how the lamp stands. `one` is
    /// called whenever one of the plates is finished.
    #[allow(clippy::too_many_arguments)]
    pub fn bake(
        raw: &Raw,
        g: &Graph,
        f: &(dyn Fn(Vec3) -> f32 + Sync),
        lo: Vec3,
        hi: Vec3,
        levels: (f32, f32),
        edit: &(dyn Fn(Vec3, Vec3, Vec3, f32) -> f32 + Sync),
        one: &(dyn Fn() + Sync),
    ) -> Plates {
        let vol = Vol::new(lo, hi, 0.36, f);
        let n = raw.pos.len();
        let mut nr = raw.nrm.clone();
        g.smooth(&mut nr, 9);
        let mut t = vec![0u8; n * AZ * EL];
        let jobs = std::sync::Mutex::new(t.chunks_mut(n).enumerate().collect::<Vec<_>>());
        std::thread::scope(|s| {
            for _ in 0..crate::work::threads() {
                s.spawn(|| {
                    loop {
                        let Some((k, out)) = jobs.lock().unwrap().pop() else { break };
                        let (az, el) =
                            ((AZ0 + DAZ * (k % AZ) as f32).to_radians(), (EL0 + DEL * (k / AZ) as f32).to_radians());
                        let l = v(az.sin() * el.cos(), el.sin(), az.cos() * el.cos());
                        let mut x: Vec<f32> = (0..n)
                            .map(|i| {
                                let nn = nr[i].normalize_or(raw.nrm[i]);
                                let d = nn.dot(l);
                                if d < -0.1 {
                                    return 0.0;
                                }
                                let sh = vol.shadow(raw.pos[i] + raw.nrm[i] * 0.3, l, 7.0);
                                d.max(0.0) * sh
                            })
                            .collect();
                        g.smooth(&mut x, 5);
                        for i in 0..n {
                            x[i] = edit(raw.pos[i], raw.nrm[i], l, x[i]);
                        }
                        g.smooth(&mut x, 2);
                        g.despeckle(&mut x, levels.0, true, 3.0);
                        g.despeckle(&mut x, levels.0, false, 1.2);
                        g.despeckle(&mut x, levels.1, true, 1.6);
                        g.despeckle(&mut x, levels.1, false, 1.4);
                        g.smooth(&mut x, 1);
                        for i in 0..n {
                            out[i] = (x[i].clamp(0.0, 1.0) * 255.0) as u8;
                        }
                        one();
                    }
                });
            }
        });
        Plates { n, t }
    }
    pub fn mix(&self, l: Vec3) -> Mix {
        let az = ((l.x.atan2(l.z).to_degrees() - AZ0) / DAZ).clamp(0.0, AZ as f32 - 1.001);
        let el = ((l.y.clamp(-1., 1.).asin().to_degrees() - EL0) / DEL).clamp(0.0, EL as f32 - 1.001);
        let (a, e) = (az as usize, el as usize);
        let (u, w) = (az - a as f32, el - e as f32);
        let i = |a: usize, e: usize| (e * AZ + a) * self.n;
        Mix {
            l: [
                (i(a, e), (1. - u) * (1. - w)),
                (i(a + 1, e), u * (1. - w)),
                (i(a, e + 1), (1. - u) * w),
                (i(a + 1, e + 1), u * w),
            ],
        }
    }
    #[inline]
    pub fn at(&self, m: &Mix, i: usize) -> f32 {
        m.l.iter().map(|(o, w)| self.t[o + i] as f32 * w).sum::<f32>() / 257.0
    }
}
