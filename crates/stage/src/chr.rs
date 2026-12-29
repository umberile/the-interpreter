//! A character: sculpted parts, the rig that moves them, and the drawn ink that rides on the face.
//! Character space: origin on the chair at table-top height, facing +z, own left on +x.
use crate::hand::{self, HandMesh, HandPose, HandSpec};
use crate::head::{self, Face, mouth_line};
use crate::keep::Kept;
use crate::light::{Graph, Plates};
use crate::rib::Ribs;
use crate::sdf::*;
use crate::work::{Meter, threads};
use glam::{Mat4, Vec3};

/// One arm: where the wrist is, how the hand is turned, where the elbow leans, and the hand pose.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arm {
    pub wrist: Vec3,
    pub fingers: Vec3,
    pub back: Vec3,
    pub pole: Vec3,
    pub pose: HandPose,
}

/// Everything the game may change. Angles in degrees, amounts mostly -1..1. Index 0 = own left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub neck: [f32; 2],
    pub brow_in: [f32; 2],
    pub brow_out: [f32; 2],
    pub frown: f32,
    /// The upper lids: 0 is shut, 0.8 at rest, 1.6 as wide as they go. Less than 0 is shut too.
    pub lid: [f32; 2],
    pub lower: [f32; 2],
    pub gaze: [f32; 2],
    pub corner: [f32; 2],
    pub wide: f32,
    pub jaw: f32,
    pub press: f32,
    pub upper_lip: f32,
    pub pout: f32,
    pub cheek: f32,
    pub flare: f32,
    pub shoulder: [f32; 2],
    pub lean: [f32; 2],
    /// The trunk turned on the chair, degrees to own left. The head goes with it.
    pub twist: f32,
    pub breath: f32,
    pub arm: [Arm; 2],
}

pub struct Spec {
    pub face: Face,
    pub idx: u32,
    pub sculpt: fn(Vec3) -> f32,
    pub hair: Option<fn(Vec3) -> f32>,
    pub torso: fn(Vec3) -> f32,
    pub under: fn(Vec3) -> f32,
    pub torso_ink: fn(Vec3) -> (f32, f32),
    pub neck_base: Vec3,
    pub shoulder: Vec3,
    pub upper: f32,
    pub fore: f32,
    pub sleeve: [f32; 4],
    pub cuff_short: f32,
    pub fold: f32,
    /// How far down the arm the shoulder seam hangs, for a coat that has become too big. 0: it sits where it belongs.
    pub seam: f32,
    pub hand: HandSpec,
    pub root: Mat4,
    pub beard: f32,
    pub iris: f32,
    pub cloth_marks: fn(&mut Ribs, &mut Ribs),
    pub head_marks: fn(&mut Ribs),
    pub hair_marks: fn(&mut Ribs),
    pub light_edit: fn(Vec3, Vec3, Vec3, f32) -> f32,
}
pub fn hand_frame(a: &Arm, w: Vec3, side: f32) -> Mat4 {
    let fz = a.fingers.normalize();
    let by = (a.back - fz * a.back.dot(fz)).normalize();
    let bx = by.cross(fz);
    Mat4::from_translation(w) * Mat4::from_mat3(glam::Mat3::from_cols(bx, by, fz)) * Mat4::from_scale(v(-side, 1., 1.))
}
/// Tones at which the face turns from black to amber and from amber to paper.
pub const FACE_LEVELS: (f32, f32) = (0.24, 0.60);
pub(crate) struct Skin {
    pub raw: Raw,
    pub st: Vec<[f32; 2]>,
    pub ao: Vec<f32>,
    pub ink: Vec<[f32; 2]>,
}
crate::keep::kept!(Skin { raw, st, ao, ink });
pub struct Asset {
    pub spec: Spec,
    pub(crate) head: Skin,
    pub(crate) morphs: Vec<Vec<(u32, Vec3)>>,
    pub(crate) jaw_w: Vec<f32>,
    pub(crate) neck_w: Vec<f32>,
    pub(crate) hair: Option<Skin>,
    pub(crate) torso: Skin,
    pub(crate) under: Skin,
    pub(crate) hand: HandMesh,
    pub chart: [Vec<u8>; 2],
    pub(crate) plates: Plates,
    pub(crate) marks: [Ribs; 4], // light on the face; gouge marks on coat, on what is under it, on the head, on worn hair
}

/// Everything but the `Spec`, which is a part of the program.
impl Asset {
    pub(crate) fn put(&self, to: &mut Vec<u8>) {
        let Asset { spec: _, head, morphs, jaw_w, neck_w, hair, torso, under, hand, chart, plates, marks } = self;
        head.put(to);
        morphs.put(to);
        jaw_w.put(to);
        neck_w.put(to);
        hair.put(to);
        torso.put(to);
        under.put(to);
        hand.put(to);
        chart.put(to);
        plates.put(to);
        marks.put(to);
    }
    pub(crate) fn get(spec: Spec, from: &mut &[u8]) -> Option<Asset> {
        Some(Asset {
            spec,
            head: Kept::get(from)?,
            morphs: Kept::get(from)?,
            jaw_w: Kept::get(from)?,
            neck_w: Kept::get(from)?,
            hair: Kept::get(from)?,
            torso: Kept::get(from)?,
            under: Kept::get(from)?,
            hand: Kept::get(from)?,
            chart: Kept::get(from)?,
            plates: Kept::get(from)?,
            marks: Kept::get(from)?,
        })
    }
    /// Everything on them that is made of triangles.
    pub(crate) fn raws(&self) -> Vec<&crate::sdf::Raw> {
        let skins = [&self.head, &self.torso, &self.under].into_iter().chain(&self.hair).map(|s| &s.raw);
        let ribs = self.marks.iter().chain([&self.hand.marks]).map(|r| &r.raw);
        skins.chain(ribs).chain([&self.hand.raw]).collect()
    }
}

fn par<T: Send + Default + Clone>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut o = vec![T::default(); n];
    let c = n.div_ceil(threads()).max(1);
    std::thread::scope(|s| {
        for (k, ch) in o.chunks_mut(c).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (j, e) in ch.iter_mut().enumerate() {
                    *e = f(k * c + j);
                }
            });
        }
    });
    o
}
const NM: usize = 17;
/// Down inside the shirt collar it is dark.
pub(crate) fn inside_collar(p: Vec3) -> bool {
    p.y > 19.5 && (p.x / 4.75).powi(2) + ((p.z + 0.7) / 5.2).powi(2) < 1.0
}
/// Past this the iris would be jammed into the corner and the eye would stare.
const MAX_GAZE: f32 = 21.0;
pub fn bump(p: Vec3, c: Vec3, s: Vec3) -> f32 {
    let q = (p - c) / s;
    let r = q.length_squared();
    if r > 6.0 { 0.0 } else { (-r).exp() }
}

/// Displacement of rest point `p` for each expression control at full strength.
fn morph_at(f: &Face, p: Vec3) -> [Vec3; NM] {
    let mut o = [Vec3::ZERO; NM];
    let k = f.eye.x / 3.25;
    let lid = ss(1.10, 1.95, p.y); // never drag the drawn eye with the brow
    for (s, i) in [(1.0f32, 0usize), (-1.0, 1)] {
        let q = v(p.x * s, p.y, p.z);
        let m = |d: Vec3| v(d.x * s, d.y, d.z);
        o[i] = m(v(-0.1, 1.0, 0.1)) * bump(q, v(1.25 * k, f.brow_y, 8.2), v(1.5, 1.7, 3.0)) * lid * 1.35;
        o[2 + i] = m(v(0.0, 1.0, 0.0)) * bump(q, v(4.2 * k, f.brow_y, 6.8), v(1.9, 1.8, 3.4)) * lid * 0.9;
        o[4 + i] = m(v(-0.55, -0.55, 0.28)) * bump(q, v(1.5 * k, f.brow_y - 0.1, 8.0), v(1.5, 1.2, 3.0)) * lid * 0.95;
        o[6 + i] = m(v(0.25, 0.8, -0.05)) * bump(q, v(f.mouth_hw + 0.15, f.mouth_y, 7.6), v(1.35, 1.25, 2.6));
        o[8 + i] = m(v(0.75, 0.0, -0.35)) * bump(q, v(f.mouth_hw, f.mouth_y, 7.8), v(1.5, 1.4, 2.6));
        o[10 + i] = m(v(0.1, 0.65, 0.28)) * bump(q, v(4.0 * k, -2.4, 6.6), v(1.8, 1.3, 2.6)) * ss(-0.9, -1.7, p.y);
        o[12 + i] = m(v(0.0, 0.55, 0.1))
            * bump(q, v(1.5, f.mouth_y + 1.0, 8.6), v(1.2, 1.2, 2.2))
            * ss(f.mouth_y - 0.05, f.mouth_y + 0.1, p.y);
        o[14 + i] = m(v(0.3, 0.08, 0.0)) * bump(q, v(1.5 * k, f.nose_y + 0.7, 9.0), v(0.7, 0.8, 1.4));
    }
    o[16] = v(0.0, 0.7, 0.35)
        * bump(p, v(0., f.mouth_y - 1.9, 8.6), v(2.2, 1.4, 2.6))
        * ss(f.mouth_y + 0.1, f.mouth_y - 0.3, p.y);
    o
}
fn jaw_weight(f: &Face, p: Vec3) -> f32 {
    let x = p.x.abs();
    let ml = mouth_line(f, x);
    // cheeks and jaw: a soft hinge region
    let side = ss(f.nose_y - 0.3, f.chin_y + 2.6, p.y - 0.18 * (p.z - 4.0).min(0.0) * 1.0);
    let back = ss(-2.0, 2.5, p.z);
    let soft = side * back;
    if p.z < 3.0 {
        return soft;
    }
    let m = (1.0 - (x / f.mouth_hw).powi(2)).max(0.0).sqrt();
    let hard = ss(ml + 0.13, ml - 0.13, p.y);
    let near = 1.0 - ss(0.2, 3.2, (p.y - ml).abs());
    mix(soft, mix(soft, hard, m), near.max(if p.y > ml { 0.9 } else { 0.0 }))
}

/// Test switches from the environment: LINO_MESH stretches the mesh spacing, LINO_SS sets samples per pixel side.
pub fn quality(k: &str, d: f32) -> f32 {
    std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d)
}
/// How wide the mesh is spaced: 1 is two millimetres on a face. Up to 1.6 nobody can tell the prints apart.
pub const SPACING: f32 = 1.3;
impl Asset {
    pub fn build(spec: Spec) -> Asset {
        Self::build_telling(spec, SPACING, &Meter::default())
    }
    /// The same with the mesh spaced as wide as `spacing` says, telling `meter` how far it has come.
    pub fn build_telling(spec: Spec, spacing: f32, meter: &Meter) -> Asset {
        let sc = spec.sculpt;
        let f = spec.face;
        let q = quality("LINO_MESH", spacing);

        let skin = |g: fn(Vec3) -> f32,
                    lo: Vec3,
                    hi: Vec3,
                    h: f32,
                    reach: f32,
                    hide: &dyn Fn(Vec3) -> bool,
                    st: &(dyn Fn(Vec3, Vec3) -> [f32; 2] + Sync),
                    ink: &(dyn Fn(Vec3) -> (f32, f32) + Sync),
                    work: u32| {
            let mut raw = mesh(lo, hi, h, &g);
            raw.cull(hide);
            meter.add(work / 2);
            let n = raw.pos.len();
            let ao = par(n, |i| ao(&g, raw.pos[i], raw.nrm[i], reach));
            let st = par(n, |i| st(raw.pos[i], raw.nrm[i]));
            let ink = par(n, |i| {
                let k = ink(raw.pos[i]);
                [k.0, k.1]
            });
            meter.add(work - work / 2);
            Skin { raw, st, ao, ink }
        };
        let none = |_: Vec3| (9.0, 0.0);
        // Marks on skin run round the form: across the brow, over the cheek, round the neck.
        let head = skin(
            sc,
            v(-11., -21., -15.),
            v(11., 13.5, 13.),
            0.20 * q,
            1.5,
            &|p| p.y < -19.5,
            &|p, _| {
                let a = p.x.atan2(p.z + 1.0);
                [p.y + 0.9 * (a * 1.3).cos() * ss(-9.0, 4.0, p.y) + 0.16 * p.x, a * 8.0]
            },
            &none,
            1250,
        );
        let n = head.raw.pos.len();
        let md = par(n, |i| morph_at(&f, head.raw.pos[i]).to_vec());
        let morphs = (0..NM)
            .map(|m| (0..n).filter(|i| md[*i][m].length_squared() > 1e-6).map(|i| (i as u32, md[i][m])).collect())
            .collect();
        let jaw_w = par(n, |i| jaw_weight(&f, head.raw.pos[i]));
        let neck_w = par(n, |i| {
            let p = head.raw.pos[i];
            ss(-15.0, -7.5, p.y + 0.5 * (p.z + 2.0).clamp(0.0, 9.0))
        });
        // Hair: marks run from the hairline to the knot.
        let hair = spec.hair.map(|g| {
            skin(
                g,
                v(-9., -7., -17.5),
                v(9., 14., 12.),
                0.26 * q,
                1.2,
                &|p| sc(p) < -0.35,
                &|p, _| {
                    let k = p - head::KNOT;
                    if k.length() < 4.6 && p.z < -10.0 {
                        let a = k.y.atan2(k.x);
                        return [v(k.x, k.y, 0.0).length() + a * 0.35, a * 3.0];
                    }
                    let an = k.x.atan2(k.y + 0.8 * k.z + 6.0);
                    [an * 9.0, k.length()]
                },
                &none,
                0, // only one of them has it
            )
        });
        let t_st = |p: Vec3, _: Vec3| [p.y * 0.95 + 0.22 * p.x.abs() + 0.1 * p.z, p.x.atan2(p.z + 4.0) * 14.0];
        let torso = skin(
            spec.torso,
            v(-30., -8., -20.),
            v(30., 34., 24.),
            0.40 * q,
            3.5,
            &|p| p.y < -6.0,
            &t_st,
            &|p| (spec.torso_ink)(p),
            750,
        );
        let under = skin(
            spec.under,
            v(-14., -4., -12.),
            v(14., 32., 20.),
            0.32 * q,
            2.0,
            &|p| p.y < -6.0 || (spec.torso)(p) < -0.7,
            &t_st,
            &none,
            200,
        );
        let hand = hand::build(&spec.hand, 0.18 * q);
        meter.add(500);
        let chart = chart(&spec);
        meter.add(800);
        let gr = Graph::new(&head.raw);
        let (lo, hi) = (v(-11., -21., -15.), v(11., 13.5, 13.));
        let plates = Plates::bake(&head.raw, &gr, &sc, lo, hi, FACE_LEVELS, &spec.light_edit, &|| meter.add(25));
        let mut marks: [Ribs; 4] = Default::default();
        {
            let [a, b, c, d] = &mut marks;
            (spec.hair_marks)(d);
            (spec.cloth_marks)(a, b);
            (spec.head_marks)(c);
            c.tie(&head.raw);
        }
        meter.add(150);
        Asset { spec, head, morphs, jaw_w, neck_w, hair, torso, under, hand, chart, plates, marks }
    }

    pub fn report(&self) {
        println!(
            "  verts: head {} hair {} coat {} under {} hand {}",
            self.head.raw.pos.len(),
            self.hair.as_ref().map(|h| h.raw.pos.len()).unwrap_or(0),
            self.torso.raw.pos.len(),
            self.under.raw.pos.len(),
            self.hand.raw.pos.len()
        );
    }
    /// Rigid transform of the skull in the world, for things worn on it.
    pub fn head_mat(&self, p: &Pose) -> Mat4 {
        self.spec.root * self.spec.skull(p)
    }

    /// A hand in the room: fingers along +z, back of the hand +y, thumb to +x.
    pub fn hand_mat(&self, p: &Pose, s: usize) -> Mat4 {
        self.spec.root * hand_frame(&p.arm[s], p.arm[s].wrist, if s == 0 { 1.0 } else { -1.0 })
    }

    /// Where an eye is in the world. 0 = own left.
    pub fn eye(&self, p: &Pose, s: usize) -> Vec3 {
        let e = self.spec.face.eye;
        self.head_mat(p).transform_point3(v(if s == 0 { e.x } else { -e.x }, e.y, e.z + 1.0))
    }
    /// Turn the eyes to a point in the world, as far as eyes go; the head has to do the rest.
    pub fn look(&self, p: &mut Pose, at: Vec3) {
        let m = self.head_mat(p);
        let d = m.inverse().transform_point3(at) - v(0., 0., 4.);
        let (h, k) = (d.x.atan2(d.z).to_degrees(), (d.y / v(d.x, 0., d.z).length()).atan().to_degrees());
        p.gaze = [h.clamp(-MAX_GAZE, MAX_GAZE), k.clamp(-20.0, 20.0)];
    }

    /// Settle hand `s` on the table and, if asked, on the other hand. Returns the pose with its fingers closed.
    pub fn settle(&self, p: &Pose, s: usize, on: Option<usize>, floor: f32, arch: f32) -> Pose {
        let side = |k: usize| if k == 0 { 1.0f32 } else { -1.0 };
        let mut r = *p;
        // the other hand as twenty rounded sticks: near enough to rest on, and quick to ask
        let on: Vec<_> = on
            .map(|o| {
                let m = hand_frame(&p.arm[o], p.arm[o].wrist, side(o));
                crate::rig::hand_sticks(&self.spec.hand, &p.arm[o].pose).iter().map(|k| k.moved(&m)).collect()
            })
            .unwrap_or_default();
        let solid = |q: Vec3| -> f32 { on.iter().map(|k| k.to(q)).fold(q.y - floor, f32::min) };
        r.arm[s].pose = hand::close_on(
            &self.spec.hand,
            &p.arm[s].pose,
            arch,
            &hand_frame(&p.arm[s], p.arm[s].wrist, side(s)),
            &solid,
        );
        r
    }

    /// A pencil held in hand `s`: through the pinch of thumb and forefinger, lying back over the knuckle.
    pub fn pencil_line(&self, p: &Pose, s: usize) -> (Vec3, Vec3) {
        let side = if s == 0 { 1.0 } else { -1.0 };
        let m = hand_frame(&p.arm[s], p.arm[s].wrist, side);
        let b = hand::bones(&self.spec.hand, &p.arm[s].pose);
        let h = &self.spec.hand;
        let (tip, thumb, kn) = hand::grip_points(h, &b);
        let _ = h;
        let c = (tip + thumb) * 0.5;
        let d = (kn - c).normalize();
        (
            self.spec.root.transform_point3(m.transform_point3(c - d * 4.1)),
            self.spec.root.transform_point3(m.transform_point3(c + d * 12.5)),
        )
    }
}

// ---------------------------------------------------------------------------------------------
// Ink chart: strokes drawn on the face in centimetres and stored as distance, so they stay sharp.
// Layer 0: always / frown / raised brow / grimace. Layer 1: white cuts / squint / hairline / beard.
const N: usize = 1024;
struct St {
    ch: usize,
    pts: Vec<(Vec3, f32)>,
}
fn chart(sp: &Spec) -> [Vec<u8>; 2] {
    let f = sp.face;
    let sc = sp.sculpt;
    let front = |x: f32, y: f32| raycast(&sc, v(x, y, 14.0), v(0., 0., -1.), 20.0);
    let mut s: Vec<St> = vec![];
    let mut line = |ch: usize, pts: &[(f32, f32, f32)]| {
        let q: Vec<(Vec3, f32)> = pts.iter().map(|(x, y, w)| (v(*x, *y, 0.), *w)).collect();
        let q = catmull(&q, 6);
        s.push(St { ch, pts: q.into_iter().map(|(p, w)| (front(p.x, p.y), w)).collect() });
    };
    let hw = f.mouth_hw;
    let my = f.mouth_y;
    let ml = |x: f32| mouth_line(&f, x);
    let man = sp.beard > 0.0;
    for sd in [1.0f32, -1.0] {
        let l = sd > 0.0;
        // The two halves of a face are not the same: `q` lengthens and thickens the lines on his right, her left.
        let q = if l == man { 0.8 } else { 1.1 };
        if man {
            line(
                0,
                &[
                    (sd * 0.95, 1.05, 0.10),
                    (sd * 1.7, 1.55, 0.36),
                    (sd * 2.9, 1.95, 0.42),
                    (sd * 4.1, 1.95, 0.33),
                    (sd * 5.25, 1.15, 0.03),
                ],
            );
            for k in 0..9 {
                let t = k as f32 / 8.0;
                let x = 1.1 + 3.9 * t;
                let y = 1.35 + 0.85 * (t * 2.6).sin() - 0.3 * t;
                let sl = 0.18 + 0.75 * t;
                line(
                    0,
                    &[
                        (sd * x, y, 0.09),
                        (sd * (x + 0.28 + 0.25 * t), y + 0.62 * (1.0 - 0.55 * t), 0.055),
                        (sd * (x + 0.5 + 0.3 * t), y + 0.8 * (1.0 - sl * 0.8), 0.0),
                    ],
                );
            }
            line(
                0,
                &[(sd * 1.9, -1.35, 0.0), (sd * 2.7, -1.85, 0.09 * q), (sd * 3.7, -1.85, 0.05), (sd * 4.5, -1.40, 0.0)],
            ); // bag
            line(0, &[(sd * 2.9, -2.45, 0.0), (sd * 3.8, -2.60, 0.06 * q), (sd * 4.7, -2.2, 0.0)]);
            line(0, &[(sd * 2.55, -3.35, 0.0), (sd * 2.65, -4.0, 0.10), (sd * 2.2, -4.6, 0.06)]); // wing of the nose
            line(
                0,
                &[
                    (sd * 2.65, -4.15, 0.02),
                    (sd * 3.25, -5.1, 0.14 * q),
                    (sd * 3.75, -6.4, 0.10 * q),
                    (sd * 3.85, -7.5, 0.0),
                ],
            ); // fold to the mouth
            line(0, &[(sd * 0.4, -4.78, 0.02), (sd * 0.85, -4.68, 0.13), (sd * 1.35, -4.62, 0.03)]);
            line(0, &[(sd * 4.75, -4.0, 0.0), (sd * 4.95, -5.4, 0.10 * q), (sd * 4.55, -7.1, 0.0)]); // cheek, weathered
            line(0, &[(sd * 4.15, -5.2, 0.0), (sd * 4.25, -6.3, 0.07 * q), (sd * 3.95, -7.4, 0.0)]);
            line(0, &[(sd * 4.95, -0.25, 0.0), (sd * 5.55, -0.45, 0.07 * q), (sd * 6.1, -0.9, 0.0)]);
            line(0, &[(sd * 4.95, 0.15, 0.0), (sd * 5.6, 0.2, 0.07 * q), (sd * 6.2, 0.5, 0.0)]);
            line(1, &[(sd * 0.55, 0.7, 0.03), (sd * 0.75, 1.7, 0.13), (sd * 0.6, 3.0, 0.0)]);
            line(3, &[(sd * 2.55, -3.9, 0.03), (sd * 3.45, -5.4, 0.20), (sd * 3.95, -7.3, 0.02)]);
            line(
                1,
                &[
                    (sd * (hw + 0.55), my + 0.4, 0.0),
                    (sd * (hw + 0.85), my - 0.5, 0.11),
                    (sd * (hw + 0.7), my - 1.6, 0.0),
                ],
            );
        } else {
            line(
                0,
                &[
                    (sd * 1.15, 1.15, 0.05),
                    (sd * 2.0, 1.5, 0.15),
                    (sd * 3.1, 1.8, 0.17),
                    (sd * 4.1, 1.6, 0.11),
                    (sd * 4.9, 1.05, 0.0),
                ],
            );
            for k in 0..9 {
                let t = k as f32 / 8.0;
                let x = 1.1 + 3.0 * t;
                let y = 1.15 + 0.6 * (t * 2.4).sin();
                line(
                    0,
                    &[
                        (sd * x, y, 0.07),
                        (sd * (x + 0.3 + 0.25 * t), y + 0.55 * (1.0 - 0.55 * t), 0.045),
                        (sd * (x + 0.6 + 0.3 * t), y + 0.62 * (1.0 - 0.75 * t), 0.0),
                    ],
                );
            }
            line(
                0,
                &[
                    (sd * 1.75, -1.25, 0.0),
                    (sd * 2.5, -1.75, 0.085 * q),
                    (sd * 3.4, -1.75, 0.05),
                    (sd * 4.1, -1.25, 0.0),
                ],
            ); // bags, two folds
            line(0, &[(sd * 2.6, -2.25, 0.0), (sd * 3.3, -2.35, 0.055 * q), (sd * 4.0, -2.0, 0.0)]);
            line(0, &[(sd * 1.95, -3.2, 0.0), (sd * 2.0, -3.7, 0.07), (sd * 1.65, -4.15, 0.03)]);
            line(
                0,
                &[
                    (sd * 2.0, -3.75, 0.0),
                    (sd * 2.55, -4.6, 0.12 * q),
                    (sd * 3.0, -5.8, 0.08 * q),
                    (sd * 3.1, -6.7, 0.0),
                ],
            ); // fold to the mouth
            line(0, &[(sd * 2.55, -6.75, 0.0), (sd * 2.95, -7.5, 0.10 * q), (sd * 2.8, -8.5, 0.0)]); // and past it: the line that ages her
            line(0, &[(sd * 0.35, -4.36, 0.02), (sd * 0.62, -4.28, 0.085), (sd * 0.95, -4.25, 0.02)]);
            line(0, &[(sd * 4.5, -3.5, 0.0), (sd * 4.3, -4.8, 0.085 * q), (sd * 3.7, -6.2, 0.0)]); // hollow of the cheek
            line(0, &[(sd * 4.6, -0.10, 0.0), (sd * 5.1, -0.15, 0.06 * q), (sd * 5.7, 0.05, 0.0)]);
            line(0, &[(sd * 4.6, -0.40, 0.0), (sd * 5.1, -0.62, 0.065 * q), (sd * 5.6, -1.05, 0.0)]);
            line(0, &[(sd * 4.65, 0.2, 0.0), (sd * 5.1, 0.35, 0.05), (sd * 5.5, 0.7, 0.0)]);
            line(
                1,
                &[
                    (sd * (hw + 0.25), my - 0.25, 0.0),
                    (sd * (hw + 0.5), my - 1.1, 0.08),
                    (sd * (hw + 0.35), my - 2.1, 0.0),
                ],
            );
            line(1, &[(sd * 0.45, 0.6, 0.02), (sd * 0.6, 1.5, 0.10), (sd * 0.5, 2.7, 0.0)]);
            line(3, &[(sd * 2.0, -3.8, 0.03), (sd * 2.6, -4.8, 0.16), (sd * 3.1, -6.4, 0.0)]);
        }
        for (k, y) in [0.55f32, 0.05, -0.5].iter().enumerate() {
            let x0 = f.eye.x + 1.75;
            let _ = l;
            line(
                5,
                &[
                    (sd * x0, *y * 0.6 - 0.1, 0.0),
                    (sd * (x0 + 0.6), *y, 0.075),
                    (sd * (x0 + 1.25 - 0.15 * k as f32), *y * 1.7 + 0.1, 0.0),
                ],
            );
        }
        line(
            4,
            &[(sd * 0.25, ml(0.3) - 0.62, 0.0), (sd * 0.8, ml(0.8) - 0.55, 0.075), (sd * 1.5, ml(1.5) - 0.42, 0.0)],
        );
    }
    // mouth: one line, heavier where the lips part and at the corners
    let mw = if man { 0.085 } else { 0.07 };
    line(
        0,
        &[
            (-hw - 0.12, ml(hw) - 0.08, 0.02),
            (-hw + 0.12, ml(hw) + 0.02, 0.12),
            (-hw * 0.55, ml(hw * 0.55) - 0.02, mw * 0.7),
            (-0.45, ml(0.4) + 0.03, mw * 1.25),
            (0.0, ml(0.0) - 0.05, mw),
            (0.45, ml(0.4) + 0.03, mw * 1.25),
            (hw * 0.55, ml(hw * 0.55) - 0.02, mw * 0.7),
            (hw - 0.12, ml(hw) + 0.02, 0.12),
            (hw + 0.12, ml(hw) - 0.08, 0.02),
        ],
    );
    line(0, &[(-1.1, my - 1.35, 0.0), (0.1, my - 1.52, if man { 0.09 } else { 0.06 }), (1.2, my - 1.32, 0.0)]);
    line(1, &[(-0.7, 0.55, 0.0), (0.05, 0.42, 0.085), (0.75, 0.6, 0.0)]);
    for (k, y) in [3.3f32, 4.25, 5.15].iter().enumerate() {
        let w = 3.6 - 0.35 * k as f32;
        let o = 0.25 * k as f32;
        line(
            2,
            &[
                (-w + o, y - 0.3, 0.0),
                (-w * 0.5, y + 0.15, 0.09),
                (0.0, y - 0.12, 0.05),
                (w * 0.5, y + 0.2, 0.09),
                (w, y - 0.25, 0.0),
            ],
        );
    }
    if man {
        line(0, &[(-2.8, 4.15, 0.0), (-1.4, 4.5, 0.09), (0.9, 4.3, 0.0)]);
        line(0, &[(-1.6, 3.35, 0.0), (0.4, 3.45, 0.08), (2.9, 3.35, 0.0)]);
        line(0, &[(-0.55, 0.9, 0.0), (-0.62, 1.8, 0.08), (-0.45, 2.7, 0.0)]);
        line(4, &[(-0.1, 0.2, 0.0), (0.05, -1.4, 0.085), (0.1, -3.1, 0.0)]);
    } else {
        line(0, &[(-2.2, 4.35, 0.0), (-0.2, 4.55, 0.055), (2.6, 4.3, 0.0)]);
        line(0, &[(-2.9, 3.3, 0.0), (-1.6, 3.6, 0.07), (0.6, 3.35, 0.0)]);
        line(0, &[(0.5, 0.9, 0.0), (0.6, 1.7, 0.065), (0.45, 2.5, 0.0)]);
        line(4, &[(-0.0, 0.3, 0.0), (0.0, -1.4, 0.07), (0.0, -3.0, 0.0)]);
    }

    const G: usize = 257;
    let map = par(G * G, |i| {
        let (a, y) = (((i % G) as f32 / (G - 1) as f32 - 0.5) * 4.0, (i / G) as f32 / (G - 1) as f32 * 24.0 - 14.0);
        let d = v(a.sin(), 0., a.cos());
        raycast(&sc, v(0., y, -1.) + d * 16.0, -d, 16.0)
    });
    let boxes: Vec<(Vec3, Vec3)> = s
        .iter()
        .map(|t| {
            let mut lo = Vec3::splat(1e9);
            let mut hi = -lo;
            for p in &t.pts {
                lo = lo.min(p.0 - 0.7);
                hi = hi.max(p.0 + 0.7);
            }
            (lo, hi)
        })
        .collect();
    let px = par(N * N, |i| {
        let (fx, fy) = ((i % N) as f32 / N as f32 * (G - 1) as f32, (i / N) as f32 / N as f32 * (G - 1) as f32);
        let (ix, iy) = ((fx as usize).min(G - 2), (fy as usize).min(G - 2));
        let (u, w) = (fx - ix as f32, fy - iy as f32);
        let p = map[iy * G + ix]
            .lerp(map[iy * G + ix + 1], u)
            .lerp(map[iy * G + G + ix].lerp(map[iy * G + G + ix + 1], u), w);
        let mut o = [-0.4f32; 8];
        for (t, b) in s.iter().zip(&boxes) {
            if p.cmpge(b.0).all() && p.cmple(b.1).all() {
                for w in t.pts.windows(2) {
                    let r = seg_t(p, w[0].0, w[1].0);
                    let rr = mix(w[0].1, w[1].1, r);
                    let d = (p - w[0].0.lerp(w[1].0, r)).length();
                    let e = if rr < 0.012 { -d - 0.02 } else { rr - d };
                    o[t.ch] = o[t.ch].max(e);
                }
            }
        }
        o[6] = if man { (head::prisoner_hairline(p) * -0.2).clamp(-0.4, 0.4) } else { -0.4 };
        let a = v(p.x.abs(), p.y, p.z);
        // beard: jaw, chin, upper lip; fades up to the cheekbone line and round to the sideburn
        o[7] = if man {
            let top = mix(-4.6, -1.8, ss(2.8, 6.6, a.x));
            let b = (ss(top + 0.4, top - 1.6, a.y) * ss(-14.5, -11.0, a.y) * ss(-1.5, 0.8, a.z))
                .min(1.0 - 0.95 * bump(a, v(0., my - 0.1, 8.9), v(hw * 0.9, 0.75, 2.5)))
                .min(1.0 - ss(0.0, 0.5, 0.45 - (a.x - 0.0).abs()) * ss(-6.6, -5.0, a.y) * 0.8);
            (b - 0.35) * 0.4
        } else {
            -0.4
        };
        let mut c = [0u8; 8];
        for k in 0..8 {
            c[k] = ((o[k] / 0.8 + 0.5).clamp(0., 1.) * 255.0) as u8;
        }
        c
    });
    let mut o = [Vec::with_capacity(N * N * 4), Vec::with_capacity(N * N * 4)];
    for c in px {
        o[0].extend_from_slice(&c[0..4]);
        o[1].extend_from_slice(&c[4..8]);
    }
    o
}
