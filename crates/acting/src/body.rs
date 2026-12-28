//! What is in a hand's way: the table, the trunk, the head, the other hand. And where the elbow goes.

use crate::hold::{Hand, Person};
use glam::{Mat4, Quat, Vec3, vec3};
use interp_sim::Who;
use interp_stage::chr::Pose;
use interp_stage::head;
use interp_stage::rig::Stick;

/// The solid parts of one person, for one pose of the trunk and head.
pub struct Solid<'a> {
    p: &'a Person,
    spine: Mat4,
    skull: Mat4,
}

/// Under the table top, next to the belly, there is room for hands: the lap.
pub fn in_lap(q: Vec3) -> bool {
    q.z < LAP.z && q.x.abs() < LAP.x
}
pub const LAP: Vec3 = vec3(19.0, 0.0, 21.0);

impl<'a> Solid<'a> {
    pub fn new(p: &'a Person, pose: &Pose) -> Solid<'a> {
        Solid { p, spine: p.spec.spine(pose).inverse(), skull: p.spec.skull(pose).inverse() }
    }
    pub fn trunk(&self, q: Vec3) -> f32 {
        let r = self.spine.transform_point3(q);
        // Far away the exact shape does not matter.
        let rough = vec3(r.x / 24.0, (r.y - 2.0) / 27.0, r.z / 15.0).length();
        if rough > 1.7 { (rough - 1.0) * 15.0 } else { (self.p.spec.torso)(r).min((self.p.spec.under)(r)) }
    }
    pub fn head(&self, q: Vec3) -> f32 {
        let r = self.skull.transform_point3(q);
        let far = (r - vec3(0.0, -2.0, 0.0)).length();
        if far > 18.0 {
            return far - 14.0;
        }
        let d = (self.p.spec.sculpt)(r);
        if self.p.who == Who::Inspector { d.min(head::inspector_hair(r)) } else { d }
    }
    pub fn table(&self, q: Vec3) -> f32 {
        if in_lap(q) { 99.0 } else { q.y }
    }
    pub fn body(&self, q: Vec3) -> f32 {
        self.trunk(q).min(self.head(q))
    }
    fn out(&self, q: Vec3) -> Vec3 {
        let e = 0.4;
        let f = |d: Vec3| self.body(q + d) - self.body(q - d);
        vec3(f(Vec3::X * e), f(Vec3::Y * e), f(Vec3::Z * e)).normalize_or(Vec3::Z)
    }
    /// The deepest any of these sticks goes into the body (negative) and the way out.
    pub fn deepest(&self, sticks: &[Stick]) -> (f32, Vec3) {
        let mut worst = (99.0f32, Vec3::ZERO);
        for s in sticks {
            for t in [0.0, 1.0] {
                let q = s.a.lerp(s.b, t);
                let d = self.body(q) - (s.ra + (s.rb - s.ra) * t);
                if d < worst.0 {
                    worst = (d, q);
                }
            }
        }
        if worst.0 < 0.0 { (worst.0, self.out(worst.1)) } else { (worst.0, Vec3::ZERO) }
    }
    pub fn lowest(&self, sticks: &[Stick]) -> f32 {
        sticks.iter().map(|s| (self.table(s.a) - s.ra).min(self.table(s.b) - s.rb)).fold(99.0, f32::min)
    }
}

/// The smallest gap between two hands and the way out for the first.
pub fn between(a: &[Stick], b: &[Stick]) -> (f32, Vec3) {
    let mut worst = (99.0f32, Vec3::Y);
    for s in a {
        for o in b {
            let g = s.gap(o);
            if g.0 < worst.0 {
                worst = g;
            }
        }
    }
    worst
}

/// The way to the elbow: natural (down, out and back), not through the trunk or the table, not bending the
/// wrist more than a wrist bends, and close to where it was.
pub fn elbow(p: &Person, solid: &Solid, shoulder: Vec3, h: &Hand, side: usize, was: Option<Vec3>) -> Vec3 {
    let (u, f) = (p.spec.upper, p.spec.fore);
    let mut d = h.at - shoulder;
    let max = (u + f) * 0.995;
    if d.length() > max {
        d = d.normalize() * max;
    }
    let l = d.length();
    let dn = d / l;
    let w = shoulder + d;
    let ca = (u * u + l * l - f * f) / (2.0 * l);
    let hgt = (u * u - ca * ca).max(0.0).sqrt();
    // Each of the four arms leaves the body its own way: see the poles of the first picture.
    let wish = p.inv.transform_vector3(p.flip(match (p.who == Who::Inspector, side) {
        (false, 0) => vec3(1.0, -0.5, 0.0),
        (false, _) => vec3(-0.6, -0.6, 0.5),
        (true, 0) => vec3(0.3, -0.5, -0.4),
        (true, _) => vec3(-0.8, -0.5, 0.4),
    }));
    let base = (wish - dn * wish.dot(dn)).normalize_or(Vec3::NEG_Y);
    let fz = h.turn * Vec3::Z;
    let cost = |dir: Vec3, t: f32| {
        let e = shoulder + dn * ca + dir * hgt;
        let bend = (w - e).normalize().dot(fz).clamp(-1.0, 1.0).acos();
        let mut c = (bend - 0.6).max(0.0) * 2.0 + t.abs() * 0.3;
        // The elbow may sink into the coat, where nobody sees it. The forearm in front of it may not.
        for (k, deep) in [(0.35, 0.05), (0.65, 0.3)] {
            c += (3.2 - solid.trunk(e.lerp(w, k))).max(0.0) * deep;
        }
        if !in_lap(w) || w.y > 0.0 {
            c += (2.5 - e.y).max(0.0) * 0.09 + (3.2 - e.lerp(w, 0.5).y).max(0.0) * 0.1;
        }
        if let Some(was) = was {
            c += (1.0 - dir.dot(was)) * 1.6;
        }
        c
    };
    let mut best = (f32::MAX, base);
    for k in -26..=26 {
        let t = k as f32 * 0.09;
        let dir = Quat::from_axis_angle(dn, t) * base;
        let c = cost(dir, t);
        if c < best.0 {
            best = (c, dir);
        }
    }
    best.1
}
