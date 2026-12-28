//! Coats: torso, sleeves and collar as stiff felt over a carved frame, sculpted sitting at the table.
use crate::head::Who;
use crate::mesh::*;
use crate::rig::*;
use crate::sdf::*;
use glam::{Vec3, vec2};

pub struct Body {
    who: Who,
    neck: Vec3,
    /// shoulder, elbow, wrist per side (0 = character's left)
    arm: [[Vec3; 3]; 2],
    /// where her one button sits on the cloth
    btn: Vec3,
}

#[derive(Clone, Copy)]
struct Ev {
    d: f32,
    coat: f32,
    shirt: f32,
    button: f32,
    collar: f32,
    torso: f32,
    arms: [f32; 2],
    /// seams and stitching, 0 on the line
    seam: f32,
}

/// A turned-over collar, drawn as a profile swept round the neck.
/// c: centre of the neck opening, r: its half axes, gap: half angle left open at the front.
#[allow(clippy::too_many_arguments)]
fn collar(p: Vec3, c: Vec3, tilt: f32, r: (f32, f32), stand: f32, fall: f32, flare: f32, gap: f32, th: f32) -> f32 {
    let q = rot_x(p - c, tilt);
    let phi = (q.x / r.0).atan2(q.z / r.1);
    let a = phi.abs().to_degrees();
    let rho = vec2(q.x, q.z).length();
    let e = vec2(phi.sin() * r.0, phi.cos() * r.1).length();
    // the points reach lower at the front, the back stands highest
    let front = smoothstep(95.0, gap, a);
    let st = stand * (1.0 - 0.35 * front);
    let fl = fall * (1.0 + 0.55 * front);
    let u = vec2(rho - e, q.y);
    let seg = |a: glam::Vec2, b: glam::Vec2, r: f32| {
        let (pa, ba) = (u - a, b - a);
        (pa - ba * clamp01(pa.dot(ba) / ba.length_squared())).length() - r
    };
    let top = vec2(0.15, st);
    let d = smin(seg(vec2(0.0, -1.0), top, th), seg(top, vec2(flare, st - fl), th), th * 0.8);
    let cut = (gap - a) * deg(1.0) * rho.max(4.0);
    smax(d, cut, 0.25)
}

impl Body {
    pub fn new(b: &Build) -> Body {
        let m = b.pose(&b.bind());
        let at = |i: usize| m[i].transform_point3(Vec3::ZERO);
        let mut o = Body { who: b.who, neck: b.neck, arm: [0, 1].map(|s| [at(UARM + s), at(FARM + s), at(HAND + s)]), btn: v(0.0, 0.0, 60.0) };
        let mut p = v(-0.6, 0.3, 14.0);
        while p.z > 0.0 && o.eval(p).coat > 0.05 {
            p.z -= 0.05;
        }
        o.btn = p;
        o
    }

    /// Folds along a sleeve: (distance along, angle) patterns, deepest inside the bend of the elbow.
    fn folds(&self, p: Vec3, s: usize) -> f32 {
        let [sh, el, wr] = self.arm[s];
        let (u, f) = ((el - sh).normalize(), (wr - el).normalize());
        let inner = (f - u).normalize();
        let big = self.who == Who::Prisoner;
        let mut o = 0.0;
        // upper arm: drag lines from the shoulder and stacked creases above the elbow
        let lu = (el - sh).length();
        let a = (p - sh).dot(u) / lu;
        if a > -0.3 && a < 1.2 {
            let r = p - sh - u * (a * lu);
            let side = r.normalize_or(Vec3::Y).dot(inner);
            let w = bump1(a - 0.92, 0.20) * (0.35 + 0.65 * smoothstep(-0.5, 0.8, side));
            o += ridge(a * 15.0 + noise(p * 0.16) * 2.0 + side * 1.3) * w * if big { 1.75 } else { 1.05 };
            let w2 = bump1(a - 0.22, 0.22) * smoothstep(-0.1, 0.8, side);
            o += ridge(a * 9.0 + p.y * 0.12 + noise(p * 0.12 + Vec3::splat(4.0)) * 2.2) * w2 * if big { 1.6 } else { 0.7 };
        }
        let lf = (wr - el).length();
        let a = (p - el).dot(f) / lf;
        if a > -0.3 && a < 1.2 {
            let r = p - el - f * (a * lf);
            let side = r.normalize_or(Vec3::Y).dot(-u);
            let w = bump1(a - 0.10, 0.18) * (0.35 + 0.65 * smoothstep(-0.5, 0.8, side));
            o += ridge(a * 14.0 + noise(p * 0.17 + Vec3::splat(9.0)) * 2.0 - side) * w * if big { 1.6 } else { 1.0 };
            let w2 = bump1(a - 0.62, 0.22);
            o += ridge(a * 10.0 + noise(p * 0.13 + Vec3::splat(2.0)) * 3.0) * w2 * if big { 1.0 } else { 0.8 };
        }
        o
    }

    fn eval(&self, p: Vec3) -> Ev {
        match self.who {
            Who::Prisoner => self.prisoner(p),
            Who::Inspector => self.inspector(p),
        }
    }

    fn sleeve(&self, p: Vec3, s: usize, r: [f32; 4], stop: f32) -> f32 {
        let [sh, el, wr] = self.arm[s];
        let f = (wr - el).normalize();
        let end = wr - f * stop;
        let mut d = cone(p, sh, el, r[0], r[1]);
        d = smin(d, cone(p, el, end, r[2], r[3]), 1.6);
        d -= self.folds(p, s);
        // open cuff with a turned edge
        d = smax(d, (p - end).dot(f), 0.35);
        let hem = ((p - end).dot(f) + 1.5).abs();
        d += 0.10 * bump1(hem, 0.22);
        smax(d, -cone(p, end - f * 4.0, end + f * 2.0, r[3] - 1.4, r[3] - 0.45), 0.3)
    }

    fn prisoner(&self, p: Vec3) -> Ev {
        let q = mirror(p);
        let n = self.neck;
        let mut t = ellipsoid(p - v(0.0, 3.0, -4.0), v(15.8, 16.0, 10.8));
        t = smin(t, ellipsoid(p - v(0.0, 14.5, -8.0), v(14.0, 8.5, 8.2)), 4.0);
        t = smin(t, ellipsoid(p - v(0.0, -14.0, -3.5), v(14.8, 14.0, 11.5)), 4.0);
        t = smin(t, cone(q, v(4.5, 19.0, -4.0), v(16.5, 16.8, -2.5), 5.2, 6.4), 3.0);
        // chest drops between the pushed-forward shoulders
        t = smax(t, -ellipsoid(p - v(0.0, 9.0, 11.0), v(6.0, 9.0, 4.5)), 3.0);
        let torso = t;
        // strain: folds pulled from the armholes to the one closed button
        let bt = v(0.8, 2.5, 7.4);
        let d2 = (q - v(0.8, bt.y, bt.z)).truncate();
        let ang = d2.y.atan2(d2.x);
        let pull = ridge(ang * 5.5 + noise(p * 0.1) * 1.2) * smoothstep(1.0, 5.0, d2.length()) * smoothstep(17.0, 7.0, d2.length()) * smoothstep(0.0, 4.0, p.z);
        t -= pull * 1.6;
        let back = ridge(p.y * 0.55 + noise(p * 0.12) * 1.8) * smoothstep(-4.0, -10.0, p.z) * bump1(p.y - 12.0, 9.0);
        t -= back * 0.8;
        // sweater under the coat
        let mut shirt = torso + 0.9;
        let nn = p - n - v(0.0, 0.2, 0.6);
        let nq = rot_x(nn, 0.32);
        let rr = vec2(nq.x / 1.04, nq.z).length();
        let rib = (nq.x.atan2(nq.z) * 34.0).sin() * 0.09;
        shirt = smin(shirt, vec2(rr - 7.35, (nq.y - 0.4).max(0.0) * 0.8 + (nq.y + 1.2).min(0.0) * 0.5).length() - 1.0 + rib, 0.9);
        // coat front: open at the neck, edges overlapping below the button
        let open = 0.4 + 5.4 * smoothstep(4.0, 21.0, p.y).powf(0.9);
        let x = p.x - 0.8;
        let vcut = if p.z > -1.0 { (open - x.abs()).min(p.y - 3.4) } else { -9.0 };
        let mut coat = smax(t, vcut, 0.5);
        if p.z > 0.0 && p.y < 4.5 {
            let lap = smoothstep(-0.05, 0.35, x);
            coat -= 0.45 * lap;
        }
        // welt of the front edge
        let edge = (x.abs() - open).abs();
        if p.z > 0.0 && p.y > 2.0 {
            coat -= 0.30 * bump1(edge - 0.5, 0.8);
        }
        let mut arms = [0.0; 2];
        let mut seam = 9.0f32;
        for s in 0..2 {
            let a = self.sleeve(p, s, [6.7, 5.4, 5.5, 4.3], 7.5);
            arms[s] = a;
            // armhole seam, pulled tight
            let sg = if s == 0 { 1.0 } else { -1.0 };
            let hole = plane(p, v(sg * 14.6, 15.5, -1.5), v(sg * 0.94, 0.10, 0.22));
            seam = seam.min(hole.abs() + (p.y - 0.0).min(0.0).abs());
            coat = smin(coat, a, 2.2);
        }
        coat += 0.32 * bump1(seam, 0.32);
        // breast pocket flap
        let pk = p - v(-8.2, 6.8, 0.0);
        if p.z > 0.0 {
            let b = (pk.x.abs() - 3.4).max((pk.y + 0.12 * pk.x).abs() - 1.2);
            coat -= 0.38 * smoothstep(0.12, -0.12, b);
        }
        let col = {
            // one side of the collar has ridden up
            let up = smoothstep(-2.0, 6.0, -p.x);
            collar(p, n + v(0.3, -1.8, 0.2), 0.30, (8.6, 8.2), 3.0 + 1.0 * up, 5.0 - 0.6 * up, 3.4 - 0.9 * up, 40.0 + 45.0 * (1.0 - smoothstep(-2.0, 2.0, -p.x)), 0.55)
        };
        let button = {
            let b = |c: Vec3| {
                let q = p - c;
                let r = vec2(q.x, q.y).length();
                smax(vec2((r - 0.85).max(0.0), q.z).length() - 0.24, -(sphere(q - v(0.0, 0.0, 1.0), 0.95)), 0.1)
            };
            b(v(1.9, 2.3, 8.35)).min(b(v(1.8, -4.2, 8.6)))
        };
        let c2 = smin(coat, col, 0.35);
        let d = c2.min(shirt).min(button);
        Ev { d, coat: c2, shirt, button, collar: col, torso, arms, seam }
    }

    fn inspector(&self, p: Vec3) -> Ev {
        let q = mirror(p);
        let n = self.neck;
        let mut t = ellipsoid(p - v(0.0, 6.0, -3.6), v(11.2, 15.5, 7.8));
        t = smin(t, ellipsoid(p - v(0.0, -13.0, -3.0), v(11.0, 14.0, 8.6)), 4.0);
        t = smin(t, ellipsoid(q - v(4.6, 5.0, 2.2), v(4.4, 5.0, 3.0)), 3.0);
        // a straight, slightly padded shoulder line
        t = smin(t, cone(q, v(3.4, 21.5, -3.4), v(12.6, 20.0, -3.4), 3.6, 4.4), 2.6);
        t = smax(t, plane(q, v(9.0, 25.0, -3.0), v(0.20, 0.97, 0.0)), 1.0);
        let torso = t;
        t -= 0.30 * ridge(p.y * 0.5 + q.x * 0.35 + noise(p * 0.1) * 1.5) * bump1(p.y + 2.0, 6.0) * smoothstep(3.0, 8.0, q.x);
        let mut shirt = torso + 0.55;
        // blouse front placket
        shirt -= 0.16 * smoothstep(1.0, 0.8, (p.x - 0.3).abs()) * smoothstep(0.0, 1.0, p.z);
        let bcol = collar(p, n + v(0.0, -0.9, 0.2), 0.18, (5.0, 4.9), 2.4, 3.2, 1.9, 9.0, 0.36);
        shirt = smin(shirt, bcol, 0.15);
        // lapels
        let open = 0.15 + 5.2 * smoothstep(0.0, 24.0, p.y).powf(0.95);
        let x = p.x + 0.3;
        let vcut = if p.z > -2.0 { (open - x.abs()).min(p.y - 1.0) } else { -9.0 };
        let mut coat = smax(t, vcut, 0.35);
        if p.z > -1.0 {
            let out = x.abs() - open;
            let wide = 3.9 * smoothstep(1.0, 15.5, p.y) + 0.3;
            let mut lap = smoothstep(0.10, -0.10, out - wide) * smoothstep(0.6, 1.4, p.y);
            // notch
            let nt = (p.y - 15.6 + out * 0.32).abs() - 0.30 - 0.22 * (out - 1.4).max(0.0);
            if out > 1.3 {
                lap *= smoothstep(-0.12, 0.12, nt);
            }
            coat -= 0.52 * lap;
            if p.y < 1.5 {
                coat -= 0.35 * smoothstep(0.05, -0.25, x) * smoothstep(3.5, 3.0, x.abs());
            }
        }
        let mut arms = [0.0; 2];
        let mut seam = 9.0f32;
        for s in 0..2 {
            let a = self.sleeve(p, s, [4.7, 3.9, 3.9, 3.1], 2.4);
            arms[s] = a;
            let sg = if s == 0 { 1.0 } else { -1.0 };
            let hole = plane(p, v(sg * 11.9, 18.5, -3.0), v(sg * 0.97, 0.02, 0.16));
            seam = seam.min(hole.abs() + (p.y - 6.0).min(0.0).abs());
            coat = smin(coat, a, 1.8);
            // blouse cuff
            let [_, el, wr] = self.arm[s];
            let f = (wr - el).normalize();
            let k = cone(p, wr - f * 5.0, wr - f * 0.7, 2.10, 2.78);
            let k = smax(k, (p - (wr - f * 0.7)).dot(f), 0.25);
            let k = smax(k, -cone(p, wr - f * 3.0, wr + f * 2.0, 1.95, 2.0), 0.15);
            shirt = shirt.min(k);
        }
        coat += 0.20 * bump1(seam, 0.25);
        let col = collar(p, n + v(0.0, -2.6, -0.2), 0.16, (6.6, 6.0), 2.6, 3.6, 2.6, 62.0, 0.38);
        let button = {
            let q = p - self.btn;
            let r = vec2(q.x, q.y).length();
            vec2((r - 0.75).max(0.0), q.z).length() - 0.22
        };
        let c2 = smin(coat, col, 0.4);
        let d = c2.min(shirt).min(button);
        Ev { d, coat: c2, shirt, button, collar: col, torso, arms, seam }
    }

    pub fn build(&self, cell: f32) -> Mesh {
        let big = self.who == Who::Prisoner;
        let hi = v(38.0, 34.0, 36.0);
        let lo = v(-38.0, -16.0, -24.0);
        let f = |p: Vec3| self.eval(p).d.max(-14.0 - p.y);
        let mut m = extract(f, lo, hi, cell);
        m.bake_ao(f, 5.0);
        let evs: Vec<Ev> = par_map(m.v.len(), |i| Some(self.eval(m.v[i].pos))).into_iter().map(|e| e.unwrap()).collect();
        let tool = |p: Vec3, _: Vec3| {
            let e = self.eval(p);
            let g = if e.button < 0.1 { 3 } else if e.shirt < e.coat { 1 } else if e.collar < 0.3 { 2 } else { 0 };
            let s = if big { 1.9 } else { 1.6 };
            Tool { size: [s, s * 0.7, s * 0.8, 0.3][g], cut: if g == 1 && e.arms[0].min(e.arms[1]) < 1.5 { 0.0 } else { [0.62, 0.35, 0.55, 0.0][g] }, dir: v(0.2, -1.0, 0.3), stretch: 1.6, tilt: 0.05, scoop: 0.04, group: g as u8 }
        };
        carve(&mut m, tool, 77 + big as u32);
        m.bake_wear(2.6);
        for (vt, e) in m.v.iter_mut().zip(&evs) {
            let p = vt.pos;
            vt.mat = 3;
            vt.rough = 0.95;
            let n = noise(p * 0.22);
            let coat = if big { v(0.265, 0.165, 0.070) } else { v(0.050, 0.060, 0.078) };
            let shirt = if big { v(0.235, 0.062, 0.035) } else { v(0.235, 0.265, 0.285) };
            let mut c = if e.shirt < e.coat { shirt } else { coat } * (1.0 + 0.16 * n);
            if e.shirt >= e.coat {
                // stitching beside the seams, and dust on the shoulders
                let st = bump1(e.seam - 0.75, 0.10) * smoothstep(-0.2, 0.3, (p.y * 5.0 + p.z * 3.0).sin());
                c = mix3(c, coat * if big { 2.1 } else { 2.6 }, st * 0.8);
                c *= mix(1.0, 0.55, bump1(e.seam, 0.22));
                if big {
                    let grime = smoothstep(0.0, 0.5, noise(p * 0.35 + Vec3::splat(6.0)));
                    c = mix3(c, v(0.11, 0.075, 0.045), grime * 0.35);
                }
            }
            if e.button < 0.06 {
                vt.mat = 11;
                vt.rough = 0.35;
                c = if big { v(0.07, 0.045, 0.03) } else { v(0.03, 0.03, 0.035) };
            }
            vt.col = c;
        }
        self.weights(&mut m, &evs);
        m
    }

    fn weights(&self, m: &mut Mesh, evs: &[Ev]) {
        for (vt, e) in m.v.iter_mut().zip(evs) {
            let p = vt.pos;
            let s = if p.x > 0.0 { 0 } else { 1 };
            let [sh, el, wr] = self.arm[s];
            let (u, f) = ((el - sh).normalize(), (wr - el).normalize());
            let isarm = smoothstep(-2.5, 2.5, e.torso - e.arms[s]);
            let up = isarm * smoothstep(-3.0, 6.0, (p - sh).dot(u));
            let mid = (f - (-u)).normalize();
            let fore = smoothstep(-3.0, 3.0, (p - el).dot(mid));
            let ax = p.x.abs();
            let cl = (1.0 - up) * smoothstep(3.0, 12.0, ax) * smoothstep(2.0, 12.0, p.y);
            let body = 1.0 - up - cl;
            let ch = smoothstep(-8.0, 6.0, p.y);
            let mut w = [(UARM + s, up * (1.0 - fore)), (FARM + s, up * fore), (CLAV + s, cl), (CHEST, body * ch), (SPINE, body * (1.0 - ch))];
            w.sort_by(|a, b| b.1.total_cmp(&a.1));
            let t: f32 = w[..4].iter().map(|x| x.1).sum::<f32>().max(1e-5);
            for k in 0..4 {
                vt.bone[k] = w[k].0 as u8;
                vt.wgt[k] = w[k].1 / t;
            }
        }
    }
}

fn bump1(x: f32, w: f32) -> f32 {
    (-(x / w) * (x / w)).exp()
}
/// Cloth fold profile: broad rounded crests with tight valleys, -0.5..0.5.
fn ridge(x: f32) -> f32 {
    let s = (x * 0.5).sin().abs();
    s.powf(0.7) - 0.65
}
