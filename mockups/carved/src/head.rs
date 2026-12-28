//! The two heads, sculpted as distance fields. Head space: cm, y = 0 on the eye line,
//! z = 0 through the ears, +z out of the face, +x the character's own left.
use crate::mesh::*;
use crate::sdf::*;
use glam::{Vec3, vec3};

#[derive(Clone, Copy, PartialEq)]
pub enum Who {
    Prisoner,
    Inspector,
}
use Who::*;

/// Landmarks that sculpt, paint and face rig all agree on (right-hand values, mirror x).
#[derive(Clone, Copy)]
pub struct Marks {
    pub eye: Vec3,
    pub eye_r: f32,
    pub mouth: Vec3,
    pub mouth_w: f32,
    pub brow: [Vec3; 3],
    pub chin: Vec3,
    pub nose: Vec3,
    pub jaw: Vec3,
    pub cheek: Vec3,
}
pub fn marks(w: Who) -> Marks {
    match w {
        Prisoner => Marks {
            eye: v(3.25, 0.0, 6.55),
            eye_r: 1.40,
            mouth: v(0.0, -6.95, 9.3),
            mouth_w: 2.85,
            brow: [v(1.0, 1.75, 9.5), v(3.1, 2.15, 9.3), v(5.6, 1.3, 7.3)],
            chin: v(0.0, -11.0, 8.6),
            nose: v(0.0, -3.9, 11.3),
            jaw: v(6.6, -1.8, 0.8),
            cheek: v(4.6, -2.9, 8.0),
        },
        Inspector => Marks {
            eye: v(2.95, 0.0, 6.3),
            eye_r: 1.34,
            mouth: v(0.0, -7.75, 8.3),
            mouth_w: 2.3,
            brow: [v(1.0, 1.9, 8.6), v(2.9, 2.75, 8.3), v(5.0, 1.9, 6.4)],
            chin: v(0.0, -11.8, 7.8),
            nose: v(0.0, -4.5, 10.8),
            jaw: v(5.4, -1.8, 0.8),
            cheek: v(4.0, -2.9, 7.0),
        },
    }
}

/// Mouth line height at x (closed), and half gap of the parted neutral sculpt.
pub fn mouth_line(w: Who, x: f32) -> (f32, f32) {
    let m = marks(w);
    let t = (x / m.mouth_w).abs();
    let (dip, drop, gap) = match w {
        Prisoner => (0.10, 0.22, 0.17),
        Inspector => (0.05, 0.10, 0.13),
    };
    let y = m.mouth.y + dip * (1.0 - (t * 2.2 - 1.0).powi(2)).max(-0.4) * 0.6 - drop * t.powi(3);
    (y, gap * (1.0 - t.powi(2)).max(0.0).sqrt())
}

#[derive(Clone, Copy)]
pub struct Ev {
    pub d: f32,
    pub skin: f32,
    pub hair: f32,
    pub brow: f32,
    pub lip: f32,
    pub ear: f32,
    pub nose: f32,
}

/// Piecewise smooth curve through (x, y) knots.
fn curve(x: f32, k: &[(f32, f32)]) -> f32 {
    if x <= k[0].0 {
        return k[0].1;
    }
    for w in k.windows(2) {
        if x <= w[1].0 {
            return mix(w[0].1, w[1].1, smoothstep(w[0].0, w[1].0, x));
        }
    }
    k[k.len() - 1].1
}

fn ear(q: Vec3, s: f32) -> f32 {
    // q: x forward, y up, z outward
    let q = q / s;
    let mut d = ellipsoid(q - v(-0.25, 0.3, 0.12), v(2.0, 3.05, 0.55));
    let helix = [
        (v(0.7, -0.5, 0.25), 0.22),
        (v(1.35, 0.7, 0.45), 0.30),
        (v(1.25, 2.1, 0.55), 0.33),
        (v(0.2, 3.0, 0.62), 0.36),
        (v(-1.25, 2.6, 0.70), 0.38),
        (v(-2.0, 1.1, 0.72), 0.36),
        (v(-1.85, -0.6, 0.66), 0.32),
        (v(-1.15, -2.0, 0.5), 0.34),
    ];
    d = smin(d, chain(q, &helix), 0.55);
    let anti = [(v(0.45, 1.75, 0.40), 0.20), (v(-0.65, 1.05, 0.52), 0.28), (v(-0.95, -0.4, 0.55), 0.30), (v(-0.35, -1.6, 0.50), 0.30), (v(0.45, -1.75, 0.5), 0.26)];
    d = smin(d, chain(q, &anti), 0.40);
    d = smin(d, ellipsoid(q - v(0.15, -2.65, 0.30), v(0.85, 0.95, 0.42)), 0.4);
    d = smax(d, -ellipsoid(q - v(0.25, -0.55, 0.75), v(0.85, 1.25, 0.95)), 0.22);
    d = smax(d, -ellipsoid(q - v(0.35, 0.95, 0.75), v(0.75, 0.40, 0.55)), 0.2);
    d = smin(d, ellipsoid(q - v(1.15, -0.65, 0.42), v(0.36, 0.55, 0.42)), 0.2);
    // roots the ear into the head
    d = smin(d, ellipsoid(q - v(0.7, 0.0, -0.7), v(1.0, 2.0, 0.7)), 0.5);
    d * s
}

fn vesica(x: f32, y: f32, w: f32, up: f32, dn: f32) -> f32 {
    // almond with half width w, heights up and dn
    let h = if y > 0.0 { up } else { dn };
    let r = (w * w + h * h) / (2.0 * h);
    let c = if y > 0.0 { h - r } else { r - h };
    (x * x + (y - c) * (y - c)).sqrt() - r
}

/// A nose cut from planes: ridge, two flanks, underside. `ridge` lists (y, z, side shift, ridge half width).
fn nose(p: Vec3, ridge: &[[f32; 4]], flank: f32, spread: f32, under: Vec3, un: Vec3) -> f32 {
    let mut k = [0f32; 4];
    let y = p.y;
    let last = ridge[ridge.len() - 1];
    if y >= ridge[0][0] {
        k = ridge[0];
    } else if y <= last[0] {
        k = last;
    } else {
        for w in ridge.windows(2) {
            if y <= w[0][0] && y >= w[1][0] {
                let t = (w[0][0] - y) / (w[0][0] - w[1][0]);
                // half linear, half eased: keeps the planes but rounds the kink
                let t = mix(t, smoothstep(0.0, 1.0, t), 0.5);
                for i in 0..4 {
                    k[i] = mix(w[0][i], w[1][i], t);
                }
            }
        }
    }
    let (s, c) = deg(flank).sin_cos();
    let front = (p.z - k[1]) * 0.86;
    let x = (p.x - k[2]).abs() - k[3];
    let side = smax(x * c + (p.z - k[1]) * s, x - spread, 0.8);
    let mut d = smax(front, side, 0.30);
    d = smax(d, plane(p, under, un), 0.40);
    d = smax(d, (p.y - ridge[0][0]) * 0.8, 1.2);
    d.max(5.0 - p.z)
}

/// Teeth as one carved bar with notches, and a tongue behind the lower row. In head space;
/// the upper row stays with the head, the lower one goes with the jaw bone.
pub fn teeth(who: Who, up: bool) -> Mesh {
    let m = marks(who);
    let w = m.mouth_w * 0.78;
    let f = move |p: Vec3| {
        let q = p - v(0.0, m.mouth.y, m.mouth.z - 1.15 - 0.13 * p.x * p.x);
        let (lo, hi) = if up { (-0.13 + 0.02 * p.x * p.x, 0.75) } else { (-0.95, -0.24 - 0.02 * p.x * p.x) };
        let k = if up { 0.62 } else { 0.48 };
        let notch = 0.10 * (1.0 - ((p.x / k).rem_euclid(1.0) - 0.5).abs() * 2.0).powi(6);
        let bar = smax(smax(q.z.abs() - 0.26 + notch, (q.y - hi).max(lo + notch * 0.7 - q.y), 0.10), p.x.abs() - w, 0.1);
        if up { bar } else { bar.min(ellipsoid(q - v(0.0, -0.75, -1.35), v(w * 0.72, 0.52, 1.25))) }
    };
    let c = m.mouth;
    let mut o = extract(f, c - v(3.2, 1.8, 5.0), c + v(3.2, 1.4, 1.0), 0.085);
    o.bake_ao(f, 0.8);
    for vt in &mut o.v {
        let q = vt.pos - v(0.0, m.mouth.y, m.mouth.z - 1.15 - 0.13 * vt.pos.x * vt.pos.x);
        vt.mat = 14;
        vt.rough = 0.4;
        let gum = smoothstep(0.42, 0.62, q.y.abs());
        let back = smoothstep(-0.25, -0.40, q.z);
        let bone = if who == Prisoner { v(0.33, 0.25, 0.155) } else { v(0.42, 0.35, 0.25) };
        vt.col = mix3(mix3(bone, v(0.20, 0.055, 0.045), gum), v(0.24, 0.065, 0.055), back);
        // the lips shade the row, more towards the corners
        vt.ao *= 0.80 * smoothstep(w * 1.15, w * 0.4, vt.pos.x.abs()) + 0.08;
    }
    o
}

pub struct Sculpt {
    pub who: Who,
    /// where the neck meets the chest, in head space
    pub neck: Vec3,
}

impl Sculpt {
    pub fn eval(&self, p: Vec3) -> Ev {
        match self.who {
            Prisoner => self.prisoner(p),
            Inspector => self.inspector(p),
        }
    }

    fn eye_and_mouth(&self, mut d: f32, p: Vec3, q: Vec3, open: (f32, f32, f32), ring: f32) -> f32 {
        let m = marks(self.who);
        let e = q - m.eye;
        let r = m.eye_r;
        // skin ring round the eyeball, then the almond opening the lids slide in
        let tilt = rot_z(e, if self.who == Prisoner { 0.05 } else { -0.05 });
        let sh = ellipsoid(e, v(r + ring + 0.12, r + ring, r + ring));
        d = smin(d, sh, 0.55);
        let al = vesica(tilt.x, tilt.y, r * open.0, r * open.1, r * open.2);
        d = smax(d, -smax(al, -e.z + 0.2, 0.1), 0.16);
        d = smax(d, -sphere(e, r + 0.22), 0.05);
        // tear duct corner
        let td = capsule(e, v(-r * 0.92, -0.10, r * 0.55), v(-r * open.0 - 0.18, -0.22, r * 0.62), 0.13);
        d = smax(d, -td, 0.12);
        // mouth slit and cavity
        let (ym, gap) = mouth_line(self.who, p.x);
        let ax = p.x.abs();
        let slit = ((p.y - ym).abs() - gap).max(ax - m.mouth_w).max(m.mouth.z - 3.4 - p.z);
        d = smax(d, -slit, 0.09);
        d = smax(d, -ellipsoid(p - v(0.0, m.mouth.y - 0.1, m.mouth.z - 3.1), v(m.mouth_w * 0.86, 1.25, 2.1)), 0.15);
        d
    }

    fn neck(&self, p: Vec3, q: Vec3, r0: f32, r1: f32, cord: f32) -> f32 {
        let n = self.neck;
        let top = v(0.0, -4.0, -2.2);
        let mut d = cone(p, top, n + (n - top).normalize() * 3.0, r0, r1);
        let front = v(1.1, n.y + 1.0, n.z + r1 * 0.93);
        d = smin(d, cone(q, v(r0 * 0.93, -5.2, -1.6), front, cord, cord * 0.75), 0.7);
        d = smax(d, -ellipsoid(p - v(0.0, n.y + 0.6, n.z + r1 + 0.8), v(1.0, 1.6, 1.3)), 0.8);
        d
    }

    fn prisoner(&self, p0: Vec3) -> Ev {
        // nothing about this face is quite symmetrical: broken nose, heavier right side
        let mut p = p0;
        p.x += 0.10 * smoothstep(-2.0, -11.0, p.y);
        p.y += 0.018 * p.x * smoothstep(4.0, -2.0, p.y);
        let q = mirror(p);
        let m = marks(Prisoner);
        // big masses
        let mut cr = ellipsoid(p - v(0.0, 2.8, -1.2), v(7.9, 7.9, 9.3));
        cr = smin(cr, ellipsoid(p - v(0.0, 3.2, 2.6), v(6.8, 5.4, 6.3)), 1.5);
        // flat planes of the skull: temples, brow slope, crown
        cr = smax(cr, plane(q, v(6.6, 3.0, 3.6), v(0.90, 0.16, 0.42)), 0.7);
        cr = smax(cr, plane(p, v(0.0, 6.0, 7.6), v(0.0, 0.50, 0.86)), 0.8);
        cr = smax(cr, plane(p, v(0.0, 10.2, 0.0), v(0.0, 1.0, 0.10)), 1.8);
        let skull = cr;
        let mut d = smin(cr, ellipsoid(p - v(0.0, -4.8, 2.6), v(6.3, 7.6, 5.9)), 1.4);
        let jaw = [(v(6.6, -1.6, 0.3), 1.5), (v(6.45, -7.5, 0.9), 2.1), (v(4.6, -10.2, 4.8), 2.0), (v(1.7, -11.4, 6.9), 1.75)];
        d = smin(d, chain(q, &jaw), 1.5);
        d = smin(d, rbox(p - v(0.0, -10.8, 6.6), v(2.7, 1.7, 2.2), 1.2), 1.1);
        d = smin(d, ellipsoid(p - v(0.0, -3.0, 2.9), v(6.7, 5.4, 5.5)), 1.4);
        // cheekbone and brow shelf
        let zyg = [(v(2.7, -2.9, 7.9), 1.0), (v(5.0, -2.2, 6.9), 1.25), (v(6.9, -1.0, 3.9), 1.05), (v(7.5, -0.4, 0.8), 0.8)];
        d = smin(d, chain(q, &zyg), 2.0);
        let brow = [(v(0.0, 1.75, 8.3), 1.05), (v(1.6, 1.9, 8.55), 1.1), (v(3.6, 2.15, 8.05), 1.15), (v(5.6, 1.5, 6.3), 1.05), (v(6.7, 0.0, 4.4), 0.8)];
        d = smin(d, chain(q, &brow), 1.6);
        d = smin(d, ellipsoid(q - v(5.6, -0.2, 4.6), v(1.7, 2.2, 2.6)), 1.0);
        // planes: front of cheek, side of cheek hollow, jaw side
        d = smax(d, -ellipsoid(q - v(7.0, -5.6, 6.6), v(2.6, 3.4, 2.9)), 1.5);
        d = smax(d, plane(q, v(7.05, -7.0, 1.0), v(0.96, -0.20, 0.10)), 0.8);
        d = smax(d, plane(q, v(5.4, -9.4, 5.5), v(0.66, -0.42, 0.62)), 0.6);
        d = smax(d, plane(p, v(0.0, -12.7, 6.0), v(0.0, -1.0, -0.12)), 0.6);
        // muzzle
        d = smin(d, ellipsoid(p - v(0.0, -6.9, 5.9), v(3.7, 3.2, 3.5)), 1.1);
        // eye basins, cut in from the front
        d = smax(d, -ellipsoid(q - v(3.2, -0.50, 9.1), v(2.45, 1.45, 2.1)), 0.9);
        d = smax(d, -ellipsoid(q - v(1.5, 0.0, 9.2), v(1.0, 1.1, 1.1)), 0.6);
        // nose: broken once, set badly
        let ridge = [[1.6, 8.75, 0.0, 0.72], [0.2, 9.20, 0.10, 0.62], [-1.2, 10.65, 0.50, 0.84], [-2.8, 10.95, 0.28, 0.70], [-4.2, 11.25, -0.05, 0.82]];
        let mut ns = nose(p, &ridge, 34.0, 1.58, v(0.0, -4.95, 10.6), v(0.0, -0.95, 0.15));
        ns = smin(ns, ellipsoid(p - v(-0.12, -4.0, 10.45), v(1.38, 1.06, 1.12)), 0.45);
        ns = smin(ns, ellipsoid(q - v(1.62, -4.32, 9.15), v(0.88, 0.90, 1.35)), 0.40);
        d = smin(d, ns, 0.75);
        d = smax(d, -ellipsoid(q - v(0.93, -5.05, 9.8), v(0.50, 0.62, 0.78)), 0.2);
        // hooded lid mass and bag under the eye
        d = smin(d, chain(q, &[(v(1.9, 1.25, 8.2), 0.45), (v(3.5, 1.32, 8.1), 0.55), (v(5.2, 0.55, 6.9), 0.55)]), 0.5);
        d = smin(d, chain(q, &[(v(1.9, -1.25, 7.8), 0.25), (v(3.3, -1.75, 8.0), 0.40), (v(4.9, -1.15, 7.2), 0.30)]), 0.45);
        // folds from nose to mouth corner
        let fold = chain(q, &[(v(2.35, -4.0, 9.35), 0.10), (v(3.35, -5.9, 8.75), 0.16), (v(3.75, -7.7, 7.9), 0.12)]);
        d = smax(d, -fold, 0.55);
        // lips
        let lu = [(v(0.0, -6.62, 9.12), 0.40), (v(0.7, -6.5, 9.12), 0.45), (v(1.8, -6.7, 8.72), 0.34), (v(2.9, -7.15, 7.95), 0.12)];
        let ll = [(v(0.0, -7.55, 9.05), 0.52), (v(1.1, -7.5, 8.92), 0.48), (v(2.0, -7.3, 8.55), 0.32), (v(2.85, -7.2, 7.95), 0.12)];
        let lip = chain(q, &lu).min(chain(q, &ll));
        d = smin(d, lip, 0.32);
        d = smax(d, -capsule(p, v(0.0, -5.3, 9.65), v(0.0, -6.1, 9.6), 0.20), 0.4);
        d = smax(d, -capsule(q, v(0.0, -8.75, 9.35), v(1.5, -8.7, 9.0), 0.30), 0.7);
        d = smax(d, -capsule(p, v(0.0, -10.6, 9.0), v(0.0, -11.9, 8.9), 0.08), 0.35);
        d = smin(d, self.neck(p, q, 5.4, 5.75, 1.35), 1.0);
        let n = self.neck;
        d = smin(d, ellipsoid(p - mix3(v(0.0, -9.5, 2.8), n + v(0.0, 0.0, 6.2), 0.55), v(1.0, 1.4, 1.1)), 1.0);
        let bare = d;
        let mut e = q - v(7.55, -0.7, -0.5);
        e = rot_y(e, -0.42);
        e = rot_x(e, 0.16);
        let er = ear(v(e.z, e.y, e.x), 1.12);
        d = smin(d, er, 0.35);
        d = self.eye_and_mouth(d, p, q, (1.08, 0.70, 0.60), 0.42);
        // cropped hair: a thin cap with a cut edge
        let phi = q.x.atan2(p.z + 1.0).to_degrees();
        let hl = curve(phi, &[(0.0, 6.7), (22.0, 7.7), (38.0, 7.4), (52.0, 3.6), (62.0, 2.6), (70.0, -1.4), (82.0, -1.6), (88.0, 2.8), (112.0, 2.0), (124.0, -4.0), (180.0, -5.6)]);
        let edge = (p.y - hl + 0.35 * noise(p * 1.7)) * 0.6;
        let hair = smax(smin(skull, bare + 0.1, 0.4) - 0.34, -edge, 0.30);
        // brows: carved tufts
        let bt = [(v(1.15, 1.55, 9.45), 0.42), (v(2.7, 2.10, 9.45), 0.55), (v(4.4, 2.0, 8.75), 0.52), (v(6.0, 1.05, 7.35), 0.34)];
        let (bd, t) = chain_t(q * v(1.0, 1.0, 1.0), &bt);
        let along = (q.x * 0.35 - q.y * 1.0 + t * 0.55) * 7.0 + noise(q * 1.2) * 1.4;
        let strokes = along.sin() * 0.050 + (along * 2.7 + 1.0).sin() * 0.022 + noise(q * 2.2) * 0.05;
        let brow = bd + strokes + 0.12;
        let skin = d;
        let mut all = smin(d, hair, 0.08);
        all = smin(all, brow, 0.10);
        let _ = m;
        Ev { d: all, skin, hair, brow, lip, ear: er, nose: ns }
    }

    fn inspector(&self, p0: Vec3) -> Ev {
        let mut p = p0;
        p.x -= 0.08 * smoothstep(-2.0, -11.0, p.y);
        p.y -= 0.014 * p.x * smoothstep(4.0, -2.0, p.y);
        let q = mirror(p);
        let mut cr = ellipsoid(p - v(0.0, 3.8, -1.2), v(6.7, 8.0, 8.6));
        cr = smin(cr, ellipsoid(p - v(0.0, 4.0, 2.2), v(5.7, 6.0, 5.7)), 1.5);
        cr = smax(cr, plane(q, v(5.5, 3.0, 3.4), v(0.88, 0.10, 0.46)), 0.7);
        cr = smax(cr, plane(p, v(0.0, 6.0, 7.0), v(0.0, 0.42, 0.90)), 0.8);
        let skull = cr;
        let mut d = smin(cr, ellipsoid(p - v(0.0, -4.8, 2.4), v(4.7, 7.5, 5.3)), 1.3);
        let jaw = [(v(5.2, -1.6, 0.3), 1.2), (v(4.65, -6.6, 0.9), 1.45), (v(2.9, -10.2, 4.7), 1.25), (v(0.75, -11.9, 6.3), 1.15)];
        d = smin(d, chain(q, &jaw), 1.2);
        d = smin(d, rbox(p - v(0.0, -11.7, 6.2), v(1.35, 1.3, 1.65), 0.85), 0.9);
        d = smin(d, ellipsoid(p - v(0.0, -2.8, 2.3), v(5.45, 5.4, 5.2)), 1.3);
        let zyg = [(v(2.3, -3.0, 6.9), 0.8), (v(4.3, -2.3, 6.1), 1.1), (v(5.8, -1.2, 3.6), 0.95), (v(6.2, -0.4, 0.8), 0.7)];
        d = smin(d, chain(q, &zyg), 1.7);
        let brow = [(v(0.0, 1.7, 7.45), 0.85), (v(1.4, 1.95, 7.6), 0.85), (v(3.1, 2.3, 7.2), 0.90), (v(4.9, 1.7, 5.6), 0.85), (v(5.7, 0.2, 4.0), 0.7)];
        d = smin(d, chain(q, &brow), 1.4);
        d = smin(d, ellipsoid(q - v(4.6, 0.0, 3.8), v(1.6, 2.4, 2.6)), 1.0);
        // hollow cheeks: the shape that makes her
        d = smax(d, -ellipsoid(q - v(5.9, -6.0, 6.0), v(2.6, 3.7, 2.7)), 1.3);
        d = smax(d, plane(q, v(5.0, -7.0, 1.0), v(0.94, -0.26, 0.14)), 0.6);
        d = smax(d, plane(q, v(3.5, -9.8, 5.4), v(0.72, -0.34, 0.58)), 0.5);
        d = smax(d, plane(p, v(0.0, -13.3, 6.0), v(0.0, -1.0, -0.10)), 0.5);
        d = smin(d, ellipsoid(p - v(0.0, -7.6, 5.1), v(2.9, 3.1, 3.2)), 1.0);
        d = smax(d, -ellipsoid(q - v(2.95, -0.5, 8.5), v(2.1, 1.5, 1.8)), 0.8);
        d = smax(d, -ellipsoid(q - v(1.3, 0.0, 8.3), v(0.85, 1.2, 1.0)), 0.5);
        // long narrow nose with a high bridge
        let ridge = [[1.8, 7.75, 0.0, 0.42], [0.3, 8.25, 0.0, 0.32], [-1.4, 9.55, 0.05, 0.38], [-3.4, 10.45, 0.06, 0.30], [-4.7, 10.85, 0.0, 0.38]];
        let mut ns = nose(p, &ridge, 26.0, 0.95, v(0.0, -5.25, 10.0), v(0.0, -0.97, 0.02));
        ns = smin(ns, ellipsoid(p - v(0.0, -4.55, 10.15), v(0.74, 0.78, 0.86)), 0.35);
        ns = smin(ns, ellipsoid(q - v(0.98, -4.75, 8.85), v(0.55, 0.64, 1.10)), 0.30);
        d = smin(d, ns, 0.6);
        d = smax(d, -ellipsoid(q - v(0.52, -5.30, 9.3), v(0.28, 0.5, 0.62)), 0.15);
        d = smin(d, chain(q, &[(v(1.6, 1.25, 7.4), 0.35), (v(3.1, 1.42, 7.45), 0.42), (v(4.7, 0.6, 6.2), 0.40)]), 0.45);
        d = smin(d, chain(q, &[(v(1.7, -1.2, 7.1), 0.22), (v(3.0, -1.72, 7.35), 0.36), (v(4.4, -1.15, 6.6), 0.26)]), 0.40);
        d = smax(d, -chain(q, &[(v(1.9, -2.2, 7.9), 0.03), (v(3.1, -2.75, 7.75), 0.07), (v(4.3, -2.3, 7.1), 0.03)]), 0.30);
        let fold = chain(q, &[(v(1.7, -4.4, 8.6), 0.08), (v(2.75, -6.3, 7.9), 0.14), (v(3.0, -8.4, 7.0), 0.10)]);
        d = smax(d, -fold, 0.45);
        d = smax(d, -chain(q, &[(v(2.55, -8.4, 7.45), 0.03), (v(2.45, -10.0, 7.2), 0.08)]), 0.4);
        let lu = [(v(0.0, -7.42, 8.18), 0.26), (v(0.6, -7.32, 8.16), 0.29), (v(1.4, -7.50, 7.80), 0.20), (v(2.3, -7.85, 7.15), 0.07)];
        let ll = [(v(0.0, -8.18, 8.08), 0.36), (v(0.9, -8.14, 7.98), 0.33), (v(1.55, -8.0, 7.65), 0.20), (v(2.25, -7.92, 7.15), 0.07)];
        let lip = chain(q, &lu).min(chain(q, &ll));
        d = smin(d, lip, 0.26);
        d = smax(d, -capsule(p, v(0.0, -6.0, 8.6), v(0.0, -6.8, 8.5), 0.16), 0.35);
        d = smax(d, -capsule(q, v(0.0, -9.3, 8.25), v(1.1, -9.25, 8.0), 0.24), 0.6);
        d = smin(d, self.neck(p, q, 3.75, 4.3, 0.85), 0.9);
        let bare = d;
        let mut e = q - v(6.05, -0.9, -0.3);
        e = rot_y(e, -0.26);
        e = rot_x(e, 0.14);
        let er = ear(v(e.z, e.y, e.x), 0.93);
        d = smin(d, er, 0.3);
        d = self.eye_and_mouth(d, p, q, (1.10, 0.70, 0.56), 0.42);
        // hair drawn back to a knot: grooves converge on the pins
        let knot = v(0.0, 4.2, -10.4);
        let phi = q.x.atan2(p.z + 1.0).to_degrees();
        let hl = curve(phi, &[(0.0, 7.6), (20.0, 8.1), (40.0, 7.2), (55.0, 4.2), (68.0, 1.9), (80.0, 1.2), (95.0, 1.9), (115.0, -0.5), (135.0, -4.6), (180.0, -5.4)]);
        let k = p - knot;
        let az = k.x.atan2(k.y + 0.001);
        let away = k.length();
        let g = az * 9.0 + noise(vec3(az * 3.0, 0.0, away * 0.08)) * 2.2;
        let lock = (g.sin().abs()).powf(0.7);
        let fine = (g * 4.3 + noise(k * 0.5) * 1.5).sin();
        let vol = 0.95 + 0.35 * smoothstep(5.0, 11.0, p.y);
        let swell = vol * smoothstep(-0.2, 2.2, p.y - hl) + 0.22;
        let edge = (p.y - hl) * 0.6;
        let mut hair = smax(smin(skull, bare + 0.15, 0.4) - swell - (lock - 0.5) * 0.30 - fine * 0.04, -edge, 0.22);
        // the knot, coiled
        let kq = p - knot - v(0.0, 0.2, -0.9);
        let sw = kq.x.atan2(kq.y);
        let coil = (sw * 1.0 + kq.truncate().length() * 2.6).sin().abs();
        let bun = ellipsoid(kq, v(3.3, 3.0, 2.3)) - (coil - 0.5) * 0.30 - (sw * 14.0 + kq.z * 2.0).sin() * 0.03;
        hair = smin(hair, bun, 0.35);
        let bt = [(v(1.15, 1.9, 8.35), 0.24), (v(2.6, 2.6, 8.3), 0.30), (v(4.0, 2.55, 7.75), 0.28), (v(5.35, 1.65, 6.5), 0.18)];
        let (bd, t) = chain_t(q, &bt);
        let along = (q.x * 0.35 - q.y * 1.0 + t * 0.45) * 9.0 + noise(q * 1.4) * 1.2;
        let brow = bd + along.sin() * 0.026 + noise(q * 2.4) * 0.03 + 0.04;
        let skin = d;
        let mut all = smin(d, hair, 0.10);
        all = smin(all, brow, 0.12);
        Ev { d: all, skin, hair, brow, lip, ear: er, nose: ns }
    }

    pub fn build(&self, cell: f32) -> Mesh {
        let who = self.who;
        let m = marks(who);
        let hi = v(11.5, 14.5, 13.5);
        let lo = v(-11.5, self.neck.y - 4.0, -16.0);
        let bottom = self.neck.y - 2.0;
        let f = |p: Vec3| self.eval(p).d.max(bottom - p.y);
        let mut mesh = extract(f, lo, hi, cell);
        mesh.bake_ao(f, 1.6);
        let regs: Vec<Ev> = par_map_ev(&mesh, |p| self.eval(p));
        // carve: big calm planes on brow, cheek and skull; small careful cuts near eyes and mouth
        let tool = |p: Vec3, n: Vec3| -> Tool {
            let q = mirror(p);
            let e = self.eval(p);
            if e.hair <= e.d + 0.05 {
                return if who == Prisoner {
                    Tool { size: 0.40, cut: 1.0, dir: v(0.0, 0.4, -1.0), stretch: 1.9, tilt: 0.20, scoop: 0.10, group: 1 }
                } else {
                    Tool { size: 0.42, cut: 0.6, dir: (v(0.0, 4.2, -10.4) - p).normalize(), stretch: 3.6, tilt: 0.05, scoop: 0.0, group: 1 }
                };
            }
            if e.brow < e.skin + 0.02 {
                return Tool { size: 0.2, cut: 0.4, dir: v(1.0, 0.5, -0.4), stretch: 2.5, tilt: 0.1, scoop: 0.0, group: 2 };
            }
            let de = ((q - m.eye) * v(0.85, 1.0, 0.7)).length() - m.eye_r;
            let dm = ((p - m.mouth) * v(0.62, 1.0, 0.7)).length();
            let near = smoothstep(0.5, 2.6, de).min(smoothstep(0.7, 2.6, dm)).min(smoothstep(0.1, 0.6, e.ear));
            let nose = smoothstep(0.0, 1.2, e.nose);
            let base = if who == Prisoner { 1.25 } else { 1.05 };
            let size = mix(0.32, base, near) * mix(0.55, 1.0, nose);
            let side = n.x.abs();
            let dir = mix3(v(p.x.signum() * 0.5, -1.0, 0.0), v(0.25, -1.0, 0.35), side);
            let dir = if p.y > 3.0 { v(1.0, 0.25, 0.0) } else { dir };
            Tool { size, cut: mix(0.6, 1.0, near), dir, stretch: 1.45, tilt: mix(0.03, 0.06, near), scoop: 0.05, group: 0 }
        };
        carve(&mut mesh, tool, if who == Prisoner { 11 } else { 23 });
        mesh.bake_wear(if who == Prisoner { 9.0 } else { 9.0 });
        for (vt, e) in mesh.v.iter_mut().zip(&regs) {
            self.paint(vt, e);
        }
        mesh.morphs = crate::face::shapes(who, &mesh);
        mesh
    }

    fn paint(&self, vt: &mut Vert, e: &Ev) {
        let p = vt.pos;
        let q = mirror(p);
        let m = marks(self.who);
        let who = self.who;
        vt.mat = 1;
        vt.stub = 0.0;
        let n1 = noise(p * 0.55 + Vec3::splat(3.0));
        let n2 = noise(p * 1.9);
        let (base, ruddy, shade, stub) = if who == Prisoner {
            (v(0.425, 0.225, 0.128), v(0.44, 0.145, 0.085), v(0.23, 0.120, 0.085), v(0.100, 0.080, 0.070))
        } else {
            (v(0.60, 0.400, 0.285), v(0.58, 0.270, 0.190), v(0.36, 0.215, 0.180), v(0.60, 0.42, 0.32))
        };
        let mut c = base * (1.0 + 0.10 * n1 + 0.06 * n2);
        let mut rough = 0.62;
        // colour zones of a face: warm nose, cheeks and ears, darker sockets
        let cheek = bump(q, m.cheek + v(0.2, -0.6, 0.0), v(2.4, 1.9, 3.0));
        let nose = bump(p, m.nose, v(1.8, 1.6, 2.4));
        let ears = smoothstep(0.35, -0.1, e.ear);
        c = mix3(c, ruddy, clamp01(cheek * 0.55 + nose * if who == Prisoner { 0.50 } else { 0.70 } + ears * 0.6));
        let sock = bump(q, m.eye + v(-0.2, -0.2, 1.0), v(2.4, 1.7, 2.6));
        c = mix3(c, shade, sock * if who == Prisoner { 0.62 } else { 0.55 });
        if who == Prisoner {
            // several days of beard, dry-brushed over jaw, lip and throat
            let line = curve(q.x, &[(0.0, -5.3), (1.6, -5.4), (3.2, -5.6), (5.0, -4.6), (6.8, -2.0), (8.0, -1.0)]);
            let area = smoothstep(line + 1.0, line - 1.5, p.y + 0.7 * n2 + 0.5 * n1) * smoothstep(-2.6, -0.6, p.z) * smoothstep(-17.0, -13.5, p.y);
            let grey = bump(q, v(1.6, -10.6, 8.0), v(2.2, 1.8, 3.0));
            vt.stub = area * (1.0 - 0.25 * grey) * smoothstep(-0.9, 0.3, noise(p * 0.9) + 0.4);
            c = mix3(c, mix3(stub, v(0.24, 0.22, 0.21), grey * 0.5), area * 0.48);
            rough = mix(rough, 0.8, area);
            // weather: forehead burnt darker below the cap line
            c = mix3(c, ruddy * 0.9, smoothstep(5.4, 2.5, p.y) * smoothstep(1.0, 3.0, p.y) * 0.35);
            // old scar through the left brow and one on the cheek
            let sc = capsule(p, v(4.2, 3.6, 7.9), v(3.7, 0.9, 8.6), 0.0).min(capsule(p, v(-5.8, -3.8, 7.0), v(-4.4, -5.3, 7.6), 0.0));
            c = mix3(c, v(0.66, 0.42, 0.31), smoothstep(0.20, 0.07, sc) * 0.75);
        } else {
            // age spots, fine veins at the nose wings
            let sp = smoothstep(0.42, 0.62, noise(p * 2.3 + Vec3::splat(31.0))) * smoothstep(0.35, 0.6, noise(p * 0.8 + Vec3::splat(5.0)) + 0.45);
            c = mix3(c, v(0.40, 0.23, 0.14), sp * 0.32);
            c = mix3(c, v(0.70, 0.50, 0.39), bump(q, v(4.4, -2.2, 6.8), v(1.4, 0.7, 2.0)) * 0.4);
        }
        // lips
        let lm = smoothstep(0.16, -0.06, e.lip) * smoothstep(0.0, 0.3, m.mouth_w + 0.15 - q.x);
        let lc = if who == Prisoner { v(0.36, 0.125, 0.085) } else { v(0.47, 0.205, 0.165) };
        c = mix3(c, lc, lm * 0.85);
        rough = mix(rough, 0.45, lm);
        // inside of the mouth
        let deep = smoothstep(m.mouth.z - 1.3 - 0.09 * p.x * p.x, m.mouth.z - 2.1 - 0.09 * p.x * p.x, p.z) * smoothstep(1.4, 0.9, (p.y - m.mouth.y).abs()) * smoothstep(m.mouth_w + 0.2, m.mouth_w - 0.3, q.x) * smoothstep(m.mouth.z - 6.0, m.mouth.z - 5.0, p.z);
        c = mix3(c, v(0.10, 0.02, 0.015), deep);
        // rim of the eye opening
        let ed = (q - m.eye).length() - m.eye_r;
        let rim = smoothstep(0.50, 0.22, ed);
        c = mix3(c, shade * v(1.1, 0.7, 0.7), rim * 0.6);
        if e.hair <= e.d + 0.03 {
            vt.mat = 2;
            rough = 0.7;
            c = if who == Prisoner {
                let grey = smoothstep(4.5, -1.0, p.y) * 0.55 + 0.1;
                let s = 0.7 + 0.5 * noise(p * v(5.0, 1.6, 5.0));
                mix3(v(0.060, 0.041, 0.031), v(0.185, 0.165, 0.150), clamp01(grey * s))
            } else {
                let k = p - v(0.0, 4.2, -10.4);
                let az = k.x.atan2(k.y + 0.001);
                let streak = noise(vec3(az * 14.0, 0.0, k.length() * 0.10)) * 0.5 + 0.5;
                mix3(v(0.17, 0.165, 0.165), v(0.52, 0.51, 0.49), streak * 0.9)
            };
        } else if e.brow <= e.skin + 0.035 {
            vt.mat = 2;
            rough = 0.75;
            c = if who == Prisoner { v(0.045, 0.030, 0.022) } else { v(0.22, 0.20, 0.185) } * (1.0 + 0.4 * n2);
        }
        vt.col = c;
        vt.rough = rough;
    }
}

fn par_map_ev(m: &Mesh, f: impl Fn(Vec3) -> Ev + Sync) -> Vec<Ev> {
    par_map(m.v.len(), |i| Some(f(m.v[i].pos))).into_iter().map(|e| e.unwrap()).collect()
}

/// Upper or lower eyelid: a carved shell that turns round the eyeball. The free edge lies on +z.
pub fn lid(who: Who, r: f32, upper: bool) -> Mesh {
    let s = if upper { 1.0 } else { -1.0 };
    let (na, ne) = (56usize, 40usize);
    let mut m = Mesh::default();
    let arch = if upper { 9.0 } else { 5.0 };
    let (thick, shade) = if who == Prisoner { (0.20, v(0.225, 0.095, 0.060)) } else { (0.17, v(0.345, 0.175, 0.128)) };
    // the upper lid closes over the lower one
    let thick = if upper { thick + 0.04 } else { thick * 0.62 };
    for j in 0..=ne {
        for i in 0..=na {
            let a = deg(-88.0 + 176.0 * i as f32 / na as f32);
            let lift = deg(arch) * (1.0 - (a / deg(88.0)).powi(2));
            // rows 0..3 are the thickness of the rim, the rest is the outer face
            let (rad, e) = match j {
                0 => (r + 0.015, 0.012),
                1 => (r + thick * 0.55, -0.010),
                2 => (r + thick * 0.90, 0.004),
                3 => (r + thick, 0.045),
                _ => (r + thick, 0.045 + deg(118.0) * ((j - 3) as f32 / (ne - 3) as f32).powf(1.4)),
            };
            let e = lift + e;
            let p = v(a.sin(), a.cos() * e.sin() * s, a.cos() * e.cos()) * rad;
            let mut vt = Vert { pos: p, ao: 1.0, wear: 0.5, rough: 0.55, mat: 1, wgt: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
            let t = (j as f32 - 3.0).max(0.0) / (ne - 3) as f32;
            vt.col = shade * (1.0 + 0.10 * noise(p * 3.0));
            if j <= 1 {
                vt.col = v(0.42, 0.17, 0.13);
                vt.rough = 0.25;
            } else if upper && t < 0.24 {
                vt.col = mix3(if who == Prisoner { v(0.030, 0.018, 0.014) } else { v(0.075, 0.050, 0.043) }, vt.col, smoothstep(0.09, 0.24, t));
            } else if !upper && t < 0.05 {
                vt.col *= 0.62;
            }
            // creases of a tired lid
            if upper && who == Inspector {
                let cr = ((t * 60.0 + noise(p * 2.0)).sin()).max(0.0) * smoothstep(0.05, 0.2, t);
                vt.col *= 1.0 - 0.25 * cr;
            }
            m.v.push(vt);
        }
    }
    let w = na as u32 + 1;
    for j in 0..ne as u32 {
        for i in 0..na as u32 {
            let a = j * w + i;
            if upper {
                m.idx.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            } else {
                m.idx.extend([a, a + w + 1, a + 1, a, a + w, a + w + 1]);
            }
        }
    }
    m.normals();
    m
}
