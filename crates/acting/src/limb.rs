//! Hands on their way. A hand that is sent somewhere else starts from where it is, at the speed it has, goes
//! over or round what is in between, and lands. One step is one print.

use crate::body::{BEND, Solid, between, ease, elbow, relief, turned};
use crate::hold::*;
use crate::score::{Pace, curve};
use crate::shape::RELAX;
use glam::{Quat, Vec3, vec3};
use interp_sim::Who;
use interp_stage::chr::Pose;
use interp_stage::rig::arm_joints;

/// The furthest a wrist goes from one print to the next, in centimetres. More would be a hole in the drawing.
pub const STRIDE: f32 = 12.0;
/// And the furthest it turns, in radians.
const TWIRL: f32 = 1.0;
/// The same for the end of a hand and for an elbow, in centimetres.
const TIP: f32 = 19.5;
const ELBOW: f32 = 19.0;
/// How far soft hands press into each other, and how far when one is laid on the other.
pub const PRESS: f32 = 0.7;
pub const GRASP: f32 = 2.2;

#[derive(Clone, Debug)]
struct Way {
    from: Hand,
    speed: Vec3,
    start: i64,
    prints: f32,
    pace: Pace,
    lift: Vec3,
}

#[derive(Clone, Debug)]
pub struct Limb {
    pub hand: Hand,
    /// Where the elbow is, in character space.
    pub elbow: Option<Vec3>,
    speed: Vec3,
    way: Option<Way>,
    /// Places it has to go through first, where the straight way is through wood or a body.
    via: Vec<Hand>,
    relief: Option<Quat>,
    /// What it was last told to do.
    pub key: u64,
}

/// Where a hand should be.
#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub key: u64,
    pub hold: Hold,
    /// Prints to get there; none lets the distance decide.
    pub prints: Option<f32>,
    pub pace: Pace,
}

/// Along the way from one place to another, `u` from 0 to 1.
fn along(w: &Way, goal: &Hand, n: f32) -> Hand {
    let u = (n / w.prints).clamp(0.0, 1.0);
    let e = curve(w.pace, u);
    // What is left of the old movement runs out in the first prints.
    let glide = w.speed * (1.0 - (-n * 1.1).exp()) / 1.1 * (1.0 - u).max(0.0);
    let arc = (std::f32::consts::PI * e.clamp(0.0, 1.0)).sin();
    let turn = curve(w.pace, (u * 1.08 - 0.08).max(0.0)).clamp(0.0, 1.0);
    let fingers = curve(Pace::Soft, ((u - 0.15) / 0.85).max(0.0));
    let mut pose = mix_pose(&w.from.pose, &goal.pose, fingers);
    // A hand opens a little on the way to something it will close on, and loosens when it lets go.
    let far = (goal.at - w.from.at).length();
    let open = arc * (far / 22.0).min(1.0) * 0.28;
    for f in &mut pose.f {
        for (k, a) in f.iter_mut().take(3).enumerate() {
            *a *= 1.0 - open * [0.9, 0.7, 0.6][k];
        }
    }
    let at = w.from.at.lerp(goal.at, e) + w.lift * arc + glide;
    Hand { at, turn: w.from.turn.slerp(goal.turn, turn).normalize(), pose }
}

/// Between the belly and the edge of the table, fingers down, on the way into the lap or out of it. Beside her the
/// recorder leaves less room.
pub fn edge(who: Who, side: usize) -> Hold {
    let k = if side == 0 { 1.0 } else { -1.0 };
    let x = match (who, side) {
        (Who::Inspector, 0) => 5.0,
        (Who::Inspector, _) => -16.5,
        (_, 0) => 16.5,
        _ => -17.5,
    };
    hold(On::Seat, By::Wrist, [x, 5.0, 10.0], [-0.18 * k, -0.96, 0.14], [0.05 * k, 0.12, 0.99], RELAX)
}
/// The same, once it is below the board.
pub fn below(who: Who, side: usize) -> Hold {
    let k = if side == 0 { 1.0 } else { -1.0 };
    edge(who, side).moved([0.0, -15.0, 0.5]).turned([-0.2 * k, -0.75, 0.63], [0.05 * k, 0.6, 0.78])
}
/// Beside the shoulder, on the way to something behind the chair.
fn aside(side: usize) -> Hold {
    let k = if side == 0 { 1.0 } else { -1.0 };
    hold(On::Seat, By::Wrist, [29.0 * k, 17.0, 3.0], [0.55 * k, 0.45, 0.70], [-0.2 * k, 0.8, -0.5], RELAX)
}
/// Where a hand has to pass on its way from one place to another.
fn round(p: &Person, pose: &Pose, side: usize, from: &Hand, to: &Hand) -> Vec<Hand> {
    let at = |h: Hold| p.resolve(&h, side, pose);
    let (edge, below, aside) = (at(edge(p.who, side)), at(below(p.who, side)), at(aside(side)));
    let far = |a: &Hand, b: &Hand| (a.at - b.at).length() > 6.0;
    let mut v = vec![];
    match (from.at.y < -1.5, to.at.y < -1.5) {
        (true, false) => {
            // Under the board it goes back first, and beside it straight up.
            if from.at.z > below.at.z + 3.0 {
                v.push(below);
            }
            if from.at.y < -7.0 && far(&edge, to) {
                v.push(edge);
            }
        }
        (false, true) => {
            if far(from, &edge) {
                v.push(edge);
            }
            if far(&below, to) {
                v.push(below);
            }
        }
        (true, true) => {}
        _ if (from.at.z < -12.0) != (to.at.z < -12.0) && far(from, &aside) && far(&aside, to) => v.push(aside),
        _ => {}
    }
    v
}

/// How bad it would be to be here: into the body, the table, the other hand.
fn trouble(p: &Person, solid: &Solid, h: &Hand, side: usize, other: &Hand, slack: f32, lap: bool) -> f32 {
    let st = p.sticks(h, side);
    let body = (0.4 - slack - solid.deepest(&st).0).max(0.0);
    let table = if lap { 0.0 } else { (0.3 - solid.lowest(&st)).max(0.0) };
    let hand = (0.3 - slack - between(&st, &p.sticks(other, 1 - side)).0).max(0.0);
    body * body * 1.4 + table * table * 0.8 + hand * hand * 1.4
}

impl Limb {
    pub fn new(hand: Hand) -> Limb {
        Limb { hand, elbow: None, speed: Vec3::ZERO, way: None, via: vec![], relief: None, key: 0 }
    }
    /// On its way into the lap or out of it, or there: the table does not stop it.
    fn passing(&self, goal: &Hand) -> bool {
        goal.at.y < -1.0 || self.way.as_ref().is_some_and(|w| w.from.at.y < -1.0) || self.hand.at.y < -1.0
    }
    pub fn moving(&self) -> bool {
        self.way.is_some()
    }
    /// 0 at the start of a movement, 1 when it is there.
    pub fn there(&self, print: i64) -> f32 {
        self.way.as_ref().map(|w| ((print - w.start) as f32 / w.prints).min(1.0)).unwrap_or(1.0)
    }
}

/// Take both hands one print further. `laid` says which one lies on the other when both are where they
/// should be.
pub fn step(
    p: &Person,
    solid: &Solid,
    pose: &Pose,
    limbs: &mut [Limb; 2],
    orders: &[Order; 2],
    laid: Option<usize>,
    print: i64,
) {
    let shoulder: [Vec3; 2] = std::array::from_fn(|s| p.spec.shoulder_at(pose, own(p.who, s)));
    let mut goals: [Hand; 2] = std::array::from_fn(|s| p.resolve(&orders[s].hold, s, pose));
    for s in 0..2 {
        // How the wrist gets there without breaking is settled once, when the hand sets out.
        if limbs[s].key != orders[s].key || limbs[s].relief.is_none() {
            limbs[s].relief = Some(relief(p, solid, shoulder[s], &goals[s], s, orders[s].hold.by));
        }
        goals[s] = turned(p, &goals[s], s, orders[s].hold.by, limbs[s].relief.unwrap());
    }
    // --- new ways
    let end = goals;
    for s in 0..2 {
        let from = limbs[s].hand;
        let first = limbs[s].key != orders[s].key;
        if first {
            // With the back to the table nothing of the table is in the way.
            limbs[s].via = if pose.twist.abs() > 90.0 { vec![] } else { round(p, pose, s, &from, &goals[s]) };
        } else if !limbs[s].via.is_empty() && limbs[s].there(print) >= 1.0 {
            limbs[s].via.remove(0);
        } else {
            if let Some(v) = limbs[s].via.first() {
                goals[s] = *v;
            }
            continue;
        }
        let last = limbs[s].via.is_empty();
        goals[s] = limbs[s].via.first().copied().unwrap_or(end[s]);
        let d = (goals[s].at - from.at).length() + from.turn.angle_between(goals[s].turn) * 9.0;
        let least = d / STRIDE;
        let prints = match (first, last) {
            (true, true) => orders[s].prints.unwrap_or(3.0 + (d / 8.0).min(4.0)).max(least * 1.4),
            // It does not stop at the places in between.
            (_, false) => least * 1.15,
            _ => (least * 1.6).max(3.0),
        };
        let pace = match (first, last) {
            (true, true) => orders[s].pace,
            (true, false) => Pace::Even,
            (false, false) => Pace::Even,
            _ => Pace::Late,
        };
        let prints = prints.max(1.0).round();
        let mut way = Way { from, speed: limbs[s].speed, start: print - 1, prints, pace, lift: Vec3::ZERO };
        let lap = goals[s].at.y < -1.0 || from.at.y < -1.0;
        if (goals[s].at - from.at).length() > 6.0 && first && last {
            // Look for a way that touches nothing: a little higher, then higher and further out.
            let base = 0.8 + 0.07 * (goals[s].at - from.at).length();
            let out = if own(p.who, s) == 0 { 1.0 } else { -1.0 };
            let mut best = (f32::MAX, Vec3::ZERO);
            for up in [0.0, 2.5, 5.0, 8.0, 12.0, 17.0] {
                for (x, z) in [(0.0, 0.0), (0.0, 5.0), (0.0, 10.0), (0.0, -5.0), (5.0, 3.0), (-5.0, 4.0), (9.0, 6.0)] {
                    way.lift = solid.round * vec3(x * out, base + up, z);
                    let mut c = up * 0.25 + up * up * 0.03 + (x * x + z * z) * 0.03;
                    for k in 1..=7 {
                        let n = prints * k as f32 / 8.0;
                        let o = match (&limbs[1 - s].way, limbs[1 - s].key == orders[1 - s].key) {
                            (Some(w), true) => along(w, &goals[1 - s], (print - 1 - w.start) as f32 + n),
                            _ => limbs[1 - s].hand,
                        };
                        // Two hands that lie on each other may come apart, and lie down on each other again.
                        let e = curve(way.pace, k as f32 / 8.0);
                        let slack = PRESS.max(GRASP * (1.0 - e.min(1.0 - e).max(0.0) * 4.0));
                        c += trouble(p, solid, &along(&way, &goals[s], n), s, &o, slack, lap);
                        if c > best.0 {
                            break;
                        }
                    }
                    if c < best.0 {
                        best = (c, way.lift);
                    }
                }
            }
            way.lift = best.1;
        }
        limbs[s].way = Some(way);
        limbs[s].key = orders[s].key;
    }
    // --- one print further
    let mut next = [goals[0], goals[1]];
    for s in 0..2 {
        if let Some(w) = &limbs[s].way {
            let n = (print - w.start) as f32;
            if n >= w.prints {
                if limbs[s].via.is_empty() {
                    limbs[s].way = None;
                }
            } else {
                next[s] = along(w, &goals[s], n);
                // Fingers hang behind a hand that goes up and point ahead of one that comes down.
                let v = (next[s].at - limbs[s].hand.at).y;
                let axis = next[s].turn * Vec3::X;
                let hang = (v * 0.045).clamp(-0.25, 0.35) * (std::f32::consts::PI * n / w.prints).sin();
                let want = Quat::from_axis_angle(axis, hang);
                let c = next[s].turn * vec3(0.0, 0.0, 5.0);
                next[s].turn = (want * next[s].turn).normalize();
                next[s].at += c - next[s].turn * vec3(0.0, 0.0, 5.0);
            }
        }
    }
    // --- no wrist is bent further than wrists go, not even on the way
    for s in 0..2 {
        for _ in 0..2 {
            let dir = elbow(p, solid, shoulder[s], &next[s], s, limbs[s].elbow, false);
            let j = arm_joints(p.spec.upper, p.spec.fore, shoulder[s], &p.arm(&next[s], dir));
            let over = ease((j[2] - j[1]).normalize(), next[s].turn * Vec3::Z, BEND + 12.0);
            if over == Quat::IDENTITY {
                break;
            }
            next[s] = turned(p, &next[s], s, By::Palm, over);
        }
    }
    // --- out of everything that is in the way
    let resting = laid.is_some() && limbs.iter().all(|l| l.way.is_none());
    for _ in 0..4 {
        let mut moved = false;
        for s in 0..2 {
            let st = p.sticks(&next[s], s);
            let (d, n) = solid.deepest(&st);
            if d < -PRESS {
                next[s].at += n * (-PRESS - d + 0.05).min(3.0);
                moved = true;
            }
            if limbs[s].passing(&goals[s]) {
                let (d, n) = solid.stuck(&st);
                if d < -0.4 {
                    next[s].at += n * (0.05 - 0.4 - d).min(3.0);
                    moved = true;
                }
                continue;
            }
            let low = solid.lowest(&st);
            if low < -0.05 {
                next[s].at.y -= low;
                moved = true;
            }
        }
        let a = p.sticks(&next[0], 0);
        let b = p.sticks(&next[1], 1);
        let (g, n) = between(&a, &b);
        // While one is being laid on the other they sink into each other slowly.
        let near = match laid {
            Some(_) if resting => GRASP,
            Some(_) => PRESS + (GRASP - PRESS) * limbs[0].there(print).min(limbs[1].there(print)).powi(3),
            None => PRESS,
        };
        if g < -near {
            let push = (-near - g + 0.05).min(4.0);
            // The one on its way gives way. Two that rest share it.
            let share = match (limbs[0].way.is_some(), limbs[1].way.is_some()) {
                (true, false) => 1.0,
                (false, true) => 0.0,
                _ => 0.5,
            };
            // Rather over than under.
            let n = (n + vec3(0.0, if n.y >= 0.0 { 0.35 } else { -0.35 }, 0.0)).normalize();
            next[0].at += n * push * share;
            next[1].at -= n * push * (1.0 - share);
            moved = true;
        }
        if !moved {
            break;
        }
    }
    // Between a hand and the wood it is the other hand that gives.
    for s in 0..2 {
        if !limbs[s].passing(&goals[s]) {
            next[s].at.y -= (solid.lowest(&p.sticks(&next[s], s)) + 0.1).min(0.0);
        }
    }
    for s in 0..2 {
        let mut d = next[s].at - limbs[s].hand.at;
        if d.length() > STRIDE && limbs[s].key != 0 {
            d = d.normalize() * STRIDE;
            next[s].at = limbs[s].hand.at + d;
        }
        // Nor does it turn over in one.
        let over = limbs[s].hand.turn.angle_between(next[s].turn);
        if over > TWIRL && limbs[s].key != 0 {
            next[s].turn = limbs[s].hand.turn.slerp(next[s].turn, TWIRL / over).normalize();
        }
        // Fingers and an elbow go further than the wrist does. Where that is too far for an eye, all of it goes less.
        let was = limbs[s].hand;
        let tips = p.sticks(&was, s);
        let mut at_elbow = Vec3::ZERO;
        for _ in 0..6 {
            let lies = limbs[s].way.is_none() && (next[s].at - was.at).length() < 0.6;
            let dir = elbow(p, solid, shoulder[s], &next[s], s, limbs[s].elbow, lies);
            at_elbow = arm_joints(p.spec.upper, p.spec.fore, shoulder[s], &p.arm(&next[s], dir))[1];
            // Fingers that open on the way go further than the hand they are on.
            let far = p.sticks(&next[s], s).iter().zip(&tips).map(|(a, b)| (a.b - b.b).length()).fold(0.0, f32::max);
            let over = limbs[s].elbow.map_or(0.0, |e| (at_elbow - e).length() / ELBOW);
            let over = over.max(far / TIP);
            if over <= 1.0 || limbs[s].key == 0 {
                break;
            }
            let k = (0.96 / over).max(0.6);
            next[s].at = was.at.lerp(next[s].at, k);
            next[s].turn = was.turn.slerp(next[s].turn, k).normalize();
            next[s].pose = mix_pose(&was.pose, &next[s].pose, k);
        }
        d = next[s].at - was.at;
        limbs[s].elbow = Some(at_elbow);
        limbs[s].speed = d;
        limbs[s].hand = next[s];
    }
}
