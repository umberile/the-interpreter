//! Hands. The field is a function of the finger angles, so every key pose is sculpted in its own
//! right: the skinned mesh is pulled on to the posed field and the difference kept as a corrective.
use crate::head::Who;
use crate::mesh::*;
use crate::sdf::*;
use glam::{Mat4, Vec3, vec3};

pub const POSES: usize = 8;
#[allow(dead_code)]
pub mod pose {
    pub const RELAX: usize = 0;
    pub const FIST: usize = 1;
    pub const FLAT: usize = 2;
    pub const GRIP: usize = 3;
    pub const PENCIL: usize = 4;
    pub const HELD: usize = 5;
    pub const TENSE: usize = 6;
    pub const OPEN: usize = 7;
}

/// Fingers thumb..little; per finger [spread, base flex, middle flex, tip flex] in degrees.
/// The thumb reads them as [out, across the palm, middle flex, tip flex].
#[derive(Clone, Copy, Debug, Default)]
pub struct HandPose {
    pub f: [[f32; 4]; 5],
    pub twist: f32,
}
impl HandPose {
    pub fn blend(k: &[HandPose; POSES], w: &[f32; POSES]) -> HandPose {
        let s: f32 = w.iter().sum::<f32>().max(1e-4);
        let mut o = HandPose::default();
        for (p, w) in k.iter().zip(w) {
            for i in 0..5 {
                for j in 0..4 {
                    o.f[i][j] += p.f[i][j] * w / s;
                }
            }
            o.twist += p.twist * w / s;
        }
        o
    }
}

#[rustfmt::skip]
pub fn poses(who: Who, side: usize) -> [HandPose; POSES] {
    let h = |t: [f32; 4], i: [f32; 4], m: [f32; 4], r: [f32; 4], l: [f32; 4], tw: f32| HandPose { f: [t, i, m, r, l], twist: tw };
    let _ = side;
    let relax = h([38.0, 22.0, 14.0, 16.0], [-4.0, 24.0, 30.0, 16.0], [0.0, 28.0, 34.0, 18.0], [3.0, 32.0, 36.0, 18.0], [8.0, 34.0, 34.0, 18.0], 55.0);
    let fist = h([28.0, 46.0, 34.0, 46.0], [-1.0, 78.0, 96.0, 52.0], [0.0, 82.0, 98.0, 52.0], [1.0, 84.0, 96.0, 52.0], [3.0, 86.0, 92.0, 50.0], 78.0);
    let flat = h([44.0, 8.0, 6.0, 8.0], [-6.0, 4.0, 8.0, 5.0], [-1.0, 5.0, 9.0, 5.0], [4.0, 6.0, 9.0, 5.0], [11.0, 6.0, 9.0, 5.0], 40.0);
    let grip = h([46.0, 34.0, 14.0, 24.0], [-4.0, 46.0, 50.0, 26.0], [0.0, 50.0, 52.0, 28.0], [2.0, 53.0, 52.0, 28.0], [6.0, 55.0, 48.0, 26.0], 58.0);
    let pencil = h([34.0, 40.0, 26.0, 20.0], [-4.0, 44.0, 46.0, 18.0], [0.0, 50.0, 56.0, 26.0], [2.0, 58.0, 62.0, 30.0], [6.0, 60.0, 58.0, 30.0], 62.0);
    let held = h([30.0, 30.0, 24.0, 28.0], [-3.0, 34.0, 60.0, 30.0], [0.0, 38.0, 64.0, 32.0], [2.0, 40.0, 64.0, 32.0], [5.0, 42.0, 60.0, 32.0], 62.0);
    let tense = h([50.0, 30.0, 10.0, 34.0], [-11.0, 14.0, 52.0, 34.0], [-2.0, 14.0, 56.0, 36.0], [7.0, 16.0, 54.0, 36.0], [17.0, 18.0, 48.0, 34.0], 52.0);
    let open = h([52.0, 14.0, 10.0, 10.0], [-8.0, 14.0, 20.0, 12.0], [-1.0, 18.0, 24.0, 14.0], [5.0, 24.0, 28.0, 14.0], [13.0, 28.0, 28.0, 14.0], 45.0);
    let _ = who;
    [relax, fist, flat, grip, pencil, held, tense, open]
}

/// Proportions of a hand.
#[derive(Clone)]
pub struct Build {
    pub who: Who,
    pub base: [Vec3; 5],
    pub len: [[f32; 3]; 5],
    /// half thickness at the four stations of each finger
    pub rad: [[f32; 4]; 5],
    pub palm: f32,
}
impl Build {
    pub fn new(who: Who) -> Build {
        let k = if who == Who::Prisoner { 1.13 } else { 0.93 };
        let w = if who == Who::Prisoner { 1.24 } else { 0.90 };
        let t = if who == Who::Prisoner { 1.24 } else { 0.80 };
        let l = if who == Who::Prisoner { 0.98 } else { 1.08 };
        let b = |x: f32, y: f32, z: f32| v(x * w, y * t, z * k);
        let ln = |a: f32, b: f32, c: f32| [a * k * l, b * k * l, c * k * l];
        let r = |a: f32, b: f32, c: f32, d: f32| [a * t, b * t, c * t, d * t];
        Build {
            who,
            base: [b(-1.9, -0.7, 1.9), b(-2.55, 0.10, 8.7), b(-0.72, 0.30, 9.1), b(1.05, 0.18, 8.65), b(2.60, -0.15, 7.75)],
            len: [ln(4.4, 3.5, 2.7), ln(4.5, 2.7, 2.1), ln(5.0, 3.1, 2.2), ln(4.6, 2.9, 2.2), ln(3.6, 2.1, 1.9)],
            rad: [r(1.15, 1.02, 0.95, 0.74), r(0.98, 0.88, 0.78, 0.60), r(1.00, 0.91, 0.81, 0.62), r(0.96, 0.85, 0.76, 0.59), r(0.84, 0.73, 0.65, 0.52)],
            palm: t,
        }
    }
}

/// Finger bones in hand space: +z along the fingers, +y out of the back, thumb towards -x for the left hand.
pub fn bones(b: &Build, p: &HandPose, sg: f32) -> [Mat4; 15] {
    let mut o = [Mat4::IDENTITY; 15];
    for f in 0..5 {
        let a = p.f[f];
        let mut m = Mat4::from_translation(b.base[f]);
        m *= if f == 0 {
            Mat4::from_rotation_y(deg(-a[0])) * Mat4::from_rotation_x(deg(a[1])) * Mat4::from_rotation_z(deg(p.twist))
        } else {
            Mat4::from_rotation_y(deg(a[0])) * Mat4::from_rotation_x(deg(a[1]))
        };
        o[f * 3] = m;
        m = m * Mat4::from_translation(v(0.0, 0.0, b.len[f][0])) * Mat4::from_rotation_x(deg(a[2]));
        o[f * 3 + 1] = m;
        m = m * Mat4::from_translation(v(0.0, 0.0, b.len[f][1])) * Mat4::from_rotation_x(deg(a[3]));
        o[f * 3 + 2] = m;
    }
    if sg < 0.0 {
        let s = Mat4::from_scale(v(-1.0, 1.0, 1.0));
        for m in &mut o {
            *m = s * *m * s;
        }
    }
    o
}

struct Posed<'a> {
    b: &'a Build,
    inv: [Mat4; 15],
    joints: [[Vec3; 4]; 5],
    /// direction from the wrist to the elbow
    arm: Vec3,
    flex: [f32; 5],
}

#[derive(Clone, Copy)]
struct HEv {
    d: f32,
    finger: usize,
    fd: f32,
    nail: f32,
}

/// Squared-off limb section: a carved finger is closer to a box than to a tube.
fn phalanx(q: Vec3, len: f32, r0: f32, r1: f32) -> f32 {
    let h = clamp01(q.z / len);
    let r = mix(r0, r1, h) * (1.0 - 0.07 * (h * std::f32::consts::PI).sin());
    let dz = (q.z - len * h).abs();
    let c = r * 0.62;
    let x = (q.x.abs() - r * 0.98 + c).max(0.0);
    let y = ((q.y + r * 0.06).abs() - r * 0.94 + c).max(0.0);
    (x * x + y * y + dz * dz).sqrt() - c + (q.x.abs() - r * 0.98 + c).max(q.y.abs() - r + c).min(0.0)
}

impl<'a> Posed<'a> {
    fn new(b: &'a Build, p: &HandPose, arm: Vec3) -> Posed<'a> {
        let m = bones(b, p, 1.0);
        let mut joints = [[Vec3::ZERO; 4]; 5];
        for f in 0..5 {
            for k in 0..3 {
                joints[f][k] = m[f * 3 + k].transform_point3(Vec3::ZERO);
            }
            joints[f][3] = m[f * 3 + 2].transform_point3(v(0.0, 0.0, b.len[f][2]));
        }
        Posed { b, inv: m.map(|x| x.inverse()), joints, arm, flex: [0, 1, 2, 3, 4].map(|f| clamp01(p.f[f][1] / 80.0)) }
    }

    fn eval(&self, p: Vec3) -> HEv {
        let b = self.b;
        let t = b.palm;
        let big = b.who == Who::Prisoner;
        // palm from its four long bones
        let mut palm = 1e9f32;
        for f in 1..5 {
            let j = self.joints[f][0];
            let root = v(j.x * 0.42, 0.15 * t, 0.4);
            palm = smin(palm, cone(p, root, j - v(0.0, 0.12 * t, 0.5), 1.18 * t, 0.98 * t), 0.75);
        }
        let l = self.joints[1][0].z;
        palm = smin(palm, ellipsoid(p - v(1.75 * t, -0.75 * t, 0.42 * l), v(1.15 * t, 1.0 * t, 0.40 * l)), 0.8);
        palm = smin(palm, cone(p, self.joints[0][0], self.joints[0][1], 1.25 * t, 0.98 * t), 0.9);
        palm = smin(palm, ellipsoid(p - (self.joints[0][0] * 0.62 + self.joints[0][1] * 0.38 + v(0.45, -0.25, 0.0) * t), v(1.2, 1.15, 2.0) * t), 0.7);
        palm = smax(palm, -ellipsoid(p - v(-0.2, -1.75 * t, 0.62 * l), v(1.3 * t, 0.65 * t, 0.36 * l)), 0.7);
        // tendons and the valleys between them
        for f in 1..5 {
            let j = self.joints[f][0];
            let a = v(j.x * 0.25, 1.15 * t, 1.2);
            let e = j + v(0.0, 0.92 * t, -0.8);
            palm = smin(palm, capsule(p, a, e, if big { 0.13 } else { 0.17 }), if big { 0.35 } else { 0.24 });
            if f < 4 {
                let k = self.joints[f + 1][0];
                let c = (j + k) * 0.5 + v(0.0, 1.25 * t, -0.4);
                palm = smax(palm, -capsule(p, c, v(c.x * 0.6, 1.32 * t, l * 0.45), 0.10 * t), 0.5);
            }
        }
        // web between thumb and index
        let web = (self.joints[0][1] + self.joints[1][0]) * 0.5;
        palm = smin(palm, ellipsoid(p - (web * 0.66 + self.joints[0][0] * 0.34), v(1.25, 0.75, 1.9) * t), 0.8);
        // wrist and the stub that runs into the sleeve
        let wr = if big { 1.0 } else { 0.86 };
        palm = smin(palm, {
            let q = p - v(0.0, 0.0, 0.3);
            let f = frame(-self.arm, Vec3::Y).transpose() * q;
            let z = (-f.z).clamp(0.0, 11.0);
            let g = v(f.x * 0.80, f.y * 1.10, f.z + z);
            g.length() - mix(1.62, 2.05, z / 11.0) * t * wr
        }, 1.0);
        palm = smin(palm, ellipsoid(p - v(1.55 * t, 0.85 * t, -0.9), v(0.62, 0.55, 0.75) * t), 0.5);
        let mut best = HEv { d: 1e9, finger: 9, fd: 1e9, nail: 1e9 };
        let mut all = 1e9f32;
        for f in 0..5 {
            let r = b.rad[f];
            let len = b.len[f];
            let mut fd = 1e9f32;
            let mut nail = 1e9f32;
            for k in 0..3 {
                if f == 0 && k == 0 {
                    continue;
                }
                let q = self.inv[f * 3 + k].transform_point3(p);
                if q.length() > len[k] + 4.0 {
                    fd = fd.min(q.length() - len[k] - 1.5);
                    continue;
                }
                let mut s = phalanx(q, len[k] - if k == 2 { r[3] * 0.55 } else { 0.0 }, r[k], r[k + 1]);
                // joint heads stand proud, more when bent
                let kn = if k == 0 { 0.96 + 0.07 * self.flex[f] } else { 1.03 };
                s = smin(s, ellipsoid(q - v(0.0, 0.05 * r[k], 0.0), v(1.02, 0.98, 1.05) * r[k] * kn), 0.2);
                // soft pads on the palm side
                s = smin(s, ellipsoid(q - v(0.0, -0.42 * r[k], len[k] * if k == 2 { 0.62 } else { 0.5 }), v(0.86 * r[k], 0.72 * r[k], len[k] * 0.36)), 0.25);
                if k == 2 {
                    // nail: a plate let into the back of the tip
                    let rr = mix(r[2], r[3], 0.6);
                    // seen from above: a rounded shield, square at the free edge
                    let (nx, nz) = (q.x.abs(), q.z - len[2] * 0.76);
                    let (hx, hz) = (rr * 0.66, len[2] * 0.27);
                    let c = rr * 0.30;
                    let (dx, dz) = ((nx - hx + c).max(0.0), (nz.abs() - hz + c).max(0.0));
                    let n2 = (dx * dx + dz * dz).sqrt() - c;
                    let nn = n2.max((0.30 * rr - q.y) * 0.6);
                    if q.y > 0.0 {
                        // flat plate, with the skin standing round it
                        let ring = (-(n2 / 0.10).powi(2)).exp() * smoothstep(hz * 0.8, hz * 0.3, nz);
                        s -= 0.050 * ring * smoothstep(0.2 * rr, 0.6 * rr, q.y);
                        s += 0.035 * smoothstep(0.05, -0.10, n2) * smoothstep(0.2 * rr, 0.6 * rr, q.y);
                    }
                    nail = nn;
                }
                if k >= 1 {
                    // cuts across the back of the joint
                    for o in [-0.30f32, 0.0, 0.30] {
                        let cd = v(q.x * 0.35, (q.y - r[k] * 1.02).min(0.0) * 0.7, q.z - o * r[k] - 0.10 * (q.x * 2.0).cos()).length();
                        s = smax(s, 0.045 - cd, 0.10);
                    }
                }
                fd = smin(fd, s, 0.16);
            }
            if fd < best.fd {
                best = HEv { d: 0.0, finger: f, fd, nail };
            }
            all = smin(all, fd, 0.05);
        }
        let d = smin(palm, all, 0.55);
        best.d = d;
        best
    }
}

/// The left-hand mesh in hand space, with finger bones 1..=15, hand bone 0 and forearm bone 16,
/// plus one corrective morph per pose. `arm` points from the wrist to the elbow.
pub fn build(who: Who, side: usize, arm: Vec3, cell: f32) -> Mesh {
    let b = Build::new(who);
    let arm = arm.normalize();
    let ps = poses(who, side);
    let rest = Posed::new(&b, &ps[0], arm);
    let end = |p: Vec3| p.dot(arm) - 9.5;
    let f = |p: Vec3| rest.eval(p).d.max(end(p));
    let lo = v(-9.0, -9.0, -11.0);
    let hi = v(9.0, 9.0, 24.0);
    let mut m = extract(f, lo, hi, cell);
    m.bake_ao(f, 1.0);
    // weights: palm, or the phalanges of the finger that owns the vertex
    let rb = bones(&b, &ps[0], 1.0);
    let w = par_map(m.v.len(), |i| {
        let p = m.v[i].pos;
        let e = rest.eval(p);
        let palm = {
            let q = p;
            let l = rest.joints[1][0].z;
            smoothstep(l - 0.2, l - 2.2, q.z).max(0.0)
        };
        let mut c: Vec<(u8, f32)> = vec![];
        let fi = e.finger.min(4);
        let own = smoothstep(1.3, 0.1, e.fd);
        for k in 0..3 {
            let q = rest.inv[fi * 3 + k].transform_point3(p);
            let len = b.len[fi][k];
            let r = b.rad[fi][k];
            let lo = if k == 0 { smoothstep(-0.9 * r, 0.9 * r, q.z) } else { smoothstep(-0.55 * r, 0.55 * r, q.z) };
            let nx = if k < 2 { let qn = rest.inv[fi * 3 + k + 1].transform_point3(p); 1.0 - smoothstep(-0.55 * r, 0.55 * r, qn.z) } else { 1.0 };
            let near = if q.z < len + 1.5 && q.z > -1.6 * r { 1.0 } else { 0.0 };
            c.push(((fi * 3 + k + 1) as u8, lo * nx * near * own));
        }
        let s: f32 = c.iter().map(|x| x.1).sum();
        if fi == 0 {
            c.push((0, (1.0 - s).max(0.0)));
        } else {
            c.push((0, (1.0 - s).max(palm * 0.6)));
        }
        // the stub follows the forearm
        let a = p.dot(arm);
        if a > -0.2 {
            let t = smoothstep(-0.2, 3.0, a);
            c = vec![(0, 1.0 - t), (16, t)];
        }
        c.resize(4, (0, 0.0));
        let mut o = [(0u8, 0f32); 4];
        o.copy_from_slice(&c);
        Some(o)
    });
    for (vt, w) in m.v.iter_mut().zip(&w) {
        let w = w.unwrap();
        vt.bone = w.map(|x| x.0);
        let s: f32 = w.iter().map(|x| x.1).sum::<f32>().max(1e-5);
        vt.wgt = w.map(|x| x.1 / s);
    }
    let smooth: Vec<Vec3> = m.v.iter().map(|v| v.pos).collect();
    let big = who == Who::Prisoner;
    let tool = |p: Vec3, _n: Vec3| {
        let e = rest.eval(p);
        let fing = smoothstep(0.6, -0.1, e.fd);
        let nail = smoothstep(0.25, 0.05, e.nail);
        let fi = e.finger.min(4);
        let j = &rest.joints[fi];
        let dir = if fing > 0.5 { j[3] - j[0] } else { v(0.0, 0.0, 1.0) };
        Tool { size: mix(if big { 0.80 } else { 0.62 }, if big { 0.46 } else { 0.36 }, fing), cut: 0.80 * (1.0 - nail), dir, stretch: 1.9, tilt: 0.06, scoop: 0.05, group: 0 }
    };
    let moved = carve(&mut m, tool, 5 + side as u32);
    m.bake_wear(12.0);
    for vt in &mut m.v {
        paint(who, side, vt, &rest);
    }
    let base: Vec<Vec3> = m.v.iter().map(|v| v.pos).collect();
    let bn: Vec<Vec3> = m.v.iter().map(|v| v.nrm).collect();
    // correctives
    let arm_keep = |p: Vec3| smoothstep(0.6, -1.2, p.dot(arm));
    m.morphs = (0..POSES)
        .map(|k| {
            if k == 0 {
                return vec![(Vec3::ZERO, Vec3::ZERO); base.len()];
            }
            let pose = Posed::new(&b, &ps[k], arm);
            let pb = bones(&b, &ps[k], 1.0);
            let skin: Vec<Mat4> = (0..17).map(|i| if (1..16).contains(&i) { pb[i - 1] * rb[i - 1].inverse() } else { Mat4::IDENTITY }).collect();
            let mats: Vec<Mat4> = m.v.iter().map(|vt| (0..4).map(|j| skin[vt.bone[j] as usize] * vt.wgt[j]).fold(Mat4::ZERO, |a, b| a + b)).collect();
            let g = |p: Vec3| pose.eval(p).d;
            let on: Vec<Vec3> = par_map(base.len(), |i| {
                let q0 = mats[i].transform_point3(smooth[i]);
                let mut q = q0;
                for _ in 0..5 {
                    let gr = grad(&g, q, 0.04);
                    q -= (g(q) * gr / gr.length_squared().max(0.15)).clamp_length_max(0.25);
                }
                q0 + (q - q0).clamp_length_max(0.8) * arm_keep(smooth[i])
            });
            let on = relax(&on, &m.idx, &g, |i| arm_keep(smooth[i]));
            let nk = normals_of(&on, &m.idx);
            let fin: Vec<Vec3> = on.iter().zip(&nk).zip(&moved).map(|((p, n), h)| *p + *n * *h).collect();
            let nf = normals_of(&fin, &m.idx);
            (0..base.len())
                .map(|i| {
                    let inv = mats[i].inverse();
                    let d = inv.transform_point3(fin[i]) - base[i];
                    let n = inv.transform_vector3(nf[i]).normalize_or(bn[i]) - bn[i];
                    (d.clamp_length_max(2.5), n)
                })
                .collect()
        })
        .collect();
    m
}

/// A few rounds of tangential smoothing with re-projection, to even out skinned triangles.
fn relax(p: &[Vec3], idx: &[u32], g: &(impl Fn(Vec3) -> f32 + Sync), k: impl Fn(usize) -> f32 + Sync) -> Vec<Vec3> {
    let mut p = p.to_vec();
    for _ in 0..3 {
        let mut s = vec![Vec3::ZERO; p.len()];
        let mut c = vec![0f32; p.len()];
        for t in idx.chunks_exact(3) {
            for a in 0..3 {
                let (i, j) = (t[a] as usize, t[(a + 1) % 3] as usize);
                s[i] += p[j];
                c[i] += 1.0;
            }
        }
        let q = par_map(p.len(), |i| {
            let w = k(i) * 0.5;
            if w <= 0.0 || c[i] == 0.0 {
                return p[i];
            }
            let mut x = p[i].lerp(s[i] / c[i], w);
            for _ in 0..2 {
                let gr = grad(g, x, 0.03);
                x -= (g(x) * gr / gr.length_squared().max(0.2)).clamp_length_max(0.1) * k(i);
            }
            x
        });
        p = q;
    }
    p
}

fn paint(who: Who, side: usize, vt: &mut Vert, h: &Posed) {
    let p = vt.pos;
    let e = h.eval(p);
    vt.mat = 1;
    let big = who == Who::Prisoner;
    let (base, ruddy, dark) = if big { (v(0.375, 0.185, 0.098), v(0.42, 0.125, 0.070), v(0.17, 0.082, 0.050)) } else { (v(0.60, 0.40, 0.285), v(0.60, 0.29, 0.205), v(0.40, 0.23, 0.17)) };
    let mut c = base * (1.0 + 0.10 * noise(p * 0.8) + 0.06 * noise(p * 2.6));
    let mut rough = 0.60;
    // red knuckles
    for f in 0..5 {
        for k in 0..3 {
            let j = h.joints[f][k];
            let r = h.b.rad[f][k];
            c = mix3(c, ruddy, bump(p, j + v(0.0, r * 0.7, 0.0), Vec3::splat(r * 1.0)) * if big { 0.6 } else { 0.5 });
        }
    }
    c = mix3(c, ruddy, smoothstep(0.5, -0.2, e.fd) * 0.18);
    if big {
        // scars from nets and lines, dirt worked into the skin
        let hsh = side as f32 * 3.7;
        for (a, b) in [
            (v(-2.6, 2.0, 7.0), v(0.4, 2.0, 4.2)),
            (v(1.0, 2.0, 8.8), v(2.8, 1.6, 6.4)),
            (v(-1.8, 2.0, 3.4 + hsh * 0.3), v(-0.6, 2.0, 2.2 + hsh * 0.3)),
            (v(-3.4, 1.6, 5.2), v(-1.0, 2.0, 6.4)),
        ] {
            let l = capsule(p * v(1.0, 0.35, 1.0), a * v(1.0, 0.35, 1.0), b * v(1.0, 0.35, 1.0), 0.0) + noise(p * 2.0) * 0.06;
            c = mix3(c, v(0.70, 0.46, 0.36), smoothstep(0.24, 0.09, l) * 0.9);
        }
        c = mix3(c, dark, smoothstep(0.0, 0.7, noise(p * 0.7 + Vec3::splat(8.0))) * 0.30);
        // dirt sits in the cuts
        c = mix3(c, dark * 0.7, smoothstep(0.42, 0.2, vt.wear) * 0.6);
    } else {
        let sp = smoothstep(0.40, 0.60, noise(p * 2.1 + Vec3::splat(31.0)));
        c = mix3(c, v(0.40, 0.23, 0.14), sp * 0.30);
        // blue veins on the back of a thin hand
        let ve = (noise(vec3(p.x * 0.9, 0.0, p.z * 0.35)) * 3.0 + p.x * 1.2).sin().abs();
        c = mix3(c, v(0.40, 0.33, 0.32), smoothstep(0.22, 0.0, ve) * smoothstep(0.6, 1.4, p.y / h.b.palm) * 0.35);
    }
    if e.nail < 0.16 {
        // dark line round the plate, dirt under his, clean and pale on hers
        let edge = smoothstep(0.14, 0.02, e.nail);
        c = mix3(c, dark * if big { 0.65 } else { 0.95 }, edge * 0.6);
        let t = smoothstep(0.02, -0.07, e.nail);
        c = mix3(c, if big { v(0.50, 0.33, 0.23) } else { v(0.74, 0.54, 0.44) }, t);
        rough = mix(rough, 0.36, t);
    }
    vt.col = c;
    vt.rough = rough;
}

pub fn mirrored(mut m: Mesh) -> Mesh {
    let s = v(-1.0, 1.0, 1.0);
    for vt in &mut m.v {
        vt.pos *= s;
        vt.nrm *= s;
    }
    for t in m.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    for k in &mut m.morphs {
        for (d, n) in k {
            *d *= s;
            *n *= s;
        }
    }
    m
}

/// Where a pencil sits in the hand for a pose: held between thumb, index and middle finger,
/// leaning back over the root of the index. Maps pencil space (+z from the point) to hand space.
pub fn pencil_frame(b: &Build, p: &HandPose, sg: f32) -> Mat4 {
    let m = bones(b, p, 1.0);
    let tip = |f: usize, y: f32, z: f32| m[f * 3 + 2].transform_point3(v(0.0, y * b.palm, b.len[f][2] * z));
    let g = tip(0, -0.75, 0.70) * 0.42 + tip(1, -0.85, 0.72) * 0.40 + tip(2, 0.3, 0.5) * 0.18;
    let web = m[3].transform_point3(v(-0.75 * b.palm, 1.05 * b.palm, 0.6));
    let d = (web - g).normalize();
    let mut o = Mat4::from_translation(g - d * 3.4) * Mat4::from_mat3(frame(d, Vec3::Y));
    if sg < 0.0 {
        let s = Mat4::from_scale(v(-1.0, 1.0, 1.0));
        o = s * o * s;
    }
    o
}
