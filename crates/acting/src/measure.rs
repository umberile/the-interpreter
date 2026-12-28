//! Numbers for what an eye would call wrong: hands in the table, hands in each other, holes in a movement.

use crate::actor::Actor;
use crate::body::{Solid, between};
use crate::hold::own;
use glam::Vec3;
use interp_stage::chr::Pose;

/// One print of one person.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sizes {
    /// How deep a hand is in the table, in the body, in the other hand: centimetres.
    pub table: [f32; 2],
    pub body: [f32; 2],
    pub hands: f32,
    /// How far the furthest fingertip and the wrist went since the last print.
    pub tip: [f32; 2],
    pub wrist: [f32; 2],
    /// How far a wrist is from where it should be because the arm is too short.
    pub short: [f32; 2],
    /// Degrees between forearm and hand.
    pub bend: [f32; 2],
    /// Forearm under the table top, at its middle.
    pub sleeve: [f32; 2],
    /// Forearm in the trunk, a third of the way from the wrist.
    pub sunk: [f32; 2],
    /// Head: degrees since the last print.
    pub head: f32,
    /// Elbow: centimetres since the last print.
    pub elbow: [f32; 2],
}

pub fn measure(a: &Actor, before: Option<&Pose>) -> Sizes {
    let mut o = Sizes::default();
    let p = &a.p;
    let solid = Solid::new(p, &a.pose);
    let at = |q: &Pose, s: usize| {
        let m = p.spec.hand_mat(q, s);
        interp_stage::rig::hand_sticks(&p.spec.hand, &q.arm[s].pose).iter().map(|x| x.moved(&m)).collect::<Vec<_>>()
    };
    let st = [at(&a.pose, own(p.who, 0)), at(&a.pose, own(p.who, 1))];
    o.hands = (-between(&st[0], &st[1]).0).max(0.0);
    for s in 0..2 {
        let k = own(p.who, s);
        // Over the edge of the table fingers may go down in front of a palm that is past it.
        let palm = st[s][0].a;
        let lap = palm.y < 3.0 && palm.z < 25.0 && palm.x.abs() < crate::body::LAP.x;
        o.table[s] = if lap || palm.y < -2.5 { 0.0 } else { (-solid.lowest(&st[s])).max(0.0) };
        o.body[s] = (-solid.deepest(&st[s]).0).max(0.0);
        let j = p.spec.arm(&a.pose, k);
        o.short[s] = (j[2] - a.pose.arm[k].wrist).length();
        let f = a.pose.arm[k].fingers.normalize();
        o.bend[s] = (j[2] - j[1]).normalize().dot(f).clamp(-1.0, 1.0).acos().to_degrees();
        let mid = j[1].lerp(j[2], 0.6);
        o.sleeve[s] = if j[2].y < 3.0 { 0.0 } else { (3.0 - solid.table(mid)).max(0.0) };
        o.sunk[s] = (3.0 - solid.trunk(j[1].lerp(j[2], 0.7))).max(0.0);
        if let Some(b) = before {
            let was = at(b, k);
            let far = |x: Vec3, y: Vec3| (x - y).length();
            o.tip[s] = st[s].iter().zip(&was).map(|(x, y)| far(x.b, y.b)).fold(0.0, f32::max);
            let jb = p.spec.arm(b, k);
            o.wrist[s] = far(j[2], jb[2]);
            o.elbow[s] = far(j[1], jb[1]);
            o.head = ((a.pose.yaw - b.yaw).powi(2) + (a.pose.pitch - b.pitch).powi(2)).sqrt();
        }
    }
    o
}
