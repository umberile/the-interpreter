//! The room, the things on the table, the camera, and the acting.
use crate::body::*;
use crate::gpu::{Gpu, View};
use crate::hand::*;
use crate::head::Face;
use crate::mesh::{Mesh, Vertex, vert};
use crate::pal::*;
use crate::sdf::*;
use glam::{Affine3A, Mat4, Quat, Vec3, vec2, vec3, vec4};
use std::f32::consts::{PI, TAU};

pub const TABLE_Y: f32 = -33.0;
/// Her hands and the point of the pencil lie on the folder, not in it.
pub const FOLDER_Y: f32 = TABLE_Y + 0.95;
/// The far edge of the table; elbows behind it may hang below the top.
pub const TABLE_EDGE: f32 = -207.0;
pub const LAMP: Vec3 = vec3(0.0, 4.0, -199.0);
const WALL_Z: f32 = -430.0;

pub fn cast() -> [Character; 2] {
    std::thread::scope(|s| {
        let a = s.spawn(|| Character::new(true, vec3(-38.0, -18.5, -216.0), 28f32.to_radians()));
        let b = s.spawn(|| Character::new(false, vec3(33.0, -12.6, -219.0), -42f32.to_radians()));
        [a.join().unwrap(), b.join().unwrap()]
    })
}

fn at(wrist: [f32; 3], fwd: [f32; 3], back: [f32; 3], fingers: Fingers, elbow: [f32; 3], tuck: f32) -> HandAt {
    HandAt { wrist: wrist.into(), fwd: fwd.into(), back: back.into(), fingers, elbow: elbow.into(), tuck, touch: 1.0, hold: 0.0 }
}
/// One hand shut round the other: a fist, and the hand that keeps it still.
/// The second is placed from the first: palm against the fist, fingers over it.
fn clasp() -> [HandAt; 2] {
    let near = HandAt { touch: 0.0, ..at([-14.0, -11.0, 23.0], [0.88, -0.02, 0.47], [-0.42, 0.42, 0.80], FIST, [1.0, 0.0, 0.05], 0.84) };
    let f = near.fwd.normalize();
    let b = (near.back - f * near.back.dot(f)).normalize();
    let fwd = -f * 0.97 - b * 0.24;
    let wrist = near.wrist + f * 23.2 + b * 5.0 + vec3(0.0, 0.6, 0.0);
    [near, HandAt { wrist, fwd, back: b * 0.97 - f * 0.24, fingers: GRIP, elbow: vec3(0.8, -0.5, -0.6), tuck: 0.80, touch: 0.0, hold: 1.0 }]
}

/// Afraid, and trying not to show it.
pub fn prisoner() -> Pose {
    let mut f = Face::default();
    f.yaw = 0.60;
    f.nod = 0.25;
    f.tilt = -0.03;
    f.gaze = vec2(0.20, 0.30);
    f.lid = [1.32, 1.34];
    f.brow_in = [0.78, 0.88];
    f.brow_out = [0.05, 0.10];
    f.frown = 0.75;
    f.corner = [-0.22, -0.14];
    f.press = 0.75;
    f.wide = 0.55;
    Pose { face: f, shoulder: [0.85, 0.7], lean: 0.16, sway: 0.0, twist: 0.0, breath: 0.6, thrust: 1.0, sink: 1.8, hands: clasp(), pencil: false }
}
/// Patient, and not believing him yet.
pub fn inspector() -> Pose {
    let mut f = Face::default();
    // Chin down a little, eyes up over the glasses, nothing pressed: she can wait.
    f.yaw = -0.36;
    f.nod = 0.21;
    f.tilt = 0.17;
    f.gaze = vec2(-0.16, 0.20);
    f.lid = [0.80, 0.84];
    f.brow_in = [0.26, 0.20];
    f.brow_out = [0.22, 0.02];
    f.corner = [-0.10, -0.02];
    f.press = 0.30;
    Pose {
        face: f, shoulder: [0.0, 0.0], lean: 0.02, sway: 0.0, twist: 0.0, breath: -0.2, thrust: 0.0, sink: 0.0,
        hands: [
            at([4.0, -17.5, 14.8], [0.30, -0.05, 0.9], [-0.55, 0.82, 0.12], PENCIL, [0.25, -1.0, -0.35], 0.85),
            at([23.5, -17.5, 13.0], [0.02, -0.05, 1.0], [0.20, 0.95, 0.25], LAID, [0.25, -1.0, -0.35], 0.85),
        ],
        pencil: true,
    }
}

pub const STATES: [&str; 6] = ["fear", "doubt", "patience", "anger", "grief", "relief"];

/// The expression sheet: numbers only, no new drawing.
pub fn state(who: usize, k: usize) -> Pose {
    let mut p = if who == 0 { prisoner() } else { inspector() };
    let calm = |f: &mut Face| { *f = Face { yaw: f.yaw, nod: 0.05, tilt: 0.0, ..Face::default() } };
    let f = &mut p.face;
    if who == 0 {
        // Where his hands go when they are not holding each other.
        let e = [0.9, -0.1, -0.2];
        let near = |fi: Fingers, back: [f32; 3]| at([-15.0, -10.4, 21.0], [0.62, -0.06, 0.78], back, fi, e, 0.86);
        let far = |fi: Fingers, back: [f32; 3]| at([12.0, -10.4, 24.0], [-0.45, -0.06, 0.88], back, fi, [0.7, -0.3, -0.6], 0.74);
        match k {
            0 => {
                f.jaw = 0.16; f.press = 0.0; f.wide = 0.75; f.lid = [1.38, 1.42]; f.brow_in = [0.95, 1.0]; f.brow_out = [0.25, 0.3]; f.frown = 0.8;
                f.corner = [-0.40, -0.32]; f.nod = 0.18; f.yaw = 0.42; f.gaze = vec2(0.42, 0.20);
                p.shoulder = [1.05, 1.0]; p.lean = 0.05; p.breath = 1.0; p.thrust = 0.0; p.sink = 2.6;
            }
            1 => {
                calm(f);
                f.yaw = 0.26; f.tilt = -0.17; f.nod = 0.12; f.gaze = vec2(0.40, 0.12); f.lid = [0.78, 0.70]; f.squint = 0.55;
                f.brow_in = [-0.25, 0.1]; f.brow_out = [-0.35, 0.85]; f.frown = 0.45; f.corner = [-0.5, 0.15]; f.press = 0.7;
                p.shoulder = [0.25, 0.5]; p.lean = 0.04;
                p.hands = [near(REST, [-0.25, 0.92, 0.3]), far(FIST, [0.25, 0.9, 0.35])];
            }
            2 => {
                // Folded hands, level head, weight on the back of the chair.
                calm(f);
                f.yaw = 0.54; f.nod = 0.06; f.gaze = vec2(0.12, 0.0); f.lid = [0.80, 0.82]; f.brow_in = [0.10, 0.08]; f.press = 0.35; f.corner = [0.02, 0.22];
                p.shoulder = [-0.15, -0.2]; p.lean = -0.04; p.breath = -0.6; p.sink = 0.0; p.thrust = -1.0;
                p.hands = [near(LAID, [-0.1, 1.0, 0.2]), at([10.5, -9.0, 24.5], [-0.82, -0.12, 0.50], [0.05, 1.0, 0.2], LAID, [0.7, -0.3, -0.6], 0.74)];
            }
            3 => {
                calm(f);
                f.yaw = 0.56; f.nod = 0.30; f.gaze = vec2(0.22, 0.30); f.lid = [0.92, 0.95]; f.squint = 0.55; f.frown = 1.25;
                f.brow_in = [-0.45, -0.4]; f.brow_out = [0.30, 0.35]; f.sneer = 0.7; f.corner = [-0.55, -0.50]; f.press = 0.5; f.jaw = 0.05; f.wide = 0.35;
                p.shoulder = [0.45, 0.4]; p.lean = 0.22; p.breath = 1.0; p.thrust = 2.5;
                p.hands = [near(FIST, [-0.35, 0.85, 0.4]), far(FIST, [0.25, 0.88, 0.4])];
            }
            4 => {
                calm(f);
                f.yaw = 0.30; f.nod = 0.52; f.tilt = -0.08; f.gaze = vec2(0.0, -0.5); f.lid = [0.42, 0.38]; f.squint = 0.35;
                f.brow_in = [1.25, 1.2]; f.brow_out = [-0.5, -0.45]; f.frown = 0.6; f.corner = [-0.85, -0.8]; f.jaw = 0.08; f.press = 0.3;
                p.shoulder = [0.1, 0.0]; p.lean = 0.20; p.breath = -1.0; p.sink = 2.5; p.thrust = 2.0;
                p.hands = [at([-14.0, -10.4, 22.5], [0.80, -0.10, 0.55], [-0.30, 0.78, 0.6], REST, e, 0.86), far(REST, [0.2, 0.9, 0.3])];
            }
            _ => {
                // The breath goes out of him: head back and over, shoulders down, a slip of teeth.
                calm(f);
                f.yaw = 0.40; f.nod = -0.18; f.tilt = 0.16; f.gaze = vec2(0.1, 0.05); f.lid = [0.12, 0.10]; f.brow_in = [0.85, 0.8]; f.brow_out = [0.10, 0.10];
                f.corner = [0.55, 0.62]; f.jaw = 0.17; f.wide = 0.25;
                p.shoulder = [-1.0, -1.05]; p.lean = -0.04; p.breath = -1.0; p.sink = -0.5; p.thrust = -1.5;
                p.hands = [near(LAID, [-0.1, 1.0, 0.2]), far(OPEN, [0.1, 1.0, 0.3])];
            }
        }
    } else {
        // In most of these she has the pencil in her hand.
        let pen = p.hands[0];
        let near = p.hands[1];
        match k {
            0 => {
                f.yaw = -0.02; f.nod = 0.04; f.tilt = 0.02; f.gaze = vec2(-0.42, 0.04); f.lid = [1.38, 1.40]; f.brow_in = [1.0, 0.95]; f.brow_out = [0.20, 0.18]; f.frown = 0.85;
                f.corner = [-0.55, -0.50]; f.press = 0.0; f.jaw = 0.13; f.wide = 0.65;
                p.shoulder = [0.9, 0.95]; p.lean = -0.06; p.breath = 1.0; p.thrust = -1.5; p.sink = 1.0;
                p.hands[1] = HandAt { fingers: CLAW, ..near };
            }
            1 => {
                f.yaw = -0.14; f.tilt = 0.20; f.nod = 0.18; f.gaze = vec2(-0.32, 0.14); f.lid = [0.72, 0.80]; f.squint = 0.4; f.brow_in = [-0.25, 0.15]; f.brow_out = [-0.1, 1.05];
                f.frown = 0.3; f.corner = [-0.5, 0.1]; f.press = 0.75;
            }
            2 => {
                // Everything at rest: hands folded, one corner of the mouth allowed up.
                f.tilt = 0.04; f.nod = 0.07; f.gaze = vec2(-0.14, 0.03); f.lid = [0.85, 0.85]; f.brow_in = [0.10, 0.08]; f.brow_out = [0.10, 0.08]; f.corner = [0.02, 0.20]; f.press = 0.3;
                p.shoulder = [-0.2, -0.2]; p.lean = -0.03; p.pencil = false;
                let mut under = LAID;
                under.t = [0.75, 0.45, 0.25, 0.3];
                p.hands = [at([8.5, -17.0, 16.5], [0.36, -0.05, 0.93], [-0.1, 1.0, 0.15], under, [0.25, -1.0, -0.35], 0.85),
                           at([17.5, -14.8, 17.5], [-0.78, -0.20, 0.55], [0.10, 0.95, 0.3], LAID, [0.25, -1.0, -0.35], 0.85)];
            }
            3 => {
                f.yaw = -0.20; f.nod = 0.27; f.tilt = 0.0; f.gaze = vec2(-0.24, 0.28); f.lid = [0.98, 0.98]; f.squint = 0.30; f.frown = 1.25; f.brow_in = [-0.62, -0.58]; f.brow_out = [0.05, 0.08];
                f.sneer = 0.15; f.corner = [-0.42, -0.38]; f.press = 1.0; f.wide = 0.2;
                p.shoulder = [0.35, 0.35]; p.lean = 0.10; p.breath = 0.8; p.thrust = 2.0;
                p.hands[1] = HandAt { fingers: FIST, back: vec3(0.35, 0.85, 0.35), ..near };
            }
            4 => {
                f.yaw = -0.04; f.nod = 0.42; f.tilt = 0.10; f.gaze = vec2(-0.05, -0.45); f.lid = [0.44, 0.42]; f.brow_in = [1.15, 1.1]; f.brow_out = [-0.4, -0.35]; f.frown = 0.45; f.corner = [-0.8, -0.75]; f.press = 0.35;
                p.shoulder = [-0.35, -0.3]; p.lean = 0.08; p.breath = -1.0; p.sink = 1.0; p.pencil = false;
                p.hands = [at([7.0, -17.0, 16.5], [0.45, -0.05, 0.88], [-0.15, 1.0, 0.15], REST, [0.25, -1.0, -0.35], 0.85), HandAt { fingers: REST, ..near }];
            }
            _ => {
                f.yaw = -0.16; f.nod = -0.10; f.tilt = -0.10; f.lid = [0.10, 0.10]; f.brow_in = [0.80, 0.75]; f.brow_out = [0.05, 0.05]; f.corner = [0.45, 0.50]; f.press = 0.0; f.jaw = 0.10;
                p.shoulder = [-0.5, -0.5]; p.lean = -0.03; p.breath = -1.0; p.sink = -0.2;
                p.hands[0] = pen;
                p.hands[1] = HandAt { fingers: OPEN, ..near };
            }
        }
    }
    p
}

// ---- things ----------------------------------------------------------------

fn quad(m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3, mat: u32, f: impl Fn(Vertex) -> Vertex) {
    let n = (b - a).cross(d - a).normalize_or(Vec3::Y);
    m.grid(1, 1, |u, v| f(vert(a.lerp(b, u).lerp(d.lerp(c, u), v), n, mat)));
}
fn cuboid(m: &mut Mesh, tf: Affine3A, h: Vec3, mat: u32, f: impl Fn(Vertex) -> Vertex) {
    for ax in 0..3 {
        for s in [-1.0f32, 1.0] {
            let mut n = Vec3::ZERO;
            n[ax] = s;
            let (u, v) = (Vec3::AXES[(ax + 1) % 3], Vec3::AXES[(ax + 2) % 3]);
            let nn = tf.transform_vector3(n).normalize();
            m.grid(1, 1, |a, b| {
                let p = (n + u * (a * 2.0 - 1.0) + v * (b * 2.0 - 1.0)) * h;
                f(vert(tf.transform_point3(p), nn, mat).rest(p))
            });
        }
    }
}
/// Surface of revolution about y from (radius, height) points.
fn lathe(m: &mut Mesh, tf: Affine3A, prof: &[[f32; 2]], mat: u32, f: impl Fn(Vertex, f32) -> Vertex) {
    for w in prof.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n2 = vec2(b[1] - a[1], a[0] - b[0]).normalize_or(vec2(1.0, 0.0));
        m.grid(48, 1, |u, v| {
            let t = u * TAU;
            let r = mix(a[0], b[0], v);
            let y = mix(a[1], b[1], v);
            let p = vec3(t.cos() * r, y, t.sin() * r);
            let n = vec3(t.cos() * n2.x, n2.y, t.sin() * n2.x);
            f(vert(tf.transform_point3(p), tf.transform_vector3(n).normalize(), mat).rest(p), v)
        });
    }
}
fn disc(m: &mut Mesh, tf: Affine3A, r0: f32, r1: f32, a0: f32, a1: f32, mat: u32, f: impl Fn(Vertex) -> Vertex) {
    // In the xy plane, facing +z.
    m.grid(40, 1, |u, v| {
        let a = mix(a0, a1, u);
        let r = mix(r0, r1, v);
        let p = vec3(a.cos() * r, a.sin() * r, 0.0);
        f(vert(tf.transform_point3(p), tf.transform_vector3(Vec3::Z).normalize(), mat).rest(p))
    });
}

fn lamp() -> Mesh {
    let mut m = Mesh::default();
    let ty = TABLE_Y;
    let t = |x: f32, y: f32, z: f32| Affine3A::from_translation(vec3(x, y, z));
    // Lamp: weighted foot, a bent stem, a dark enamel shade; the bulb just shows.
    let l = t(LAMP.x, ty, LAMP.z);
    lathe(&mut m, l, &[[7.5, 0.0], [7.5, 1.2], [6.0, 2.4], [1.6, 3.0]], METAL, |v, _| v);
    let stem = [vec3(0.0, 2.5, -2.0), vec3(0.6, 14.0, -3.5), vec3(1.0, 28.0, -5.0), vec3(1.2, 38.0, -5.5), vec3(0.8, 43.5, -4.0), vec3(0.0, 43.0, -1.5)];
    m.grid(10, 30, |u, v| {
        let c = curve3(&stem, v);
        let d = (curve3(&stem, (v + 0.02).min(1.0)) - curve3(&stem, (v - 0.02).max(0.0))).normalize();
        let x = d.cross(Vec3::Z).normalize_or(Vec3::X);
        let y = d.cross(x);
        let a = u * TAU;
        let n = x * a.cos() + y * a.sin();
        vert(l.transform_point3(c + n * 0.62), n, METAL).loose(0.4)
    });
    let sh = l * t(0.0, 36.5, 0.0) * Affine3A::from_rotation_x(0.10);
    lathe(&mut m, sh, &[[8.6, 0.0], [8.1, 1.4], [5.6, 4.7], [2.9, 7.0], [2.3, 8.8], [1.1, 9.5], [0.0, 9.7]], SHADE, |v, k| v.aux(vec4(k, 0.0, 0.0, 0.0)));
    lathe(&mut m, sh, &[[8.75, -0.5], [8.75, 0.3]], GLOW, |v, _| v.aux(vec4(1.0, 0.0, 0.0, 0.0)).loose(0.3));
    disc(&mut m, sh * t(0.0, -0.45, 0.0) * Affine3A::from_rotation_x(PI * 0.5), 0.0, 8.7, 0.0, TAU, GLOW, |v| v.aux(vec4(1.0, 0.0, 0.0, 0.0)));
    lathe(&mut m, sh, &[[0.0, -3.0], [1.0, -2.8], [1.9, -2.1], [2.2, -1.2], [2.0, 0.0]], GLOW, |v, _| v.aux(vec4(1.0, 0.0, 0.0, 0.0)));
    m
}

fn things() -> Mesh {
    let mut m = Mesh::default();
    let ty = TABLE_Y;
    let t = |x: f32, y: f32, z: f32| Affine3A::from_translation(vec3(x, y, z));
    // Tape recorder, standing open with its deck towards us.
    let r = t(7.9, ty, -184.0) * Affine3A::from_rotation_y(-0.16) * Affine3A::from_rotation_x(-0.42) * Affine3A::from_scale(Vec3::splat(0.70));
    let up = |y: f32, z: f32| r * t(0.0, y, z);
    cuboid(&mut m, up(6.4, -3.0), vec3(11.6, 6.4, 3.0), RECORD, |v| v.loose(0.0));
    let deck = |x: f32, y: f32, z: f32| r * t(x, y, z);
    quad(&mut m, deck(-10.9, 0.9, 0.05).translation.into(), deck(10.9, 0.9, 0.05).translation.into(), deck(10.9, 12.1, 0.05).translation.into(), deck(-10.9, 12.1, 0.05).translation.into(), REEL, |v| v.tone(-0.12).layer(0.5));
    for (x, full) in [(-5.3f32, 4.1f32), (5.3, 2.7)] {
        let c = deck(x, 7.3, 0.5);
        disc(&mut m, c, 0.0, 4.75, 0.0, TAU, METAL, |v| v.tone(0.0).layer(1.0).loose(0.0));
        disc(&mut m, c, 1.5, full, 0.0, TAU, INKLINE, |v| v.layer(1.6).loose(0.0));
        for k in 0..3 {
            let a = k as f32 * TAU / 3.0 + x * 0.09;
            disc(&mut m, c, 1.75, 4.2, a, a + 1.15, REEL, |v| v.ext(0.2, 0.2, 0.0, 0.0).layer(2.2).loose(0.0));
        }
        disc(&mut m, c, 0.0, 1.35, 0.0, TAU, PAPER, |v| v.tone(0.0).layer(2.6).loose(0.0));
        disc(&mut m, c, 0.0, 0.5, 0.0, TAU, INKLINE, |v| v.layer(3.2).loose(0.0));
    }
    // Tape path, heads, keys.
    let line = |m: &mut Mesh, a: [f32; 2], b: [f32; 2], w: f32, mat: u32, lay: f32| {
        let (a, b) = (vec2(a[0], a[1]), vec2(b[0], b[1]));
        let n = (b - a).perp().normalize() * w;
        let p = |q: glam::Vec2| deck(q.x, q.y, 0.3).translation.into();
        quad(m, p(a - n), p(b - n), p(b + n), p(a + n), mat, |v| v.layer(lay).loose(0.0));
    };
    line(&mut m, [-8.9, 4.6], [-2.4, 2.4], 0.10, WOOD, 2.4);
    line(&mut m, [-2.4, 2.4], [2.4, 2.4], 0.10, WOOD, 2.4);
    line(&mut m, [2.4, 2.4], [7.4, 5.2], 0.10, WOOD, 2.4);
    line(&mut m, [-2.2, 2.9], [2.2, 2.9], 0.75, METAL, 2.0);
    for k in 0..5 { line(&mut m, [-9.6 + k as f32 * 1.7, 1.7], [-8.4 + k as f32 * 1.7, 1.7], 0.42, PAPER, 2.0); }
    disc(&mut m, deck(9.2, 2.0, 0.4), 0.0, 0.62, 0.0, TAU, REDLIGHT, |v| v.layer(3.0).loose(0.0));
    disc(&mut m, deck(9.2, 2.0, 0.35), 0.62, 1.05, 0.0, TAU, INKLINE, |v| v.layer(2.6).loose(0.0));
    disc(&mut m, deck(9.2, 2.0, 0.3), 1.05, 1.5, 0.0, TAU, WOOD, |v| v.layer(2.4).loose(0.0).tone(-0.2));

    // Glass of water: rim, water line, two edges, a thick foot. No fill.
    let g = Affine3A::from_translation(vec3(-5.6, ty, -181.0));
    let p = |r: f32, y: f32, a: f32| g.transform_point3(vec3(a.cos() * r, y, a.sin() * r));
    let mut band = |r: f32, y0: f32, y1: f32, a0: f32, a1: f32, w: f32, tone: f32| {
        m.grid(30, 1, |u, v| {
            let a = mix(a0, a1, u);
            let k = w * (1.0 - 0.75 * (2.0 * u - 1.0).abs().powi(3));
            vert(p(r, mix(y0, y1, u) + (v - 0.5) * k, a), Vec3::Z, GLASS).tone(tone).loose(0.15).layer(1.0)
        });
    };
    band(3.1, 9.0, 9.0, 0.0, TAU, 0.16, 0.3);
    band(3.1, 9.0, 9.0, 2.3, 3.9, 0.42, 0.9);
    band(2.75, 0.45, 0.45, 0.0, PI, 0.9, 0.3);
    m.grid(30, 1, |u, v| vert(p(mix(0.0, 2.95, v), 6.0, u * TAU), Vec3::Z, GLASS).tone(0.25).loose(0.2).layer(0.6));
    for (a, w0, y0, y1, tone) in [(0.12f32, 0.14f32, 0.4f32, 9.0f32, 0.5f32), (PI - 0.12, 0.12, 0.4, 9.0, 0.3), (0.55, 0.36, 1.4, 5.4, 0.9), (PI - 0.75, 0.26, 1.4, 5.2, 0.4)] {
        m.grid(2, 12, |u, v| {
            let y = mix(y0, y1, v);
            let k = w0 * (1.0 - 0.8 * (2.0 * v - 1.0).abs().powi(4));
            vert(p(mix(2.75, 3.1, y / 9.0), y, a) + Vec3::X * (u - 0.5) * k, Vec3::Z, GLASS).tone(tone).loose(0.15).layer(1.2)
        });
    }
    m
}

/// Flat things on the table, painted straight onto it.
fn papers() -> Mesh {
    let mut m = Mesh::default();
    let ty = TABLE_Y;
    let sheet = |m: &mut Mesh, c: Vec3, a: f32, w: f32, d: f32, mat: u32, tone: f32, lay: f32, curl: f32| {
        let q = Quat::from_rotation_y(a);
        m.grid(8, 8, |u, v| {
            let p = vec3((u - 0.5) * w, 0.0, (v - 0.5) * d);
            let lift = curl * smoothstep(0.35, 1.0, u) * smoothstep(1.0, 0.2, v);
            vert(c + q * p + Vec3::Y * lift, q * vec3(-curl * 0.12, 1.0, curl * 0.1).normalize(), mat).tone(tone).layer(lay).loose(0.15)
        });
    };
    let c = vec3(24.0, ty + 0.1, -186.0);
    sheet(&mut m, c, 0.30, 31.0, 23.0, FOLDER, 0.0, 0.3, 0.0);
    sheet(&mut m, c + vec3(-0.6, 0.35, 0.2), 0.36, 28.0, 20.0, PAPER, -0.05, 0.6, 0.0);
    for v in &mut m.v { if v.mat & 255 == PAPER { v.ext = [0.5, 0.8, 0.0, 0.0]; } }
    sheet(&mut m, c + vec3(1.2, 0.8, -0.6), 0.27, 30.0, 22.4, FOLDER, 0.25, 0.9, 0.6);
    // A photograph, half on the folder: a boat drawn up on a shore.
    let q = Quat::from_rotation_y(-0.16);
    let ph = vec3(9.5, ty + 0.1, -167.5);
    let mut print = |a: [f32; 4], b: [f32; 4], mat: u32, tone: f32, lay: f32| {
        // Far edge and near edge, each x0, z0, x1, z1.
        m.grid(12, 4, |u, v| {
            let far = vec2(mix(a[0], a[2], u), mix(a[1], a[3], u));
            let near = vec2(mix(b[0], b[2], u), mix(b[1], b[3], u));
            let p = far.lerp(near, v);
            vert(ph + q * vec3(p.x, 0.5 * smoothstep(2.0, 8.0, p.x), p.y), Vec3::Y, mat).tone(tone).layer(lay).loose(0.1)
        });
    };
    print([-7.4, -6.0, 7.4, -6.0], [-7.4, 6.0, 7.4, 6.0], PAPER, 0.0, 1.2);
    print([-6.5, -5.1, 6.5, -5.1], [-6.5, 4.6, 6.5, 4.6], METAL, 0.05, 2.0);
    print([-6.5, 1.2, 6.5, 0.2], [-6.5, 4.6, 6.5, 4.6], REEL, -0.2, 2.6);
    print([-4.6, -0.8, 3.8, -1.2], [-3.4, 2.4, 2.4, 2.2], INKLINE, 0.0, 3.2);
    print([-0.6, -4.4, -0.2, -4.4], [-0.6, 0.0, -0.1, 0.0], INKLINE, 0.0, 3.2);
    m
}

fn clock(m: &mut Mesh) {
    let c = Affine3A::from_translation(vec3(-104.0, 20.0, WALL_Z + 3.0));
    let c = c * Affine3A::from_scale(Vec3::splat(0.82));
    disc(m, c * Affine3A::from_translation(vec3(2.2, -2.2, -1.0)), 0.0, 14.8, 0.0, TAU, INKLINE, |v| v.loose(0.6));
    disc(m, c, 12.6, 14.4, 0.0, TAU, CLOCK, |v| v.ext(0.5, 0.5, 0.0, 0.0).loose(0.2).layer(1.0));
    disc(m, c, 0.0, 12.8, 0.0, TAU, CLOCK, |v| v.ext(0.2, 0.2, 0.0, 0.0).loose(0.2).layer(1.0));
    let mark = |m: &mut Mesh, a: f32, r0: f32, r1: f32, w: f32| {
        let d = vec3(a.sin(), a.cos(), 0.0);
        let n = vec3(d.y, -d.x, 0.0) * w;
        let o: Vec3 = c.translation.into();
        quad(m, o + d * r0 - n, o + d * r1 - n * 0.7, o + d * r1 + n * 0.7, o + d * r0 + n, INKLINE, |v| v.layer(6.0).loose(0.1));
    };
    for k in 0..12 {
        mark(m, k as f32 * TAU / 12.0, if k % 3 == 0 { 8.9 } else { 10.2 }, 11.7, if k % 3 == 0 { 0.62 } else { 0.34 });
    }
    let (h, mi) = (1.0f32, 47.0f32);
    mark(m, (h + mi / 60.0) * TAU / 12.0, -1.6, 6.4, 0.62);
    mark(m, mi * TAU / 60.0, -2.2, 10.0, 0.40);
    disc(m, c, 0.0, 0.95, 0.0, TAU, INKLINE, |v| v.layer(7.0).loose(0.0));
}

fn room() -> Mesh {
    let mut m = Mesh::default();
    let z = WALL_Z;
    quad(&mut m, vec3(-260.0, -140.0, z), vec3(260.0, -140.0, z), vec3(260.0, 160.0, z), vec3(-260.0, 160.0, z), WALL, |v| v);
    // Door, between them and out of reach.
    let d = |m: &mut Mesh, x0: f32, x1: f32, y0: f32, y1: f32, mat: u32, tone: f32, lay: f32| {
        quad(m, vec3(x0, y0, z), vec3(x1, y0, z), vec3(x1, y1, z), vec3(x0, y1, z), mat, |v| v.tone(tone).layer(lay).loose(0.3));
    };
    let sh = -8.5;
    let d = |m: &mut Mesh, x0: f32, x1: f32, y0: f32, y1: f32, mat: u32, tone: f32, lay: f32| d(m, x0 + sh, x1 + sh, y0, y1, mat, tone, lay);
    d(&mut m, -37.0, 37.0, -140.0, 34.0, DOOR, 0.30, 2.0);
    d(&mut m, -32.5, 32.5, -140.0, 29.5, DOOR, -0.30, 3.0);
    d(&mut m, -31.0, 31.0, -140.0, 28.0, DOOR, 0.0, 4.0);
    for (y0, y1) in [(-4.0, 20.0)] {
        d(&mut m, -21.0, 21.0, y0, y1, DOOR, -0.3, 5.0);
        d(&mut m, -19.6, 21.0, y0, y1 - 1.6, DOOR, 0.05, 6.0);
    }
    d(&mut m, 24.6, 27.4, -26.0, -12.0, METAL, -0.2, 5.0);
    d(&mut m, 18.5, 27.0, -18.0, -16.4, METAL, 0.05, 6.0);
    clock(&mut m);
    // Table.
    let ty = TABLE_Y;
    m.grid(1, 1, |u, v| vert(vec3(mix(-160.0, 160.0, u), ty, mix(-207.0, -60.0, v)), Vec3::Y, TABLE));
    quad(&mut m, vec3(-160.0, ty - 5.0, -207.0), vec3(160.0, ty - 5.0, -207.0), vec3(160.0, ty, -207.0), vec3(-160.0, ty, -207.0), TABLE, |v| v.tone(-1.0));
    m
}

/// Our own notebook: one corner of it, at the bottom edge, out of the light.
fn notebook() -> Mesh {
    let mut m = Mesh::default();
    let q = Quat::from_rotation_y(0.30);
    let o = vec3(28.0, TABLE_Y + 0.1, -112.5);
    let mut sheet = |x0: f32, x1: f32, z0: f32, z1: f32, y: f32, mat: u32, tone: f32, lay: f32| {
        m.grid(12, 6, |u, v| {
            let p = vec3(mix(x0, x1, u), y, mix(z0, z1, v));
            vert(o + q * p, Vec3::Y, mat).tone(tone).layer(lay).loose(0.35)
        });
    };
    sheet(-11.0, 14.0, -13.0, 12.0, 0.0, INKLINE, 0.0, 0.5);
    sheet(-10.2, 14.0, -12.2, 12.0, 0.5, NOTE, -5.0, 1.0);
    for k in 0..5 { sheet(-8.8, 14.0, -10.4 + k as f32 * 1.7, -10.25 + k as f32 * 1.7, 0.55, TABLE, -5.0, 1.6); }
    sheet(-8.0, -7.85, -12.2, 12.0, 0.55, WOOD, -5.0, 1.8);
    m
}

/// Everything between the lamp and the table top leaves a flat shape on it.
fn table_shade(m: &Mesh, l: Vec3) -> Mesh {
    let mut o = m.clone();
    let y = TABLE_Y;
    for v in &mut o.v {
        let p = Vec3::from(v.pos);
        let k = ((l.y - y) / (l.y - p.y).max(2.2)).min(8.0);
        let q = l + (p - l) * k;
        *v = vert(vec3(q.x, y, q.z.max(-206.9)), Vec3::Y, TABLE_SHADE).layer(0.15).loose(0.8);
    }
    o
}

/// Hands and sleeves: what lies on the table and shades it.
fn hands_of(m: &Mesh) -> Mesh {
    let part = |i: &u32| (m.v[*i as usize].mat >> 8) % 32;
    let i = m.i.chunks_exact(3).filter(|t| matches!(part(&t[0]), 3 | 4 | 6 | 7)).flatten().copied().collect();
    Mesh { v: m.v.clone(), i }
}

/// Wire frames and drawn lines throw no shadow on a face.
fn casting(m: &Mesh) -> Mesh {
    let i = m.i.chunks_exact(3).filter(|t| { let k = m.v[t[0] as usize]; k.layer < 0.5 && k.mat & 255 != FRAME && k.mat & 255 != LENS }).flatten().copied().collect();
    Mesh { v: m.v.clone(), i }
}

pub fn view(w: u32, h: u32) -> View {
    let eye = Vec3::ZERO;
    let px_per = 2960.0 / 1080.0; // focal length in picture heights
    let mut proj = Mat4::perspective_rh(2.0 * (0.5 / px_per as f32).atan(), w as f32 / h as f32, 40.0, 700.0);
    // Rising front, as on a view camera: eye level sits high, verticals stay upright.
    proj.z_axis.y = -(1.0 - 2.0 * 268.0 / 1080.0);
    View {
        proj, view: Mat4::IDENTITY, eye,
        // The lamp, as each group feels it. Faces get it from a little in front.
        lamp: [vec3(6.0, 0.0, -190.0), vec3(-4.0, -1.0, -195.0), LAMP],
        aim: [vec3(-32.0, -16.0, -205.0), vec3(32.0, -14.0, -205.0)],
        fill: vec3(0.0, 0.5, 0.85), debug: 0.0, sheet: 0.0, cone: 1.12, px: h as f32 / 1080.0, text: None,
    }
}

pub fn render_room(g: &Gpu, cast: &[Character; 2], poses: [Pose; 2], w: u32, h: u32, v: &View) -> Vec<u8> {
    let a = cast[0].build(&poses[0], TABLE_Y);
    let b = cast[1].build(&poses[1], FOLDER_Y);
    let th = things();
    let pa = papers();
    let mut all = room();
    // Shadows on the table: only what stands on it or near it.
    let mut near = th.clone();
    near.append(&hands_of(&a));
    near.append(&hands_of(&b));
    all.append(&table_shade(&near, LAMP));
    all.append(&pa);
    all.append(&notebook());
    all.append(&th);
    all.append(&lamp());
    all.append(&a);
    all.append(&b);
    let (sa, sb) = (casting(&a), casting(&b));
    g.render(w, h, v, [&sa, &sb], &all)
}
/// Both hands of one person in one pose of the book, on the table, close.
pub fn render_hands(g: &Gpu, c: &Character, k: usize, w: u32, h: u32, debug: f32) -> Vec<u8> {
    let mut p = state(if c.prisoner { 0 } else { 1 }, 2);
    let f = BOOK[k].1;
    p.pencil = BOOK[k].0 == "pencil";
    let e = if c.prisoner { [0.8, -0.3, -0.4] } else { [0.25, -1.0, -0.35] };
    p.hands = if c.prisoner {
        [at([-14.0, -10.4, 21.0], [0.62, -0.06, 0.78], [-0.25, 0.9, 0.3], f, e, 0.86), at([12.0, -10.4, 24.0], [-0.45, -0.06, 0.88], [0.2, 0.9, 0.3], f, e, 0.74)]
    } else {
        [at([4.0, -17.5, 14.8], [0.30, -0.05, 0.9], [-0.35, 0.92, 0.15], f, e, 0.85), at([20.5, -17.5, 14.0], [0.05, -0.05, 1.0], [0.20, 0.95, 0.25], f, e, 0.85)]
    };
    window(g, c, &p, w, h, if c.prisoner { (570.0, 730.0, 270.0) } else { (1420.0, 720.0, 230.0) }, debug)
}
/// One cell of the expression sheet: a person, the table, a bare wall.
pub fn render_cell(g: &Gpu, c: &Character, pose: &Pose, w: u32, h: u32) -> Vec<u8> {
    window(g, c, pose, w, h, if c.prisoner { (585.0, 520.0, 830.0) } else { (1370.0, 465.0, 850.0) }, 0.0)
}
/// A window of the room picture, enlarged: centre and height in its pixels.
pub fn window(g: &Gpu, c: &Character, pose: &Pose, w: u32, h: u32, (cx, cy, high): (f32, f32, f32), debug: f32) -> Vec<u8> {
    let m = c.build(pose, TABLE_Y);
    let mut v = view(1920, 1080);
    v.debug = debug;
    let z = 1080.0 / high;
    let sx = (1920.0 / 1080.0) * h as f32 / w as f32;
    v.proj = Mat4::from_scale(vec3(z * sx, z, 1.0)) * Mat4::from_translation(vec3(-(cx / 960.0 - 1.0), -(1.0 - cy / 540.0), 0.0)) * v.proj;
    v.px = h as f32 / high;
    v.sheet = 1.0;
    let mut all = Mesh::default();
    let z = WALL_Z;
    quad(&mut all, vec3(-260.0, -140.0, z), vec3(260.0, -140.0, z), vec3(260.0, 160.0, z), vec3(-260.0, 160.0, z), WALL, |v| v);
    let ty = TABLE_Y;
    all.grid(1, 1, |u, v| vert(vec3(mix(-160.0, 160.0, u), ty, mix(-207.0, -60.0, v)), Vec3::Y, TABLE));
    all.append(&table_shade(&hands_of(&m), LAMP));
    all.append(&m);
    let s = casting(&m);
    let e = Mesh::default();
    g.render(w, h, &v, if c.prisoner { [&s, &e] } else { [&e, &s] }, &all)
}
#[allow(unused)]
const _P: f32 = PI;
