//! Turning distance fields into dense meshes, and carving those meshes with chisel facets.
use crate::sdf::*;
use glam::{Vec3, vec3};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const THREADS: usize = 4;

/// One vertex as sculpted. `aux` = ambient occlusion, edge wear (0.5 neutral), roughness, material id.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vert {
    pub pos: Vec3,
    pub nrm: Vec3,
    pub col: Vec3,
    pub ao: f32,
    pub wear: f32,
    pub rough: f32,
    /// beard stubble 0..1, stippled in the shader
    pub stub: f32,
    pub mat: u8,
    pub bone: [u8; 4],
    pub wgt: [f32; 4],
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub v: Vec<Vert>,
    pub idx: Vec<u32>,
    /// morph targets: (position delta, normal delta) per vertex, one list per shape
    pub morphs: Vec<Vec<(Vec3, Vec3)>>,
}

/// Runs `f(i)` for 0..n on the worker threads, collecting results in order.
pub fn par_map<T: Send + Default + Clone, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let mut out = vec![T::default(); n];
    let chunk = 512.min(n / (THREADS * 4) + 1);
    let next = AtomicUsize::new(0);
    let ptr = SendPtr(out.as_mut_ptr());
    std::thread::scope(|s| {
        for _ in 0..THREADS {
            s.spawn(|| {
                let p = &ptr;
                loop {
                    let a = next.fetch_add(chunk, Ordering::Relaxed);
                    if a >= n {
                        break;
                    }
                    for i in a..(a + chunk).min(n) {
                        // each index is written by exactly one thread
                        unsafe { *p.0.add(i) = f(i) };
                    }
                }
            });
        }
    });
    out
}
struct SendPtr<T>(*mut T);
unsafe impl<T> Sync for SendPtr<T> {}

pub fn grad<F: Fn(Vec3) -> f32>(f: &F, p: Vec3, e: f32) -> Vec3 {
    let k = [vec3(1.0, -1.0, -1.0), vec3(-1.0, -1.0, 1.0), vec3(-1.0, 1.0, -1.0), vec3(1.0, 1.0, 1.0)];
    let mut g = Vec3::ZERO;
    for d in k {
        g += d * f(p + d * e);
    }
    g / (4.0 * e)
}

/// Naive surface nets over a sparse set of blocks.
pub fn extract<F: Fn(Vec3) -> f32 + Sync>(f: F, lo: Vec3, hi: Vec3, cell: f32) -> Mesh {
    const N: usize = 12;
    let size = cell * N as f32;
    let dims = ((hi - lo) / size).ceil();
    let (nx, ny, nz) = (dims.x as usize, dims.y as usize, dims.z as usize);
    let reach = size * 0.87 * 1.7 + cell;
    type Block = (Vec<(u64, Vec3)>, Vec<([u64; 4], bool)>);
    let key = |x: usize, y: usize, z: usize| (x as u64) | (y as u64) << 20 | (z as u64) << 40;
    let blocks: Vec<Block> = par_map(nx * ny * nz, |bi| {
        let (bx, by, bz) = (bi % nx, bi / nx % ny, bi / nx / ny);
        let o = lo + vec3(bx as f32, by as f32, bz as f32) * size;
        if f(o + Vec3::splat(size * 0.5)).abs() > reach {
            return Block::default();
        }
        const M: usize = N + 1;
        let mut s = vec![0f32; M * M * M];
        for z in 0..M {
            for y in 0..M {
                for x in 0..M {
                    s[x + M * (y + M * z)] = f(o + vec3(x as f32, y as f32, z as f32) * cell);
                }
            }
        }
        let at = |x: usize, y: usize, z: usize| s[x + M * (y + M * z)];
        let mut out = Block::default();
        for z in 0..N {
            for y in 0..N {
                for x in 0..N {
                    let mut c = Vec3::ZERO;
                    let mut n = 0.0;
                    let mut mask = 0;
                    for k in 0..8 {
                        if at(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2)) < 0.0 {
                            mask |= 1 << k;
                        }
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                        if (mask >> a & 1) != (mask >> b & 1) {
                            let pa = vec3((a & 1) as f32, (a >> 1 & 1) as f32, (a >> 2) as f32);
                            let pb = vec3((b & 1) as f32, (b >> 1 & 1) as f32, (b >> 2) as f32);
                            let da = at(x + (a & 1), y + (a >> 1 & 1), z + (a >> 2));
                            let db = at(x + (b & 1), y + (b >> 1 & 1), z + (b >> 2));
                            c += pa + (pb - pa) * (da / (da - db));
                            n += 1.0;
                        }
                    }
                    let (gx, gy, gz) = (bx * N + x, by * N + y, bz * N + z);
                    out.0.push((key(gx, gy, gz), o + (vec3(x as f32, y as f32, z as f32) + c / n) * cell));
                    let a0 = mask & 1 != 0;
                    if gx > 0 && gy > 0 && a0 != (mask >> 4 & 1 != 0) {
                        out.1.push(([key(gx - 1, gy - 1, gz), key(gx, gy - 1, gz), key(gx, gy, gz), key(gx - 1, gy, gz)], a0));
                    }
                    if gx > 0 && gz > 0 && a0 != (mask >> 2 & 1 != 0) {
                        out.1.push(([key(gx - 1, gy, gz - 1), key(gx - 1, gy, gz), key(gx, gy, gz), key(gx, gy, gz - 1)], a0));
                    }
                    if gy > 0 && gz > 0 && a0 != (mask >> 1 & 1 != 0) {
                        out.1.push(([key(gx, gy - 1, gz - 1), key(gx, gy, gz - 1), key(gx, gy, gz), key(gx, gy - 1, gz)], a0));
                    }
                }
            }
        }
        out
    });
    let total: usize = blocks.iter().map(|b| b.0.len()).sum();
    let mut map: HashMap<u64, u32> = HashMap::with_capacity(total);
    let mut m = Mesh::default();
    for b in &blocks {
        for (k, p) in &b.0 {
            map.insert(*k, m.v.len() as u32);
            m.v.push(Vert { pos: *p, col: Vec3::ONE, ao: 1.0, wear: 0.5, rough: 0.7, wgt: [1.0, 0.0, 0.0, 0.0], ..Default::default() });
        }
    }
    for b in &blocks {
        for (q, inside) in &b.1 {
            let g = |i: usize| map.get(&q[i]).copied();
            if let (Some(a), Some(b), Some(c), Some(d)) = (g(0), g(1), g(2), g(3)) {
                if *inside {
                    m.idx.extend([a, b, c, a, c, d]);
                } else {
                    m.idx.extend([a, c, b, a, d, c]);
                }
            }
        }
    }
    // pull the vertices onto the true surface so edges stay crisp
    let e = cell * 0.25;
    let ps = par_map(m.v.len(), |i| {
        let mut p = m.v[i].pos;
        for _ in 0..2 {
            let g = grad(&f, p, e);
            let l = g.length_squared().max(0.05);
            let s = f(p) * g / l;
            p -= s.clamp_length_max(cell * 0.6);
        }
        p
    });
    for (a, p) in m.v.iter_mut().zip(ps) {
        a.pos = p;
    }
    m.normals();
    m
}

impl Mesh {
    pub fn normals(&mut self) {
        let n = normals_of(&self.v.iter().map(|v| v.pos).collect::<Vec<_>>(), &self.idx);
        for (v, n) in self.v.iter_mut().zip(n) {
            v.nrm = n;
        }
    }

    /// Bakes occlusion from the field itself: a few short cones around the normal.
    pub fn bake_ao<F: Fn(Vec3) -> f32 + Sync>(&mut self, f: F, reach: f32) {
        let ao = par_map(self.v.len(), |i| {
            let (p, n) = (self.v[i].pos, self.v[i].nrm);
            let t = n.any_orthonormal_vector();
            let b = n.cross(t);
            let mut o = 0.0;
            let mut wsum = 0.0;
            for k in 0..6 {
                let d = if k == 0 {
                    n
                } else {
                    let a = k as f32 * std::f32::consts::TAU / 5.0;
                    (n * 0.62 + (t * a.cos() + b * a.sin()) * 0.78).normalize()
                };
                let w = if k == 0 { 1.4 } else { 1.0 };
                let mut vis = 1.0f32;
                for s in [0.06, 0.16, 0.36, 0.75] {
                    let h = s * reach;
                    vis = vis.min(f(p + n * 0.03 + d * h) / (h * 0.62) + 0.12);
                }
                o += clamp01(vis) * w;
                wsum += w;
            }
            o / wsum
        });
        for (v, a) in self.v.iter_mut().zip(ao) {
            v.ao *= a;
        }
    }

    /// Edge wear from mesh curvature at two scales: ridges > 0.5, creases < 0.5.
    pub fn bake_wear(&mut self, gain: f32) {
        let n = self.v.len();
        let mut p: Vec<Vec3> = self.v.iter().map(|v| v.pos).collect();
        for _ in 0..3 {
            let mut s = vec![Vec3::ZERO; n];
            let mut c = vec![0f32; n];
            for t in self.idx.chunks_exact(3) {
                for k in 0..3 {
                    let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                    s[a] += p[b];
                    c[a] += 1.0;
                }
            }
            for i in 0..n {
                if c[i] > 0.0 {
                    p[i] = p[i] * 0.3 + s[i] / c[i] * 0.7;
                }
            }
        }
        for (v, q) in self.v.iter_mut().zip(&p) {
            v.wear = clamp01(0.5 + (v.pos - *q).dot(v.nrm) * gain);
        }
    }

    pub fn append(&mut self, o: &Mesh) {
        let b = self.v.len() as u32;
        self.v.extend_from_slice(&o.v);
        self.idx.extend(o.idx.iter().map(|i| i + b));
    }
    pub fn map(mut self, f: impl Fn(Vec3) -> Vec3) -> Mesh {
        for v in &mut self.v {
            v.pos = f(v.pos);
        }
        self.normals();
        self
    }
    pub fn paint(mut self, f: impl Fn(&mut Vert)) -> Mesh {
        self.v.iter_mut().for_each(f);
        self
    }
    pub fn bone(mut self, b: u8) -> Mesh {
        for v in &mut self.v {
            v.bone = [b, 0, 0, 0];
            v.wgt = [1.0, 0.0, 0.0, 0.0];
        }
        self
    }
}

pub fn normals_of(p: &[Vec3], idx: &[u32]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; p.len()];
    for t in idx.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let k = (p[b] - p[a]).cross(p[c] - p[a]);
        n[a] += k;
        n[b] += k;
        n[c] += k;
    }
    n.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}

/// How the chisel behaves at a point.
#[derive(Clone, Copy, Default, Debug)]
pub struct Tool {
    /// facet radius in cm
    pub size: f32,
    /// 0 leaves the surface alone, 1 cuts full flat facets
    pub cut: f32,
    /// stroke direction (projected on the surface) and how much longer than wide it is
    pub dir: Vec3,
    pub stretch: f32,
    /// random tilt of each cut, radians
    pub tilt: f32,
    /// hollow of each cut, as a gouge leaves: slope at the rim of the cut
    pub scoop: f32,
    /// facets never run from one group into another (hair, skin, brow)
    pub group: u8,
}

#[derive(Clone, Copy)]
struct Cut {
    c: Vec3,
    n: Vec3,
    t: Vec3,
    s: f32,
    st: f32,
    group: u8,
}

/// Cuts the surface into planes. Vertices are clustered into facets by how flat the group would be
/// (a few rounds of k-means on position and normal), then the mesh is relaxed until every triangle
/// faces the way its facet does. Neighbouring planes meet in clean ridges wherever they are.
/// Returns how far each vertex moved along its old normal.
pub fn carve<T: Fn(Vec3, Vec3) -> Tool + Sync>(m: &mut Mesh, tool: T, seed: u32) -> Vec<f32> {
    let n = m.v.len();
    let p0: Vec<Vec3> = m.v.iter().map(|v| v.pos).collect();
    let n0: Vec<Vec3> = m.v.iter().map(|v| v.nrm).collect();
    let tools: Vec<Tool> = par_map(n, |i| tool(p0[i], n0[i]));
    // normals a little smoothed, so facets follow the form and not the noise
    let mut sn = n0.clone();
    for _ in 0..3 {
        let mut s = sn.clone();
        for t in m.idx.chunks_exact(3) {
            for k in 0..3 {
                s[t[k] as usize] += sn[t[(k + 1) % 3] as usize];
            }
        }
        sn = s.into_iter().map(|x| x.normalize_or(Vec3::Y)).collect();
    }
    let gs = (tools.iter().map(|t| t.size * t.stretch.max(1.0)).fold(0.0, f32::max) * 0.55).max(0.3);
    let cell = |p: Vec3| {
        let q = (p / gs).floor();
        (q.x as i32, q.y as i32, q.z as i32)
    };
    type Grid = HashMap<(i32, i32, i32), Vec<u32>>;
    let around = |grid: &Grid, p: Vec3, r: f32, f: &mut dyn FnMut(usize)| {
        let (c, k) = (cell(p), (r / gs).ceil() as i32);
        for x in -k..=k {
            for y in -k..=k {
                for z in -k..=k {
                    if let Some(l) = grid.get(&(c.0 + x, c.1 + y, c.2 + z)) {
                        l.iter().for_each(|j| f(*j as usize));
                    }
                }
            }
        }
    };
    // dart throwing for the first guess
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_by_key(|i| hash_u(i ^ seed.wrapping_mul(7919)));
    let mut cuts: Vec<Cut> = vec![];
    let mut grid = Grid::new();
    let along = |t: &Tool, n: Vec3, id: u32| {
        let d = t.dir - n * t.dir.dot(n);
        let d = if d.length_squared() < 1e-4 { n.any_orthonormal_vector() } else { d.normalize() };
        (d + n.cross(d) * (hash1(id * 5 + seed) - 0.5) * 0.7).normalize()
    };
    for &i in &order {
        let i = i as usize;
        let (p, nn, t) = (p0[i], sn[i], &tools[i]);
        let r = (t.size * 1.45).max(0.15);
        let mut ok = true;
        around(&grid, p, r * t.stretch.sqrt(), &mut |j| {
            let s = &cuts[j];
            let d = p - s.c;
            let (u, w) = (d.dot(s.t) / s.st, d.dot(s.n.cross(s.t)));
            if s.group == t.group && u * u + w * w < r * r && s.n.dot(nn) > 0.3 && d.length_squared() < r * r * s.st * s.st {
                ok = false;
            }
        });
        if ok {
            let id = cuts.len() as u32;
            grid.entry(cell(p)).or_default().push(id);
            cuts.push(Cut { c: p, n: nn, t: along(t, nn, id), s: t.size.max(0.1), st: t.stretch.max(1.0), group: t.group });
        }
    }
    let assign = |cuts: &[Cut], grid: &Grid| -> Vec<u32> {
        par_map(n, |i| {
            let (p, nn, t) = (p0[i], sn[i], &tools[i]);
            let mut best = (1e9f32, u32::MAX);
            around(grid, p, t.size * t.stretch.max(1.0) * 1.7 + 0.1, &mut |j| {
                let s = &cuts[j];
                if s.group != t.group {
                    return;
                }
                let d = p - s.c;
                let (u, w, h) = (d.dot(s.t) / s.st, d.dot(s.n.cross(s.t)), d.dot(s.n));
                let e = (1.0 - nn.dot(s.n)) * 5.0 + ((u * u + w * w) * 0.30 + h * h * 2.0) / (s.s * s.s);
                if e < best.0 {
                    best = (e, j as u32);
                }
            });
            best.1
        })
    };
    let mut own = assign(&cuts, &grid);
    for _ in 0..5 {
        let mut c = vec![Vec3::ZERO; cuts.len()];
        let mut nn = vec![Vec3::ZERO; cuts.len()];
        let mut k = vec![0f32; cuts.len()];
        for i in 0..n {
            if let Some(kk) = k.get_mut(own[i] as usize) {
                *kk += 1.0;
                c[own[i] as usize] += p0[i];
                nn[own[i] as usize] += sn[i];
            }
        }
        grid.clear();
        for (j, s) in cuts.iter_mut().enumerate() {
            if k[j] > 0.0 {
                s.c = c[j] / k[j];
                s.n = nn[j].normalize_or(s.n);
                s.t = (s.t - s.n * s.t.dot(s.n)).normalize_or(s.n.any_orthonormal_vector());
                grid.entry(cell(s.c)).or_default().push(j as u32);
            }
        }
        own = assign(&cuts, &grid);
    }
    // which way each vertex's facet faces
    let amount = carve_amount();
    let want: Vec<Vec3> = par_map(n, |i| {
        let t = &tools[i];
        let Some(s) = cuts.get(own[i] as usize) else { return n0[i] };
        let h = |k: u32| hash1(own[i].wrapping_mul(31).wrapping_add(k).wrapping_add(seed * 977)) * 2.0 - 1.0;
        let b = s.n.cross(s.t);
        let d = p0[i] - s.c;
        let tilt = (s.t * h(2) * 0.6 + b * h(3)) * t.tilt;
        let hollow = (s.t * d.dot(s.t) / s.st + b * d.dot(b)) / s.s * t.scoop;
        let f = (s.n + tilt - hollow).normalize();
        n0[i].lerp(f, (t.cut * amount).min(1.0)).normalize_or(n0[i])
    });
    let mut p = p0.clone();
    for i in 0..n {
        if let Some(s) = cuts.get(own[i] as usize) {
            let h = (p[i] - s.c).dot(s.n);
            p[i] -= s.n * h.clamp(-0.35 * s.s, 0.35 * s.s) * tools[i].cut * amount;
        }
    }
    let mut deg = vec![0f32; n];
    for t in &m.idx {
        deg[*t as usize] += 1.0;
    }
    let face: Vec<Vec3> = m.idx.chunks_exact(3).map(|t| (want[t[0] as usize] + want[t[1] as usize] + want[t[2] as usize]).normalize_or(Vec3::Y)).collect();
    let mut acc = vec![Vec3::ZERO; n];
    for round in 0..70 {
        acc.fill(Vec3::ZERO);
        for (t, f) in m.idx.chunks_exact(3).zip(&face) {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let g = (p[a] + p[b] + p[c]) / 3.0;
            acc[a] += *f * f.dot(g - p[a]);
            acc[b] += *f * f.dot(g - p[b]);
            acc[c] += *f * f.dot(g - p[c]);
        }
        let tether = if round < 50 { 0.012 } else { 0.0 };
        for i in 0..n {
            if deg[i] > 0.0 {
                let q = p[i];
                p[i] = q + acc[i] / deg[i] * 1.6 + (p0[i] - q) * tether;
            }
        }
    }
    for i in 0..n {
        m.v[i].pos = p[i];
    }
    m.normals();
    (0..n).map(|i| (p[i] - p0[i]).dot(n0[i])).collect()
}

// ---------- direct mesh builders for thin and turned things ----------

fn vert(p: Vec3) -> Vert {
    Vert { pos: p, col: Vec3::ONE, ao: 1.0, wear: 0.5, rough: 0.6, wgt: [1.0, 0.0, 0.0, 0.0], ..Default::default() }
}

/// Sweeps a circle of varying radius along a path (Catmull-Rom through the points).
pub fn tube(pts: &[(Vec3, f32)], sides: usize, sub: usize, closed: bool) -> Mesh {
    let n = pts.len();
    let at = |i: isize| -> (Vec3, f32) {
        if closed { pts[i.rem_euclid(n as isize) as usize] } else { pts[i.clamp(0, n as isize - 1) as usize] }
    };
    let mut c: Vec<(Vec3, f32)> = vec![];
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        for s in 0..sub {
            let t = s as f32 / sub as f32;
            let i = i as isize;
            let (a, b, cc, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            let q = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            c.push((vec3(q(a.0.x, b.0.x, cc.0.x, d.0.x), q(a.0.y, b.0.y, cc.0.y, d.0.y), q(a.0.z, b.0.z, cc.0.z, d.0.z)), mix(b.1, cc.1, t)));
        }
    }
    if !closed {
        c.push(pts[n - 1]);
    }
    let k = c.len();
    let mut m = Mesh::default();
    let mut up = Vec3::ZERO;
    for i in 0..k {
        let d = if closed { c[(i + 1) % k].0 - c[(i + k - 1) % k].0 } else { c[(i + 1).min(k - 1)].0 - c[i.saturating_sub(1)].0 }.normalize_or(Vec3::Y);
        up = if i == 0 { d.any_orthonormal_vector() } else { (up - d * up.dot(d)).normalize_or(d.any_orthonormal_vector()) };
        let r = d.cross(up);
        for s in 0..sides {
            let a = s as f32 / sides as f32 * std::f32::consts::TAU;
            m.v.push(vert(c[i].0 + (up * a.cos() + r * a.sin()) * c[i].1));
        }
    }
    let rings = if closed { k } else { k - 1 };
    for i in 0..rings {
        for s in 0..sides {
            let (a, b) = (i * sides + s, i * sides + (s + 1) % sides);
            let (d, e) = ((i + 1) % k * sides + s, (i + 1) % k * sides + (s + 1) % sides);
            m.idx.extend([a as u32, b as u32, e as u32, a as u32, e as u32, d as u32]);
        }
    }
    if !closed {
        for (ring, flip) in [(0usize, true), (k - 1, false)] {
            let ci = m.v.len() as u32;
            m.v.push(vert(c[ring].0));
            for s in 0..sides {
                let (a, b) = ((ring * sides + s) as u32, (ring * sides + (s + 1) % sides) as u32);
                m.idx.extend(if flip { [ci, b, a] } else { [ci, a, b] });
            }
        }
    }
    m.normals();
    m
}

/// Lathe: profile of (radius, y) turned around the y axis. Hard corners are doubled by the caller.
pub fn lathe(profile: &[(f32, f32)], sides: usize) -> Mesh {
    let mut m = Mesh::default();
    for w in profile.windows(2) {
        let b = m.v.len() as u32;
        for (r, y) in w {
            for s in 0..=sides {
                let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                m.v.push(vert(vec3(a.cos() * r, *y, a.sin() * r)));
            }
        }
        let n = sides as u32 + 1;
        for s in 0..sides as u32 {
            m.idx.extend([b + s, b + n + s, b + n + s + 1, b + s, b + n + s + 1, b + s + 1]);
        }
    }
    m.normals();
    m
}

/// Flat sheet spanned by u and v from corner o, split n x k, facing u x v.
pub fn sheet(o: Vec3, u: Vec3, w: Vec3, n: usize, k: usize) -> Mesh {
    let mut m = Mesh::default();
    for j in 0..=k {
        for i in 0..=n {
            m.v.push(vert(o + u * (i as f32 / n as f32) + w * (j as f32 / k as f32)));
        }
    }
    let r = n as u32 + 1;
    for j in 0..k as u32 {
        for i in 0..n as u32 {
            let a = j * r + i;
            m.idx.extend([a, a + 1, a + r + 1, a, a + r + 1, a + r]);
        }
    }
    m.normals();
    m
}

/// UV sphere whose pole looks along +z.
pub fn ball(r: f32, n: usize) -> Mesh {
    let mut m = Mesh::default();
    for j in 0..=n {
        let t = j as f32 / n as f32 * std::f32::consts::PI;
        for i in 0..=n * 2 {
            let a = i as f32 / (n * 2) as f32 * std::f32::consts::TAU;
            m.v.push(vert(vec3(t.sin() * a.cos(), t.sin() * a.sin(), t.cos()) * r));
        }
    }
    let w = n as u32 * 2 + 1;
    for j in 0..n as u32 {
        for i in 0..n as u32 * 2 {
            let a = j * w + i;
            m.idx.extend([a, a + w, a + w + 1, a, a + w + 1, a + 1]);
        }
    }
    for v in &mut m.v {
        v.nrm = v.pos.normalize();
    }
    m
}

/// CARVE=0 in the environment shows the bare sculpt; handy when judging form.
pub fn carve_amount() -> f32 {
    use std::sync::OnceLock;
    static A: OnceLock<f32> = OnceLock::new();
    *A.get_or_init(|| std::env::var("CARVE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0))
}
