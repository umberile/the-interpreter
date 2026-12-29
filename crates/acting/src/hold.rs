//! Where a hand is and how: a place it goes to, and what of the hand touches it.

use crate::room;
use glam::{Mat3, Mat4, Quat, Vec3, vec3};
use interp_sim::Who;
use interp_stage::chr::{Arm, Pose, Spec};
use interp_stage::hand::{self, HandPose, HandSpec};
use interp_stage::rig::{EXACT, Stick, hand_sticks};

/// What a place is fixed to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum On {
    Room,
    /// The chair: x to the far side, y up from the table, z out from the belly.
    Seat,
    /// The trunk, which leans.
    Chest,
    /// The skull: eyes at y = 0, face towards +z.
    Head,
}

/// The part of the hand that is at the place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By {
    Wrist,
    Palm,
    /// Tip of the forefinger.
    Index,
    /// The pads of the first three fingers.
    Tips,
    /// Between thumb and forefinger.
    Pinch,
    /// The tip of a pencil held for writing.
    Pencil,
    /// The middle of something round that the hand closes on from the side.
    /// Its radius.
    Round(f32),
    Knuckles,
    Thumb,
}

/// A hand round the handle of the kettle.
pub const BAIL: By = By::Round(0.5);

/// A place for a hand, for the person on the left (see `look`).
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub on: On,
    pub at: Vec3,
    pub by: By,
    pub fingers: Vec3,
    pub back: Vec3,
    pub pose: HandPose,
}

pub fn hold(on: On, by: By, at: [f32; 3], fingers: [f32; 3], back: [f32; 3], pose: HandPose) -> Hold {
    Hold { on, by, at: Vec3::from(at), fingers: Vec3::from(fingers), back: Vec3::from(back), pose }
}
impl Hold {
    pub fn moved(mut self, d: [f32; 3]) -> Hold {
        self.at += Vec3::from(d);
        self
    }
    pub fn with(mut self, pose: HandPose) -> Hold {
        self.pose = pose;
        self
    }
    /// The same place, the hand another way round.
    pub fn turned(mut self, fingers: [f32; 3], back: [f32; 3]) -> Hold {
        (self.fingers, self.back) = (Vec3::from(fingers), Vec3::from(back));
        self
    }
    /// Turn the hand: degrees about its own x (fingers up), y (sideways) and z (rolled over).
    pub fn tipped(mut self, up: f32, side: f32, roll: f32) -> Hold {
        let z = self.fingers.normalize();
        let y = (self.back - z * self.back.dot(z)).normalize();
        let q = Quat::from_axis_angle(y, side.to_radians())
            * Quat::from_axis_angle(z.cross(y), up.to_radians())
            * Quat::from_axis_angle(z, roll.to_radians());
        (self.fingers, self.back) = (q * z, q * y);
        self
    }
}

/// 0 is far from you, 1 is near. Which of somebody's own hands that is (0 = own left).
pub fn own(who: Who, side: usize) -> usize {
    if who == Who::Inspector { 1 - side } else { side }
}

/// A hand where it is now, in character space.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub at: Vec3,
    pub turn: Quat,
    pub pose: HandPose,
}

pub fn mix_pose(a: &HandPose, b: &HandPose, t: f32) -> HandPose {
    let mut o = *a;
    for i in 0..4 {
        for k in 0..4 {
            o.f[i][k] += (b.f[i][k] - a.f[i][k]) * t;
        }
        o.t[i] += (b.t[i] - a.t[i]) * t;
    }
    o
}

/// The place of contact in the hand's own space.
pub fn contact(s: &HandSpec, pose: &HandPose, by: By) -> Vec3 {
    let j = hand::joints(s);
    let tip = |b: &[Mat4; 16], i: usize| b[i * 3 + 3].transform_point3(j[i][3] - vec3(0.0, s.rad[i][3] * 0.5, 0.0));
    let b = hand::bones(s, pose);
    match by {
        By::Wrist => Vec3::ZERO,
        By::Palm => vec3(0.2, -1.25 * s.thick, s.mcp[1].z * 0.72),
        By::Index => tip(&b, 0),
        By::Tips => (tip(&b, 0) + tip(&b, 1) + tip(&b, 2)) / 3.0,
        By::Pinch => {
            let (a, t, _) = hand::grip_points(s, &b);
            (a + t) * 0.5
        }
        By::Pencil => {
            let (a, t, k) = hand::grip_points(s, &b);
            let c = (a + t) * 0.5;
            c - (k - c).normalize() * 4.1
        }
        By::Round(r) => vec3(1.0, -1.2 * s.thick - r, s.mcp[1].z - 0.2),
        By::Knuckles => s.mcp[1] + vec3(0.0, 0.6, 0.6),
        By::Thumb => b[15].transform_point3(s.thumb[3]),
    }
}

/// Everything about one person that does not change during the night.
pub struct Person {
    pub who: Who,
    pub spec: Spec,
    pub inv: Mat4,
}

impl Person {
    pub fn new(who: Who) -> Person {
        let spec = if who == Who::Inspector { interp_stage::cast::inspector() } else { interp_stage::cast::prisoner() };
        Person { who, inv: spec.root.inverse(), spec }
    }
    /// A direction or a place written for the person on the left, for this one.
    pub fn flip(&self, p: Vec3) -> Vec3 {
        if self.who == Who::Inspector { room::turned(p) } else { p }
    }
    fn side(&self, side: usize) -> f32 {
        if own(self.who, side) == 0 { 1.0 } else { -1.0 }
    }
    /// From the space a place is written in to character space.
    pub fn frame(&self, on: On, p: &Pose) -> Mat4 {
        match on {
            On::Room => self.inv,
            On::Seat => Mat4::IDENTITY,
            On::Chest => self.spec.spine(p),
            On::Head => self.spec.skull(p),
        }
    }
    /// The hand that this place asks for, with the body as it is in `p`.
    pub fn resolve(&self, h: &Hold, side: usize, p: &Pose) -> Hand {
        let m = self.frame(h.on, p);
        let z = m.transform_vector3(self.flip(h.fingers)).normalize();
        let b = m.transform_vector3(self.flip(h.back));
        let y = (b - z * b.dot(z)).normalize_or(Vec3::Y);
        let turn = Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z));
        let c = contact(&self.spec.hand, &h.pose, h.by) * vec3(-self.side(side), 1.0, 1.0);
        Hand { at: m.transform_point3(self.flip(h.at)) - turn * c, turn, pose: h.pose }
    }
    pub fn hand_mat(&self, h: &Hand, side: usize) -> Mat4 {
        Mat4::from_rotation_translation(h.turn, h.at) * Mat4::from_scale(vec3(-self.side(side), 1.0, 1.0))
    }
    /// The hand's bones in character space.
    pub fn sticks(&self, h: &Hand, side: usize) -> Vec<Stick> {
        let m = self.hand_mat(h, side);
        hand_sticks(&self.spec.hand, &h.pose).iter().map(|s| s.moved(&m)).collect()
    }
    /// `elbow` is the way from the line between shoulder and wrist to the elbow.
    pub fn arm(&self, h: &Hand, elbow: Vec3) -> Arm {
        Arm {
            wrist: h.at,
            fingers: h.turn * Vec3::Z,
            back: h.turn * Vec3::Y,
            pole: elbow.normalize_or(Vec3::NEG_Y) * EXACT * 1.5,
            pose: h.pose,
        }
    }
    /// How high a point is above whatever lies under it.
    pub fn above(&self, q: Vec3) -> f32 {
        q.y - room::floor(self.spec.root.transform_point3(q))
    }
    /// Close the fingers of a hand that lies on the table, or on the other hand, until they touch.
    pub fn settle(&self, h: &Hand, side: usize, other: Option<&Hand>, arch: f32) -> HandPose {
        let on: Vec<Stick> = other.map(|o| self.sticks(o, 1 - side)).unwrap_or_default();
        let solid = |q: Vec3| on.iter().map(|s| s.to(q)).fold(self.above(q), f32::min);
        hand::close_on(&self.spec.hand, &h.pose, arch, &self.hand_mat(h, side), &solid)
    }
}
