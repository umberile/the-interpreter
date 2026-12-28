//! The two heads. Units are centimetres, eye line at y = 0, face towards +z, the
//! character's own left towards +x.
use crate::sdf::*;
use glam::{Quat, Vec3};

/// Landmarks shared by the sculpt, the drawn ink lines, the morphs and the shader.
#[derive(Clone, Copy)]
pub struct Face {
    pub eye: Vec3,
    pub er: f32,
    pub mouth_y: f32,
    pub mouth_c: f32,
    pub mouth_hw: f32,
    pub brow_y: f32,
    pub jaw: Vec3,
    pub nose_y: f32,
    pub chin_y: f32,
}
pub const PF: Face = Face {
    eye: Vec3::new(3.25, 0.0, 6.75),
    er: 1.42,
    mouth_y: -7.15,
    mouth_c: -0.035,
    mouth_hw: 2.75,
    brow_y: 1.9,
    jaw: Vec3::new(0., -1.6, -0.6),
    nose_y: -4.4,
    chin_y: -11.3,
};
pub const IF: Face = Face {
    eye: Vec3::new(3.0, 0.0, 6.5),
    er: 1.36,
    mouth_y: -6.2,
    mouth_c: -0.03,
    mouth_hw: 2.2,
    brow_y: 1.75,
    jaw: Vec3::new(0., -1.5, -0.6),
    nose_y: -4.2,
    chin_y: -10.6,
};

pub fn mouth_line(f: &Face, x: f32) -> f32 {
    f.mouth_y + f.mouth_c * x * x
}

/// An ear leans back and stands off the skull.
fn ear_turn() -> Quat {
    Quat::from_rotation_y(0.42) * Quat::from_rotation_x(-0.16)
}
/// A point given in the ear's own frame (x out, y up, z forward), left ear.
pub fn on_ear(c: Vec3, s: f32, l: Vec3) -> Vec3 {
    c + ear_turn() * l * s
}
fn ear(a: Vec3, c: Vec3, s: f32, lobe: f32) -> f32 {
    let q = ear_turn();
    let l = (q.inverse() * (a - c)) / s; // x out, y up, z forward
    let mut d = ell(l, v(0., 0.1, 0.), v(0.55, 3.0, 1.75));
    d = smin(d, ell(l, v(0.0, -2.35, 0.45), v(0.42, 0.95 * lobe, 0.75)), 0.5);
    // Helix: raised rim.
    let rim = catmull(
        &[
            (v(0.35, -0.2, 1.25), 0.2),
            (v(0.55, 1.5, 1.35), 0.27),
            (v(0.6, 2.75, 0.3), 0.33),
            (v(0.6, 2.1, -1.25), 0.34),
            (v(0.55, 0.2, -1.65), 0.3),
            (v(0.45, -1.6, -0.9), 0.24),
            (v(0.35, -2.5, 0.0), 0.2),
        ],
        4,
    );
    d = smin(d, tube(l, &rim), 0.22);
    d = scut(d, ell(l, v(0.75, -0.35, 0.45), v(0.75, 1.25, 0.8)), 0.25); // concha
    d = scut(d, ell(l, v(0.75, 1.35, 0.05), v(0.42, 0.95, 0.75)), 0.25); // scapha
    d = smin(d, sph(l, v(0.45, -0.45, 1.35), 0.38), 0.25); // tragus
    d * s
}

/// Nose as a carved wedge: a narrow ridge, two side planes, a base that widens downwards.
fn wedge(a: Vec3, top: (f32, f32, f32), bot: (f32, f32, f32), back: f32, rr: (f32, f32)) -> f32 {
    // (y, ridge z, half width at the back)
    let t = ((top.0 - a.y) / (top.0 - bot.0)).clamp(0.0, 1.0);
    let (zr, w, r) = (mix(top.1, bot.1, t), mix(top.2, bot.2, t), mix(rr.0, rr.1, t));
    let h = zr - back;
    let l = (h * h + w * w).sqrt();
    let side = ((a.x - r).max(0.0) * h + (a.z - zr) * w) / l;
    let side = side.max((a.z - zr) * 0.9).max(back - 1.0 - a.z);
    smax(side, (a.y - top.0).max(bot.0 - a.y), 0.8)
}
/// Piecewise-linear table look-up, softened.
fn table(t: &[(f32, f32)], x: f32) -> f32 {
    if x <= t[0].0 {
        return t[0].1;
    }
    for w in t.windows(2) {
        if x < w[1].0 {
            return mix(w[0].1, w[1].1, ss(w[0].0, w[1].0, x) * 0.5 + 0.5 * (x - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    t[t.len() - 1].1
}

/// A flat cut through the mass: positive outside. Faces are carved from planes, so that a threshold gives a shape.
#[inline]
fn pl(a: Vec3, on: Vec3, n: Vec3) -> f32 {
    (a - on).dot(n.normalize())
}

pub fn prisoner(p0: Vec3) -> f32 {
    let mut p = p0;
    p.x += 0.25 * ss(-4.0, -11.0, p.y); // chin carried slightly to his right
    let a = v(p.x.abs(), p.y, p.z);
    // --- masses: cranium, face block, jaw, cheekbones, brow
    let mut d = ell(a, v(0., 2.7, -1.6), v(7.3, 7.6, 9.0));
    d = smin(d, ell(a, v(0., 3.1, 3.0), v(6.5, 5.3, 5.4)), 1.6);
    let mut f = ell(a, v(0., -3.2, 2.5), v(6.6, 6.8, 6.3));
    f = smin(f, ell(a, v(0., -7.4, 2.7), v(5.8, 4.3, 6.0)), 1.8);
    d = smin(d, f, 1.8);
    let ram = cap(a, v(5.9, -2.0, -0.8), v(5.6, -6.9, -0.2), 1.0, 1.35);
    let bod = cap(a, v(5.6, -7.0, 0.0), v(2.7, -9.9, 6.0), 1.4, 1.4);
    d = smin(d, smin(ram, bod, 1.0), 2.0);
    d = smin(d, ell(a, v(0., -9.8, 6.8), v(3.0, 1.8, 1.8)), 1.2);
    d = smin(d, cap(a, v(6.0, -1.5, 0.8), v(5.3, -2.1, 5.0), 0.85, 1.3), 1.6);
    d = smin(d, cap(a, v(5.3, -2.1, 5.0), v(2.8, -3.2, 7.0), 1.3, 1.0), 1.6);
    let br = smin(
        cap(a, v(0.9, 1.5, 7.45), v(3.9, 1.9, 6.7), 1.1, 1.05),
        cap(a, v(3.9, 1.9, 6.7), v(5.7, 0.9, 4.0), 1.05, 0.75),
        0.8,
    );
    d = smin(d, br, 1.3);
    // --- the planes that turn it: temple, side of the face, front of the cheek
    d = smax(d, pl(a, v(6.55, 2.0, 4.0), v(0.93, 0.05, 0.38)), 0.9);
    d = smax(d, pl(a, v(5.75, -5.0, 3.0), v(0.90, -0.17, 0.40)), 1.1);
    d = smax(d, pl(a, v(3.6, -5.2, 7.35), v(0.50, -0.10, 0.86)), 1.1);
    // --- orbit
    d = scut(d, ellq(a, v(3.25, -0.15, 8.9), v(2.2, 1.25, 1.75), Quat::from_rotation_z(-0.1)), 0.7);
    d = smin(d, sph(a, PF.eye, PF.er), 0.28);
    d = smin(d, cap(a, v(2.4, 1.2, 7.65), v(4.75, 0.5, 6.7), 0.42, 0.45), 0.7); // hooded outer lid
    d = scut(d, cap(a, v(1.75, -1.35, 8.6), v(3.4, -2.35, 8.5), 0.12, 0.05), 0.7); // tear trough
    // --- nose: once broken, so the bridge bends
    let mut n = p;
    n.x -= 0.34 * ss(1.0, -1.2, p.y) - 0.46 * ss(-1.2, -4.2, p.y);
    let na = v(n.x.abs(), n.y, n.z);
    let bump = 0.34 * (-((n.y + 0.9) / 0.9).powi(2)).exp();
    let mut nose = wedge(na - v(0., 0., bump), (1.6, 8.35, 1.25), (-4.15, 11.25, 1.9), 7.0, (0.42, 0.62));
    nose = smin(nose, ell(na, v(0., -3.75, 10.4), v(1.05, 0.8, 1.0)), 0.7);
    nose = smin(nose, ell(na, v(1.45, -3.85, 8.95), v(0.66, 0.72, 1.15)), 0.7);
    d = smin(d, nose, 0.8);
    d = scut(d, ellq(na, v(0.8, -4.65, 9.6), v(0.42, 0.34, 0.72), Quat::from_rotation_y(-0.3)), 0.22);
    d = scut(d, cap(na, v(2.35, -3.3, 9.0), v(2.5, -4.3, 8.6), 0.14, 0.14), 0.5); // wing crease
    // --- muzzle and lips
    d = smin(d, ell(a, v(0., -6.7, 5.8), v(3.6, 2.7, 3.0)), 1.6);
    let ml = mouth_line(&PF, a.x);
    d = scut(d, cap(a, v(0., -5.1, 9.4), v(0., -6.1, 9.6), 0.22, 0.3), 0.5); // philtrum
    let up = cap(a, v(0.35, ml + 0.40, 8.62), v(2.35, ml + 0.16, 7.75), 0.40, 0.2);
    let lo = cap(a, v(0., ml - 0.50, 8.48), v(2.1, ml - 0.26, 7.65), 0.54, 0.24);
    d = smin(d, up, 0.4);
    d = smin(d, lo, 0.42);
    d = scut(d, ell(a, v(0., -8.7, 9.45), v(2.0, 0.45, 0.75)), 0.8); // under lower lip
    if a.x < PF.mouth_hw + 0.6 {
        d = scut(d, v(0., a.y - ml, (a.z - 9.2 + a.x * a.x * 0.15).max(-1.0) * 0.4).length() - 0.05, 0.22);
    }
    // --- neck, thick, with cords and larynx
    let mut nk = capf(p, v(0., -5.0, -3.4), v(0., -22.0, -5.2), 5.7, 6.1, Vec3::Z, 0.95);
    nk = smin(nk, cap(a, v(5.6, -4.2, -2.8), v(1.8, -19.0, 1.6), 1.05, 1.05), 1.5);
    nk = smin(nk, ell(a, v(0., -13.6, 1.3), v(1.2, 1.6, 1.3)), 1.4);
    nk = smin(nk, cap(a, v(3.6, -8.0, -5.6), v(4.4, -21.0, -6.6), 2.9, 2.6), 2.5); // trapezius
    d = smin(d, nk, 1.0);
    d = scut(d, cap(a, v(4.4, -9.4, 1.0), v(0., -12.0, 4.4), 0.5, 0.7), 1.2); // under-jaw plane
    d = smin(d, ear(a, v(7.1, -1.3, -1.6), 1.0, 1.0), 0.5);
    d
}
/// Negative inside the hair region, about a centimetre per unit near the edge.
pub fn prisoner_hairline(a: Vec3) -> f32 {
    // seven uneven clumps, not a row of teeth
    let sp = a.x.atan2(a.z + 1.0).to_degrees();
    let mut tuft = 0.0f32;
    for (c, w, l) in [
        (-33.0f32, 9.0f32, 0.55f32),
        (-17.0, 6.0, 0.9),
        (-6.0, 7.0, 0.35),
        (5.0, 5.0, 0.8),
        (15.0, 8.0, 0.5),
        (29.0, 6.0, 0.75),
        (39.0, 5.0, 0.4),
    ] {
        let q = (sp - c) / w;
        tuft = tuft.max(l * (1.0 - (q + 0.25 * (a.y - 6.5)).abs()).max(0.0));
    }
    let ph = sp.abs();
    let y = table(
        &[
            (0., 6.35),
            (8., 6.55),
            (20., 7.3),
            (31., 7.9),
            (40., 7.2),
            (47., 5.0),
            (54., 3.6),
            (60., 2.4),
            (68., 0.9),
            (74., -0.6),
            (80., -1.6),
            (84., -1.4),
            (88., 1.4),
            (100., 2.2),
            (112., 0.8),
            (122., -2.2),
            (140., -4.8),
            (180., -5.4),
        ],
        ph,
    );
    (y - tuft - a.y) * 0.62
}

pub fn inspector(p0: Vec3) -> f32 {
    let mut p = p0;
    p.x -= 0.12 * ss(-4.0, -10.0, p.y);
    let a = v(p.x.abs(), p.y, p.z);
    let mut d = ell(a, v(0., 2.6, -1.5), v(6.7, 7.4, 8.6));
    d = smin(d, ell(a, v(0., 2.9, 2.8), v(5.9, 5.2, 5.2)), 1.8);
    let mut f = ell(a, v(0., -2.7, 2.4), v(5.85, 6.3, 6.0));
    f = smin(f, ell(a, v(0., -6.3, 2.6), v(4.6, 4.1, 5.5)), 2.0);
    d = smin(d, f, 1.8);
    let ram = cap(a, v(4.95, -1.8, -0.8), v(4.5, -5.8, 0.0), 0.85, 0.95);
    let bod = cap(a, v(4.5, -5.9, 0.2), v(1.9, -8.9, 5.9), 1.0, 1.15);
    d = smin(d, smin(ram, bod, 0.9), 2.2);
    d = smin(d, ell(a, v(0., -8.9, 6.5), v(2.2, 1.45, 1.5)), 1.4);
    d = smin(d, cap(a, v(5.4, -1.2, 0.8), v(4.8, -1.75, 4.7), 0.7, 1.15), 1.5); // high cheekbones
    d = smin(d, cap(a, v(4.8, -1.75, 4.7), v(2.6, -2.8, 6.8), 1.15, 0.85), 1.5);
    let br = smin(
        cap(a, v(0.8, 1.3, 6.9), v(3.7, 1.8, 6.15), 0.85, 0.85),
        cap(a, v(3.7, 1.8, 6.15), v(5.2, 0.9, 3.7), 0.85, 0.6),
        0.8,
    );
    d = smin(d, br, 1.4);
    d = smax(d, pl(a, v(5.95, 2.0, 4.0), v(0.94, 0.05, 0.36)), 0.9);
    d = smax(d, pl(a, v(4.95, -4.7, 3.2), v(0.88, -0.24, 0.41)), 1.0);
    d = smax(d, pl(a, v(3.1, -4.8, 6.95), v(0.53, -0.12, 0.84)), 1.0);
    d = scut(d, ellq(a, v(3.0, -0.05, 8.6), v(2.05, 1.25, 1.75), Quat::from_rotation_z(-0.08)), 0.7);
    d = smin(d, sph(a, IF.eye, IF.er), 0.28);
    d = smin(d, cap(a, v(2.3, 1.2, 7.25), v(4.4, 0.45, 6.3), 0.36, 0.4), 0.7);
    d = scut(d, cap(a, v(1.55, -1.25, 8.2), v(3.1, -2.2, 8.1), 0.1, 0.05), 0.65); // tear trough
    // long narrow nose, high bridge with a slight hook, a tip that hangs clear of the lip
    let mut n = p;
    n.x += 0.1 * ss(0.0, -3.0, p.y);
    let na = v(n.x.abs(), n.y, n.z);
    let bump = 0.40 * (-((n.y + 0.9) / 1.0).powi(2)).exp();
    let mut nose = wedge(na - v(0., 0., bump), (1.5, 7.95, 0.95), (-3.8, 10.25, 1.35), 6.7, (0.28, 0.40));
    nose = smin(nose, ell(na, v(0., -3.45, 9.65), v(0.78, 0.68, 0.85)), 0.6);
    nose = smin(nose, ell(na, v(1.0, -3.5, 8.55), v(0.5, 0.56, 1.0)), 0.6);
    d = smin(d, nose, 0.7);
    d = scut(d, ellq(na, v(0.58, -4.2, 9.2), v(0.3, 0.26, 0.62), Quat::from_rotation_y(-0.25)), 0.18);
    d = scut(d, cap(na, v(1.8, -3.1, 8.6), v(1.85, -3.9, 8.2), 0.11, 0.11), 0.45);
    d = smin(d, ell(a, v(0., -6.0, 5.55), v(3.1, 2.5, 2.7)), 1.6);
    let ml = mouth_line(&IF, a.x);
    d = scut(d, cap(a, v(0., -4.5, 8.9), v(0., -5.4, 9.0), 0.18, 0.25), 0.45);
    let up = cap(a, v(0.3, ml + 0.28, 8.02), v(2.0, ml + 0.12, 7.3), 0.32, 0.16);
    let lo = cap(a, v(0., ml - 0.40, 7.95), v(1.8, ml - 0.20, 7.22), 0.42, 0.2);
    d = smin(d, up, 0.34);
    d = smin(d, lo, 0.38);
    d = scut(d, ell(a, v(0., ml - 1.6, 8.85), v(1.7, 0.4, 0.7)), 0.7);
    if a.x < IF.mouth_hw + 0.6 {
        d = scut(d, v(0., a.y - ml, (a.z - 8.65 + a.x * a.x * 0.17).max(-1.0) * 0.4).length() - 0.05, 0.2);
    }
    d = smin(d, ell(a, v(3.35, -7.7, 4.0), v(0.9, 0.9, 1.5)), 1.8); // slight jowl breaking the jaw line
    let mut nk = capf(p, v(0., -5.0, -3.2), v(0., -22.0, -4.6), 4.05, 4.15, Vec3::Z, 0.98);
    nk = smin(nk, cap(a, v(4.5, -4.0, -2.6), v(1.4, -18.5, 0.7), 0.75, 0.7), 1.2);
    nk = smin(nk, cap(a, v(1.0, -10.5, 0.5), v(1.3, -18.0, 0.2), 0.42, 0.38), 0.8);
    nk = smin(nk, cap(a, v(2.4, -9.0, -4.4), v(2.5, -21.0, -5.0), 1.7, 1.6), 2.5);
    d = smin(d, nk, 0.9);
    d = scut(d, cap(a, v(3.9, -8.6, 1.0), v(0., -11.0, 4.2), 0.45, 0.6), 1.0);
    d = smin(d, ear(a, v(6.4, -1.4, -1.5), 0.9, 1.05), 0.45);
    d
}

pub const KNOT: Vec3 = Vec3::new(0., 6.4, -11.6);
/// Height of her hairline at an angle from the front, in degrees.
pub fn inspector_hairline(ph: f32) -> f32 {
    table(
        &[
            (0., 6.2),
            (10., 6.0),
            (25., 5.6),
            (38., 4.5),
            (48., 3.1),
            (58., 1.8),
            (70., 1.0),
            (82., 1.0),
            (100., 0.9),
            (110., -1.4),
            (125., -4.0),
            (180., -4.6),
        ],
        ph,
    )
}
/// Grey hair drawn back into a low knot; the outline is one long curve.
pub fn inspector_hair(p: Vec3) -> f32 {
    let a = v(p.x.abs(), p.y, p.z);
    let mut s = ell(a, v(0., 3.1, -1.6), v(7.1, 8.05, 9.15));
    s = smin(s, ell(a, v(0., 3.9, 2.7), v(6.05, 5.35, 5.35)), 1.8);
    // swept waves either side of an off-centre parting
    s = smin(s, ell(p, v(3.5, 5.4, 1.0), v(3.2, 4.6, 5.2)), 1.4);
    s = smin(s, ell(p, v(-2.4, 5.7, 1.0), v(3.9, 4.8, 5.4)), 1.4);
    let y = inspector_hairline(a.x.atan2(a.z + 1.0).to_degrees());
    s = smax(s + 0.5 * ss(2.0, 0.0, a.y - y), (y - a.y) * 0.6, 0.5); // thins to nothing at the hairline
    s = scut(s, cap(p, v(0.7, 11.9, -3.0), v(0.75, 9.3, 6.4), 0.05, 0.05), 0.9); // parting
    let mut b = ell(a, KNOT, v(4.1, 3.9, 3.3)); // knot, low on the skull
    b = scut(
        b,
        tube(p, &catmull(&[(v(-3.4, 8.4, -12.4), 0.12), (v(-0.5, 6.8, -15.1), 0.18), (v(2.8, 4.0, -13.4), 0.12)], 5)),
        0.35,
    );
    smin(s, b, 0.8)
}
