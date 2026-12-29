//! Hands: one sculpt per character in a flat rest pose, sixteen bones, posed by angles.
//! Rest pose is a RIGHT hand, wrist at the origin, fingers along +z, palm down (-y), thumb on +x.
//! The left hand is the mirror image.
use crate::light::Graph;
use crate::rib::{self, Ribs};
use crate::sdf::*;
use glam::{Mat4, Quat, Vec3};

#[derive(Clone)]
pub struct HandSpec {
    pub mcp: [Vec3; 4],
    pub len: [[f32; 3]; 4],
    pub rad: [[f32; 4]; 4],
    pub fan: [f32; 4],
    pub thumb: [Vec3; 4],
    pub trad: [f32; 4],
    pub bone: f32,
    pub thick: f32,
}

pub fn worker() -> HandSpec {
    HandSpec {
        // broad palm, thick fingers with blunt ends
        mcp: [v(2.95, 0.20, 9.3), v(0.90, 0.5, 9.8), v(-1.30, 0.30, 9.3), v(-3.25, -0.15, 8.3)],
        len: [[4.4, 2.5, 2.2], [5.0, 2.9, 2.35], [4.5, 2.7, 2.3], [3.4, 1.9, 2.0]],
        rad: [[1.14, 1.08, 1.00, 0.84], [1.18, 1.12, 1.03, 0.86], [1.12, 1.05, 0.97, 0.80], [0.98, 0.90, 0.82, 0.68]],
        fan: [0.12, 0.02, -0.09, -0.22],
        thumb: [v(2.2, -0.9, 1.7), v(5.2, -1.5, 5.2), v(6.6, -1.8, 8.1), v(7.4, -1.9, 10.6)],
        trad: [1.75, 1.36, 1.26, 1.02],
        bone: 0.24,
        thick: 1.0,
    }
}
pub fn careful() -> HandSpec {
    HandSpec {
        // long and thin, the joints showing
        mcp: [v(2.25, 0.2, 8.7), v(0.72, 0.4, 9.1), v(-0.90, 0.26, 8.6), v(-2.35, -0.1, 7.7)],
        len: [[4.4, 2.6, 2.1], [4.9, 3.0, 2.25], [4.5, 2.8, 2.2], [3.3, 1.9, 1.85]],
        rad: [[0.86, 0.78, 0.68, 0.52], [0.88, 0.80, 0.70, 0.54], [0.83, 0.75, 0.66, 0.51], [0.74, 0.66, 0.57, 0.44]],
        fan: [0.10, 0.02, -0.07, -0.18],
        thumb: [v(1.8, -0.7, 1.7), v(4.2, -1.2, 4.8), v(5.4, -1.5, 7.6), v(6.0, -1.6, 9.8)],
        trad: [1.28, 0.98, 0.88, 0.66],
        bone: 0.26,
        thick: 0.80,
    }
}

/// Angles in radians. finger: [mcp flex, pip flex, dip flex, spread]; thumb: [swing across palm, roll under, mcp flex, ip flex].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandPose {
    pub f: [[f32; 4]; 4],
    pub t: [f32; 4],
}
pub const FLAT: HandPose = HandPose {
    f: [[0.12, 0.18, 0.1, -0.02], [0.1, 0.2, 0.12, 0.0], [0.14, 0.24, 0.12, 0.02], [0.2, 0.28, 0.14, 0.02]],
    t: [0.1, 0.1, 0.15, 0.2],
};
pub const RELAX: HandPose = HandPose {
    f: [[0.35, 0.45, 0.25, 0.0], [0.45, 0.6, 0.3, 0.0], [0.55, 0.7, 0.35, 0.02], [0.6, 0.75, 0.35, 0.04]],
    t: [0.35, 0.3, 0.3, 0.35],
};
pub const FIST: HandPose = HandPose {
    f: [[1.15, 1.6, 0.85, 0.09], [1.22, 1.65, 0.85, 0.02], [1.28, 1.65, 0.85, -0.05], [1.3, 1.6, 0.85, -0.12]],
    t: [0.04, -0.235, 0.62, 0.135],
};
pub const DRAPE: HandPose = HandPose {
    f: [[0.7, 1.1, 0.6, 0.10], [0.8, 1.1, 0.6, 0.03], [0.85, 1.1, 0.6, -0.03], [0.9, 1.1, 0.6, -0.12]],
    t: [0.0, 0.35, 0.2, 0.3],
};
pub const GRIPPING: HandPose = HandPose {
    f: [[0.95, 1.15, 0.75, 0.06], [1.0, 1.2, 0.8, 0.02], [1.05, 1.2, 0.8, -0.02], [1.1, 1.2, 0.8, -0.08]],
    t: [-0.05, 0.15, 0.25, 0.4],
};
pub const REST: HandPose = HandPose {
    f: [[-0.05, 0.5, 0.25, 0.06], [-0.05, 0.6, 0.3, 0.01], [0.0, 0.6, 0.3, -0.03], [0.05, 0.55, 0.28, -0.1]],
    t: [0.05, 0.1, 0.1, 0.25],
};
pub const GRIP: HandPose = HandPose {
    f: [[0.75, 0.95, 0.5, 0.02], [0.85, 1.0, 0.55, 0.0], [0.95, 1.0, 0.55, -0.02], [1.05, 0.95, 0.5, -0.04]],
    t: [0.45, 0.55, 0.35, 0.45],
};
pub const PENCIL: HandPose = HandPose {
    f: [[0.65, 0.85, 0.30, 0.03], [0.85, 1.15, 0.55, 0.02], [1.0, 1.4, 0.7, -0.02], [1.05, 1.45, 0.7, -0.05]],
    t: [0.45, 0.55, 0.25, 0.5],
};
/// Fingers bent as far as they go round something thick, thumb set against them: what stops them is the thing.
pub const AROUND: HandPose = HandPose {
    f: [[0.95, 1.25, 0.7, 0.02], [1.0, 1.3, 0.75, 0.0], [1.05, 1.3, 0.75, -0.02], [1.1, 1.3, 0.75, -0.06]],
    t: [-0.15, 0.75, 0.2, 0.55],
};
pub const OPEN: HandPose = HandPose {
    f: [[0.02, 0.12, 0.05, 0.12], [0.0, 0.1, 0.05, 0.03], [0.05, 0.12, 0.06, -0.08], [0.1, 0.16, 0.08, -0.2]],
    t: [-0.25, 0.0, -0.05, 0.05],
};
pub const CLAW: HandPose = HandPose {
    f: [[0.25, 1.0, 0.6, 0.1], [0.3, 1.1, 0.65, 0.02], [0.35, 1.1, 0.65, -0.05], [0.4, 1.0, 0.6, -0.14]],
    t: [0.1, 0.2, 0.3, 0.6],
};

pub fn joints(s: &HandSpec) -> [[Vec3; 4]; 4] {
    let mut o = [[Vec3::ZERO; 4]; 4];
    for i in 0..4 {
        let d = v(s.fan[i].sin(), 0.0, s.fan[i].cos());
        let mut p = s.mcp[i];
        o[i][0] = p;
        for j in 0..3 {
            p += d * s.len[i][j];
            if j == 0 {
                p.y -= 0.1;
            }
            o[i][j + 1] = p;
        }
    }
    o
}

pub fn sculpt(s: &HandSpec, p: Vec3) -> f32 {
    let j = joints(s);
    let th = s.thick;
    // wrist and carpus: a flat oval, then the slab of the hand
    let mut d = capf(p, v(-0.2, 0.0, -7.0), v(0.0, 0.0, 1.2), 2.75 * th.sqrt() * 1.02, 2.65 * th.sqrt(), Vec3::Y, 0.72);
    for i in 0..4 {
        let a = v(s.mcp[i].x * 0.42, 0.0, 1.0);
        let b = s.mcp[i] - v(0., 0.25, 0.4);
        d = smin(d, capf(p, a, b, 1.35 * th, 1.20 * th, Vec3::Y, 1.0), 1.5);
    }
    d = smin(
        d,
        ellq(p, v(s.mcp[0].x * 0.85, -1.0, 4.0), v(1.7, 1.3, 3.2) * (0.35 + 0.65 * th), Quat::from_rotation_y(0.35)),
        1.2,
    ); // ball of the thumb
    d = smin(d, ell(p, v(s.mcp[3].x * 0.82, -0.75, 3.8), v(1.35, 1.25, 3.4) * (0.35 + 0.65 * th)), 1.2); // heel
    for i in 0..4 {
        // tendons only near the knuckles, then the knuckles themselves
        d = smin(
            d,
            cap(p, v(s.mcp[i].x * 0.55, 0.70 * th, 4.5), s.mcp[i] + v(0., 0.66 * th, -0.4), 0.10, 0.30 * th + 0.05),
            0.9,
        );
        d = smin(d, sph(p, s.mcp[i] + v(0., 0.16 + s.bone * 0.5, 0.0), s.rad[i][0] * 0.98), 0.7);
    }
    for i in 0..4 {
        let mut f = 1e9f32;
        for k in 0..3 {
            let (a, b) = (j[i][k], j[i][k + 1]);
            let (ra, rb) = (s.rad[i][k], s.rad[i][k + 1]);
            let b2 = if k == 2 { b.lerp(a, rb / s.len[i][2]) } else { b };
            f = smin(f, cap(p, a, b2, ra, rb), 0.35);
            if k > 0 {
                f = smin(f, ell(p, a + v(0., s.bone * 0.35, -0.05), v(ra * 0.90, ra * 0.80, ra * 0.9)), 0.8);
            } // the joint shows on the back only
            if k == 2 {
                f = smin(
                    f,
                    ell(p, a.lerp(b, 0.62) - v(0., ra * 0.28, 0.), v(rb * 1.02, rb * 0.85, s.len[i][2] * 0.45)),
                    0.5,
                );
            } // pad
        }
        // nail: a flat with a lip
        let tip = j[i][3];
        let nr = s.rad[i][3];
        let dir = (j[i][3] - j[i][2]).normalize();
        f = scut(
            f,
            ellq(
                p,
                tip - dir * (nr * 1.30) + v(0., nr * 1.42, 0.),
                v(nr * 0.80, nr * 0.42, nr * 1.15),
                Quat::from_rotation_arc(Vec3::Z, dir),
            ),
            0.12,
        );
        d = smin(d, f, 0.38);
    }
    let t = s.thumb;
    let mut f = cap(p, t[0], t[1], s.trad[0], s.trad[1]);
    f = smin(f, cap(p, t[1], t[2], s.trad[1] * 0.98, s.trad[2]), 0.3);
    f = smin(f, cap(p, t[2], t[3].lerp(t[2], 0.3), s.trad[2], s.trad[3]), 0.3);
    let dir = (t[3] - t[2]).normalize();
    let up = Quat::from_axis_angle(dir, -0.75) * Vec3::Y;
    f = scut(
        f,
        ellq(
            p,
            t[3] - dir * 1.0 + up * s.trad[3] * 1.36,
            v(s.trad[3] * 0.85, s.trad[3] * 0.4, 1.1),
            Quat::from_rotation_arc(Vec3::Z, dir) * Quat::from_rotation_z(-0.75),
        ),
        0.12,
    );
    smin(d, f, 1.0)
}

/// Creases, nails and scars, cut on the rest pose and carried by the bones.
pub fn marks(s: &HandSpec, r: &mut Ribs, scars: bool) {
    let sp = s.clone();
    let f = move |p: Vec3| sculpt(&sp, p);
    let j = joints(s);
    for i in 0..4 {
        for k in 1..3 {
            let ra = s.rad[i][k];
            let d = (j[i][k + 1] - j[i][k]).normalize();
            let side = v(d.z, 0., -d.x);
            // One short crease over the joint, and beside it a shorter one: both bow the same way, or a bent knuckle
            // would look like a diamond.
            for e in 0..(if k == 1 { 2 } else { 1 }) {
                let (o, w, x) = [(-0.10, 0.46, 0.10), (0.26, 0.26, -0.16)][e];
                let c = j[i][k] + d * o * ra + side * x * ra + v(0., ra * 1.6, 0.);
                let (w, b) = (side * w * ra, d * -0.16 * ra);
                r.mark(&f, &[c - w - b, c + b * 0.6, c + w - b], 0.045 * ra.max(0.8), rib::INK, 0.5);
            }
        }
        if i < 2 {
            let (tip, nr) = (j[i][3], s.rad[i][3]);
            let d = (j[i][3] - j[i][2]).normalize();
            let sd = v(d.z, 0., -d.x);
            let c = tip - d * nr * 0.1 + v(0., nr * 1.5, 0.);
            let (w, l) = (sd * nr * 0.68, d * nr * 1.75);
            r.mark(&f, &[c - w, c - w * 0.95 - l * 0.7, c - l, c + w * 0.95 - l * 0.7, c + w], 0.055, rib::INK, 0.5);
        }
    }
    let t = s.thumb;
    let d = (t[3] - t[2]).normalize();
    let up = Quat::from_axis_angle(d, -0.75) * Vec3::Y;
    let sd = up.cross(d);
    let nr = s.trad[3];
    let c = t[3] - d * nr * 0.1 + up * nr * 1.5;
    let (w, l) = (sd * nr * 0.66, d * nr * 1.7);
    r.mark(&f, &[c - w, c - w * 0.95 - l * 0.7, c - l, c + w * 0.95 - l * 0.7, c + w], 0.055, rib::INK, 0.5);
    for o in [-0.2f32, 0.25] {
        let c = t[2] + d * o + up * 2.0;
        r.mark(&f, &[c - sd * 0.6, c + d * o * 0.5, c + sd * 0.6], 0.055, rib::INK, 0.5);
    }
    if scars {
        // net twine and knives
        for (a, b) in [
            (v(2.6, 3.0, 4.2), v(-0.8, 3.0, 6.9)),
            (v(-2.9, 3.0, 5.0), v(-1.2, 3.0, 3.4)),
            (v(0.5, 3.0, 11.2), v(1.5, 3.0, 12.6)),
        ] {
            r.mark(&f, &[a, a.lerp(b, 0.5) + v(0.12, 0., 0.1), b], 0.085, rib::INK, 0.4);
            let d = (b - a).normalize();
            let n = v(d.z, 0., -d.x);
            let k = ((b - a).length() / 0.75) as i32;
            for i in 1..k {
                let c = a.lerp(b, i as f32 / k as f32);
                r.mark(&f, &[c - n * 0.28, c, c + n * 0.24], 0.045, rib::INK, 0.4);
            }
        }
    }
}

/// Bone matrices: 0 palm, 1..=12 fingers (i*3+k+1), 13..=15 thumb.
pub fn bones(s: &HandSpec, h: &HandPose) -> [Mat4; 16] {
    let j = joints(s);
    let mut m = [Mat4::IDENTITY; 16];
    let about = |c: Vec3, q: Quat| Mat4::from_translation(c) * Mat4::from_quat(q) * Mat4::from_translation(-c);
    for i in 0..4 {
        let d = (j[i][1] - j[i][0]).normalize();
        let ax = Vec3::Y.cross(d).normalize();
        let mut acc = about(
            j[i][0],
            Quat::from_axis_angle(Vec3::Y, h.f[i][3] * -1.0 * 0.0 + -h.f[i][3]) * Quat::from_axis_angle(ax, h.f[i][0]),
        );
        m[i * 3 + 1] = acc;
        for k in 1..3 {
            acc = acc * about(j[i][k], Quat::from_axis_angle(ax, h.f[i][k]));
            m[i * 3 + k + 1] = acc;
        }
    }
    let t = s.thumb;
    let d = (t[1] - t[0]).normalize();
    let mut acc = about(
        t[0],
        Quat::from_axis_angle(Vec3::Y, -h.t[0])
            * Quat::from_axis_angle(d, h.t[1] * -1.2)
            * Quat::from_axis_angle(Vec3::Z, -h.t[1] * 0.75),
    );
    m[13] = acc;
    let ax = Quat::from_axis_angle(d, -0.75) * Vec3::Y;
    let ax = ax.cross(d).normalize();
    acc = acc * about(t[1], Quat::from_axis_angle(ax, h.t[2]));
    m[14] = acc;
    acc = acc * about(t[2], Quat::from_axis_angle(ax, h.t[3]));
    m[15] = acc;
    m
}

pub fn grip_points(s: &HandSpec, b: &[Mat4; 16]) -> (Vec3, Vec3, Vec3) {
    let j = joints(s);
    (
        b[3].transform_point3(j[0][3] + v(0., -s.rad[0][3] * 0.8, -0.5)),
        b[15].transform_point3(s.thumb[3] + v(-s.trad[3] * 0.8, 0., -0.5)),
        b[1].transform_point3(j[0][0] + v(0.9, 0.8, 0.0)) * 0.55
            + b[13].transform_point3(s.thumb[1] + v(0., 1.2, 0.)) * 0.45,
    )
}
pub struct HandMesh {
    pub raw: Raw,
    pub w: Vec<[(u8, f32); 4]>,
    pub part: Vec<u8>,
    pub ink: Vec<[f32; 2]>,
    pub ao: Vec<f32>,
    pub marks: Ribs,
}
crate::keep::kept!(HandMesh { raw, w, part, ink, ao, marks });
pub fn build(s: &HandSpec, h: f32) -> HandMesh {
    let sp = s.clone();
    let f = move |p: Vec3| sculpt(&sp, p);
    let mut raw = mesh(v(-7., -4.5, -8.), v(10., 4., 21.), h, &f);
    let j = joints(s);
    let t = s.thumb;
    // nails: signed distance to an ellipse on the back of the fingertip
    let nail = |p: Vec3, i: usize| -> f32 {
        let (tip, b, nr) = if i < 4 { (j[i][3], j[i][2], s.rad[i][3]) } else { (t[3], t[2], s.trad[3]) };
        let d = (tip - b).normalize();
        let q = p - (tip - d * nr * 1.15);
        let az = q.dot(d) / (nr * 1.15);
        let ax = q.dot(d.cross(Vec3::Y).normalize()) / (nr * 0.78);
        ((ax * ax + az * az).sqrt() - 1.0) * nr * 0.8
    };
    let mut w = vec![];
    let mut part = vec![];
    let mut ink = vec![];
    let mut aov = vec![];
    for (p, n) in raw.pos.iter().zip(&raw.nrm) {
        // nearest chain
        let mut best = (0usize, 1e9f32);
        for i in 0..4 {
            let mut d = 1e9f32;
            for k in 0..3 {
                d = d.min(seg_d(*p, j[i][k], j[i][k + 1]) - s.rad[i][k]);
            }
            if d < best.1 {
                best = (i, d);
            }
        }
        let td = seg_d(*p, t[1], t[2]).min(seg_d(*p, t[2], t[3])).min(seg_d(*p, t[0], t[1]) + 0.15) - s.trad[1];
        let ws;
        let mut sd = 9.0f32;
        let mut pt = 0u8;
        if td < best.1 && (p.x > s.mcp[0].x * 0.6) {
            let d0 = (t[1] - t[0]).normalize();
            let a = (*p - t[0]).dot(d0);
            let base = ss(-0.6, 3.2, a) * ss(1.6, 0.1, td);
            let d1 = (t[2] - t[1]).normalize();
            let a1 = ss(-0.7, 0.8, (*p - t[1]).dot(d1));
            let d2 = (t[3] - t[2]).normalize();
            let a2 = ss(-0.6, 0.6, (*p - t[2]).dot(d2));
            ws = [(0, 1.0 - base), (13, base * (1.0 - a1)), (14, base * a1 * (1.0 - a2)), (15, base * a1 * a2)];
            if (*p - t[1]).dot(d1) > 0.2 {
                pt = 5;
            }
            sd = (*p - t[2]).dot(d2);
            let up = Quat::from_axis_angle(d2, -0.75) * Vec3::Y;
            let k = n.dot(up);
            if k < 0.5 {
                sd = 9.0;
            } else if sd > 1.0 {
                sd = nail(*p, 4);
            }
        } else {
            let i = best.0;
            let d = (j[i][1] - j[i][0]).normalize();
            let r = s.rad[i][0];
            let a0 = (*p - j[i][0]).dot(d);
            let dorsal = p.y - j[i][0].y;
            let b0 = ss(-0.9 * r - 0.5, 0.75 * r, a0 + 0.25 * dorsal);
            let a1 = (*p - j[i][1]).dot(d);
            let b1 = ss(-0.62 * r, 0.62 * r, a1);
            let a2 = (*p - j[i][2]).dot(d);
            let b2 = ss(-0.55 * r, 0.55 * r, a2);
            ws = [
                (0, 1.0 - b0),
                ((i * 3 + 1) as u8, b0 * (1.0 - b1)),
                ((i * 3 + 2) as u8, b0 * b1 * (1.0 - b2)),
                ((i * 3 + 3) as u8, b0 * b1 * b2),
            ];
            if a0 > 0.9 * r {
                pt = i as u8 + 1;
            }
            if a0 > 1.5 {
                sd = if a1.abs() < a2.abs() { a1 } else { a2 };
                if a2 > 0.8 {
                    sd = nail(*p, i);
                    if n.y < 0.2 {
                        sd = 9.0;
                    }
                } else if n.y < 0.5 {
                    sd = 9.0;
                }
            }
        }
        w.push(ws);
        part.push(pt);
        ink.push([sd, 0.075 * ss(0.45, 0.95, n.y.abs())]);
        aov.push(ao(&f, *p, *n, 0.9));
    }
    let _ = nail;
    ink.iter_mut().for_each(|k| *k = [9.0, 0.0]);
    let mut mk = Ribs::default();
    marks(s, &mut mk, s.thick > 0.9);
    mk.tie(&raw);
    let g = Graph::new(&raw);
    g.smooth(&mut raw.nrm, 5);
    for n in &mut raw.nrm {
        *n = n.normalize_or(Vec3::Y);
    } // broad planes, not every bump
    HandMesh { raw, w, part, ink, ao: aov, marks: mk }
}
impl HandMesh {
    pub fn skin(&self, m: &[Mat4; 16]) -> (Vec<Vec3>, Vec<Vec3>) {
        let mut ps = Vec::with_capacity(self.w.len());
        let mut ns = Vec::with_capacity(self.w.len());
        for i in 0..self.w.len() {
            let (p, n) = (self.raw.pos[i], self.raw.nrm[i]);
            let (mut a, mut b) = (Vec3::ZERO, Vec3::ZERO);
            for (k, w) in self.w[i] {
                if w > 0.0 {
                    a += m[k as usize].transform_point3(p) * w;
                    b += m[k as usize].transform_vector3(n) * w;
                }
            }
            ps.push(a);
            ns.push(b.normalize_or(Vec3::Y));
        }
        (ps, ns)
    }
    pub fn skin_marks(&self, m: &[Mat4; 16]) -> (Vec<Vec3>, Vec<Vec3>) {
        self.marks
            .raw
            .pos
            .iter()
            .zip(&self.marks.raw.nrm)
            .zip(&self.marks.bind)
            .map(|((p, n), b)| {
                let (mut a, mut c) = (Vec3::ZERO, Vec3::ZERO);
                for (k, w) in self.w[*b as usize] {
                    if w > 0.0 {
                        a += m[k as usize].transform_point3(*p) * w;
                        c += m[k as usize].transform_vector3(*n) * w;
                    }
                }
                (a, c.normalize_or(Vec3::Y))
            })
            .unzip()
    }
}

/// Close the fingers until they touch: each joint turns from open towards the angle in `want`
/// and stops where the finger meets the obstacle. Used to author grips, once per pose.
pub fn close_on(s: &HandSpec, want: &HandPose, arch: f32, frame: &Mat4, solid: &dyn Fn(Vec3) -> f32) -> HandPose {
    let j = joints(s);
    let mut p = *want;
    let hit = |p: &HandPose, i: usize, from: usize| -> bool {
        let b = bones(s, p);
        for k in from..3 {
            for q in 0..5 {
                let t = q as f32 / 4.0;
                let c = frame.transform_point3(
                    b[i * 3 + k + 1].transform_point3(j[i][k].lerp(j[i][k + 1], t * if k == 2 { 0.75 } else { 1.0 })),
                );
                if solid(c) < mix(s.rad[i][k], s.rad[i][k + 1], t) * 0.93 {
                    return true;
                }
            }
        }
        false
    };
    for i in 0..4 {
        for k in 0..3 {
            p.f[i][k] = [-0.35, 0.1 + arch * (1.0 - 0.12 * i as f32), 0.05 + arch * 0.7][k];
        }
        for k in 0..3 {
            while p.f[i][k] < want.f[i][k] {
                p.f[i][k] += 0.03;
                if hit(&p, i, if arch > 0.2 { 0 } else { k }) {
                    p.f[i][k] -= 0.03;
                    break;
                }
            }
        }
    }
    p
}
/// Bring thumb and forefinger together on something `gap` thick, staying close to `want`.
pub fn pinch(s: &HandSpec, want: &HandPose, gap: f32) -> HandPose {
    let cost = |p: &HandPose| {
        let (a, b, _) = grip_points(s, &bones(s, p));
        let mut c = ((a - b).length() - gap).powi(2) * 6.0;
        for k in 0..4 {
            c += (p.t[k] - want.t[k]).powi(2) * 0.35;
            if k < 3 {
                c += (p.f[0][k] - want.f[0][k]).powi(2) * 0.5;
            }
        }
        c
    };
    let mut p = *want;
    let mut best = cost(&p);
    let mut step = 0.2;
    let mut n = 0.0;
    while step > 0.004 {
        let mut any = false;
        for q in 0..7 {
            for d in [-step, step] {
                let mut t = p;
                if q < 4 {
                    t.t[q] += d;
                } else {
                    t.f[0][q - 4] += d;
                }
                let c = cost(&t);
                n += 1.0;
                if c < best {
                    best = c;
                    p = t;
                    any = true;
                }
            }
        }
        if !any {
            step *= 0.5;
        }
    }
    let _ = n;
    p
}
