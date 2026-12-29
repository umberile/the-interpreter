//! Who they are: clothes, proportions, and the poses of the main picture and the sheet.
use crate::chr::*;
use crate::hand::*;
use crate::head::{self, IF, PF};
use crate::rib::{self, Ribs};
use crate::sdf::*;
use crate::{Hold, Room, Thing, View};
use glam::{Mat4, Vec3};

/// Cut the front opening and the neck out of a jacket, but only down to just under what is worn beneath.
fn open_front(p: Vec3, coat: f32, body: f32, hw: f32, neck: f32) -> f32 {
    let cut = if p.z > 0.0 { neck.min(p.x.abs() - hw) } else { neck };
    smin(smax(coat, -cut, 0.25), body + 1.7, 0.05)
}
// ---------------------------------------------------------------- prisoner's old jacket
fn p_body(p: Vec3) -> f32 {
    let a = v(p.x.abs(), p.y, p.z);
    let mut d = ell(a, v(0., 1., 0.5), v(16.8, 23., 12.0));
    d = smin(d, ell(a, v(0., 13., -3.5), v(15.5, 9.5, 9.5)), 4.0); // rounded upper back
    d = smin(d, cap(a, v(0., 17.0, -2.5), v(15.0, 16.2, -0.5), 6.0, 5.6), 4.0); // yoke
    d = smin(d, sph(a, v(17.2, 13.6, 0.0), 6.6), 3.0);
    d = smin(d, cap(a, v(3., 21.5, -4.0), v(13., 18.5, -1.5), 4.0, 3.2), 3.0); // trapezius, gone round
    d
}
fn p_v(p: Vec3) -> f32 {
    // half width of the front opening at this height (cm), negative below the button
    (p.y - 4.0) * 0.36 + 0.3 * (p.y * 0.6).sin() * ss(4., 9., p.y)
}
fn p_jacket(p: Vec3) -> f32 {
    let a = v(p.x.abs(), p.y, p.z);
    let mut d = p_body(p);
    // It fitted him once. Nothing fills it now: from the shoulder's edge the cloth hangs in long folds, and over the
    // chest it sags between the lapel and the armhole.
    let s = if p.x > 0.0 { 1.0 } else { -1.0 };
    for (x0, y0, z0, x1, z1, x2, r) in [
        (14.6f32, 15.5f32, 6.0f32, 13.2f32, 9.0f32, 12.2f32, 0.75f32),
        (11.8, 14.0, 8.6, 10.4, 11.6, 9.4, 0.65),
        (8.6, 9.5, 11.6, 7.4, 13.2, 6.6, 0.5),
    ] {
        let o = 0.35 * s;
        let ln = catmull(
            &[
                (v(x0, y0 + o, z0), 0.1),
                (v(x1 + o, y0 - 8.0, z1), r),
                (v(x2, y0 - 19.0, z1 + 0.6), r * 0.8),
                (v(x2 + 0.4, y0 - 27.0, z1), 0.1),
            ],
            5,
        );
        d = scut(d, tube(a, &ln), 1.3);
    }
    for k in 0..2 {
        let y = 13.6 - 3.6 * k as f32 + 0.5 * s;
        let ln =
            catmull(&[(v(6.4, y + 1.0, 11.0), 0.1), (v(9.4, y - 1.4, 11.0), 0.5), (v(13.4, y + 1.6, 7.6), 0.1)], 5);
        d = scut(d, tube(a, &ln), 1.1);
    }
    // the padding stands where a shoulder used to be; behind it the cloth falls in
    d = scut(d, tube(a, &[(v(12.0, 18.6, 3.4), 0.2), (v(15.4, 17.0, 3.8), 0.7), (v(18.2, 13.6, 4.0), 0.2)]), 1.6);
    for k in 0..3 {
        let x = 6.0 + 4.2 * k as f32;
        let ln = [
            (v(x, 15.0 - k as f32, -12.6 + 1.3 * k as f32), 0.12),
            (v(x + 0.8, 5.0, -13.2 + 1.5 * k as f32), 0.7),
            (v(x + 0.4, -8.0, -12.0 + 1.4 * k as f32), 0.2),
        ];
        d = scut(d, tube(a, &ln), 1.4);
    }
    // lapel lies on the chest as a thicker leaf
    let hw = p_v(p);
    let lap = a.x - hw;
    let lw = 4.6 * ss(3.5, 9.0, p.y) * ss(21.5, 15.0, p.y) + 0.2;
    if p.z > 0.0 {
        d -= 0.55 * ss(lw + 0.25, lw - 0.25, lap) * ss(3.0, 5.0, p.y);
    }
    // the collar stands away from the neck all round: a finger's breadth of dark
    let c = v(0., 19.6, -1.2);
    let q = p - c;
    let rr = ((q.x / 8.7).powi(2) + (q.z / 9.3).powi(2)).sqrt();
    let col = v((rr - 1.0) * 7.0, 0., (p.y - 19.6 - 0.16 * -q.z).abs() - 2.0);
    let col = v(col.x.abs() - 0.55, col.z, 0.).max(Vec3::ZERO).length() - 0.35;
    if a.x > hw * 0.7 || p.z < 0.0 {
        d = smin(d, col, 0.8);
    }
    open_front(p, d, p_body(p), hw, cap(p, v(0., 12., -2.0), v(0., 30., -0.5), 6.2, 7.2))
}
fn p_ink(p: Vec3) -> (f32, f32) {
    let hw = p_v(p);
    let lap = p.x.abs() - hw;
    let lw = 4.6 * ss(3.5, 9.0, p.y) * ss(21.5, 15.0, p.y) + 0.2;
    if p.z < 2.0 {
        return (9.0, 0.0);
    }
    let notch = (p.y - (15.0 - 0.35 * lap)).abs(); // collar notch
    let notch = v((notch) * 0.94, (lw * 0.45 - lap).max(lap - lw).max(0.0), 0.0).length();
    if p.y > 4.0 { ((lap - lw).abs().min(notch), 0.10) } else { (p.x + 1.8, 0.10) }
}
fn p_sweater(p: Vec3) -> f32 {
    let b = p_body(p) + 0.75;
    // ribbed roll at the neck
    let q = p - v(0., 20.2, -0.8);
    let r = ((q.x / 6.9).powi(2) + (q.z / 7.6).powi(2)).sqrt();
    let roll = v((r - 1.0) * 6.6, p.y - 20.2 - 0.12 * -q.z, 0.0).length() - 1.25;
    smin(b, roll, 1.2)
}

// ---------------------------------------------------------------- inspector's plain jacket
fn i_body(p: Vec3) -> f32 {
    let a = v(p.x.abs(), p.y, p.z);
    let mut d = ell(a, v(0., 0., 0.), v(12.6, 25., 9.3));
    d = smin(d, ell(a, v(0., 14., -1.5), v(12.6, 9.0, 8.2)), 3.5);
    d = smin(d, cap(a, v(0., 19.5, -1.4), v(12.0, 18.2, -0.6), 4.2, 3.9), 3.0);
    d = smin(d, sph(a, v(13.7, 16.6, 0.0), 4.9), 2.0);
    smin(d, ell(a, v(3.6, 5.5, 4.6), v(7.6, 8.0, 5.2)), 4.0)
}
fn i_v(p: Vec3) -> f32 {
    (p.y - 8.0) * 0.24
}
fn i_jacket(p: Vec3) -> f32 {
    let a = v(p.x.abs(), p.y, p.z);
    let mut d = i_body(p);
    for (y0, x1, y1, z1, r) in [(5.0f32, 11.0f32, 9.5f32, 6.0f32, 0.35f32), (3.0, 11.0, 2.0, 6.0, 0.3)] {
        d = scut(
            d,
            tube(
                a,
                &catmull(
                    &[(v(2.0, y0, 10.4), 0.05), (v(6.8, mix(y0, y1, 0.4) - 0.6, 9.6), r), (v(x1, y1, z1), 0.1)],
                    5,
                ),
            ),
            1.2,
        );
    }
    d = scut(d, tube(a, &[(v(12.0, 13.5, 5.6), 0.35), (v(9.5, 11.0, 8.0), 0.05)]), 1.0);
    let hw = i_v(p);
    let lap = a.x - hw;
    let lw = 3.6 * ss(6.5, 13.0, p.y) * ss(26.0, 18.0, p.y) + 0.2;
    if p.z > 0.0 {
        d -= 0.42 * ss(lw + 0.2, lw - 0.2, lap) * ss(6.0, 8.0, p.y);
    }
    let q = p - v(0., 22.4, -1.0);
    let rr = ((q.x / 6.1).powi(2) + (q.z / 6.6).powi(2)).sqrt();
    let col =
        v(((rr - 1.0) * 5.6).abs() - 0.4, (p.y - 22.4 - 0.2 * -q.z).abs() - 1.4, 0.).max(Vec3::ZERO).length() - 0.3;
    if a.x > hw * 0.7 || p.z < 0.0 {
        d = smin(d, col, 0.7);
    }
    open_front(p, d, i_body(p), hw, cap(p, v(0., 14., -1.4), v(0., 32., -0.4), 4.7, 5.6))
}
fn i_ink(p: Vec3) -> (f32, f32) {
    let hw = i_v(p);
    let lap = p.x.abs() - hw;
    let lw = 3.6 * ss(6.5, 13.0, p.y) * ss(26.0, 18.0, p.y) + 0.2;
    if p.z < 1.5 {
        return (9.0, 0.0);
    }
    let notch = (p.y - (18.2 - 0.3 * lap)).abs();
    let notch = v((notch) * 0.95, (lw * 0.4 - lap).max(lap - lw).max(0.0), 0.0).length();
    if p.y > 7.0 { ((lap - lw).abs().min(notch), 0.08) } else { (p.x - 1.2, 0.08) }
}
fn i_blouse(p: Vec3) -> f32 {
    // buttoned to the throat, plain band collar
    let b = i_body(p) + 0.65;
    let q = p - v(0., 22.9, -0.7);
    let r = ((q.x / 5.0).powi(2) + (q.z / 5.5).powi(2)).sqrt();
    let stand =
        v(((r - 1.0) * 4.8).abs() - 0.22, (p.y - 22.9 - 0.18 * -q.z).abs() - 1.7, 0.).max(Vec3::ZERO).length() - 0.25;
    let n = smin(b, cap(p, v(0., 12., -1.2), v(0., 21.4, -0.9), 4.9, 4.7), 1.5);
    smin(n, stand, 0.4)
}

/// Jacket: a few big zones and nothing else. Most of it stays black.
fn p_marks(r: &mut Ribs, knit: &mut Ribs) {
    let f: rib::F = &p_jacket;
    // long hanging folds from the edge of the shoulder, on the side of the lamp
    r.fan(
        f,
        &[v(14.2, 13.8, 7.4), v(13.6, 7.0, 9.6), v(12.8, -2.0, 10.6), v(12.4, -9.0, 10.4)],
        &[v(8.6, 8.8, 12.6), v(7.6, 3.0, 14.0), v(6.8, -4.0, 14.4), v(6.6, -10.0, 14.0)],
        4,
        (0.16, 0.42),
        0.35,
        rib::CUT,
    );
    // and the sag across the chest
    r.fan(
        f,
        &[v(7.0, 17.4, 9.6), v(10.0, 15.6, 9.4), v(14.6, 17.4, 4.4)],
        &[v(8.6, 13.4, 11.0), v(11.0, 11.6, 10.4), v(14.4, 13.6, 6.8)],
        3,
        (0.16, 0.40),
        0.3,
        rib::CUT,
    );
    for s in [1.0f32, -1.0] {
        let m = |q: &[[f32; 3]]| q.iter().map(|p| v(p[0] * s, p[1], p[2])).collect::<Vec<_>>();
        r.mark(
            f,
            &m(&[[14.2, 20.5, -2.0], [16.0, 18.0, 4.5], [15.8, 12.0, 8.0], [14.0, 5.5, 9.0]]),
            0.20,
            rib::DARK,
            0.35,
        ); // armhole seam
        r.mark(f, &m(&[[6.5, 22.5, 1.5], [10.0, 21.0, 0.5], [14.5, 19.8, 0.0]]), 0.17, rib::DARK, 0.4); // shoulder seam
        // behind the padding the back falls in, and hangs
        for (x, y, w) in [(13.0f32, 14.0f32, 0.30f32), (9.4, 13.0, 0.24)] {
            r.mark(f, &m(&[[x + 1.0, y, -10.5], [x + 0.8, y - 7.0, -11.5], [x, y - 16.0, -12.0]]), w, rib::DARK, 0.3);
        }
        for (x, y, w) in [(13.0f32, 11.0f32, 0.26f32), (9.4, 8.0, 0.22)] {
            r.mark(f, &m(&[[x + 0.6, y, 9.6], [x - 0.4, y - 8.0, 11.6], [x - 1.0, y - 17.0, 12.0]]), w, rib::DARK, 0.3);
        }
    }
    // ribbed collar of the sweater, seen turning
    let k: rib::F = &p_sweater;
    for i in 0..46 {
        let a = i as f32 / 46.0 * 6.283;
        let (x, z) = (a.sin(), a.cos());
        knit.mark(
            k,
            &[v(x * 7.6, 18.8, z * 8.4 - 0.8), v(x * 8.6, 20.2, z * 9.4 - 0.8), v(x * 7.4, 21.6, z * 8.2 - 0.8)],
            0.17,
            rib::EDGE,
            0.5,
        );
    }
}
fn i_marks(r: &mut Ribs, _blouse: &mut Ribs) {
    let f: rib::F = &i_jacket;
    r.fan(
        f,
        &[v(-8.4, 20.0, 5.0), v(-10.0, 19.6, 4.0), v(-13.0, 18.4, 2.5)],
        &[v(-7.8, 13.0, 9.0), v(-9.8, 13.0, 8.0), v(-12.4, 12.6, 5.0)],
        4,
        (0.12, 0.30),
        0.3,
        rib::CUT,
    );
    r.fan(
        f,
        &[v(-6.4, 8.8, 11.0), v(-8.6, 9.6, 9.5), v(-11.4, 11.0, 6.0)],
        &[v(-4.0, 3.0, 11.0), v(-7.5, 2.4, 10.0), v(-11.5, 2.4, 6.0)],
        3,
        (0.12, 0.26),
        0.3,
        rib::CUT,
    );
    for s in [1.0f32, -1.0] {
        let m = |q: &[[f32; 3]]| q.iter().map(|p| v(p[0] * s, p[1], p[2])).collect::<Vec<_>>();
        r.mark(
            f,
            &m(&[[12.0, 22.0, -1.0], [13.2, 19.0, 3.5], [12.8, 13.0, 6.0], [11.4, 7.5, 7.0]]),
            0.15,
            rib::DARK,
            0.35,
        );
        r.mark(f, &m(&[[5.5, 23.8, 1.0], [8.5, 23.0, 0.5], [12.0, 21.8, 0.0]]), 0.13, rib::DARK, 0.4);
    }
}
/// The drawing inside the black: jaw, ear and the cord of the neck, on whichever side the lamp does not reach.
fn shade_lines(r: &mut Ribs, f: rib::F, jaw: &[Vec3], cord: &[Vec3], ear: Vec3, es: f32, w: f32) {
    for s in [1.0f32, -1.0] {
        let m = |q: &[Vec3]| q.iter().map(|p| v(p.x * s, p.y, p.z)).collect::<Vec<_>>();
        r.mark(f, &m(jaw), 0.13, rib::DARK, 0.62);
        r.mark(f, &m(cord), 0.11, rib::DARK, 0.3);
        let e = |l: &[[f32; 3]]| m(&l.iter().map(|q| head::on_ear(ear, es, v(q[0], q[1], q[2]))).collect::<Vec<_>>());
        r.mark(
            f,
            &e(&[
                [0.4, 0.2, 1.3],
                [0.7, 1.9, 1.3],
                [0.75, 2.9, 0.2],
                [0.75, 2.0, -1.4],
                [0.7, 0.0, -1.8],
                [0.6, -1.7, -0.9],
                [0.5, -2.9, 0.1],
            ]),
            0.15 * w,
            rib::DARK,
            0.45,
        );
        r.mark(
            f,
            &e(&[[0.6, 1.5, 0.5], [0.6, 1.2, -0.7], [0.6, 0.0, -0.95], [0.6, -1.1, -0.2]]),
            0.10 * w,
            rib::DARK,
            0.4,
        );
        // the lobe
        let lobe = e(&[[0.62, -0.9, 0.9], [0.6, -1.9, 1.1], [0.5, -2.8, 0.95], [0.4, -3.2, 0.4], [0.4, -2.7, -0.3]]);
        r.mark(f, &lobe, 0.13 * w, rib::DARK, 0.4);
    }
}
/// An ear on the side away from the lamp must not shine, and the other one stays a tone under the cheek, or the two
/// would run together where the ear only just looks past it.
fn dim_ear(p: Vec3, l: Vec3, t: f32, x: f32) -> f32 {
    if p.x.abs() > x && p.z < 1.0 { t.min(0.50) * ss(0.0, 0.45, l.x * p.x.signum()) } else { t }
}
/// Lips: the upper one looks down and goes a tone darker, the lower one catches the lamp.
fn lips(f: &head::Face, p: Vec3, t: f32) -> f32 {
    let x = p.x.abs();
    if x > f.mouth_hw || p.z < 5.0 {
        return t;
    }
    let y = p.y - head::mouth_line(f, x);
    let w = ss(f.mouth_hw, f.mouth_hw - 0.7, x);
    let up = ss(0.0, 0.15, y) * ss(0.85, 0.55, y - 0.12 * (x * 2.6).cos());
    let lo = ss(-0.1, -0.3, y) * ss(-1.0, -0.7, y);
    let un = ss(-0.9, -1.15, y) * ss(-1.9, -1.5, y) * ss(1.9, 0.6, x);
    t - 0.26 * up * w + 0.10 * lo * w * t - 0.24 * un * w
}
/// The jaw throws one shadow over the top of the neck; below it the neck stays a tone under the face.
fn throat(f: &head::Face, p: Vec3, t: f32) -> f32 {
    let e = mix(f.chin_y + 4.8, f.chin_y + 0.3, ((p.z + 3.0) / 9.5).clamp(0., 1.));
    let d = e - p.y;
    if d < 0.0 {
        return t;
    }
    let k = ss(0.0, 0.5, d);
    mix(t, (t * 0.62 - 0.42 * ss(4.2, 1.2, d)).max(0.0), k)
}
/// A head bent low, or turned from the lamp, hides its own mouth. The table under it is lit, and gives a little back:
/// enough to keep mouth and chin in the picture, on the lamp's side of the face.
fn from_table(p: Vec3, n: Vec3, l: Vec3, t: f32) -> f32 {
    let k = ss(0.68, 0.78, l.y).max(ss(0.32, 0.16, l.z)) * ss(-3.2, -4.6, p.y) * ss(1.0, 3.0, p.z);
    let b = v(l.x, -0.45, 0.70).normalize();
    t.max(0.44 * k * ss(0.40, 0.68, n.dot(b)))
}
fn p_light(p: Vec3, n: Vec3, l: Vec3, t: f32) -> f32 {
    throat(&PF, p, lips(&PF, p, dim_ear(p, l, from_table(p, n, l, t), 6.35)))
}
fn i_light(p: Vec3, n: Vec3, l: Vec3, t: f32) -> f32 {
    ss(-9.6, -8.4, p.y + 3.2 * ss(2.5, 5.0, p.z))
        * (1.0 - ss(6.3, 6.6, p.x.abs()) * ss(0.8, 1.6, p.y))
        * throat(&IF, p, lips(&IF, p, dim_ear(p, l, from_table(p, n, l, t), 5.75)))
}

fn p_nicks(r: &mut Ribs) {
    let f: rib::F = &head::prisoner;
    // cropped hair: short nicks combed forward and to one side, turning about a whorl
    let whorl = v(1.8, 9.2, -6.5);
    for k in 0..330 {
        let h = |q: f32| hash(k as f32 * 3.17 + q);
        let y = 1.0 - 1.25 * h(1.0);
        let a = (h(2.0) - 0.5) * 6.283;
        let c = (1.0 - y * y).max(0.0).sqrt();
        let (p, _) = rib::settle(f, v(0., 2.0, -1.5) + v(a.sin() * c * 9.0, y * 9.0, a.cos() * c * 10.5));
        if head::prisoner_hairline(p) > -0.28 || p.y < -3.0 || (p.x.abs() > 6.5 && p.y < 2.5) {
            continue;
        }
        let side = ss(4.0, 6.6, p.x.abs());
        let away = p - whorl;
        let spin = v(away.z, 0., -away.x).normalize_or(Vec3::Z) * 0.6 + away.normalize_or(Vec3::Z);
        let d = (v(0.45, -0.25, 1.0) * (1.0 - side) + v(0.0, -1.0, 0.35) * side)
            .lerp(spin, ss(6.0, 2.0, away.length()))
            .normalize();
        let l = mix(0.9, 2.6, h(3.0) * h(4.0));
        r.mark(f, &[p, p + d * l * 0.5, p + d * l], mix(0.08, 0.17, h(5.0)), rib::CUT, 0.3);
    }
    // stubble: thick on chin, lip and jaw edge, thinning out towards the cheek
    for k in 0..1150 {
        let h = |q: f32| hash(k as f32 * 2.31 + 900.0 + q);
        let (x, y) = ((h(1.0) - 0.5) * 12.4, mix(-4.9, -12.0, h(2.0)));
        let ax = x.abs();
        let my = y - head::mouth_line(&PF, ax.min(3.0));
        let lip = ax < 2.9 && my > -0.95 && my < 0.75;
        if lip || (ax < 0.35 && my > 0.0) {
            continue;
        }
        let chin = ss(3.6, 1.0, ax) * ss(-8.0, -9.2, y);
        let tache = ss(3.4, 2.4, ax) * ss(0.7, 0.9, my) * ss(2.4, 1.8, my);
        let jaw = ss(1.9, 0.5, (y - mix(-10.6, -7.0, ss(2.0, 6.0, ax))).abs());
        let cheek = 0.30 * ss(-5.0, -7.5, y);
        let clump = 0.55 + 0.9 * noise1(x * 1.7 + 40.0) * noise1(y * 1.9 + 10.0) * 2.0;
        if h(3.0) > chin.max(tache).max(jaw).max(cheek) * clump {
            continue;
        }
        let p = raycast(f, v(x, y, 14.0), v(0., 0., -1.), 20.0);
        if p.z < 0.5 {
            continue;
        }
        let d = v(x * 0.05 + (h(6.0) - 0.5) * 0.4, -1.0, 0.0).normalize();
        let l = mix(0.24, 0.75, h(4.0).powi(2));
        r.mark(f, &[p, p + d * l * 0.5, p + d * l], mix(0.045, 0.075, h(5.0)), rib::INK, 0.3);
    }
    shade_lines(
        r,
        f,
        &[v(6.2, -6.6, 0.2), v(5.7, -8.1, 1.6), v(4.7, -9.4, 3.6), v(3.2, -10.7, 5.8)],
        &[v(6.0, -7.5, -3.0), v(4.6, -11.5, -1.4), v(2.6, -17.0, 1.4)],
        v(7.1, -1.3, -1.6),
        1.0,
        1.7,
    );
}
fn i_nicks(r: &mut Ribs) {
    let f: rib::F = &head::inspector;
    shade_lines(
        r,
        f,
        &[v(5.4, -3.9, -0.8), v(5.0, -6.0, 0.4), v(3.8, -8.0, 3.0), v(2.0, -9.9, 5.6)],
        &[v(4.7, -6.0, -2.6), v(3.4, -11.0, -1.2), v(1.8, -17.0, 0.6)],
        v(6.4, -1.4, -1.5),
        0.9,
        1.2,
    );
    // the throat stays in the shadow of the chin; its cords are cut out of the black
    for s in [1.0f32, -1.0] {
        r.mark(f, &[v(4.3 * s, -9.2, 0.6), v(3.7 * s, -12.5, 0.4), v(2.9 * s, -16.5, 0.8)], 0.17, rib::DARK, 0.35);
        r.mark(f, &[v(1.6 * s, -13.0, 2.0), v(1.3 * s, -14.8, 2.2), v(0.9 * s, -16.8, 2.6)], 0.10, rib::DARK, 0.3);
    }
}
/// Grey hair drawn back: a few long lines from the hairline to the knot part it into locks.
fn i_strands(r: &mut Ribs) {
    let f: rib::F = &head::inspector_hair;
    let c = v(0., 2.5, -2.0);
    let kn = head::KNOT + v(0., 0.4, 1.2);
    let start = |deg: f32| {
        let a = deg.to_radians();
        let y = head::inspector_hairline(deg.abs());
        rib::settle(f, v(a.sin() * 9.0, y + 0.25, a.cos() * 9.0 - 1.0)).0
    };
    let path = |deg: f32, s0: f32, s1: f32| -> Vec<Vec3> {
        let a = start(deg) - c;
        let b = kn - c;
        (0..=8)
            .map(|i| {
                let s = mix(s0, s1, i as f32 / 8.0);
                let d = a.normalize().lerp(b.normalize(), s).normalize();
                c + d * mix(a.length(), b.length(), s) * 1.05
            })
            .collect()
    };
    // the lamp on the crown: broad paper cuts, one or two to a lock
    for k in 0..20 {
        let q = r.next_seed();
        let deg = -96.0 + 10.1 * k as f32 + 3.0 * (hash(q) - 0.5);
        let s0 = 0.075 + 0.07 * hash(q + 1.0);
        r.mark(f, &path(deg, s0, s0 + 0.28 + 0.24 * hash(q + 2.0)), 0.30 + 0.22 * hash(q + 3.0), rib::WHITE, 0.30);
    }
    for (deg, w) in [
        (-100.0f32, 0.12f32),
        (-72.0, 0.15),
        (-47.0, 0.13),
        (-22.0, 0.16),
        (4.0, 0.17),
        (29.0, 0.14),
        (52.0, 0.13),
        (76.0, 0.15),
        (101.0, 0.12),
    ] {
        r.mark(f, &path(deg, 0.0, 0.76), w, rib::INK, 0.35);
        for k in 0..3 {
            let s = r.next_seed();
            let d = deg + 5.0 + 6.5 * k as f32 + 3.0 * hash(s);
            let s0 = 0.06 + 0.42 * hash(s + 2.0);
            r.mark(f, &path(d, s0, s0 + 0.25 + 0.3 * hash(s + 4.0)), 0.055 + 0.03 * hash(s + 6.0), rib::INK, 0.4);
        }
        for k in 0..2 {
            let s = r.next_seed();
            let d = deg + 9.0 + 9.0 * k as f32;
            r.mark(f, &path(d, 0.10 + 0.25 * hash(s), 0.74), 0.10 + 0.05 * hash(s + 1.0), rib::DARK, 0.5);
        }
    }
    // the knot: turned round itself
    let ax = v(0.0, 0.35, -1.0).normalize();
    let u = Vec3::X;
    let w = ax.cross(u);
    for k in 0..9 {
        let a0 = k as f32 * 0.70;
        let g: Vec<Vec3> = (0..=6)
            .map(|i| {
                let t = i as f32 / 6.0;
                let (ph, ps) = (a0 + 1.5 * t, mix(-0.25, 1.15, t));
                head::KNOT + ((u * ph.cos() + w * ph.sin()) * ps.cos() + ax * ps.sin()) * 4.3
            })
            .collect();
        r.mark(f, &g, 0.20, rib::EDGE, 0.4);
    }
}
fn no_marks(_r: &mut Ribs) {}

pub fn prisoner() -> Spec {
    Spec {
        face: PF,
        idx: 0,
        sculpt: head::prisoner,
        hair: None,
        torso: p_jacket,
        under: p_sweater,
        torso_ink: p_ink,
        neck_base: v(0., 19.5, -3.4),
        shoulder: v(17.0, 13.6, 0.0),
        upper: 29.0,
        fore: 26.5,
        sleeve: [6.9, 6.1, 5.1, 4.1],
        cuff_short: 2.1,
        fold: 0.85,
        seam: 7.5,
        hand: worker(),
        root: p_root(),
        beard: 1.0,
        iris: 1.0,
        cloth_marks: p_marks,
        head_marks: p_nicks,
        hair_marks: no_marks,
        light_edit: p_light,
    }
}
pub fn inspector() -> Spec {
    Spec {
        face: IF,
        idx: 1,
        sculpt: head::inspector,
        hair: Some(head::inspector_hair),
        torso: i_jacket,
        under: i_blouse,
        torso_ink: i_ink,
        neck_base: v(0., 21.6, -2.8),
        shoulder: v(13.6, 16.6, 0.0),
        upper: 27.5,
        fore: 24.5,
        sleeve: [5.1, 4.3, 3.8, 3.2],
        cuff_short: 1.2,
        fold: 0.42,
        seam: 0.0,
        hand: careful(),
        root: i_root(),
        beard: 0.0,
        iris: 1.0,
        cloth_marks: i_marks,
        head_marks: i_nicks,
        hair_marks: i_strands,
        light_edit: i_light,
    }
}

const ARM0: Arm = Arm {
    wrist: Vec3::new(8., 3., 26.),
    fingers: Vec3::new(-0.6, -0.1, 0.8),
    back: Vec3::new(0., 1., 0.),
    pole: Vec3::new(1.0, -1.0, -0.4),
    pose: RELAX,
};
pub const NEUTRAL: Pose = Pose {
    yaw: 0.,
    pitch: 0.,
    roll: 0.,
    neck: [14., 0.],
    brow_in: [0.; 2],
    brow_out: [0.; 2],
    frown: 0.,
    lid: [0.8; 2],
    lower: [0.9; 2],
    gaze: [0., 0.],
    corner: [0.; 2],
    wide: 0.,
    jaw: 0.,
    press: 0.,
    upper_lip: 0.,
    pout: 0.,
    cheek: 0.,
    flare: 0.,
    shoulder: [0.; 2],
    lean: [0., 0.],
    twist: 0.,
    breath: 0.,
    arm: [ARM0; 2],
};

fn p_root() -> Mat4 {
    Mat4::from_translation(v(-39.5, 0., -13.0)) * Mat4::from_rotation_y(46f32.to_radians())
}
fn i_root() -> Mat4 {
    Mat4::from_translation(v(38.0, 0., -12.0)) * Mat4::from_rotation_y(-46f32.to_radians())
}
/// An arm given in the room's own directions: x to the right of the picture, y up, z towards the player.
fn room_arm(root: Mat4, wrist: [f32; 3], fingers: [f32; 3], back: [f32; 3], pole: [f32; 3], pose: HandPose) -> Arm {
    let m = root.inverse();
    let d = |a: [f32; 3]| m.transform_vector3(Vec3::from(a));
    Arm { wrist: m.transform_point3(Vec3::from(wrist)), fingers: d(fingers), back: d(back), pole: d(pole), pose }
}

/// Afraid, trying not to show it: the face is held still, and one hand holds the other down by the wrist.
pub fn prisoner_hero() -> Pose {
    Pose {
        yaw: 6.,
        pitch: 9.,
        roll: 2.,
        neck: [18., 2.],
        brow_in: [0.75, 0.4],
        brow_out: [0.0, 0.1],
        frown: 0.45,
        lid: [1.26, 1.30],
        lower: [1.12, 1.15],
        gaze: [20., 12.],
        corner: [-0.3, -0.35],
        wide: -0.1,
        jaw: 0.0,
        press: 0.7,
        upper_lip: 0.0,
        pout: 0.4,
        cheek: 0.0,
        flare: 0.6,
        shoulder: [3.5, 4.0],
        lean: [10., 0.],
        twist: 0.,
        breath: 0.6,
        arm: [
            room_arm(p_root(), [-30.8, 9.0, 3.6], [-0.44, -0.12, 0.90], [0.0, 1.0, 0.18], [1.0, -0.5, 0.0], GRIPPING),
            room_arm(p_root(), [-36.0, 4.4, 14.0], [0.98, -0.03, 0.10], [-0.05, 0.62, 0.78], [-0.6, -0.6, 0.5], FIST),
        ],
    }
}
/// Patient, and does not believe him yet.
pub fn inspector_hero() -> Pose {
    Pose {
        yaw: -8.,
        pitch: 9.,
        roll: 5.,
        neck: [7., 3.],
        brow_in: [-0.1, -0.1],
        brow_out: [0.0, 0.3],
        frown: 0.12,
        lid: [0.80, 0.78],
        lower: [0.7, 0.7],
        gaze: [-22., 6.],
        corner: [0.0, 0.0],
        wide: -0.1,
        jaw: 0.0,
        press: 0.3,
        upper_lip: 0.0,
        pout: 0.1,
        cheek: 0.0,
        flare: 0.0,
        shoulder: [0.; 2],
        lean: [2., 0.],
        twist: 0.,
        breath: 0.2,
        arm: [
            room_arm(i_root(), [47.0, 3.6, 13.5], [-0.97, -0.10, 0.10], [0.02, 0.97, 0.22], [0.8, -0.5, 0.4], REST),
            room_arm(i_root(), [28.5, 5.0, 1.0], [-0.86, -0.20, 0.46], [0.10, 0.62, -0.78], [-0.3, -0.5, -0.4], PENCIL),
        ],
    }
}

/// Two poses brought together as the main picture has them: hands on the table and on each other, the pencil on the
/// page, and each looking at the other's nearer eye.
pub fn staged(cast: &[Asset; 2], pp: &Pose, ip: &Pose) -> View {
    let mut p = cast[0].settle(pp, 0, Some(1), 0.0, 0.35);
    let mut i = cast[1].settle(ip, 0, None, 1.0, 0.0);
    i.arm[1].pose = pinch(&cast[1].spec.hand, &i.arm[1].pose, 0.75);
    let tip = cast[1].pencil_line(&i, 1).0;
    i.arm[1].wrist.y -= tip.y - 1.0;
    let (pe, ie) = (cast[0].eye(&p, 1), cast[1].eye(&i, 0));
    cast[0].look(&mut p, ie);
    cast[1].look(&mut i, pe);
    let mut room = Room { minutes: 23.0 * 60.0 + 47.0, recording: true, lines: 4.4, ..Room::default() };
    room.put(Thing::Notebook);
    View { people: [p, i], holds: [[Hold::Nothing; 2], [Hold::Nothing, Hold::Pencil]], room }
}
pub fn hero(cast: &[Asset; 2]) -> View {
    staged(cast, &prisoner_hero(), &inspector_hero())
}

// ---------------------------------------------------------------- the sheet
fn arm(w: [f32; 3], f: [f32; 3], b: [f32; 3], pose: HandPose) -> Arm {
    Arm {
        wrist: v(w[0], w[1], w[2]),
        fingers: v(f[0], f[1], f[2]),
        back: v(b[0], b[1], b[2]),
        pole: v(if w[0] > 0.0 { 1.0 } else { -1.0 }, -0.85, -0.3),
        pose,
    }
}
/// Column: fear, doubt, patience, anger, grief, relief.
pub fn sheet(who: usize, col: usize, a: &Asset) -> Pose {
    if who == 0 {
        let h = prisoner_hero();
        let m = p_root();
        let arm = |w, f, b, p, k| room_arm(m, w, f, b, p, k);
        let (el_l, el_r) = ([1.0, -0.5, 0.0], [-0.6, -0.6, 0.5]);
        match col {
            // recoils: head back and turned off, shoulders at his ears, everything about the eye open
            0 => {
                let p = Pose {
                    yaw: -12.,
                    pitch: 0.,
                    roll: 8.,
                    neck: [6., 6.],
                    brow_in: [1.5, 1.4],
                    brow_out: [0.55, 0.5],
                    frown: 0.6,
                    lid: [1.85, 1.8],
                    lower: [1.3, 1.25],
                    corner: [-0.9, -0.95],
                    wide: 0.7,
                    jaw: 0.34,
                    press: 0.0,
                    pout: 0.0,
                    flare: 1.0,
                    shoulder: [9.5, 10.5],
                    lean: [-3., -4.],
                    twist: 0.,
                    breath: 1.0,
                    arm: [
                        arm([-33.0, 9.4, 0.5], [-0.44, -0.12, 0.90], [0.0, 1.0, 0.18], el_l, GRIPPING),
                        arm([-38.0, 4.6, 10.0], [0.98, -0.03, 0.10], [-0.05, 0.62, 0.78], el_r, FIST),
                    ],
                    ..h
                };
                a.settle(&p, 0, Some(1), 0.0, 0.35)
            }
            // chin drawn in, head back and over, mouth shoved to one side, one palm turned up
            1 => {
                let p = Pose {
                    yaw: 14.,
                    pitch: -7.,
                    roll: -13.,
                    neck: [6., -6.],
                    brow_in: [-0.9, 0.5],
                    brow_out: [-0.8, 1.7],
                    frown: 0.55,
                    lid: [0.50, 0.95],
                    lower: [0.40, 0.70],
                    corner: [0.55, -0.95],
                    wide: -0.7,
                    jaw: 0.0,
                    press: 0.4,
                    pout: 1.0,
                    upper_lip: 0.25,
                    flare: 0.0,
                    shoulder: [0.5, 5.0],
                    lean: [-2., 4.],
                    twist: 0.,
                    breath: 0.2,
                    arm: [
                        arm([-20.0, 4.4, 5.0], [-0.55, -0.10, 0.82], [0.05, 1.0, 0.15], el_l, RELAX),
                        arm([-41.0, 4.6, 15.0], [0.95, -0.12, 0.28], [0.0, 1.0, 0.2], el_r, REST),
                    ],
                    ..h
                };
                let p = a.settle(&p, 0, None, 0.0, 0.0);
                a.settle(&p, 1, None, 0.0, 0.7)
            }
            // nothing held: level brow, upright head, one hand lying on the other
            2 => {
                let p = Pose {
                    yaw: 4.,
                    pitch: 3.,
                    roll: 0.,
                    neck: [11., 0.],
                    brow_in: [0.1; 2],
                    brow_out: [0.0; 2],
                    frown: 0.0,
                    lid: [0.82, 0.80],
                    lower: [0.8; 2],
                    corner: [0.05, 0.05],
                    wide: 0.0,
                    jaw: 0.0,
                    press: 0.0,
                    pout: 0.0,
                    flare: 0.0,
                    shoulder: [0.0, 0.0],
                    lean: [2., 0.],
                    twist: 0.,
                    breath: 0.4,
                    arm: [
                        arm([-24.5, 6.6, 9.0], [-0.90, -0.12, 0.40], [0.0, 1.0, 0.15], el_l, DRAPE),
                        arm([-38.0, 3.8, 14.0], [0.98, -0.05, 0.10], [0.0, 1.0, 0.15], el_r, RELAX),
                    ],
                    ..h
                };
                let p = a.settle(&p, 1, None, 0.0, 0.0);
                a.settle(&p, 0, Some(1), 0.0, 0.0)
            }
            // head driven forward and down over two fists; brows on the lids, teeth
            3 => Pose {
                yaw: 10.,
                pitch: 0.,
                roll: -4.,
                neck: [27., 0.],
                brow_in: [-1.45, -1.5],
                brow_out: [-0.35, -0.3],
                frown: 1.5,
                lid: [1.0, 1.0],
                lower: [0.55, 0.55],
                corner: [-0.35, -0.4],
                wide: 1.0,
                jaw: 0.36,
                press: 0.0,
                upper_lip: 1.2,
                pout: 0.0,
                cheek: 0.7,
                flare: 1.6,
                shoulder: [6.0, 6.0],
                lean: [11., -2.],
                twist: 0.,
                breath: 1.0,
                arm: [
                    arm([-13.0, 4.6, 5.0], [-0.72, -0.04, 0.70], [-0.10, 0.95, 0.10], el_l, FIST),
                    arm([-40.0, 4.6, 14.0], [0.96, -0.04, 0.26], [0.0, 0.92, 0.38], el_r, FIST),
                ],
                ..h
            },
            // folded over, eyes shut, brows hauled up in the middle, mouth dragged down, hands left lying
            4 => {
                let p = Pose {
                    yaw: -4.,
                    pitch: 15.,
                    roll: 13.,
                    neck: [25., 7.],
                    brow_in: [1.7, 1.6],
                    brow_out: [-1.0, -1.0],
                    frown: 1.0,
                    lid: [-0.45, -0.45],
                    lower: [0.55, 0.55],
                    corner: [-1.5, -1.4],
                    wide: 0.45,
                    jaw: 0.16,
                    press: 0.0,
                    upper_lip: 0.35,
                    pout: 1.0,
                    cheek: 0.7,
                    flare: 0.6,
                    shoulder: [-1.5, 0.5],
                    lean: [9., 0.],
                    twist: 0.,
                    breath: -0.4,
                    arm: [
                        arm([-29.0, 7.6, 7.0], [-0.62, -0.16, 0.76], [0.0, 1.0, 0.18], el_l, GRIPPING),
                        arm([-36.0, 4.6, 13.0], [0.98, -0.03, 0.10], [-0.05, 0.62, 0.78], el_r, FIST),
                    ],
                    ..h
                };
                a.settle(&p, 0, Some(1), 0.0, 0.1)
            }
            // the breath goes out of him: head back, lids falling, mouth slack, shoulders dropped, hands apart and open
            _ => {
                let p = Pose {
                    yaw: 2.,
                    pitch: -15.,
                    roll: 7.,
                    neck: [9., 3.],
                    brow_in: [0.55, 0.5],
                    brow_out: [0.5, 0.5],
                    frown: 0.0,
                    lid: [-0.05, -0.02],
                    lower: [0.45, 0.45],
                    corner: [0.5, 0.45],
                    wide: 0.0,
                    jaw: 0.40,
                    press: 0.0,
                    pout: 0.1,
                    cheek: 0.15,
                    flare: 0.3,
                    shoulder: [-3.0, -3.0],
                    lean: [-1., 0.],
                    twist: 0.,
                    breath: 1.0,
                    arm: [
                        arm([-15.0, 4.0, 4.0], [-0.55, -0.06, 0.80], [0.0, 1.0, 0.1], el_l, FLAT),
                        arm([-44.0, 4.0, 15.0], [0.92, -0.06, 0.38], [0.0, 1.0, 0.1], el_r, FLAT),
                    ],
                    ..h
                };
                let p = a.settle(&p, 1, None, 0.0, 0.0);
                a.settle(&p, 0, None, 0.0, 0.0)
            }
        }
    } else {
        let h = inspector_hero();
        let m = i_root();
        let arm = |w, f, b, p, k| room_arm(m, w, f, b, p, k);
        let (el_l, el_r) = ([0.8, -0.5, 0.4], [-0.3, -0.5, -0.4]);
        let near = arm([44.0, 3.6, 13.0], [-0.95, -0.10, 0.25], [0.02, 0.97, 0.22], el_l, REST);
        match col {
            // back from the table, chin up, eyes round, the near hand gone to her collar
            0 => {
                let p = Pose {
                    yaw: 12.,
                    pitch: -4.,
                    roll: -7.,
                    neck: [-3., -4.],
                    brow_in: [1.4, 1.35],
                    brow_out: [0.9, 0.95],
                    frown: 0.4,
                    lid: [1.50, 1.45],
                    lower: [1.15, 1.1],
                    corner: [-0.8, -0.85],
                    wide: 0.5,
                    jaw: 0.36,
                    press: 0.0,
                    pout: 0.0,
                    flare: 0.9,
                    shoulder: [6.5, 6.5],
                    lean: [-7., 0.],
                    twist: 0.,
                    breath: 1.0,
                    arm: [
                        arm([40.0, 17.5, 4.5], [-0.72, 0.62, -0.30], [0.10, 0.50, 0.85], el_l, RELAX),
                        arm([26.0, 5.0, 2.0], [-0.80, -0.16, 0.55], [0.0, 1.0, 0.2], el_r, CLAW),
                    ],
                    ..h
                };
                a.settle(&p, 1, None, 0.0, 0.5)
            }
            // over her glasses, one brow up, mouth to one side, pencil lifted off the page
            1 => Pose {
                yaw: 0.,
                pitch: 10.,
                roll: 15.,
                neck: [7., 7.],
                brow_in: [0.9, -0.9],
                brow_out: [1.9, -0.7],
                frown: 0.5,
                lid: [0.98, 0.46],
                lower: [0.75, 0.42],
                corner: [0.7, -0.95],
                wide: -0.5,
                press: 0.5,
                pout: 0.7,
                shoulder: [0.0, 1.5],
                arm: [near, arm([27.5, 9.0, 3.0], [-0.70, 0.35, 0.50], [0.25, 0.55, -0.75], el_r, PENCIL)],
                ..h
            },
            // still: level, upright, one hand over the other
            2 => {
                let p = Pose {
                    yaw: -2.,
                    pitch: 4.,
                    roll: 0.,
                    neck: [4., 0.],
                    brow_in: [0.1, 0.1],
                    brow_out: [0.1, 0.1],
                    frown: 0.0,
                    lid: [0.80, 0.80],
                    lower: [0.75, 0.75],
                    corner: [0.12, 0.12],
                    wide: 0.0,
                    press: 0.0,
                    pout: 0.0,
                    arm: [
                        arm([40.0, 6.0, 9.0], [-0.93, -0.14, 0.20], [0.0, 1.0, 0.2], el_l, DRAPE),
                        arm([26.0, 3.8, 1.5], [-0.42, -0.06, 0.90], [0.0, 1.0, 0.1], el_r, RELAX),
                    ],
                    ..h
                };
                let p = a.settle(&p, 1, None, 0.0, 0.0);
                a.settle(&p, 0, Some(1), 0.0, 0.0)
            }
            // comes over the table: brows on the lids, lips gone, a fist beside a flat hand
            3 => {
                let p = Pose {
                    yaw: -4.,
                    pitch: 2.,
                    roll: 2.,
                    neck: [17., 0.],
                    brow_in: [-1.5, -1.45],
                    brow_out: [0.6, 0.65],
                    frown: 1.4,
                    lid: [0.98, 0.98],
                    lower: [0.5, 0.5],
                    corner: [-1.0, -1.0],
                    wide: 0.2,
                    jaw: 0.0,
                    press: 1.4,
                    upper_lip: 0.5,
                    pout: 0.5,
                    cheek: 0.3,
                    flare: 1.5,
                    shoulder: [3.5, 3.5],
                    lean: [12., 0.],
                    twist: 0.,
                    breath: 0.9,
                    arm: [
                        arm([42.0, 4.8, 13.0], [-0.95, -0.02, 0.20], [0.05, 0.75, 0.62], el_l, FIST),
                        arm([25.0, 4.2, 4.0], [-0.80, -0.10, 0.55], [0.0, 1.0, 0.1], el_r, FLAT),
                    ],
                    ..h
                };
                a.settle(&p, 1, None, 0.0, 0.0)
            }
            // eyes shut behind the glasses, brow broken, the hands holding each other
            4 => {
                let p = Pose {
                    yaw: 0.,
                    pitch: 13.,
                    roll: 13.,
                    neck: [15., 7.],
                    brow_in: [1.6, 1.5],
                    brow_out: [-0.8, -0.8],
                    frown: 0.8,
                    lid: [-0.45, -0.45],
                    lower: [0.55, 0.5],
                    corner: [-1.35, -1.25],
                    wide: 0.2,
                    jaw: 0.06,
                    press: 0.0,
                    pout: 1.1,
                    cheek: 0.5,
                    flare: 0.3,
                    shoulder: [-1.0, 0.0],
                    lean: [8., 0.],
                    twist: 0.,
                    breath: -0.3,
                    arm: [
                        arm([38.5, 6.6, 10.0], [-0.92, -0.14, 0.24], [0.0, 1.0, 0.2], el_l, GRIPPING),
                        arm([25.0, 4.4, 2.0], [-0.30, -0.04, 0.95], [-0.5, 0.8, 0.1], el_r, FIST),
                    ],
                    ..h
                };
                a.settle(&p, 0, Some(1), 0.0, 0.2)
            }
            // leans back, lids nearly down, a breath let out through the mouth, palms up
            _ => {
                let p = Pose {
                    yaw: 2.,
                    pitch: -11.,
                    roll: -5.,
                    neck: [0., -3.],
                    brow_in: [0.5, 0.5],
                    brow_out: [0.6, 0.6],
                    frown: 0.0,
                    lid: [-0.02, 0.0],
                    lower: [0.45, 0.45],
                    corner: [0.30, 0.25],
                    wide: -0.1,
                    jaw: 0.30,
                    press: 0.0,
                    pout: 0.1,
                    cheek: 0.2,
                    flare: 0.2,
                    shoulder: [-3.0, -3.0],
                    lean: [-5., 0.],
                    twist: 0.,
                    breath: 0.9,
                    arm: [near, arm([26.5, 4.2, 1.0], [-0.72, -0.10, 0.66], [0.0, 1.0, 0.1], el_r, FLAT)],
                    ..h
                };
                let p = a.settle(&p, 0, None, 0.0, 0.0);
                a.settle(&p, 1, None, 0.0, 0.0)
            }
        }
    }
}
pub fn motion(who: usize, col: usize) -> Pose {
    let (up, l, r) = if who == 0 {
        (
            24.,
            arm([11.5, 4.2, 23.0], [-0.45, -0.12, 0.88], [0.15, 1.0, 0.15], RELAX),
            arm([-11.0, 4.2, 22.0], [0.45, -0.12, 0.88], [-0.15, 1.0, 0.15], RELAX),
        )
    } else {
        (
            6.,
            arm([10.5, 4.0, 18.0], [-0.4, -0.12, 0.9], [0.15, 1.0, 0.15], RELAX),
            arm([-8.5, 4.0, 19.0], [0.35, -0.12, 0.9], [-0.15, 1.0, 0.15], RELAX),
        )
    };
    let n = Pose { neck: [up, 0.], lid: [0.75, 0.75], lower: [0.7, 0.7], arm: [l, r], ..NEUTRAL };
    match col {
        0 => Pose { yaw: 35., gaze: [8., 0.], ..n },
        1 => Pose { yaw: -35., gaze: [-8., 0.], ..n },
        2 => Pose { pitch: 24., gaze: [0., -6.], ..n },
        3 => Pose { lid: [-0.55, -0.55], ..n },
        4 => Pose { jaw: 0.85, upper_lip: 0.15, brow_out: [0.3, 0.3], ..n },
        _ => Pose { shoulder: [8., 2.], lean: [10., 6.], breath: 1.0, roll: -12., ..n },
    }
}
