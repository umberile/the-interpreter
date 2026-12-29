//! Bending a sculpted person into a pose, fast enough to do it for every print. Everything that does not depend on
//! the pose is worked out once (`Body::new`): how much each point follows a shoulder, the breath, the jaw, a finger.
//! `Body::pose` then only multiplies, and only for the parts whose numbers changed.
use crate::chr::*;
use crate::geo::*;
use crate::hand;
use crate::head::mouth_line;
use crate::press::CharU;
use crate::props;
use crate::sdf::*;
use glam::{Affine3A, Mat3A, Mat4, Quat, Vec3, Vec3A};
use std::ops::Range;

const DEG: f32 = std::f32::consts::PI / 180.0;
/// Rings along a sleeve and points round it.
const NU: usize = 120;
const NV: usize = 72;

/// Points that ride on the trunk: clothes and the marks cut into them.
#[derive(Default)]
struct Trunk {
    p: Vec<Vec3A>,
    n: Vec<Vec3A>,
    side: Vec<f32>,
    w: Vec<f32>,
    gw: Vec<Vec3A>,
    c: Vec<f32>,
    gc: Vec<Vec3A>,
    t: Vec<f32>,
}
struct Head {
    n: usize,
    morphs: Vec<Vec<(u32, Vec3A)>>,
    press: Vec<(u32, f32, f32)>,
    jaw: Vec<(u32, f32)>,
}
struct Sleeve {
    d0: Vec<f32>,
    d1: Vec<f32>,
    ring: Vec<(f32, f32)>,
    ue: f32,
    cuff: Vec<(Vec3A, Vec3A)>,
}
/// The stretches of one person that move together.
const TRUNK: usize = 0;
const HEAD: usize = 1;
const ARM: usize = 2;
pub const GROUPS: usize = 4;

pub struct Body {
    pub who: usize,
    pub mesh: Mesh,
    /// Points of each group, then the group each part belongs to with its own points.
    pub groups: [Range<usize>; GROUPS],
    part_v: Vec<Range<usize>>,
    /// Which part are the glasses.
    pub glasses: Option<usize>,
    trunk: Trunk,
    head: Head,
    worn: Vec<(Vec3A, Vec3A, f32)>,
    sleeve: [Sleeve; 2],
}

/// What the press has to know about a person besides the triangles.
#[derive(Clone, Default)]
pub struct Drawn {
    pub ch: CharU,
    /// Part number and the point its cut edges travel with.
    pub anchors: Vec<(u32, Vec3)>,
}

/// The joints that everything hangs from.
struct Rig {
    spine: Mat4,
    root: Mat4,
    sh: [f32; 2],
    breath: f32,
}
impl Rig {
    fn new(a: &Asset, p: &Pose) -> Rig {
        Rig {
            spine: a.spec.spine(p),
            root: a.spec.root,
            sh: [p.shoulder[0] + p.breath * 0.35, p.shoulder[1] + p.breath * 0.35],
            breath: p.breath,
        }
    }
    fn bend(&self, sp: &Spec, q: Vec3) -> Vec3 {
        let (s, w, c) = follow(sp, q);
        q + v(-0.12 * s, 1.0, 0.1) * self.sh[(q.x <= 0.0) as usize] * w + v(0., 0.25, 0.55) * self.breath * c
    }
}
/// How far a point of the trunk follows the shoulder and the chest.
fn follow(sp: &Spec, q: Vec3) -> (f32, f32, f32) {
    let ax = q.x.abs();
    let w = ss(1.5, sp.shoulder.x * 0.85, ax) * ss(sp.shoulder.y - 17.0, sp.shoulder.y - 2.0, q.y);
    (q.x / ax.max(0.1), w, bump(q, v(0., sp.shoulder.y - 8.0, 10.0), v(14., 11., 10.)))
}
impl Trunk {
    fn add(&mut self, sp: &Spec, p: &[Vec3], n: &[Vec3], t: impl Fn(usize) -> f32) {
        for i in 0..p.len() {
            let q = p[i];
            let (s, w, c) = follow(sp, q);
            let g = |k: usize| {
                let mut o = Vec3::ZERO;
                for a in 0..3 {
                    let mut e = Vec3::ZERO;
                    e[a] = 0.25;
                    let (hi, lo) = (follow(sp, q + e), follow(sp, q - e));
                    o[a] = if k == 0 { hi.1 - lo.1 } else { hi.2 - lo.2 } * 2.0;
                }
                Vec3A::from(o)
            };
            self.p.push(q.into());
            self.n.push(n[i].into());
            self.side.push(s);
            self.w.push(w);
            self.gw.push(g(0));
            self.c.push(c);
            self.gc.push(g(1));
            self.t.push(t(i));
        }
    }
    fn pose(&self, r: &Rig, out: &mut [Live]) {
        let m = Affine3A::from_mat4(r.root * r.spine);
        let b = Vec3A::new(0., 0.25, 0.55) * r.breath;
        for (i, o) in out.iter_mut().enumerate() {
            let p = self.p[i];
            let s = Vec3A::new(-0.12 * self.side[i], 1.0, 0.1) * r.sh[(p.x <= 0.0) as usize];
            let n = self.n[i];
            // the cloth tilts with the slope of the shrug: the transposed inverse of the bend, one direction at a time
            let k = n
                - self.gw[i] * (s.dot(n) / (1.0 + s.dot(self.gw[i])).max(0.3))
                - self.gc[i] * (b.dot(n) / (1.0 + b.dot(self.gc[i])).max(0.3));
            let q = m.transform_point3a(p + s * self.w[i] + b * self.c[i]);
            *o = Live::new(q.into(), m.transform_vector3a(k).normalize_or(Vec3A::Y).into(), self.t[i]);
        }
    }
}

struct Build<'a> {
    m: Mesh,
    parts: Vec<Range<usize>>,
    ci: u32,
    a: &'a Asset,
}
impl Build<'_> {
    fn part(
        &mut self,
        kind: Kind,
        rest: &[Vec3],
        idx: &[u32],
        shadow: Option<f32>,
        f: impl Fn(usize) -> ([f32; 2], [f32; 3], u32),
    ) {
        let v0 = self.m.still.len();
        for (i, r) in rest.iter().enumerate() {
            let (st, a, ids) = f(i);
            self.m.still.push(Still::new(*r, st, a, ids | self.ci));
        }
        let mut put = |l: &[u32]| {
            let i0 = self.m.idx.len() as u32;
            self.m.idx.extend(l.iter().map(|i| i + v0 as u32));
            i0..self.m.idx.len() as u32
        };
        let i = put(idx);
        let s = shadow.map(|h| put(&coarse(rest, idx, h))).unwrap_or(0..0);
        self.m.parts.push(Part { kind, i, s, at: Vec3::ZERO, r: 1e9 });
        self.parts.push(v0..self.m.still.len());
    }
}

fn mats(who: usize) -> (u32, u32, u32, u32, u32, u32) {
    use props::*;
    // first part number, then skin, hands, hair, coat, what is under the coat
    if who == 0 { (1, SKIN_P, HAND_P, HAIR, COAT_P, KNIT) } else { (20, SKIN_I, HAND_I, HAIR, COAT_I, BLOUSE) }
}
pub fn parts_of(who: usize) -> Range<u32> {
    let b = mats(who).0;
    b..b + 19
}

impl Body {
    pub fn new(a: &Asset) -> Body {
        let sp = &a.spec;
        let who = sp.idx as usize;
        let (idb, m_skin, m_hand, m_hair, m_coat, m_under) = mats(who);
        let mut b = Build { m: Mesh::default(), parts: vec![], ci: sp.idx << 8, a };
        let rib = props::RIB;
        let mut trunk = Trunk::default();
        // --- trunk
        for (k, (part, mat, kind)) in
            [(&a.torso, m_coat, Kind::Cloth), (&a.under, m_under, Kind::Thing)].into_iter().enumerate()
        {
            b.part(kind, &part.raw.pos, &part.raw.idx, Some(1.1), |i| {
                let st = if k == 1 && sp.beard > 0.0 { [part.st[i][1] * 0.55, part.st[i][0]] } else { part.st[i] };
                let y = if k == 1 && sp.beard == 0.0 && inside_collar(part.raw.pos[i]) { 0.0 } else { 1.0 };
                (st, [y, part.ink[i][0], part.ink[i][1]], mat | (idb + 1 + k as u32) << 16)
            });
            trunk.add(sp, &part.raw.pos, &part.raw.nrm, |i| part.ao[i]);
        }
        for k in 0..2 {
            let r = &a.marks[k];
            b.part(Kind::Mark, &r.raw.pos, &r.raw.idx, None, |i| {
                (r.st[i], [r.a[i][1], r.a[i][2], r.a[i][3]], rib | (idb + 1 + k as u32) << 16)
            });
            trunk.add(sp, &r.raw.pos, &r.raw.nrm, |_| 1.0);
        }
        let g0 = b.m.still.len();
        // --- head
        let hd = &a.head;
        b.part(Kind::Face, &hd.raw.pos, &hd.raw.idx, Some(0.7), |i| (hd.st[i], [1.0, 0.0, 0.0], m_skin | idb << 16));
        {
            let r = &a.marks[2];
            // sixteen on top of the kind of mark: its light comes from the face it is cut into
            b.part(Kind::Mark, &r.raw.pos, &r.raw.idx, None, |i| {
                (r.st[i], [r.a[i][1], r.a[i][2] + 16.0, r.a[i][3]], rib | idb << 16)
            });
        }
        let mut worn = vec![];
        if let Some(h) = &a.hair {
            b.part(Kind::Hair, &h.raw.pos, &h.raw.idx, Some(0.8), |i| {
                let q = h.raw.pos[i];
                let y = 1.0 - ss(5.7, 6.2, q.x.abs()) * ss(8.0, 6.5, q.y);
                (h.st[i], [y, 0.0, 0.0], m_hair | (idb + 3) << 16)
            });
            worn.extend((0..h.raw.pos.len()).map(|i| (h.raw.pos[i].into(), h.raw.nrm[i].into(), h.ao[i])));
        }
        let r = &a.marks[3];
        if !r.raw.pos.is_empty() {
            b.part(Kind::Mark, &r.raw.pos, &r.raw.idx, None, |i| {
                (r.st[i], [r.a[i][1], r.a[i][2], r.a[i][3]], rib | (idb + 3) << 16)
            });
            worn.extend((0..r.raw.pos.len()).map(|i| (r.raw.pos[i].into(), r.raw.nrm[i].into(), 1.0)));
        }
        let mut glasses = None;
        if who == 1 {
            glasses = Some(b.parts.len());
            let mut g = Geo::default();
            props::spectacles(&mut g, &Mat4::IDENTITY, 38);
            let p: Vec<Vec3> = g.v.iter().map(|q| q.pos.into()).collect();
            b.part(Kind::Thing, &p, &g.i, Some(0.01), |i| {
                (g.v[i].st, [g.v[i].a[1], g.v[i].a[2], g.v[i].a[3]], g.v[i].ids)
            });
            worn.extend(g.v.iter().map(|q| (Vec3A::from(q.pos), Vec3A::from(q.nrm).normalize(), q.a[0])));
        }
        let g1 = b.m.still.len();
        // --- arms
        let mut sleeve = vec![];
        let mut g2 = g1;
        for s in 0..2 {
            if s == 1 {
                g2 = b.m.still.len();
            }
            sleeve.push(b.arm(s, idb, m_coat, m_under, m_hand));
        }
        let g3 = b.m.still.len();
        let s1 = sleeve.pop().unwrap();
        let f = &sp.face;
        let head = Head {
            n: hd.raw.pos.len(),
            morphs: a.morphs.iter().map(|m| m.iter().map(|(i, d)| (*i, Vec3A::from(*d))).collect()).collect(),
            press: hd
                .raw
                .pos
                .iter()
                .enumerate()
                .filter_map(|(i, q)| {
                    let w = bump(*q, v(0., f.mouth_y, 8.8), v(f.mouth_hw, 0.9, 1.6));
                    (w > 1e-3).then_some((i as u32, mouth_line(f, q.x.abs()), w))
                })
                .collect(),
            jaw: a.jaw_w.iter().enumerate().filter(|(_, w)| **w > 1e-3).map(|(i, w)| (i as u32, *w)).collect(),
        };
        let mut mesh = b.m;
        mesh.live = vec![Live::default(); mesh.still.len()];
        Body {
            who,
            mesh,
            groups: [0..g0, g0..g1, g1..g2, g2..g3],
            part_v: b.parts,
            glasses,
            trunk,
            head,
            worn,
            sleeve: [sleeve.pop().unwrap(), s1],
        }
    }

    /// The numbers each group depends on. If they are the same as last time the group is left as it is.
    pub fn keys(&self, p: &Pose) -> [Vec<u32>; GROUPS] {
        let mut t = vec![p.lean[0], p.lean[1], p.twist, p.shoulder[0], p.shoulder[1], p.breath];
        let arm = |s: usize| {
            let a = &p.arm[s];
            let mut k = t.clone();
            for q in [a.wrist, a.fingers, a.back, a.pole] {
                k.extend_from_slice(&q.to_array());
            }
            k.extend(a.pose.f.iter().flatten());
            k.extend_from_slice(&a.pose.t);
            k
        };
        let (l, r) = (arm(0), arm(1));
        let mut h = t.clone();
        h.extend_from_slice(&[p.yaw, p.pitch, p.roll, p.neck[0], p.neck[1], p.frown, p.wide, p.jaw, p.press]);
        h.extend_from_slice(&[p.upper_lip, p.pout, p.cheek, p.flare]);
        for q in [p.brow_in, p.brow_out, p.corner] {
            h.extend_from_slice(&q);
        }
        // the trunk itself only cares about the first six
        t.truncate(6);
        [t, h, l, r].map(|k| k.iter().map(|x| x.to_bits()).collect())
    }

    /// Bend one group into `p`. `out` is that group's own stretch of points.
    pub fn pose(&self, a: &Asset, p: &Pose, lamp: Vec3, group: usize, out: &mut [Live]) {
        let rig = Rig::new(a, p);
        match group {
            TRUNK => self.trunk.pose(&rig, out),
            HEAD => self.pose_head(a, p, lamp, &rig, out),
            g => self.pose_arm(a, p, &rig, g - ARM, out),
        }
    }
    /// Refresh the balls round the parts, from which the press knows which shadow they fall into.
    pub fn balls(&self, group: usize, live: &[Live], out: &mut Vec<(usize, Vec3, f32)>) {
        let g = &self.groups[group];
        for (k, r) in self.part_v.iter().enumerate() {
            if r.start >= g.start && r.end <= g.end && !self.mesh.parts[k].s.is_empty() {
                let (at, rad) = ball(&live[r.start - g.start..r.end - g.start]);
                out.push((k, at, rad));
            }
        }
    }

    fn lamp_dir(a: &Asset, p: &Pose, rig: &Rig, lamp: Vec3) -> Vec3 {
        let (base, rn, ra) = neck(a, p, rig);
        let q = SKULL + ra * (v(0., -2., 4.) - SKULL);
        let eye = rig.root.transform_point3(rig.spine.transform_point3(base + rn * (q - NECK)));
        let world = Quat::from_mat4(&rig.root) * Quat::from_mat4(&rig.spine) * rn * ra;
        world.inverse() * (lamp - eye).normalize()
    }

    fn pose_head(&self, a: &Asset, p: &Pose, lamp: Vec3, rig: &Rig, out: &mut [Live]) {
        let rest = &a.head.raw;
        let n = self.head.n;
        let mut hp: Vec<Vec3A> = rest.pos.iter().map(|q| Vec3A::from(*q)).collect();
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
                for (i, d) in &self.head.morphs[m] {
                    hp[*i as usize] += *d * *a;
                }
            }
        }
        if p.press.abs() > 0.01 {
            for (i, ml, w) in &self.head.press {
                let q = &mut hp[*i as usize];
                let w = p.press * w;
                q.y -= (q.y - ml) * 0.45 * w;
                q.z -= 0.28 * w;
            }
        }
        if p.jaw > 0.001 {
            let jp = Vec3A::from(a.spec.face.jaw);
            let jr = Mat3A::from_quat(Quat::from_rotation_x(p.jaw * 17.0 * DEG));
            let o = Vec3A::new(0., -0.25, 0.35) * p.jaw;
            for (i, w) in &self.head.jaw {
                let q = &mut hp[*i as usize];
                *q = q.lerp(jp + jr * (*q - jp) + o, *w);
            }
        }
        // the skull turns on top of the neck; between the two the turn is spread over the neck
        let (base, rn, ra) = neck(a, p, rig);
        const L: usize = 32;
        let m: Vec<Affine3A> = (0..=L)
            .map(|k| {
                let r = Quat::IDENTITY.slerp(ra, k as f32 / L as f32);
                Affine3A::from_mat4(
                    rig.root
                        * rig.spine
                        * Mat4::from_translation(base)
                        * Mat4::from_quat(rn)
                        * Mat4::from_translation(SKULL - NECK)
                        * Mat4::from_quat(r)
                        * Mat4::from_translation(-SKULL),
                )
            })
            .collect();
        let place = |q: Vec3A, n: Vec3A, w: f32| -> (Vec3A, Vec3A) {
            let x = w * L as f32;
            let k = (x as usize).min(L - 1);
            let f = x - k as f32;
            if f > 0.9999 {
                return (m[k + 1].transform_point3a(q), m[k + 1].transform_vector3a(n));
            }
            (
                m[k].transform_point3a(q).lerp(m[k + 1].transform_point3a(q), f),
                m[k].transform_vector3a(n).lerp(m[k + 1].transform_vector3a(n), f),
            )
        };
        let pm = a.plates.mix(Self::lamp_dir(a, p, rig, lamp));
        for i in 0..n {
            let (q, k) = place(hp[i], rest.nrm[i].into(), a.neck_w[i]);
            out[i] = Live::new(q.into(), k.into(), a.plates.at(&pm, i));
        }
        let r = &a.marks[2];
        for (i, b) in r.bind.iter().enumerate() {
            let b = *b as usize;
            let moved = hp[b] - Vec3A::from(rest.pos[b]);
            let (q, k) = place(Vec3A::from(r.raw.pos[i]) + moved, r.raw.nrm[i].into(), a.neck_w[b]);
            out[n + i] = Live::new(q.into(), k.into(), a.plates.at(&pm, b));
        }
        for (o, (q, k, t)) in out[n + r.bind.len()..].iter_mut().zip(&self.worn) {
            *o = Live::new(m[L].transform_point3a(*q).into(), m[L].transform_vector3a(*k).into(), *t);
        }
    }

    fn pose_arm(&self, a: &Asset, p: &Pose, rig: &Rig, s: usize, out: &mut [Live]) {
        let side = if s == 0 { 1.0 } else { -1.0 };
        let sp = &a.spec;
        let (sj, e, w) = joints(a, p, rig, s);
        let (sl, rest) = out.split_at_mut((NU + 4) * NV);
        let (cuff, rest) = rest.split_at_mut(self.sleeve[s].cuff.len());
        self.sleeve[s].pose(sp, &rig.root, sj, e, w, side, sl, cuff);
        // --- the hand, and the forearm end of its mesh carried back along the forearm
        let hm = hand_frame(&p.arm[s], w, side);
        let bones = hand::bones(&sp.hand, &p.arm[s].pose);
        let m = Affine3A::from_mat4(rig.root * hm);
        let bm = bones.map(Affine3A::from_mat4);
        let fd = hm.inverse().transform_vector3((e - w).normalize()).normalize();
        let wr = Quat::from_rotation_arc(v(0., 0., -1.), fd);
        const L: usize = 16;
        let wt: Vec<Mat3A> =
            (0..=L).map(|k| Mat3A::from_quat(Quat::IDENTITY.slerp(wr, ss(0.0, 1.0, k as f32 / L as f32)))).collect();
        let h = &a.hand;
        let skin = |q: Vec3A, n: Vec3A, w: &[(u8, f32); 4], z: f32, tone: f32| -> Live {
            let (mut a, mut b) = (Vec3A::ZERO, Vec3A::ZERO);
            for (k, w) in w {
                if *w > 0.0 {
                    a += bm[*k as usize].transform_point3a(q) * *w;
                    b += bm[*k as usize].transform_vector3a(n) * *w;
                }
            }
            let t = ((0.9 - z) / 3.1).clamp(0.0, 1.0);
            if t > 0.0 {
                let x = t * L as f32;
                let k = (x as usize).min(L - 1);
                let f = x - k as f32;
                a = (wt[k] * a).lerp(wt[k + 1] * a, f);
                b = (wt[k] * b).lerp(wt[k + 1] * b, f);
            }
            Live::new(m.transform_point3a(a).into(), m.transform_vector3a(b).normalize_or(Vec3A::Y).into(), tone)
        };
        let n = h.w.len();
        for i in 0..n {
            rest[i] = skin(h.raw.pos[i].into(), h.raw.nrm[i].into(), &h.w[i], h.raw.pos[i].z, h.ao[i]);
        }
        let r = &h.marks;
        for (i, b) in r.bind.iter().enumerate() {
            let b = *b as usize;
            rest[n + i] = skin(r.raw.pos[i].into(), r.raw.nrm[i].into(), &h.w[b], h.raw.pos[b].z, 1.0);
        }
    }

    /// What the shader draws from numbers (eyes, expression lines), and what the cut edges travel with.
    pub fn drawn(&self, a: &Asset, p: &Pose, lamp: Vec3) -> Drawn {
        let rig = Rig::new(a, p);
        let sp = &a.spec;
        let f = &sp.face;
        let ld = Self::lamp_dir(a, p, &rig, lamp);
        let idb = mats(self.who).0;
        let world = rig.root * rig.spine;
        let skull = a.head_mat(p).transform_point3(v(0., 0., 2.));
        let mut anchors = vec![
            (idb, skull),
            (idb + 3, skull),
            (idb + 1, world.transform_point3(v(0., 8., 6.))),
            (idb + 2, world.transform_point3(v(0., 8., 6.))),
        ];
        if self.who == 1 {
            anchors.push((38, skull));
        }
        for s in 0..2 {
            let (_, e, w) = joints(a, p, &rig, s);
            anchors.push((idb + 4 + s as u32, rig.root.transform_point3((e + w) * 0.5)));
            anchors.push((40 + s as u32, rig.root.transform_point3(w)));
            for k in 0..6 {
                anchors.push((idb + 6 + s as u32 * 6 + k, rig.root.transform_point3(w)));
            }
        }
        // A third of a lid is a pixel or two: round the place where a lid rests its line goes further than the lid does.
        let lid = |s: usize| {
            let far = p.lid[s] - if self.who == 0 { 1.28 } else { 0.79 };
            p.lid[s] + far * 0.6 * (-(far / 0.4).powi(2)).exp()
        };
        // the shadow that divides a face runs over the eye too: how much of each is still on the lamp's side
        let day = |s: f32| ss(-0.14, 0.02, ld.x * s * 0.62 + ld.z * 0.78);
        let ch = CharU {
            eye: [f.eye.x, f.eye.y, f.eye.z, f.er],
            lids_l: [lid(0), p.lower[0], 0.6 * p.brow_out[0].min(0.6) - 0.5 * p.brow_in[0].max(0.0), day(1.0)],
            lids_r: [lid(1), p.lower[1], 0.6 * p.brow_out[1].min(0.6) - 0.5 * p.brow_in[1].max(0.0), day(-1.0)],
            gaze: [p.gaze[0] * DEG, p.gaze[1] * DEG, if ld.x > 0.0 { 1.0 } else { -1.0 }, sp.iris],
            ink: [
                p.frown.clamp(0., 1.),
                (0.5 * (p.brow_in[0] + p.brow_in[1])).max(0.35 * (p.brow_out[0] + p.brow_out[1])).clamp(0., 1.),
                (p.cheek * 0.8
                    + 0.5 * (p.corner[0] + p.corner[1]).max(-1.6 * (p.corner[0] + p.corner[1]).min(0.0))
                    + p.upper_lip * 0.6)
                    .clamp(0., 1.),
                p.cheek.clamp(0., 1.),
            ],
            ink2: [p.brow_in[0], p.brow_in[1], p.brow_out[0], p.brow_out[1]].map(|x| x.clamp(-1.2, 1.2)),
            mouth: [f.mouth_y, f.mouth_c, f.mouth_hw, p.jaw],
            style: [sp.beard, 0., p.corner[0].clamp(-1.2, 1.2), p.corner[1].clamp(-1.2, 1.2)],
        };
        Drawn { ch, anchors }
    }
    pub fn shadow_triangles(&self) -> usize {
        self.mesh.parts.iter().map(|p| p.s.len() / 3).sum()
    }
}

/// Where the neck meets the trunk, how it leans, and how the skull is turned on it.
const NECK: Vec3 = Vec3::new(0., -17.0, -4.8);
const SKULL: Vec3 = Vec3::new(0., -5.5, -3.0);
fn neck(a: &Asset, p: &Pose, rig: &Rig) -> (Vec3, Quat, Quat) {
    let rn = Quat::from_rotation_z(-p.neck[1] * DEG) * Quat::from_rotation_x(p.neck[0] * DEG);
    let rh = Quat::from_rotation_y(p.yaw * DEG)
        * Quat::from_rotation_x(p.pitch * DEG)
        * Quat::from_rotation_z(-p.roll * DEG);
    (rig.bend(&a.spec, a.spec.neck_base), rn, rn.inverse() * rh)
}

/// Shoulder, elbow and wrist.
fn joints(a: &Asset, p: &Pose, rig: &Rig, s: usize) -> (Vec3, Vec3, Vec3) {
    let sp = &a.spec;
    let side = if s == 0 { 1.0 } else { -1.0 };
    let sj = rig.spine.transform_point3(rig.bend(sp, v(sp.shoulder.x * side, sp.shoulder.y, sp.shoulder.z)));
    let [s, e, w] = crate::rig::arm_joints(sp.upper, sp.fore, sj, &p.arm[s]);
    (s, e, w)
}

impl Build<'_> {
    /// Sleeve, shirt cuff and hand of one side.
    fn arm(&mut self, s: usize, idb: u32, m_coat: u32, m_under: u32, m_hand: u32) -> Sleeve {
        let a = self.a;
        let sp = &a.spec;
        let side = if s == 0 { 1.0f32 } else { -1.0 };
        let (l1, l2) = (sp.upper, sp.fore - sp.cuff_short);
        let len = l1 + l2;
        let ue = l1 / len;
        // The folds are a function of the place on the sleeve and of the bend, so cloth bunches inside the elbow and
        // drags from the shoulder whatever the arm does, and a fold stays the same fold.
        let tau = std::f32::consts::TAU;
        let ring: Vec<(f32, f32)> =
            (0..NV).map(|j| (j as f32 / NV as f32 * tau).sin_cos()).map(|(s, c)| (c, s)).collect();
        let (mut d0, mut d1, mut rest, mut st, mut ink) = (vec![], vec![], vec![], vec![], vec![]);
        for i in 0..=NU {
            let u = i as f32 / NU as f32;
            let r = if u < ue {
                mix(sp.sleeve[0], sp.sleeve[1], ss(0.0, 1.0, u / ue))
            } else {
                mix(sp.sleeve[1], sp.sleeve[3], ((u - ue) / (1.0 - ue)).powf(0.8))
            } + 0.35 * (-((u - ue) / 0.06).powi(2)).exp();
            for j in 0..NV {
                let an = j as f32 / NV as f32 * tau;
                let inner = (0.5 - 0.5 * an.cos()).powf(1.5); // 1 on the inside of the elbow
                let x = u * len;
                let rid = |q: f32| 1.0 - 2.0 * (q - q.floor() - 0.5).abs(); // tent
                let e1 = (-((u - ue) * len / 6.5).powi(2)).exp() * inner;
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
                // a shoulder that has slipped: the padding ends in a ledge half way down the upper arm
                let slip = x - sp.seam - 0.7 * (an * 1.0 + 0.9 * side).cos() - 0.5 * noise1(an.sin() * 1.3 + side);
                let slipped = (sp.seam > 0.0) as u32 as f32;
                let ledge = slipped * 0.6 * ss(0.5, -0.5, slip) * ss(-6.0, -1.0, slip);
                d0.push(r + sp.fold * (f2 + f3) + hem + ledge);
                d1.push(sp.fold * f1);
                st.push([x, an * r]);
                // Where the crest of the nearest fold runs, and how marked it is, for the line that is cut along it
                // where the lamp does not reach: signed centimetres near the crest, and a strength from 0 to 1.
                let e3 = ss(ue + 0.12, 1.0, u) * ss(1.0, 0.93, u);
                let crest = |q: f32, long: f32, pow: f32| {
                    let c = q - q.floor() - 0.5;
                    ((c * tau).sin() * long / tau, (c * tau).cos().max(0.0).powf(pow))
                };
                let of = [
                    (crest(x / 2.6 + 0.35 * an.sin(), 2.6, 0.5), 0.9 * e1),
                    (
                        crest(x / 5.2 + 0.42 * (an + 0.6 * side).cos() + 0.2 * noise1(x * 0.11), 5.2, 0.5),
                        (0.5 * ss(0.02, 0.2, u) * ss(1.0, 0.88, u)).max(1.1 * e2),
                    ),
                    (crest(x / 3.4 - 0.5 * (an + 1.0).sin(), 3.4, 0.5), 0.8 * e3),
                    ((slip, (1.0 - (slip / 1.6).powi(2)).max(0.0)), 1.3 * slipped * ss(1.6, 1.2, slip.abs())),
                ];
                let best = of.iter().map(|f| f.1).fold(0.0, f32::max);
                let ((d, near), k) = *of.iter().find(|f| f.1 == best).unwrap();
                // where two families of folds meet neither is drawn
                let clear = of.iter().filter(|f| f.1 < best).map(|f| f.1).fold(0.0, f32::max);
                let k = (k * ss(0.0, 0.25, best - clear) * near).clamp(0.0, 1.0);
                rest.push(v(x, an, d));
                ink.push([1.0, (1.0 - u) * len, 1.0 + k]);
            }
        }
        // the hem is turned inwards so that the cuff is a dark opening
        for k in 1..=3 {
            for _ in 0..NV {
                st.push([len + k as f32, 0.0]);
                rest.push(Vec3::ZERO);
                ink.push([0.0, 9.0, 0.0]);
            }
        }
        let grid = |step_i: usize, step_j: usize| -> Vec<u32> {
            let mut o = vec![];
            let rows: Vec<usize> = (0..NU).step_by(step_i).chain([NU, NU + 3]).collect();
            for w in rows.windows(2) {
                for j in (0..NV).step_by(step_j) {
                    let (a, b) = ((w[0] * NV + j) as u32, (w[0] * NV + (j + step_j) % NV) as u32);
                    let (c, d) = ((w[1] * NV + j) as u32, (w[1] * NV + (j + step_j) % NV) as u32);
                    o.extend_from_slice(&[a, c, b, b, c, d]);
                }
            }
            o
        };
        let mut idx = vec![];
        for i in 0..NU + 3 {
            for j in 0..NV {
                let (a, b) = ((i * NV + j) as u32, (i * NV + (j + 1) % NV) as u32);
                let (c, d) = (a + NV as u32, b + NV as u32);
                idx.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        let id = (idb + 4 + s as u32) << 16;
        self.part(Kind::Cloth, &rest, &idx, None, |i| (st[i], ink[i], m_coat | id));
        let v0 = self.parts.last().unwrap().start as u32;
        let i0 = self.m.idx.len() as u32;
        self.m.idx.extend(grid(2, 3).iter().map(|i| i + v0));
        self.m.parts.last_mut().unwrap().s = i0..self.m.idx.len() as u32;
        // shirt cuff
        let mut cuff = vec![];
        if sp.cuff_short < 2.0 {
            let mut g = Geo::default();
            let r = sp.sleeve[3];
            g.lathe(&Mat4::IDENTITY, &[(r - 0.45, -1.0), (r - 0.35, 1.5), (r - 0.75, 1.5)], 40, 0, 0);
            let p: Vec<Vec3> = g.v.iter().map(|q| q.pos.into()).collect();
            self.part(Kind::Thing, &p, &g.i, Some(0.01), |i| {
                (g.v[i].st, [1.0, 9.0, 0.0], m_under | (40 + s as u32) << 16)
            });
            cuff = g.v.iter().map(|q| (Vec3A::from(q.pos), Vec3A::from(q.nrm))).collect();
        }
        // hand
        let h = &a.hand;
        let hb = idb + 6 + s as u32 * 6;
        self.part(Kind::Hand, &h.raw.pos, &h.raw.idx, Some(0.38), |i| {
            let r = h.raw.pos[i];
            ([r.x + r.y * 1.1, r.z], [1.0, 9.0, 0.0], m_hand | (hb + h.part[i] as u32) << 16)
        });
        let r = &h.marks;
        self.part(Kind::Mark, &r.raw.pos, &r.raw.idx, None, |i| {
            (r.st[i], [r.a[i][1], r.a[i][2], r.a[i][3]], props::RIB | (hb + h.part[r.bind[i] as usize] as u32) << 16)
        });
        Sleeve { d0, d1, ring, ue, cuff }
    }
}

impl Sleeve {
    /// A tube along shoulder, elbow and wrist.
    fn pose(&self, sp: &Spec, root: &Mat4, s: Vec3, e: Vec3, w: Vec3, side: f32, out: &mut [Live], cuff: &mut [Live]) {
        let ue = self.ue;
        let w = w + (e - w).normalize() * sp.cuff_short;
        let nrm = (e - s).cross(w - e).normalize_or(Vec3::X * side);
        let bend = (1.0 - ((e - s).normalize().dot((w - e).normalize())).clamp(-1., 1.)).min(1.2);
        let cen = |u: f32| -> Vec3 {
            let r = 0.17;
            if u < ue - r {
                s.lerp(e, u / ue)
            } else if u > ue + r {
                e.lerp(w, (u - ue) / (1.0 - ue))
            } else {
                let p0 = s.lerp(e, (ue - r) / ue);
                let p2 = e.lerp(w, r / (1.0 - ue));
                let t = (u - ue + r) / (2.0 * r);
                p0.lerp(e, t).lerp(e.lerp(p2, t), t)
            }
        };
        let m = Affine3A::from_mat4(*root);
        let turn = |a: Vec3| m.transform_vector3a(a.into());
        let mut pos = vec![Vec3A::ZERO; (NU + 4) * NV];
        let na = turn(nrm);
        let mut c = vec![Vec3A::ZERO; NU + 4];
        for i in 0..=NU {
            let u = i as f32 / NU as f32;
            c[i] = m.transform_point3a(cen(u).into());
            let t = (cen((u + 0.01).min(1.0)) - cen((u - 0.01).max(0.0))).normalize();
            let b = turn(t.cross(nrm).normalize());
            for j in 0..NV {
                let k = i * NV + j;
                pos[k] = c[i] + (b * self.ring[j].0 + na * self.ring[j].1) * (self.d0[k] + self.d1[k] * bend);
            }
        }
        let end = turn((cen(1.0) - cen(0.97)).normalize());
        for k in 1..=3 {
            c[NU + k] = c[NU] - end * (k as f32 * 0.8);
            for j in 0..NV {
                let q = pos[NU * NV + j] - c[NU];
                let l = q.length().max(1e-3);
                pos[(NU + k) * NV + j] = c[NU + k] + q * ((l - 0.35 - 0.1 * k as f32) / l);
            }
        }
        for i in 0..NU + 4 {
            let (a, b) = (i.saturating_sub(1) * NV, (i + 1).min(NU + 3) * NV);
            for j in 0..NV {
                let k = i * NV + j;
                let du = pos[b + j] - pos[a + j];
                let dv = pos[i * NV + (j + 1) % NV] - pos[i * NV + (j + NV - 1) % NV];
                let n = du.cross(dv);
                let n = if n.dot(pos[k] - c[i]) < 0.0 { -n } else { n };
                out[k] = Live::new(pos[k].into(), n.normalize_or(Vec3A::Y).into(), if i > NU { 0.0 } else { 1.0 });
            }
        }
        if !cuff.is_empty() {
            let ax = (cen(1.0) - cen(0.97)).normalize();
            let r = Mat3A::from_cols(na, turn(ax), turn(ax.cross(nrm).normalize()));
            for (o, (q, n)) in cuff.iter_mut().zip(&self.cuff) {
                *o = Live::new((c[NU] + r * *q).into(), (r * *n).normalize_or(Vec3A::Y).into(), 1.0);
            }
        }
    }
}
