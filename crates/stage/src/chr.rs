//! A character: sculpted parts, the rig that moves them, and the drawn ink that rides on the face.
//! Character space: origin on the chair at table-top height, facing +z, own left on +x.
use crate::hand::{self, HandMesh, HandPose, HandSpec};
use crate::head::{self, Face, mouth_line};
use crate::light::{Graph, Plates};
use crate::press::{CharU, Vtx};
use crate::rib::Ribs;
use crate::sdf::*;
use glam::{Mat4, Quat, Vec3};

#[derive(Default)]
pub struct Geo {
    pub v: Vec<Vtx>,
    pub i: Vec<u32>,
}
impl Geo {
    pub fn add(
        &mut self,
        pos: &[Vec3],
        nrm: &[Vec3],
        idx: &[u32],
        root: &Mat4,
        f: impl Fn(usize) -> ([f32; 3], [f32; 2], [f32; 4], u32),
    ) {
        let b = self.v.len() as u32;
        for k in 0..pos.len() {
            let (rest, st, a, ids) = f(k);
            self.v.push(Vtx {
                pos: root.transform_point3(pos[k]).to_array(),
                nrm: root.transform_vector3(nrm[k]).to_array(),
                rest,
                st,
                a,
                ids,
            });
        }
        self.i.extend(idx.iter().map(|i| i + b));
    }
}
pub fn renormal(pos: &[Vec3], idx: &[u32], like: &[Vec3]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; pos.len()];
    for t in idx.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let k = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
        n[a] += k;
        n[b] += k;
        n[c] += k;
    }
    n.iter()
        .zip(like)
        .map(|(k, l)| {
            let k = k.normalize_or(*l);
            if k.dot(*l) < 0.0 { -k } else { k }
        })
        .collect()
}

/// One arm: where the wrist is, how the hand is turned, where the elbow leans, and the hand pose.
#[derive(Clone, Copy)]
pub struct Arm {
    pub wrist: Vec3,
    pub fingers: Vec3,
    pub back: Vec3,
    pub pole: Vec3,
    pub pose: HandPose,
}

/// Everything the game may change. Angles in degrees, amounts mostly -1..1. Index 0 = own left.
#[derive(Clone, Copy)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub neck: [f32; 2],
    pub brow_in: [f32; 2],
    pub brow_out: [f32; 2],
    pub frown: f32,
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
    pub hand: HandSpec,
    pub root: Mat4,
    pub beard: f32,
    pub iris: f32,
    pub cloth_marks: fn(&mut Ribs, &mut Ribs),
    pub head_marks: fn(&mut Ribs),
    pub hair_marks: fn(&mut Ribs),
    pub light_edit: fn(Vec3, Vec3, Vec3, f32) -> f32,
}
fn hand_frame(a: &Arm, w: Vec3, side: f32) -> Mat4 {
    let fz = a.fingers.normalize();
    let by = (a.back - fz * a.back.dot(fz)).normalize();
    let bx = by.cross(fz);
    Mat4::from_translation(w) * Mat4::from_mat3(glam::Mat3::from_cols(bx, by, fz)) * Mat4::from_scale(v(-side, 1., 1.))
}
/// Tones at which the face turns from black to amber and from amber to paper.
pub const FACE_LEVELS: (f32, f32) = (0.24, 0.60);
struct Skin {
    raw: Raw,
    st: Vec<[f32; 2]>,
    ao: Vec<f32>,
    ink: Vec<[f32; 2]>,
}
pub struct Asset {
    pub spec: Spec,
    head: Skin,
    morphs: Vec<Vec<(u32, Vec3)>>,
    jaw_w: Vec<f32>,
    neck_w: Vec<f32>,
    hair: Option<Skin>,
    torso: Skin,
    under: Skin,
    hand: HandMesh,
    pub chart: [Vec<u8>; 2],
    plates: Plates,
    marks: [Ribs; 4], // light on the face; gouge marks on coat, on what is under it, on the head, on worn hair
}

fn par<T: Send + Default + Clone>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut o = vec![T::default(); n];
    let c = n.div_ceil(4).max(1);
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
fn inside_collar(p: Vec3) -> bool {
    p.y > 19.5 && (p.x / 4.75).powi(2) + ((p.z + 0.7) / 5.2).powi(2) < 1.0
}
/// Past this the iris would be jammed into the corner and the eye would stare.
const MAX_GAZE: f32 = 21.0;
fn bump(p: Vec3, c: Vec3, s: Vec3) -> f32 {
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
impl Asset {
    pub fn build(spec: Spec) -> Asset {
        let sc = spec.sculpt;
        let f = spec.face;
        let q = quality("LINO_MESH", 1.0);

        let skin = |g: fn(Vec3) -> f32,
                    lo: Vec3,
                    hi: Vec3,
                    h: f32,
                    reach: f32,
                    hide: &dyn Fn(Vec3) -> bool,
                    st: &(dyn Fn(Vec3, Vec3) -> [f32; 2] + Sync),
                    ink: &(dyn Fn(Vec3) -> (f32, f32) + Sync)| {
            let mut raw = mesh(lo, hi, h, &g);
            raw.cull(hide);
            let n = raw.pos.len();
            let ao = par(n, |i| ao(&g, raw.pos[i], raw.nrm[i], reach));
            let st = par(n, |i| st(raw.pos[i], raw.nrm[i]));
            let ink = par(n, |i| {
                let k = ink(raw.pos[i]);
                [k.0, k.1]
            });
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
            )
        });
        let t_st = |p: Vec3, _: Vec3| [p.y * 0.95 + 0.22 * p.x.abs() + 0.1 * p.z, p.x.atan2(p.z + 4.0) * 14.0];
        let torso =
            skin(spec.torso, v(-30., -8., -20.), v(30., 34., 24.), 0.40 * q, 3.5, &|p| p.y < -6.0, &t_st, &|p| {
                (spec.torso_ink)(p)
            });
        let under = skin(
            spec.under,
            v(-14., -4., -12.),
            v(14., 32., 20.),
            0.32 * q,
            2.0,
            &|p| p.y < -6.0 || (spec.torso)(p) < -0.7,
            &t_st,
            &none,
        );
        let hand = hand::build(&spec.hand, 0.18 * q);
        let chart = chart(&spec);
        let gr = Graph::new(&head.raw);
        let plates =
            Plates::bake(&head.raw, &gr, &sc, v(-11., -21., -15.), v(11., 13.5, 13.), FACE_LEVELS, &spec.light_edit);
        let mut marks: [Ribs; 4] = Default::default();
        {
            let [a, b, c, d] = &mut marks;
            (spec.hair_marks)(d);
            (spec.cloth_marks)(a, b);
            (spec.head_marks)(c);
            c.tie(&head.raw);
        }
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
        let sp = &self.spec;
        let d = std::f32::consts::PI / 180.0;
        let piv = v(0., -22., -4.);
        let spine = Mat4::from_translation(piv)
            * Mat4::from_rotation_z(-p.lean[1] * d)
            * Mat4::from_rotation_x(p.lean[0] * d)
            * Mat4::from_translation(-piv);
        let rn = Quat::from_rotation_z(-p.neck[1] * d) * Quat::from_rotation_x(p.neck[0] * d);
        let rh =
            Quat::from_rotation_y(p.yaw * d) * Quat::from_rotation_x(p.pitch * d) * Quat::from_rotation_z(-p.roll * d);
        let t = Mat4::from_translation;
        let at = v(0., -5.5, -3.0);
        sp.root
            * spine
            * t(sp.neck_base
                + v(0., 0.25, 0.55) * p.breath * bump(sp.neck_base, v(0., sp.shoulder.y - 8.0, 10.0), v(14., 11., 10.)))
            * Mat4::from_quat(rn)
            * t(v(0., 17.0, 4.8))
            * t(at)
            * Mat4::from_quat(rn.inverse() * rh)
            * t(-at)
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
        let pts: Vec<(Vec3, Vec3)> = on
            .map(|o| {
                let m = hand_frame(&p.arm[o], p.arm[o].wrist, side(o));
                let (a, b) = self.hand.skin(&hand::bones(&self.spec.hand, &p.arm[o].pose));
                a.iter().zip(&b).step_by(7).map(|(q, n)| (m.transform_point3(*q), m.transform_vector3(*n))).collect()
            })
            .unwrap_or_default();
        let solid = |q: Vec3| -> f32 {
            let mut d = q.y - floor;
            if !pts.is_empty() {
                let (mut b, mut sd) = (1e9f32, 1e9f32);
                for (v, n) in &pts {
                    let e = (q - *v).length_squared();
                    if e < b {
                        b = e;
                        sd = (q - *v).dot(*n).signum() * e.sqrt();
                    }
                }
                d = d.min(sd);
            }
            d
        };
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

    /// Bend the character into `p` and append its triangles. `idb` is the first part id.
    pub fn emit(
        &self,
        p: &Pose,
        g: &mut Geo,
        idb: u32,
        m_skin: u32,
        m_hand: u32,
        m_hair: u32,
        m_coat: u32,
        m_under: u32,
        lamp: Vec3,
    ) -> CharU {
        let sp = &self.spec;
        let f = &sp.face;
        let ci = sp.idx << 8;
        let d = std::f32::consts::PI / 180.0;
        // --- spine, shoulders, breath
        let piv = v(0., -22., -4.);
        let spine = Mat4::from_translation(piv)
            * Mat4::from_rotation_z(-p.lean[1] * d)
            * Mat4::from_rotation_x(p.lean[0] * d)
            * Mat4::from_translation(-piv);
        let sh = [p.shoulder[0] + p.breath * 0.35, p.shoulder[1] + p.breath * 0.35];
        let bend = |q: Vec3| -> Vec3 {
            let s = if q.x > 0.0 { 0 } else { 1 };
            let ax = q.x.abs();
            let w = ss(1.5, sp.shoulder.x * 0.85, ax) * ss(sp.shoulder.y - 17.0, sp.shoulder.y - 2.0, q.y);
            let ch = bump(q, v(0., sp.shoulder.y - 8.0, 10.0), v(14., 11., 10.));
            q + v(-0.12 * (q.x / ax.max(0.1)), 1.0, 0.1) * sh[s] * w + v(0., 0.25, 0.55) * p.breath * ch
        };
        for (k, (part, mat)) in [(&self.torso, m_coat), (&self.under, m_under)].into_iter().enumerate() {
            let pos: Vec<Vec3> = part.raw.pos.iter().map(|q| spine.transform_point3(bend(*q))).collect();
            let nrm = if sh[0].abs() + sh[1].abs() > 0.01 {
                renormal(
                    &pos,
                    &part.raw.idx,
                    &part.raw.nrm.iter().map(|n| spine.transform_vector3(*n)).collect::<Vec<_>>(),
                )
            } else {
                part.raw.nrm.iter().map(|n| spine.transform_vector3(*n)).collect()
            };
            g.add(&pos, &nrm, &part.raw.idx, &sp.root, |i| {
                (
                    part.raw.pos[i].to_array(),
                    if k == 1 && sp.beard > 0.0 { [part.st[i][1] * 0.55, part.st[i][0]] } else { part.st[i] },
                    [
                        part.ao[i],
                        if k == 1 && sp.beard == 0.0 && inside_collar(part.raw.pos[i]) { 0.0 } else { 1.0 },
                        part.ink[i][0],
                        part.ink[i][1],
                    ],
                    mat | ci | (idb + 1 + k as u32) << 16,
                )
            });
        }
        for (k, mat) in [(0usize, m_coat), (1, m_under)] {
            let r = &self.marks[k];
            if r.raw.pos.is_empty() {
                continue;
            }
            let pos: Vec<Vec3> = r.raw.pos.iter().map(|q| spine.transform_point3(bend(*q))).collect();
            let nrm: Vec<Vec3> = r.raw.nrm.iter().map(|n| spine.transform_vector3(*n)).collect();
            let _ = mat;
            g.add(&pos, &nrm, &r.raw.idx, &sp.root, |i| {
                (r.raw.pos[i].to_array(), r.st[i], r.a[i], crate::props::RIB | ci | (idb + 1 + k as u32) << 16)
            });
        }
        // --- face: morphs, jaw, then skull on atlas on neck
        let mut hp = self.head.raw.pos.clone();
        let grin = |c: f32| if c > 0.0 { c * 1.55 } else { c };
        let amt = [
            p.brow_in[0],
            p.brow_in[1],
            p.brow_out[0],
            p.brow_out[1],
            p.frown,
            p.frown,
            grin(p.corner[0]),
            grin(p.corner[1]),
            p.wide,
            p.wide,
            p.cheek,
            p.cheek,
            p.upper_lip,
            p.upper_lip,
            p.flare,
            p.flare,
            p.pout,
        ];
        for (m, a) in amt.iter().enumerate() {
            if a.abs() > 1e-3 {
                for (i, dv) in &self.morphs[m] {
                    hp[*i as usize] += *dv * *a;
                }
            }
        }
        if p.press.abs() > 0.01 {
            for q in hp.iter_mut() {
                let ml = mouth_line(f, q.x.abs());
                let dy = q.y - ml;
                let w = p.press * bump(*q, v(0., f.mouth_y, 8.8), v(f.mouth_hw, 0.9, 1.6));
                q.y -= dy * 0.45 * w;
                q.z -= 0.28 * w;
            }
        }
        let jp = f.jaw;
        let jr = Quat::from_rotation_x(p.jaw * 17.0 * d);
        if p.jaw > 0.001 {
            for (q, w) in hp.iter_mut().zip(&self.jaw_w) {
                if *w > 0.0 {
                    let r = jp + jr * (*q - jp) + v(0., -0.25, 0.35) * p.jaw;
                    *q = q.lerp(r, *w);
                }
            }
        }
        let nb = v(0., -17.0, -4.8);
        let rn = Quat::from_rotation_z(-p.neck[1] * d) * Quat::from_rotation_x(p.neck[0] * d);
        let rh =
            Quat::from_rotation_y(p.yaw * d) * Quat::from_rotation_x(p.pitch * d) * Quat::from_rotation_z(-p.roll * d);
        let ra = rn.inverse() * rh;
        let at = v(0., -5.5, -3.0);
        let base = bend(sp.neck_base) + v(0., 0.3 * (sh[0] + sh[1]) * 0.0, 0.);
        let place = |q: Vec3, w: f32| -> Vec3 {
            let r = Quat::IDENTITY.slerp(ra, w);
            let q = at + r * (q - at);
            spine.transform_point3(base + rn * (q - nb))
        };
        let moved: Vec<Vec3> = hp.iter().zip(&self.head.raw.pos).map(|(a, b)| *a - *b).collect();
        let hp: Vec<Vec3> = hp.iter().zip(&self.neck_w).map(|(q, w)| place(*q, *w)).collect();
        let hq = Quat::from_mat4(&spine) * rh;
        let like: Vec<Vec3> = self.head.raw.nrm.iter().map(|n| hq * *n).collect();
        let hn = renormal(&hp, &self.head.raw.idx, &like);
        // the lamp as the head sees it picks the light plates
        let world_h = Quat::from_mat4(&sp.root) * hq;
        let eye_w = sp.root.transform_point3(place(v(0., -2., 4.), 1.0));
        let ld = world_h.inverse() * (lamp - eye_w).normalize();
        let pm = self.plates.mix(ld);
        g.add(&hp, &hn, &self.head.raw.idx, &sp.root, |i| {
            (
                self.head.raw.pos[i].to_array(),
                self.head.st[i],
                [self.plates.at(&pm, i), 1.0, self.head.raw.nrm[i].y, 0.],
                m_skin | ci | idb << 16,
            )
        });
        {
            let r = &self.marks[2];
            let pos: Vec<Vec3> = r
                .raw
                .pos
                .iter()
                .zip(&r.bind)
                .map(|(q, b)| place(*q + moved[*b as usize], self.neck_w[*b as usize]))
                .collect();
            let nrm: Vec<Vec3> = r.raw.nrm.iter().map(|n| hq * *n).collect();
            g.add(&pos, &nrm, &r.raw.idx, &sp.root, |i| {
                (
                    r.raw.pos[i].to_array(),
                    r.st[i],
                    [self.plates.at(&pm, r.bind[i] as usize), r.a[i][1], r.a[i][2], r.a[i][3]],
                    crate::props::RIB | ci | idb << 16,
                )
            });
        }
        if let Some(h) = &self.hair {
            let pos: Vec<Vec3> = h.raw.pos.iter().map(|q| place(*q, 1.0)).collect();
            let nrm: Vec<Vec3> = h.raw.nrm.iter().map(|n| hq * *n).collect();
            g.add(&pos, &nrm, &h.raw.idx, &sp.root, |i| {
                (
                    h.raw.pos[i].to_array(),
                    h.st[i],
                    [
                        h.ao[i],
                        {
                            let q = h.raw.pos[i];
                            1.0 - ss(5.7, 6.2, q.x.abs()) * ss(8.0, 6.5, q.y)
                        },
                        0.,
                        0.,
                    ],
                    m_hair | ci | (idb + 3) << 16,
                )
            });
        }
        {
            let r = &self.marks[3];
            let pos: Vec<Vec3> = r.raw.pos.iter().map(|q| place(*q, 1.0)).collect();
            let nrm: Vec<Vec3> = r.raw.nrm.iter().map(|n| hq * *n).collect();
            g.add(&pos, &nrm, &r.raw.idx, &sp.root, |i| {
                (r.raw.pos[i].to_array(), r.st[i], r.a[i], crate::props::RIB | ci | (idb + 3) << 16)
            });
        }
        // --- arms
        for s in 0..2 {
            let side = if s == 0 { 1.0 } else { -1.0 };
            let a = &p.arm[s];
            let sj = spine.transform_point3(bend(v(sp.shoulder.x * side, sp.shoulder.y, sp.shoulder.z)));
            let mut w = a.wrist;
            let mut dv = w - sj;
            let max = (sp.upper + sp.fore) * 0.995;
            if dv.length() > max {
                dv = dv.normalize() * max;
                w = sj + dv;
            }
            let l = dv.length();
            let ca = (sp.upper * sp.upper + l * l - sp.fore * sp.fore) / (2.0 * l);
            let hgt = (sp.upper * sp.upper - ca * ca).max(0.0).sqrt();
            let dn = dv / l;
            let pole0 = (a.pole - dn * a.pole.dot(dn)).normalize_or(Vec3::NEG_Y);
            let fz = a.fingers.normalize();
            // A wrist bends about 35 degrees before it hurts: swing the elbow round until it does not have to.
            let el = |t: f32| sj + dn * ca + Quat::from_axis_angle(dn, t) * pole0 * hgt;
            let cost = |t: f32| {
                let e = el(t);
                ((w - e).normalize().dot(fz).clamp(-1., 1.).acos() - 0.6).max(0.0) * 2.0
                    + t.abs() * 0.3
                    + (2.0 - e.y).max(0.0) * 0.08
            };
            let e = el((-20..=20).map(|k| k as f32 * 0.08).min_by(|x, y| cost(*x).total_cmp(&cost(*y))).unwrap());
            self.sleeve(
                g,
                sj,
                e,
                w,
                side,
                ci | m_coat | (idb + 4 + s as u32) << 16,
                m_under | ci | (idb + 4 + s as u32) << 16,
            );
            // hand
            let hm = hand_frame(a, w, side);
            let bones = hand::bones(&sp.hand, &a.pose);
            // carry the forearm end of the hand mesh back along the forearm
            let (mut ps, mut ns) = self.hand.skin(&bones);
            let fd = hm.inverse().transform_vector3((e - w).normalize()).normalize();
            let wr = Quat::from_rotation_arc(v(0., 0., -1.), fd);
            for (k, q) in ps.iter_mut().enumerate() {
                let rz = self.hand.raw.pos[k].z;
                let t = ss(0.9, -2.2, rz);
                if t > 0.0 {
                    let r = Quat::IDENTITY.slerp(wr, t);
                    *q = r * *q;
                    ns[k] = r * ns[k];
                }
            }
            let pos: Vec<Vec3> = ps.iter().map(|q| hm.transform_point3(*q)).collect();
            let nrm: Vec<Vec3> = ns.iter().map(|q| hm.transform_vector3(*q)).collect();
            let hb = idb + 6 + s as u32 * 6;
            g.add(&pos, &nrm, &self.hand.raw.idx, &sp.root, |i| {
                let r = self.hand.raw.pos[i];
                (
                    r.to_array(),
                    [r.x + r.y * 1.1, r.z],
                    [self.hand.ao[i], 1.0, self.hand.ink[i][0], self.hand.ink[i][1]],
                    m_hand | ci | (hb + self.hand.part[i] as u32) << 16,
                )
            });
            let (ps, ns) = self.hand.skin_marks(&bones);
            let pos: Vec<Vec3> = ps.iter().map(|q| hm.transform_point3(*q)).collect();
            let nrm: Vec<Vec3> = ns.iter().map(|q| hm.transform_vector3(*q)).collect();
            let r = &self.hand.marks;
            g.add(&pos, &nrm, &r.raw.idx, &sp.root, |i| {
                (
                    r.raw.pos[i].to_array(),
                    r.st[i],
                    r.a[i],
                    crate::props::RIB | ci | (hb + self.hand.part[r.bind[i] as usize] as u32) << 16,
                )
            });
        }
        // --- drawn part of the face
        CharU {
            eye: [f.eye.x, f.eye.y, f.eye.z, f.er],
            lids_l: [p.lid[0], p.lower[0], 0.6 * p.brow_out[0].min(0.6) - 0.5 * p.brow_in[0].max(0.0), 0.0],
            lids_r: [p.lid[1], p.lower[1], 0.6 * p.brow_out[1].min(0.6) - 0.5 * p.brow_in[1].max(0.0), 0.0],
            gaze: [p.gaze[0] * d, p.gaze[1] * d, if ld.x > 0.0 { 1.0 } else { -1.0 }, sp.iris],
            ink: [
                p.frown.clamp(0., 1.),
                (0.5 * (p.brow_in[0] + p.brow_in[1])).max(0.35 * (p.brow_out[0] + p.brow_out[1])).clamp(0., 1.),
                (p.cheek * 0.8
                    + 0.5 * (p.corner[0] + p.corner[1]).max(-1.6 * (p.corner[0] + p.corner[1]).min(0.0))
                    + p.upper_lip * 0.6)
                    .clamp(0., 1.),
                p.cheek.clamp(0., 1.),
            ],
            ink2: [0.0; 4],
            mouth: [f.mouth_y, f.mouth_c, f.mouth_hw, p.jaw],
            style: [sp.beard, 0., 0., 0.],
        }
    }

    /// Sleeve: a tube along shoulder-elbow-wrist whose folds are a function of the bend, so cloth
    /// bunches inside the elbow and drags from the shoulder whatever the arm does.
    fn sleeve(&self, g: &mut Geo, s: Vec3, e: Vec3, w: Vec3, side: f32, ids: u32, _ids2: u32) {
        let sp = &self.spec;
        let (nu, nv) = (120usize, 72usize);
        let w = w + (e - w).normalize() * sp.cuff_short;
        let (l1, l2) = ((e - s).length(), (w - e).length());
        let len = l1 + l2;
        let ue = l1 / len;
        let nrm = (e - s).cross(w - e).normalize_or(Vec3::X * side);
        let bend = 1.0 - ((e - s).normalize().dot((w - e).normalize())).clamp(-1., 1.);
        let cen = |u: f32| -> Vec3 {
            let r = 0.17;
            let a = s.lerp(e, (u / ue).min(1.0));
            if u < ue - r {
                a
            } else if u > ue + r {
                e.lerp(w, (u - ue) / (1.0 - ue))
            } else {
                let p0 = s.lerp(e, (ue - r) / ue);
                let p2 = e.lerp(w, r / (1.0 - ue));
                let t = (u - ue + r) / (2.0 * r);
                p0.lerp(e, t).lerp(e.lerp(p2, t), t)
            }
        };
        let mut pos = vec![];
        let mut st = vec![];
        let mut rest = vec![];
        let mut ink = vec![];
        for i in 0..=nu {
            let u = i as f32 / nu as f32;
            let c = cen(u);
            let t = (cen((u + 0.01).min(1.0)) - cen((u - 0.01).max(0.0))).normalize();
            let b = t.cross(nrm).normalize();
            let r = if u < ue {
                mix(sp.sleeve[0], sp.sleeve[1], ss(0.0, 1.0, u / ue))
            } else {
                mix(sp.sleeve[1], sp.sleeve[3], ((u - ue) / (1.0 - ue)).powf(0.8))
            } + 0.35 * (-((u - ue) / 0.06).powi(2)).exp();
            for j in 0..nv {
                let an = j as f32 / nv as f32 * std::f32::consts::TAU;
                let dir = b * an.cos() + nrm * an.sin();
                let inner = (0.5 - 0.5 * an.cos()).powf(1.5); // 1 on the inside of the elbow
                let x = u * len;
                let rid = |q: f32| 1.0 - 2.0 * (q - q.floor() - 0.5).abs(); // tent
                let e1 = (-((u - ue) * len / 6.5).powi(2)).exp() * bend.min(1.2) * inner;
                let f1 = (rid(x / 2.6 + 0.35 * (an * 1.0).sin()) - 0.5) * 1.5 * e1;
                let outer = 0.5 + 0.5 * an.cos();
                let dr = noise1(x * 0.23 + side * 3.0 + an.sin() * 0.8);
                let e2 = ss(0.35, 0.8, dr) * ss(0.02, 0.2, u) * ss(1.0, 0.88, u);
                let f2 = (rid(x / 5.2 + 0.42 * (an + 0.6 * side).cos() + 0.2 * noise1(x * 0.11)).powf(1.6) - 0.35)
                    * 0.95
                    * e2
                    * (0.45 + 0.55 * outer);
                let f3 = (rid(x / 3.4 - 0.5 * (an * 1.0 + 1.0).sin()).powf(1.5) - 0.35)
                    * 0.7
                    * ss(ue + 0.12, 1.0, u)
                    * ss(1.0, 0.93, u);
                let hem = if u > 0.985 { 0.22 } else { 0.0 };
                pos.push(c + dir * (r + sp.fold * (f1 + f2 + f3) + hem));
                st.push([x, an * r]);
                rest.push([x, an, 0.0]);
                ink.push([(1.0 - u) * len, 1.0]);
            }
        }
        // turn the hem inwards so the cuff is a dark opening
        for k in 1..=3 {
            let c = cen(1.0) - (cen(1.0) - cen(0.97)).normalize() * (k as f32 * 0.8);
            let last = nu * nv;
            for j in 0..nv {
                let q = pos[last + j];
                let dir = (q - cen(1.0)).normalize();
                pos.push(c + dir * ((q - cen(1.0)).length() - 0.35 - 0.1 * k as f32));
                st.push([len + k as f32, 0.0]);
                rest.push([0.; 3]);
                ink.push([9.0, 0.0]);
            }
        }
        if sp.cuff_short < 2.0 {
            // shirt cuff
            let ax = (cen(1.0) - cen(0.97)).normalize();
            let b = ax.cross(nrm).normalize();
            let mut m = Mat4::from_mat3(glam::Mat3::from_cols(nrm, ax, b));
            m.w_axis = cen(1.0).extend(1.0);
            let k = g.v.len();
            g.lathe(
                &(sp.root * m),
                &[(sp.sleeve[3] - 0.45, -1.0), (sp.sleeve[3] - 0.35, 1.5), (sp.sleeve[3] - 0.75, 1.5)],
                40,
                0,
                0,
            );
            for q in &mut g.v[k..] {
                q.ids = _ids2 % (1 << 16) + ((40 + (side < 0.0) as u32) << 16);
            }
        }
        let rows = nu + 4;
        let mut idx = vec![];
        for i in 0..rows - 1 {
            for j in 0..nv {
                let (a, b) = ((i * nv + j) as u32, (i * nv + (j + 1) % nv) as u32);
                let (c, d) = (a + nv as u32, b + nv as u32);
                idx.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        let like: Vec<Vec3> = (0..pos.len())
            .map(|k| {
                let i = (k / nv).min(nu);
                (pos[k.min(nu * nv + nv - 1)] - cen(i as f32 / nu as f32)).normalize_or(Vec3::Y)
            })
            .collect();
        let n = renormal(&pos, &idx, &like);
        let inside = (nu + 1) * nv;
        // st wraps at an = TAU: duplicate-free because t only offsets the taper, the seam sits on the inside
        g.add(&pos, &n, &idx, &sp.root, |k| {
            (
                rest[k],
                st[k],
                [if k >= inside { 0.0 } else { 1.0 }, if k >= inside { 0.0 } else { 1.0 }, ink[k][0], ink[k][1]],
                ids,
            )
        });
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
