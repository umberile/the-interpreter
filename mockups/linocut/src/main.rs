mod sdf; mod light; mod rib; mod head; mod gpu; mod hand; mod chr; mod cast; mod props; mod text;
use glam::{Mat4, Vec3};
use gpu::*; use sdf::*;

pub fn base_globals(vp: Mat4, cam: Vec3, lamp: Vec3) -> Globals {
    let mut g: Globals = bytemuck::Zeroable::zeroed();
    g.vp = vp.to_cols_array_2d(); g.lvp = light_mats(lamp); g.lamp = [lamp.x, lamp.y, lamp.z, 0.1]; g.cam = [cam.x, cam.y, cam.z, 1.0];
    g.fill = [0.0, 0.0, 1.0, 0.2]; g.lamp2 = [1.0, 40.0, 1.0, 0.0]; g.flags = [0.0, 6.0, 1.0, 0.0];
    g
}

/// One head on its own: clay above, the baked light plates below as flat shapes.
fn study(which: &str, out: &str) {
    let t = std::time::Instant::now(); let man = which == "p";
    let f: &(dyn Fn(Vec3) -> f32 + Sync) = if man { &head::prisoner } else { &head::inspector }; let s = if man { 1.0f32 } else { -1.0 };
    let (lo, hi) = (v(-11., -21., -15.), v(11., 13.5, 13.));
    let raw = mesh(lo, hi, 0.2, f); let gr = light::Graph::new(&raw);
    let pl = light::Plates::bake(&raw, &gr, f, lo, hi, (0.24, 0.6), &|_, _, _, t| t); println!("mesh and light {:?}, {} vertices", t.elapsed(), raw.pos.len());
    let hair = if man { None } else { Some(mesh(v(-9., -7., -17.5), v(9., 14., 12.), 0.26, &head::inspector_hair)) };
    let gpu = Gpu::new(&vec![vec![128u8; 4 * 16]; 4], 4);
    let views = [(38.0f32, 20.0f32, 22.0f32), (25., 30., 22.), (45., 5., 15.), (0., 40., 25.)]; let (w, h) = (480u32, 640u32); let mut img = vec![0u8; (w * 4 * h * 2 * 4) as usize];
    for (k, (yaw, az, el)) in views.iter().enumerate() { for row in 0..2u32 {
        let r = Mat4::from_rotation_x(0.12) * Mat4::from_rotation_y((yaw * s).to_radians()); let cam = v(0., -1.0, 165.);
        let vp = Mat4::perspective_rh(9.6f32.to_radians(), w as f32 / h as f32, 10., 400.) * Mat4::look_at_rh(cam, v(0., -2.4, 0.), Vec3::Y);
        let (a, e) = ((az * s).to_radians(), el.to_radians()); let l = v(a.sin() * e.cos(), e.sin(), a.cos() * e.cos()); let m = pl.mix(l);
        let mut g = base_globals(vp, cam, v(40., 30., 60.)); g.flags[0] = 1.0 + row as f32; g.mats[1].ext[0] = 1.0;
        for c in 0..2 { let fc = if man { head::PF } else { head::IF }; g.chars[c] = CharU { eye: [fc.eye.x, fc.eye.y, fc.eye.z, fc.er], lids_l: [0.85, 1.0, 0., 0.], lids_r: [0.85, 1.0, 0., 0.], gaze: [0.3 * s, 0., 0.2, 1.], ink: [0.; 4], ink2: [0.; 4], mouth: [0.; 4], style: [0.; 4] }; }
        let mut vs = vec![]; let mut is = raw.idx.clone();
        for (i, (p, n)) in raw.pos.iter().zip(&raw.nrm).enumerate() { vs.push(Vtx { pos: r.transform_point3(*p).to_array(), nrm: r.transform_vector3(*n).to_array(), rest: p.to_array(), st: [0.; 2], a: [if row == 0 { 1.0 } else { pl.at(&m, i) }, 1.0, 0., 0.], ids: 1 | 2 << 16 }); }
        if let Some(q) = &hair { let b = vs.len() as u32; is.extend(q.idx.iter().map(|i| i + b)); for (p, n) in q.pos.iter().zip(&q.nrm) { vs.push(Vtx { pos: r.transform_point3(*p).to_array(), nrm: r.transform_vector3(*n).to_array(), rest: p.to_array(), st: [0.; 2], a: [if row == 0 { 1.0 } else { 0.0 }, 0.6, 0., 0.], ids: 1 << 16 }); } }
        let (px, _) = gpu.render(&Frame { g, v: &vs, i: &is, cast: is.len(), w, h, ss: 2, text: None });
        for y in 0..h { let a = (y * w * 4) as usize; let d = (((y + row * h) * w * 4 + k as u32 * w) * 4) as usize; img[d..d + (w * 4) as usize].copy_from_slice(&px[a..a + (w * 4) as usize]); }
    } }
    write_png(out, w * 4, h * 2, &img);
}

fn clay_hands(out: &str) {
    let gpu = Gpu::new(&vec![vec![128u8; 4 * 16]; 4], 4);
    use hand::*;
    let poses = [FLAT, RELAX, GRIP, FIST, PENCIL, OPEN, CLAW];
    let (w, h) = (270u32, 330u32);
    let mut img = vec![0u8; (w * 7 * h * 4 * 4) as usize];
    for (hi, spec) in [worker(), careful()].iter().enumerate() {
        let t = std::time::Instant::now(); let hm = build(spec, 0.18); println!("hand {:?} {}", t.elapsed(), hm.raw.pos.len());
        for (k, po) in poses.iter().enumerate() { for vw in 0..2 {
            let (ps, ns) = hm.skin(&bones(spec, po));
            let r = Mat4::from_rotation_x(if vw == 0 { 0.95 } else { 0.35 }) * Mat4::from_rotation_y(if vw == 0 { std::f32::consts::PI - 0.3 } else { -0.7 }) ;
            let c = v(0., 0., 7.5);
            let cam = v(0., 0., 90.);
            let vp = Mat4::perspective_rh(15f32.to_radians(), w as f32 / h as f32, 10., 400.) * Mat4::look_at_rh(cam, v(0., 0., 0.), Vec3::Y);
            let mut g = base_globals(vp, cam, v(40., 30., 60.)); g.flags[0] = 1.0;
            let vs: Vec<Vtx> = (0..ps.len()).map(|i| Vtx { pos: r.transform_point3(ps[i] - c).to_array(), nrm: r.transform_vector3(ns[i]).to_array(), rest: [0.; 3], st: [0.; 2], a: [hm.ao[i], if hm.ink[i][0].abs() < 0.05 { 0.3 } else { 1.0 }, 0., 0.], ids: (1 + hm.part[i] as u32) << 16 }).collect();
            let (px, _) = gpu.render(&Frame { g, v: &vs, i: &hm.raw.idx, cast: hm.raw.idx.len(), w, h, ss: 2, text: None });
            let row = hi * 2 + vw;
            for y in 0..h { let s = (y * w * 4) as usize; let d = (((y + row as u32 * h) * w * 7 + k as u32 * w) * 4) as usize; img[d..d + (w * 4) as usize].copy_from_slice(&px[s..s + (w * 4) as usize]); }
        } }
    }
    write_png(out, w * 7, h * 4, &img);
}

const FONT: &[u8] = include_bytes!("../assets/IMFellEnglish-Regular.ttf");

fn materials() -> [MatU; 28] {
    use props::*;
    // key: tone where cutting starts / tone fully cleared / pitch cm / cut length cm
    // amb: amber starts to clear / fully cleared / pitch factor;  ext: kind, fill share, -, contour strength
    let m = |k: [f32; 4], a: [f32; 3], e: [f32; 4]| MatU { key: k, amb: [a[0], a[1], a[2], 0.], ext: e };
    let mut t = [MatU::default(); 28];
    t[SKIN_P as usize] = m([0.12, 0.36, 0.62, 5.0], [0.50, 0.70, 1.0], [1., 1.6, 0., 1.]);
    t[SKIN_I as usize] = m([0.12, 0.36, 0.56, 5.0], [0.50, 0.70, 1.0], [1., 1.55, 0., 1.]);
    t[HAND_P as usize] = m([0.14, 0.42, 0.50, 5.0], [0.72, 1.10, 1.0], [14., 2.6, 0., 1.]);
    t[HAND_I as usize] = m([0.14, 0.42, 0.42, 5.0], [0.72, 1.10, 1.0], [14., 2.6, 0., 1.]);
    t[COAT_P as usize] = m([0.70, 1.7, 1.9, 14.0], [1.1, 1.9, 1.0], [13., 0.4, 0.8, 1.]);
    t[COAT_I as usize] = m([0.70, 1.7, 1.7, 14.0], [1.6, 2.4, 1.0], [13., 0.4, 0.8, 1.]);
    t[KNIT as usize] = m([0.25, 1.5, 0.70, 4.0], [1.0, 1.8, 1.0], [0., 0.8, 0., 1.]);
    t[BLOUSE as usize] = m([0.10, 0.34, 0.8, 5.0], [0.55, 1.0, 1.0], [0., 1.0, 0., 1.]);
    t[HAIR as usize] = m([0.08, 0.86, 1.05, 15.0], [2.0, 2.5, 1.0], [15., 1.0, 0.30, 1.]);
    t[WALL as usize] = m([0.10, 0.62, 2.6, 26.0], [0.5, 0.9, 1.0], [2., 0.0, 0., 0.]);
    t[TABLE as usize] = m([0.16, 0.85, 1.1, 22.0], [0.75, 1.3, 1.0], [3., 0.0, 0., 0.]);
    t[METAL as usize] = m([0.12, 0.9, 0.8, 12.0], [1.3, 2.0, 1.0], [0., 1.3, 0.6, 0.8]);
    t[PAPER as usize] = m([0.08, 0.25, 0.7, 9.0], [0.25, 0.55, 1.0], [0., 0.5, 0., 0.8]);
    t[BULB as usize] = m([1., 1., 1., 1.], [0., 1., 1.], [4., 0., 1., 0.6]);
    t[RED as usize] = m([0., 1., 1., 1.], [0., 1., 1.], [5., 0., 0., 0.6]);
    t[GLASS as usize] = m([0., 1., 1., 1.], [0., 1., 1.], [6., 0., 0., 0.5]);
    t[DARK as usize] = m([0.7, 1.6, 0.6, 6.0], [1.5, 2.0, 1.0], [0., 0.0, 0., 0.7]);
    t[PHOTO as usize] = m([0.08, 0.3, 0.7, 9.0], [0.2, 0.5, 1.0], [7., 0.5, 0., 0.8]);
    t[LIGHT as usize] = m([0.10, 0.45, 0.5, 5.0], [0.45, 0.8, 1.0], [0., 0.6, 0., 0.8]);
    t[WOOD as usize] = m([0.12, 0.5, 0.5, 8.0], [0.9, 1.3, 1.0], [0., 0.4, 0., 0.8]);
    t[NOTE as usize] = m([0.16, 0.85, 0.6, 8.0], [0.9, 1.3, 1.0], [8., 0.0, 0., 0.8]);
    t[LINE as usize] = m([0.08, 1., 1., 1.], [0., 1., 1.], [10., 0., 0., 0.]);
    t[CUT as usize] = m([0.0, 1., 1., 1.], [0., 1., 1.], [4., 0., 0., 0.]);
    t[SHADE as usize] = m([0.10, 0.75, 1.1, 14.0], [0.9, 1.4, 1.0], [0., 1.9, 0.5, 1.0]);
    t[INSIDE as usize] = m([0., 1., 1., 1.], [0., 1., 1.], [11., 0., 0., 0.8]);
    t[RIB as usize] = m([0.10, 0.75, 1., 1.], [0.55, 0.56, 1.], [12., 0., 0., 1.]);
    t[REEL as usize] = m([0.08, 0.4, 0.5, 5.0], [0.3, 0.6, 1.0], [9., 0.4, 0., 0.8]);
    t
}

struct Stage { cast: [chr::Asset; 2], gpu: Gpu }
impl Stage {
    fn new() -> Stage {
        let t = std::time::Instant::now();
        let (a, b) = std::thread::scope(|s| { let a = s.spawn(|| chr::Asset::build(cast::prisoner())); let b = s.spawn(|| chr::Asset::build(cast::inspector())); (a.join().unwrap(), b.join().unwrap()) });
        let gpu = Gpu::new(&[a.chart[0].clone(), a.chart[1].clone(), b.chart[0].clone(), b.chart[1].clone()], 1024);
        println!("sculpt and bake {:?} on {}", t.elapsed(), gpu.name); a.report(); b.report();
        Stage { cast: [a, b], gpu }
    }
    fn person(&self, k: usize, p: &chr::Pose, hold: bool, geo: &mut chr::Geo, lamp: Vec3) -> CharU {
        use props::*;
        if k == 0 { self.cast[0].emit(p, geo, 1, SKIN_P, HAND_P, HAIR, COAT_P, KNIT, lamp) } else {
            let u = self.cast[1].emit(p, geo, 20, SKIN_I, HAND_I, HAIR, COAT_I, BLOUSE, lamp);
            if hold { let (a, b) = self.cast[1].pencil_line(p, 1); props::pencil(geo, &Mat4::IDENTITY, a, b, 39); } u }
    }
}

/// The picture frame at the characters' plane (z = 0), in centimetres above the table: an off-axis
/// (shift lens) projection keeps every upright of the room upright.
fn camera(cam: Vec3, l: f32, r: f32, b: f32, t: f32) -> Mat4 {
    let (n, f) = (4.0, 420.0); let k = n / cam.z; let (l, r, b, t) = ((l - cam.x) * k, (r - cam.x) * k, (b - cam.y) * k, (t - cam.y) * k);
    let m = Mat4::from_cols_array(&[2. * n / (r - l), 0., 0., 0., 0., 2. * n / (t - b), 0., 0., (r + l) / (r - l), (t + b) / (t - b), f / (n - f), -1., 0., 0., n * f / (n - f), 0.]);
    m * Mat4::from_translation(-cam)
}

/// Where everything stands. The key light hangs a hand's width in front of the bulb that is drawn.
const CAM: Vec3 = Vec3::new(0., 42., 168.);
const BULB: Vec3 = Vec3::new(1.5, 44.0, 6.0);
const LAMP: Vec3 = Vec3::new(1.5, 41.5, 12.0);
fn globals(l: f32, r: f32, b: f32, t: f32, flag: f32) -> Globals {
    let mut g = base_globals(camera(CAM, l, r, b, t), CAM, LAMP);
    g.mats = materials(); g.flags = [flag, 6.0, 1.0, 0.0]; g.lamp[3] = 0.02; g.lamp2 = [1.25, 36.0, 1.1, 0.0];
    let f = v(0., 0.25, 1.0).normalize(); g.fill = [f.x, f.y, f.z, 0.12]; g
}

fn room(out: &str, flag: f32, crop: Option<[f32; 4]>, scale: f32) {
    let st = Stage::new();
    let (w, h) = (1920u32, 1080u32); let hh = 72.0; let top = 53.0; let hw = hh * 16.0 / 9.0 * 0.5;
    let (mut l, mut r, mut b, mut t) = (-hw, hw, top - hh, top); let (mut ow, mut oh) = (w, h);
    if let Some(c) = crop { let px = hh / 1080.0; l = -hw + c[0] * px; r = l + c[2] * px; t = top - c[1] * px; b = t - c[3] * px; ow = (c[2] * scale) as u32; oh = (c[3] * scale) as u32; }
    let mut g = globals(l, r, b, t, flag);
    let t0 = std::time::Instant::now();
    let mut geo = chr::Geo::default();
    let (mut pp, mut ip) = (cast::prisoner_hero(), cast::inspector_hero());
    pp = st.cast[0].settle(&pp, 0, Some(1), 0.0, 0.35);
    ip = st.cast[1].settle(&ip, 0, None, 1.0, 0.0);
    ip.arm[1].pose = hand::pinch(&st.cast[1].spec.hand, &ip.arm[1].pose, 0.75);
    let tip = st.cast[1].pencil_line(&ip, 1).0; ip.arm[1].wrist.y -= tip.y - 1.0;
    // each looks at the other's nearer eye
    let (pe, ie) = (st.cast[0].eye(&pp, 1), st.cast[1].eye(&ip, 0)); st.cast[0].look(&mut pp, ie); st.cast[1].look(&mut ip, pe);
    g.chars[0] = st.person(0, &pp, false, &mut geo, LAMP); g.chars[1] = st.person(1, &ip, true, &mut geo, LAMP);
    println!("characters: {} vertices, {} triangles; gaze {:?} {:?}", geo.v.len(), geo.i.len() / 3, pp.gaze, ip.gaze);
    props::casters(&mut geo, 0.4);
    let n = geo.i.len();
    props::spectacles(&mut geo, &st.cast[1].head_mat(&ip), 38);
    props::scenery(&mut geo, BULB, 23.0 * 60.0 + 47.0);
    println!("pose {:?}: {} vertices, {} triangles", t0.elapsed(), geo.v.len(), geo.i.len() / 3);
    let text = if crop.is_none() && flag < 0.5 {
        let mut img = vec![0u8; (w * h * 4) as usize]; let px = 50.0; let s = "I was mending nets."; let tw = text::width(FONT, s, px); let (ww, hh) = (w as usize, h as usize);
        // The same words in both languages: colour, side and a cut pointing at the speaker tell them apart.
        let (xa, xb) = (960.0 - tw * 0.5 - 54.0, 960.0 - tw * 0.5 + 54.0);
        text::draw(&mut img, ww, hh, FONT, s, px, xa, 962.0, 255); text::wedge(&mut img, ww, hh, xa - 26.0, 947.0, -64.0, 5.0, 255);
        text::draw(&mut img, ww, hh, FONT, s, px, xb, 1026.0, 0); text::wedge(&mut img, ww, hh, xb + tw + 26.0, 1011.0, 64.0, 5.0, 0);
        g.flags[3] = 1.0; Some(img)
    } else { None };
    let (px, ms) = st.gpu.render(&Frame { g, v: &geo.v, i: &geo.i, cast: n, w: ow, h: oh, ss: chr::quality("LINO_SS", 2.0) as u32, text: text.as_ref().map(|t| (&t[..], w, h)) });
    println!("frame {ms:.0} ms");
    write_png(out, ow, oh, &px);
}

/// Six states each, same code, same light, only the numbers in `Pose` differ.
fn sheet(out: &str, only: Option<usize>, motion: bool) {
    let st = Stage::new();
    let lamp = LAMP;
    let (w, h, head) = (640u32, 820u32, 60u32); let (tw, th) = (w * 6, (h + head) * 2);
    let mut img = vec![0u8; (tw * th * 4) as usize]; for p in img.chunks_mut(4) { p.copy_from_slice(&[17, 14, 13, 255]); }
    let eyes = [st.cast[0].eye(&cast::prisoner_hero(), 1), st.cast[1].eye(&cast::inspector_hero(), 0)];
    let mut total = 0.0;
    for k in 0..12 { if let Some(o) = only { if k != o { continue; } }
        let (row, col) = (k / 6, k % 6); let mut p = if motion { cast::motion(row, col) } else { cast::sheet(row, col, &st.cast[row]) };
        let hold = !motion && row == 1 && col == 1; if hold { p.arm[1].pose = hand::pinch(&st.cast[1].spec.hand, &p.arm[1].pose, 0.75); }
        if !motion { let there = eyes[1 - row]; st.cast[row].look(&mut p, there); if col == 4 { p.gaze[1] = -14.0; } } // they look at each other, as in the room
        let cx = if row == 0 { -27.5 } else { 30.5 }; let sp = 20.5; let top = if row == 0 { 47.5 } else { 49.5 }; let bot = top - sp * 2.0 * h as f32 / w as f32;
        let mut g = globals(cx - sp, cx + sp, bot, top, std::env::var("CLAY").is_ok() as u32 as f32);
        let mut geo = chr::Geo::default(); g.chars[row] = st.person(row, &p, hold, &mut geo, lamp); g.chars[1 - row] = g.chars[row];
        let n = geo.i.len(); if row == 1 { props::spectacles(&mut geo, &st.cast[1].head_mat(&p), 38); }
        props::backdrop(&mut geo);
        let (px, ms) = st.gpu.render(&Frame { g, v: &geo.v, i: &geo.i, cast: n, w, h, ss: chr::quality("LINO_SS", 2.0) as u32, text: None }); total += ms;
        let (ox, oy) = (col as u32 * w, row as u32 * (h + head));
        for y in 0..h { let s = (y * w * 4) as usize; let d = (((y + oy) * tw + ox) * 4) as usize; img[d..d + (w * 4) as usize].copy_from_slice(&px[s..s + (w * 4) as usize]); }
        for x in 0..2 { for y in 0..h { let d = (((y + oy) * tw + ox + x) * 4) as usize; img[d..d + 4].copy_from_slice(&[17, 14, 13, 255]); } }
        let mut t = vec![0u8; (w * head * 4) as usize]; let s = if motion { ["left 35", "right 35", "nod", "blink", "speech", "shoulders, lean"][col] } else { ["fear", "doubt", "patience", "anger", "grief", "relief"][col] }; let wd = text::width(FONT, s, 40.0);
        text::draw(&mut t, w as usize, head as usize, FONT, s, 40.0, (w as f32 - wd) * 0.5, 42.0, 0);
        for y in 0..head { for x in 0..w { let a = t[((y * w + x) * 4) as usize] as f32 / 255.0; let d = (((y + oy + h) * tw + ox + x) * 4) as usize; let c = if row == 0 { [213.0, 130.0, 30.0] } else { [236.0, 221.0, 189.0] }; for q in 0..3 { img[d + q] = (img[d + q] as f32 * (1.0 - a) + c[q] * a) as u8; } } }
    }
    println!("sheet frames {total:.0} ms");
    write_png(out, tw, th, &img);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("study") => study(&a[2], &a[3]),
        Some("sheet") => sheet(&a[2], a.get(3).map(|x| x.parse().unwrap()), false),
        Some("motion") => sheet(&a[2], a.get(3).map(|x| x.parse().unwrap()), true),
        Some("room") => room(&a[2], 0.0, None, 1.0),
        Some("crop") => { let q: Vec<f32> = a[4].split(',').map(|x| x.parse().unwrap()).collect(); room(&a[2], match a[3].as_str() { "clay" => 1.0, "flat" => 3.0, _ => 0.0 }, Some([q[0], q[1], q[2], q[3]]), a.get(5).map(|x| x.parse().unwrap()).unwrap_or(1.0)) }
        Some("hands") => clay_hands(&a[2]),
        _ => {}
    }
}
