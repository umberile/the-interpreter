//! The room and everything in it. Room space: cm, y up, z towards the interpreter's chair,
//! x = 0 in the middle of the table. Built with the same chisel as the people.
use crate::mesh::*;
use crate::sdf::*;
use glam::{Mat3, Mat4, Vec3, vec2, vec3};

pub const TOP: f32 = 76.0;
/// Where the bulb hangs.
pub const BULB: Vec3 = vec3(0.0, 126.0, -40.0);

fn solid(f: impl Fn(Vec3) -> f32 + Sync, lo: Vec3, hi: Vec3, cell: f32, tool: Tool, ao: f32, seed: u32) -> Mesh {
    let mut m = extract(&f, lo, hi, cell);
    m.bake_ao(&f, ao);
    if tool.cut > 0.0 {
        carve(&mut m, |_, _| tool, seed);
    }
    m.bake_wear(0.9 / cell);
    m
}
fn chisel(size: f32, cut: f32, dir: Vec3, stretch: f32) -> Tool {
    Tool { size, cut, dir, stretch, tilt: 0.035, scoop: 0.04, group: 0 }
}
fn mat(m: Mesh, id: u8, rough: f32, col: impl Fn(Vec3) -> Vec3) -> Mesh {
    m.paint(|v| {
        v.mat = id;
        v.rough = rough;
        v.col = col(v.pos);
    })
}
fn at(m: Mesh, t: Mat4) -> Mesh {
    m.map(|p| t.transform_point3(p))
}
fn quad(o: Vec3, u: Vec3, w: Vec3) -> Mesh {
    sheet(o, u, w, 1, 1)
}

fn table() -> Mesh {
    let hx = 47.0;
    let (z0, z1) = (-104.0, 48.0);
    let c = v(0.0, TOP - 2.0, (z0 + z1) * 0.5);
    let f = |p: Vec3| {
        let q = p - c;
        let mut d = rbox(q, v(hx, 2.0, (z1 - z0) * 0.5), 0.55);
        d = d.min(rbox(q - v(0.0, -6.0, 0.0), v(hx - 5.0, 5.0, (z1 - z0) * 0.5 - 5.0), 0.3));
        // edges knocked about
        d + 0.12 * noise(p * v(0.4, 0.8, 0.4)).max(0.0)
    };
    let lo = v(-hx - 2.0, TOP - 14.0, z0 - 2.0);
    let hi = v(hx + 2.0, TOP + 2.0, z1 + 2.0);
    let m = solid(f, lo, hi, 1.1, Tool::default(), 6.0, 1);
    mat(m, 6, 0.5, |_| v(0.215, 0.105, 0.050))
}

fn walls() -> Vec<Mesh> {
    let (x, z, h) = (152.0, -226.0, 270.0);
    let paint = |p: Vec3| {
        let line = 116.0 + 0.5 * noise(p * 0.05);
        let lo = v(0.085, 0.125, 0.105);
        let hi = v(0.235, 0.255, 0.205);
        let t = smoothstep(-0.4, 0.4, p.y - line);
        let band = smoothstep(1.9, 1.3, (p.y - line - 1.2).abs());
        mix3(mix3(lo, hi, t), v(0.05, 0.055, 0.045), band * 0.8)
    };
    let mk = |o, u, w| {
        let m = sheet(o, u, w, 60, 120);
        mat(m, 7, 0.85, paint)
    };
    let back = mk(v(-x, 0.0, z), v(2.0 * x, 0.0, 0.0), v(0.0, h, 0.0));
    let left = mk(v(-x, 0.0, 200.0), v(0.0, 0.0, z - 200.0), v(0.0, h, 0.0));
    let right = mk(v(x, 0.0, z), v(0.0, 0.0, 200.0 - z), v(0.0, h, 0.0));
    let floor = mat(quad(v(-x, 0.0, 200.0), v(2.0 * x, 0.0, 0.0), v(0.0, 0.0, z - 200.0)), 7, 0.6, |_| v(0.05, 0.045, 0.04));
    vec![back, left, right, floor]
}

/// Door in the back wall with a pane of frosted wire glass; the corridor light behind it is cold.
fn door() -> (Mesh, Mesh) {
    let c = v(-39.0, 103.0, -225.0);
    let win = v(0.0, 43.0, 0.0);
    let f = |p: Vec3| {
        let q = p - c;
        let slab = rbox(q, v(41.0, 103.0, 2.2), 0.5);
        let hole = rbox(q - win, v(17.0, 24.0, 6.0), 0.4);
        let mut d = smax(slab, -hole, 0.5);
        // recessed panel below
        d = smax(d, -rbox(q - v(0.0, -30.0, 2.8), v(29.0, 34.0, 1.6), 0.4), 0.5);
        d = d.min(rbox(q - v(0.0, -30.0, 1.0), v(25.0, 30.0, 1.4), 0.8));
        // frame
        let fr = smax(rbox(q - v(0.0, 2.0, -0.5), v(49.0, 108.0, 3.6), 0.8), -rbox(q, v(42.0, 104.5, 9.0), 0.3), 0.4);
        d = d.min(fr);
        // window bead and one glazing bar
        let bead = smax(rbox(q - win, v(18.6, 25.6, 3.0), 0.5), -rbox(q - win, v(16.4, 23.4, 8.0), 0.3), 0.3);
        d = d.min(bead);
        d = d.min(rbox(q - win, v(17.0, 0.9, 1.4), 0.3)).min(rbox(q - win, v(0.9, 24.0, 1.4), 0.3));
        // handle
        let k = q - v(33.0, -4.0, 4.5);
        d = d.min(rbox(k + v(0.0, 0.0, 1.6), v(2.0, 7.0, 0.6), 0.4));
        d.min(capsule(k, v(0.0, 2.0, 0.5), v(-8.0, 1.6, 1.0), 0.9))
    };
    let m = solid(f, c - v(52.0, 100.0, 6.0), c + v(52.0, 113.0, 9.0), 0.85, chisel(5.0, 0.5, Vec3::Y, 3.0), 8.0, 3);
    let m = mat(m, 15, 0.6, |p| {
        let q = p - c;
        if q.x > 22.0 && (q.y + 3.0).abs() < 10.0 && q.z > 2.3 {
            v(0.28, 0.24, 0.17)
        } else {
            v(0.105, 0.120, 0.090) * (1.0 + 0.15 * noise(p * 0.08))
        }
    });
    let pane = mat(quad(c + win + v(-17.0, -24.0, -1.0), v(34.0, 0.0, 0.0), v(0.0, 48.0, 0.0)), 13, 0.4, |_| Vec3::ONE);
    (m, pane)
}

fn clock() -> (Mesh, Mesh) {
    let c = v(47.0, 143.0, -224.5);
    let f = |p: Vec3| {
        let q = p - c;
        let r = vec2(q.x, q.y).length();
        let ring = vec2(r - 13.2, (q.z - 1.5) * 0.8).length() - 1.5;
        ring.min((r - 13.0).max(q.z.abs() - 1.4))
    };
    let m = solid(f, c - v(17.0, 17.0, 4.0), c + v(17.0, 17.0, 6.0), 0.4, chisel(1.6, 0.7, v(1.0, 0.3, 0.0), 1.6), 3.0, 4);
    let m = mat(m, 15, 0.45, |_| v(0.055, 0.050, 0.045));
    // the face is drawn into the decal sheet, left half
    let face = quad(c + v(-12.0, -12.0, 1.9), v(24.0, 0.0, 0.0), v(0.0, 24.0, 0.0));
    let mut k = Mesh::default();
    let mid = c + v(0.0, 0.0, 1.9);
    let n = 48;
    let mut vt = face.v[0];
    vt.mat = 12;
    vt.rough = 0.5;
    vt.nrm = Vec3::Z;
    vt.pos = mid;
    vt.col = v(0.25, 0.5, 0.0);
    k.v.push(vt);
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        vt.pos = mid + v(a.cos(), a.sin(), 0.0) * 12.6;
        vt.col = v(0.25 + a.cos() * 0.245, 0.5 - a.sin() * 0.49, 0.0);
        k.v.push(vt);
        k.idx.extend([0, 1 + i as u32, 1 + (i as u32 + 1) % n as u32]);
    }
    (m, k)
}

fn lamp() -> (Vec<Mesh>, Mesh) {
    let b = v(BULB.x + 13.0, TOP, BULB.z - 15.0);
    let base = {
        let f = |p: Vec3| {
            let q = p - b;
            let mut d = cyl_y(q - v(0.0, 1.0, 0.0), 8.2, 1.3, 0.6);
            d = smin(d, cyl_y(q - v(0.0, 3.0, 0.0), 3.4, 1.6, 0.8), 1.6);
            d.min(cyl_y(q - v(4.6, 2.8, 2.6), 0.9, 0.9, 0.25))
        };
        solid(f, b - v(11.0, 1.5, 11.0), b + v(11.0, 8.0, 11.0), 0.3, chisel(1.7, 0.8, v(1.0, 0.0, 0.3), 1.5), 3.0, 5)
    };
    let enamel = v(0.050, 0.085, 0.068);
    let base = mat(base, 15, 0.38, |_| enamel);
    let head = BULB + v(0.0, 8.5, 0.0);
    let neck = tube(&[(b + v(0.0, 3.5, 0.0), 0.75), (b + v(0.6, 22.0, -0.5), 0.72), (b + v(0.2, 43.0, 0.0), 0.72), (b + v(-3.0, 57.0, 3.5), 0.72), (head + v(4.5, 5.5, -5.0), 0.72), (head + v(0.6, 3.6, -0.6), 0.75), (head, 0.8)], 14, 14, false);
    let neck = mat(neck, 5, 0.38, |_| v(0.36, 0.30, 0.20));
    // rings of the flexible neck are left to the light; the shade is a shallow enamel dish
    let shade = {
        let f = |p: Vec3| {
            let q = p - BULB;
            let r = vec2(q.x, q.z).length();
            // wall of the dish: straight cone with a rolled rim
            let (a, bb) = (vec2(3.4, 7.4), vec2(14.2, 0.6));
            let u = vec2(r, q.y);
            let (pa, ba) = (u - a, bb - a);
            let mut d = (pa - ba * clamp01(pa.dot(ba) / ba.length_squared())).length() - 0.30;
            d = smin(d, (u - vec2(14.3, 0.5)).length() - 0.52, 0.2);
            smin(d, cyl_y(q - v(0.0, 8.6, 0.0), 3.3, 1.9, 0.7), 0.6)
        };
        let mut m = solid(f, BULB - v(17.0, 2.0, 17.0), BULB + v(17.0, 13.0, 17.0), 0.28, chisel(2.0, 0.55, v(0.0, 1.0, 0.1), 1.8), 1.0, 6);
        m.v.iter_mut().for_each(|v| v.ao = v.ao.max(0.6));
        mat(m, 15, 0.34, |p| {
            let q = p - BULB;
            let r = vec2(q.x, q.z).length();
            // white inside, green outside
            let line = 7.4 - (r - 3.4) * 0.63;
            if q.y < line && r > 1.0 && q.y > -0.1 { v(0.75, 0.70, 0.60) } else { enamel }
        })
    };
    let bulb = mat(ball(2.5, 20).map(|p| BULB + v(0.0, 1.6, 0.0) + p * v(1.0, 1.2, 1.0)), 9, 0.3, |_| v(1.0, 0.92, 0.78));
    (vec![base, neck, shade], bulb)
}

/// Open-reel recorder with a sloping deck, facing the interpreter's side of the table.
fn recorder() -> (Vec<Mesh>, Vec<Mesh>) {
    let place = rec_place();
    let slope = deg(27.0);
    let dk = v(0.0, 11.6, 0.0);
    let deck = move |p: Vec3| {
        let q = rot_x(p - dk, -slope);
        v(q.x, -q.z, q.y)
    };
    let undeck = Mat4::from_translation(dk) * Mat4::from_rotation_x(slope) * Mat4::from_mat3(Mat3::from_cols(v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), v(0.0, 1.0, 0.0)));
    let (hx, hz) = (15.5, 12.0);
    let f = move |p: Vec3| {
        let q = deck(p);
        let mut d = rbox(p - v(0.0, 9.0, 0.0), v(hx, 9.0, hz), 1.0);
        d = smax(d, q.z, 0.5);
        // metal deck plate, let in
        d = smax(d, -rbox(q - v(0.0, 0.0, 0.2), v(hx - 1.4, 11.2, 0.55), 0.3), 0.2);
        // groove where the lid clips on
        d = smax(d, -((p.y - 4.6).abs() - 0.16).max(-d - 0.35), 0.15);
        // speaker slots in the front board
        let s = p - v(-4.0, 2.6, hz);
        if s.x.abs() < 8.0 && s.y.abs() < 1.4 {
            d = smax(d, -((((s.x * 1.6).rem_euclid(1.6) - 0.8).abs() - 0.3) / 1.6).max(-d - 0.6), 0.1);
        }
        d
    };
    let m = solid(f, v(-17.0, -1.0, -14.0), v(17.0, 20.0, 14.0), 0.26, chisel(1.8, 0.6, v(1.0, 0.1, 0.0), 1.8), 3.0, 7);
    let case = mat(m, 11, 0.55, move |p| {
        let q = deck(p);
        if q.z > -0.62 && q.x.abs() < hx - 1.35 && q.y.abs() < 11.1 { v(0.155, 0.150, 0.130) } else { v(0.060, 0.044, 0.036) }
    });
    let reel = |cx: f32, pack: f32, turn: f32| {
        let f = move |p: Vec3| {
            let r = vec2(p.x, p.y).length();
            let a = p.y.atan2(p.x) + turn;
            let mut disc = (r - 5.9).max((p.z - 1.25).abs() - 0.13);
            // three openings between the spokes
            let k = ((a / std::f32::consts::TAU * 3.0).rem_euclid(1.0) - 0.5).abs();
            let hole = (0.62 - (r - 2.6)).max(r - 5.0).max((k - 0.30) * r * 1.6);
            disc = smax(disc, -hole, 0.15);
            let low = (r - 5.9).max((p.z - 0.25).abs() - 0.10);
            let hub = (r - 1.9).max((p.z - 0.8).abs() - 0.85);
            let tape = (r - pack).max((p.z - 0.75).abs() - 0.38);
            disc.min(low).min(hub).min(tape)
        };
        let m = solid(f, v(-6.4, -6.4, -0.6), v(6.4, 6.4, 2.2), 0.17, Tool::default(), 1.2, 8);
        let m = mat(m, 5, 0.32, move |p| {
            let r = vec2(p.x, p.y).length();
            if r > 1.95 && r < pack + 0.1 && p.z > 0.38 && p.z < 1.13 { v(0.075, 0.032, 0.018) } else { v(0.36, 0.34, 0.29) }
        });
        let m = m.paint(|v| if v.col.x < 0.2 { v.mat = 11 });
        at(m, undeck * Mat4::from_translation(v(cx, 2.9, -0.3)))
    };
    let r0 = reel(-7.0, 5.1, 0.35);
    let r1 = reel(7.0, 3.4, 1.4);
    // head cover, keys, knobs
    let g = move |p: Vec3| {
        let q = deck(p) + v(0.0, 0.0, 0.3);
        let mut d = rbox(q - v(0.0, -5.6, 0.8), v(4.2, 1.7, 1.1), 0.45);
        for i in 0..5 {
            let x = -5.2 + i as f32 * 2.6;
            // the record key is down
            let h = if i == 1 { 0.15 } else { 0.55 };
            d = d.min(rbox(q - v(x, -9.1, h), v(1.1, 1.15, 0.7), 0.25));
        }
        for x in [-11.2f32, 11.2] {
            let k = q - v(x, -8.6, 0.7);
            let a = k.y.atan2(k.x);
            d = d.min((vec2(k.x, k.y).length() - 1.55 - 0.08 * (a * 14.0).cos()).max(k.z.abs() - 0.8));
        }
        d = d.min((deck(p) - v(11.2, -4.9, 0.0)).length() - 1.15);
        d
    };
    let bits = solid(g, v(-14.0, 3.0, -4.0), v(14.0, 14.0, 13.5), 0.16, Tool::default(), 1.2, 9);
    let bits = mat(bits, 11, 0.40, move |p| {
        let q = deck(p) + v(0.0, 0.0, 0.3);
        if q.y < -7.5 && (q.x + 2.6).abs() < 1.3 {
            v(0.33, 0.035, 0.025)
        } else if q.y < -7.5 && q.x.abs() < 8.0 {
            v(0.34, 0.31, 0.25)
        } else if q.x > 9.0 && q.y > -7.0 {
            v(0.40, 0.37, 0.30)
        } else {
            v(0.055, 0.050, 0.045)
        }
    });
    // tape threaded from reel to reel
    let mut tape = Mesh::default();
    let path = [vec2(-10.6, -0.6), vec2(-9.4, -4.4), vec2(-4.4, -5.6), vec2(4.4, -5.6), vec2(9.0, -4.0), vec2(10.0, 1.4)];
    for w in path.windows(2) {
        tape.append(&quad(v(w[0].x, w[0].y, 0.05), (w[1] - w[0]).extend(0.0), v(0.0, 0.0, 0.65)));
    }
    let tape = at(mat(tape, 11, 0.3, |_| v(0.12, 0.05, 0.025)), undeck);
    let led = at(mat(ball(0.72, 14), 10, 0.2, |_| v(1.0, 0.055, 0.02)), undeck * Mat4::from_translation(v(11.2, -4.9, 0.85)));
    let all = |v: Vec<Mesh>| v.into_iter().map(|m| at(m, place)).collect::<Vec<_>>();
    (all(vec![case, r0, r1, bits, tape]), all(vec![led]))
}
fn rec_place() -> Mat4 {
    Mat4::from_translation(v(3.0, TOP, -48.0)) * Mat4::from_rotation_y(deg(9.0)) * Mat4::from_scale(Vec3::splat(0.74))
}
/// Position of the red light in room space.
pub fn led_pos() -> Vec3 {
    recorder_led()
}
fn recorder_led() -> Vec3 {
    let place = rec_place();
    let undeck = Mat4::from_translation(v(0.0, 11.6, 0.0)) * Mat4::from_rotation_x(deg(27.0)) * Mat4::from_mat3(Mat3::from_cols(v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), v(0.0, 1.0, 0.0)));
    (place * undeck).transform_point3(v(11.2, -4.9, 1.4))
}

/// Faceted tumbler, half full.
fn tumbler(c: Vec3) -> Vec<Mesh> {
    let facet = |m: Mesh| {
        m.map(move |p| {
            let a = p.z.atan2(p.x);
            let k = std::f32::consts::TAU / 12.0;
            let s = (a.rem_euclid(k) - k * 0.5).cos();
            let t = smoothstep(9.2, 8.4, p.y) * smoothstep(0.2, 0.8, p.y);
            c + v(p.x * mix(1.0, 0.985 / s, t), p.y, p.z * mix(1.0, 0.985 / s, t))
        })
    };
    let glass = |m: Mesh, refr: f32, tint: f32, sp: f32| mat(m, 20, 0.05, |_| v(refr, tint, sp));
    let outer = lathe(&[(0.01, 0.0), (2.7, 0.0), (2.9, 0.3), (3.55, 9.0), (3.6, 10.4), (3.45, 10.55)], 96);
    let inner = lathe(&[(3.4, 10.5), (3.35, 9.0), (2.75, 1.1), (0.01, 1.0)], 96);
    let water = lathe(&[(0.01, 6.2), (3.02, 6.2)], 96);
    // full of water it is a thick lens, above the line only two thin walls
    let wall = mat(facet(outer), 20, 0.05, move |p| {
        let wet = smoothstep(6.3, 6.1, p.y - c.y);
        v(mix(0.30, 1.0, wet), mix(0.10, 0.45, wet), 1.0)
    });
    vec![glass(facet(inner), 0.25, 0.10, 0.6), wall, glass(water.map(|p| c + p), 0.35, 1.0, 0.9)]
}

/// Manila folder with loose sheets, and a photograph lying half out of it.
fn papers() -> Vec<Mesh> {
    let f = Mat4::from_translation(v(25.0, TOP, -30.0)) * Mat4::from_rotation_y(deg(-30.0));
    let sheet_at = |w: f32, d: f32, y: f32, curl: f32, rot: f32, dx: f32, dz: f32| {
        let m = sheet(v(-w * 0.5, 0.0, d * 0.5), v(w, 0.0, 0.0), v(0.0, 0.0, -d), 24, 32);
        let r = Mat4::from_translation(v(dx, 0.0, dz)) * Mat4::from_rotation_y(deg(rot));
        m.map(|p| {
            let e = ((p.x / w * 2.0).abs().powi(4) + (p.z / d * 2.0).abs().powi(4)) * 0.5;
            r.transform_point3(p + v(0.0, y + curl * e + 0.10 * noise(p * 0.12 + v(dx, y, 0.0)), 0.0))
        })
    };
    // each leaf gets a thin edge by doubling it slightly lower
    let leaf = |w, d, y, curl, rot, dx, dz, c: Vec3| {
        let mut m = mat(sheet_at(w, d, y - 0.12, curl, rot, dx, dz), 8, 0.9, move |_| c * 0.45);
        m.append(&mat(sheet_at(w - 0.12, d - 0.12, y, curl, rot, dx, dz), 8, 0.9, move |_| c));
        at(m, f)
    };
    let manila = v(0.40, 0.255, 0.120);
    let white = v(0.60, 0.555, 0.46);
    let mut out = vec![
        leaf(24.5, 32.0, 0.35, 0.25, 0.0, 0.0, 0.0, manila * 0.8),
        leaf(21.0, 29.5, 0.75, 0.35, 2.5, -0.6, 0.6, white),
        leaf(21.0, 29.5, 1.0, 0.5, -1.5, 0.4, -0.4, white * 1.02),
    ];
    // photograph: border as paper, picture as decal (right half of the sheet)
    let ph = Mat4::from_translation(v(5.0, TOP + 0.45, -24.5)) * Mat4::from_rotation_y(deg(12.0)) * Mat4::from_rotation_z(deg(1.0));
    let (w, d) = (14.0, 10.0);
    let bend = |p: Vec3| p + v(0.0, 0.5 * (p.x / w * 2.0).powi(2) + 0.15 * (p.z / d * 2.0).powi(2), 0.0);
    let border = sheet(v(-w * 0.5, 0.0, d * 0.5), v(w, 0.0, 0.0), v(0.0, 0.0, -d), 16, 12).map(bend);
    out.push(at(mat(border, 8, 0.6, |_| v(0.62, 0.57, 0.47)), ph));
    let (iw, id) = (w - 1.4, d - 1.4);
    let mut pic = sheet(v(-iw * 0.5, 0.0, id * 0.5), v(iw, 0.0, 0.0), v(0.0, 0.0, -id), 16, 12);
    for vt in &mut pic.v {
        vt.col = v(0.5 + 0.5 * (vt.pos.x / iw + 0.5).clamp(0.003, 0.997), (vt.pos.z / id + 0.5).clamp(0.003, 0.997), 0.0);
        vt.mat = 12;
        vt.rough = 0.35;
    }
    out.push(at(pic.map(|p| bend(p) + v(0.0, 0.04, 0.0)), ph));
    out
}

/// The interpreter's own notebook, open, only its far corner in view.
fn notebook() -> Mesh {
    let t = Mat4::from_translation(v(-24.0, TOP, 12.0)) * Mat4::from_rotation_y(deg(13.0));
    let page = |s: f32, y: f32, k: f32| {
        let m = sheet(v(0.0, 0.0, 11.0), v(15.0, 0.0, 0.0), v(0.0, 0.0, -22.0), 30, 40);
        let m = m.map(|p| v(p.x * s, y + 1.5 * (p.x / 15.0 * 3.4).min(1.0).sin().max(0.0) * k + 0.25 * noise(p * 0.2), p.z));
        let mut m = m;
        if s < 0.0 {
            m.idx.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            m.normals();
        }
        // faint ruled lines, no writing
        mat(m, 8, 0.9, |p| {
            let l = ((p.z - 1.0) / 1.15).rem_euclid(1.0);
            mix3(v(0.56, 0.51, 0.41), v(0.30, 0.34, 0.38), if (l - 0.5).abs() < 0.06 && p.z > -8.5 { 0.7 } else { 0.0 })
        })
    };
    let mut m = page(1.0, 0.8, 1.0);
    m.append(&page(-1.0, 0.8, 1.0));
    for i in 1..5 {
        let e = i as f32 * 0.10;
        for s in [1.0, -1.0] {
            let p = page(s, 0.8 - e * 1.3, 1.0 - e * 0.4).map(|q| q * v(1.0 + e * 0.02, 1.0, 1.0 + e * 0.012));
            m.append(&p.paint(|v| v.col *= 0.7));
        }
    }
    let mut cover = extract(|p| rbox(p, v(15.8, 0.25, 11.6), 0.2), v(-17.0, -1.0, -13.0), v(17.0, 1.0, 13.0), 0.3);
    cover = mat(cover, 11, 0.6, |_| v(0.05, 0.02, 0.018));
    m.append(&cover.map(|p| p + v(0.0, 0.3, 0.0)));
    at(m, t)
}

/// Pencil in hand space terms: along +z from the point, 0 at the tip.
pub fn pencil() -> Mesh {
    let l = 16.5;
    let f = move |p: Vec3| {
        let a = p.y.atan2(p.x);
        let k = std::f32::consts::TAU / 6.0;
        let s = (a.rem_euclid(k) - k * 0.5).cos();
        let r = vec2(p.x, p.y).length() * s;
        let taper = 0.05 + (p.z * 0.17).min(0.33);
        (r - taper).max(-p.z).max(p.z - l) * 0.9
    };
    let m = extract(f, v(-0.8, -0.8, -0.3), v(0.8, 0.8, l + 0.4), 0.09);
    mat(m, 11, 0.4, move |p| {
        if p.z < 0.55 {
            v(0.03, 0.03, 0.035)
        } else if p.z < 2.35 {
            v(0.52, 0.34, 0.18)
        } else if p.z > l - 0.5 {
            v(0.30, 0.18, 0.10)
        } else {
            v(0.50, 0.085, 0.040)
        }
    })
}

/// Half-moon reading glasses in head space, sitting low on the nose. Returns frame and lenses.
pub fn glasses(eye: Vec3, nose: Vec3, ear: Vec3, side: impl Fn(f32, f32) -> f32) -> (Mesh, Mesh) {
    let mut fr = Mesh::default();
    let mut le = Mesh::default();
    let cy = nose.y;
    for s in [1.0f32, -1.0] {
        let c = v(s * (eye.x + 0.22), cy, nose.z - 1.55);
        let (w, h) = (2.05, 1.12);
        // flat top, round below; wraps back slightly at the sides
        let rim: Vec<(Vec3, f32)> = (0..20)
            .map(|i| {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                let (x, y) = (a.cos(), a.sin());
                let y2 = if y > 0.0 { y.powf(0.8) * 0.52 } else { y };
                let x2 = x.signum() * x.abs().powf(0.75);
                let wrap = -0.05 * (x2 * w + s * 0.0).powi(2) - 0.18 * (x2 * s).max(0.0);
                (c + v(x2 * w, y2 * h, wrap - 0.16 * y2), 0.105)
            })
            .collect();
        fr.append(&tube(&rim, 8, 4, true));
        // lens as a fan
        let b = le.v.len() as u32;
        let mut push = |p: Vec3| {
            le.v.push(Vert { pos: p, nrm: Vec3::Z, col: v(0.05, 0.05, 0.8), ao: 1.0, wear: 0.5, rough: 0.05, mat: 20, wgt: [1.0, 0.0, 0.0, 0.0], ..Default::default() })
        };
        push(c + v(0.0, 0.0, 0.10));
        rim.iter().for_each(|r| push(r.0));
        for i in 0..20u32 {
            le.idx.extend([b, b + 1 + i, b + 1 + (i + 1) % 20]);
        }
        // temple back to the ear
        let hinge = c + v(s * w, 0.35, -0.42);
        // straight back along the temple, just clear of the skin, then hooked behind the ear
        let end = v(s * ear.x, ear.y + 0.9, ear.z);
        let mut path = vec![(hinge, 0.12)];
        for i in 1..=7 {
            let p = hinge.lerp(end, i as f32 / 7.0);
            let x = (hinge.x.abs() + 0.45 * (i as f32 * 0.8).min(1.0)).max(side(p.y, p.z) + 0.14);
            path.push((v(s * x, p.y, p.z), 0.105));
        }
        path.push((v(s * (ear.x + 0.1), ear.y - 0.6, ear.z - 1.6), 0.09));
        fr.append(&tube(&path, 8, 4, false));
    }
    let x = eye.x + 0.22 - 1.95;
    fr.append(&tube(&[(v(x, cy + 0.25, nose.z - 1.6), 0.11), (v(x * 0.62, cy + 0.55, nose.z - 0.55), 0.11), (v(0.0, cy + 0.72, nose.z + 0.05), 0.11), (v(-x * 0.62, cy + 0.55, nose.z - 0.55), 0.11), (v(-x, cy + 0.25, nose.z - 1.6), 0.11)], 8, 6, false));
    le.normals();
    (mat(fr, 5, 0.30, |_| v(0.30, 0.22, 0.12)), le)
}

/// name, casts shadow, is glass
pub const LIST: [(&str, bool, bool); 28] = [
    ("table", true, false),
    ("wall back", false, false),
    ("wall left", false, false),
    ("wall right", false, false),
    ("floor", false, false),
    ("door", false, false),
    ("pane", false, false),
    ("clock", false, false),
    ("clock face", false, false),
    ("lamp base", true, false),
    // the shade shapes the light analytically, so only the foot casts a shadow
    ("lamp neck", false, false),
    ("lamp shade", false, false),
    ("bulb", false, false),
    ("recorder", true, false),
    ("reel", true, false),
    ("reel", true, false),
    ("keys", true, false),
    ("tape", true, false),
    ("red light", false, false),
    ("folder", true, false),
    ("sheet", true, false),
    ("sheet", true, false),
    ("photo border", true, false),
    ("photo", false, false),
    ("notebook", true, false),
    ("tumbler inside", false, true),
    ("tumbler", false, true),
    ("water", false, true),
];

pub fn build(i: usize) -> Mesh {
    match i {
        0 => table(),
        1..=4 => walls().swap_remove(i - 1),
        5 => door().0,
        6 => door().1,
        7 => clock().0,
        8 => clock().1,
        9..=11 => lamp().0.swap_remove(i - 9),
        12 => lamp().1,
        13..=17 => recorder().0.swap_remove(i - 13),
        18 => recorder().1.swap_remove(0),
        19..=23 => papers().swap_remove(i - 19),
        24 => notebook(),
        _ => tumbler(v(-12.0, TOP + 0.05, -47.0)).swap_remove(i - 25),
    }
}
