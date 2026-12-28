//! Draws the stage into picture files, for looking at and for measuring.
//!
//! cargo run --release -p interp_stage --example draw -- WHAT FILE.png
//! WHAT is one of: room, props, heads-left, heads-right, hands-left, hands-right, turn, nod, lean, speech, sizes, bench.
//! STAGE_QUALITY=low|medium|high and STAGE_SIZE=1920x1080 change how.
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
    let t = Instant::now();
    let sculpting = Sculpting::start();
    let mut seen = vec![];
    while !sculpting.ready() {
        seen.push(format!("{:.0}", sculpting.progress() * 100.0));
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    let mut st = Stage::with(&gpu, sculpting.finish());
    println!("{}: sculpted in {:?}, seen on the way: {}", gpu.name(), t.elapsed(), seen.join(" "));
    let q = match env("STAGE_QUALITY", "medium").as_str() {
        "low" => Quality::Low,
        "high" => Quality::High,
        _ => Quality::Medium,
    };
    let size = env("STAGE_SIZE", "1920x1080");
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
    st.quality(&gpu, Choice::Fixed(q));
    st.resize(&gpu, w, h);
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
        _ => {
            println!("I do not know how to draw {what}");
            return;
        }
    };
    sheet.save(&out);
}
