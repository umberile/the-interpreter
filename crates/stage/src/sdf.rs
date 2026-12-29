//! Signed distance primitives and a surface-nets mesher.
//! Everything solid in the picture is sculpted here at start-up, turned into an
//! ordinary triangle mesh once, and only ever *deformed* afterwards.
use glam::{Quat, Vec3, vec3};

#[inline]
pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    vec3(x, y, z)
}

/// Ellipsoid (bounded approximation, exact enough near the surface).
#[inline]
pub fn ell(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = p - c;
    let k0 = (q / r).length();
    let k1 = (q / (r * r)).length();
    if k1 < 1e-6 {
        return -r.min_element();
    }
    k0 * (k0 - 1.0) / k1
}
#[inline]
pub fn ellq(p: Vec3, c: Vec3, r: Vec3, q: Quat) -> f32 {
    ell(q.inverse() * (p - c), Vec3::ZERO, r)
}
#[inline]
pub fn sph(p: Vec3, c: Vec3, r: f32) -> f32 {
    (p - c).length() - r
}
/// Capsule with a different radius at each end.
#[inline]
pub fn cap(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-8)).clamp(0.0, 1.0);
    (p - a - ab * t).length() - (ra + (rb - ra) * t)
}
/// Capsule with an elliptic section: `n` is the squash axis, `s` < 1 flattens along it.
#[inline]
pub fn capf(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32, n: Vec3, s: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-8)).clamp(0.0, 1.0);
    let mut q = p - a - ab * t;
    let h = q.dot(n);
    q += n * (h / s - h);
    (q.length() - (ra + (rb - ra) * t)) * s.max(0.55)
}
pub fn seg_t(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    ((p - a).dot(b - a) / (b - a).length_squared().max(1e-8)).clamp(0.0, 1.0)
}
pub fn seg_d(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    (p - a - (b - a) * seg_t(p, a, b)).length()
}
/// Vertical cylinder / cone frustum: radius ra at y0, rb at y1.
#[inline]
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
#[inline]
pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}
/// Carve b out of a.
#[inline]
pub fn scut(a: f32, b: f32, k: f32) -> f32 {
    smax(a, -b, k)
}
#[inline]
pub fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn hash(n: f32) -> f32 {
    let x = (n * 127.1 + 11.7).sin() * 43758.547;
    x - x.floor()
}
pub fn noise1(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    mix(hash(i), hash(i + 1.0), f * f * (3.0 - 2.0 * f))
}

/// Polyline tube through points with radii (Catmull-Rom resampled by the caller if needed).
pub fn tube(p: Vec3, pts: &[(Vec3, f32)]) -> f32 {
    let mut d = 1e9f32;
    for w in pts.windows(2) {
        d = d.min(cap(p, w[0].0, w[1].0, w[0].1, w[1].1));
    }
    d
}
pub fn catmull(pts: &[(Vec3, f32)], n: usize) -> Vec<(Vec3, f32)> {
    let mut out = vec![];
    let m = pts.len();
    if m < 3 {
        return pts.to_vec();
    }
    for i in 0..m - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(m - 1)];
        for j in 0..n {
            let t = j as f32 / n as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (3.0 * b - a - 3.0 * c + d) * t3)
            };
            out.push((
                v(
                    f(p0.0.x, p1.0.x, p2.0.x, p3.0.x),
                    f(p0.0.y, p1.0.y, p2.0.y, p3.0.y),
                    f(p0.0.z, p1.0.z, p2.0.z, p3.0.z),
                ),
                f(p0.1, p1.1, p2.1, p3.1).max(0.0),
            ));
        }
    }
    out.push(pts[m - 1]);
    out
}

#[derive(Default, Clone)]
pub struct Raw {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub idx: Vec<u32>,
}

crate::keep::kept!(Raw { pos, nrm, idx });

impl Raw {
    /// Throw away every triangle nobody can ever see (all three corners hidden), and the corners it used.
    pub fn cull(&mut self, hidden: impl Fn(Vec3) -> bool) {
        let h: Vec<bool> = self.pos.iter().map(|p| hidden(*p)).collect();
        let mut map = vec![u32::MAX; self.pos.len()];
        let (mut pos, mut nrm, mut idx) = (vec![], vec![], vec![]);
        for t in self.idx.chunks(3) {
            if t.iter().all(|i| h[*i as usize]) {
                continue;
            }
            for i in t {
                let i = *i as usize;
                if map[i] == u32::MAX {
                    map[i] = pos.len() as u32;
                    pos.push(self.pos[i]);
                    nrm.push(self.nrm[i]);
                }
                idx.push(map[i]);
            }
        }
        *self = Raw { pos, nrm, idx };
    }
}
/// Naive surface nets over a dense grid, but the function is only evaluated in
/// 8-cell blocks the surface can pass through.
pub fn mesh(lo: Vec3, hi: Vec3, h: f32, f: &(dyn Fn(Vec3) -> f32 + Sync)) -> Raw {
    const B: usize = 8;
    let dim = ((hi - lo) / h).ceil();
    let bn = [(dim.x as usize).div_ceil(B), (dim.y as usize).div_ceil(B), (dim.z as usize).div_ceil(B)];
    let n = [bn[0] * B + 1, bn[1] * B + 1, bn[2] * B + 1];
    let at = |x: usize, y: usize, z: usize| lo + v(x as f32, y as f32, z as f32) * h;
    let slab = n[0] * n[1];
    let mut grid = vec![0f32; slab * n[2]];
    let half = B as f32 * h * 0.5;
    let reach = half * 1.7321 * 1.6 + h;
    let threads = crate::work::threads();
    // One job per block layer in z; each layer owns its B slices (the last one owns the cap).
    let mut jobs: Vec<(usize, &mut [f32])> = vec![];
    {
        let mut rest = &mut grid[..];
        for bz in 0..bn[2] {
            let cnt = if bz + 1 == bn[2] { B + 1 } else { B };
            let (a, b) = rest.split_at_mut(cnt * slab);
            jobs.push((bz, a));
            rest = b;
        }
    }
    let q = std::sync::Mutex::new(jobs);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let Some((bz, sl)) = q.lock().unwrap().pop() else { break };
                    let zc = sl.len() / slab;
                    for by in 0..bn[1] {
                        for bx in 0..bn[0] {
                            let c = at(bx * B, by * B, bz * B) + Vec3::splat(half);
                            let dc = f(c);
                            let far = dc.abs() > reach;
                            let xe = if bx + 1 == bn[0] { B + 1 } else { B };
                            let ye = if by + 1 == bn[1] { B + 1 } else { B };
                            for z in 0..zc {
                                for y in 0..ye {
                                    for x in 0..xe {
                                        let (gx, gy) = (bx * B + x, by * B + y);
                                        sl[z * slab + gy * n[0] + gx] =
                                            if far { dc } else { f(at(gx, gy, bz * B + z)) };
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
    });
    let g = |x: usize, y: usize, z: usize| grid[z * slab + y * n[0] + x];
    let mut vid = vec![u32::MAX; slab * n[2]];
    let mut out = Raw::default();
    for z in 0..n[2] - 1 {
        for y in 0..n[1] - 1 {
            for x in 0..n[0] - 1 {
                let c = [
                    g(x, y, z),
                    g(x + 1, y, z),
                    g(x, y + 1, z),
                    g(x + 1, y + 1, z),
                    g(x, y, z + 1),
                    g(x + 1, y, z + 1),
                    g(x, y + 1, z + 1),
                    g(x + 1, y + 1, z + 1),
                ];
                let m = c.iter().filter(|d| **d < 0.0).count();
                if m == 0 || m == 8 {
                    continue;
                }
                let mut acc = Vec3::ZERO;
                let mut k = 0.0;
                for (a, b) in
                    [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)]
                {
                    if (c[a] < 0.0) != (c[b] < 0.0) {
                        let t = c[a] / (c[a] - c[b]);
                        let pa = v((a & 1) as f32, (a >> 1 & 1) as f32, (a >> 2) as f32);
                        let pb = v((b & 1) as f32, (b >> 1 & 1) as f32, (b >> 2) as f32);
                        acc += pa.lerp(pb, t);
                        k += 1.0;
                    }
                }
                vid[z * slab + y * n[0] + x] = out.pos.len() as u32;
                out.pos.push(at(x, y, z) + acc / k * h);
            }
        }
    }
    for z in 1..n[2] - 1 {
        for y in 1..n[1] - 1 {
            for x in 1..n[0] - 1 {
                let i = z * slab + y * n[0] + x;
                let s = grid[i] < 0.0;
                for (j, du, dv) in [(1usize, n[0], slab), (n[0], slab, 1), (slab, 1, n[0])] {
                    if (grid[i + j] < 0.0) != s {
                        let q = [vid[i - du - dv], vid[i - dv], vid[i], vid[i - du]];
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        let t =
                            if s { [q[0], q[1], q[2], q[0], q[2], q[3]] } else { [q[0], q[2], q[1], q[0], q[3], q[2]] };
                        out.idx.extend_from_slice(&t);
                    }
                }
            }
        }
    }
    // Pull vertices onto the true surface and take the normal from the field.
    let cnt = out.pos.len();
    out.nrm = vec![Vec3::Y; cnt];
    let chunk = cnt.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (ps, ns) in out.pos.chunks_mut(chunk).zip(out.nrm.chunks_mut(chunk)) {
            s.spawn(move || {
                for (p, nn) in ps.iter_mut().zip(ns) {
                    let gr = grad(f, *p, h * 0.5);
                    let l = gr.length().max(1e-4);
                    let step = (f(*p) / l).clamp(-0.6 * h, 0.6 * h);
                    *p -= gr / l * step;
                    *nn = grad(f, *p, h * 0.6).normalize_or(Vec3::Y);
                }
            });
        }
    });
    out
}
pub fn grad(f: &(dyn Fn(Vec3) -> f32 + Sync), p: Vec3, e: f32) -> Vec3 {
    v(
        f(p + v(e, 0., 0.)) - f(p - v(e, 0., 0.)),
        f(p + v(0., e, 0.)) - f(p - v(0., e, 0.)),
        f(p + v(0., 0., e)) - f(p - v(0., 0., e)),
    ) / (2.0 * e)
}
/// Ambient occlusion from the field: how closed-in a surface point is, 0 (shut) to 1 (open).
pub fn ao(f: &(dyn Fn(Vec3) -> f32 + Sync), p: Vec3, n: Vec3, reach: f32) -> f32 {
    let mut o = 0.0;
    let mut w = 1.0;
    let mut tot = 0.0;
    for i in 1..=4 {
        let d = reach * i as f32 / 4.0;
        o += w * (d - f(p + n * d)).max(0.0) / d;
        tot += w;
        w *= 0.7;
    }
    (1.0 - o / tot * 1.15).clamp(0.0, 1.0)
}
/// Walk from outside towards `a` along `d` until the surface.
pub fn raycast(f: &(dyn Fn(Vec3) -> f32 + Sync), mut o: Vec3, d: Vec3, max: f32) -> Vec3 {
    let mut t = 0.0;
    for _ in 0..60 {
        let s = f(o);
        if s < 0.004 || t > max {
            break;
        }
        let s = s.max(0.004) * 0.85;
        o += d * s;
        t += s;
    }
    o
}
