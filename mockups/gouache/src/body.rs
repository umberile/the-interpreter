//! Bodies: a sculpted jacket, a neck that follows the head, sleeves solved from
//! shoulder to wrist, and the drawn shapes of collar and lapels.
use crate::hand::*;
use crate::head::*;
use crate::mesh::{Mesh, Vertex, vert};
use crate::pal::*;
use crate::sdf::*;
use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3, vec4};

#[derive(Clone, Copy, Debug)]
pub struct HandAt {
    /// Wrist in the character's own space (before leaning), cm.
    pub wrist: Vec3,
    pub fwd: Vec3,
    pub back: Vec3,
    pub fingers: Fingers,
    /// Which way the elbow points.
    pub elbow: Vec3,
    /// Foreshortening of the arm, 0.7..1: a drawn arm is as long as it looks right.
    pub tuck: f32,
    /// 1 = let the fingers down until they rest on the table.
    pub touch: f32,
    /// 1 = close the fingers on the other hand.
    pub hold: f32,
}
impl HandAt {
    pub fn mix(&self, o: &HandAt, k: f32) -> HandAt {
        HandAt { wrist: self.wrist.lerp(o.wrist, k), fwd: self.fwd.lerp(o.fwd, k), back: self.back.lerp(o.back, k), fingers: self.fingers.mix(&o.fingers, k), elbow: self.elbow.lerp(o.elbow, k), tuck: mix(self.tuck, o.tuck, k), touch: mix(self.touch, o.touch, k), hold: mix(self.hold, o.hold, k) }
    }
}

/// Everything the game has to say to a character, in one struct.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub face: Face,
    /// Lift of each shoulder, 0..1 (negative drops it).
    pub shoulder: [f32; 2],
    /// Lean forward and sideways, radians.
    pub lean: f32,
    pub sway: f32,
    pub twist: f32,
    /// -1 breathed out, 1 breathed in.
    pub breath: f32,
    /// Head pushed forward on the neck, cm; and lowered.
    pub thrust: f32,
    pub sink: f32,
    pub hands: [HandAt; 2],
    pub pencil: bool,
}
impl Pose {
    /// Any pose on the way from one to another; the pencil changes hands half way.
    pub fn mix(&self, o: &Pose, k: f32) -> Pose {
        let m = |a: f32, b: f32| mix(a, b, k);
        let m2 = |a: [f32; 2], b: [f32; 2]| [m(a[0], b[0]), m(a[1], b[1])];
        Pose {
            face: self.face.mix(&o.face, k), shoulder: m2(self.shoulder, o.shoulder), lean: m(self.lean, o.lean), sway: m(self.sway, o.sway), twist: m(self.twist, o.twist),
            breath: m(self.breath, o.breath), thrust: m(self.thrust, o.thrust), sink: m(self.sink, o.sink),
            hands: [self.hands[0].mix(&o.hands[0], k), self.hands[1].mix(&o.hands[1], k)], pencil: if k < 0.5 { self.pencil } else { o.pencil },
        }
    }
}

struct Patch {
    w: usize,
    h: usize,
    pos: Vec<(Vec3, Vec3)>,
    mat: u32,
    layer: f32,
    tone: f32,
}

pub struct Character {
    pub prisoner: bool,
    pub head: Head,
    hand: Hand,
    jacket: Sculpt,
    /// Rest normals of the jacket; hers are squared into planes.
    cut: Vec<Vec3>,
    patches: Vec<Patch>,
    glasses: Option<Glasses>,
    /// Shoulder joint, arm lengths, head seat.
    joint: Vec3,
    arm: [f32; 2],
    seat: Vec3,
    pub root: Vec3,
    pub yaw: f32,
}

fn jacket_p(p: Vec3) -> f32 {
    // Heavy rounded blocks: barrel, yoke, a hump of upper back.
    let q = vec3((p.x * p.x + 0.3).sqrt(), p.y, p.z);
    let mut d = round_box(p, vec3(0.0, -27.0, 1.0), vec3(19.5, 22.0, 13.0), 11.0);
    d = smin(d, ellipsoid(p, vec3(0.0, -14.0, 2.5), vec3(19.0, 13.0, 12.5)), 5.0);
    d = smin(d, capsule(q, vec3(0.0, -6.5, -3.0), vec3(18.0, -7.5, -1.5), 7.4), 6.0);
    d = smin(d, ellipsoid(p, vec3(0.0, -9.0, -8.5), vec3(17.0, 13.0, 8.5)), 6.0);
    d = smin(d, cone(q, vec3(4.5, -0.6, -4.5), vec3(17.0, -4.5, -2.5), 4.2, 4.0), 5.0);
    d = smin(d, sphere(q, vec3(19.0, -8.5, -1.0), 6.2), 4.0);
    // Pulled cloth: creases running from the armpit and from the one button.
    for (a, b, r) in [
        (vec3(15.0, -13.0, 9.5), vec3(5.0, -23.0, 15.5), 0.5),
        (vec3(16.5, -17.0, 8.5), vec3(4.0, -25.5, 15.5), 0.45),
        (vec3(16.0, -31.0, 9.5), vec3(4.0, -28.5, 15.0), 0.4),
        (vec3(21.0, -13.5, 5.0), vec3(13.0, -9.0, 9.0), 0.4),
    ] {
        d = ssub(d, capsule(q, a, b, r), 1.6);
    }
    d
}
fn jacket_i(p: Vec3) -> f32 {
    // Tall narrow wedges: square padded shoulders with an edge, a waist, flat planes.
    let ax = (p.x * p.x + 0.1).sqrt();
    let q = vec3(ax, p.y, p.z);
    let t = table(&[[-46.0, 11.4, 8.0], [-36.0, 10.0, 7.2], [-27.0, 9.4, 6.9], [-17.0, 12.6, 8.4], [-9.0, 14.6, 7.8], [-4.0, 14.9, 6.6]], p.y);
    let e = 3.0f32;
    let r = ((ax / t[1]).powf(e) + (p.z.abs() / t[2]).powf(e)).powf(1.0 / e);
    let mut d = (r - 1.0) * t[2] * 0.8;
    // The shoulder: one straight slope from the neck to the pad, cut hard.
    let slope = (ax - 3.6) * 0.27 + (p.y + 1.6) * 0.963;
    d = smax(d, slope, 1.0);
    d = smin(d, ellipsoid(q, vec3(5.4, -17.0, 4.6), vec3(5.6, 7.5, 5.0)), 3.5);
    d
}

impl Character {
    pub fn new(prisoner: bool, root: Vec3, yaw: f32) -> Character {
        let head = Head::new(if prisoner { PRISONER } else { INSPECTOR }, 0.34);
        let hand = Hand::new(if prisoner { HAND_P } else { HAND_I }, 0.32);
        let f: fn(Vec3) -> f32 = if prisoner { jacket_p } else { jacket_i };
        let jacket = surface_nets(&f, vec3(-32.0, -48.0, -22.0), vec3(32.0, 8.0, 22.0), 0.8);
        let cut = jacket.pos.iter().map(|&p| {
            let n = grad(&f, p, 1.2);
            if prisoner { return n; }
            let s = |x: f32| x.signum() * x.abs().powf(1.7);
            vec3(s(n.x), s(n.y), s(n.z)).normalize_or(n)
        }).collect();
        let glasses = (!prisoner).then(|| Glasses::new(&head));
        let mut c = Character {
            prisoner, glasses, head, hand, jacket, cut, patches: vec![],
            joint: if prisoner { vec3(20.5, -9.5, -0.5) } else { vec3(12.7, -7.6, -0.2) },
            arm: if prisoner { [29.0, 27.0] } else { [27.0, 25.5] },
            seat: if prisoner { vec3(0.0, 8.0, 8.0) } else { vec3(0.0, 9.3, 3.2) },
            root, yaw,
        };
        c.dress(f);
        c
    }

    /// A shape painted on the jacket front, between two outlines.
    fn patch(&mut self, f: fn(Vec3) -> f32, a: &[Vec2], b: &[Vec2], off: [f32; 2], mat: u32, layer: f32, tone: f32) {
        let (w, h) = (14, 22);
        let mut pos = vec![];
        for j in 0..=h {
            let t = j as f32 / h as f32;
            let (pa, pb) = (curve(a, t), curve(b, t));
            for i in 0..=w {
                let u = i as f32 / w as f32;
                let c = pa.lerp(pb, u);
                let mut p = march(&f, vec3(c.x, c.y, 30.0), -Vec3::Z);
                if p.z < 0.0 { p.z = 0.0; }
                let n = grad(&f, p, 0.8);
                pos.push((p + n * mix(off[0], off[1], u), n));
            }
        }
        self.patches.push(Patch { w, h, pos, mat, layer, tone });
    }

    /// A drag line in the cloth: a leaf shape laid on the nearest surface.
    fn fold(&mut self, f: fn(Vec3) -> f32, line: [Vec3; 3], width: f32, tone: f32) {
        let (w, h) = (24, 4);
        let snap = |mut p: Vec3| {
            for _ in 0..8 { p -= grad(&f, p, 0.4) * f(p); }
            p
        };
        let at = |t: f32| curve3(&line, t);
        let mut pos = vec![];
        for j in 0..=h {
            for i in 0..=w {
                let t = i as f32 / w as f32;
                let p = snap(at(t));
                let n = grad(&f, p, 0.6);
                let along = (at((t + 0.03).min(1.0)) - at((t - 0.03).max(0.0))).normalize();
                // Blunt where the seam holds it, thin where the pull runs out.
                let fat = (std::f32::consts::PI * t.powf(0.62)).sin().max(0.0);
                let p = snap(p + along.cross(n) * width * fat * (j as f32 / h as f32 * 2.0 - 1.0));
                pos.push((p + n * 0.22, n));
            }
        }
        self.patches.push(Patch { w, h, pos, mat: JACKET_P, layer: 0.8, tone });
    }

    fn dress(&mut self, f: fn(Vec3) -> f32) {
        let v = vec2;
        let m = |p: &[Vec2]| p.iter().map(|q| vec2(-q.x, q.y)).collect::<Vec<_>>();
        if self.prisoner {
            // Work shirt, open at the neck; a borrowed jacket straining on one button.
            self.patch(f, &[v(-6.4, -1.8), v(-6.6, -8.0), v(-4.0, -17.0), v(0.3, -25.0)], &[v(6.4, -1.8), v(6.6, -8.0), v(4.0, -17.0), v(0.9, -25.0)], [0.2, 0.2], SHIRT_P, 1.0, 0.0);
            let l_in = [v(6.0, -2.4), v(5.6, -7.0), v(3.6, -16.0), v(-0.4, -25.5)];
            let l_out = [v(9.4, -2.6), v(11.8, -9.0), v(8.5, -17.0), v(0.6, -26.0)];
            self.patch(f, &l_in, &l_out, [0.9, 0.7], JACKET_P, 2.0, 0.10);
            self.patch(f, &m(&l_in), &m(&l_out), [0.9, 0.7], JACKET_P, 2.0, 0.10);
            for s in [1.0f32, -1.0] {
                let e = |p: &[Vec2], dx: f32| p.iter().map(|q| vec2((q.x + dx) * s, q.y - dx * 0.4)).collect::<Vec<_>>();
                // A dark edge on the shadow side; on the lamp's side only a step in tone.
                if s < 0.0 { self.patch(f, &e(&l_out, -0.05), &e(&l_out, 0.55), [0.6, 0.35], SEAM_P, 1.5, 0.0); }
                else { self.patch(f, &e(&l_out, -0.05), &e(&l_out, 1.5), [0.5, 0.3], JACKET_P, 1.2, -0.5); }
                // Shirt collar.
                self.patch(f, &[v(2.2 * s, 2.0), v(2.4 * s, -4.6), v(4.6 * s, -9.8)], &[v(7.0 * s, 3.0), v(7.0 * s, -2.5), v(4.9 * s, -9.9)], [0.9, 1.1], SHIRT_P, 1.8, 0.12);
            }
            self.patch(f, &[v(0.1, -26.5), v(0.9, -39.0), v(1.2, -46.0)], &[v(0.5, -26.5), v(1.4, -39.0), v(1.6, -46.0)], [0.2, 0.2], SEAM_P, 1.0, 0.0);
            self.disc(f, v(0.6, -27.2), 0.95, SEAM_P, 0.35);
            // Too tight: the cloth drags from the armhole to the spine and the button.
            let q = vec3;
            for (a, b, c, w, tone) in [
                (q(-20.0, -3.5, 0.0), q(-14.5, 0.0, 1.0), q(-8.0, 3.0, 0.0), 0.75, -0.34),
                (q(-20.0, -7.0, 4.0), q(-15.0, -2.6, 5.0), q(-8.5, -0.5, 5.0), 1.05, -0.34),
                (q(-20.0, -5.6, 3.0), q(-15.0, -1.4, 3.6), q(-10.0, 1.0, 3.6), 0.45, 0.22),
                (q(-19.0, -11.0, 7.0), q(-15.0, -6.4, 9.0), q(-11.4, -5.6, 9.0), 1.15, -0.34),
                (q(-19.0, -9.2, 6.4), q(-15.0, -4.8, 8.0), q(-11.8, -3.8, 8.0), 0.5, 0.22),
                (q(-18.0, -13.0, 9.0), q(-14.4, -10.4, 11.0), q(-10.0, -12.0, 12.0), 1.0, -0.34),
                (q(-16.4, -16.0, 10.0), q(-11.0, -17.0, 13.0), q(-3.0, -24.6, 14.0), 0.9, -0.34),
                (q(17.6, -12.0, 9.0), q(13.0, -13.0, 12.0), q(4.0, -23.8, 14.0), 0.8, -0.30),
                (q(17.0, -17.0, 9.0), q(11.0, -19.0, 12.0), q(3.0, -25.6, 14.0), 0.7, -0.30),
            ] { self.fold(f, [a, b, c], w, tone); }
        } else {
            self.patch(f, &[v(-4.0, 1.5), v(-3.6, -5.0), v(-2.0, -11.0), v(0.0, -17.0)], &[v(4.0, 1.5), v(3.6, -5.0), v(2.0, -11.0), v(0.4, -17.0)], [0.2, 0.2], BLOUSE_I, 1.0, 0.0);
            let l_in = [v(4.4, -1.6), v(3.6, -5.5), v(1.9, -11.0), v(-0.4, -17.6)];
            let l_out = [v(6.4, -1.8), v(7.6, -8.2), v(4.8, -12.6), v(0.5, -18.0)];
            self.patch(f, &l_in, &l_out, [0.6, 0.45], JACKET_I, 2.0, 0.12);
            self.patch(f, &m(&l_in), &m(&l_out), [0.6, 0.45], JACKET_I, 2.0, 0.12);
            for s in [1.0f32, -1.0] {
                let e = |p: &[Vec2], dx: f32| p.iter().map(|q| vec2((q.x + dx) * s, q.y - dx * 0.4)).collect::<Vec<_>>();
                self.patch(f, &e(&l_out, -0.05), &e(&l_out, 0.35), [0.4, 0.25], SEAM_I, 1.5, 0.0);
                self.patch(f, &[v(4.9 * s, -5.4), v(7.8 * s, -7.4)], &[v(4.9 * s, -5.15), v(7.8 * s, -6.7)], [0.7, 0.7], SEAM_I, 2.5, 0.0);
                // Plain pointed collar, closed; its shadow first.
                self.patch(f, &[v(-0.1 * s, -0.9), v(0.4 * s, -3.4), v(3.3 * s, -7.8)], &[v(4.9 * s, 1.8), v(5.1 * s, -2.5), v(3.7 * s, -7.9)], [0.5, 0.6], BLOUSE_I, 1.5, -0.62);
                self.patch(f, &[v(0.15 * s, -0.5), v(0.7 * s, -3.0), v(3.3 * s, -7.2)], &[v(4.6 * s, 2.0), v(4.8 * s, -2.2), v(3.6 * s, -7.3)], [0.7, 0.8], BLOUSE_I, 1.8, 0.12);
            }
            self.patch(f, &[v(0.3, -18.5), v(0.5, -30.0), v(0.5, -46.0)], &[v(0.55, -18.5), v(0.8, -30.0), v(0.8, -46.0)], [0.2, 0.2], SEAM_I, 1.0, 0.0);
            for y in [-19.0, -25.0, -31.0] { self.disc(f, v(-0.6, y), 0.62, SEAM_I, 0.35); }
        }
    }
    fn disc(&mut self, f: fn(Vec3) -> f32, c: Vec2, r: f32, mat: u32, tone: f32) {
        let n = 5;
        let top: Vec<Vec2> = (0..=n).map(|i| { let a = std::f32::consts::PI * i as f32 / n as f32; c + vec2(-a.cos(), a.sin()) * r }).collect();
        let bot: Vec<Vec2> = (0..=n).map(|i| { let a = std::f32::consts::PI * i as f32 / n as f32; c + vec2(-a.cos(), -a.sin()) * r }).collect();
        self.patch(f, &top, &bot, [0.3, 0.3], mat, 3.0, tone);
    }

    fn body_turn(&self, y: f32, o: &Pose) -> Quat {
        let k = smoothstep(-48.0, -4.0, y);
        Quat::from_rotation_x(o.lean * k) * Quat::from_rotation_z(-o.sway * k) * Quat::from_rotation_y(o.twist * k)
    }
    fn body_deform(&self, p: Vec3, o: &Pose) -> Vec3 {
        let mut q = p;
        let up = smoothstep(-34.0, -6.0, p.y);
        for s in 0..2 {
            let sg = [-1.0, 1.0][s];
            let w = smoothstep(3.0, self.joint.x * 0.95, p.x * sg) * up;
            q.y += w * (o.shoulder[s] * 4.2 + o.breath * 0.35);
            q.x -= sg * w * o.shoulder[s] * 1.0;
            q.z += w * o.shoulder[s].max(0.0) * 0.8;
        }
        q.z += o.breath * 0.45 * smoothstep(-2.0, 8.0, p.z) * smoothstep(-44.0, -20.0, p.y);
        q.y += o.breath * 0.18 * up;
        // Bend from the seat upwards.
        let c = vec3(0.0, -46.0, 0.0);
        c + self.body_turn(p.y, o) * (q - c)
    }
    pub fn root_m(&self) -> Affine3A {
        Affine3A::from_translation(self.root) * Affine3A::from_rotation_y(self.yaw)
    }

    /// Everything of this person, in the world. `wood` = height of the table top.
    pub fn build(&self, o: &Pose, wood: f32) -> Mesh {
        // Head and hands are the big meshes; the head gets its own core.
        std::thread::scope(|sc| {
            let head = sc.spawn(|| self.head.build(&o.face));
            self.dressed(o, wood - self.root.y, head)
        })
    }
    fn dressed<'a>(&'a self, o: &Pose, wood: f32, head: std::thread::ScopedJoinHandle<'a, Mesh>) -> Mesh {
        let mut m = Mesh::default();
        let cloth = if self.prisoner { JACKET_P } else { JACKET_I };
        let fray = if self.prisoner { 0.55 } else { 0.30 };
        let d = |p: Vec3| self.body_deform(p, o);
        // Jacket.
        for (p, n) in self.jacket.pos.iter().zip(&self.cut) {
            m.v.push(vert(d(*p), self.body_turn(p.y, o) * *n, cloth).rest(*p * 0.55).part(5).loose(0.05).ext(-9.0, 9.0, 1.0, fray));
        }
        m.i = self.jacket.idx.clone();
        for (k, pa) in self.patches.iter().enumerate() {
            // Shirt, lapels and collar are forms; seams and drag lines are drawn.
            let form = !matches!(pa.mat, SEAM_P | SEAM_I) && pa.layer >= 1.0;
            m.grid(pa.w, pa.h, |u, v| {
                let i = (u * pa.w as f32).round() as usize + (v * pa.h as f32).round() as usize * (pa.w + 1);
                let (p, n) = pa.pos[i];
                // A shirt stays a pale shirt, even in shadow.
                let lo = if matches!(pa.mat, SHIRT_P | BLOUSE_I) && pa.tone > -0.3 { 0.14 } else { -9.0 };
                let vt = vert(d(p), self.body_turn(p.y, o) * n, pa.mat).rest(p * 0.55).layer(pa.layer).tone(pa.tone).loose(0.05).ext(lo, if pa.mat == SHIRT_P { 0.80 } else { 9.0 }, 1.0, fray * 0.6);
                if form { vt.part(12 + k as u32 % 14) } else { vt }
            });
        }

        // Collars stand round the neck: shirt inside, jacket outside.
        let mut band = |a0: f32, top: [f32; 3], bot: [f32; 3], mat: u32, tone: f32, part: u32| {
            m.grid(40, 3, |u, v| {
                let a = (u * 2.0 - 1.0) * a0;
                // The band dips towards the front, as cloth does.
                let dip = (1.0 - a.cos()) * 0.5;
                // Its two ends run down to points.
                let v = v * smoothstep(1.0, 0.45, (u * 2.0 - 1.0).abs());
                let (rx, rz, y) = (mix(bot[0], top[0], v), mix(bot[1], top[1], v), mix(bot[2], top[2], v) - dip * mix(7.0, 5.4, v));
                let p = vec3(a.sin() * rx, y, -a.cos() * rz - 1.0 + dip * 2.0);
                vert(d(p), self.body_turn(p.y, o) * vec3(a.sin(), 0.35, -a.cos()).normalize(), mat).rest(p * 0.55).tone(tone).loose(0.05).part(part).ext(-9.0, 9.0, 1.0, 0.1)
            });
        };
        if self.prisoner {
            band(2.30, [7.9, 8.0, 3.0], [8.6, 9.0, -2.5], SHIRT_P, -0.10, 8);
            band(2.15, [8.9, 9.6, 3.6], [11.8, 11.6, -3.0], JACKET_P, 0.05, 9);
        } else {
            band(2.75, [5.2, 5.6, 3.2], [5.8, 6.2, -1.8], BLOUSE_I, 0.0, 8);
            band(2.20, [6.2, 6.8, 1.8], [8.0, 8.0, -3.4], JACKET_I, 0.05, 9);
        }

        // Head on its neck.
        let r = Quat::from_rotation_x(o.lean) * Quat::from_rotation_z(-o.sway) * Quat::from_rotation_y(o.twist);
        let f = &o.face;
        let seat = d(vec3(0.0, -4.0, 0.0)) + r * (self.seat + vec3(0.0, 4.0 - o.sink, o.thrust));
        // The head looks level unless told otherwise: it does not inherit the lean.
        let hr = Quat::from_rotation_y(f.yaw + o.twist) * Quat::from_rotation_x(f.nod) * Quat::from_rotation_z(-f.tilt);
        let piv = self.head.s.pivot;
        let hm = Affine3A::from_translation(seat) * Affine3A::from_quat(hr) * Affine3A::from_translation(-piv);
        let mut h = head.join().unwrap();
        if let Some(g) = &self.glasses { g.wear(&mut h, f.yaw); }
        h.transform(hm);
        m.append(&h);
        self.neck(&mut m, o, r, hm);

        // Arms. A hand that holds the other one is posed after it.
        let mut bones: Bones = vec![];
        let order = if o.hands[0].hold > 0.0 { [1usize, 0] } else { [0, 1] };
        for s in order {
            let sg = [-1.0, 1.0][s];
            let at = &o.hands[s];
            let sh = d(vec3(self.joint.x * sg, self.joint.y, self.joint.z));
            let len = self.arm.map(|l| l * at.tuck);
            let pole = at.elbow * vec3(sg, 1.0, 1.0);
            let reach = |wrist: Vec3| {
                // An elbow rests on the table, not in it.
                let r = if self.prisoner { 4.2 } else { 3.1 };
                let mut o = elbow(sh, wrist, len, pole);
                for k in 1..14 {
                    if o.0.y - r > wood || self.root_m().transform_point3(o.0).z < crate::scene::TABLE_EDGE { break; }
                    o = elbow(sh, wrist, len, pole.normalize() + Vec3::Y * 0.12 * k as f32);
                }
                o
            };
            let mut pl = place(reach(at.wrist).1, at.fwd, at.back);
            let mut fingers = at.fingers;
            let right = s == 0;
            if o.pencil && right {
                // The point is on the paper; the hand hangs where that puts it.
                fingers.f[0] = self.hand.pen.f[0];
                fingers.f[1] = self.hand.pen.f[1];
                fingers.t = self.hand.pen.t;
                pl.translation.y += wood + 1.0 - pl.transform_point3(self.hand.shaft[1]).y;
                fingers = self.hand.rest_outer(&fingers, pl, wood);
            } else {
                (fingers, pl) = self.hand.solve(right, &fingers, pl, wood, at.touch, &bones, at.hold);
            }
            let (e, w) = reach(pl.translation.into());
            pl.translation = w.into();
            self.sleeve(&mut m, sg, sh, e, w);
            m.append(&self.hand.build(right, &fingers, pl, w - e));
            if bones.is_empty() { bones = self.hand.bones(right, &fingers, pl); }
            if o.pencil && right {
                pencil(&mut m, pl.transform_point3(self.hand.shaft[0]), pl.transform_point3(self.hand.shaft[1]));
            }
        }
        m.transform(self.root_m());
        if !self.prisoner { m.shift_parts(32); }
        m
    }

    /// A drawn neck: one lit plane, one shadow under the jaw, one line of muscle.
    fn neck(&self, m: &mut Mesh, o: &Pose, r: Quat, hm: Affine3A) {
        let (skin, line) = if self.prisoner { (SKIN_P, LINE_P) } else { (SKIN_I, LINE_I) };
        // Wide where it leaves the collar, tapering to the skull. It starts well
        // below the collar's edge, so its end can never be seen.
        let (wide, thin) = if self.prisoner { ([7.4, 6.6], [6.0, 6.0]) } else { ([4.7, 4.5], [3.7, 4.1]) };
        let base = self.body_deform(vec3(0.0, -8.0, if self.prisoner { -0.5 } else { -0.4 }), o);
        let piv = self.head.s.pivot;
        let top = hm.transform_point3(piv + vec3(0.0, 1.5, if self.prisoner { -0.6 } else { -0.2 }));
        let hup = hm.transform_vector3(Vec3::Y);
        let (c1, c2) = (base + r * Vec3::Y * 6.0, top - hup * 4.0);
        let yaw = o.face.yaw * 0.6;
        let at = |a: f32, v: f32| {
            let s = 1.0 - v;
            let c = base * s * s * s + c1 * 3.0 * s * s * v + c2 * 3.0 * s * v * v + top * v * v * v;
            // Drawn in at the top, so it stays inside the skull however the head turns.
            let k = smoothstep(0.05, 0.85, v);
            let slim = mix(1.0, 0.62, smoothstep(0.88, 1.0, v));
            let thin = [thin[0] * slim, thin[1] * slim];
            let n = r * vec3(a.cos(), 0.0, a.sin());
            (c + r * vec3(a.cos() * mix(wide[0], thin[0], k), 0.0, a.sin() * mix(wide[1], thin[1], k)), n)
        };
        let front = std::f32::consts::FRAC_PI_2;
        // Where the jaw's shadow ends: lower when the chin is down, higher when it lifts.
        let edge = if self.prisoner { 0.52 } else { 0.60 } - o.face.nod * 0.45;
        m.grid(40, 18, |u, v| {
            let a = u * std::f32::consts::TAU;
            let (p, n) = at(a, v);
            let facing = (a - front - yaw).cos();
            let chin = smoothstep(edge - 0.03, edge + 0.03, v + if self.prisoner { 0.10 } else { 0.30 } * (1.0 - facing));
            vert(p, n, skin).rest(vec3(a.cos() * 7.0, v * 14.0 - 24.0, a.sin() * 7.0)).loose(0.0).part(2).aux(vec4(-9.0, -9.0, 0.0, 0.0)).ext(-0.24, mix(0.80, 0.0, chin), 0.0, 0.25)
        });
        // The muscle from behind the ear to the notch of the collar: on the side we see,
        // a wedge that thins as it goes down, not a string.
        let sg = if self.prisoner { 1.0 } else { -1.0 };
        m.grid(20, 1, |u, v| {
            let h = mix(edge + 0.02, 0.92, u);
            let a = front + yaw * h + sg * mix(0.70, 1.25, u);
            let w = mix(0.012, 0.050, u) * (1.0 - (2.0 * u - 1.0).powi(6)).max(0.0).sqrt();
            let (p, n) = at(a + w * (v * 2.0 - 1.0), h);
            vert(p + n * 0.08, n, line).loose(0.0).layer(1.0).ext(0.0, 0.0, 0.0, 0.0)
        });
    }

    fn sleeve(&self, m: &mut Mesh, sg: f32, sh: Vec3, e: Vec3, w: Vec3) {
        let (cloth, r) = if self.prisoner { (JACKET_P, [7.9, 6.5, 6.3, 4.9, 3.7]) } else { (JACKET_I, [4.0, 3.3, 3.25, 2.6, 2.3]) };
        let fw = (w - e).normalize();
        // A borrowed sleeve stops well short of the wrist.
        let end = w - fw * if self.prisoner { 3.0 } else { 1.6 };
        let la = (e - sh).length();
        let lb = (end - e).length();
        // His elbow is a bend, hers is a corner.
        let cut = la * if self.prisoner { 0.72 } else { 0.90 };
        let path = |t: f32| {
            let s = t * (la + lb);
            let (a, b) = (sh + (e - sh) * (cut / la), e + (end - e) * ((la - cut).min(lb * 0.6) / lb));
            let lc = la - cut + (b - e).length();
            if s < cut { sh + (e - sh) * (s / la) } else if s < cut + lc {
                let u = (s - cut) / lc;
                a * (1.0 - u) * (1.0 - u) + e * 2.0 * u * (1.0 - u) + b * u * u
            } else { b + (end - b) * ((s - cut - lc) / (la + lb - cut - lc)).min(1.0) }
        };
        let te = la / (la + lb);
        let rad = |t: f32| {
            let x = if t < te { t / te * 2.0 } else { 2.0 + (t - te) / (1.0 - te) * 2.0 };
            let i = (x as usize).min(3);
            mix(r[i], r[i + 1], smoothstep(0.0, 1.0, x - i as f32))
        };
        // Inside of the bend, for the folds.
        let inner = ((sh + w) * 0.5 - e).normalize_or(Vec3::Y);
        let from = m.v.len();
        let fi = m.i.len();
        let seed = if sg > 0.0 { 0.0 } else { 1.7 };
        m.grid(30, 46, |u, v| {
            let a = u * std::f32::consts::TAU;
            let c = path(v);
            let dir = (path((v + 0.02).min(1.0)) - path((v - 0.02).max(0.0))).normalize();
            let x = (inner - dir * inner.dot(dir)).normalize();
            let y = dir.cross(x);
            let near = (-((v - te) / 0.16).powi(2)).exp();
            let ins = smoothstep(-0.5, 1.0, a.cos());
            // Zigzag folds squeezed on the inside of the elbow, slack ones near the cuff.
            let fk = if self.prisoner { 1.0 } else { 0.35 };
            let fold = fk * near * ins * 0.042 * ((v - te) * 62.0 + a.sin() * 2.4 + seed).sin()
                + fk * 0.045 * smoothstep(te, 1.0, v) * ((v * 30.0 + a.sin() * 1.8 + a.cos() * 0.7 + seed).sin())
                + fk * 0.018 * smoothstep(0.35, 0.0, v) * ((v * 26.0 + (a * 1.0 + seed).sin() * 3.0).sin());
            // Round for him, a squared section with straight edges for her.
            let sq = if self.prisoner { 1.0 } else { (a.cos().abs().powf(3.4) + a.sin().abs().powf(3.4)).powf(-1.0 / 3.4) * 0.94 };
            // The head of the sleeve is rounded off inside the shoulder.
            let cap = mix(0.45, 1.0, smoothstep(0.0, 0.16, v).sqrt());
            // Taken in on the inside of the bend, so the tube never folds through itself.
            let tuck = if self.prisoner { 1.0 - 0.30 * near * ins * ins } else { 1.0 };
            let rr = rad(v) * (1.0 + fold) * sq * cap * tuck;
            vert(c + (x * a.cos() + y * a.sin()) * rr, Vec3::Z, cloth).rest(vec3(a.sin() * 3.4, v * 26.0, a.cos() * 3.4 + 30.0 * sg)).loose(0.05).part(if sg < 0.0 { 6 } else { 7 }).ext(-9.0, 9.0, 1.0, if self.prisoner { 0.45 } else { 0.22 } * smoothstep(0.97, 0.80, v))
        });
        m.renormal(from, fi, if self.prisoner { 4 } else { 1 });
        // Dark inside of the cuff, then a band of shirt for her.
        let ring = |m: &mut Mesh, c: Vec3, r0: f32, r1: f32, c1: Vec3, mat: u32, tone: f32| {
            let x = fw.any_orthonormal_vector();
            let y = fw.cross(x);
            m.grid(26, 1, |u, v| {
                let a = u * std::f32::consts::TAU;
                let d = x * a.cos() + y * a.sin();
                // The cuff is a flat strip of paint: no cast shadows to break it up.
                vert(c.lerp(c1, v) + d * mix(r0, r1, v), d, mat).tone(tone).loose(0.0).ext(0.14, 0.7, 0.0, 0.0)
            });
        };
        if !self.prisoner {
            ring(m, end - fw * 0.8, 1.8, 2.35, end + fw * 0.1, BLOUSE_I, 0.0);
            ring(m, end + fw * 0.1, 2.35, 2.40, end + fw * 1.5, BLOUSE_I, 0.0);
        }
        ring(m, end + fw * 0.02, r[4], 1.0, end - fw * 0.6, if self.prisoner { SEAM_P } else { SEAM_I }, -1.0);
    }
}

/// Reading glasses, low on the nose: one dark wire, one short touch of light.
/// Built once; only the reflections in the lenses move with the head.
struct Glasses {
    wire: Mesh,
    z: f32,
}
impl Glasses {
    /// Half the thickness of the wire, and the height of the lenses, cm.
    const W: f32 = 0.088;
    const Y: f32 = -2.45;
    fn at(z: f32, s: f32, q: Vec2) -> Vec3 {
        // The two lenses follow the curve of the face.
        let p = vec3(2.72 * s + q.x, Self::Y + q.y, z);
        vec3(p.x, p.y, p.z - (p.x.abs() - 1.0).max(0.0).powi(2) * 0.075)
    }
    fn new(head: &Head) -> Glasses {
        const W: f32 = Glasses::W;
        const Y: f32 = Glasses::Y;
        let face = |p: Vec3| head.s.sdf(p);
        let z = march(&face, vec3(0.0, Y + 0.35, 16.0), -Vec3::Z).z - 0.75;
        let ink = |v: Vertex, layer: f32| v.loose(0.0).layer(layer);
        let mut h = Mesh::default();
        for s in [-1.0f32, 1.0] {
            let rim = |a: f32, off: f32| {
                // Half-moon: flat top, round bottom.
                let q = |a: f32| {
                    let (ca, sa) = (a.cos(), a.sin());
                    let y = if sa > 0.0 { sa.powf(0.6) * 0.62 } else { -(-sa).powf(0.85) * 1.30 };
                    vec2(ca.signum() * ca.abs().powf(0.8) * 1.90, y)
                };
                let (p, t) = (q(a), q(a + 0.04) - q(a - 0.04));
                let n = vec2(t.y, -t.x).normalize_or(vec2(1.0, 0.0));
                Self::at(z, s, p + n * off)
            };
            h.grid(48, 1, |u, v| ink(vert(rim(u * std::f32::consts::TAU, W * (v * 2.0 - 1.0)), Vec3::Z, FRAME), 4.0));
            // The touch of lamplight, on the lamp's side of each rim.
            h.grid(8, 1, |u, v| ink(vert(rim(mix(3.75, 4.55, u), W * 0.8 * (v * 2.0 - 1.0)), Vec3::Z, GOLD), 4.6));
            // Arm back to the ear, a little thinner where it hooks over.
            h.grid(14, 1, |u, v| {
                let a = Self::at(z, s, vec2(1.90 * s, 0.35));
                let mut p = a.lerp(vec3(6.45 * s, 0.75, -0.4), u);
                // Along the outside of the head, wherever that is.
                if p.z < 8.6 { p.x = s * march(&face, vec3(13.0, p.y, p.z), -Vec3::X).x.max(p.x.abs()) + s * 0.30; }
                ink(vert(p + Vec3::Y * (v - 0.5) * 2.0 * mix(W, 0.066, u), vec3(s, 0.2, 0.3).normalize(), FRAME), 3.2)
            });
        }
        // The bridge sits on the nose, with its shadow just below it.
        for (mat, dy, lay, w) in [(LINE_I, -0.24, 1.4, 0.10), (FRAME, 0.0, 4.0, W)] {
            h.grid(12, 1, |u, v| {
                let x = (u * 2.0 - 1.0) * 0.92;
                let y = Y + 0.30 + 0.22 * (1.0 - (x / 0.92).powi(2)) + dy;
                let on = march(&face, vec3(x, y, 16.0), -Vec3::Z).z.max(z - 0.45);
                vert(vec3(x, y + (v * 2.0 - 1.0) * w, on + 0.12), Vec3::Z, mat).loose(0.0).layer(lay).ext(0.2, 0.2, 0.0, 0.0)
            });
        }
        Glasses { wire: h, z }
    }
    fn wear(&self, h: &mut Mesh, yaw: f32) {
        h.append(&self.wire);
        for s in [-1.0f32, 1.0] {
            // A slip of reflected lamp that slides across the lens as the head turns.
            h.grid(6, 4, |u, v| {
                let x = (-0.62 - yaw * 1.1).clamp(-0.95, 0.75) + mix(-0.20, 0.16, u) + v * 0.32;
                vert(Self::at(self.z, s, vec2(x * 1.35, mix(-0.75, 0.36, v))), Vec3::Z, LENS).loose(0.0).layer(3.0)
            });
        }
    }
}

/// Two-bone arm. Returns elbow and the wrist actually reached.
fn elbow(s: Vec3, w: Vec3, l: [f32; 2], pole: Vec3) -> (Vec3, Vec3) {
    let v = w - s;
    let d = v.length().min(l[0] + l[1] - 0.3).max((l[0] - l[1]).abs() + 0.3);
    let dir = v.normalize();
    let a = (l[0] * l[0] - l[1] * l[1] + d * d) / (2.0 * d);
    let h = (l[0] * l[0] - a * a).max(0.0).sqrt();
    let n = (pole - dir * pole.dot(dir)).normalize();
    (s + dir * a + n * h, s + dir * d)
}

pub fn pencil(m: &mut Mesh, a: Vec3, b: Vec3) {
    let d = (b - a).normalize();
    let x = d.any_orthonormal_vector();
    let y = d.cross(x);
    let len = (b - a).length();
    let mut seg = |t0: f32, t1: f32, r0: f32, r1: f32, mat: u32| {
        m.grid(8, 1, |u, v| {
            let g = u * std::f32::consts::TAU;
            let n = x * g.cos() + y * g.sin();
            vert(a + d * mix(t0, t1, v) + n * mix(r0, r1, v), n, mat).loose(0.0).layer(0.4)
        });
    };
    seg(0.0, 0.7, 0.36, 0.36, SCAR);
    seg(0.7, len - 1.3, 0.36, 0.36, WOOD);
    seg(len - 1.3, len - 0.35, 0.36, 0.12, PAPER);
    seg(len - 0.35, len, 0.12, 0.02, INKLINE);
}
