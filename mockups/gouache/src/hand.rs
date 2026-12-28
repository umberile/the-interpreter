//! Hands. One open hand is sculpted per character, meshed once, then bent by
//! fifteen joints. Knuckles rise as the joints close. A pose says roughly what
//! the fingers do; `solve` then lets them down until they touch the table, or
//! closes them until they touch the other hand, so nothing is ever cut off or
//! floating. The pencil is fixed first and the fingers are brought to it.
use crate::mesh::{Mesh, vert};
use crate::pal::*;
use crate::sdf::*;
use glam::{Affine3A, Mat3, Quat, Vec3, vec2, vec3, vec4};

/// Joint angles in radians. Fingers run index to little.
#[derive(Clone, Copy, Debug)]
pub struct Fingers {
    /// Per finger: spread, knuckle, middle joint, end joint.
    pub f: [[f32; 4]; 4],
    /// Thumb: swing across the palm, drop out of the palm's plane, middle, end.
    pub t: [f32; 4],
}
impl Fingers {
    pub fn mix(&self, o: &Fingers, k: f32) -> Fingers {
        let mut r = *self;
        for i in 0..4 {
            for j in 0..4 { r.f[i][j] = mix(r.f[i][j], o.f[i][j], k); }
            r.t[i] = mix(r.t[i], o.t[i], k);
        }
        r
    }
}
/// The pose book. Any two can be blended.
pub const FLAT: Fingers = Fingers { f: [[0.05, 0.10, 0.16, 0.08], [0.0, 0.06, 0.2, 0.1], [-0.03, 0.10, 0.22, 0.1], [-0.10, 0.14, 0.24, 0.1]], t: [-0.10, 0.12, 0.1, 0.12] };
pub const REST: Fingers = Fingers { f: [[0.05, 0.38, 0.50, 0.26], [0.0, 0.46, 0.58, 0.30], [-0.03, 0.50, 0.62, 0.32], [-0.08, 0.50, 0.60, 0.32]], t: [0.05, 0.40, 0.2, 0.25] };
pub const LAID: Fingers = Fingers { f: [[0.06, 0.24, 0.42, 0.22], [0.0, 0.26, 0.5, 0.26], [-0.04, 0.30, 0.52, 0.28], [-0.12, 0.34, 0.5, 0.28]], t: [-0.10, 0.10, 0.16, 0.22] };
pub const FIST: Fingers = Fingers { f: [[-0.04, 1.36, 1.66, 0.80], [-0.01, 1.40, 1.68, 0.82], [0.03, 1.44, 1.68, 0.82], [0.08, 1.46, 1.64, 0.80]], t: [0.55, 1.15, 0.55, 0.80] };
pub const GRIP: Fingers = Fingers { f: [[0.02, 0.62, 0.95, 0.45], [0.0, 0.7, 1.0, 0.45], [-0.02, 0.78, 1.0, 0.45], [-0.03, 0.85, 0.95, 0.42]], t: [0.1, 0.55, 0.35, 0.4] };
pub const PENCIL: Fingers = Fingers { f: [[-0.02, 0.78, 0.72, 0.28], [0.0, 0.95, 0.95, 0.45], [0.03, 1.10, 1.05, 0.5], [0.06, 1.15, 1.05, 0.5]], t: [0.42, 0.30, 0.12, 0.42] };
pub const CLAW: Fingers = Fingers { f: [[0.12, 0.05, 1.0, 0.55], [0.03, 0.0, 1.05, 0.58], [-0.06, 0.05, 1.05, 0.58], [-0.16, 0.12, 1.0, 0.55]], t: [-0.15, 0.4, 0.4, 0.5] };
pub const OPEN: Fingers = Fingers { f: [[0.14, -0.08, 0.16, 0.1], [0.03, 0.02, 0.24, 0.14], [-0.07, 0.08, 0.3, 0.16], [-0.20, 0.1, 0.34, 0.2]], t: [-0.30, 0.1, 0.08, 0.05] };
pub const BOOK: [(&str, Fingers); 8] = [("flat", FLAT), ("rest", REST), ("laid", LAID), ("fist", FIST), ("grip", GRIP), ("pencil", PENCIL), ("claw", CLAW), ("open", OPEN)];

pub struct HandShape {
    pub prisoner: bool,
    pub scale: f32,
    pub width: f32,
    pub fat: f32,
    pub knuckle: f32,
    /// Painted light: hands are lifted a little out of the dark.
    pub glow: f32,
}
pub const HAND_P: HandShape = HandShape { prisoner: true, scale: 1.0, width: 1.08, fat: 1.14, knuckle: 1.14, glow: 0.30 };
pub const HAND_I: HandShape = HandShape { prisoner: false, scale: 0.96, width: 0.84, fat: 0.76, knuckle: 1.22, glow: 0.14 };

struct Chain {
    root: Vec3,
    dir: Vec3,
    up: Vec3,
    len: [f32; 3],
    r: [f32; 4],
}
type Joint = (u8, [f32; 3]);
struct Mark {
    mat: u32,
    value: f32,
    /// 0 right hand only, 1 left only, 2 both.
    side: u8,
    pts: Vec<(Vec3, Vec3, f32, Joint)>,
}

pub struct Hand {
    s: HandShape,
    sculpt: Sculpt,
    /// Rest normals, squared up: fingers are blocks with a top and two sides.
    nrm: Vec<Vec3>,
    /// Which chain, and blends across its three joints.
    w: Vec<Joint>,
    chains: Vec<Chain>,
    marks: Vec<Mark>,
    /// Thumb, first and middle finger as they hold the pencil, and its line.
    pub pen: Fingers,
    pub shaft: [Vec3; 2],
}
/// What a finger may touch: bones of the other hand, in the same space.
pub type Bones = Vec<(Vec3, Vec3, f32)>;

fn chains(s: &HandShape) -> Vec<Chain> {
    let (k, w, f) = (s.scale, s.width, s.fat);
    // Right hand, palm down: y to the fingertips, z out of the back, thumb at -x.
    let mk = |x: f32, y: f32, z: f32, a: f32, l: [f32; 3], r: f32| Chain {
        root: vec3(x * w, y, z) * k,
        dir: vec3(a.sin(), a.cos(), -0.06).normalize(),
        up: Vec3::Z,
        len: l.map(|v| v * k),
        r: [r * 1.04 * f, r * 0.98 * f, r * 0.90 * f, r * 0.74 * f],
    };
    let td = vec3(-0.62, 0.74, -0.26).normalize();
    let tu = vec3(-0.62, -0.2, 0.75);
    vec![
        mk(-3.15, 9.5, 0.1, -0.13, [4.8, 2.9, 2.0], 1.0),
        mk(-1.0, 9.9, 0.35, -0.035, [5.3, 3.3, 2.1], 1.04),
        mk(1.1, 9.45, 0.2, 0.06, [4.9, 3.1, 2.1], 0.98),
        mk(3.0, 8.5, -0.15, 0.18, [3.9, 2.3, 1.8], 0.86),
        Chain { root: vec3(-1.9 * w, 1.9, -0.9) * k, dir: td, up: (tu - td * tu.dot(td)).normalize(), len: [4.6 * k, 3.5 * k, 2.4 * k], r: [1.7 * f, 1.18 * f, 1.12 * f, 0.92 * f] },
    ]
}
fn square(n: Vec3, side: Vec3, dir: Vec3, up: Vec3, e: f32) -> Vec3 {
    let s = |x: f32| x.signum() * x.abs().powf(e);
    (side * s(n.dot(side)) + dir * s(n.dot(dir)) + up * s(n.dot(up))).normalize_or(n)
}

impl Hand {
    pub fn new(s: HandShape, step: f32) -> Hand {
        let ch = chains(&s);
        let f = |p: Vec3| sdf(&s, &ch, p);
        let b = 11.0 * s.scale;
        let sculpt = surface_nets(&f, vec3(-b, -13.0, -4.5), vec3(b * 0.75, 23.0 * s.scale, 4.5), step);
        let w: Vec<Joint> = sculpt.pos.iter().map(|&p| weights(&ch, p)).collect();
        let nrm = sculpt.pos.iter().zip(&w).map(|(&p, (c, w))| {
            let n = grad(&f, p, 0.45);
            let c = &ch[*c as usize];
            let palm = square(n, Vec3::X, Vec3::Y, Vec3::Z, 1.5);
            palm.lerp(square(n, c.up.cross(c.dir).normalize(), c.dir, c.up, 2.0), w[0]).normalize_or(n)
        }).collect();
        let mut marks = vec![];
        let k = s.scale;
        // Lines on the back of the hand: scars for him, tendons for her.
        let lines: &[(u32, f32, u8, f32, &[[f32; 2]])] = if s.prisoner {
            &[(SCAR, 0.25, 0, 0.17, &[[-3.0, 7.6], [-1.6, 6.3], [-0.3, 4.4], [0.9, 3.6]]), (SCAR, 0.25, 0, 0.13, &[[1.6, 7.4], [2.2, 6.6], [3.1, 6.2]]), (SCAR, 0.25, 0, 0.12, &[[-1.9, 13.0], [-1.0, 13.5], [-0.2, 13.3]]),
              (SCAR, 0.25, 1, 0.19, &[[-2.6, 3.4], [-0.8, 4.6], [0.6, 6.6], [2.3, 7.2]]), (SCAR, 0.25, 1, 0.13, &[[1.0, 3.4], [1.9, 3.9], [2.5, 4.9]])]
        } else {
            &[(LINE_I, 0.6, 2, 0.075, &[[-3.0, 8.2], [-2.2, 6.0], [-1.4, 3.8]]), (LINE_I, 0.6, 2, 0.08, &[[-0.9, 8.6], [-0.6, 6.0], [-0.4, 3.4]]), (LINE_I, 0.6, 2, 0.075, &[[1.1, 8.2], [0.8, 6.0], [0.4, 4.0]])]
        };
        // Heavy knuckles: one short bent line over each.
        let arcs: Vec<[[f32; 2]; 4]> = ch[..4].iter().map(|c| {
            let (x, y, r) = (c.root.x / (s.width * k), c.root.y / k, c.r[0] * 0.80);
            [[x - r, y - 0.50], [x - r * 0.4, y - 1.0], [x + r * 0.4, y - 1.0], [x + r, y - 0.50]]
        }).collect();
        let mut lines = lines.to_vec();
        if s.prisoner { for a in &arcs { lines.push((LINE_P, 0.2, 2, 0.10, a)); } }
        for (mat, value, side, wd, l) in lines {
            let pts: Vec<_> = l.iter().map(|a| vec2(a[0], a[1])).collect();
            let n = 14;
            let pts = (0..=n).map(|i| {
                let t = i as f32 / n as f32;
                let c = curve(&pts, t);
                let p = march(&f, vec3(c.x * s.width, c.y, 6.0) * k, -Vec3::Z);
                (p, grad(&f, p, 0.3), wd * (std::f32::consts::PI * (0.12 + t * 0.8)).sin(), weights(&ch, p))
            }).collect();
            marks.push(Mark { mat, value, side, pts });
        }
        let mut h = Hand { s, sculpt, nrm, w, chains: ch, marks, pen: PENCIL, shaft: [Vec3::ZERO; 2] };
        h.fit_pencil();
        h
    }

    /// One finger's joint frames for a pose, in hand space.
    fn chain(&self, i: usize, a: &[f32; 4]) -> [Affine3A; 3] {
        let c = &self.chains[i];
        let axis = c.up.cross(c.dir).normalize();
        let first = if i < 4 {
            Quat::from_axis_angle(c.up, -a[0]) * Quat::from_axis_angle(axis, a[1])
        } else {
            // Thumb: swing under the palm about the wrist's long axis, then in towards the index.
            Quat::from_axis_angle(Vec3::Y, -a[1] * 1.1) * Quat::from_axis_angle(Vec3::Z, -a[0] * 0.8)
        };
        let about = |pt: Vec3, q: Quat| Affine3A::from_translation(pt) * Affine3A::from_quat(q) * Affine3A::from_translation(-pt);
        let m0 = about(c.root, first);
        let j1 = c.root + c.dir * c.len[0];
        let m1 = m0 * about(j1, Quat::from_axis_angle(axis, a[2]));
        let j2 = j1 + c.dir * c.len[1];
        [m0, m1, m1 * about(j2, Quat::from_axis_angle(axis, a[3]))]
    }
    /// Root, two joints and centre of the fingertip, in hand space.
    fn joints(&self, i: usize, a: &[f32; 4]) -> [Vec3; 4] {
        let c = &self.chains[i];
        let b = self.chain(i, a);
        let j1 = c.root + c.dir * c.len[0];
        let j2 = j1 + c.dir * c.len[1];
        [c.root, b[0].transform_point3(j1), b[1].transform_point3(j2), b[2].transform_point3(j2 + c.dir * c.len[2] * 0.82)]
    }
    fn angles(p: &Fingers, i: usize) -> [f32; 4] { if i < 4 { p.f[i] } else { p.t } }

    /// Fix the pencil against the side of the first knuckle, then bring thumb,
    /// first and middle fingertips to its shaft from three sides.
    fn fit_pencil(&mut self) {
        let k = self.s.scale;
        let web = vec3(-4.35 * self.s.width - 0.2, 8.4, 1.0) * k;
        let hold = vec3(-3.0 * self.s.width - 0.3, 10.9, -4.9) * k;
        let d = (hold - web).normalize();
        let perp = |v: Vec3| (v - d * v.dot(d)).normalize();
        const R: f32 = 0.36;
        let goals = [(4usize, perp(vec3(-0.75, -0.75, 0.0)), -0.3), (0, perp(vec3(-0.35, 1.0, 0.2)), 0.35), (1, perp(vec3(1.0, 0.25, 0.0)), 1.0)];
        for (i, side, along) in goals {
            let goal = hold + d * along + side * (R + self.chains[i].r[3] * 0.80);
            let base = Self::angles(&self.pen, i);
            let mut a = base;
            let cost = |a: &[f32; 4]| {
                let tip = self.joints(i, a)[3];
                (tip - goal).length_squared() + (0..4).map(|j| (a[j] - base[j]).powi(2)).sum::<f32>() * 0.02
            };
            let mut step = 0.3;
            for _ in 0..60 {
                let mut better = false;
                for j in 0..4 {
                    for s in [-step, step] {
                        let mut b = a;
                        b[j] += s;
                        let ok = if i < 4 { b[0].abs() < 0.35 && b[1] > -0.2 && b[2] > 0.1 && (0.0..1.0).contains(&b[3]) } else { b[0] > -0.4 && b[0] < 1.3 && b[1] > -0.2 && b[1] < 1.6 && (-0.2..1.0).contains(&b[2]) && (-0.3..1.0).contains(&b[3]) };
                        if ok && cost(&b) < cost(&a) { a = b; better = true; }
                    }
                }
                if !better { step *= 0.6; }
            }
            if i < 4 { self.pen.f[i] = a } else { self.pen.t = a }
        }
        self.shaft = [web - d * 7.6, hold + d * 3.1];
    }

    /// The bones as capsules, for the other hand to close on.
    pub fn bones(&self, right: bool, pose: &Fingers, place: Affine3A) -> Bones {
        let at = |mut p: Vec3| { if !right { p.x = -p.x; } place.transform_point3(p) };
        let mut o = vec![];
        for i in 0..5 {
            let j = self.joints(i, &Self::angles(pose, i));
            let r = self.chains[i].r;
            for k in 0..3 { o.push((at(j[k]), at(j[k + 1]), (r[k] + r[k + 1]) * 0.5)); }
            if i < 4 { o.push((at(vec3(self.chains[i].root.x * 0.42, 0.6, 0.0)), at(j[0]), self.chains[i].r[0] * 1.25)); }
        }
        o
    }

    /// Let the hand down on the table (`touch`), or close it on `other` (`hold`).
    /// Returns the corrected pose and place. Both amounts blend from 0 to 1.
    pub fn solve(&self, right: bool, pose: &Fingers, place: Affine3A, wood: f32, touch: f32, other: &Bones, hold: f32) -> (Fingers, Affine3A) {
        let mut pose = *pose;
        let mut place = place;
        let k = self.s.scale;
        let flip = |mut p: Vec3| { if !right { p.x = -p.x; } p };
        if touch > 0.0 {
            // The heel first: no part of palm or wrist under the wood.
            let heel = [(vec3(-2.0, 3.0, -1.0), 1.5), (vec3(2.4, 3.0, -0.8), 1.35), (vec3(0.0, 0.2, 0.0), 1.75), (vec3(-2.6, 8.6, 0.0), 1.1), (vec3(2.6, 7.8, 0.0), 1.0)];
            let low = heel.iter().map(|(p, r)| place.transform_point3(flip(*p * k)).y - r * self.s.fat.powf(0.6) * k).fold(f32::MAX, f32::min);
            if low < wood { place.translation.y += (wood - low) * touch; }
        }
        let reach = |pose: &Fingers, i: usize, place: Affine3A, d: f32| {
            let mut a = Self::angles(pose, i);
            if i < 4 { a[1] += d; a[2] = (a[2] + d * 0.35).max(0.05); } else { a[1] += d * 0.8; a[2] += d * 0.3; }
            let j = self.joints(i, &a);
            let c = &self.chains[i];
            let pt = |k: usize| place.transform_point3(flip(j[k]));
            (a, [(pt(1), c.r[1]), (pt(2), c.r[2]), (pt(3), c.r[3] * 0.92), ((pt(1) + pt(2)) * 0.5, (c.r[1] + c.r[2]) * 0.5), ((pt(2) + pt(3)) * 0.5, (c.r[2] + c.r[3]) * 0.5)])
        };
        if hold > 0.0 {
            // From open to closed, stop at the first touch.
            for i in 0..5 {
                let gap = |d: f32| reach(&pose, i, place, d).1.iter().map(|(p, r)| other.iter().map(|b| capsule(*p, b.0, b.1, b.2) - r).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min);
                let (mut lo, mut hi) = (-1.1f32, 0.0f32);
                let mut found = false;
                for s in 0..=24 {
                    let d = -1.1 + s as f32 * 0.08;
                    if gap(d) < -0.12 { hi = d; found = true; break; }
                    lo = d;
                }
                let d = if found { for _ in 0..8 { let m = (lo + hi) * 0.5; if gap(m) < -0.12 { hi = m } else { lo = m } } hi } else { 0.0 };
                let a = reach(&pose, i, place, d * hold).0;
                if i < 4 { pose.f[i] = a } else { pose.t = a }
            }
        }
        if touch > 0.0 {
            // Fingers are let down one by one; a fist is set down whole. Half shut is
            // half of each, the same for every finger, so a closing hand never sprawls.
            let shut = smoothstep(0.75, 1.15, pose.f.iter().map(|f| f[1]).fold(f32::MAX, f32::min));
            for i in 0..5 {
                let gap = |d: f32| reach(&pose, i, place, d).1.iter().map(|(p, r)| p.y - r - wood).fold(f32::MAX, f32::min) + 0.10;
                // The smallest correction that rests the finger on the wood.
                let g0 = gap(0.0);
                let mut best = (0.0f32, g0.abs());
                let n = 40;
                for s in 1..=n {
                    for sg in [-1.0f32, 1.0] {
                        let d = sg * s as f32 * 0.03;
                        if i == 4 && g0 > 0.0 { continue; }
                        let g = gap(d);
                        if g.abs() < best.1 - 0.004 { best = (d, g.abs()); }
                    }
                    if best.1 < 0.05 { break; }
                }
                let a = reach(&pose, i, place, best.0 * touch * (1.0 - shut)).0;
                if i < 4 { pose.f[i] = a } else { pose.t = a }
            }
            // Whatever still dips under lifts the whole hand; whatever floats lets it down.
            let low = (0..5).flat_map(|i| reach(&pose, i, place, 0.0).1).map(|(p, r)| p.y - r).fold(f32::MAX, f32::min);
            let gap = low - wood + 0.10;
            place.translation.y -= gap * touch * if gap < 0.0 { 1.0 } else { shut };
        }
        (pose, place)
    }

    /// Ring and little finger rest on the paper while the others hold the pencil.
    pub fn rest_outer(&self, pose: &Fingers, place: Affine3A, wood: f32) -> Fingers {
        let (o, _) = self.solve(true, pose, place, wood, 1.0, &vec![], 0.0);
        let mut p = *pose;
        p.f[2] = o.f[2];
        p.f[3] = o.f[3];
        p
    }

    /// A posed hand. `right` = the character's right hand.
    pub fn build(&self, right: bool, pose: &Fingers, place: Affine3A, fore: Vec3) -> Mesh {
        let bones: Vec<[Affine3A; 3]> = (0..5).map(|i| self.chain(i, &Self::angles(pose, i))).collect();
        let (skin, line, nail) = if self.s.prisoner { (SKIN_P, LINE_P, NAIL_P) } else { (SKIN_I, LINE_I, NAIL_I) };
        // The wrist bends: everything behind it follows the forearm (`fore`, world).
        let mut fl = place.inverse().transform_vector3(fore).normalize();
        if !right { fl.x = -fl.x; }
        let bend = Quat::from_rotation_arc(Vec3::Y, fl);
        let mut m = Mesh::default();
        let bump = |x: f32| 4.0 * x * (1.0 - x);
        let posed = |p: Vec3, n: Vec3, ci: u8, w: &[f32; 3]| {
            let c = &self.chains[ci as usize];
            let b = &bones[ci as usize];
            let a = Self::angles(pose, ci as usize);
            let ws = [1.0 - w[0], w[0] * (1.0 - w[1]), w[0] * w[1] * (1.0 - w[2]), w[0] * w[1] * w[2]];
            // Knuckles stand up as the joint closes.
            let dorsal = smoothstep(-0.2, 0.9, (p - c.root).dot(c.up) / c.r[0]);
            let lift = if ci < 4 {
                bump(w[0]) * a[1].max(0.0) * 0.34 + bump(w[1]) * w[0] * a[2].max(0.0) * 0.26 + bump(w[2]) * w[1] * a[3].max(0.0) * 0.16
            } else {
                bump(w[1]) * a[2].max(0.0) * 0.3 + bump(w[2]) * a[3].max(0.0) * 0.25
            };
            let p1 = p + c.up * dorsal * lift * c.r[1];
            let (mut q, mut nn) = (p1 * ws[0], n * ws[0]);
            for k in 0..3 {
                if ws[k + 1] == 0.0 { continue; }
                q += b[k].transform_point3(p1) * ws[k + 1];
                nn += b[k].transform_vector3(n) * ws[k + 1];
            }
            let t = smoothstep(1.6, -1.8, p.y);
            if t > 0.0 { q = q.lerp(bend * q, t); nn = nn.lerp(bend * nn, t); }
            (q, nn, dorsal)
        };
        // Only a closed fist goes white over the knuckles, not a hand that holds a pencil.
        let shut = smoothstep(1.2, 1.34, pose.f[0][1]) * smoothstep(1.4, 1.6, pose.f[0][2]);
        m.v.reserve(self.sculpt.pos.len() + 1600);
        for ((p, n), (ci, w)) in self.sculpt.pos.iter().zip(&self.nrm).zip(&self.w) {
            let (q, nn, dorsal) = posed(*p, *n, *ci, w);
            let kn = if *ci < 4 { bump(w[0]) * dorsal * shut } else { 0.0 };
            let red = if *ci < 4 { bump(w[1]) * w[0] * dorsal } else { 0.0 };
            // Bone-white only on the knuckles and the tops of the fingers.
            let cap = mix(0.80, 1.5, smoothstep(0.55, 0.9, kn));
            m.v.push(vert(q, nn, skin).rest(*p + vec3(3.0, 7.0, 0.0)).loose(0.0).aux(vec4(-9.0, -9.0, red * 0.6, 0.0)).ext(-0.24, cap, 1.0, 0.05).tone(self.s.glow + 0.14 * kn));
        }
        m.i = self.sculpt.idx.clone();
        for mk in self.marks.iter().filter(|k| (k.side == 2 || (k.side == 0) == right) && !(k.mat == LINE_P && shut > 0.5)) {
            let n = mk.pts.len() - 1;
            m.grid(n, 1, |u, v| {
                let i = (u * n as f32).round() as usize;
                let (p, nr, w, jw) = &mk.pts[i];
                let along = (mk.pts[(i + 1).min(n)].0 - mk.pts[i.max(1) - 1].0).normalize();
                let q = *p + *nr * 0.03 + along.cross(*nr) * w.max(0.055) * (1.0 - (2.0 * u - 1.0).powi(6)).max(0.0).sqrt() * (v * 2.0 - 1.0);
                vert(posed(q, *nr, jw.0, &jw.1).0, *nr, mk.mat).loose(0.0).layer(1.6).ext(mk.value, mk.value, 0.0, 0.0)
            });
        }
        // Nails and joint lines.
        for (ci, c) in self.chains.iter().enumerate() {
            let axis = c.up.cross(c.dir).normalize();
            let j = [c.root, c.root + c.dir * c.len[0], c.root + c.dir * (c.len[0] + c.len[1])];
            let b = &bones[ci];
            let r = c.r[3];
            m.grid(6, 6, |u, v| {
                let x = u * 2.0 - 1.0;
                let round = (1.0 - (v * 2.0 - 1.0).abs().powf(4.0)).max(0.0).powf(0.25);
                let a = x * 0.80 * round;
                let along = c.len[2] * 0.36 + v * (c.len[2] * 0.50 + r * 0.42);
                let drop = 0.30 * r * smoothstep(0.5, 1.0, v);
                let p = j[2] + c.dir * along + (axis * a.sin() + c.up * a.cos()) * (mix(r * 1.10, r * 1.0, v)) - c.up * drop;
                vert(b[2].transform_point3(p), b[2].transform_vector3(c.up), nail).loose(0.0).layer(1.6).ext(-0.2, 1.5, 0.6, 0.0)
            });
            if ci < 4 {
                for (k, jn, rr, off) in [(1usize, j[1], c.r[1], -0.24), (1, j[1], c.r[1], 0.24), (2, j[2], c.r[2], 0.0)] {
                    let half = b[k - 1];
                    let open = pose.f[ci][k + 1];
                    if open > 1.25 { continue; }
                    m.grid(8, 1, |u, v| {
                        let a = (u * 2.0 - 1.0) * 0.72;
                        let wv = (v - 0.5) * 0.135 * (1.0 - (u * 2.0 - 1.0).powi(4)).max(0.0);
                        let lift = rr * (1.10 + open * 0.2);
                        let p = jn + c.dir * (off * (1.0 + open) + wv) + axis * a.sin() * rr * 1.06 + c.up * a.cos() * lift;
                        let q = half.transform_point3(p).lerp(b[k].transform_point3(p), 0.5);
                        vert(q, half.transform_vector3(c.up), line).loose(0.0).layer(1.2).ext(0.3, 0.3, 0.0, 0.0)
                    });
                }
            }
        }
        if !right {
            for v in &mut m.v { v.pos[0] = -v.pos[0]; v.nrm[0] = -v.nrm[0]; }
            for t in m.i.chunks_exact_mut(3) { t.swap(1, 2); }
        }
        m.transform(place);
        let part = if right { 3 } else { 4 };
        for v in &mut m.v[..self.sculpt.pos.len()] { v.mat |= part << 8; }
        m
    }
}

/// A tapered bone with a squared section: top, two sides, and a pad.
fn bone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32, up: Vec3) -> f32 {
    let d = (b - a).normalize();
    let h = ((p - a).dot(d) / (b - a).length()).clamp(0.0, 1.0);
    let q = p - a.lerp(b, h);
    let side = up.cross(d);
    let e = 2.7f32;
    let l = (q.dot(side).abs().powf(e) + q.dot(up).abs().powf(e) + q.dot(d).abs().powf(e)).powf(1.0 / e);
    (l - mix(ra, rb, h)) * 0.92
}

fn sdf(s: &HandShape, ch: &[Chain], p: Vec3) -> f32 {
    let k = s.scale;
    let w = s.width;
    let f = s.fat;
    // Forearm and wrist: an oval that swells towards the elbow, long enough to
    // vanish well inside any sleeve.
    let arm = 1.0 + 0.030 * (-p.y - 1.0).max(0.0);
    let wr = vec3(p.x / (1.32 * w.max(0.9)), 0.0, p.z);
    let mut d = (wr.length() - 1.95 * f.powf(0.7) * k * arm).max(p.y - 1.5 * k) * 0.88;
    // The knob of the wrist, on the little-finger side.
    d = smin(d, sphere(p, vec3(1.9 * w, -0.6, 1.05) * k, 0.85 * k * f.powf(0.5)), 0.7);
    // Back of the hand: four rays from wrist to knuckle, webbed together.
    for c in &ch[..4] {
        let a = vec3(c.root.x * 0.42, 0.6 * k, 0.05);
        d = smin(d, cone(p, a, c.root - vec3(0.0, 0.0, 0.25), 1.45 * f.powf(0.5) * k, c.r[0] * 1.02), 1.1);
    }
    // Heel of the thumb and the outer edge of the palm.
    d = smin(d, ellipsoid(p, vec3(-2.0 * w, 3.6, -1.1) * k, vec3(1.9 * w, 3.2, 1.4) * k * f.powf(0.5)), 0.9);
    d = smin(d, ellipsoid(p, vec3(2.4 * w, 3.8, -0.8) * k, vec3(1.4 * w, 3.2, 1.3) * k * f.powf(0.5)), 0.9);
    for (i, c) in ch.iter().enumerate() {
        let j1 = c.root + c.dir * c.len[0];
        let j2 = j1 + c.dir * c.len[1];
        let tip = j2 + c.dir * c.len[2] * 0.82;
        // Waisted between the joints, wide at them.
        let mut g = bone(p, c.root, j1, c.r[0] * 0.98, c.r[1] * 0.90, c.up);
        g = smin(g, sphere(p, j1 + c.up * c.r[1] * 0.08, c.r[1] * s.knuckle * 0.99), 0.3);
        g = smin(g, bone(p, j1, j2, c.r[1] * 0.93, c.r[2] * 0.93, c.up), 0.25);
        g = smin(g, sphere(p, j2 + c.up * c.r[2] * 0.05, c.r[2] * mix(1.0, s.knuckle, 0.7)), 0.25);
        g = smin(g, bone(p, j2, tip, c.r[2] * 0.93, c.r[3], c.up), 0.2);
        // Flatten the nail bed, so tips are blocks, not sausages.
        let q = p - tip;
        let beyond = smoothstep(-1.4, 0.2, q.dot(c.dir));
        g = mix(g, smax(g, q.dot(c.up) - c.r[3] * 0.72, 0.3), beyond);
        d = smin(d, g, if i == 4 { 1.5 } else { 0.5 });
    }
    d
}

fn weights(ch: &[Chain], p: Vec3) -> (u8, [f32; 3]) {
    let mut best = (0usize, f32::MAX);
    for (i, c) in ch.iter().enumerate() {
        let end = c.root + c.dir * (c.len[0] + c.len[1] + c.len[2]);
        let start = if i == 4 { c.root + c.dir * 1.0 } else { c.root };
        let d = capsule(p, start, end, c.r[0]);
        if d < best.1 { best = (i, d); }
    }
    let c = &ch[best.0];
    let a = (p - c.root).dot(c.dir);
    let r = c.r[0];
    let w0 = if best.0 == 4 {
        smoothstep(-0.6, 3.4, a) * smoothstep(3.4, 1.0, capsule(p, c.root, c.root + c.dir * 30.0, 0.0) - 0.6)
    } else {
        smoothstep(-r * 0.75, r * 0.85, a)
    };
    let j1 = c.len[0];
    let j2 = j1 + c.len[1];
    (best.0 as u8, [w0, smoothstep(j1 - r * 0.7, j1 + r * 0.7, a), smoothstep(j2 - r * 0.6, j2 + r * 0.6, a)])
}

/// Place a hand: wrist position, where the fingers point, where the back faces.
pub fn place(wrist: Vec3, fwd: Vec3, back: Vec3) -> Affine3A {
    let y = fwd.normalize();
    let z = (back - y * back.dot(y)).normalize();
    let x = y.cross(z);
    Affine3A::from_mat3_translation(Mat3::from_cols(x, y, z), wrist)
}
