//! The room: plain polygon builders for table, lamp, recorder, papers, glass, clock and door.
use crate::chr::Geo;
use crate::sdf::{mix, v};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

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
pub const PHOTO: u32 = 17;
pub const LIGHT: u32 = 18;
pub const WOOD: u32 = 19;
pub const NOTE: u32 = 20;
pub const FRAME: u32 = 16;
pub const REEL: u32 = 23;
pub const LINE: u32 = 22;
pub const SHADE: u32 = 24;
pub const INSIDE: u32 = 25;
pub const RIB: u32 = 26;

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
fn at(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(v(x, y, z))
}

fn recorder() -> Mat4 {
    at(13.0, 0.0, -21.0) * Mat4::from_rotation_y(-0.30) * Mat4::from_scale(Vec3::splat(0.78))
}
/// Things that throw shadows.
pub fn casters(g: &mut Geo, reel: f32) {
    // --- recorder: portable, turned a little, deck sloped so the player always sees the reels and the light
    let r = recorder();
    let id = 40;
    let tilt = r * at(0., 7.2, 7.5) * Mat4::from_rotation_x(-PI / 2.0 + 0.62); // deck plane: x right, y away, z up out of it
    g.boxm(&r, v(0., 3.6, 0.), v(16.5, 3.6, 7.4), DARK, id + 1);
    g.boxm(&tilt, v(0., 8.4, -2.0), v(16.5, 8.6, 2.0), DARK, id);
    g.boxm(&tilt, v(0., 8.4, 0.1), v(15.7, 7.9, 0.12), METAL, id + 2);
    for (k, (x, y, rad)) in [(-7.6f32, 9.4f32, 4.6f32), (6.6, 9.4, 2.6)].iter().enumerate() {
        let m = tilt * at(*x, *y, 0.3) * Mat4::from_rotation_x(PI / 2.0) * Mat4::from_rotation_y(reel + k as f32 * 0.7);
        let i = id + 3 + k as u32 * 4;
        g.lathe(&m, &[(0.0, 0.5), (*rad, 0.5), (*rad, 1.3), (1.3, 1.3)], 48, DARK, i); // wound tape
        g.lathe(&m, &[(0.75, 1.65), (5.1, 1.65), (5.1, 1.45)], 72, REEL, i + 1);
        g.lathe(&m, &[(0.0, 2.6), (0.6, 2.6), (0.75, 1.65)], 16, DARK, i + 2);
    }
    let tp = |x: f32, y: f32| v(x, y, 1.0);
    g.pipe(
        &tilt,
        &[(tp(-12.0, 7.6), 0.1), (tp(-6.4, 1.9), 0.1), (tp(-3.0, 1.5), 0.1), (tp(4.0, 1.5), 0.1), (tp(9.4, 8.0), 0.1)],
        6,
        DARK,
        id + 11,
    );
    g.boxm(&tilt, v(0.8, 1.9, 0.9), v(4.2, 1.1, 0.9), LIGHT, id + 12);
    for k in 0..7 {
        g.boxm(&r, v(5.9 + 1.25 * k as f32, 3.7, 7.5), v(0.28, 2.2, 0.12), LIGHT, id + 13);
    } // grille
    for k in 0..3 {
        g.lathe(
            &(r * at(-6.6 + 3.6 * k as f32, 3.6, 7.4) * Mat4::from_rotation_x(PI / 2.0)),
            &[(0.0, 1.3), (1.05, 1.3), (1.25, 0.0)],
            24,
            LIGHT,
            id + 14 + (k as u32 & 1),
        );
    }
    // --- glass, papers handled as non-casters; folder and photograph
    let f = at(24.0, 0.0, 10.0) * Mat4::from_rotation_y(0.30);
    g.boxm(&f, v(0., 0.25, 0.), v(10.5, 0.12, 7.4), WOOD, 62);
    g.boxm(&f, v(0.3, 0.55, 0.2), v(9.9, 0.12, 6.9), PAPER, 63);
    let open = f * at(-10.5, 0.9, 0.) * Mat4::from_rotation_z(0.05);
    g.boxm(&open, v(10.6, 0.0, 0.0), v(10.6, 0.08, 7.5), WOOD, 64);
    // the sheet she has begun, lying on the closed folder; the lines run away from us because it faces her
    let s = open * at(11.4, 0.14, -0.9) * Mat4::from_rotation_y(-0.10);
    g.boxm(&s, v(0., 0.03, 0.), v(7.6, 0.03, 5.8), PAPER, 65);
    for l in 0..5 {
        let x = -6.2 + 1.5 * l as f32;
        let (mut z, end) = (4.6f32, if l == 4 { -0.4 } else { -4.4 + 0.9 * (l as f32 * 2.1).sin() });
        let mut w = l as f32 * 1.7;
        while z > end {
            w += 1.3;
            let word = 1.2 + 0.7 * w.sin();
            let n = 7;
            let pts: Vec<(Vec3, f32)> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    (
                        v(
                            x + if i % 2 == 0 { 0.17 } else { -0.17 } * (0.5 + 0.5 * (w + i as f32).sin().abs()),
                            0.07,
                            z - word * t,
                        ),
                        0.055,
                    )
                })
                .collect();
            g.pipe(&s, &pts, 4, DARK, 65);
            z -= word + 0.45;
        }
    }
    let ph = at(4.6, 0.12, 9.0) * Mat4::from_rotation_y(-0.22);
    let (w, h) = (7.0, 5.0);
    g.quad(
        &ph,
        [v(-w, 0.1, h), v(w, 0.1, h), v(w, 0.1, -h), v(-w, 0.1, -h)],
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
        PHOTO,
        66,
    );
}

/// Things that only receive light, or are lit from inside.
pub fn scenery(g: &mut Geo, lamp: Vec3, minutes: f32) {
    let id = Mat4::IDENTITY;
    g.quad(
        &id,
        [v(-160., 0., 60.), v(160., 0., 60.), v(160., 0., -34.), v(-160., 0., -34.)],
        [[60., -160.], [60., 160.], [-34., 160.], [-34., -160.]],
        TABLE,
        80,
    );
    g.boxm(&id, v(0., -1.6, -34.2), v(160., 1.5, 0.3), DARK, 81);
    let wz = -120.0;
    g.quad(
        &id,
        [v(-320., -140., wz), v(320., -140., wz), v(320., 190., wz), v(-320., 190., wz)],
        [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
        WALL,
        82,
    );
    // door behind the prisoner: only its edges are cut out of the black, and a hatch to look in by
    let d = at(-62.0, 0.0, wz + 1.0);
    let mut bar = |c: Vec3, h: Vec3, id: u32| g.boxm(&d, c, h, LINE, id);
    for x in [-43.0f32, 43.0] {
        bar(v(x, 0., 0.), v(0.65, 126., 0.3), 83);
    }
    for x in [-39.0f32, 39.0] {
        bar(v(x, 0., 0.), v(0.32, 123., 0.3), 84);
    }
    let (hx, hy) = (-17.0f32, 50.0f32);
    for s in [-1.0f32, 1.0] {
        bar(v(hx + s * 9.5, hy, 0.), v(0.45, 7.4, 0.3), 85);
        bar(v(hx, hy + s * 7.0, 0.), v(9.9, 0.45, 0.3), 86);
    }
    for k in -1..=1 {
        bar(v(hx + 4.7 * k as f32, hy, 0.), v(0.28, 6.6, 0.3), 85);
    }
    bar(v(-33.5, 6.5, 0.), v(0.5, 1.5, 0.3), 87);
    let kn = d * at(-33.5, 12.5, 2.0) * Mat4::from_rotation_x(PI / 2.0);
    g.lathe(&kn, &[(0.9, 2.4), (2.0, 2.0), (2.2, 1.0)], 20, LINE, 87);
    // clock: black face, cut marks
    let c = at(29.0, 46.5, wz + 1.0) * Mat4::from_rotation_x(PI / 2.0) * Mat4::from_scale(Vec3::splat(0.60));
    g.lathe(&c, &[(13.0, 3.4), (14.2, 3.2)], 64, CUT, 88);
    g.lathe(&c, &[(0.0, 1.6), (12.6, 1.6)], 64, DARK, 89);
    let hand = |g: &mut Geo, a: f32, l: f32, w: f32, id: u32| {
        let m = c * Mat4::from_rotation_y(-a + PI);
        g.boxm(&m, v(0., 2.4, l * 0.40), v(w, 0.2, l * 0.60), CUT, id);
    };
    for k in 0..12 {
        let m = c * Mat4::from_rotation_y(k as f32 / 12.0 * TAU);
        let big = k % 3 == 0;
        g.boxm(
            &m,
            v(0., 1.9, if big { 10.0 } else { 10.6 }),
            v(if big { 0.55 } else { 0.3 }, 0.2, if big { 1.5 } else { 0.9 }),
            CUT,
            90,
        );
    }
    hand(g, minutes / 60.0 * TAU, 9.4, 0.36, 91);
    hand(g, minutes / 720.0 * TAU, 6.2, 0.62, 92);
    // lamp: stem over the top, shade, bulb
    let sh = Mat4::from_translation(lamp) * Mat4::from_rotation_z(0.05) * Mat4::from_rotation_x(-0.10);
    g.pipe(&id, &[(lamp + v(0.1, 8.0, 0.0), 0.34), (lamp + v(0.5, 40.0, 0.0), 0.32)], 10, LINE, 93);
    g.lathe_v(&sh, &[(0.9, 9.2), (1.7, 8.8), (2.1, 6.2), (3.0, 5.4), (9.0, 1.0), (9.3, 0.3)], 56, SHADE, 94);
    g.lathe(&sh, &[(9.0, 0.35), (2.9, 5.2), (0.0, 5.4)], 56, INSIDE, 95);
    g.lathe(&sh, &[(9.3, 0.3), (9.0, 0.35)], 56, LIGHT, 95);
    let bulb: Vec<(f32, f32)> = (0..=12)
        .map(|i| {
            let a = i as f32 / 12.0 * PI;
            (a.sin() * 2.3, 1.3 - a.cos() * 2.3)
        })
        .collect();
    g.lathe(&sh, &bulb, 32, BULB, 96);
    // its light on the wall: long wedges, wide at the lamp, gone before they reach a head
    let c = v(lamp.x * 1.7, lamp.y * 1.05, wz + 0.6);
    for (k, (deg, r0, r1, w)) in [
        (-46.0f32, 22.0f32, 37.0f32, 0.5f32),
        (-38.5, 23.0, 46.0, 0.9),
        (-31.0, 21.0, 42.0, 0.5),
        (-24.5, 24.0, 72.0, 1.05),
        (-17.0, 21.5, 49.0, 0.6),
        (-10.0, 23.0, 74.0, 1.1),
        (-3.5, 21.0, 45.0, 0.55),
        (3.5, 24.0, 76.0, 1.1),
        (11.0, 21.5, 50.0, 0.65),
        (18.5, 23.0, 70.0, 1.0),
        (26.0, 21.0, 44.0, 0.55),
        (33.5, 24.0, 64.0, 1.0),
        (41.0, 21.5, 42.0, 0.55),
        (49.0, 23.0, 54.0, 0.85),
        (57.0, 21.5, 33.0, 0.45),
    ]
    .into_iter()
    .enumerate()
    {
        let a = deg.to_radians();
        let d = v(a.sin(), -a.cos(), 0.0);
        let n = v(d.y, -d.x, 0.0);
        let bend = 0.35 * (k as f32 * 2.3).sin();
        let mut last: Option<(Vec3, Vec3)> = None;
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let p = c + d * mix(r0, r1, t) + n * bend * (t * PI).sin();
            let h = w * (t / 0.08).min(1.0).sqrt() * (1.0 - t).powf(0.85);
            let e = (p - n * h, p + n * h);
            if let Some(q) = last {
                g.quad(&id, [q.0, q.1, e.1, e.0], [[0.; 2]; 4], CUT, 83);
            }
            last = Some(e);
        }
    }
    // recorder light
    let r = recorder() * at(-12.4, 3.9, 7.4) * Mat4::from_rotation_x(PI / 2.0);
    g.lathe(&r, &[(1.75, 0.3), (1.75, 0.0)], 24, DARK, 97);
    g.lathe(&r, &[(0.0, 1.7), (0.75, 1.5), (1.3, 1.0), (1.35, 0.2)], 24, RED, 98);
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU + 0.2;
        let q = r * Mat4::from_rotation_y(a);
        let l = if k % 2 == 0 { 1.0 } else { 0.6 };
        g.boxm(&q, v(0., 0.15, 2.5 + l), v(0.11, 0.05, l), RED, 98);
    }
    // glass of water
    let w = at(-9.5, 0.0, 17.0) * Mat4::from_scale(Vec3::splat(0.84));
    g.lathe(&w, &[(2.7, 0.3), (3.3, 10.5)], 48, GLASS, 100);
    g.lathe(&w, &[(0.0, 0.35), (2.6, 0.35)], 32, GLASS, 101);
    g.lathe(&w, &[(0.0, 6.4), (3.0, 6.4)], 40, GLASS, 102);
    // the interpreter's notebook, a corner of it
    let n = at(44.0, 0.3, 52.0) * Mat4::from_rotation_y(0.30);
    g.boxm(&n, v(0., 0.3, 0.), v(17., 0.3, 11.5), DARK, 104);
    for (s, k) in [(-1.0f32, 0u32), (1.0, 1)] {
        let (x0, x1) = (0.2 * s, 16.4 * s);
        let y = |t: f32| 0.75 + 0.9 * (t * PI).sin().max(0.0).powf(0.7);
        let seg = 12;
        for i in 0..seg {
            let (a, b) = (i as f32 / seg as f32, (i + 1) as f32 / seg as f32);
            let (xa, xb) = (x0 + (x1 - x0) * a, x0 + (x1 - x0) * b);
            g.quad(
                &n,
                [v(xa, y(a), 11.0), v(xb, y(b), 11.0), v(xb, y(b), -11.0), v(xa, y(a), -11.0)],
                [[11.0, xa], [11.0, xb], [-11.0, xb], [-11.0, xa]],
                NOTE,
                105 + k,
            );
        }
    }
}
/// Table and lit wall alone, for the expression sheet.
pub fn backdrop(g: &mut Geo) {
    let id = Mat4::IDENTITY;
    let wz = -120.0;
    g.quad(
        &id,
        [v(-160., 0., 60.), v(160., 0., 60.), v(160., 0., -34.), v(-160., 0., -34.)],
        [[60., -160.], [60., 160.], [-34., 160.], [-34., -160.]],
        TABLE,
        80,
    );
    g.boxm(&id, v(0., -1.6, -34.2), v(160., 1.5, 0.3), DARK, 81);
    g.quad(
        &id,
        [v(-320., -140., wz), v(320., -140., wz), v(320., 190., wz), v(-320., 190., wz)],
        [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
        WALL,
        82,
    );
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
