//! Draws the stage into picture files, for looking at and for measuring.
//!
//! cargo run --release -p interp_stage --example draw -- WHAT FILE.png
//! WHAT is one of: room, props, moods-left, moods-right, heads-left, heads-right, small-left, small-right, lids-left, lids-right,
//! hands-left, hands-right, holds-left, holds-right, folder, lamp, turn, nod, lean, speech, sizes, bench.
//! STAGE_PEOPLE=FILE keeps the sculpted people there, so that the next time is quicker.
//! STAGE_QUALITY=draft|low|fair|medium|high and STAGE_SIZE=1920x1080 change how, STAGE_LOOK=1 shows it in clay.
use interp_gfx::Gpu;
use interp_stage::*;
use std::time::Instant;

struct Sheet {
    w: usize,
    h: usize,
    px: Vec<u8>,
}
impl Sheet {
    fn new(w: usize, h: usize) -> Sheet {
        Sheet { w, h, px: [70, 70, 70, 255].repeat(w * h) }
    }
    /// A piece of a picture, put down at `to`.
    fn lay(&mut self, from: &[u8], fw: usize, cut: [usize; 4], to: [usize; 2]) {
        for y in 0..cut[3].min(self.h.saturating_sub(to[1])) {
            let n = cut[2].min(self.w.saturating_sub(to[0]));
            let a = ((cut[1] + y) * fw + cut[0]) * 4;
            let b = ((to[1] + y) * self.w + to[0]) * 4;
            self.px[b..b + n * 4].copy_from_slice(&from[a..a + n * 4]);
        }
    }
    fn save(&self, file: &str) {
        interp_gfx::write_png(std::path::Path::new(file), self.w as u32, self.h as u32, &self.px).unwrap();
    }
}
/// Several views of the same cut of the window, in rows.
fn sheet(st: &mut Stage, gpu: &Gpu, views: &[View], per_row: usize, cut: [usize; 4], w: usize) -> Sheet {
    let gap = 6;
    let rows = views.len().div_ceil(per_row);
    let mut s = Sheet::new(per_row * (cut[2] + gap) - gap, rows * (cut[3] + gap) - gap);
    for (k, v) in views.iter().enumerate() {
        st.print(gpu, v);
        let px = st.picture(gpu);
        s.lay(&px, w, cut, [(k % per_row) * (cut[2] + gap), (k / per_row) * (cut[3] + gap)]);
    }
    s
}
/// The square of the window round somebody's head, for a window 1080 high.
fn head(st: &Stage, who: usize, half: usize) -> [usize; 4] {
    let v = cast::hero(&st.cast);
    let q = st.spot(st.cast[who].head_mat(&v.people[who]).transform_point3(glam::vec3(0., -1., 0.)));
    let c = |x: f32| (x as usize).saturating_sub(half);
    [c(q[0]), c(q[1]), half * 2, half * 2]
}

fn main() {
    let arg = |n: usize, d: &str| std::env::args().nth(n).unwrap_or(d.into());
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
    let (what, out) = (arg(1, "room"), arg(2, "out/stage.png"));
    let (gpu, _) = Gpu::new(|_| None, false).expect("no graphics driver");
    let q = Quality::named(&env("STAGE_QUALITY", "medium")).expect("draft, low, fair, medium or high");
    let size = env("STAGE_SIZE", "1920x1080");
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
    let t = Instant::now();
    let format = interp_gfx::wgpu::TextureFormat::Rgba8Unorm;
    let people = work::Sculpting::kept_in(std::env::var_os("STAGE_PEOPLE").map(Into::into));
    let loading = Stage::start_with(&gpu, &[format], (w, h), LOWER, Detail::Fixed(q), people);
    let mut seen = vec![];
    while !loading.ready() {
        seen.push(format!("{:.0}", loading.progress() * 100.0));
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let mut st = loading.finish();
    println!("{}: ready in {:.1?}, seen on the way: {}", gpu.name(), t.elapsed(), seen.join(" "));
    st.look = env("STAGE_LOOK", "0").parse().unwrap();
    let hero = cast::hero(&st.cast);
    let (wu, side) = (w as usize, what.ends_with("right") as usize);
    let sheet = match what.split('-').next().unwrap() {
        "room" => sheet(&mut st, &gpu, &[hero], 1, [0, 0, wu, h as usize], wu),
        "props" => {
            let mut views = vec![];
            let all = [
                vec![Thing::Typed, Thing::ChippedCup, Thing::Bread],
                vec![Thing::Letter, Thing::Soup],
                vec![Thing::Receipt, Thing::Tin, Thing::Cup],
                vec![Thing::Shoes, Thing::Pencil, Thing::Glasses],
                vec![Thing::Sheet],
                vec![],
            ];
            for (k, l) in all.into_iter().enumerate() {
                let mut v = hero.clone();
                v.room.things[Thing::Water as usize] = None;
                v.room.recording = k % 2 == 0;
                v.room.tower = k % 2 == 1;
                v.room.steam = k as f32 * 0.25;
                v.room.drift = k as f32 * 1.7;
                v.room.chin = k > 2;
                v.room.lines = 1.0 + 1.35 * k as f32;
                v.room.minutes += 47.0 * k as f32;
                l.iter().for_each(|t| v.room.put(*t));
                if k == 3 {
                    v.holds[1][1] = Hold::Nothing;
                    let m = st.cast[1].hand_mat(&v.people[1], 1);
                    v.room.put_at(Thing::Glasses, m * glam::Mat4::from_translation(glam::vec3(2.0, -4.0, 4.0)));
                }
                if k == 4 {
                    v.room.put_at(Thing::Sheet, Thing::Sheet.place().amount(0.6));
                    v.room.put_at(Thing::Folder, Thing::Folder.place().amount(0.5));
                }
                if k == 5 {
                    v.room.put_at(Thing::Pad, Thing::Pad.place().amount(0.55));
                    v.room.lamp = 0.5;
                }
                views.push(v);
            }
            sheet(&mut st, &gpu, &views, 2, [wu / 5, 0, wu * 4 / 5, h as usize * 5 / 6], wu)
        }
        "heads" => {
            let mut views = vec![];
            for (yaw, pitch) in [
                (-35., 0.),
                (-20., 0.),
                (0., 0.),
                (20., 0.),
                (35., 0.),
                (-35., 20.),
                (-15., 20.),
                (0., 20.),
                (15., 20.),
                (35., 20.),
                (-35., -20.),
                (-15., -20.),
                (0., -20.),
                (15., -20.),
                (35., -20.),
            ] {
                let mut v = hero.clone();
                let p = &mut v.people[side];
                (p.yaw, p.pitch, p.gaze) = (yaw, pitch, [0.0, 0.0]);
                views.push(v);
            }
            let c = head(&st, side, 190);
            sheet(&mut st, &gpu, &views, 5, c, wu)
        }
        "small" => {
            // small changes of a face, at the size they have in the window
            let f: [fn(&mut Pose); 9] = [
                |_| {},
                |p| p.brow_out = p.brow_out.map(|b| b + 0.5),
                |p| p.brow_in = p.brow_in.map(|b| b + 0.5),
                |p| p.brow_in = p.brow_in.map(|b| b - 0.6),
                |p| p.lid = p.lid.map(|l| l - 0.3),
                |p| p.lid = p.lid.map(|l| l + 0.3),
                |p| p.corner = p.corner.map(|c| c - 0.6),
                |p| p.corner = p.corner.map(|c| c + 0.8),
                |p| p.frown += 0.5,
            ];
            let views: Vec<View> = f
                .iter()
                .map(|f| {
                    let mut v = hero.clone();
                    f(&mut v.people[side]);
                    v
                })
                .collect();
            let mut c = head(&st, side, 130);
            c[1] += 50;
            sheet(&mut st, &gpu, &views, 3, c, wu)
        }
        "moods" => {
            // fear, doubt, patience, anger, grief, relief
            let views: Vec<View> = (0..6)
                .map(|k| {
                    let mut v = hero.clone();
                    v.people[side] = cast::sheet(side, k, &st.cast[side]);
                    v
                })
                .collect();
            let c = [if side == 0 { 0 } else { wu - 960 }, 0, 960, h as usize * 5 / 6];
            sheet(&mut st, &gpu, &views, 3, c, wu)
        }
        "lids" => {
            // from wide open to shut, and past it
            let views: Vec<View> = [1.6f32, 1.0, 0.8, 0.6, 0.4, 0.25, 0.1, 0.0, -0.5]
                .iter()
                .map(|l| {
                    let mut v = hero.clone();
                    v.people[side].lid = [*l; 2];
                    v
                })
                .collect();
            let mut c = head(&st, side, 100);
            c[1] -= 10;
            sheet(&mut st, &gpu, &views, 3, c, wu)
        }
        "lamp" => {
            let views: Vec<View> = [1.0f32, 0.6, 0.38, 0.2, 0.08, 0.0]
                .iter()
                .map(|l| {
                    let mut v = hero.clone();
                    v.room.lamp = *l;
                    v
                })
                .collect();
            let c = [0, 0, wu, h as usize * 5 / 6];
            sheet(&mut st, &gpu, &views, 2, c, wu)
        }
        "folder" => {
            let views: Vec<View> = [0.0f32, 0.2, 0.6, 1.2, 2.0, 2.8]
                .iter()
                .map(|a| {
                    let mut v = hero.clone();
                    v.room.things[Thing::Pad as usize] = None;
                    v.room.put_at(Thing::Folder, Thing::Folder.place().amount(*a));
                    v
                })
                .collect();
            let c = [wu * 11 / 20, h as usize * 2 / 5, wu * 3 / 10, h as usize * 2 / 5];
            sheet(&mut st, &gpu, &views, 3, c, wu)
        }
        "hands" => {
            let views: Vec<View> = (0..6)
                .map(|k| {
                    let p = cast::sheet(side, k, &st.cast[side]);
                    let mut v = hero.clone();
                    v.people[side] = p;
                    v.holds = [[Hold::Nothing; 2]; 2];
                    v
                })
                .collect();
            let c = [if side == 0 { 0 } else { wu - 960 }, 60, 960, 840];
            sheet(&mut st, &gpu, &views, 3, c, wu)
        }
        "holds" => {
            // near hand first, then the same things in the other one
            let all = [Hold::Cup, Hold::ChippedCup, Hold::Tin, Hold::Bread, Hold::Spoon, Hold::Paper];
            let mut views = vec![];
            for far in 0..env("STAGE_HANDS", "1").parse::<usize>().unwrap() {
                for h in all {
                    let mut v = hero.clone();
                    let m = st.cast[side].spec.root.inverse();
                    let x = if side == 0 { 1.0 } else { -1.0 };
                    let hand = (side + 1 + far) % 2;
                    let a = &mut v.people[side].arm[hand];
                    let at = glam::vec3(-24.0 * x, 11.0, 14.0 - 12.0 * far as f32);
                    a.wrist = m.transform_point3(at);
                    a.fingers = m.transform_vector3(glam::vec3(0.95 * x, 0.1, 0.1)).normalize();
                    a.back = m.transform_vector3(glam::vec3(-0.2 * x, 0.9, 0.3)).normalize();
                    a.pose = interp_stage::hand::GRIP;
                    v.holds[side][hand] = h;
                    v.holds[side][1 - hand] = Hold::Nothing;
                    views.push(v);
                }
            }
            let c = [if side == 0 { 260 } else { wu - 960 }, 300, 700, 560];
            sheet(&mut st, &gpu, &views, 3, c, wu)
        }
        "turn" | "nod" | "lean" | "speech" => {
            // twelve prints that follow each other, and under them what changed from one to the next
            let ease = |x: f32| x * x * (3.0 - 2.0 * x);
            let who = arg(3, "0").parse::<usize>().unwrap();
            let views: Vec<View> = (0..12)
                .map(|k| {
                    let t = ease(k as f32 / 11.0);
                    let mut v = hero.clone();
                    let p = &mut v.people[who];
                    match what.as_str() {
                        "turn" => p.yaw += if who == 0 { -24.0 } else { 24.0 } * t,
                        "nod" => p.pitch += 14.0 * (t * std::f32::consts::PI).sin(),
                        "lean" => p.lean[0] -= 9.0 * t,
                        _ => {
                            let a = [0.0, 0.35, 0.7, 0.4, 0.1, 0.5, 0.9, 0.6, 0.2, 0.0, 0.3, 0.1][k];
                            p.jaw = a;
                            p.wide = 0.3 - a * 0.4;
                            p.pitch += a * 1.5;
                            p.brow_out = [0.2 * a; 2];
                        }
                    }
                    v
                })
                .collect();
            let mut c = if what == "lean" { [who * 900, 100, 1000, 800] } else { head(&st, who, 160) };
            c[1] += if what == "speech" { 50 } else { 0 };
            let s = sheet(&mut st, &gpu, &views, 6, c, wu);
            let mut o = Sheet::new(s.w, s.h * 2 + 6);
            o.lay(&s.px, s.w, [0, 0, s.w, s.h], [0, 0]);
            let (cw, ch) = (c[2] + 6, c[3] + 6);
            for k in 1..12 {
                let at = |k: usize, x: usize, y: usize| (((k / 6) * ch + y) * s.w + (k % 6) * cw + x) * 4;
                for y in 0..c[3] {
                    for x in 0..c[2] {
                        let (a, b) = (at(k, x, y), at(k - 1, x, y));
                        let d = (0..3).map(|i| s.px[a + i].abs_diff(s.px[b + i])).max().unwrap();
                        let q = a + (s.h + 6) * s.w * 4;
                        o.px[q..q + 3].copy_from_slice(&[d; 3]);
                    }
                }
            }
            o
        }
        "sizes" => {
            // every shape of window, each made small enough to lie next to the others
            let all: [(u32, u32); 8] = [
                (960, 600),
                (1280, 720),
                (1366, 768),
                (1024, 768),
                (1920, 1200),
                (2560, 1080),
                (3440, 1440),
                (3840, 2160),
            ];
            let high = 420;
            let wide = |(w, h): (u32, u32)| (w * high / h) as usize;
            let row = |r: usize| all.iter().skip(r * 3).take(3).map(|s| wide(*s) + 6).sum::<usize>();
            let mut o = Sheet::new((0..3).map(row).max().unwrap(), 3 * (high as usize + 6));
            let mut x = 0;
            for (k, (w, h)) in all.into_iter().enumerate() {
                if k % 3 == 0 {
                    x = 0;
                }
                let t = Instant::now();
                st.resize(&gpu, w, h);
                st.print(&gpu, &hero);
                let px = st.picture(&gpu);
                println!("{w}x{h}: {:?}, {:.1} M samples", t.elapsed(), st.account().samples as f32 / 1e6);
                if let Ok(d) = std::env::var("STAGE_KEEP") {
                    interp_gfx::write_png(std::path::Path::new(&format!("{d}/{w}x{h}.png")), w, h, &px).unwrap();
                }
                let (nw, nh) = (wide((w, h)), high as usize);
                let mut small = vec![255u8; nw * nh * 4];
                for y in 0..nh {
                    for i in 0..nw {
                        // the mean of the pixels that fall on this one
                        let (y0, y1) = (y * h as usize / nh, ((y + 1) * h as usize).div_ceil(nh));
                        let (x0, x1) = (i * w as usize / nw, ((i + 1) * w as usize).div_ceil(nw).min(w as usize));
                        let mut sum = [0u32; 3];
                        for a in y0..y1 {
                            for b in x0..x1 {
                                (0..3).for_each(|c| sum[c] += px[(a * w as usize + b) * 4 + c] as u32);
                            }
                        }
                        let n = ((y1 - y0) * (x1 - x0)) as u32;
                        (0..3).for_each(|c| small[(y * nw + i) * 4 + c] = (sum[c] / n) as u8);
                    }
                }
                o.lay(&small, nw, [0, 0, nw, nh], [x, k / 3 * (nh + 6)]);
                x += nw + 6;
            }
            o
        }
        "bench" => {
            bench(&mut st, &gpu, &hero);
            return;
        }
        _ => {
            println!("I do not know how to draw {what}");
            return;
        }
    };
    sheet.save(&out);
}

/// What a print costs here, and in numbers that hold for any machine.
fn bench(st: &mut Stage, gpu: &Gpu, hero: &View) {
    let slow: Vec<_> = st.compiled().iter().map(|(n, ms)| format!("{n} {ms:.0}")).collect();
    println!("compiled, in milliseconds: {}", slow.join(", "));
    let mut poser = work::Poser::default();
    let m = st.model().clone();
    let mut old = poser.make(&m, Box::new(hero.clone()), Default::default());
    let mut bend = |what: &str, f: &dyn Fn(&mut View, f32)| {
        let mut ms = vec![];
        let mut sent = 0;
        for k in 0..12 {
            let mut v = hero.clone();
            f(&mut v, k as f32 + 1.0);
            let o = std::mem::take(&mut old);
            old = poser.make(&m, Box::new(v), o);
            ms.push(old.ms);
            sent = old.bent.iter().map(|b| b.2.len() * 20).sum();
        }
        ms.sort_by(f32::total_cmp);
        println!("bending, {what:<22} best {:5.1} ms, usual {:5.1} ms, {:4} kB of points", ms[0], ms[6], sent / 1024);
    };
    bend("nothing moves", &|_, _| {});
    bend("only the reels", &|v, k| v.room.reels += k * 0.1);
    bend("one face speaks", &|v, k| v.people[1].jaw = k * 0.07);
    bend("one head turns", &|v, k| v.people[0].yaw -= k);
    bend("one hand writes", &|v, k| v.people[1].arm[1].wrist.x += k * 0.1);
    bend("one person leans", &|v, k| v.people[0].lean[0] += k * 0.3);
    bend("everything moves", &|v, k| v.people.iter_mut().for_each(|p| p.breath += k * 0.05));
    let size = st.size();
    for q in Quality::ALL {
        let name = q.name();
        st.quality(gpu, Detail::Fixed(q));
        st.print(gpu, hero);
        let t = st.time(gpu, 4);
        let a = st.account();
        println!(
            "{name:<6} {}x{}: shadows {:.0}, carving {:.0}, contours and paper {:.0} ms; {:.2} M samples, {} + {} thousand triangles, {:.0} MB of textures, {:.0} MB of triangles",
            size.0,
            size.1,
            t[0],
            t[1],
            t[2],
            a.samples as f32 / 1e6,
            a.drawn.triangles / 1000,
            a.drawn.shadow_triangles / 1000,
            a.textures as f32 / 1048576.0,
            a.triangles as f32 / 1048576.0
        );
    }
    let target = gpu.target(size.0, size.1);
    let view = target.create_view(&Default::default());
    let mut best = f32::MAX;
    for k in 0..8 {
        let t = Instant::now();
        st.show(gpu, &view, target.format(), [k as f32 * 0.1, 0.3], 0.0);
        gpu.device.poll(interp_gfx::wgpu::PollType::wait_indefinitely()).ok();
        best = best.min(t.elapsed().as_secs_f32() * 1000.0);
    }
    println!("laying the print under the window: {best:.1} ms");
    // what an idle room costs: the reels turn and the kettle steams
    st.quality(gpu, Detail::Fixed(Quality::Medium));
    let mut v = hero.clone();
    v.room.steam = 0.8;
    st.print(gpu, &v);
    let mut best = f32::MAX;
    for _ in 0..4 {
        v.room.tick(0.08);
        let t = Instant::now();
        st.print(gpu, &v);
        gpu.device.poll(interp_gfx::wgpu::PollType::wait_indefinitely()).ok();
        best = best.min(t.elapsed().as_secs_f32() * 1000.0);
    }
    println!("only reels and steam: {best:.0} ms for {:.1} % of the picture", st.account().drawn.part * 100.0);
    // the game's own loop, with everybody moving
    let t = Instant::now();
    println!("left to itself it chooses {:?} in {:?}", st.quality(gpu, Detail::Auto), t.elapsed());
    for detail in [Detail::Fixed(Quality::Medium), Detail::Auto] {
        let q = st.quality(gpu, detail);
        st.print(gpu, hero);
        let (mut spent, mut whole, mut prints, mut k) = (vec![], vec![], 0, 0.0f32);
        let (begun, waited) = (Instant::now(), st.takes().unwrap_or_default());
        while prints < 8 {
            k += 1.0;
            let (t, before) = (Instant::now(), st.account().submitting);
            let mut v = hero.clone();
            v.people.iter_mut().for_each(|p| p.breath += (k * 0.1).sin() * 0.3);
            v.room.reels = k * 0.05;
            st.ask(&v);
            prints += st.work(gpu) as usize;
            st.show(gpu, &view, target.format(), [0.2; 2], 0.0);
            spent.push(t.elapsed().as_secs_f32() * 1000.0 - (st.account().submitting - before));
            gpu.device.poll(interp_gfx::wgpu::PollType::wait_indefinitely()).ok();
            whole.push(t.elapsed().as_secs_f32() * 1000.0);
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        let each = begun.elapsed().as_secs_f32() * 1000.0 / prints as f32;
        let frames = whole.len();
        let of = |v: &mut Vec<f32>| {
            v.sort_by(f32::total_cmp);
            format!("usual {:.1} ms, worst {:.1} ms", v[v.len() / 2], v[v.len() - 1])
        };
        println!("{q:?}: {each:.0} ms for a print, in {:.1} frames: {}", frames as f32 / prints as f32, of(&mut whole));
        println!("  the window's thread without the driver: {}", of(&mut spent));
        println!(
            "  shadows, carving, contours and paper: waited for {waited:.0?}, by the card's clock {:.0?}",
            st.takes().unwrap_or_default()
        );
    }
}
