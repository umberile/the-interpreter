//! Bones, parameters and poses. A character is a pure function of `Params`.
use crate::face::*;
use crate::hand::{self, HandPose};
use crate::head::{Who, marks};
use crate::sdf::*;
use glam::{Mat4, Vec3, vec3};

pub const BONES: usize = 56;
pub const PELV: usize = 0;
pub const SPINE: usize = 1;
pub const CHEST: usize = 2;
pub const NECK: usize = 3;
pub const HEAD: usize = 4;
pub const CLAV: usize = 5;
pub const UARM: usize = 7;
pub const FARM: usize = 9;
pub const HAND: usize = 11;
pub const FING: usize = 13; // 15 left, 15 right
pub const EYE: usize = 43;
pub const ULID: usize = 45;
pub const LLID: usize = 47;
pub const PROP: usize = 49;
pub const JAWB: usize = 50;

/// Everything that moves. Lengths in cm, angles in degrees, weights 0..1.
#[derive(Clone)]
pub struct Params {
    pub breath: f32,
    pub lean: f32,
    pub side: f32,
    pub twist: f32,
    pub shoulder: [f32; 2],
    pub round: [f32; 2],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub gaze: [f32; 2],
    pub lid: [f32; 2],
    pub low: [f32; 2],
    pub lid_roll: f32,
    pub blink: f32,
    pub face: [f32; NS],
    pub hand: [[f32; hand::POSES]; 2],
    pub wrist: [Vec3; 2],
    pub wrist_rot: [Vec3; 2],
}

/// Fixed proportions of a character, in its own space: y = 0 on the table top, +z where it faces.
#[derive(Clone)]
pub struct Build {
    pub who: Who,
    pub root: Mat4,
    pub pelvis: Vec3,
    pub spine: Vec3,
    pub chest: Vec3,
    pub neck: Vec3,
    pub head: Vec3,
    pub head_pivot: Vec3,
    pub head_scale: f32,
    pub clav: Vec3,
    pub shoulder: Vec3,
    pub upper: f32,
    pub fore: f32,
    pub pole: [Vec3; 2],
    pub wrist: [Vec3; 2],
    pub wrist_rot: [Vec3; 2],
    pub hand: hand::Build,
}

impl Build {
    pub fn new(who: Who) -> Build {
        match who {
            Who::Prisoner => Build {
                who,
                root: Mat4::from_translation(vec3(-0.475, 0.76, -0.50)) * Mat4::from_rotation_y(deg(58.0)),
                pelvis: v(0.0, -26.0, -7.0),
                spine: v(0.0, -12.0, -8.0),
                chest: v(0.0, 6.0, -6.5),
                neck: v(0.0, 20.5, -1.5),
                head: v(0.0, 28.0, 4.5),
                head_pivot: v(0.0, -4.5, -1.5),
                head_scale: 1.12,
                clav: v(3.0, 17.0, 0.0),
                shoulder: v(18.0, 16.5, -1.5),
                upper: 24.0,
                fore: 24.5,
                pole: [v(1.0, -0.6, -0.3), v(-1.0, -0.6, -0.3)],
                wrist: [v(5.4, 7.6, 20.6), v(-4.6, 3.4, 21.4)],
                wrist_rot: [v(8.0, -47.0, 0.0), v(2.0, 48.0, -4.0)],
                hand: hand::Build::new(who),
            },
            Who::Inspector => Build {
                who,
                root: Mat4::from_translation(vec3(0.475, 0.76, -0.50)) * Mat4::from_rotation_y(deg(-58.0)),
                pelvis: v(0.0, -26.0, -6.0),
                spine: v(0.0, -10.0, -6.0),
                chest: v(0.0, 8.0, -4.5),
                neck: v(0.0, 24.0, -2.5),
                head: v(0.0, 34.4, -0.6),
                head_pivot: v(0.0, -4.5, -1.5),
                head_scale: 1.10,
                clav: v(2.0, 20.5, 0.0),
                shoulder: v(13.8, 19.5, -3.0),
                upper: 23.5,
                fore: 23.0,
                pole: [v(1.0, -0.5, -0.5), v(-1.0, -0.5, -0.5)],
                wrist: [v(11.5, 2.4, 19.0), v(-5.5, 3.7, 25.0)],
                wrist_rot: [v(0.0, -52.0, 0.0), v(-4.0, 34.0, 38.0)],
                hand: hand::Build::new(who),
            },
        }
    }

    /// The pose the meshes are sculpted in.
    pub fn bind(&self) -> Params {
        let mut hand = [[0.0; hand::POSES]; 2];
        hand[0][0] = 1.0;
        hand[1][0] = 1.0;
        Params {
            breath: 0.0,
            lean: 0.0,
            side: 0.0,
            twist: 0.0,
            shoulder: [0.0; 2],
            round: [0.0; 2],
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            gaze: [0.0; 2],
            lid: [0.5; 2],
            low: [0.5; 2],
            lid_roll: 0.0,
            blink: 0.0,
            face: [0.0; NS],
            hand,
            wrist: [Vec3::ZERO; 2],
            wrist_rot: [Vec3::ZERO; 2],
        }
    }

    /// Bone matrices in character space (cm).
    pub fn pose(&self, p: &Params) -> Vec<Mat4> {
        let mut m = vec![Mat4::IDENTITY; BONES];
        let tr = Mat4::from_translation;
        let q = |x: f32, y: f32, z: f32| Mat4::from_quat(euler(x, y, z));
        m[PELV] = tr(self.pelvis);
        m[SPINE] = m[PELV] * tr(self.spine - self.pelvis) * q(p.lean * 0.5, p.twist * 0.4, p.side * 0.5);
        m[CHEST] = m[SPINE] * tr(self.chest - self.spine) * q(p.lean * 0.5 - p.breath * 1.2, p.twist * 0.6, p.side * 0.5);
        m[NECK] = m[CHEST] * tr(self.neck - self.chest + v(0.0, p.breath * 0.35, 0.0)) * q(p.pitch * 0.30 - p.lean * 0.35, p.yaw * 0.35, p.roll * 0.35);
        m[HEAD] = m[NECK] * tr(self.head - self.neck) * q(p.pitch * 0.70 - p.lean * 0.45, p.yaw * 0.65, p.roll * 0.65) * tr(-self.head_pivot * self.head_scale) * Mat4::from_scale(Vec3::splat(self.head_scale));
        let mk = marks(self.who);
        for s in 0..2 {
            let sg = if s == 0 { 1.0 } else { -1.0 };
            let mx = v(sg, 1.0, 1.0);
            let lift = v(-sg * p.shoulder[s] * 0.10, p.shoulder[s] + p.breath * 0.5, p.round[s]);
            m[CLAV + s] = m[CHEST] * tr(self.clav * mx - self.chest + lift);
            let sh = (m[CLAV + s] * tr((self.shoulder - self.clav) * mx)).transform_point3(Vec3::ZERO);
            let wr = self.wrist[s] + p.wrist[s];
            let r = self.wrist_rot[s] + p.wrist_rot[s];
            // two-bone reach: hands stay where they lie on the table when the body moves
            let d = wr - sh;
            let len = d.length().min(self.upper + self.fore - 0.2);
            let dir = d.normalize();
            let a = ((self.upper * self.upper + len * len - self.fore * self.fore) / (2.0 * self.upper * len)).clamp(-1.0, 1.0);
            let pole = (self.pole[s] - dir * self.pole[s].dot(dir)).normalize();
            let el = sh + dir * (a * self.upper) + pole * ((1.0 - a * a).max(0.0).sqrt() * self.upper);
            let along = |o: Vec3, t: Vec3| {
                let f = frame(t - o, vec3(0.0, 1.0, 0.02));
                Mat4::from_translation(o) * Mat4::from_mat3(f)
            };
            m[UARM + s] = along(sh, el);
            m[FARM + s] = along(el, wr);
            m[HAND + s] = tr(wr) * q(r.x, r.y, r.z);
            let hp = HandPose::blend(&hand::poses(self.who, s), &p.hand[s]);
            let f = hand::bones(&self.hand, &hp, sg);
            for (k, b) in f.iter().enumerate() {
                m[FING + s * 15 + k] = m[HAND + s] * *b;
            }
            if s == 1 && self.who == Who::Inspector {
                // held, or put down on the table in front of her
                let held = p.hand[s][hand::pose::PENCIL] > 0.5 * p.hand[s].iter().sum::<f32>();
                m[PROP] = if held { m[HAND + s] * hand::pencil_frame(&self.hand, &hp, sg) } else { tr(v(-10.0, 0.42, 34.0)) * q(0.0, 118.0, 0.0) };
            }
            // eyes and lids
            let e = m[HEAD] * tr(mk.eye * mx);
            // the two eyes converge a little on something across a table
            let gy = p.gaze[0] - sg * 2.0;
            m[EYE + s] = e * q(-p.gaze[1], gy, 0.0) * Mat4::from_scale(Vec3::splat(mk.eye_r));
            let open = p.lid[s] * (1.0 - p.blink);
            let up = mix(-26.0, 44.0, open) + p.gaze[1] * 0.55 * open;
            let lo = mix(-6.0, -46.0, p.low[s] * (1.0 - p.blink * 0.4)) + p.gaze[1] * 0.25;
            m[ULID + s] = e * Mat4::from_rotation_z(deg(p.lid_roll * sg)) * Mat4::from_rotation_x(deg(-up));
            m[LLID + s] = e * Mat4::from_rotation_z(deg(-p.lid_roll * sg * 0.25)) * Mat4::from_rotation_x(deg(-lo));
        }
        let j = mk.jaw;
        m[JAWB] = m[HEAD] * tr(v(0.0, j.y, j.z)) * Mat4::from_rotation_x(deg(JAW_DEG * p.face[S::Jaw as usize])) * tr(v(0.0, -j.y, -j.z));
        m
    }

    /// Skinning matrices in world metres. Rigid parts are modelled in bone space, skinned ones in bind space.
    pub fn skin(&self, p: &Params) -> Vec<Mat4> {
        let b = self.pose(&self.bind());
        let m = self.pose(p);
        let w = self.root * Mat4::from_scale(Vec3::splat(0.01));
        (0..BONES).map(|i| if i >= EYE { w * m[i] } else { w * m[i] * b[i].inverse() }).collect()
    }
}
