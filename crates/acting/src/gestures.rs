//! The library: one score for every word that `does` knows in the content files. Written for the person on
//! the left; the same score plays turned round for the one on the right, with her own differences.
//!
//! A gesture is a few strong drawings with short ways between them: something small in the other direction
//! first, the thing itself, a hold long enough to read, and back.

use crate::exactly;
use crate::hold::*;
use crate::laid::Push;
use crate::limb;
use crate::look::Look;
use crate::room;
use crate::score::{At, Gaze, Pace, Score};
use crate::shape::*;
use crate::stove;
use crate::things::{Handling::*, Kind};
use glam::{Vec3, vec3};
use interp_sim::Who;
use interp_stage::Thing;
use interp_stage::hand::HandPose;

const Z: Look = Look::ZERO;
const FAR: usize = 0;
const NEAR: usize = 1;

/// What a gesture has to know about the moment it begins in.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub who: Who,
    /// The pencil is in her far hand.
    pub pencil: bool,
    /// Lines on the pad so far.
    pub lines: f32,
    /// What is pushed over the table, if anything is.
    pub push: Push,
    /// How many fingers are shown, if anybody says so.
    pub number: Option<usize>,
    /// Any number: no two of the same gesture are quite the same.
    pub take: u32,
}

impl Scene {
    pub fn dice(&self, salt: u32) -> f32 {
        let mut h = self.take.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77) ^ 0x2F6B;
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        (h & 0xFFFF) as f32 / 65536.0
    }
    /// Around `x`, up to `by` either way.
    fn about(&self, salt: u32, x: f32, by: f32) -> f32 {
        x + (self.dice(salt) * 2.0 - 1.0) * by
    }
    fn hers(&self) -> bool {
        self.who == Who::Inspector
    }
    pub(crate) fn pick<T>(&self, his: T, hers: T) -> T {
        if self.hers() { hers } else { his }
    }
}

/// Places on the skull.
pub(crate) struct Face {
    pub mouth: Vec3,
    pub chin: Vec3,
    pub eye: Vec3,
}
pub(crate) fn face(who: Who) -> Face {
    if who == Who::Inspector {
        Face { mouth: vec3(0.0, -6.2, 8.6), chin: vec3(0.0, -10.2, 7.8), eye: vec3(3.0, 0.0, 7.6) }
    } else {
        Face { mouth: vec3(0.0, -7.15, 9.0), chin: vec3(0.0, -10.9, 8.4), eye: vec3(3.25, 0.0, 8.0) }
    }
}
pub(crate) fn on(k: On, by: By, at: Vec3, f: [f32; 3], b: [f32; 3], p: HandPose) -> Hold {
    hold(k, by, at.to_array(), f, b, p)
}
/// A place in the room as the person on the left would have it.
pub(crate) fn left(who: Who, p: Vec3) -> Vec3 {
    if who == Who::Inspector { room::turned(p) } else { p }
}

/// On the table in front of them, palm down.
pub(crate) fn lay(s: &Scene, side: usize, x: f32, z: f32, y: f32, p: HandPose) -> Hold {
    let d = s.pick(0.0, -2.0);
    if side == FAR {
        hold(On::Room, By::Wrist, [x + d, y, z], s.pick([-0.45, -0.08, 0.86], [0.45, -0.08, 0.86]), [0.0, 1.0, 0.1], p)
    } else {
        hold(On::Room, By::Wrist, [x + d, y, z], [0.95, -0.10, 0.30], [0.0, 1.0, 0.18], p)
    }
}
/// A hand in the air in front of the chest: `side` 1 is the near one.
fn air(side: usize, x: f32, y: f32, z: f32, f: [f32; 3], b: [f32; 3], p: HandPose) -> Hold {
    let k = if side == FAR { 1.0 } else { -1.0 };
    hold(On::Chest, By::Wrist, [x * k, y, z], [f[0] * k, f[1], f[2]], [b[0] * k, b[1], b[2]], p)
}

pub(crate) fn edge(s: &Scene, side: usize) -> Hold {
    limb::edge(s.who, side)
}
pub(crate) fn below(s: &Scene, side: usize) -> Hold {
    limb::below(s.who, side)
}
/// On the thigh.
fn lap(s: &Scene, side: usize, z: f32) -> Hold {
    let k = if side == FAR { 1.0 } else { -1.0 };
    let x = if side == FAR { s.pick(12.0, 6.0) } else { s.pick(-13.0, -13.0) };
    hold(On::Seat, By::Wrist, [x, -10.5, z], [-0.2 * k, -0.2, 0.95], [0.1 * k, 0.95, 0.2], RELAX)
}
/// Turned to the stove behind her, and out of the way of what she does there.
fn aside() -> Look {
    Look { twist: -47.0, lean: [0.0, 5.0], neck: [0.0, 6.0], shoulder: [2.0, 4.0], ..Z }
}
/// Her hand on the kettle where it stands.
fn grip_home(s: &Scene) -> Hold {
    on(On::Room, BAIL, left(s.who, room::KETTLE), [-0.62, 0.05, -0.78], [0.10, 0.99, 0.10], GRIP)
}
/// The middle of pouring: from `t` on over the cup, tip, wait until it is full, straighten up. With when that is
/// done. The near hand has the kettle.
fn pour(s: &Scene, c: Score, t: f32) -> (Score, f32) {
    let cup = room::cup(s.who);
    let at = |tilt: f32| {
        // The knuckles go down with the handle.
        let r = tilt * 0.7;
        let (a, b) = (room::TOWARD.cos(), room::TOWARD.sin());
        on(
            On::Room,
            BAIL,
            left(s.who, room::pouring(s.who, tilt)),
            [b, -0.10, -a],
            [a * r.sin(), r.cos(), b * r.sin()],
            GRIP,
        )
    };
    let look = Look { lean: [3.0, 0.0], pitch: 5.0, neck: [3.0, 0.0], lid: [-0.1; 2], press: 0.3, ..Z };
    let full = Look { lean: [3.0, 1.0], pitch: 7.0, roll: 4.0, press: 0.5, shoulder: [0.0, 4.0], ..look };
    let c = c
        .eyes(t, At::Spot(left(s.who, cup) + vec3(0.0, room::cup_size(s.who).1, 0.0)), 0.75)
        .body(t, 0.7, look)
        .hand(NEAR, t, 0.95, at(0.0))
        .thing(t + 1.2, Turn(Kind::Kettle, room::TIPPED + 0.08, 0.45))
        .hand_by(NEAR, t + 1.2, 0.45, at(room::TIPPED + 0.08), Pace::Soft)
        .body(t + 1.1, 0.4, full)
        .thing(t + 2.75, Turn(Kind::Kettle, 0.0, 0.3))
        .hand_by(NEAR, t + 2.92, 0.3, at(0.0), Pace::Soft)
        .eyes_free(t + 3.3);
    (c, t + 3.3)
}
/// The hand on a loose sheet: `p` is where the fingertips are.
fn sheet_tips(p: Vec3) -> Hold {
    on(On::Room, By::Tips, p, [0.92, -0.32, 0.12], [-0.25, 0.95, 0.1], FLAT)
}
/// A paper comes from somewhere: his out of a pocket, hers from under the folder. Under the near hand, and
/// how long that takes.
fn fetch(s: &Scene) -> (Score, f32) {
    let c = Score::new(1.0);
    // What stands on the table does not come from under a folder.
    if s.hers() && s.push.tall() == 0.0 {
        let c = c.hand(NEAR, 0.0, 0.42, sheet_tips(vec3(-15.5, 0.5, 11.0)));
        (c.thing(0.42, Take(Kind::Sheet, NEAR)), 0.45)
    } else {
        let c = c.hand(NEAR, 0.0, 0.33, edge(s, NEAR)).hand(NEAR, 0.34, 0.2, below(s, NEAR));
        (c.thing(0.55, Take(Kind::Sheet, NEAR)).hand(NEAR, 0.6, 0.2, edge(s, NEAR)), 0.82)
    }
}
/// A cup is moved with the hand round it, and later put back where it belongs.
fn slide_cup(s: &Scene) -> Score {
    let p = s.push;
    // Her own is on the far side of her, his glass in front of everybody.
    let (side, kind) = if p.what == Thing::Water { (NEAR, Kind::CupHis) } else { (FAR, Kind::CupHers) };
    let owner = if p.what == Thing::Water { Who::Prisoner } else { Who::Inspector };
    let (r, h) = room::cup_size(owner);
    let round = |q: Vec3| {
        let at = q * vec3(1.0, 0.0, 1.0) + vec3(0.0, h * 0.5, 0.0);
        if side == FAR {
            on(On::Room, By::Round(r), at, [0.88, -0.05, 0.10], [0.0, 0.15, -0.95], CUP)
        } else {
            on(On::Room, By::Round(r), at, [0.90, -0.05, -0.30], [0.28, 0.20, 0.93], CUP)
        }
    };
    let (from, to) = (left(s.who, room::cup(owner)), left(s.who, p.to.w_axis.truncate()));
    let you = (to - from).length() > 10.0;
    let c = Score::new(1.0)
        .eyes(0.0, At::Spot(left(s.who, room::cup(owner))), 0.5)
        .body(0.0, 0.4, Look { lean: [4.0, 1.0], pitch: 4.0, press: 0.3, ..Z })
        .hand(side, 0.0, 0.42, round(from))
        .thing(0.5, Take(kind, side))
        .hand_by(side, 0.6, 0.5, round(to), Pace::Late)
        .eyes(0.75, if you { At::You } else { At::Other }, 0.7)
        .body(0.75, 0.4, Look { lean: [5.0, 1.0], pitch: 1.0, brow_out: [0.35; 2], ..Z });
    // Yours for a while. Then she takes it back.
    let (c, back) = if you {
        let c = c.thing(1.3, Leave(kind)).home(side, 1.7, 0.5).body(1.7, 0.5, Z).eyes_free(2.4);
        (c.hand(side, 7.0, 0.45, round(to)).thing(7.5, Take(kind, side)), 7.0)
    } else {
        (c, 1.35)
    };
    let c = c
        .hand_by(side, back + 0.6, 0.5, round(from), Pace::Late)
        .thing(back + 1.2, Leave(kind))
        .home(side, back + 1.35, 0.5)
        .body(back + 1.2, 0.5, Z)
        .eyes_free(back + 1.2)
        .away(back)
        .lasting(back + 1.9);
    if side == FAR && s.pencil { free_hand(s, side, c) } else { c }
}
/// And goes back there.
fn stow(s: &Scene, c: Score, t: f32) -> Score {
    if s.hers() {
        c.hand(NEAR, t, 0.45, sheet_tips(vec3(-17.5, 0.5, 11.0)))
            .thing(t + 0.47, Gone(Kind::Sheet))
            .home(NEAR, t + 0.5, 0.45)
            .lasting(t + 1.0)
    } else {
        c.hand(NEAR, t, 0.4, edge(s, NEAR))
            .hand(NEAR, t + 0.42, 0.2, below(s, NEAR))
            .thing(t + 0.64, Gone(Kind::Sheet))
            .hand(NEAR, t + 0.67, 0.2, edge(s, NEAR))
            .home(NEAR, t + 0.88, 0.45)
            .lasting(t + 1.4)
    }
}
/// She lays the pencil down before the hand can do something else.
pub(crate) fn free_hand(s: &Scene, side: usize, score: Score) -> Score {
    if !(s.pencil && side == FAR) { score } else { score.after(0.42, lay_pencil(s)) }
}
pub fn lay_pencil(s: &Scene) -> Score {
    let (tip, end) = room::pencil_down();
    let at = left(s.who, tip.lerp(end, 0.3)) + vec3(0.0, 0.4, 0.0);
    Score::new(0.42)
        .hand(FAR, 0.0, 0.25, on(On::Room, By::Pinch, at, [0.80, -0.30, 0.52], [-0.15, 0.85, -0.45], PINCH))
        .thing(0.27, Leave(Kind::Pencil))
}
pub fn take_pencil(s: &Scene) -> Score {
    let (tip, end) = room::pencil_down();
    let at = left(s.who, tip.lerp(end, 0.3)) + vec3(0.0, 0.4, 0.0);
    Score::new(0.75)
        .hand(FAR, 0.0, 0.42, on(On::Room, By::Pinch, at, [0.80, -0.30, 0.52], [-0.15, 0.85, -0.45], PINCH))
        .thing(0.43, Take(Kind::Pencil, FAR))
        .eyes(0.0, At::Paper, 0.3)
        .eyes_free(0.5)
        .body(0.0, 0.3, Look { pitch: 5.0, ..Z })
        .body(0.45, 0.3, Z)
}

/// Words that are not for the content files. The night chooses them itself.
pub const MORE: &[&str] = &["goes", "rises", "lifts", "back", "hurries"];

/// The name of a word, if there is such a word.
pub fn known(word: &str) -> Option<&'static str> {
    interp_sim::GESTURES.iter().chain(MORE).find(|g| **g == word).copied().or_else(|| exactly::name(word))
}

pub fn gesture(word: &str, s: &Scene) -> Option<Score> {
    let f = face(s.who);
    let his = !s.hers();
    let look = |at, turn| Gaze { at, turn };
    let _ = look;
    Some(match word {
        // ------------------------------------------------------------------ with paper
        "note" if his => {
            // He has no pencil. He goes over it with a finger on the table, as if it were written there.
            let p =
                |x: f32, y: f32| hold(On::Room, By::Index, [x, y, 18.0], [0.75, -0.45, 0.5], [-0.3, 0.8, 0.5], POINT);
            Score::new(2.6)
                .eyes(0.0, At::Hands, 0.8)
                .body(
                    0.0,
                    0.5,
                    Look {
                        pitch: 9.0,
                        neck: [5.0, 0.0],
                        frown: 0.35,
                        brow_in: [0.3; 2],
                        lid: [-0.1; 2],
                        lean: [2.0, 0.0],
                        ..Z
                    },
                )
                .hand(NEAR, 0.1, 0.4, p(-24.0, 0.8))
                .hand(NEAR, 0.7, 0.6, p(-15.0, 0.6))
                .hand(NEAR, 1.4, 0.2, p(-15.0, 2.6))
                .hand(NEAR, 1.6, 0.2, p(-15.0, 0.6))
                .eyes_free(1.9)
                .body(2.0, 0.5, Z)
                .home(NEAR, 2.05, 0.45)
        }
        "note" => {
            let words = 3 + (s.dice(1) * 2.99) as usize;
            let mut c = Score::new(0.0).eyes(0.0, At::Paper, 0.55).body(
                0.0,
                0.42,
                Look {
                    pitch: 13.0,
                    roll: -3.0,
                    neck: [6.0, 0.0],
                    lean: [3.0, 0.0],
                    lid: [-0.16; 2],
                    frown: 0.18,
                    press: 0.35,
                    shoulder: [1.0, 0.0],
                    ..Z
                },
            );
            let mut t = 0.42;
            let mut line = s.lines;
            let at = |l: f32, up: f32| {
                let q = left(s.who, room::pad_at(l)) + vec3(0.0, up, 0.0);
                on(On::Room, By::Pencil, q, WRITE[0], WRITE[1], PENCIL)
            };
            c = c.hand(FAR, 0.05, 0.33, at(line, 0.6));
            for w in 0..words {
                let strokes = 2 + (s.dice(20 + w as u32) * 3.0) as usize;
                for k in 0..strokes {
                    line += 0.045;
                    let up = if k % 2 == 0 { 0.0 } else { 0.35 };
                    c = c.hand_by(FAR, t, 0.08, at(line, up), Pace::Even);
                    t += 0.085;
                }
                line += 0.02;
                c = c.hand_by(FAR, t, 0.12, at(line, 1.1), Pace::Soft);
                t += s.about(40 + w as u32, 0.17, 0.05);
            }
            // The full stop, then the pencil stays where it is while the eyes come up.
            c = c.hand_by(FAR, t, 0.08, at(line, 0.0), Pace::Fall);
            t += 0.25;
            c = c.eyes_free(t).body(t, 0.5, Look { pitch: 4.0, lid: [0.05; 2], press: 0.3, ..Z });
            c = c.hand(FAR, t + 0.1, 0.35, at(line, 3.0)).body(t + 0.8, 0.5, Z).home(FAR, t + 0.8, 0.5);
            c.len = t + 1.3;
            c.things.push((0.0, Turn(Kind::Pencil, line, 0.0)));
            c.ink = (0.42, t - 0.67);
            if s.pencil { c } else { c.after(0.75, take_pencil(s)) }
        }
        "reread" if his => {
            // Line after line, with his lips moving, and once back to the beginning of one.
            let l = |yaw: f32, jaw: f32| Look {
                pitch: 9.0,
                yaw,
                neck: [9.0, 0.0],
                lean: [9.0, 1.0],
                lid: [-0.08; 2],
                frown: 0.55,
                jaw,
                wide: -0.3 * jaw,
                ..Z
            };
            let mut c = Score::new(3.9).eyes(0.0, At::Paper, 0.75).body(0.0, 0.5, l(-9.0, 0.0));
            for (k, yaw) in [-3.0, 3.0, 9.0, -9.0, -3.0, 3.0, 9.0].into_iter().enumerate() {
                let t = 0.6 + 0.33 * k as f32;
                c = c.body(t, 0.13, l(yaw - 3.0, 0.20)).body(t + 0.16, 0.13, l(yaw, 0.03));
            }
            c.eyes_free(3.1).body(3.1, 0.6, Z)
        }
        "reread" => {
            // Turns the top sheet back by its corner and reads what was under it.
            let q = room::pad();
            let corner = |x: f32, y: f32, z: f32| left(s.who, q.transform_point3(vec3(x, y, z)));
            let c = |p: Vec3, up: f32| on(On::Room, By::Pinch, p, [0.90, 0.10 + up, -0.25], [-0.05, 0.90, 0.35], PINCH);
            let read = |x: f32, z: f32| {
                on(On::Room, By::Index, corner(x, 0.3, z), [0.85, -0.35, -0.30], [-0.2, 0.9, 0.2], POINT)
            };
            Score::new(3.9)
                .eyes(0.0, At::Paper, 0.6)
                .body(
                    0.0,
                    0.5,
                    Look { pitch: 16.0, neck: [10.0, 0.0], lean: [8.0, 2.0], lid: [-0.12; 2], frown: 0.3, ..Z },
                )
                .hand(NEAR, 0.05, 0.4, c(corner(7.4, 0.3, 5.0), 0.0))
                .thing(0.45, Turn(Kind::Page, 1.0, 0.6))
                .hand_by(NEAR, 0.45, 0.3, c(corner(2.0, 7.5, 4.8), 0.5), Pace::Soft)
                .hand_by(NEAR, 0.75, 0.32, c(corner(-6.0, 3.0, 4.6), 0.0), Pace::Fall)
                .hand(NEAR, 1.15, 0.25, read(-4.0, 3.6))
                .hand_by(NEAR, 1.45, 0.55, read(-4.0, -1.5), Pace::Even)
                .body(
                    1.5,
                    0.3,
                    Look {
                        pitch: 18.0,
                        neck: [12.0, 0.0],
                        lean: [9.0, 2.0],
                        lid: [-0.12; 2],
                        frown: 0.55,
                        brow_in: [-0.2, -0.3],
                        ..Z
                    },
                )
                .hand_by(NEAR, 2.0, 0.3, read(-2.4, 2.6), Pace::Soft)
                // Found it: the finger stays, the eyes come up.
                .eyes_free(2.55)
                .body(
                    2.5,
                    0.35,
                    Look {
                        pitch: 2.0,
                        neck: [4.0, 0.0],
                        lean: [3.0, 2.0],
                        frown: 0.3,
                        brow_out: [0.3, 0.9],
                        lid: [0.08; 2],
                        ..Z
                    },
                )
                .thing(3.2, Turn(Kind::Page, 0.0, 0.5))
                .home(NEAR, 3.2, 0.5)
                .body(3.2, 0.5, Z)
        }
        "folder" if his => {
            // It is not his to open. He puts his hand near it and takes it back.
            Score::new(2.4)
                .eyes(0.0, At::Paper, 0.7)
                .body(0.0, 0.5, Look { lean: [5.0, 0.0], pitch: 8.0, brow_in: [0.5; 2], ..Z })
                .hand(
                    NEAR,
                    0.15,
                    0.5,
                    hold(On::Room, By::Tips, [-1.0, 1.2, 8.0], [0.92, -0.25, 0.0], [0.0, 1.0, 0.2], REST),
                )
                .eyes(0.95, At::Other, 0.4)
                .home(NEAR, 1.35, 0.4)
                .body(1.35, 0.5, Look { lean: [-1.0, 0.0], shoulder: [2.0, 2.0], ..Z })
                .eyes_free(1.6)
                .body(1.95, 0.4, Z)
        }
        "folder" => {
            // Lifts the cover by its edge, sheet and all, and looks in without showing it.
            let edge = |a: f32| {
                let p = room::folder().transform_point3(vec3(-10.5 + 21.0 * a.cos(), 0.6 + 21.0 * a.sin(), 3.4));
                on(
                    On::Room,
                    By::Pinch,
                    left(s.who, p),
                    [0.75, 0.45 * a.sin(), -0.45],
                    [-0.45 * a.sin(), 0.8, 0.35],
                    PINCH,
                )
            };
            free_hand(
                s,
                FAR,
                Score::new(3.7)
                    .eyes(0.0, At::Paper, 0.6)
                    .body(0.0, 0.4, Look { pitch: 8.0, lean: [2.0, 1.0], ..Z })
                    // The other hand gets out of the way of the cover.
                    .hand(FAR, 0.0, 0.35, lay(s, FAR, -24.0, 0.0, 3.8, RELAX))
                    .home(FAR, 3.2, 0.45)
                    .hand(NEAR, 0.05, 0.4, edge(0.05))
                    .thing(0.48, Turn(Kind::Folder, 0.85, 0.5))
                    .hand(NEAR, 0.48, 0.5, edge(0.85))
                    .body(
                        0.5,
                        0.5,
                        Look {
                            pitch: 15.0,
                            roll: -9.0,
                            neck: [9.0, -3.0],
                            lean: [6.0, 3.0],
                            lid: [-0.1; 2],
                            frown: 0.4,
                            press: 0.4,
                            ..Z
                        },
                    )
                    .body(
                        1.6,
                        0.3,
                        Look {
                            pitch: 16.0,
                            roll: -9.0,
                            neck: [9.0, -3.0],
                            lean: [6.0, 3.0],
                            lid: [0.05; 2],
                            frown: 0.2,
                            brow_out: [0.6, 0.5],
                            press: 0.5,
                            ..Z
                        },
                    )
                    .eyes(2.15, At::Other, 0.3)
                    .body(2.2, 0.35, Look { pitch: 6.0, neck: [5.0, 0.0], lean: [4.0, 2.0], brow_out: [0.2, 0.5], ..Z })
                    .thing(2.65, Turn(Kind::Folder, 0.0, 0.42))
                    .hand_by(NEAR, 2.65, 0.42, edge(0.02), Pace::Fall)
                    .eyes_free(3.0)
                    .home(NEAR, 3.15, 0.45)
                    .body(3.05, 0.5, Z),
            )
        }
        "slide" if [Thing::ChippedCup, Thing::Water].contains(&s.push.what) => slide_cup(s),
        "slide" => {
            // Fingertips on it, a look, and across the table with a straight arm.
            let p = s.push;
            let top = p.tall() + 0.35;
            let at = |m: glam::Mat4| left(s.who, m.w_axis.truncate()) * vec3(1.0, 0.0, 1.0) + vec3(-3.0, top, 0.0);
            // Hers is the shorter arm: the last of the way it goes by itself.
            let end =
                at(p.to) + s.pick(vec3(0.0, 0.0, -1.0), vec3(1.0 - 0.25 * (at(p.to).x + 6.0).max(0.0), 0.0, -1.0));
            let (c, t, start) = if let Some(from) = p.from {
                let from = at(from);
                let c = Score::new(1.0).hand(NEAR, 0.0, 0.45, sheet_tips(from + vec3(0.0, 0.6, 0.0)));
                (c.thing(0.5, Take(Kind::Sheet, NEAR)), 0.32, from)
            } else {
                let (c, t) = fetch(s);
                (c, t + s.pick(0.17, 0.0), s.pick(vec3(-22.0, top, 11.0), vec3(-14.0, top, 11.0)))
            };
            let on = if s.hers() || p.from.is_some() { 0.33 } else { 0.5 };
            let c = c
                .eyes(0.0, At::Paper, 0.5)
                .body(0.0, 0.35, Look { pitch: 6.0, lean: [1.0, 0.0], ..Z })
                .hand(NEAR, t + 0.33 - on, on, sheet_tips(start))
                .hand_by(NEAR, t + 0.35, 0.7, sheet_tips(end), Pace::Late)
                .body_by(
                    t + 0.35,
                    0.6,
                    Look { pitch: 3.0, lean: [9.0, 0.0], neck: [4.0, 0.0], shoulder: [0.0, 3.0], twist: 8.0, ..Z },
                    Pace::Late,
                )
                // It stays under the fingers until the other one has seen it.
                .thing(t + 1.1, Leave(Kind::Sheet))
                .eyes(t + 1.0, At::Other, 0.6)
                .hand_by(NEAR, t + 1.55, 0.15, sheet_tips(end + vec3(0.0, 1.6, 0.0)), Pace::Quick)
                .hand_by(NEAR, t + 1.72, 0.12, sheet_tips(end), Pace::Fall)
                .eyes_free(t + 2.3)
                .body(t + 2.15, 0.55, Z);
            if p.stays {
                c.home(NEAR, t + 2.15, 0.5).lasting(t + 2.8)
            } else {
                // Seen. Back with it.
                let c = c.thing(t + 2.05, Take(Kind::Sheet, NEAR)).hand(NEAR, t + 2.1, 0.5, sheet_tips(start));
                stow(s, c, t + 2.65).away(t + 2.05)
            }
        }
        "fold" => {
            // In three: over, press, over, press.
            let c = s.pick(vec3(-23.0, 0.4, 15.0), vec3(-22.0, 2.0, 9.0));
            let at = |dx: f32, dy: f32, dz: f32| c + vec3(dx, dy, dz);
            let far = |p: Vec3| {
                on(On::Room, By::Pinch, p, s.pick([-0.35, -0.30, 0.88], [0.05, -0.30, 0.95]), [0.0, 0.95, 0.3], PINCH)
            };
            let near = |p: Vec3| on(On::Room, By::Tips, p, [0.92, -0.35, -0.1], [-0.2, 0.95, 0.15], FLAT);
            let (f, t) = fetch(s);
            let c = f
                .eyes(0.0, At::Paper, 0.6)
                .body(
                    0.0,
                    0.4,
                    s.pick(
                        Look { pitch: 7.0, neck: [5.0, 0.0], lean: [3.0, 0.0], lid: [-0.12; 2], press: 0.5, ..Z },
                        // Her back stays straight: she looks at it along her nose.
                        Look {
                            pitch: 9.0,
                            neck: [-5.0, 0.0],
                            lean: [-4.0, 0.0],
                            lid: [-0.22; 2],
                            brow_out: [0.45; 2],
                            press: 0.6,
                            ..Z
                        },
                    ),
                )
                .hand(NEAR, t, 0.35, sheet_tips(at(-3.0, 0.3, 0.0)))
                .thing(t + 0.37, Bring(Kind::Sheet, c.to_array()))
                .hand(FAR, t, 0.4, far(at(6.0, 0.6, -4.0)))
                .hand(NEAR, t + 0.4, 0.2, near(at(-7.0, 0.5, 2.0)))
                .thing(t + 0.5, Turn(Kind::Sheet, 1.0, 0.35))
                .hand_by(FAR, t + 0.5, 0.2, far(at(3.0, 4.6, -4.0)), Pace::Soft)
                .hand_by(FAR, t + 0.7, 0.18, far(at(-0.5, 0.8, -4.0)), Pace::Fall)
                // The crease, with the side of the thumb.
                .hand(NEAR, t + 0.9, 0.2, near(at(-1.5, 0.6, -3.0)))
                .hand_by(NEAR, t + 1.12, 0.3, near(at(-1.5, 0.6, 4.0)), Pace::Even)
                .thing(t + 1.5, Turn(Kind::Sheet, 2.0, 0.35))
                .hand(FAR, t + 1.3, 0.2, far(at(4.5, 1.4, -4.0)))
                .hand_by(FAR, t + 1.52, 0.18, far(at(1.0, 4.2, -4.0)), Pace::Soft)
                .hand_by(FAR, t + 1.7, 0.18, far(at(-2.0, 0.9, -4.0)), Pace::Fall)
                .hand(NEAR, t + 1.8, 0.18, near(at(-3.0, 0.7, -3.0)))
                .hand_by(NEAR, t + 2.0, 0.3, near(at(-3.0, 0.7, 4.0)), Pace::Even)
                .home(FAR, t + 2.35, 0.45)
                .eyes_free(t + 2.6)
                .body(t + 2.35, 0.5, Look { pitch: 3.0, press: 0.4, ..Z })
                .hand(NEAR, t + 2.4, 0.2, sheet_tips(at(-3.0, 0.3, 0.0)))
                .thing(t + 2.62, Take(Kind::Sheet, NEAR))
                .body(t + 3.2, 0.5, Z);
            free_hand(s, FAR, stow(s, c, t + 2.65).away(t + 2.62))
        }
        "pencil_down" if his => {
            // Whatever his hands were doing, they stop. Flat on the table.
            Score::new(2.2)
                .hand_by(NEAR, 0.0, 0.33, lay(s, NEAR, -38.0, 15.0, 4.0, FLAT), Pace::Fall)
                .body(0.0, 0.3, Look { neck: [-3.0, 0.0], brow_out: [0.4; 2], shoulder: [1.5; 2], ..Z })
                .eyes(0.2, At::Other, 0.75)
                .body(1.4, 0.6, Z)
                .home(NEAR, 1.6, 0.5)
                .eyes_free(1.9)
        }
        "pencil_down" => {
            // Laid down parallel to the page, and the hand beside it. Then there is nothing between her and them.
            let c = Score::new(2.6)
                .body(0.0, 0.4, Look { pitch: 6.0, ..Z })
                .eyes(0.0, At::Paper, 0.3)
                .eyes(0.35, At::You, 0.8)
                .hand(
                    FAR,
                    0.05,
                    0.4,
                    hold(On::Room, By::Wrist, [-27.0, 3.8, 1.0], [-0.02, -0.06, 1.0], [0.0, 1.0, 0.1], FLAT),
                )
                .body(
                    0.4,
                    0.45,
                    Look { pitch: -2.0, neck: [-2.0, 0.0], lean: [-2.0, 0.0], brow_out: [0.3; 2], press: 0.3, ..Z },
                )
                .eyes_free(2.1)
                .body(2.0, 0.6, Z)
                .home(FAR, 2.1, 0.5);
            let c = c.after(0.42, lay_pencil(s));
            // Does it lie there already, she takes it up for it. Nobody would see it otherwise.
            if s.pencil { c } else { c.after(0.75, take_pencil(s)) }
        }
        "tap" => {
            let mut c = Score::new(0.0).eyes(0.0, At::You, 0.45).body(
                0.0,
                0.3,
                Look { roll: -4.0, press: 0.5, lid: [-0.08; 2], brow_out: [0.0, 0.5], frown: 0.2, ..Z },
            );
            // The near hand, on the light wood: the wrist stays down and the forefinger falls from as high as it goes.
            let side = NEAR;
            let at = |up: f32| {
                let mut p = REST;
                p.f[0] = [0.10 - up * 0.10, 0.40 - up * 0.05, 0.2, 0.05];
                let f = [0.95, -0.12 + up * 0.075, 0.12];
                hold(On::Room, By::Wrist, s.pick([-35.0, 4.2, 20.5], [-39.0, 3.9, 20.0]), f, [-f[1], 1.0, 0.22], p)
            };
            c = c.hand(side, 0.0, 0.3, at(4.6));
            // Three times: down in one print, a moment there, up in two, and long enough up there to be seen.
            let mut t = 0.42;
            for k in 0..3 {
                c = c.hand_by(side, t, 0.085, at(0.0), Pace::Fall);
                if k < 2 {
                    c = c.hand_by(side, t + 0.17, 0.17, at(4.6), Pace::Soft);
                }
                t += 0.5;
            }
            c = c.body(t, 0.5, Z).eyes_free(t).home(side, t + 0.1, 0.4);
            c.len = t + 0.6;
            c
        }
        "count" => {
            // Fingers up one after another, back of the hand to you, and he looks at them as if they might disagree.
            let n = s.number.unwrap_or(3 + (s.dice(3) * 2.99) as usize);
            let at = |k: usize, up: f32| {
                hold(
                    On::Room,
                    By::Wrist,
                    [s.pick(-40.0, -39.0), s.pick(13.0, 13.0) + up, 27.0],
                    [0.10, 0.98, -0.10],
                    [0.0, 0.10, 1.0],
                    if k == 0 { FIST } else { count(k) },
                )
            };
            let mut c = Score::new(0.0)
                .eyes(0.0, At::Hands, 0.7)
                .body(
                    0.0,
                    0.4,
                    Look { pitch: -2.0, neck: [-2.0, 0.0], brow_in: [0.4; 2], brow_out: [0.4; 2], roll: 4.0, ..Z },
                )
                .hand(NEAR, 0.0, 0.42, at(0, 0.0));
            let look = |d: f32| Look {
                pitch: -2.0 + d * 5.0,
                neck: [-2.0, 0.0],
                brow_in: [0.4; 2],
                brow_out: [0.4; 2],
                roll: 4.0,
                jaw: 0.08 * d,
                ..Z
            };
            let mut t = 0.5;
            // Every one gets its time: down a little, the finger out, up again and stop.
            for k in 1..=n {
                c = c.hand_by(NEAR, t, 0.09, at(k - 1, -2.2), Pace::Fall).hand_by(
                    NEAR,
                    t + 0.1,
                    0.12,
                    at(k, 0.0),
                    Pace::Late,
                );
                c = c.body(t, 0.1, look(1.0)).body(t + 0.12, 0.16, look(0.0));
                t += s.about(60 + k as u32, 0.56, 0.05);
            }
            // So many. Then it is a fist again and not a hand that says stop.
            c = c.eyes(t - 0.25, At::Other, 0.6).hand(NEAR, t + 0.35, 0.17, at(0, -1.0));
            c = c.eyes_free(t + 0.8).home(NEAR, t + 0.6, 0.5).body(t + 0.6, 0.5, Z);
            c.len = t + 1.15;
            c
        }
        // ------------------------------------------------------------------ eyes
        // The eyes, there and back, and only as much of the head as they need to get there.
        "glance" => Score::new(1.3)
            .eyes(0.0, At::You, 0.0)
            .body(0.0, 0.17, Look { lid: [0.45; 2], brow_out: [0.6, 0.4], ..Z })
            .eyes_free(0.8)
            .body(0.8, 0.25, Z),
        // Full in the face, and no lid moves.
        "stare" => Score::new(3.4)
            .eyes(0.0, At::You, 1.0)
            .still(0.3, 2.9)
            .body(
                0.05,
                0.4,
                Look {
                    neck: [6.0, 0.0],
                    lean: [4.0, 0.0],
                    pitch: 3.0,
                    frown: 0.35,
                    press: 0.6,
                    brow_in: [-0.35; 2],
                    lid: [0.2; 2],
                    lower: [-0.1; 2],
                    twist: -9.0,
                    ..Z
                },
            )
            .body(2.8, 0.55, Z)
            .eyes_free(2.95),
        "watch_mouth" => {
            // Head forward and on one side like somebody who hears badly, eyes narrow, and the lips try it.
            let l = |jaw: f32, wide: f32, press: f32| Look {
                roll: 13.0,
                neck: [11.0, -3.0],
                lean: [7.0, -4.0],
                // Her chin stays up, or all of it is hair.
                pitch: s.pick(3.0, -9.0),
                lid: [-0.36; 2],
                lower: [-0.3; 2],
                frown: 0.6,
                brow_in: [-0.5; 2],
                jaw,
                wide,
                press,
                ..Z
            };
            Score::new(2.8)
                .eyes(0.0, At::Mouth, 0.9)
                .body(0.05, 0.4, l(0.0, 0.0, 0.0))
                .body(1.0, 0.12, l(0.16, -0.3, 0.0))
                .body(1.2, 0.12, l(0.02, 0.3, 0.0))
                .body(1.45, 0.12, l(0.13, -0.1, 0.0))
                .body(1.65, 0.15, l(0.0, 0.0, 0.4))
                .eyes_free(2.35)
                .body(2.3, 0.5, Z)
        }
        "look_across" => Score::new(2.7)
            .eyes(0.0, At::Other, 0.95)
            .body(
                0.1,
                0.45,
                // The whole of them turns, and the chin goes first.
                Look {
                    neck: [6.0, 0.0],
                    pitch: -3.0,
                    twist: 17.0,
                    lean: [7.0, 2.0],
                    shoulder: [0.0, 3.0],
                    brow_out: [0.8, 0.4],
                    lid: [0.10; 2],
                    ..Z
                },
            )
            .eyes_free(2.2)
            .body(2.1, 0.55, Z),
        "look_down" => Score::new(2.6)
            .eyes(0.0, s.pick(At::Hands, At::Spot(vec3(-26.0, 0.0, 8.0))), s.pick(0.2, 0.6))
            .body(
                0.0,
                0.5,
                // The chest gives way and the head hangs from it.
                Look {
                    pitch: 21.0,
                    neck: [10.0, 0.0],
                    lean: [-5.0, 0.0],
                    lid: [-0.2; 2],
                    brow_in: [0.4; 2],
                    shoulder: [-4.0; 2],
                    ..Z
                },
            )
            .eyes_free(2.05)
            .body(2.0, 0.55, Z),
        "look_window" => Score::new(3.0)
            // His head stops short of it and the eyes go on, or there is no face left to see.
            .eyes(0.0, At::Window, s.pick(0.6, 0.9))
            .body(
                0.1,
                0.6,
                Look {
                    neck: [-3.0, 0.0],
                    twist: s.pick(-22.0, 4.0),
                    lean: [-1.0, s.pick(-3.0, 1.0)],
                    brow_in: [0.35; 2],
                    brow_out: [0.35; 2],
                    shoulder: [1.0, -1.0],
                    jaw: 0.05,
                    ..Z
                },
            )
            .eyes_free(2.35)
            .body(2.3, 0.6, Z),
        "look_tape" => Score::new(2.4)
            .eyes(0.0, At::Tape, 0.6)
            .body(
                0.1,
                0.4,
                Look { neck: [4.0, 0.0], lean: [2.0, 1.0], lid: [0.12; 2], brow_in: [0.2; 2], press: 0.3, ..Z },
            )
            // And to you, quickly: is it on?
            .eyes(1.5, At::You, 0.25)
            .eyes_free(2.0)
            .body(1.9, 0.45, Z),
        "look_paper" => Score::new(3.0)
            .eyes(0.0, At::Paper, 0.75)
            .body(0.0, 0.5, Look { pitch: 6.0, neck: [9.0, 0.0], lean: [9.0, 2.0], lid: [-0.1; 2], frown: 0.35, ..Z })
            .body(
                1.2,
                0.35,
                Look {
                    pitch: 8.0,
                    roll: 11.0,
                    neck: [10.0, 3.0],
                    lean: [10.0, 2.0],
                    lid: [-0.1; 2],
                    frown: 0.45,
                    brow_in: [0.2, -0.2],
                    ..Z
                },
            )
            .eyes_free(2.5)
            .body(2.4, 0.55, Z),
        // ------------------------------------------------------------------ body
        "lean_in" => Score::new(3.3)
            .body(0.0, 0.2, Look { lean: [-1.0, 0.0], ..Z })
            .body(
                0.17,
                0.5,
                Look {
                    lean: [14.0, 0.0],
                    neck: [8.0, 0.0],
                    shoulder: [3.0; 2],
                    frown: 0.2,
                    lid: [0.08; 2],
                    pitch: -4.0,
                    ..Z
                },
            )
            .body(2.6, 0.7, Z),
        "lean_back" => Score::new(3.6)
            .body(0.0, 0.17, Look { lean: [1.5, 0.0], breath: 0.4, ..Z })
            .body(
                0.17,
                0.6,
                Look {
                    lean: [-15.0, 0.0],
                    neck: [-6.0, 0.0],
                    pitch: -8.0,
                    shoulder: [-1.5; 2],
                    brow_out: [0.3, 0.5],
                    lid: [-0.14; 2],
                    breath: -0.4,
                    ..Z
                },
            )
            .both(
                0.25,
                0.55,
                lay(s, FAR, s.pick(-30.0, -31.0), 0.0, 4.0, RELAX),
                lay(s, NEAR, s.pick(-48.0, -48.5), 9.0, 4.0, RELAX),
            )
            .body(2.8, 0.75, Z)
            .both_home(2.9, 0.6)
            .pencilled(s),
        "sit_up" => Score::new(2.4)
            .body(0.0, 0.17, Look { lean: [2.0, 0.0], neck: [2.0, 0.0], shoulder: [-1.0; 2], ..Z })
            .body_by(
                0.15,
                0.36,
                Look {
                    lean: [-8.0, 0.0],
                    neck: [-13.0, 0.0],
                    pitch: -2.0,
                    shoulder: [4.0; 2],
                    breath: 0.8,
                    brow_out: [0.7; 2],
                    brow_in: [0.4; 2],
                    lid: [0.22; 2],
                    ..Z
                },
                Pace::Quick,
            )
            .body(
                0.6,
                0.3,
                Look {
                    lean: [-7.0, 0.0],
                    neck: [-11.0, 0.0],
                    shoulder: [0.0; 2],
                    breath: 0.3,
                    brow_out: [0.4; 2],
                    lid: [0.12; 2],
                    ..Z
                },
            )
            .body(1.7, 0.7, Z),
        "shift" => {
            let k = if s.dice(5) < 0.5 { 1.0 } else { -1.0 };
            Score::new(1.7)
                .body(
                    0.0,
                    0.25,
                    Look {
                        lean: [5.0, 4.5 * k],
                        shoulder: [4.0 + 2.5 * k, 4.0 - 2.5 * k],
                        neck: [3.0, -4.0 * k],
                        pitch: 4.0,
                        ..Z
                    },
                )
                .body(
                    0.28,
                    0.35,
                    Look {
                        lean: [-4.0, -7.0 * k],
                        twist: 8.0 * k,
                        shoulder: [1.0 - 3.5 * k, 1.0 + 3.5 * k],
                        neck: [-2.0, 5.0 * k],
                        pitch: -2.0,
                        press: 0.3,
                        breath: 0.4,
                        ..Z
                    },
                )
                .body(0.75, 0.3, Look { lean: [0.0, -1.5 * k], twist: 2.0 * k, shoulder: [-1.0; 2], breath: -0.2, ..Z })
                .body(1.1, 0.5, Z)
        }
        "freeze" => {
            // The hand was about to do something. It stops in the air, and so does everything else. Only the eyes
            // are wide. Then the hand goes back as if nothing had been.
            let up = hold(
                On::Room,
                By::Wrist,
                s.pick([-40.0, 9.5, 15.0], [-43.0, 9.0, 14.0]),
                [0.93, 0.06, 0.32],
                [-0.1, 0.98, 0.2],
                RELAX,
            );
            let stop = Look {
                lid: [0.7; 2],
                lower: [0.25; 2],
                brow_out: [0.45; 2],
                brow_in: [0.4; 2],
                shoulder: [3.0; 2],
                press: 0.4,
                breath: 0.4,
                flare: 0.5,
                ..Z
            };
            Score::new(2.7)
                .hand_by(NEAR, 0.0, 0.25, up, Pace::Even)
                .still(0.25, 1.7)
                .body_by(0.17, 0.09, stop, Pace::Even)
                .body(1.7, 0.6, Look { breath: -0.5, shoulder: [-0.5; 2], ..Z })
                .home(NEAR, 1.75, 0.6)
                .body(2.35, 0.3, Z)
        }
        "shrug" => {
            // The near one across the picture: from your chair a hand held out to the side is four stumps.
            let open = |side: usize, up: f32| {
                if side == FAR {
                    air(side, 19.0, 8.0 + up, 21.0, [0.62, 0.22, 0.75], [0.10, -0.97, 0.25], OFFER)
                } else {
                    hold(On::Chest, By::Wrist, [-19.0, 8.0 + up, 17.0], [0.30, 0.25, 0.92], [0.22, -0.93, -0.20], OFFER)
                }
            };
            free_hand(
                s,
                FAR,
                Score::new(2.3)
                    .body(0.0, 0.17, Look { shoulder: [-1.0; 2], ..Z })
                    .both(0.05, 0.33, open(FAR, 0.0), open(NEAR, 0.0))
                    .body_by(
                        0.12,
                        0.33,
                        Look {
                            shoulder: [9.5, 10.5],
                            roll: -13.0,
                            neck: [3.0, -6.0],
                            lean: [-3.0, 1.5],
                            brow_in: [0.8; 2],
                            brow_out: [0.9; 2],
                            corner: [-0.8; 2],
                            pout: 0.7,
                            press: 0.3,
                            lid: [-0.12; 2],
                            ..Z
                        },
                        Pace::Quick,
                    )
                    .hand(FAR, 0.42, 0.2, open(FAR, -1.0))
                    .hand(NEAR, 0.42, 0.2, open(NEAR, -1.0))
                    .body(1.25, 0.35, Look { roll: -4.0, corner: [-0.3; 2], ..Z })
                    .both_home(1.3, 0.42)
                    .body(1.7, 0.5, Z),
            )
        }
        "nod" => {
            let k = s.pick(1.0, 0.95);
            Score::new(1.7)
                .body(0.0, 0.15, Look { pitch: -6.0 * k, neck: [-2.0, 0.0], ..Z })
                .body(0.16, 0.18, Look { pitch: 19.0 * k, neck: [7.0, 0.0], lid: [-0.35; 2], ..Z })
                .body(0.42, 0.2, Look { pitch: -4.0 * k, ..Z })
                .body(0.66, 0.18, Look { pitch: 13.0 * k, neck: [5.0, 0.0], lid: [-0.2; 2], ..Z })
                .body(0.92, 0.2, Look { pitch: -1.0, ..Z })
                .body(1.1, 0.2, Look { pitch: 4.0 * k, ..Z })
                .body(1.35, 0.3, Z)
        }
        "shake_head" => {
            let k = s.pick(1.0, 0.8);
            let l = |y: f32, r: f32| Look {
                yaw: y * k,
                roll: r,
                pitch: 2.0,
                brow_in: [0.2, 0.2],
                press: 0.4,
                corner: [-0.2; 2],
                lid: [-0.1; 2],
                ..Z
            };
            Score::new(2.0)
                .body(0.0, 0.17, l(10.0, 1.0))
                .body(0.19, 0.25, l(-26.0, -3.0))
                .body(0.5, 0.25, l(12.0, 2.0))
                .body(0.8, 0.25, l(-20.0, -2.0))
                .body(1.06, 0.25, l(5.0, 0.5))
                .body(1.35, 0.4, Z)
        }
        "wince" => Score::new(1.5)
            .body_by(
                0.0,
                0.12,
                Look {
                    yaw: -12.0,
                    roll: -7.0,
                    pitch: 6.0,
                    neck: [-3.0, -4.0],
                    lid: [-1.3; 2],
                    lower: [-0.35; 2],
                    cheek: 0.9,
                    corner: [0.25, 0.5],
                    wide: 0.8,
                    upper_lip: 0.8,
                    frown: 1.1,
                    brow_in: [-0.6; 2],
                    brow_out: [-0.5; 2],
                    shoulder: [8.0, 9.0],
                    lean: [-5.0, -4.0],
                    ..Z
                },
                Pace::Quick,
            )
            .body(
                0.45,
                0.25,
                Look {
                    yaw: -8.0,
                    roll: -4.0,
                    pitch: 4.0,
                    lid: [-0.5; 2],
                    cheek: 0.5,
                    wide: 0.4,
                    frown: 0.8,
                    shoulder: [3.0, 3.0],
                    lean: [-2.0, -1.0],
                    ..Z
                },
            )
            .body(0.95, 0.45, Z),
        "whisper" => {
            // Over to you, with the other hand between the words and whoever should not hear them.
            let m = f.mouth;
            let shield =
                on(On::Head, By::Palm, m + vec3(7.6, -6.2, 1.6), [-0.10, 0.94, 0.30], [0.86, 0.05, -0.50], PALM);
            free_hand(
                s,
                FAR,
                Score::new(3.0)
                    .eyes(0.0, At::Other, 0.2)
                    .eyes(0.4, At::You, 0.75)
                    .body(
                        0.05,
                        0.6,
                        Look {
                            lean: [6.0, -9.0],
                            twist: -14.0,
                            neck: [6.0, -5.0],
                            roll: -5.0,
                            shoulder: [3.0, 1.0],
                            lid: [-0.1; 2],
                            brow_in: [0.3; 2],
                            jaw: 0.08,
                            ..Z
                        },
                    )
                    .hand(FAR, 0.15, 0.55, shield)
                    .eyes(1.7, At::Other, 0.1)
                    .eyes_free(2.2)
                    .home(FAR, 2.2, 0.5)
                    .body(2.2, 0.65, Z),
            )
        }
        // ------------------------------------------------------------------ hands
        "hide_hands" => {
            free_hand(
                s,
                FAR,
                Score::new(6.6)
                    .hand(FAR, 0.0, 0.42, edge(s, FAR))
                    .hand(NEAR, 0.17, 0.42, edge(s, NEAR))
                    .hand_by(FAR, 0.42, 0.25, below(s, FAR), Pace::Even)
                    .hand_by(NEAR, 0.6, 0.25, below(s, NEAR), Pace::Even)
                    .hand(FAR, 0.68, 0.25, lap(s, FAR, 14.0))
                    .hand(NEAR, 0.86, 0.25, lap(s, NEAR, 14.0))
                    // Back to make room for them, and then small.
                    .body(0.0, 0.42, Look { lean: [-4.0, 0.0], neck: [4.0, 0.0], shoulder: [1.0, 1.0], ..Z })
                    .body(
                        0.8,
                        0.5,
                        Look { shoulder: [4.0, 4.0], lean: [-1.0, 0.0], neck: [5.0, 0.0], pitch: 3.0, press: 0.3, ..Z },
                    )
                    .eyes(0.0, At::Hands, 0.3)
                    .eyes(0.5, At::Other, 0.4)
                    .eyes_free(1.2)
                    // They stay there.
                    .holds(4.7)
                    .body(4.8, 0.33, Look { lean: [-4.0, 0.0], neck: [4.0, 0.0], shoulder: [1.0, 1.0], ..Z })
                    .hand(NEAR, 4.8, 0.25, below(s, NEAR))
                    .hand(FAR, 5.0, 0.25, below(s, FAR))
                    .hand_by(NEAR, 5.06, 0.25, edge(s, NEAR), Pace::Even)
                    .hand_by(FAR, 5.26, 0.25, edge(s, FAR), Pace::Even)
                    .home(NEAR, 5.35, 0.5)
                    .home(FAR, 5.55, 0.5)
                    .body(5.6, 0.7, Z),
            )
        }
        "open_hands" => {
            // Both point across the picture, and the palms lean towards you. A hand that points at you is a fist.
            let palm = |side: usize| {
                if side == FAR {
                    hold(
                        On::Room,
                        By::Wrist,
                        s.pick([-13.5, 11.0, 2.5], [-21.0, 11.0, 4.5]),
                        [0.93, 0.12, 0.30],
                        [0.12, -0.90, -0.42],
                        OFFER,
                    )
                } else {
                    hold(
                        On::Room,
                        By::Wrist,
                        s.pick([-37.5, 9.6, 18.0], [-42.0, 9.4, 18.0]),
                        [0.90, 0.10, 0.36],
                        [0.05, -0.93, -0.30],
                        OFFER,
                    )
                }
            };
            let up = |h: Hold| h.moved([0.0, 5.0, 0.0]);
            free_hand(
                s,
                FAR,
                Score::new(3.0)
                    // The far one has to turn over on the way.
                    .hand(FAR, 0.0, 0.58, up(palm(FAR)))
                    .hand(NEAR, 0.05, 0.45, up(palm(NEAR)))
                    .both(0.6, 0.2, palm(FAR), palm(NEAR))
                    .body(
                        0.05,
                        0.4,
                        Look {
                            shoulder: [2.0, 2.0],
                            brow_in: [0.7; 2],
                            brow_out: [0.5; 2],
                            neck: [-2.0, 0.0],
                            pitch: -2.0,
                            lean: [2.0, 0.0],
                            lid: [0.1; 2],
                            ..Z
                        },
                    )
                    .eyes(0.2, At::Other, 0.7)
                    .eyes_free(1.6)
                    .both_home(2.2, 0.5)
                    .body(2.2, 0.6, Z),
            )
        }
        "point" => {
            // The whole arm behind one finger.
            let (h0, h1) = (
                air(NEAR, 13.0, 15.0, 19.0, [0.35, 0.25, 0.9], [0.0, 0.95, 0.2], POINT),
                hold(
                    On::Room,
                    By::Index,
                    s.pick([2.0, 25.0, 12.0], [-3.0, 24.0, 12.0]),
                    [0.95, 0.10, -0.12],
                    [-0.1, 0.85, 0.5],
                    POINT,
                ),
            );
            Score::new(2.3)
                .eyes(0.0, At::Other, 0.85)
                .hand(NEAR, 0.0, 0.3, h0)
                .hand_by(NEAR, 0.3, 0.25, h1, Pace::Quick)
                .body_by(
                    0.25,
                    0.3,
                    Look {
                        lean: [5.0, 0.0],
                        twist: 14.0,
                        neck: [4.0, 0.0],
                        shoulder: [0.0, 3.0],
                        frown: 0.4,
                        brow_in: [-0.3; 2],
                        ..Z
                    },
                    Pace::Quick,
                )
                .hand_by(NEAR, 0.75, 0.12, h1.moved([0.0, 1.4, 0.0]), Pace::Quick)
                .hand_by(NEAR, 0.9, 0.12, h1.moved([1.5, 0.0, 0.0]), Pace::Fall)
                .home(NEAR, 1.55, 0.45)
                .eyes_free(1.8)
                .body(1.55, 0.6, Z)
        }
        "rub_knee" => {
            let knee = |z: f32| lap(s, NEAR, z + 8.0);
            let c = Score::new(4.3).hand(NEAR, 0.0, 0.38, edge(s, NEAR));
            let c = c.hand_by(NEAR, 0.38, 0.22, below(s, NEAR), Pace::Even).hand(NEAR, 0.6, 0.2, knee(8.0));
            let mut c = c.eyes(0.3, At::Nowhere, 0.5).body(0.0, 0.4, Look { lean: [-2.0, -3.0], ..Z }).body(
                0.45,
                0.35,
                Look { lean: [4.0, -3.0], shoulder: [0.0, -3.0], neck: [3.0, 2.0], press: 0.4, ..Z },
            );
            for k in 0..4 {
                let t = 0.8 + 0.55 * k as f32;
                c = c
                    .hand(NEAR, t, 0.25, knee(15.0))
                    .hand(NEAR, t + 0.28, 0.25, knee(8.0))
                    .body(t, 0.25, Look { lean: [6.5, -3.5], shoulder: [0.5, -4.5], neck: [4.0, 2.0], press: 0.4, ..Z })
                    .body(
                        t + 0.28,
                        0.25,
                        Look { lean: [3.0, -3.0], shoulder: [0.0, -1.0], neck: [3.0, 2.0], press: 0.4, ..Z },
                    );
            }
            c.hand(NEAR, 3.05, 0.2, below(s, NEAR))
                .hand_by(NEAR, 3.27, 0.25, edge(s, NEAR), Pace::Even)
                .home(NEAR, 3.55, 0.5)
                .eyes_free(3.0)
                .body(3.05, 0.35, Look { lean: [-3.0, -2.0], ..Z })
                .body(3.6, 0.6, Z)
        }
        "touch_chin" => {
            let at = |dx: f32, dy: f32| {
                on(
                    On::Head,
                    By::Pinch,
                    f.chin + vec3(dx - 0.6, dy - 0.4, 1.0),
                    [0.42, 0.88, -0.22],
                    [-0.62, 0.20, 0.76],
                    CHIN,
                )
            };
            Score::new(3.4)
                .hand(NEAR, 0.0, 0.5, at(0.0, 0.0))
                .eyes(0.2, At::Spot(vec3(20.0, 58.0, 60.0)), 0.55)
                .body(
                    0.1,
                    0.5,
                    Look {
                        lean: [4.0, -1.5],
                        roll: -5.0,
                        neck: [4.0, -2.0],
                        pitch: 2.0,
                        pout: 0.3,
                        lid: [-0.08; 2],
                        frown: 0.25,
                        brow_out: [0.0, 0.5],
                        ..Z
                    },
                )
                .hand(NEAR, 1.0, 0.25, at(-1.2, -0.6))
                .hand(NEAR, 1.35, 0.25, at(0.6, 0.0))
                .hand(NEAR, 1.7, 0.25, at(-0.8, -0.6))
                .eyes_free(2.2)
                .home(NEAR, 2.65, 0.5)
                .body(2.65, 0.6, Z)
        }
        "rub_eyes" => {
            // Thumb and forefinger into the corners of the eyes; hers go under the glasses.
            let at = |dx: f32, dy: f32| {
                on(
                    On::Head,
                    By::Pinch,
                    vec3(dx, -0.6 + dy, f.eye.z + 2.0),
                    [0.28, 0.88, -0.38],
                    [-0.25, 0.38, 0.9],
                    CHIN,
                )
            };
            Score::new(3.2)
                .eyes(0.0, At::Hands, 0.6)
                .hand(NEAR, 0.05, 0.45, at(0.0, 0.0))
                .body(
                    0.0,
                    0.5,
                    Look {
                        pitch: 12.0,
                        neck: [9.0, 0.0],
                        lean: [6.0, 0.0],
                        lid: [-1.4; 2],
                        frown: 0.7,
                        brow_in: [0.4; 2],
                        shoulder: [-1.0, 1.0],
                        corner: [-0.3; 2],
                        press: 0.3,
                        ..Z
                    },
                )
                .hand(NEAR, 0.7, 0.2, at(0.9, -0.5))
                .hand(NEAR, 0.95, 0.2, at(-0.9, 0.3))
                .hand(NEAR, 1.2, 0.2, at(0.8, -0.3))
                .hand(NEAR, 1.45, 0.25, at(-0.2, 0.6))
                .body(
                    1.9,
                    0.35,
                    Look {
                        pitch: 6.0,
                        neck: [5.0, 0.0],
                        lean: [4.0, 0.0],
                        lid: [-0.35; 2],
                        frown: 0.3,
                        breath: -0.3,
                        ..Z
                    },
                )
                .home(NEAR, 1.95, 0.5)
                .eyes_free(2.4)
                .body(2.5, 0.6, Z)
        }
        "cover_face" => {
            let at = |side: usize, y: f32| {
                let k = if side == FAR { 1.0 } else { -1.0 };
                on(
                    On::Head,
                    By::Palm,
                    vec3(3.6 * k, -3.0 + y, f.eye.z + 2.6),
                    [-0.25 * k, 0.95, -0.18],
                    [0.35 * k, 0.12, 0.93],
                    COVER,
                )
            };
            free_hand(
                s,
                FAR,
                Score::new(4.6)
                    .veiled()
                    .eyes(0.0, At::Spot(vec3(-14.0, 0.0, 26.0)), 0.8)
                    .body(
                        0.0,
                        0.55,
                        Look {
                            pitch: 16.0,
                            neck: [16.0, 0.0],
                            lean: [11.0, 0.0],
                            lid: [-1.3; 2],
                            brow_in: [1.0; 2],
                            frown: 0.5,
                            corner: [-0.8; 2],
                            shoulder: [3.0, 3.0],
                            ..Z
                        },
                    )
                    .hand(FAR, 0.05, 0.5, at(FAR, 0.0))
                    .hand(NEAR, 0.12, 0.5, at(NEAR, 0.0))
                    .body(
                        1.1,
                        0.5,
                        Look {
                            pitch: 18.0,
                            neck: [18.0, 0.0],
                            lean: [13.0, 0.0],
                            lid: [-1.3; 2],
                            brow_in: [1.0; 2],
                            frown: 0.5,
                            corner: [-0.8; 2],
                            shoulder: [5.0, 5.0],
                            breath: 0.8,
                            ..Z
                        },
                    )
                    .body(
                        1.7,
                        0.7,
                        Look {
                            pitch: 18.0,
                            neck: [18.0, 0.0],
                            lean: [13.0, 0.0],
                            lid: [-1.3; 2],
                            brow_in: [1.0; 2],
                            frown: 0.5,
                            corner: [-0.8; 2],
                            shoulder: [1.0, 1.0],
                            breath: -0.4,
                            ..Z
                        },
                    )
                    // Down over the face, and off.
                    .hand(FAR, 2.9, 0.4, at(FAR, -4.5))
                    .hand(NEAR, 2.9, 0.4, at(NEAR, -4.5))
                    .body(
                        2.9,
                        0.6,
                        Look { pitch: 8.0, neck: [9.0, 0.0], lean: [6.0, 0.0], lid: [-0.2; 2], brow_in: [0.6; 2], ..Z },
                    )
                    .eyes_free(3.5)
                    .both_home(3.35, 0.55)
                    .body(3.7, 0.8, Z),
            )
        }
        "glasses" if his => return gesture("rub_eyes", s),
        "glasses" => {
            let hinge = vec3(-5.6, -1.1, 6.6);
            let grab = |p: Vec3| on(On::Head, By::Pinch, p, [0.42, 0.70, 0.35], [-0.80, 0.15, 0.55], PINCH);
            let held = |x: f32, y: f32, tip: f32| {
                hold(On::Chest, By::Pinch, [x, y, 21.0], [0.70, 0.35 + tip, 0.45], [-0.45, 0.45, 0.75], PINCH)
            };
            let rub = |x: f32, y: f32| {
                hold(On::Chest, By::Pinch, [x, y, 21.5], [-0.70, 0.10, 0.60], [0.35, 0.75, 0.50], PINCH)
            };
            let down =
                Look { pitch: 12.0, neck: [6.0, 0.0], lean: [2.0, 0.0], lid: [-0.16; 2], frown: 0.15, press: 0.3, ..Z };
            let mut c = Score::new(6.2)
                .away(4.15)
                .hand(NEAR, 0.0, 0.45, grab(hinge))
                .body(0.0, 0.45, Look { pitch: 6.0, lid: [-0.3; 2], ..Z })
                .thing(0.5, Take(Kind::Glasses, NEAR))
                .hand(NEAR, 0.52, 0.25, grab(hinge + vec3(0.0, -0.5, 6.0)))
                .hand(NEAR, 0.78, 0.4, held(-4.0, 13.0, 0.0))
                .eyes(0.8, At::Hands, 0.7)
                .body(0.8, 0.45, down)
                .hand(FAR, 0.9, 0.45, rub(2.6, 13.5));
            for k in 0..6 {
                let t = 1.4 + 0.25 * k as f32;
                let up = if k % 2 == 0 { 1.0 } else { -0.6 };
                c = c.hand_by(FAR, t, 0.22, rub(2.6 - 0.8 * up, 13.5 + up), Pace::Soft);
            }
            c = c
                // Up to the light.
                .home(FAR, 3.0, 0.5)
                .hand(NEAR, 3.0, 0.45, held(-2.0, 25.0, 0.3))
                .eyes(3.0, At::Spot(vec3(-1.5, 44.0, 12.0)), 0.7)
                .body(
                    3.0,
                    0.45,
                    Look { pitch: -5.0, neck: [-4.0, 0.0], lid: [-0.35; 2], lower: [-0.2; 2], frown: 0.3, ..Z },
                )
                .hand(NEAR, 4.2, 0.4, grab(hinge + vec3(0.0, -0.4, 5.0)))
                .hand(NEAR, 4.6, 0.25, grab(hinge))
                .body(4.2, 0.45, Look { pitch: 5.0, lid: [-0.5; 2], ..Z })
                .thing(4.9, Leave(Kind::Glasses))
                .eyes_free(4.9)
                .body(4.95, 0.2, Look { pitch: 1.0, lid: [0.15; 2], brow_out: [0.4; 2], ..Z })
                .home(NEAR, 5.0, 0.5)
                .body(5.4, 0.5, Z);
            free_hand(s, FAR, c)
        }
        "warm_hands" if his => {
            // The lamp is not his. He blows into his hands and rubs them.
            let up = |side: usize, y: f32| {
                let k = if side == FAR { 1.0 } else { -1.0 };
                on(
                    On::Head,
                    By::Palm,
                    f.mouth + vec3(2.4 * k, -2.6 + y, 7.0),
                    [-0.42 * k, 0.86, -0.25],
                    [0.86 * k, 0.15, 0.45],
                    PALM,
                )
            };
            let mut c = Score::new(3.9)
                .veiled()
                .hand(FAR, 0.0, 0.5, up(FAR, 0.0))
                .hand(NEAR, 0.06, 0.5, up(NEAR, 0.0))
                .eyes(0.1, At::Hands, 0.4)
                .body(
                    0.0,
                    0.5,
                    Look { pitch: 8.0, neck: [8.0, 0.0], lean: [5.0, 0.0], shoulder: [5.0, 5.0], breath: 0.7, ..Z },
                )
                .body(
                    0.75,
                    0.6,
                    Look {
                        pitch: 9.0,
                        neck: [9.0, 0.0],
                        lean: [5.0, 0.0],
                        shoulder: [4.0, 4.0],
                        breath: -0.5,
                        wide: -1.0,
                        pout: 0.6,
                        jaw: 0.14,
                        cheek: 0.3,
                        ..Z
                    },
                );
            for k in 0..5 {
                let t = 1.5 + 0.26 * k as f32;
                let d = if k % 2 == 0 { 1.6 } else { -1.6 };
                c = c.hand(FAR, t, 0.24, up(FAR, d - 2.0)).hand(NEAR, t, 0.24, up(NEAR, -d - 2.0));
            }
            c.body(1.5, 0.4, Look { pitch: 6.0, neck: [6.0, 0.0], lean: [4.0, 0.0], shoulder: [5.0, 5.0], ..Z })
                .eyes_free(2.8)
                .both_home(2.95, 0.55)
                .body(2.95, 0.7, Z)
        }
        "warm_hands" => {
            // Both palms up under the lamp, and for a moment she is nobody's inspector.
            let l = left(s.who, interp_stage::BULB);
            let up = |side: usize, y: f32| {
                let k = if side == FAR { -1.0 } else { 1.0 };
                on(
                    On::Room,
                    By::Palm,
                    l + vec3(-8.5, y - 13.0, 7.0 + 5.5 * k),
                    [0.90, 0.40, -0.16 * k],
                    [0.36, -0.86, 0.36 * k],
                    PALM,
                )
            };
            let c = Score::new(4.6)
                .eyes(0.0, At::Spot(l - vec3(4.0, 4.0, 0.0)), 0.6)
                .body(
                    0.0,
                    0.65,
                    Look {
                        lean: [8.0, 4.0],
                        pitch: -4.0,
                        shoulder: [6.0, 1.0],
                        lid: [-0.12; 2],
                        corner: [0.15; 2],
                        ..Z
                    },
                )
                .hand(FAR, 0.1, 0.65, up(FAR, 0.0))
                .hand(NEAR, 0.2, 0.65, up(NEAR, 0.0))
                .body(
                    1.3,
                    0.7,
                    Look {
                        lean: [8.0, 4.0],
                        neck: [3.0, 0.0],
                        pitch: -2.0,
                        shoulder: [5.0, 0.0],
                        lid: [-0.75; 2],
                        corner: [0.25; 2],
                        breath: 0.7,
                        ..Z
                    },
                )
                .hand(FAR, 1.7, 0.4, up(FAR, 1.5).tipped(0.0, 0.0, 16.0))
                .hand(NEAR, 1.8, 0.4, up(NEAR, 1.5).tipped(0.0, 0.0, -16.0))
                .hand(FAR, 2.5, 0.4, up(FAR, 0.0))
                .hand(NEAR, 2.6, 0.4, up(NEAR, 0.0))
                .body(
                    2.2,
                    0.7,
                    Look {
                        lean: [8.0, 4.0],
                        neck: [3.0, 0.0],
                        pitch: -2.0,
                        shoulder: [4.0, 0.0],
                        lid: [-0.4; 2],
                        corner: [0.2; 2],
                        breath: -0.4,
                        ..Z
                    },
                )
                .eyes_free(3.3)
                .body(3.3, 0.8, Z)
                .both_home(3.4, 0.6);
            free_hand(s, FAR, c)
        }
        "push_away" => {
            // Something is in front of them that they will not have.
            // A palm against it, and away over the light wood with it. You see the back of the hand.
            let x = s.pick(0.0, -1.5);
            let h = |a: f32, f: [f32; 3], p| hold(On::Room, By::Wrist, [x + a, 6.5, 21.0], f, [-0.72, 0.12, 0.68], p);
            let from = h(-39.0, [0.30, 0.90, 0.30], RELAX);
            let to = h(-17.0, [0.42, 0.88, 0.22], FLAT);
            Score::new(2.3)
                .eyes(0.0, At::Hands, 0.5)
                .hand(NEAR, 0.0, 0.35, from)
                .hand_by(NEAR, 0.42, 0.4, to, Pace::Late)
                .body_by(
                    0.42,
                    0.45,
                    Look {
                        yaw: -24.0,
                        pitch: -5.0,
                        neck: [-4.0, -3.0],
                        lean: [-3.0, 0.0],
                        twist: 4.0,
                        frown: 0.4,
                        corner: [-0.6; 2],
                        upper_lip: 0.4,
                        press: 0.4,
                        lid: [-0.15; 2],
                        ..Z
                    },
                    Pace::Late,
                )
                .home(NEAR, 1.45, 0.45)
                .eyes_free(1.6)
                .body(1.5, 0.7, Z)
        }
        // ------------------------------------------------------------------ table
        "drink" => {
            // The far hand: the cup is then between it and you, and can be seen.
            let (side, k) = (FAR, 1.0);
            let cup = left(s.who, room::cup(s.who)) + vec3(0.0, 3.6, 0.0);
            let kind = s.pick(Kind::CupHis, Kind::CupHers);
            let size = room::cup_size(s.who);
            let grip = on(
                On::Room,
                By::Round(size.0),
                cup,
                s.pick([0.90, -0.05, 0.25], [0.85, -0.05, -0.05]),
                s.pick([0.10, 0.15, -0.95], [-0.10, 0.15, -0.95]),
                CUP,
            );
            // The rim at the lips: the cup leans, the head goes back to meet it.
            let sip = |tilt: f32, d: f32| {
                on(
                    On::Head,
                    By::Round(size.0),
                    f.mouth + vec3(0.0, -2.9 + tilt * 2.2 + d * -3.0, 4.2 + d * 5.0),
                    [-0.80 * k, 0.12, -0.45],
                    [0.55 * k, 0.12 + tilt * 0.35, 0.8],
                    CUP,
                )
                .tipped(0.0, 0.0, tilt * 34.0 * k)
            };
            free_hand(
                s,
                side,
                Score::new(4.1)
                    .away(2.3)
                    .veiled()
                    .eyes(0.0, At::Spot(cup), 0.4)
                    .hand(side, 0.0, 0.42, grip)
                    .thing(0.5, Take(kind, side))
                    .body(0.0, 0.4, Look { lean: [3.0, 0.0], pitch: 3.0, ..Z })
                    .hand(side, 0.55, 0.45, sip(0.0, 1.0))
                    .eyes(0.7, At::Nowhere, 0.2)
                    .body(0.75, 0.4, Look { lean: [1.0, 0.0], pitch: 1.0, jaw: 0.12, wide: -0.6, lid: [-0.12; 2], ..Z })
                    .hand(side, 1.02, 0.2, sip(0.0, 0.0))
                    .hand(side, 1.25, 0.35, sip(1.0, 0.0))
                    .body(
                        1.25,
                        0.35,
                        Look {
                            lean: [-2.0, 0.0],
                            pitch: -13.0,
                            neck: [-3.0, 0.0],
                            jaw: 0.10,
                            wide: -0.6,
                            lid: [-0.35; 2],
                            ..Z
                        },
                    )
                    .hand(side, 2.0, 0.3, sip(0.0, 0.6))
                    .body(2.0, 0.35, Look { pitch: 4.0, press: 0.7, lid: [-0.1; 2], ..Z })
                    .eyes(2.2, At::Spot(cup), 0.35)
                    .hand(side, 2.35, 0.5, grip.moved([0.0, 0.4, 0.0]))
                    .hand_by(side, 2.87, 0.1, grip, Pace::Fall)
                    .thing(3.0, Leave(kind))
                    .eyes_free(3.1)
                    .body(3.0, 0.5, Z)
                    .home(side, 3.15, 0.5),
            )
        }
        "eat" => {
            // A piece of bread out of a pocket.
            let side = NEAR;
            let below = below(s, side).with(GRIP);
            let bite = |d: f32| {
                on(
                    On::Head,
                    By::Pinch,
                    f.mouth + vec3(-d * 1.0, -0.6 - d * 1.6, 2.4 + d * 3.0),
                    [0.42, 0.82, -0.32],
                    [-0.72, 0.22, 0.62],
                    GRIP,
                )
            };
            let rest = lay(s, side, -39.0, 14.0, 6.0, GRIP);
            let l = |j: f32, w: f32| Look {
                pitch: 3.0,
                neck: [4.0, 0.0],
                lean: [3.0, 0.0],
                jaw: j,
                press: 0.7,
                cheek: 0.35,
                wide: w,
                pout: 0.2,
                ..Z
            };
            let mut c = Score::new(6.2)
                .away(4.05)
                .veiled()
                .eyes(0.0, At::Nowhere, 0.3)
                .body(0.0, 0.4, Look { lean: [3.0, -2.0], pitch: 3.0, shoulder: [0.0, -2.0], ..Z })
                .hand(side, 0.0, 0.33, edge(s, side))
                .hand(side, 0.34, 0.2, below)
                .thing(0.55, Bring(Kind::Bread, [0.0, -30.0, 0.0]))
                .thing(0.56, Take(Kind::Bread, side))
                .hand(side, 0.6, 0.2, edge(s, side).with(GRIP))
                .hand(side, 0.82, 0.45, bite(1.0))
                .body(0.9, 0.4, Look { pitch: 2.0, neck: [6.0, 0.0], lean: [4.0, 0.0], jaw: 0.55, ..Z })
                .hand(side, 1.38, 0.17, bite(0.0))
                .body_by(
                    1.57,
                    0.12,
                    Look { pitch: 4.0, neck: [6.0, 0.0], lean: [4.0, 0.0], jaw: 0.05, press: 0.7, cheek: 0.4, ..Z },
                    Pace::Fall,
                )
                // Torn off to the side.
                .hand_by(side, 1.75, 0.17, bite(1.6).moved([-2.0, 0.0, 0.0]), Pace::Quick)
                .body_by(
                    1.75,
                    0.17,
                    Look { pitch: 1.0, yaw: 6.0, neck: [5.0, 0.0], lean: [4.0, 0.0], press: 0.7, cheek: 0.5, ..Z },
                    Pace::Quick,
                )
                .hand(side, 2.1, 0.5, rest);
            for k in 0..6 {
                let t = 2.05 + 0.36 * k as f32;
                c = c.body(t, 0.15, l(0.16, -0.2)).body(t + 0.18, 0.15, l(0.0, 0.25));
            }
            c.hand(side, 4.1, 0.4, edge(s, side).with(GRIP))
                .hand(side, 4.52, 0.2, below)
                .thing(4.75, Gone(Kind::Bread))
                .hand(side, 4.8, 0.2, edge(s, side))
                .home(side, 5.02, 0.5)
                .eyes_free(3.4)
                .body(4.3, 0.3, Look { pitch: -2.0, press: 0.5, ..Z })
                .body(4.8, 0.6, Z)
        }
        "kettle" if his => return gesture("look_across", s),
        "kettle" => {
            // Round to the stove behind her. She lifts the kettle to feel how full it is and puts it back on the fire.
            // She leans aside while she does it: her head must not be in front of what her hand is doing.
            let away = aside();
            let k = grip_home(s);
            let up = Look { shoulder: [2.0, 5.0], frown: 0.2, press: 0.3, ..away };
            Score::new(4.6)
                .eyes(0.0, At::Spot(left(s.who, room::KETTLE)), 0.85)
                .body(0.0, 0.17, Look { lean: [2.0, 1.0], ..Z })
                .body(0.12, 0.8, away)
                .hand(NEAR, 0.25, 0.95, k)
                .thing(1.25, Take(Kind::Kettle, NEAR))
                .hand(NEAR, 1.35, 0.3, k.moved([2.5, 4.5, -2.0]))
                .body(1.35, 0.3, up)
                .thing(1.72, Turn(Kind::Kettle, 0.22, 0.17))
                .thing(1.95, Turn(Kind::Kettle, 0.0, 0.25))
                .hand_by(NEAR, 2.05, 0.25, k, Pace::Fall)
                .body(2.05, 0.25, away)
                .thing(2.35, Leave(Kind::Kettle))
                .eyes(2.55, At::Paper, 0.6)
                // First the trunk, or the arm would have to go through it.
                .body(2.5, 0.75, Z)
                .home(NEAR, 2.65, 0.85)
                .eyes_free(3.6)
                .away(2.05)
        }
        "pour" if his => {
            // The jug of the house stands beside his chair. A steady wrist, and eyes on the rim until it is full.
            let beside = [-72.0, 14.0, 12.0];
            let down = on(On::Room, BAIL, Vec3::from(beside), [0.10, -0.15, 0.98], [-0.1, 0.98, 0.15], GRIP);
            let c = Score::new(6.6)
                .eyes(0.0, At::Spot(vec3(-70.0, 10.0, 12.0)), 0.3)
                .body(0.0, 0.45, Look { lean: [1.0, -5.0], twist: -6.0, ..Z })
                .hand(NEAR, 0.0, 0.5, down)
                .thing(0.5, Bring(Kind::Kettle, beside))
                .thing(0.51, Take(Kind::Kettle, NEAR));
            let (c, t) = pour(s, c, 0.75);
            c.hand(NEAR, t, 0.75, down)
                .body(t, 0.6, Look { lean: [1.0, -5.0], twist: -6.0, ..Z })
                .thing(t + 0.84, Gone(Kind::Kettle))
                .body(t + 0.9, 0.6, Z)
                .home(NEAR, t + 0.9, 0.55)
                .away(t)
                .lasting(t + 1.6)
        }
        "pour" => {
            // From the stove behind her and back there.
            let away = aside();
            let k = grip_home(s);
            let c = Score::new(8.5)
                .eyes(0.0, At::Spot(left(s.who, room::KETTLE)), 0.9)
                .body(0.0, 0.8, away)
                .hand(NEAR, 0.1, 0.95, k)
                .thing(1.2, Take(Kind::Kettle, NEAR));
            // Round her side first, low. Straight from there to the cup the elbow comes over the top.
            let side = on(On::Room, BAIL, vec3(-57.0, 17.0, 9.0), [0.80, -0.10, -0.60], [0.0, 1.0, 0.0], GRIP);
            let c =
                c.hand(NEAR, 1.4, 0.6, side).eyes(1.4, At::Spot(left(s.who, room::cup(s.who))), 0.6).body(1.5, 0.7, Z);
            let (c, t) = pour(s, c, 2.05);
            c.hand(NEAR, t, 1.1, k)
                .body(t, 0.8, away)
                .eyes(t + 0.1, At::Spot(left(s.who, room::KETTLE)), 0.8)
                .eyes_free(t + 1.4)
                .thing(t + 1.2, Gone(Kind::Kettle))
                .body(t + 1.3, 0.75, Z)
                .home(NEAR, t + 1.4, 0.85)
                .away(t)
                .lasting(t + 2.4)
        }
        "tape" if his => {
            // He points his chin at it. His hand starts towards it and thinks better of it.
            Score::new(2.4)
                .eyes(0.0, At::Tape, 0.7)
                .body(
                    0.0,
                    0.4,
                    Look {
                        pitch: -5.0,
                        neck: [5.0, 0.0],
                        lean: [4.0, 1.0],
                        brow_in: [0.5; 2],
                        brow_out: [0.3; 2],
                        ..Z
                    },
                )
                .hand(
                    FAR,
                    0.25,
                    0.4,
                    hold(On::Room, By::Index, [-9.0, 7.0, -7.0], [0.85, 0.05, -0.35], [-0.1, 0.95, 0.2], POINT),
                )
                .eyes(1.0, At::Other, 0.4)
                .home(FAR, 1.15, 0.4)
                .eyes_free(1.7)
                .body(1.6, 0.6, Z)
        }
        "tape" => {
            // The key is heard two thirds of a second after it begins, whatever she had in her hand: a pencil stays there
            // meanwhile.
            let k = left(s.who, room::tape_knob());
            let pose = if s.pencil { PENCIL } else { PINCH };
            let h = |out: f32, roll: f32| {
                on(
                    On::Room,
                    By::Pinch,
                    k + vec3(-0.6 * out, 0.4 * out, 1.2 * out),
                    // From above: her cup stands in the way.
                    [0.54, -0.50, -0.68],
                    [-0.10, 0.80, -0.58],
                    pose,
                )
                .tipped(0.0, 0.0, roll)
            };
            let far = if s.pencil { 22.0 } else { 34.0 };
            Score::new(2.6)
                .eyes(0.0, At::Tape, 0.6)
                .body(
                    0.0,
                    0.42,
                    Look {
                        lean: [9.0, 2.0],
                        twist: 13.0,
                        neck: [4.0, 0.0],
                        pitch: 5.0,
                        shoulder: [2.0, 0.0],
                        press: 0.3,
                        ..Z
                    },
                )
                .hand(FAR, 0.0, 0.27, h(3.0, 0.0).moved([-2.0, 9.0, 3.0]))
                .hand(FAR, 0.28, 0.27, h(0.5, 0.0))
                .hand_by(FAR, 0.6, 0.09, h(0.5, far), Pace::Even)
                .hand(FAR, 1.1, 0.2, h(4.0, 14.0).moved([-1.0, 4.0, 0.0]))
                .eyes_free(1.4)
                .body(1.45, 0.7, Z)
                .home(FAR, 1.35, 0.55)
        }
        // ------------------------------------------------------------------ feeling
        "smile" => {
            // The mouth alone is a line. It is the cheek pushing the lower lid up, the brow that lets go, and the
            // head that goes over to one side.
            let l = |k: f32| Look {
                corner: [1.25 * k, 1.35 * k],
                cheek: 1.0 * k,
                wide: 0.8 * k,
                lower: [-0.42 * k; 2],
                lid: [-0.10 * k; 2],
                brow_out: [0.65 * k; 2],
                brow_in: [0.35 * k; 2],
                roll: 9.0 * k,
                neck: [3.0 * k, 3.0 * k],
                pitch: -2.0 * k,
                shoulder: [2.0 * k, -1.0 * k],
                ..Z
            };
            Score::new(2.9).body(0.0, 0.33, l(0.8)).body(0.6, 0.5, l(1.0)).body(2.0, 0.8, Z)
        }
        "laugh" => {
            let k = s.pick(1.0, 0.7);
            let l = |j: f32, up: f32, p: f32| Look {
                jaw: j * k,
                corner: [1.0, 1.05],
                cheek: 0.9,
                wide: 0.7,
                upper_lip: 0.5,
                lid: [-0.35; 2],
                lower: [-0.35; 2],
                brow_in: [0.3; 2],
                brow_out: [0.4; 2],
                shoulder: [up * k, up * k],
                pitch: p * k,
                neck: [-3.0, 0.0],
                lean: [-3.0 * k, 0.0],
                breath: 0.5,
                ..Z
            };
            let mut c = Score::new(2.8).body_by(0.0, 0.17, l(0.5, 3.0, -12.0), Pace::Quick);
            for i in 0..5 {
                let t = 0.2 + 0.18 * i as f32;
                let d = 1.0 - 0.13 * i as f32;
                c = c.body_by(t, 0.08, l(0.35 * d, 5.0 * d, -10.0 * d), Pace::Even).body_by(
                    t + 0.09,
                    0.08,
                    l(0.55 * d, 1.0, -12.0 * d),
                    Pace::Even,
                );
            }
            c.body(
                1.2,
                0.4,
                Look { corner: [0.7, 0.8], cheek: 0.5, wide: 0.4, lid: [-0.12; 2], lower: [-0.2; 2], pitch: 3.0, ..Z },
            )
            .body(2.0, 0.7, Z)
        }
        "weep" => {
            // Not loud. The face gives, the shoulders catch, and the heel of a hand takes it away.
            let g = |up: f32, b: f32| Look {
                brow_in: [1.3; 2],
                brow_out: [-0.7; 2],
                frown: 0.8,
                lid: [-0.75; 2],
                lower: [-0.15; 2],
                corner: [-1.0; 2],
                pout: 0.9,
                wide: 0.4,
                cheek: 0.45,
                jaw: 0.08,
                pitch: 11.0,
                neck: [9.0, 2.0],
                roll: 5.0,
                lean: [6.0, 0.0],
                shoulder: [up, up],
                breath: b,
                flare: 0.5,
                ..Z
            };
            let wipe = |x: f32, y: f32| {
                on(On::Head, By::Thumb, vec3(x, y, f.eye.z + 0.9), [0.55, 0.62, 0.15], [-0.62, 0.45, 0.62], RELAX)
            };
            let mut c = Score::new(5.2).body(0.0, 0.6, g(0.0, 0.0)).eyes(0.2, At::Nowhere, 0.6);
            for i in 0..4 {
                let t = 0.7 + 0.42 * i as f32 + if i > 1 { 0.3 } else { 0.0 };
                c = c.body_by(t, 0.1, g(5.0, 0.8), Pace::Quick).body(t + 0.13, 0.25, g(0.5, -0.2));
            }
            c.hand(NEAR, 2.3, 0.5, wipe(-2.6, -1.6))
                .hand(NEAR, 2.95, 0.35, wipe(-5.4, -2.6))
                .hand(NEAR, 3.35, 0.25, wipe(2.0, -2.0))
                .hand(NEAR, 3.65, 0.3, wipe(4.4, -3.0))
                .home(NEAR, 4.05, 0.55)
                .body(4.0, 0.4, Look { lid: [-0.3; 2], ..g(2.0, 0.9) })
                .eyes_free(4.6)
                .body(4.4, 0.8, Z)
        }
        "anger" => {
            // Up to the chin, a moment up there, and the side of the fist comes down on the light wood.
            let up = hold(
                On::Room,
                By::Wrist,
                s.pick([-46.0, 20.5, 21.0], [-45.0, 21.0, 18.0]),
                [0.55, 0.80, 0.20],
                [-0.10, -0.15, 0.98],
                FIST,
            );
            let down = hold(
                On::Room,
                By::Wrist,
                s.pick([-37.0, 4.7, 21.0], [-41.0, 4.6, 20.0]),
                [0.96, -0.05, 0.20],
                [-0.10, 0.45, 0.88],
                FIST,
            );
            // The other one closes with it, further back.
            let other = hold(
                On::Room,
                By::Wrist,
                [s.pick(-16.0, -25.0), 4.6, 3.0],
                [-0.40, -0.04, 0.90],
                [-0.1, 0.95, 0.1],
                FIST,
            );
            let face = |k: f32| Look {
                brow_in: [-1.1 * k; 2],
                brow_out: [-0.1 * k; 2],
                frown: 1.1 * k,
                lid: [0.2 * k; 2],
                lower: [-0.2 * k; 2],
                press: 0.8 * k,
                corner: [-0.4 * k; 2],
                flare: 1.1 * k,
                upper_lip: 0.4 * k,
                ..Z
            };
            let hit = Look { lean: [11.0, 0.0], neck: [8.0, 0.0], shoulder: [4.0, 1.0], ..face(1.0) };
            let c = Score::new(3.3)
                .eyes(0.0, At::Other, 0.95)
                .body(
                    0.0,
                    0.33,
                    Look {
                        lean: [-4.0, 0.0],
                        shoulder: [3.0, 7.0],
                        neck: [-3.0, 0.0],
                        pitch: -6.0,
                        breath: 0.8,
                        ..face(0.7)
                    },
                )
                .hand(FAR, 0.05, 0.4, other)
                .hand(NEAR, 0.0, 0.42, up)
                .hand_by(NEAR, 0.6, 0.16, down, Pace::Fall)
                // It goes through all of them: head down with it, up again.
                .body_by(0.58, 0.17, Look { pitch: 9.0, shoulder: [1.0, -2.0], ..hit }, Pace::Quick)
                .hand_by(NEAR, 0.84, 0.09, down.moved([0.0, 1.4, 0.0]), Pace::Quick)
                .hand_by(NEAR, 0.95, 0.09, down, Pace::Fall)
                .body_by(0.84, 0.2, hit, Pace::Quick)
                .still(0.9, 2.1)
                .body(2.2, 0.9, Z)
                .eyes_free(2.5)
                .both_home(2.6, 0.55);
            free_hand(s, FAR, c)
        }
        "sigh" => Score::new(3.2)
            .body(
                0.0,
                0.75,
                Look {
                    breath: 1.6,
                    shoulder: [3.5, 3.5],
                    neck: [-3.0, 0.0],
                    pitch: -3.0,
                    lid: [-0.12; 2],
                    flare: 0.4,
                    ..Z
                },
            )
            .body_by(
                0.85,
                0.95,
                Look {
                    breath: -0.8,
                    shoulder: [-3.0, -3.0],
                    neck: [5.0, 0.0],
                    pitch: 6.0,
                    lean: [3.0, 0.0],
                    lid: [-0.5; 2],
                    jaw: 0.1,
                    wide: -0.3,
                    pout: 0.15,
                    ..Z
                },
                Pace::Late,
            )
            .body(2.3, 0.8, Z),
        // Not for the content files: what the night makes of a word and its text.
        "goes" => stove::goes(s),
        "rises" => stove::rises(s),
        "lifts" => stove::lifts(s),
        "back" => stove::back(s),
        "hurries" => stove::hurries(s),
        _ => return exactly::score(word, s),
    })
}

impl Score {
    pub(crate) fn lasting(mut self, len: f32) -> Score {
        self.len = len;
        self
    }
    /// Both hands move: put the pencil down first if there is one.
    pub(crate) fn pencilled(self, s: &Scene) -> Score {
        free_hand(s, FAR, self)
    }
}
