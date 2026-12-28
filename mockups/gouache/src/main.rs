mod body;
mod gpu;
mod hand;
mod head;
mod mesh;
mod pal;
mod scene;
mod sdf;
mod text;

use glam::*;
use mesh::Mesh;

/// Sorts Mill Goudy, SIL Open Font License; see CREDITS.md.
const FONT: &[u8] = include_bytes!("../assets/SortsMillGoudy-Regular.ttf");
/// Each language has its colour: his is lamplight, hers is bone gone cold.
const VELUAN: u32 = 0xe5a650;
const HASKAN: u32 = 0xc4d3c8;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let t0 = std::time::Instant::now();
    let g = gpu::Gpu::new();
    println!("adapter: {}", g.adapter);
    let get = |k: &str, d: f32| args.iter().position(|a| a == k).and_then(|i| args[i + 1].parse().ok()).unwrap_or(d);
    match args.get(1).map(|s| s.as_str()) {
        Some("head") => {
            // Turntable of one head: `head p|i out.png [debug 1] [cols n]`
            let s = if args[2] == "p" { head::PRISONER } else { head::INSPECTOR };
            let grp = if s.prisoner { 0 } else { 1 };
            let side = if s.prisoner { 1.0 } else { -1.0 };
            let h = head::Head::new(s, get("step", 0.2));
            println!("sculpt {:?}", t0.elapsed());
            let yaws: Vec<f32> = if get("one", -999.0) > -900.0 { vec![get("one", 0.0)] } else { vec![0.0, 40.0, 90.0] };
            let (cw, ch) = (get("w", 640.0) as u32, get("h", 760.0) as u32);
            let mut img = vec![0u8; (cw * yaws.len() as u32 * ch * 4) as usize];
            let mut f = head::Face::default();
            f.jaw = get("jaw", 0.0);
            f.frown = get("frown", 0.0);
            f.brow_in = [get("bi", 0.0); 2];
            f.brow_out = [get("bo", 0.0); 2];
            f.corner = [get("co", 0.0); 2];
            f.lid = [get("lid", 1.0); 2];
            f.gaze = vec2(get("gx", 0.0), get("gy", 0.0));
            f.squint = get("sq", 0.0);
            for (k, y) in yaws.iter().enumerate() {
                let mut m = h.build(&f);
                m.transform(Affine3A::from_rotation_y(side * y.to_radians()));
                let eye = vec3(0.0, get("ey", 0.0), 190.0);
                let look = vec3(get("cx", 0.0), get("cy", -1.0), 0.0);
                let span = get("span", 32.0);
                let v = gpu::View {
                    proj: Mat4::perspective_rh(2.0 * (span * 0.5 / 190.0f32).atan(), cw as f32 / ch as f32, 50.0, 400.0),
                    view: Mat4::look_at_rh(eye, look, Vec3::Y), eye,
                    lamp: [vec3(side * get("lx", 42.0), get("ly", 2.0), get("lz", 28.0)); 3], aim: [vec3(0.0, -2.0, 0.0); 2],
                    fill: vec3(-side * 0.4, 0.75, 0.6), debug: get("debug", 0.0), sheet: 0.0, cone: 1.12, px: ch as f32 / 1080.0 * get("pz", 1.0), text: None,
                };
                let e = Mesh::default();
                let r = g.render(cw, ch, &v, if grp == 0 { [&m, &e] } else { [&e, &m] }, &m);
                for row in 0..ch as usize {
                    let dst = (row * yaws.len() + k) * cw as usize * 4;
                    img[dst..dst + cw as usize * 4].copy_from_slice(&r[row * cw as usize * 4..][..cw as usize * 4]);
                }
            }
            gpu::save(&args[3], cw * yaws.len() as u32, ch, &img);
        }
        Some("room") => {
            // `room out.png [zoom z] [cx px] [cy px] [debug 1]`: crops render at a higher scale.
            let cast = scene::cast();
            println!("sculpts {:?}", t0.elapsed());
            let (w, h) = (1920u32, 1080u32);
            let mut v = scene::view(w, h);
            v.debug = get("debug", 0.0);
            let z = get("zoom", 1.0);
            let (cx, cy) = (get("cx", 960.0) / 960.0 - 1.0, 1.0 - get("cy", 540.0) / 540.0);
            v.proj = Mat4::from_scale(vec3(z, z, 1.0)) * Mat4::from_translation(vec3(-cx, -cy, 0.0)) * v.proj;
            v.px *= z;
            if z == 1.0 {
                let mut t = text::Text::new(w, h);
                t.line(FONT, "I was mending nets.", 46.0, 960.0, 952.0, VELUAN, 0.3);
                t.line(FONT, "I was mending nets.", 46.0, 960.0, 1014.0, HASKAN, 0.3);
                v.text = Some((t.rgba, w, h));
            }
            let r = scene::render_room(&g, &cast, [scene::prisoner(), scene::inspector()], w, h, &v);
            gpu::save(&args[2], w, h, &r);
        }
        Some("faces") => {
            // `faces room.png out.png`: both faces cut out of the finished picture and
            // enlarged three times. The same pixels, nothing rendered again.
            let (w, _, px) = gpu::load(&args[2]);
            let (cw, ch, k) = (322u32, 400u32, 3u32);
            let (ow, oh) = ((cw * 2 + 4) * k, ch * k);
            let mut img = [0x0b, 0x1a, 0x1e, 255].repeat((ow * oh) as usize);
            for (i, (x0, y0)) in [(394u32, 245u32), (1182, 72)].into_iter().enumerate() {
                for y in 0..ch * k {
                    for x in 0..cw * k {
                        let at = |v: u32| { let f = (v as f32 + 0.5) / k as f32 - 0.5; (f.floor() as i32, f - f.floor()) };
                        let ((ix, fx), (iy, fy)) = (at(x), at(y));
                        // Catmull-Rom, so edges stay edges.
                        let c = |t: f32| [((2.0 - t) * t - 1.0) * t * 0.5, ((3.0 * t - 5.0) * t * t + 2.0) * 0.5, ((4.0 - 3.0 * t) * t + 1.0) * t * 0.5, (t - 1.0) * t * t * 0.5];
                        let (kx, ky) = (c(fx), c(fy));
                        let d = ((y * ow + x + i as u32 * (cw + 4) * k) * 4) as usize;
                        for n in 0..3 {
                            let mut s = 0.0;
                            for (b, wy) in ky.iter().enumerate() {
                                for (a, wx) in kx.iter().enumerate() {
                                    let (sx, sy) = (x0 as i32 + ix + a as i32 - 1, y0 as i32 + iy + b as i32 - 1);
                                    s += wx * wy * px[((sy as u32 * w + sx as u32) * 4) as usize + n] as f32;
                                }
                            }
                            img[d + n] = s.round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
            gpu::save(&args[3], ow, oh, &img);
        }
        Some("time") => {
            // What one frame of animation costs before the GPU sees it, on one core.
            let cast = scene::cast();
            let t = std::time::Instant::now();
            let mut n = [0; 2];
            for k in 0..120 {
                let [a, b] = std::thread::scope(|s| {
                    let a = s.spawn(|| cast[0].build(&scene::state(0, k % 6), scene::TABLE_Y));
                    let b = cast[1].build(&scene::state(1, k % 6), scene::TABLE_Y);
                    [a.join().unwrap(), b]
                });
                n = [a.v.len(), b.v.len()];
            }
            println!("{n:?} vertices, {:.2} ms per frame for both people", t.elapsed().as_secs_f32() * 1000.0 / 120.0);
            let tris: Vec<usize> = (0..2).map(|i| { cast[i].build(&scene::state(i, 0), scene::TABLE_Y).i.len() / 3 }).collect();
            println!("{tris:?} triangles");
        }
        Some("hands") => {
            // Every pose in the book, both hands, both people, from the game camera.
            let cast = scene::cast();
            let (cw, ch) = (480u32, 300u32);
            let mut img = vec![0u8; (cw * 4 * ch * 4 * 4) as usize];
            for who in 0..2u32 {
                for k in 0..8u32 {
                    let r = scene::render_hands(&g, &cast[who as usize], k as usize, cw, ch, get("debug", 0.0));
                    for row in 0..ch {
                        let d = ((((who * 2 + k / 4) * ch + row) * cw * 4 + (k % 4) * cw) * 4) as usize;
                        img[d..d + cw as usize * 4].copy_from_slice(&r[(row * cw * 4) as usize..][..cw as usize * 4]);
                    }
                }
            }
            gpu::save(&args[2], cw * 4, ch * 4, &img);
        }
        Some("between") => {
            // Frames on the way from the room pose to anger and back out into relief.
            let cast = scene::cast();
            let (cw, ch) = (324u32, 456u32);
            let mut img = vec![0u8; (cw * 6 * ch * 2 * 4) as usize];
            for who in 0..2u32 {
                let stops = [[scene::prisoner(), scene::inspector()][who as usize], scene::state(who as usize, 3), scene::state(who as usize, 5)];
                for i in 0..6u32 {
                    let t = i as f32 * 0.4;
                    let k = (t as usize).min(1);
                    let r = scene::render_cell(&g, &cast[who as usize], &stops[k].mix(&stops[k + 1], t - k as f32), cw, ch);
                    for row in 0..ch {
                        let d = (((who * ch + row) * cw * 6 + i * cw) * 4) as usize;
                        img[d..d + cw as usize * 4].copy_from_slice(&r[(row * cw * 4) as usize..][..cw as usize * 4]);
                    }
                }
            }
            gpu::save(&args[2], cw * 6, ch * 2, &img);
        }
        Some("turns") => {
            // Head turned -35, 0, +35 degrees from the room pose, then nodded.
            let cast = scene::cast();
            let (cw, ch) = (400u32, 480u32);
            let mut img = vec![0u8; (cw * 5 * ch * 2 * 4) as usize];
            for who in 0..2u32 {
                for (i, (y, n)) in [(-0.61f32, 0.0f32), (0.0, 0.0), (0.61, 0.0), (0.0, 0.4), (0.0, -0.4)].into_iter().enumerate() {
                    let mut p = [scene::prisoner(), scene::inspector()][who as usize];
                    p.face.yaw += y;
                    p.face.nod += n;
                    let r = scene::render_cell(&g, &cast[who as usize], &p, cw, ch);
                    for row in 0..ch {
                        let d = (((who * ch + row) * cw * 5 + i as u32 * cw) * 4) as usize;
                        img[d..d + cw as usize * 4].copy_from_slice(&r[(row * cw * 4) as usize..][..cw as usize * 4]);
                    }
                }
            }
            gpu::save(&args[2], cw * 5, ch * 2, &img);
        }
        Some("sheet") => {
            // `sheet out.png [only k]`: six states each, the same code with other numbers.
            let cast = scene::cast();
            let (cw, ch) = (get("w", 540.0) as u32, get("h", 760.0) as u32);
            let only = get("only", -1.0);
            let ks: Vec<usize> = if only >= 0.0 { vec![only as usize] } else { (0..6).collect() };
            let gap = 12u32;
            let (w, h) = (ks.len() as u32 * (cw + gap) + gap, 2 * (ch + gap) + gap);
            let mut img: Vec<u8> = [0x0b, 0x1a, 0x1e, 255].repeat((w * h) as usize);
            let mut t = text::Text::new(w, h);
            for who in 0..2u32 {
                for (i, &k) in ks.iter().enumerate() {
                    let r = scene::render_cell(&g, &cast[who as usize], &scene::state(who as usize, k), cw, ch);
                    let (x, y) = (gap + i as u32 * (cw + gap), gap + who * (ch + gap));
                    for row in 0..ch {
                        let d = (((y + row) * w + x) * 4) as usize;
                        img[d..d + cw as usize * 4].copy_from_slice(&r[(row * cw * 4) as usize..][..cw as usize * 4]);
                    }
                    t.line(FONT, scene::STATES[k], 34.0, x as f32 + cw as f32 * 0.5, (y + ch) as f32 - 22.0, [VELUAN, HASKAN][who as usize], 0.6);
                }
            }
            for (p, q) in img.chunks_exact_mut(4).zip(t.rgba.chunks_exact(4)) {
                let a = q[3] as f32 / 255.0;
                for c in 0..3 { p[c] = (p[c] as f32 * (1.0 - a) + q[c] as f32 * a) as u8; }
            }
            gpu::save(&args[2], w, h, &img);
        }
        _ => println!("usage: room OUT.png | sheet OUT.png | faces ROOM.png OUT.png | hands OUT.png | turns OUT.png | between OUT.png | time"),
    }
    println!("done {:?}", t0.elapsed());
}
