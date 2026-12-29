//! What is in a hand's way: the table, the trunk, the head, the other hand. And where the elbow goes.

use crate::hold::{By, Hand, Person, contact, own};
use crate::room;
use glam::{Mat4, Quat, Vec3, vec3};
use interp_sim::Who;
use interp_stage::chr::Pose;
use interp_stage::head;
use interp_stage::rig::{Stick, arm_joints};
use interp_stage::table;
use std::f32::consts::{PI, TAU};

/// The solid parts of one person, for one pose of the trunk and head.
pub struct Solid<'a> {
    p: &'a Person,
    /// Cups that stand on the table: middle of the foot in character space, radius and height.
    cups: Vec<(Vec3, f32, f32)>,
    spine: Mat4,
    skull: Mat4,
    /// How far the whole person has turned on the chair, beyond what a trunk turns: the elbows come along.
    pub round: Quat,
}

impl<'a> Solid<'a> {
    pub fn new(p: &'a Person, pose: &Pose) -> Solid<'a> {
        let far = pose.twist - pose.twist.clamp(-60.0, 60.0);
        let round = Quat::from_rotation_y(far.to_radians());
        Solid { p, cups: vec![], spine: p.spec.spine(pose).inverse(), skull: p.spec.skull(pose).inverse(), round }
    }
    /// Mind the cups on the table, all but the one that is being reached for.
    pub fn with_cups(mut self, but: Option<Who>) -> Solid<'a> {
        for who in [Who::Prisoner, Who::Inspector].into_iter().filter(|w| Some(*w) != but) {
            let (r, h) = room::cup_size(who);
            self.cups.push((self.p.inv.transform_point3(room::cup(who)), r, h));
        }
        self
    }
    /// How far from the nearest cup.
    pub fn cup(&self, q: Vec3) -> f32 {
        let one = |c: &(Vec3, f32, f32)| {
            let d = q - c.0;
            let (a, b) = (vec3(d.x, 0.0, d.z).length() - c.1, d.y - c.2);
            a.max(b).min(0.0) + vec3(a.max(0.0), b.max(0.0), 0.0).length()
        };
        self.cups.iter().map(one).fold(99.0, f32::min)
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
    /// How far from the table and what lies on it. In front of the belly there is room for hands to go down
    /// beside the wood, and under it.
    pub fn table(&self, q: Vec3) -> f32 {
        let w = self.p.spec.root.transform_point3(q);
        if q.y > -table::THICK * 0.5 && table::over(w) > 0.0 { q.y - room::floor(w) } else { table::wood(w) }
    }
    /// How much too low a place is for a forearm: it lies over the wood or stays clear of the edge.
    fn low(&self, q: Vec3) -> f32 {
        let w = self.p.spec.root.transform_point3(q);
        (3.2 - if table::over(w) > 0.0 { q.y } else { table::wood(w) }).max(0.0)
    }
    pub fn body(&self, q: Vec3) -> f32 {
        self.trunk(q).min(self.head(q)).min(self.cup(q)).min(room::lamp(self.p.spec.root.transform_point3(q)))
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
    /// The deepest any of these sticks goes into the board (negative) and the shortest way out: up, down or over
    /// the edge.
    pub fn stuck(&self, sticks: &[Stick]) -> (f32, Vec3) {
        let mut worst = (99.0f32, Vec3::ZERO);
        for s in sticks {
            for t in [0.0, 0.5, 1.0] {
                let q = s.a.lerp(s.b, t);
                let d = self.table(q) - (s.ra + (s.rb - s.ra) * t);
                if d < worst.0 {
                    worst = (d, q);
                }
            }
        }
        let e = 0.3;
        let f = |d: Vec3| self.table(worst.1 + d) - self.table(worst.1 - d);
        let out = vec3(f(Vec3::X * e), f(Vec3::Y * e), f(Vec3::Z * e));
        (worst.0, out.normalize_or(Vec3::Y))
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

/// How far an elbow swings round its arm in one print, in radians.
const SWING: f32 = 0.6;
/// How far it goes altogether, in centimetres, if it can be helped.
const REACH: f32 = 13.0;
/// Degrees a wrist bends without looking broken.
pub const BEND: f32 = 56.0;

/// The way to the elbow: natural (down, out and back), not through the trunk or the table, not bending the
/// wrist more than a wrist bends, and close to where it was (a place, in character space). The elbow of a hand
/// that `lies` somewhere lies too, unless something is in its way.
pub fn elbow(p: &Person, solid: &Solid, shoulder: Vec3, h: &Hand, side: usize, was: Option<Vec3>, lies: bool) -> Vec3 {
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
    let wish = solid.round * wish;
    let base = (wish - dn * wish.dot(dn)).normalize_or(Vec3::NEG_Y);
    let fz = h.turn * Vec3::Z;
    // Nobody needs to know exactly how bad a place is that is worse than `most`: the trunk takes the longest.
    let cost = |dir: Vec3, t: f32, most: f32| {
        let e = shoulder + dn * ca + dir * hgt;
        let bend = (w - e).normalize().dot(fz).clamp(-1.0, 1.0).acos();
        let mut c = (bend - 0.6).max(0.0) * 2.0 + t.abs() * 0.3;
        // Nobody lifts an elbow over their shoulder without a reason.
        c += (e.y - shoulder.y + 3.0).max(0.0) * 0.07;
        for (k, much) in [(0.0, 0.08), (0.4, 0.14), (0.75, 0.16)] {
            c += solid.low(e.lerp(w, k)) * much;
        }
        // The elbow may sink into the coat, where nobody sees it. The forearm in front of it may not.
        for (k, deep) in [(0.65, 0.3), (0.35, 0.05)] {
            if c < most {
                c += (3.2 - solid.trunk(e.lerp(w, k))).max(0.0) * deep;
            }
        }
        c
    };
    // Where it was is where it starts: an elbow swings, it does not jump. It goes to the best place there is,
    // the shorter way round.
    let from = was.map(|e| {
        let w = e - (shoulder + dn * ca);
        let w = (w - dn * w.dot(dn)).normalize_or(base);
        dn.cross(base).dot(w).atan2(base.dot(w))
    });
    let mut best = (f32::MAX, 0.0);
    for k in -26..=26 {
        let t = k as f32 * PI / 26.0;
        // Of two that are as good, the one it is already near.
        let stay = from.map(|f| ((t - f + 3.0 * PI).rem_euclid(TAU) - PI).abs() * 0.12).unwrap_or(0.0);
        let c = cost(Quat::from_axis_angle(dn, t) * base, t, best.0 - stay) + stay;
        if c < best.0 {
            best = (c, t);
        }
    }
    let (Some(f), Some(was)) = (from, was) else { return Quat::from_axis_angle(dn, best.1) * base };
    let mut by = ((best.1 - f + 3.0 * PI).rem_euclid(TAU) - PI).clamp(-SWING, SWING);
    if lies && cost(Quat::from_axis_angle(dn, f) * base, 0.0, f32::MAX) < best.0 + 0.45 {
        by = 0.0;
    }
    // Not further than an eye follows, on top of where the hand takes it anyway.
    for _ in 0..4 {
        let dir = Quat::from_axis_angle(dn, f + by) * base;
        if (shoulder + dn * ca + dir * hgt - was).length() < REACH {
            break;
        }
        by *= 0.5;
    }
    Quat::from_axis_angle(dn, f + by) * base
}

/// The turn a hand needs for the wrist to bear it (see `BEND`), going on touching what it touches.
pub fn relief(p: &Person, solid: &Solid, shoulder: Vec3, h: &Hand, side: usize, by: By) -> Quat {
    let mut turn = Quat::IDENTITY;
    for _ in 0..3 {
        let g = turned(p, h, side, by, turn);
        let dir = elbow(p, solid, shoulder, &g, side, None, false);
        let j = arm_joints(p.spec.upper, p.spec.fore, shoulder, &p.arm(&g, dir));
        let over = ease((j[2] - j[1]).normalize(), g.turn * Vec3::Z, BEND);
        if over == Quat::IDENTITY {
            break;
        }
        turn = (over * turn).normalize();
    }
    turn
}
/// The turn that brings `fingers` to within `most` degrees of the forearm.
pub fn ease(arm: Vec3, fingers: Vec3, most: f32) -> Quat {
    let over = arm.dot(fingers).clamp(-1.0, 1.0).acos() - most.to_radians();
    if over < 0.02 {
        return Quat::IDENTITY;
    }
    Quat::from_axis_angle(fingers.cross(arm).normalize_or(Vec3::Y), over)
}
/// A hand turned about the place where it touches.
pub fn turned(p: &Person, h: &Hand, side: usize, by: By, turn: Quat) -> Hand {
    let c = contact(&p.spec.hand, &h.pose, by) * vec3(if own(p.who, side) == 0 { -1.0 } else { 1.0 }, 1.0, 1.0);
    let touch = h.at + h.turn * c;
    let t = (turn * h.turn).normalize();
    Hand { at: touch - t * c, turn: t, pose: h.pose }
}
