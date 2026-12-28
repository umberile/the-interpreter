//! The face rig: every expression control is a displacement of the carved skin, baked once
//! per vertex as a morph target together with the change of normal it causes.
use crate::head::*;
use crate::mesh::*;
use crate::sdf::*;
use glam::Vec3;

#[rustfmt::skip]
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(usize)]
pub enum S {
    Closed, BrowInL, BrowInR, BrowOutL, BrowOutR, FrownL, FrownR, UpL, UpR, DnL, DnR,
    Wide, Narrow, Press, Sneer, Chin, CheekL, CheekR, Jaw, Nostril,
}
pub const NS: usize = 20;
/// Full opening of the jaw in degrees at weight 1.
pub const JAW_DEG: f32 = 19.0;

fn side(x: f32, left: bool) -> f32 {
    if left { smoothstep(-0.7, 0.7, x) } else { smoothstep(0.7, -0.7, x) }
}
fn groove(d: f32, w: f32) -> f32 {
    (-(d / w) * (d / w)).exp()
}

fn disp(who: Who, s: S, p: Vec3, n: Vec3) -> Vec3 {
    use S::*;
    let m = marks(who);
    let q = mirror(p);
    let sx = p.x.signum();
    let (ym, gap) = mouth_line(who, p.x);
    let k = if who == Who::Prisoner { 1.0 } else { 0.92 };
    let front = smoothstep(0.5, 4.0, p.z);
    let corner = Vec3::new(m.mouth_w, m.mouth.y - 0.2, m.mouth.z - 1.6);
    let lipz = smoothstep(m.mouth.z - 5.0, m.mouth.z - 2.5, p.z);
    let row = |y: f32, w: f32| groove(p.y - y - 0.22 * (p.x * 0.55).cos() - 0.10 * noise(p * 0.9), w);
    match s {
        Closed => {
            let t = p.y - ym;
            let over = (t.abs() - gap).max(0.0);
            let f = (-(over / 0.85) * (over / 0.85)).exp() * lipz;
            v(0.0, -t.signum() * (gap + 0.015) * f, 0.0)
        }
        BrowInL | BrowInR => {
            let b = m.brow[0] + v(0.5, 0.2, 0.0);
            let f = bump(q, b, v(1.9, 2.1, 3.0)) * side(p.x, s == BrowInL) * front;
            let lines = [2.3f32, 3.5, 4.7].iter().map(|o| row(m.brow[1].y + o, 0.17)).sum::<f32>();
            let fm = bump(q, v(0.8, 5.2, 7.5), v(2.6, 2.6, 5.0)) * side(p.x, s == BrowInL) * front;
            v(-0.12 * sx, 1.02 * k, 0.10) * f - n * 0.20 * lines * fm
        }
        BrowOutL | BrowOutR => {
            let b = m.brow[2] + v(-0.7, 0.3, 0.0);
            let f = bump(q, b, v(2.2, 2.0, 3.6)) * side(p.x, s == BrowOutL);
            let lines = [2.2f32, 3.4].iter().map(|o| row(m.brow[1].y + o, 0.17)).sum::<f32>();
            let fm = bump(q, v(3.8, 5.0, 6.0), v(2.2, 2.4, 5.0)) * side(p.x, s == BrowOutL) * front;
            v(0.08 * sx, 0.90 * k, 0.05) * f - n * 0.16 * lines * fm
        }
        FrownL | FrownR => {
            let b = m.brow[0] * 0.6 + m.brow[1] * 0.4;
            let f = bump(q, b, v(2.6, 1.55, 3.2)) * side(p.x, s == FrownL) * front;
            let line = groove(q.x - 0.62 - 0.12 * (p.y - 2.0), 0.17) * bump(p, v(0.0, m.brow[0].y + 0.7, m.brow[0].z), v(3.0, 1.5, 3.0));
            let line = line * side(p.x, s == FrownL);
            v(-0.50 * sx * smoothstep(0.0, 1.0, q.x), -0.78 * k, 0.22) * f - n * 0.20 * line
        }
        UpL | UpR => {
            let w = side(p.x, s == UpL);
            let f = bump(q, corner + v(0.25, 0.1, 0.0), v(1.6, 1.4, 3.0)) * w * lipz;
            let ch = bump(q, m.cheek + v(-0.2, -0.6, 0.0), v(1.9, 1.7, 3.0)) * w;
            let fold = groove((q - v(0.0, 0.0, 0.0)).x - (m.mouth_w + 0.75 + (m.mouth.y - p.y) * 0.18), 0.24) * bump(q, corner + v(0.8, 0.9, 0.3), v(2.0, 1.9, 3.0)) * w;
            v(0.42 * sx, 0.85 * k, -0.18) * f + v(0.08 * sx, 0.40, 0.18) * ch - n * 0.16 * fold
        }
        DnL | DnR => {
            let w = side(p.x, s == DnL);
            let f = bump(q, corner + v(0.1, -0.2, 0.0), v(1.45, 1.35, 3.0)) * w * lipz;
            let fold = groove(q.x - m.mouth_w - 0.42 - (m.mouth.y - p.y) * 0.05, 0.2) * bump(q, corner + v(0.4, -1.2, 0.2), v(1.6, 1.4, 3.0)) * w;
            v(0.10 * sx, -0.82 * k, -0.06) * f - n * 0.17 * fold
        }
        Wide => {
            let f = bump(q, corner, v(1.9, 1.7, 3.2)) * lipz;
            let c = bump(p, m.mouth, v(2.4, 1.2, 2.5));
            v(0.50 * sx, 0.0, -0.28) * f + v(0.0, 0.0, -0.10) * c
        }
        Narrow => {
            let f = bump(q, corner, v(1.9, 1.5, 3.2)) * lipz;
            let c = bump(p, m.mouth, v(1.9, 1.3, 2.5));
            v(-0.62 * sx, 0.0, 0.22) * f + v(0.0, 0.0, 0.34) * c
        }
        Press => {
            // lips rolled in and clamped, small bulges beside the corners
            let t = p.y - ym;
            let f = bump(p, m.mouth, v(2.7, 0.95, 2.0)) * lipz;
            let b = bump(q, corner + v(0.55, -0.1, 0.0), v(0.65, 0.9, 2.0));
            v(0.0, -t * 0.38, -0.30) * f + n * 0.14 * b
        }
        Sneer => {
            let up = smoothstep(ym - 0.02, ym + 0.25, p.y);
            let f = bump(q, v(1.3, m.mouth.y + 1.1, m.mouth.z), v(1.7, 1.5, 2.6)) * up * lipz;
            let nl = [m.nose.y + 2.6, m.nose.y + 3.2].iter().map(|y| groove(p.y - y, 0.14)).sum::<f32>() * bump(q, v(0.9, m.nose.y + 3.0, m.nose.z - 2.6), v(1.4, 1.4, 2.5));
            v(0.10 * sx, 0.50 * k, 0.02) * f - n * 0.09 * nl
        }
        Chin => {
            // chin boss pushes up, lower lip follows, dimples appear
            let f = bump(p, m.chin + v(0.0, 1.0, 0.0), v(2.2, 1.7, 2.8));
            let l = bump(p, m.mouth + v(0.0, -0.7, 0.0), v(2.0, 0.8, 2.0)) * smoothstep(ym + 0.05, ym - 0.15, p.y);
            let dim = (noise(p * 2.6 + Vec3::splat(4.0))).min(0.0) * bump(p, m.chin + v(0.0, 0.6, 0.4), v(1.7, 1.3, 2.0));
            v(0.0, 0.42, 0.10) * f + v(0.0, 0.16, 0.26) * l + n * 0.26 * dim
        }
        CheekL | CheekR => {
            let w = side(p.x, s == CheekL);
            let f = bump(q, m.cheek + v(-0.2, 0.7, 0.0), v(2.3, 1.35, 3.0)) * w;
            let a = (q - m.eye - v(m.eye_r + 0.5, 0.0, 0.0)).truncate();
            let ray = (a.y.atan2(a.x) * 7.0).cos().max(0.0).powi(4) * bump(q, m.eye + v(m.eye_r + 1.6, 0.1, -1.4), v(1.0, 1.3, 2.0)) * w;
            v(0.0, 0.55 * k, 0.16) * f - n * 0.10 * ray
        }
        Jaw => {
            let ax = q.x;
            let inside = smoothstep(m.mouth_w + 0.1, m.mouth_w - 0.25, ax) * lipz;
            let wide = 0.05 + 2.6 * smoothstep(m.mouth_w - 0.3, m.mouth_w + 2.2, ax) + 1.2 * (1.0 - lipz);
            let line = mix(ym - 0.8 * smoothstep(m.mouth_w, m.jaw.x, ax), ym, inside);
            let mut w = smoothstep(line + wide, line - wide, p.y);
            let back = smoothstep(m.jaw.z - 1.5, m.jaw.z + 2.5, p.z + 0.35 * (p.y - m.jaw.y));
            w *= back * smoothstep(m.chin.y - 4.5, m.chin.y - 1.0, p.y + 0.55 * (p.z - 4.0).min(3.0));
            let a = deg(JAW_DEG) * w;
            let r = p - v(p.x, m.jaw.y, m.jaw.z);
            rot_x(r, a) - r
        }
        Nostril => {
            let f = bump(q, v(1.35, m.nose.y - 0.4, m.nose.z - 2.2), v(0.8, 0.8, 1.3));
            v(0.24 * sx, 0.10, 0.0) * f
        }
    }
}

pub const ALL: [S; NS] = {
    use S::*;
    [Closed, BrowInL, BrowInR, BrowOutL, BrowOutR, FrownL, FrownR, UpL, UpR, DnL, DnR, Wide, Narrow, Press, Sneer, Chin, CheekL, CheekR, Jaw, Nostril]
};

pub fn shapes(who: Who, m: &Mesh) -> Vec<Vec<(Vec3, Vec3)>> {
    let base: Vec<Vec3> = m.v.iter().map(|v| v.pos).collect();
    ALL.iter()
        .map(|s| {
            let d = par_map(base.len(), |i| disp(who, *s, base[i], m.v[i].nrm));
            let moved: Vec<Vec3> = base.iter().zip(&d).map(|(p, d)| *p + *d).collect();
            let n = normals_of(&moved, &m.idx);
            d.into_iter().zip(n).enumerate().map(|(i, (d, n))| if d.length_squared() < 1e-8 { (Vec3::ZERO, Vec3::ZERO) } else { (d, n - m.v[i].nrm) }).collect()
        })
        .collect()
}
