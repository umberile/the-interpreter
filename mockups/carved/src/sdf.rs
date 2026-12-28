//! Signed distance primitives, smooth operators and hash noise. Units are centimetres.
use glam::{Mat3, Quat, Vec2, Vec3, vec2, vec3};

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    vec3(x, y, z)
}
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}
/// Cubic smooth union: round fillet of size k.
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * h * k * (1.0 / 6.0)
}
pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

pub fn ellipsoid(p: Vec3, r: Vec3) -> f32 {
    let k0 = (p / r).length();
    let k1 = (p / (r * r)).length();
    if k1 < 1e-6 {
        return -r.min_element();
    }
    k0 * (k0 - 1.0) / k1
}
pub fn sphere(p: Vec3, r: f32) -> f32 {
    p.length() - r
}
pub fn capsule(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp01(pa.dot(ba) / ba.length_squared().max(1e-8));
    (pa - ba * h).length() - r
}
/// Capsule whose radius goes from ra to rb (cheap cone form, good enough for sculpting).
pub fn cone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp01(pa.dot(ba) / ba.length_squared().max(1e-8));
    (pa - ba * h).length() - mix(ra, rb, h)
}
/// Chain of cones through points with a radius each; hard min inside, continuous radii.
pub fn chain(p: Vec3, pts: &[(Vec3, f32)]) -> f32 {
    let mut d = 1e9f32;
    for w in pts.windows(2) {
        d = d.min(cone(p, w[0].0, w[1].0, w[0].1, w[1].1));
    }
    d
}
/// Distance to a chain plus the 0..n parameter along it.
pub fn chain_t(p: Vec3, pts: &[(Vec3, f32)]) -> (f32, f32) {
    let mut best = (1e9f32, 0.0);
    for (i, w) in pts.windows(2).enumerate() {
        let pa = p - w[0].0;
        let ba = w[1].0 - w[0].0;
        let h = clamp01(pa.dot(ba) / ba.length_squared().max(1e-8));
        let d = (pa - ba * h).length() - mix(w[0].1, w[1].1, h);
        if d < best.0 {
            best = (d, i as f32 + h);
        }
    }
    best
}
pub fn rbox(p: Vec3, h: Vec3, r: f32) -> f32 {
    let q = p.abs() - h + Vec3::splat(r);
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
}
/// Half space: negative behind the plane through `o` with outward normal `n`.
pub fn plane(p: Vec3, o: Vec3, n: Vec3) -> f32 {
    (p - o).dot(n.normalize())
}
pub fn cyl_y(p: Vec3, r: f32, h: f32, e: f32) -> f32 {
    let d = vec2(vec2(p.x, p.z).length() - r + e, p.y.abs() - h + e);
    d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - e
}
pub fn rot_x(p: Vec3, a: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    vec3(p.x, c * p.y - s * p.z, s * p.y + c * p.z)
}
pub fn rot_y(p: Vec3, a: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    vec3(c * p.x + s * p.z, p.y, -s * p.x + c * p.z)
}
pub fn rot_z(p: Vec3, a: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    vec3(c * p.x - s * p.y, s * p.x + c * p.y, p.z)
}
pub fn mirror(p: Vec3) -> Vec3 {
    vec3(p.x.abs(), p.y, p.z)
}
pub fn deg(a: f32) -> f32 {
    a.to_radians()
}
pub fn euler(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_rotation_y(deg(y)) * Quat::from_rotation_x(deg(x)) * Quat::from_rotation_z(deg(z))
}
/// Frame with +z along `z` and +y as close as possible to `up`.
pub fn frame(z: Vec3, up: Vec3) -> Mat3 {
    let z = z.normalize();
    let x = up.cross(z).normalize();
    Mat3::from_cols(x, z.cross(x), z)
}

pub fn hash_u(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
pub fn hash3i(x: i32, y: i32, z: i32) -> f32 {
    let h = hash_u((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663) ^ (z as u32).wrapping_mul(83492791));
    (h & 0xffffff) as f32 / 16777216.0
}
pub fn hash1(i: u32) -> f32 {
    (hash_u(i.wrapping_add(0x9e3779b9)) & 0xffffff) as f32 / 16777216.0
}
/// Value noise in -1..1.
pub fn noise(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c = |dx, dy, dz| hash3i(x + dx, y + dy, z + dz);
    let a = l(l(c(0, 0, 0), c(1, 0, 0), u.x), l(c(0, 1, 0), c(1, 1, 0), u.x), u.y);
    let b = l(l(c(0, 0, 1), c(1, 0, 1), u.x), l(c(0, 1, 1), c(1, 1, 1), u.x), u.y);
    l(a, b, u.z) * 2.0 - 1.0
}

/// Gaussian-like bump of an anisotropic distance.
pub fn bump(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = (p - c) / r;
    (-q.length_squared()).exp()
}
