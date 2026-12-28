//! Signed distance helpers and a surface-nets mesher. The sculpts are written as
//! distance fields, meshed once at load, and only the mesh is animated.
use glam::{Vec2, Vec3, vec2, vec3};

pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}
/// Smooth subtraction of `b` from `a`.
pub fn ssub(a: f32, b: f32, k: f32) -> f32 {
    smax(a, -b, k)
}
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn sphere(p: Vec3, c: Vec3, r: f32) -> f32 {
    (p - c).length() - r
}
pub fn ellipsoid(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = p - c;
    let k0 = (q / r).length();
    let k1 = (q / (r * r)).length();
    if k1 < 1e-6 { return -r.min_element(); }
    k0 * (k0 - 1.0) / k1
}
pub fn capsule(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
    (pa - ba * h).length() - r
}
/// Capsule whose radius runs from `ra` to `rb`.
pub fn cone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
    (pa - ba * h).length() - mix(ra, rb, h)
}
pub fn round_box(p: Vec3, c: Vec3, b: Vec3, r: f32) -> f32 {
    let q = (p - c).abs() - b + Vec3::splat(r);
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
}
pub fn rot_x(p: Vec3, a: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    vec3(p.x, c * p.y - s * p.z, s * p.y + c * p.z)
}
pub fn rot_y(p: Vec3, a: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    vec3(c * p.x + s * p.z, p.y, -s * p.x + c * p.z)
}

/// Monotone-ish smooth interpolation through a table of rows keyed by `t`
/// (Catmull-Rom on uneven keys).
pub fn table<const N: usize>(rows: &[[f32; N]], t: f32) -> [f32; N] {
    let n = rows.len();
    if t <= rows[0][0] { return rows[0]; }
    if t >= rows[n - 1][0] { return rows[n - 1]; }
    let mut i = 0;
    while i + 2 < n && rows[i + 1][0] < t { i += 1; }
    let (r1, r2) = (&rows[i], &rows[i + 1]);
    let h = r2[0] - r1[0];
    let u = (t - r1[0]) / h;
    let mut out = [t; N];
    for k in 1..N {
        let slope = |a: &[f32; N], b: &[f32; N]| (b[k] - a[k]) / (b[0] - a[0]);
        let s = slope(r1, r2);
        let lim = |a: f32, b: f32| if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) };
        let m1 = if i > 0 { lim(slope(&rows[i - 1], r1), s) } else { s };
        let m2 = if i + 2 < n { lim(s, slope(r2, &rows[i + 2])) } else { s };
        let (u2, u3) = (u * u, u * u * u);
        out[k] = (2.0 * u3 - 3.0 * u2 + 1.0) * r1[k]
            + (u3 - 2.0 * u2 + u) * h * m1
            + (-2.0 * u3 + 3.0 * u2) * r2[k]
            + (u3 - u2) * h * m2;
    }
    out
}

#[derive(Clone, Default)]
pub struct Sculpt {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub idx: Vec<u32>,
}

/// Naive surface nets over a box, evaluated on all cores.
pub fn surface_nets(f: &(dyn Fn(Vec3) -> f32 + Sync), lo: Vec3, hi: Vec3, h: f32) -> Sculpt {
    let d = ((hi - lo) / h).ceil();
    let (nx, ny, nz) = (d.x as usize + 1, d.y as usize + 1, d.z as usize + 1);
    let mut g = vec![0f32; nx * ny * nz];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let per = nz.div_ceil(threads);
    std::thread::scope(|s| {
        for (ti, chunk) in g.chunks_mut(per * nx * ny).enumerate() {
            s.spawn(move || {
                for (i, v) in chunk.iter_mut().enumerate() {
                    let i = i + ti * per * nx * ny;
                    let p = lo + h * vec3((i % nx) as f32, (i / nx % ny) as f32, (i / (nx * ny)) as f32);
                    *v = f(p);
                }
            });
        }
    });
    let at = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    let mut cell = vec![u32::MAX; nx * ny * nz];
    let mut out = Sculpt::default();
    for z in 0..nz - 1 {
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let mut c = [0f32; 8];
                let mut mask = 0;
                for (k, ck) in c.iter_mut().enumerate() {
                    *ck = g[at(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2 & 1))];
                    if *ck < 0.0 { mask |= 1 << k; }
                }
                if mask == 0 || mask == 255 { continue; }
                let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                for a in 0..8usize {
                    for axis in 0..3 {
                        let b = a | (1 << axis);
                        if b == a || (c[a] < 0.0) == (c[b] < 0.0) { continue; }
                        let t = c[a] / (c[a] - c[b]);
                        let corner = |k: usize| vec3((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2 & 1) as f32);
                        sum += corner(a).lerp(corner(b), t);
                        n += 1.0;
                    }
                }
                cell[at(x, y, z)] = out.pos.len() as u32;
                out.pos.push(lo + h * (vec3(x as f32, y as f32, z as f32) + sum / n));
            }
        }
    }
    for z in 1..nz - 1 {
        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let a = g[at(x, y, z)] < 0.0;
                for axis in 0..3 {
                    let b = match axis { 0 => g[at(x + 1, y, z)], 1 => g[at(x, y + 1, z)], _ => g[at(x, y, z + 1)] } < 0.0;
                    if a == b { continue; }
                    let q = match axis {
                        0 => [at(x, y - 1, z - 1), at(x, y, z - 1), at(x, y, z), at(x, y - 1, z)],
                        1 => [at(x - 1, y, z - 1), at(x - 1, y, z), at(x, y, z), at(x, y, z - 1)],
                        _ => [at(x - 1, y - 1, z), at(x, y - 1, z), at(x, y, z), at(x - 1, y, z)],
                    }.map(|i| cell[i]);
                    if q.contains(&u32::MAX) { continue; }
                    let o = if a { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                    out.idx.extend(o.map(|k| q[k]));
                }
            }
        }
    }
    out.nrm = normals(&out.pos, &out.idx, 0);
    out
}

/// Area-weighted vertex normals, then `smooth` rounds of neighbour averaging:
/// broad planes instead of clay detail.
pub fn normals(pos: &[Vec3], idx: &[u32], smooth: usize) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; pos.len()];
    for t in idx.chunks_exact(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let fnrm = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
        n[a] += fnrm;
        n[b] += fnrm;
        n[c] += fnrm;
    }
    for v in &mut n { *v = v.normalize_or_zero(); }
    smooth_normals(&mut n, idx, smooth);
    n
}
pub fn smooth_normals(n: &mut Vec<Vec3>, idx: &[u32], rounds: usize) {
    for _ in 0..rounds {
        let mut m = n.clone();
        for t in idx.chunks_exact(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            m[a] += n[b] + n[c];
            m[b] += n[a] + n[c];
            m[c] += n[a] + n[b];
        }
        for v in &mut m { *v = v.normalize_or_zero(); }
        *n = m;
    }
}

/// March from `p` along `d` to the surface of `f`.
pub fn march(f: &dyn Fn(Vec3) -> f32, p: Vec3, d: Vec3) -> Vec3 {
    let mut q = p;
    for _ in 0..160 {
        let s = f(q);
        if s < 0.004 { break; }
        q += d * s * 0.6;
        if (q - p).length() > 60.0 { break; }
    }
    q
}
pub fn grad(f: &dyn Fn(Vec3) -> f32, p: Vec3, e: f32) -> Vec3 {
    let g = |d: Vec3| f(p + d * e) - f(p - d * e);
    vec3(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Z)
}

/// Point on an open Catmull-Rom curve, `t` in 0..1.
pub fn curve(pts: &[Vec2], t: f32) -> Vec2 {
    let n = pts.len() - 1;
    let x = t.clamp(0.0, 1.0) * n as f32;
    let i = (x as usize).min(n - 1);
    let u = x - i as f32;
    let p = |k: isize| {
        if k < 0 { pts[0] * 2.0 - pts[1] } else if k as usize > n { pts[n] * 2.0 - pts[n - 1] } else { pts[k as usize] }
    };
    let i = i as isize;
    let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
    0.5 * (2.0 * b + (c - a) * u + (2.0 * a - 5.0 * b + 4.0 * c - d) * u * u + (3.0 * b - a - 3.0 * c + d) * u * u * u)
}
pub fn curve3(pts: &[Vec3], t: f32) -> Vec3 {
    let xy: Vec<Vec2> = pts.iter().map(|p| p.truncate()).collect();
    let z: Vec<Vec2> = pts.iter().map(|p| vec2(p.z, 0.0)).collect();
    curve(&xy, t).extend(curve(&z, t).x)
}
