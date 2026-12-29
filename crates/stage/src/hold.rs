//! What a hand holds. Every thing is taken the way people take it and turned so that the player sees what it is: a cup
//! by its handle and from the side, a tin on the fingers with its label in front, bread with the cut side out.
use crate::geo::*;
use crate::hand::{self, HandPose, HandSpec};
use crate::props::*;
use crate::room::{self, Sculpts};
use crate::sdf::*;
use glam::{Mat4, Vec3};
use std::f32::consts::PI;

/// What a hand can hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hold {
    #[default]
    Nothing,
    /// Between thumb and forefinger; they close on it by themselves.
    Pencil,
    /// By its handle.
    Cup,
    ChippedCup,
    /// A torn piece, on the fingers.
    Bread,
    /// A folded sheet.
    Paper,
    /// On the fingers, its label to the player.
    Tin,
    /// Bowl up.
    Spoon,
}

/// Fingers hooked through a handle, the last two under it, the thumb on top.
const HANDLE: HandPose = HandPose {
    f: [[0.80, 1.70, 0.80, 0.02], [0.84, 1.70, 0.80, 0.01], [1.15, 1.55, 0.80, 0.0], [1.22, 1.55, 0.80, -0.04]],
    t: [0.12, 0.25, 0.30, 0.45],
};
/// A loose fist with the shaft of a spoon lying on it, the thumb on top.
const SHAFT: HandPose = HandPose {
    f: [[0.80, 1.45, 0.60, 0.02], [0.95, 1.50, 0.70, 0.01], [1.10, 1.55, 0.75, 0.0], [1.20, 1.55, 0.80, -0.04]],
    t: [0.16, 0.10, 0.20, 0.25],
};
/// The palm up, the fingers a little bent under something, the thumb beside it.
const TRAY: HandPose = HandPose {
    f: [[0.22, 0.45, 0.30, 0.04], [0.20, 0.45, 0.30, 0.01], [0.24, 0.48, 0.30, -0.03], [0.32, 0.50, 0.30, -0.08]],
    t: [-0.10, 0.45, 0.25, 0.30],
};

impl Hold {
    /// The fingers that go with it, when `want` is what the hand would do by itself.
    pub fn fingers(self, s: &HandSpec, want: &HandPose) -> HandPose {
        match self {
            Hold::Nothing | Hold::Paper => *want,
            Hold::Pencil => hand::pinch(s, want, 0.75),
            Hold::Cup | Hold::ChippedCup => HANDLE,
            Hold::Spoon => SHAFT,
            Hold::Tin | Hold::Bread => TRAY,
        }
    }
    /// Which way the fingers and the back of the hand point in the room, if the thing decides that. `side` is 1 for who
    /// looks to the right of the picture and -1 for who looks to the left, `near` is the hand on the player's side.
    /// Of `fingers`, the way the hand would point, it keeps how far they rise and a little of the turn: a cup tips
    /// towards the mouth when they rise.
    pub fn turn(self, side: f32, near: bool, fingers: Vec3) -> Option<(Vec3, Vec3)> {
        let f = fingers.normalize_or(Vec3::X * side);
        let turn = f.z.atan2(f.x * side).clamp(-0.35, 0.35);
        let z = if near { 1.0 } else { -1.0 };
        let (rise, back) = match self {
            Hold::Nothing | Hold::Pencil | Hold::Paper => return None,
            Hold::Cup | Hold::ChippedCup => (f.y.asin().clamp(-0.12, 1.2), v(0.0, 0.10, z)),
            Hold::Spoon => (f.y.asin().clamp(-0.35, 0.6), v(0.0, 0.30, z)),
            Hold::Tin | Hold::Bread => (f.y.asin().clamp(-0.10, 0.25), v(0.0, -0.93, -0.36)),
        };
        let f = v(side * rise.cos() * turn.cos(), rise.sin(), rise.cos() * turn.sin());
        Some((f, (back - f * back.dot(f)).normalize()))
    }
}

/// Where a handle runs through hooked fingers: a point on it, with the way it runs along x.
fn crook(s: &HandSpec, p: &HandPose, thick: f32) -> Vec3 {
    let (j, b) = (hand::joints(s), hand::bones(s, p));
    let of = |i: usize| {
        let k = b[i * 3 + 1].transform_point3(j[i][1]);
        let (a, c) = (b[i * 3 + 1].transform_point3(j[i][0]) - k, b[i * 3 + 2].transform_point3(j[i][2]) - k);
        let (a, c) = (a.normalize(), c.normalize());
        k + (a + c).normalize() * (s.rad[i][1] + thick) / (a.angle_between(c) * 0.5).sin()
    };
    (of(0) + of(1)) * 0.5
}

/// The thing in a hand. `m` is the hand: fingers along +z, back of the hand +y, thumb to +x. `near` is the hand on the
/// player's side: it shows its back, the other one its palm.
#[allow(clippy::too_many_arguments)]
pub fn held(
    g: &mut Geo,
    h: Hold,
    m: &Mat4,
    spec: &HandSpec,
    pose: &HandPose,
    tip: (Vec3, Vec3),
    near: bool,
    s: &Sculpts,
) {
    let mut thin = Geo::default();
    let id = 42;
    // For things that lie on the palm: up is out of it, forwards along the fingers, and z towards the player.
    let palm = |at: Vec3| {
        let to_us = if near { Vec3::X } else { Vec3::NEG_X };
        *m * Mat4::from_cols(Vec3::Z.extend(0.0), Vec3::NEG_Y.extend(0.0), to_us.extend(0.0), at.extend(1.0))
    };
    match h {
        Hold::Nothing => {}
        Hold::Pencil => pencil(g, &Mat4::IDENTITY, tip.0, tip.1, 39),
        Hold::Cup | Hold::ChippedCup => {
            let c = crook(spec, pose, room::EAR.1);
            let x = c.x + 0.9 - room::EAR.2;
            let q = *m
                * Mat4::from_cols(
                    Vec3::NEG_Z.extend(0.0),
                    Vec3::X.extend(0.0),
                    Vec3::NEG_Y.extend(0.0),
                    v(x, c.y, c.z + room::EAR.0).extend(1.0),
                );
            // out of the side we see, away from the hand
            let bite = if near { PI + 0.45 } else { -0.45 };
            room::cup(g, &mut thin, &q, (h == Hold::ChippedCup).then_some(bite), id);
        }
        Hold::Bread => {
            let q = palm(v(0.6, -1.4, 13.0)) * Mat4::from_scale(Vec3::splat(0.72));
            room::place(g, &s.bread, &q);
        }
        Hold::Paper => {
            let q = *m * room::at(3.5, -2.2, 15.0) * Mat4::from_rotation_z(0.12);
            room::sheet(g, &q, 6.4, 8.4, 0.0, 0.5, 0.3, PAPER, id);
            for l in 0..5 {
                let l = l as f32;
                room::script(&mut thin, &q, -5.0, 5.0 - 2.0 * hash(l), -5.4 + 2.4 * l, 0.55, 0.35, l * 9.0, id);
            }
        }
        Hold::Tin => room::tin(g, &mut thin, &palm(v(0.8, -1.6, 12.0)), id),
        Hold::Spoon => {
            // on the side of the forefinger, under the thumb
            let x = spec.mcp[0].x + spec.rad[0][0] + 0.45;
            let (a, b) = (v(x - 0.5, -0.4, 1.5), v(x + 0.6, -1.6, 16.5));
            let d = (b - a).normalize();
            // tipped a little towards us, or the bowl would only be a line
            let up = v(1.0, if near { 0.75 } else { -0.75 }, 0.0);
            let up = (up - d * up.dot(d)).normalize();
            let q = *m * Mat4::from_cols(up.cross(d).extend(0.0), up.extend(0.0), d.extend(0.0), b.extend(1.0));
            spoon(g, &q, (b - a).length(), id);
        }
    }
    g.i.extend(thin.i.iter().map(|i| i + g.v.len() as u32));
    g.v.extend_from_slice(&thin.v);
}
/// A soup spoon lying along z, its bowl in front of the origin and open upwards, the shaft `l` long behind it.
fn spoon(g: &mut Geo, m: &Mat4, l: f32, id: u32) {
    let shaft = [
        (v(0., 0.15, -l), 0.62),
        (v(0., 0.25, -l * 0.86), 0.55),
        (v(0., 0.30, -l * 0.6), 0.32),
        (v(0., 0.25, -l * 0.2), 0.28),
        (v(0., 0.0, 0.4), 0.42),
    ];
    g.pipe(m, &shaft, 8, LIGHT, id);
    let bowl = *m * room::at(0., 0.05, 2.9) * Mat4::from_scale(v(1.85, 1.0, 2.9));
    g.lathe(&bowl, &[(0.0, -1.05), (0.45, -0.95), (0.8, -0.6), (1.0, 0.0)], 36, METAL, id + 1);
    g.lathe(&bowl, &[(1.0, 0.0), (0.86, 0.08)], 36, LABEL, id + 1);
    g.lathe(&bowl, &[(0.86, 0.08), (0.74, -0.42), (0.42, -0.70), (0.0, -0.78)], 36, INSIDE_CUP, id + 2);
}
