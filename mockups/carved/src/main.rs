mod acting;
mod body;
mod cache;
mod face;
mod hand;
mod head;
mod mesh;
mod props;
mod render;
mod rig;
mod sdf;
mod text;

use cache::cached;
use glam::{Mat4, Vec3, vec2, vec3, vec4};
use head::Who;
use mesh::Mesh;
use render::*;
use rig::*;

const FONT: &[u8] = include_bytes!("../fonts/CourierPrime-Regular.ttf");
const WHO: [Who; 2] = [Who::Prisoner, Who::Inspector];

fn base(c: usize) -> usize {
    1 + c * BONES
}

/// Moves a mesh modelled in the space of bone `m` into bind space.
fn place(mut mesh: Mesh, m: Mat4) -> Mesh {
    for v in &mut mesh.v {
        v.pos = m.transform_point3(v.pos);
        v.nrm = m.transform_vector3(v.nrm).normalize();
    }
    for s in &mut mesh.morphs {
        for (d, n) in s {
            *d = m.transform_vector3(*d);
            *n = m.transform_vector3(*n);
        }
    }
    mesh
}

fn character(c: usize, b: &Build, q: f32) -> Vec<Part> {
    let who = b.who;
    let bind = b.pose(&b.bind());
    let bs = base(c) as u8;
    let ex = format!("{q}");
    let mut out = vec![];
    let part = |mut mesh: Mesh, weight_base: usize, cast: bool| {
        for v in &mut mesh.v {
            for k in &mut v.bone {
                *k += bs;
            }
        }
        Part { mesh, weight_base: weight_base as u32, cast, glass: false }
    };
    let wb = c * 64;
    // head
    let neck = bind[HEAD].inverse().transform_point3(b.neck);
    let head = cached(&format!("head{c}"), &["sdf", "mesh", "head", "face"], &format!("{ex}{neck}"), || head::Sculpt { who, neck }.build(0.105 * q));
    let local: Vec<Vec3> = head.v.iter().map(|v| v.pos).collect();
    let mut head = place(head, bind[HEAD]);
    for (v, l) in head.v.iter_mut().zip(&local) {
        let ax = b.head - b.neck;
        let s = (v.pos - b.neck).dot(ax) / ax.length_squared();
        let h = sdf::smoothstep(0.35, 1.0, s).max(sdf::smoothstep(-14.5, -11.5, l.y + 0.35 * l.z.max(0.0)));
        let ch = sdf::smoothstep(0.1, -0.5, s) * (1.0 - h);
        v.bone = [HEAD as u8, NECK as u8, CHEST as u8, 0];
        v.wgt = [h, 1.0 - h - ch, ch, 0.0];
    }
    out.push(part(head, wb, true));
    let coat = cached(&format!("coat{c}"), &["sdf", "mesh", "body", "rig"], &ex, || body::Body::new(b).build(0.32 * q));
    out.push(part(coat, 0, true));
    for up in [true, false] {
        let t = cached(&format!("teeth{c}{}", up as u8), &["sdf", "mesh", "head"], "", || head::teeth(who, up));
        out.push(part(if up { place(t, bind[HEAD]).bone(HEAD as u8) } else { t.bone(JAWB as u8) }, 0, false));
    }
    // eyes and lids
    let mk = head::marks(who);
    for s in 0..2 {
        let eye = mesh::ball(1.0, 40).paint(|v| {
            v.mat = 4;
            v.col = vec3(c as f32, 0.0, 0.0);
            // cornea stands proud of the ball
            let r = (v.pos.x * v.pos.x + v.pos.y * v.pos.y).sqrt();
            if v.pos.z > 0.0 {
                v.pos *= 1.0 + 0.055 * sdf::smoothstep(0.58, 0.30, r);
            }
        });
        let mut eye = eye;
        eye.normals();
        out.push(part(eye.bone((EYE + s) as u8), 0, true));
        for up in [true, false] {
            let l = head::lid(who, mk.eye_r, up);
            out.push(part(l.bone((if up { ULID } else { LLID } + s) as u8), 0, true));
        }
    }
    if who == Who::Inspector {
        let pc = cached("pencil", &["sdf", "mesh", "props"], &ex, props::pencil);
        out.push(part(pc.bone(PROP as u8), 0, true));
        let (fr, lens) = props::glasses(mk.eye, vec3(0.0, -2.35, 10.25), vec3(6.6, 0.4, -0.5), |y, z| {
            // how wide the head is at this height and depth
            let sc = head::Sculpt { who, neck };
            (0..160).map(|i| 9.0 - i as f32 * 0.05).find(|x| sc.eval(vec3(*x, y, z)).skin < 0.0).unwrap_or(0.0)
        });
        out.push(part(place(fr, bind[HEAD]).bone(HEAD as u8), 0, true));
        let mut l = part(place(lens, bind[HEAD]).bone(HEAD as u8), 0, false);
        l.glass = true;
        out.push(l);
    }
    // hands
    for s in 0..2 {
        let arm = bind[HAND + s].inverse().transform_vector3(bind[FARM + s].transform_point3(Vec3::ZERO) - bind[HAND + s].transform_point3(Vec3::ZERO));
        let arm = if s == 1 { arm * vec3(-1.0, 1.0, 1.0) } else { arm };
        let h = cached(&format!("hand{c}{s}"), &["sdf", "mesh", "hand"], &format!("{ex}{arm}"), || hand::build(who, s, arm, 0.10 * q));
        let h = if s == 1 { hand::mirrored(h) } else { h };
        let mut h = place(h, bind[HAND + s]);
        for v in &mut h.v {
            for k in &mut v.bone {
                *k = match *k {
                    0 => HAND + s,
                    16 => FARM + s,
                    f => FING + s * 15 + f as usize - 1,
                } as u8;
            }
        }
        out.push(part(h, wb + 32 + s * 8, true));
    }
    out
}

struct World {
    builds: Vec<Build>,
    parts: Vec<Part>,
    /// which character each of the first parts belongs to
    owner: Vec<usize>,
    first_prop: usize,
}

fn world(q: f32) -> World {
    let builds: Vec<Build> = WHO.iter().map(|w| Build::new(*w)).collect();
    let mut parts = vec![];
    let mut owner = vec![];
    for (c, b) in builds.iter().enumerate() {
        parts.extend(character(c, b, q));
        owner.resize(parts.len(), c);
    }
    let first_prop = parts.len();
    let bare = std::env::args().any(|a| a == "bare" || a == "expr");
    for (i, (name, cast, glass)) in props::LIST.iter().enumerate() {
        if bare && !name.starts_with("table") && !name.starts_with("wall") {
            continue;
        }
        let mesh = cached(&format!("prop{i:02}"), &["sdf", "mesh", "props"], "", || props::build(i));
        parts.push(Part { mesh, weight_base: 0, cast: *cast, glass: *glass });
    }
    World { builds, parts, owner, first_prop }
}

fn uniforms(w: &World, p: &[Params]) -> (Vec<Mat4>, Vec<f32>) {
    let mut bones = vec![Mat4::from_scale(Vec3::splat(0.01))];
    let mut wt = vec![0f32; 64 * 2];
    for (c, b) in w.builds.iter().enumerate() {
        bones.extend(b.skin(&p[c]));
        wt[c * 64..c * 64 + face::NS].copy_from_slice(&p[c].face);
        for s in 0..2 {
            let sum: f32 = p[c].hand[s].iter().sum::<f32>().max(1e-4);
            for k in 0..hand::POSES {
                wt[c * 64 + 32 + s * 8 + k] = p[c].hand[s][k] / sum;
            }
        }
    }
    (bones, wt)
}

pub struct Cam {
    pub eye: Vec3,
    pub at: Vec3,
    pub fovy: f32,
}

/// Number given as `name=value` on the command line, for trying things out.
fn tune(k: &str, d: f32) -> f32 {
    std::env::args().find_map(|s| s.strip_prefix(&format!("{k}=")).map(|x| x.parse::<f32>().expect("number"))).unwrap_or(d)
}

fn frame(cam: &Cam, w: u32, h: u32, studio: bool) -> (Frame, Mat4) {
    let near = 0.08;
    let proj = perspective(cam.fovy.to_radians(), w as f32 / h as f32, near, 12.0);
    let view = look_at(cam.eye, cam.at);
    let vp = proj * view;
    let lamp = (props::BULB + vec3(0.0, 0.4, 0.0)) * 0.01;
    let rim_pos = vec3(-0.39, 1.62, -2.18);
    let mut f = Frame {
        view_proj: vp,
        inv_view_proj: vp.inverse(),
        view,
        cam: cam.eye.extend(0.0),
        res: vec4(w as f32, h as f32, near, (cam.fovy.to_radians() * 0.5).tan()),
        lamp: lamp.extend(0.035),
        lamp_col: vec4(1.0, 0.69, 0.42, 0.0) * tune("lamp", 1.7),
        lamp_dir: vec4(0.0, -1.0, 0.0, 0.045),
        rim: spot(rim_pos, vec3(0.0, 1.05, -0.4), 62.0, 0.3, 5.0),
        rim_pos: rim_pos.extend(0.0),
        rim_col: vec4(0.36, 0.62, 0.86, 0.0) * tune("rim", 5.5),
        amb: (vec3(0.016, 0.022, 0.028) * tune("amb", 0.8)).extend(0.76),
        pool: vec4(0.0, 0.765, -0.42, 0.42),
        pool_col: vec4(1.0, 0.56, 0.30, 0.0) * tune("pool", 1.0),
        post: vec4(tune("ev", 1.0), (cam.at - cam.eye).length(), 0.0, 0.03),
        eyes: [glam::Vec4::ZERO; 8],
    };
    f.eyes[0] = (props::led_pos() * 0.01).extend(0.0035);
    f.eyes[1].x = tune("calm", 0.64);
    f.eyes[2] = vec3(-0.25, 0.45, 0.85).extend(tune("fill", 0.085));
    f.lamp_col.w = tune("haze", 0.0032);
    if studio {
        f.lamp = (cam.eye + vec3(-0.35, 0.45, 0.0)).extend(0.05);
        f.lamp_dir.w = -2.0;
        f.eyes[1].x = 0.0;
        f.lamp_col = vec4(1.0, 0.93, 0.85, 0.0) * 1.6;
        f.amb = vec4(0.16, 0.17, 0.19, 0.76);
        f.pool_col = vec4(0.1, 0.1, 0.1, 0.0);
    }
    (f, proj)
}

/// `yaw=.. BrowInL=..` and so on, laid over a pose: the quickest way to find an expression.
fn overrides(p: &mut Params) {
    for a in std::env::args() {
        let Some((k, x)) = a.split_once('=') else { continue };
        let Ok(x) = x.parse::<f32>() else { continue };
        match k {
            "hyaw" => p.yaw = x,
            "hpitch" => p.pitch = x,
            "hroll" => p.roll = x,
            "gx" => p.gaze[0] = x,
            "gy" => p.gaze[1] = x,
            "lid" => p.lid = [x; 2],
            "lidl" => p.lid[0] = x,
            "lidr" => p.lid[1] = x,
            "low" => p.low = [x; 2],
            "lidroll" => p.lid_roll = x,
            "blink" => p.blink = x,
            "lean" => p.lean = x,
            "sh" => p.shoulder = [x; 2],
            "round" => p.round = [x; 2],
            "side" => p.side = x,
            "twist" => p.twist = x,
            "breath" => p.breath = x,
            _ if k.len() == 3 && (k.starts_with('w') || k.starts_with('r')) && "01".contains(&k[2..]) => {
                let s = (k.as_bytes()[2] - b'0') as usize;
                let a = (k.as_bytes()[1].wrapping_sub(b'x')) as usize;
                if a < 3 {
                    if k.starts_with('w') { p.wrist[s][a] = x } else { p.wrist_rot[s][a] = x }
                }
            }
            "hl" | "hr" => {
                let s = (k == "hr") as usize;
                p.hand[s] = [0.0; hand::POSES];
                p.hand[s][x as usize] = 1.0;
            }
            _ => {
                for (i, s) in face::ALL.iter().enumerate() {
                    if format!("{s:?}") == k {
                        p.face[i] = x;
                    }
                }
            }
        }
    }
}

/// The interpreter's chair: fixed for the whole game.
fn room_cam() -> Cam {
    let eye = vec3(0.0, 1.22, 0.92);
    let pitch = -10.0f32.to_radians();
    Cam { eye, at: eye + vec3(0.0, pitch.sin(), -pitch.cos()), fovy: 34.4 }
}

/// Two lines, one in each language's colour, over a soft shadow.
fn captions(w: u32, h: u32) -> Vec<u8> {
    let k = h as f32 / 1080.0;
    let lines = [("I was mending nets.", vec3(0.98, 0.71, 0.43), 958.0f32), ("He says he was mending nets.", vec3(0.67, 0.81, 0.90), 1012.0)];
    let mut cv = text::Canvas::new(w as usize, h as usize);
    let size = 37.0 * k;
    for (s, c, y) in lines {
        let x = (w as f32 - text::width(FONT, s, size)) * 0.5;
        for (dx, dy, a) in [(0.0, 2.5, 0.45), (0.0, 1.0, 0.4), (1.5, 1.0, 0.3), (-1.5, 1.0, 0.3), (0.0, -1.0, 0.25), (3.0, 2.0, 0.12), (-3.0, 2.0, 0.12), (0.0, 4.0, 0.15)] {
            text::line(&mut cv, FONT, s, size, vec2(x + dx * k, (y + dy) * k), Vec3::ZERO, a);
        }
        text::line(&mut cv, FONT, s, size, vec2(x, y * k), c, 0.96);
    }
    cv.bytes()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str, d: f32| a.iter().find_map(|s| s.strip_prefix(&format!("{k}="))).map(|s| s.parse::<f32>().expect("number")).unwrap_or(d);
    let has = |k: &str| a.iter().any(|s| s == k);
    let out = a.iter().find_map(|s| s.strip_prefix("out=")).unwrap_or("out.png").to_string();
    let t0 = std::time::Instant::now();
    let w = world(get("q", 1.0));
    let gpu = Gpu::new();
    let t1 = std::time::Instant::now();
    let (decal, dw, dh) = text::decals(FONT);
    let scene = gpu.upload(&w.parts, (&decal, dw, dh));
    eprintln!("{}: {} verts, {} tris, {} MB of morph targets, ready in {:.1}s", gpu.info, scene.verts, scene.tris, scene.morph_mb(), t0.elapsed().as_secs_f32());
    match a.first().map(|s| s.as_str()) {
        Some("view") => {
            // view c=0 yaw=.. pitch=.. d=.. [part=head|hands] : look at one figure from around it
            let c = get("c", 0.0) as usize;
            let b = &w.builds[c];
            let mut ps: Vec<Params> = w.builds.iter().map(acting::main_pose).collect();
            if has("neutral") {
                ps = w.builds.iter().map(|b| { let mut p = b.bind(); p.face[0] = 1.0; p }).collect();
            }
            overrides(&mut ps[c]);
            let m = b.pose(&ps[c]);
            let world = b.root * Mat4::from_scale(Vec3::splat(0.01));
            let at = if has("hands") { (m[HAND].transform_point3(Vec3::ZERO) + m[HAND + 1].transform_point3(Vec3::ZERO)) * 0.5 + vec3(0.0, 0.0, 4.0) } else if has("body") { vec3(0.0, 15.0, 5.0) } else { m[HEAD].transform_point3(vec3(0.0, get("ty", -1.0), 1.5)) };
            let at = world.transform_point3(at);
            let (rw, rh) = (get("w", 800.0) as u32, get("h", 800.0) as u32);
            let (bones, weights) = uniforms(&w, &ps);
            // yaws=a,b,c gives a turnaround strip
            let yaws: Vec<f32> = a.iter().find_map(|s| s.strip_prefix("yaws=")).map(|s| s.split(',').map(|x| x.parse().unwrap()).collect()).unwrap_or(vec![get("yaw", 0.0)]);
            let n = yaws.len() as u32;
            let mut strip = vec![0u8; (rw * n * rh * 4) as usize];
            for (k, yaw) in yaws.iter().enumerate() {
                let dir = b.root.transform_vector3(sdf::euler(-get("pitch", 0.0), *yaw, 0.0) * Vec3::Z);
                let cam = Cam { eye: at + dir * get("d", 0.85), at, fovy: get("fov", 22.0) };
                let (f, proj) = frame(&cam, rw, rh, !has("lit"));
                let px = gpu.render(&scene, &Shot { w: rw, h: rh, samples: get("s", 4.0) as u32, frame: f, proj, bones: &bones, weights: &weights, text: None });
                for y in 0..rh as usize {
                    let (r, o) = (rw as usize * 4, (y * n as usize + k) * rw as usize * 4);
                    strip[o..o + r].copy_from_slice(&px[y * r..(y + 1) * r]);
                }
            }
            save_png(&out, rw * n, rh, &strip);
        }
        Some("room") => {
            let mut ps: Vec<Params> = w.builds.iter().map(acting::main_pose).collect();
            if std::env::args().any(|s| s.starts_with("c=")) {
                overrides(&mut ps[get("c", 0.0) as usize]);
            }
            let k = get("scale", 1.0);
            let (rw, rh) = ((1920.0 * k) as u32, (1080.0 * k) as u32);
            let mut cam = room_cam();
            // zoom=.. keeps the chair and narrows the lens on to one figure's head or hands
            if has("head") || has("hands") {
                let c = get("c", 0.0) as usize;
                let m = w.builds[c].pose(&ps[c]);
                let at = if has("head") { m[HEAD].transform_point3(vec3(0.0, -1.0, 1.5)) } else { (m[HAND].transform_point3(Vec3::ZERO) + m[HAND + 1].transform_point3(Vec3::ZERO)) * 0.5 + vec3(0.0, 0.0, 4.0) };
                cam.at = (w.builds[c].root * Mat4::from_scale(Vec3::splat(0.01))).transform_point3(at);
                cam.fovy = get("fov", 13.0);
            }
            let (rw, rh) = if has("head") || has("hands") { (900, if has("head") { 900 } else { 640 }) } else { (rw, rh) };
            let (mut f, proj) = frame(&cam, rw, rh, false);
            f.post.y = 1.42;
            f.post.z = get("dof", 0.016);
            let (bones, weights) = uniforms(&w, &ps);
            let cap = if cam.fovy > 30.0 { captions(rw, rh) } else { vec![0; (rw * rh * 4) as usize] };
            if cam.fovy < 30.0 { f.eyes[1].x = 0.0; f.post.z = 0.0; }
            let px = gpu.render(&scene, &Shot { w: rw, h: rh, samples: get("s", 16.0) as u32, frame: f, proj, bones: &bones, weights: &weights, text: Some(&cap) });
            save_png(&out, rw, rh, &px);
        }
        Some("expr") => {
            // the expression sheet: the same meshes, light and shaders; only `Params` differ from cell to cell
            let k = get("scale", 1.0);
            let (cw, ch, gap) = ((560.0 * k) as u32, (700.0 * k) as u32, (6.0 * k) as u32);
            let (sw, sh) = (cw * 6 + gap * 5, ch * 2 + gap);
            let mut sheet = vec![0u8; (sw * sh * 4) as usize];
            sheet.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[9, 12, 14, 255]));
            for (c, b) in w.builds.iter().enumerate() {
                // one figure at a time, at the same table under the same lamp
                let mine: Vec<Part> = w.parts.iter().enumerate().filter(|(i, _)| *i >= w.first_prop || (w.owner[*i] == c)).map(|(_, p)| p.clone()).collect();
                let scene = gpu.upload(&mine, (&decal, dw, dh));
                for (i, name) in acting::STATES.iter().enumerate() {
                    if has("some") && !has(name) {
                        continue;
                    }
                    let mut ps: Vec<Params> = w.builds.iter().map(|b| acting::state(b, name)).collect();
                    overrides(&mut ps[c]);
                    let (bones, weights) = uniforms(&w, &ps);
                    let side = if c == 0 { -1.0 } else { 1.0 };
                    let world = b.root * Mat4::from_scale(Vec3::splat(0.01));
                    let at = world.transform_point3(vec3(if c == 0 { -1.0 } else { 1.0 }, if c == 0 { 18.8 } else { 22.2 }, 8.0));
                    let dir = b.root.transform_vector3(sdf::euler(-7.0, side * 30.0, 0.0) * Vec3::Z);
                    let cam = Cam { eye: at + dir * 1.55, at, fovy: if c == 0 { 23.0 } else { 24.0 } };
                    let (mut f, proj) = frame(&cam, cw, ch, false);
                    f.eyes[1].x = 0.0;
                    f.lamp_col.w = 0.0;
                    let mut cv = text::Canvas::new(cw as usize, ch as usize);
                    text::line(&mut cv, FONT, name, 24.0 * k, vec2(22.0 * k, ch as f32 - 22.0 * k), vec3(0.78, 0.74, 0.66), 0.9);
                    let px = gpu.render(&scene, &Shot { w: cw, h: ch, samples: get("s", 16.0) as u32, frame: f, proj, bones: &bones, weights: &weights, text: Some(&cv.bytes()) });
                    let (x0, y0) = (i as u32 * (cw + gap), c as u32 * (ch + gap));
                    for y in 0..ch {
                        let (r, o) = ((y * cw * 4) as usize, (((y0 + y) * sw + x0) * 4) as usize);
                        sheet[o..o + cw as usize * 4].copy_from_slice(&px[r..r + cw as usize * 4]);
                    }
                }
            }
            save_png(&out, sw, sh, &sheet);
        }
        _ => eprintln!("commands: room, expr, view"),
    }
    eprintln!("gpu work {:.1}s", t1.elapsed().as_secs_f32());
}
