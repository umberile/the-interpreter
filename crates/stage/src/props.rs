//! Plain polygon builders, the numbers of the materials, and the things people wear or write with.
use crate::geo::Geo;
use crate::sdf::v;
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::TAU;

// material slots
pub const SKIN_P: u32 = 0;
pub const SKIN_I: u32 = 1;
pub const HAND_P: u32 = 2;
pub const HAND_I: u32 = 3;
pub const COAT_P: u32 = 4;
pub const COAT_I: u32 = 5;
pub const KNIT: u32 = 6;
pub const BLOUSE: u32 = 7;
pub const HAIR: u32 = 8;
pub const WALL: u32 = 9;
pub const TABLE: u32 = 10;
pub const METAL: u32 = 11;
pub const PAPER: u32 = 12;
pub const BULB: u32 = 13;
pub const RED: u32 = 14;
pub const GLASS: u32 = 15;
pub const DARK: u32 = 16;
pub const CUT: u32 = 21;
pub const LIGHT: u32 = 18;
pub const WOOD: u32 = 19;
pub const NOTE: u32 = 20;
pub const FRAME: u32 = 16;
pub const REEL: u32 = 23;
pub const LINE: u32 = 22;
pub const SHADE: u32 = 24;
pub const INSIDE: u32 = 25;
pub const RIB: u32 = 26;
pub const INKED: u32 = 27;
pub const IRON: u32 = 28;
pub const LEATHER: u32 = 29;
pub const CRUST: u32 = 30;
pub const INSIDE_CUP: u32 = 31;
pub const ENAMEL: u32 = 32;
/// Printed paper round a tin: light enough to be read on the side that is turned away from the lamp.
pub const LABEL: u32 = 33;
pub const SOUP: u32 = 34;
/// The cardboard of the folder: plain, with a few long cuts.
pub const BOARD: u32 = 35;
pub const MATERIALS: usize = 36;

impl Geo {
    pub fn quad(&mut self, m: &Mat4, p: [Vec3; 4], uv: [[f32; 2]; 4], mat: u32, id: u32) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        self.add(&p, &[n; 4], &[0, 1, 2, 0, 2, 3], m, |i| (p[i].to_array(), uv[i], [1., 1., 9., 0.], mat | id << 16));
    }
    /// Box with its centre at c; marks run along the longer side of each face.
    pub fn boxm(&mut self, m: &Mat4, c: Vec3, h: Vec3, mat: u32, id: u32) {
        for ax in 0..3 {
            for s in [-1.0f32, 1.0] {
                let mut n = Vec3::ZERO;
                n[ax] = s;
                let (a, b) = ((ax + 1) % 3, (ax + 2) % 3);
                let mut u = Vec3::ZERO;
                u[a] = h[a];
                let mut w = Vec3::ZERO;
                w[b] = h[b] * s;
                let o = c + n * h[ax];
                let p = [o - u - w, o + u - w, o + u + w, o - u + w];
                let uv = p.map(|q| if h[a] < h[b] { [q[a], q[b]] } else { [q[b], q[a]] });
                self.quad(m, p, uv, mat, id);
            }
        }
    }
    /// Surface of revolution about y. Profile is (radius, y); sharp corners need doubled points.
    pub fn lathe(&mut self, m: &Mat4, prof: &[(f32, f32)], seg: usize, mat: u32, id: u32) {
        for w in prof.windows(2) {
            let (r0, y0, r1, y1) = (w[0].0, w[0].1, w[1].0, w[1].1);
            if (r0 - r1).abs() + (y0 - y1).abs() < 1e-4 {
                continue;
            }
            let l = ((r1 - r0).powi(2) + (y1 - y0).powi(2)).sqrt();
            let (nr, ny) = ((y1 - y0) / l, -(r1 - r0) / l);
            let mut p = vec![];
            let mut n = vec![];
            let mut uv = vec![];
            let mut ix = vec![];
            for i in 0..=seg {
                let a = i as f32 / seg as f32 * TAU;
                let (s, c) = a.sin_cos();
                for (r, y, k) in [(r0, y0, 0.0), (r1, y1, l)] {
                    p.push(v(s * r, y, c * r));
                    n.push(v(s * nr, ny, c * nr));
                    uv.push([k + y0 + r0, a * r0.max(r1)]);
                }
                if i < seg {
                    let b = (i * 2) as u32;
                    ix.extend_from_slice(&[b, b + 1, b + 2, b + 2, b + 1, b + 3]);
                }
            }
            self.add(&p, &n, &ix, m, |i| (p[i].to_array(), uv[i], [1., 1., 9., 0.], mat | id << 16));
        }
    }
    /// The same, but the cuts run down the slope instead of round it.
    pub fn lathe_v(&mut self, m: &Mat4, prof: &[(f32, f32)], seg: usize, mat: u32, id: u32) {
        let k = self.v.len();
        self.lathe(m, prof, seg, mat, id);
        for q in &mut self.v[k..] {
            q.st = [q.st[1], q.st[0]];
        }
    }
    pub fn pipe(&mut self, m: &Mat4, pts: &[(Vec3, f32)], seg: usize, mat: u32, id: u32) {
        let mut p = vec![];
        let mut n = vec![];
        let mut uv = vec![];
        let mut ix = vec![];
        let mut len = 0.0;
        let mut up = Vec3::Y;
        let k = pts.len();
        for i in 0..k {
            let t = (pts[(i + 1).min(k - 1)].0 - pts[i.saturating_sub(1)].0).normalize();
            if i > 0 {
                len += (pts[i].0 - pts[i - 1].0).length();
            }
            if t.dot(up).abs() > 0.95 {
                up = Vec3::X;
            }
            let a = t.cross(up).normalize();
            let b = a.cross(t);
            up = b;
            for j in 0..seg {
                let q = j as f32 / seg as f32 * TAU;
                let d = a * q.cos() + b * q.sin();
                p.push(pts[i].0 + d * pts[i].1);
                n.push(d);
                uv.push([q * pts[i].1, len]);
            }
            if i + 1 < k {
                for j in 0..seg {
                    let (a, b) = ((i * seg + j) as u32, (i * seg + (j + 1) % seg) as u32);
                    ix.extend_from_slice(&[a, b, a + seg as u32, b, b + seg as u32, a + seg as u32]);
                }
            }
        }
        self.add(&p, &n, &ix, m, |i| (p[i].to_array(), uv[i], [1., 1., 9., 0.], mat | id << 16));
    }
}
/// Pencil between two points, tip at `a`.
pub fn pencil(g: &mut Geo, m: &Mat4, a: Vec3, b: Vec3, id: u32) {
    let d = (b - a).normalize();
    let q = Mat4::from_translation(a) * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, d));
    let l = (b - a).length();
    g.lathe(&(*m * q), &[(0.04, 0.0), (0.16, 0.7)], 8, DARK, id);
    g.lathe(&(*m * q), &[(0.16, 0.7), (0.42, 2.3)], 8, LIGHT, id);
    g.lathe(&(*m * q), &[(0.42, 2.3), (0.42, l), (0.0, l)], 8, WOOD, id + 1);
}
/// Reading glasses, in head space, low on the nose.
pub fn spectacles(g: &mut Geo, m: &Mat4, id: u32) {
    let (y, z) = (-1.75, 9.35);
    for s in [-1.0f32, 1.0] {
        let pts: Vec<(Vec3, f32)> = (0..=36)
            .map(|i| {
                let a = i as f32 / 36.0 * TAU;
                let (sa, ca) = a.sin_cos();
                let f = |c: f32| c.signum() * c.abs().powf(0.72);
                let x = 2.9 + 1.95 * f(ca);
                let yy = y + if sa > 0.0 { 0.70 } else { 1.0 } * f(sa);
                (v(x * s, yy, z - 0.075 * x * x + 0.0), 0.10)
            })
            .collect();
        g.pipe(m, &pts, 6, FRAME, id);
        g.pipe(
            m,
            &[
                (v(5.0 * s, y + 0.55, z - 1.9), 0.13),
                (v(5.75 * s, y + 0.75, z - 2.6), 0.13),
                (v(6.5 * s, 0.35, 3.0), 0.11),
                (v(7.0 * s, 0.75, -1.2), 0.1),
                (v(7.05 * s, -0.4, -2.8), 0.1),
            ],
            6,
            FRAME,
            id,
        );
        g.pipe(
            m,
            &[
                (v(5.35 * s, y + 0.62, z - 2.1), 0.02),
                (v(5.95 * s, y + 0.80, z - 2.7), 0.09),
                (v(6.68 * s, 0.38, 3.0), 0.075),
                (v(7.12 * s, 0.75, -0.6), 0.02),
            ],
            6,
            LINE,
            id,
        ); // its lit upper edge
    }
    g.pipe(
        m,
        &[
            (v(-1.0, y + 0.35, z - 0.1), 0.13),
            (v(-0.5, y + 0.8, z + 0.55), 0.13),
            (v(0.5, y + 0.8, z + 0.55), 0.13),
            (v(1.0, y + 0.35, z - 0.1), 0.13),
        ],
        6,
        FRAME,
        id,
    );
}
