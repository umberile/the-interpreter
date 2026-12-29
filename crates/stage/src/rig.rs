//! The two people without their skin: where the bones are for a pose, and how much room they take.
//! Needs no sculpting and no graphics card, so it can be asked many times for every print.
//! Character space as in `chr`: origin on the chair at table-top height, facing +z, own left on +x.
use crate::chr::{Arm, Pose, Spec, bump, hand_frame};
use crate::hand::{self, HandPose, HandSpec};
use crate::sdf::*;
use glam::{Mat4, Quat, Vec3};

/// A rounded stick: a finger bone, a palm bone, a forearm.
#[derive(Clone, Copy, Debug)]
pub struct Stick {
    pub a: Vec3,
    pub b: Vec3,
    pub ra: f32,
    pub rb: f32,
}
impl Stick {
    pub fn moved(&self, m: &Mat4) -> Stick {
        Stick { a: m.transform_point3(self.a), b: m.transform_point3(self.b), ..*self }
    }
    /// How far a point is from the surface. Negative inside.
    pub fn to(&self, p: Vec3) -> f32 {
        let t = seg_t(p, self.a, self.b);
        (p - self.a.lerp(self.b, t)).length() - mix(self.ra, self.rb, t)
    }
    /// The gap to another stick, and the way out of it (from the other one towards this one).
    pub fn gap(&self, o: &Stick) -> (f32, Vec3) {
        let (d1, d2, r) = (self.b - self.a, o.b - o.a, self.a - o.a);
        let (a, e, f) = (d1.length_squared().max(1e-6), d2.length_squared().max(1e-6), d2.dot(r));
        let (c, b) = (d1.dot(r), d1.dot(d2));
        let den = a * e - b * b;
        let mut s = if den > 1e-6 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.5 };
        let mut t = (b * s + f) / e;
        if t < 0.0 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else if t > 1.0 {
            t = 1.0;
            s = ((b - c) / a).clamp(0.0, 1.0);
        }
        let v = self.a + d1 * s - (o.a + d2 * t);
        let l = v.length();
        (l - mix(self.ra, self.rb, s) - mix(o.ra, o.rb, t), if l > 1e-4 { v / l } else { Vec3::Y })
    }
}

/// A pole of at least this length is taken at its word: the elbow goes exactly that way.
/// A shorter one is a wish, and the elbow swings until the wrist does not have to bend too far.
pub const EXACT: f32 = 10.0;

/// How far the elbow may swing each way, in steps of a twelfth of a radian.
const SWING: i32 = 20;
/// Shoulder, elbow and wrist. The wrist comes in as far as the arm is long.
pub fn arm_joints(upper: f32, fore: f32, shoulder: Vec3, a: &Arm) -> [Vec3; 3] {
    let mut dv = a.wrist - shoulder;
    let max = (upper + fore) * 0.995;
    if dv.length() > max {
        dv = dv.normalize() * max;
    }
    let w = shoulder + dv;
    let l = dv.length();
    let ca = (upper * upper + l * l - fore * fore) / (2.0 * l);
    let hgt = (upper * upper - ca * ca).max(0.0).sqrt();
    let dn = dv / l;
    let pole0 = (a.pole - dn * a.pole.dot(dn)).normalize_or(Vec3::NEG_Y);
    let fz = a.fingers.normalize();
    let el = |t: f32| shoulder + dn * ca + Quat::from_axis_angle(dn, t) * pole0 * hgt;
    if a.pole.length() >= EXACT {
        return [shoulder, el(0.0), w];
    }
    // A wrist bends about 35 degrees before it hurts: swing the elbow round until it does not have to.
    let cost = |t: f32| {
        let e = el(t);
        ((w - e).normalize().dot(fz).clamp(-1., 1.).acos() - 0.6).max(0.0) * 2.0
            + t.abs() * 0.3
            + (2.0 - e.y).max(0.0) * 0.08
    };
    // Not the best place but the middle of all, each counted the more the better it is: that has no steps in it, and
    // when two places are equally good the elbow travels from one to the other instead of jumping.
    let (mut sum, mut all) = (0.0, 0.0);
    let least = (-SWING..=SWING).map(|k| cost(k as f32 * 0.08)).fold(f32::MAX, f32::min);
    for k in -SWING..=SWING {
        let t = k as f32 * 0.08;
        let much = ((least - cost(t)) / 0.08).exp();
        (sum, all) = (sum + t * much, all + much);
    }
    [shoulder, el(sum / all), w]
}

/// The hand as sixteen or so sticks, in its own space (see `hand`).
pub fn hand_sticks(s: &HandSpec, h: &HandPose) -> Vec<Stick> {
    let j = hand::joints(s);
    let b = hand::bones(s, h);
    let mut o = Vec::with_capacity(20);
    for i in 0..4 {
        // the slab of the hand
        let k = s.mcp[i];
        o.push(Stick { a: v(k.x * 0.42, 0.0, 1.0), b: k - v(0., 0.25, 0.4), ra: 1.35 * s.thick, rb: 1.2 * s.thick });
    }
    for i in 0..4 {
        for k in 0..3 {
            let m = &b[i * 3 + k + 1];
            let end = if k == 2 { j[i][3].lerp(j[i][2], s.rad[i][3] / s.len[i][2]) } else { j[i][k + 1] };
            o.push(Stick {
                a: m.transform_point3(j[i][k]),
                b: m.transform_point3(end),
                ra: s.rad[i][k],
                rb: s.rad[i][k + 1],
            });
        }
    }
    let t = s.thumb;
    for (k, m) in [&b[13], &b[14], &b[15]].iter().enumerate() {
        let end = if k == 2 { t[3].lerp(t[2], 0.3) } else { t[k + 1] };
        o.push(Stick {
            a: m.transform_point3(t[k]),
            b: m.transform_point3(end),
            ra: s.trad[k] * if k == 0 { 0.8 } else { 0.97 },
            rb: s.trad[k + 1],
        });
    }
    o
}

impl Spec {
    /// Leaning and turning, about the hips.
    pub fn spine(&self, p: &Pose) -> Mat4 {
        let d = std::f32::consts::PI / 180.0;
        let piv = v(0., -22., -4.);
        Mat4::from_translation(piv)
            * Mat4::from_rotation_y(p.twist * d)
            * Mat4::from_rotation_z(-p.lean[1] * d)
            * Mat4::from_rotation_x(p.lean[0] * d)
            * Mat4::from_translation(-piv)
    }
    /// The skull in character space. `chr::Asset::head_mat` is this times `root`.
    pub fn skull(&self, p: &Pose) -> Mat4 {
        let d = std::f32::consts::PI / 180.0;
        let rn = Quat::from_rotation_z(-p.neck[1] * d) * Quat::from_rotation_x(p.neck[0] * d);
        let rh =
            Quat::from_rotation_y(p.yaw * d) * Quat::from_rotation_x(p.pitch * d) * Quat::from_rotation_z(-p.roll * d);
        let t = Mat4::from_translation;
        let at = v(0., -5.5, -3.0);
        let nb = self.neck_base;
        self.spine(p)
            * t(nb + v(0., 0.25, 0.55) * p.breath * bump(nb, v(0., self.shoulder.y - 8.0, 10.0), v(14., 11., 10.)))
            * Mat4::from_quat(rn)
            * t(v(0., 17.0, 4.8))
            * t(at)
            * Mat4::from_quat(rn.inverse() * rh)
            * t(-at)
    }
    /// The middle of the shoulder joint, in character space. 0 = own left.
    pub fn shoulder_at(&self, p: &Pose, s: usize) -> Vec3 {
        let side = if s == 0 { 1.0 } else { -1.0 };
        let q = v(self.shoulder.x * side, self.shoulder.y, self.shoulder.z);
        let sh = p.shoulder[s] + p.breath * 0.35;
        let ax = q.x.abs();
        let w = ss(1.5, self.shoulder.x * 0.85, ax) * ss(self.shoulder.y - 17.0, self.shoulder.y - 2.0, q.y);
        let ch = bump(q, v(0., self.shoulder.y - 8.0, 10.0), v(14., 11., 10.));
        self.spine(p)
            .transform_point3(q + v(-0.12 * (q.x / ax.max(0.1)), 1.0, 0.1) * sh * w + v(0., 0.25, 0.55) * p.breath * ch)
    }
    /// Shoulder, elbow and wrist in character space, as they are drawn.
    pub fn arm(&self, p: &Pose, s: usize) -> [Vec3; 3] {
        arm_joints(self.upper, self.fore, self.shoulder_at(p, s), &p.arm[s])
    }
    /// From the hand's own space to character space.
    pub fn hand_mat(&self, p: &Pose, s: usize) -> Mat4 {
        hand_frame(&p.arm[s], self.arm(p, s)[2], if s == 0 { 1.0 } else { -1.0 })
    }
    /// Where an eye is in the room. 0 = own left.
    pub fn eye(&self, p: &Pose, s: usize) -> Vec3 {
        let e = self.face.eye;
        (self.root * self.skull(p)).transform_point3(v(if s == 0 { e.x } else { -e.x }, e.y, e.z + 1.0))
    }
    /// The direction of a point in the room, seen from between the eyes: degrees to own left and up,
    /// with the head as it is.
    pub fn bearing(&self, p: &Pose, at: Vec3) -> [f32; 2] {
        let d = (self.root * self.skull(p)).inverse().transform_point3(at) - v(0., 0., 4.);
        [d.x.atan2(d.z).to_degrees(), (d.y / v(d.x, 0., d.z).length()).atan().to_degrees()]
    }
}
