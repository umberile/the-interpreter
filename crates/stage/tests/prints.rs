//! The stage prints what it is told, and nothing else. One small window on whatever graphics driver there is.
use interp_gfx::{Gpu, wgpu};
use interp_stage::*;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const W: u32 = 640;
const H: u32 = 360;

fn model() -> Arc<Model> {
    static MODEL: OnceLock<Arc<Model>> = OnceLock::new();
    MODEL.get_or_init(|| Arc::new(Model::rough())).clone()
}
fn fresh(gpu: &Gpu, w: u32, h: u32) -> Stage {
    let mut st = Stage::with(gpu, model());
    st.quality(gpu, Detail::Fixed(Quality::Low));
    st.resize(gpu, w, h);
    st
}
/// One press for all tests, one test at a time.
fn press() -> MutexGuard<'static, (Gpu, Stage)> {
    static PRESS: OnceLock<Mutex<(Gpu, Stage)>> = OnceLock::new();
    let p = PRESS.get_or_init(|| {
        let (gpu, _) = Gpu::new(|_| None, true).expect("a graphics driver, if only a software one");
        let st = fresh(&gpu, W, H);
        Mutex::new((gpu, st))
    });
    let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
    let (gpu, st) = &mut *g;
    st.resize(gpu, W, H);
    g
}
fn hero() -> View {
    cast::hero(&model().cast)
}
fn print(gpu: &Gpu, st: &mut Stage, v: &View) -> Vec<u8> {
    st.print(gpu, v);
    st.picture(gpu)
}
fn share(px: &[u8], f: impl Fn([i32; 3]) -> bool) -> f32 {
    let n = px.chunks_exact(4).filter(|p| f([p[0] as i32, p[1] as i32, p[2] as i32])).count();
    n as f32 / (px.len() / 4) as f32
}
fn red(p: [i32; 3]) -> bool {
    p[0] > 80 && p[1] * 5 < p[0] * 2
}
fn dark(p: [i32; 3]) -> bool {
    p[0] < 60
}
fn differ(a: &[u8], b: &[u8]) -> usize {
    assert_eq!(a.len(), b.len());
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a != b).count()
}

#[test]
fn a_print_has_every_ink_and_no_other() {
    let (gpu, st) = &mut *press();
    let px = print(gpu, st, &hero());
    let paper = share(&px, |p| p[0] > 210 && p[1] > 195 && p[2] > 160);
    let amber = share(&px, |p| p[0] > 190 && (100..160).contains(&p[1]) && p[2] < 70);
    let black = share(&px, dark);
    assert!((0.01..0.20).contains(&paper), "paper {paper}");
    assert!((0.05..0.35).contains(&amber), "amber {amber}");
    assert!((0.5..0.9).contains(&black), "black {black}");
    // every mixture of these inks is warm: nothing blue, green or grey can come out of them
    assert_eq!(share(&px, |p| p[1] > p[0] + 2 || p[2] > p[1] + 2), 0.0);
    assert!(px.chunks_exact(4).all(|p| p[3] == 255));
}

#[test]
fn red_is_the_recorder_and_nothing_else() {
    let (gpu, st) = &mut *press();
    let mut v = hero();
    v.room.recording = true;
    let on = print(gpu, st, &v);
    v.room.recording = false;
    let off = print(gpu, st, &v);
    assert!(share(&on, red) > 0.0005, "the light is on");
    assert_eq!(share(&off, red), 0.0, "the light is off");
}

#[test]
fn the_same_view_gives_the_same_print() {
    let (gpu, st) = &mut *press();
    let a = print(gpu, st, &hero());
    let mut v = hero();
    v.people[0].yaw += 20.0;
    v.people[1].arm[0].wrist.y += 3.0;
    v.room.put(Thing::Bread);
    v.holds[0][1] = Hold::Cup;
    let b = print(gpu, st, &v);
    assert!(differ(&a, &b) > 1000, "a different view shows");
    assert_eq!(differ(&a, &print(gpu, st, &hero())), 0, "and going back is going back");
}

/// Only what moved is bent and sent again. It must come out as if everything had been.
#[test]
fn a_change_prints_like_a_new_start() {
    let (gpu, st) = &mut *press();
    type Change = fn(&mut View);
    let changes: [(&str, Change); 7] = [
        // first what bends a whole person: it would hide something forgotten before it
        ("a lean", |v| v.people[1].lean[0] += 4.0),
        ("a head", |v| v.people[0].yaw -= 15.0),
        ("a jaw", |v| v.people[1].jaw = 0.6),
        ("an arm", |v| v.people[0].arm[1].wrist.y += 4.0),
        ("the hands", |v| v.holds[1][1] = Hold::Nothing),
        ("the glasses", |v| v.room.put(Thing::Glasses)),
        ("the room", |v| {
            v.room.minutes += 60.0;
            v.room.reels += 1.0;
            v.room.steam = 1.0;
            v.room.lamp = 0.7;
            v.room.tower = true;
            v.room.chin = true;
        }),
    ];
    let mut v = hero();
    st.print(gpu, &v);
    for (what, f) in changes {
        let before = st.picture(gpu);
        f(&mut v);
        let warm = print(gpu, st, &v);
        assert!(differ(&before, &warm) > 5, "{what} shows");
    }
    let warm = st.picture(gpu);
    let cold = print(gpu, &mut fresh(gpu, W, H), &v);
    assert_eq!(differ(&warm, &cold), 0, "something was not bent or sent again");
}

#[test]
fn nothing_new_costs_nothing() {
    let (gpu, st) = &mut *press();
    st.print(gpu, &hero());
    st.ask(&hero());
    assert!(!st.busy());
    assert!(!st.work(gpu));
}

/// While nobody moves only the reels, the steam and the hands of the clock are printed over. Nothing may show it.
#[test]
fn a_patch_is_not_seen() {
    let (gpu, st) = &mut *press();
    let mut v = hero();
    v.room.steam = 0.8;
    st.print(gpu, &v);
    let steps: [(&str, fn(&mut Room), f32); 6] = [
        ("the steam", |r| r.drift += 0.7, 0.10),
        ("less steam", |r| r.steam = 0.3, 0.10),
        ("the reels", |r| r.reels += 0.9, 0.10),
        ("the light", |r| r.recording = false, 0.04),
        ("the tower", |r| r.tower = true, 0.04),
        ("a minute", |r| (r.minutes, r.reels) = (r.minutes + 4.0, r.reels + 0.4), 0.14),
    ];
    for (what, f, most) in steps {
        let before = st.picture(gpu);
        f(&mut v.room);
        let patched = print(gpu, st, &v);
        let part = st.account().drawn.part;
        assert!(part > 0.0 && part < most, "{what}: {part} of the picture was printed");
        assert!(differ(&before, &patched) > 5, "{what} shows");
        st.time(gpu, 1); // prints everything
        assert_eq!(st.account().drawn.part, 1.0);
        assert_eq!(differ(&patched, &st.picture(gpu)), 0, "{what} looks different when all is printed");
    }
    v.room.flicker += 1.0; // still at full light: nothing to be seen, nothing to be done
    st.ask(&v);
    while st.busy() {
        assert!(!st.work(gpu));
    }
}

/// The last print stays under the window until there is a new one, and everything in it stays where it belongs.
#[test]
fn a_window_that_changes_is_never_empty() {
    let (gpu, st) = &mut *press();
    let v = hero();
    st.print(gpu, &v);
    let light = |st: &mut Stage, w: u32| {
        // the middle of the red light
        let px = st.picture(gpu);
        let (mut n, mut x, mut y) = (0.0, 0.0, 0.0);
        for (i, p) in px.chunks_exact(4).enumerate() {
            if !red([p[0] as i32, p[1] as i32, p[2] as i32]) {
                continue;
            }
            (n, x, y) = (n + 1.0, x + (i as u32 % w) as f32, y + (i as u32 / w) as f32);
        }
        assert!(n > 20.0, "the window is empty");
        [x / n, y / n]
    };
    type Change = fn(&Gpu, &mut Stage);
    let changes: [(u32, Change); 5] = [
        (800, |g, s| s.resize(g, 800, 500)),
        (500, |g, s| s.resize(g, 500, 400)),
        (500, |g, s| s.lower(g, 0.35)),
        (500, |g, s| {
            s.quality(g, Detail::Fixed(Quality::Medium));
        }),
        (900, |g, s| s.resize(g, 900, 380)),
    ];
    for (w, f) in changes {
        f(gpu, st);
        let old = light(st, w);
        assert!(!st.work(gpu), "it waits until the window is left alone");
        assert!(st.busy());
        let t = Instant::now();
        while !st.work(gpu) {
            light(st, w);
            std::thread::sleep(Duration::from_millis(20));
            assert!(t.elapsed() < Duration::from_secs(30), "it never ends");
        }
        let new = light(st, w);
        assert!((old[0] - new[0]).abs().max((old[1] - new[1]).abs()) < 1.0, "{old:?} moved to {new:?}");
        assert!(!st.busy());
    }
    st.resize(gpu, 0, 0); // put away
    assert_eq!(st.size(), (900, 380));
    st.lower(gpu, LOWER);
    st.quality(gpu, Detail::Fixed(Quality::Low));
}

/// Some drivers take long over a program. The log of every test run says how long, for whichever driver ran it.
#[test]
fn the_press_says_how_long_it_took_to_compile() {
    use std::io::Write;
    let (gpu, st) = &mut *press();
    let list: Vec<String> = st.compiled().iter().map(|(n, ms)| format!("{n} {ms:.0}")).collect();
    assert!(list.len() >= 13);
    // not through println, which the test runner keeps to itself
    writeln!(std::io::stderr(), "{} compiled, in milliseconds: {}", gpu.name(), list.join(", ")).unwrap();
}

/// Finding out how fast the machine is prints somebody. That must not be the first thing the player sees.
#[test]
fn measuring_leaves_nothing_behind() {
    let (gpu, _) = &mut *press();
    let mut st = fresh(gpu, 320, 200);
    let q = st.quality(gpu, Detail::Auto);
    assert!(!st.busy());
    assert_eq!(share(&st.picture(gpu), dark), 1.0);
    let v = hero();
    let a = print(gpu, &mut st, &v);
    assert!(share(&a, dark) < 0.9);
    let mut other = fresh(gpu, 320, 200);
    other.quality(gpu, Detail::Fixed(q));
    assert_eq!(differ(&a, &print(gpu, &mut other, &v)), 0);
}

/// The way the game does it: ask, and take one bite for every frame of the window. Where the times are known, a pass
/// that is too long is made in strips, and nobody may see where they meet.
#[test]
fn bites_make_the_same_print() {
    let (gpu, _) = &mut *press();
    let mut st = fresh(gpu, W, H);
    let mut v = hero();
    v.people[0].pitch += 6.0;
    let whole = print(gpu, &mut st, &v);
    for (known, calm) in [(false, false), (true, false), (true, true)] {
        if known {
            st.time(gpu, 1);
        }
        st.calm = calm;
        st.print(gpu, &hero());
        st.ask(&v);
        let (t, mut finished, mut bites) = (Instant::now(), 0, 0);
        while st.busy() {
            finished += st.work(gpu) as usize;
            bites += 1;
            std::thread::sleep(Duration::from_millis(1));
            assert!(t.elapsed() < Duration::from_secs(30), "it never ends");
        }
        assert_eq!(finished, 1);
        assert!(bites > 1, "a print in one go");
        assert_eq!(differ(&whole, &st.picture(gpu)), 0, "known {known}, calm {calm}, {bites} bites");
    }
}

/// Every width a strip can have, whatever this machine is like.
#[test]
fn strips_leave_no_seam() {
    let (gpu, _) = &mut *press();
    let mut st = fresh(gpu, W, H);
    let whole = print(gpu, &mut st, &hero());
    for share in [0.5, 0.37, 0.11, 0.0] {
        st.strips(gpu, share);
        assert_eq!(differ(&whole, &st.picture(gpu)), 0, "strips of {share}");
    }
}

#[test]
fn every_shape_of_window_shows_what_matters() {
    let (gpu, st) = &mut *press();
    let v = hero();
    let heads = [0, 1].map(|w| {
        let a = &model().cast[w];
        a.head_mat(&v.people[w]).transform_point3(glam::vec3(0.0, 0.0, 6.0))
    });
    let mut bare = v.clone();
    bare.room.take(Thing::Notebook);
    for (w, h) in [(960, 600), (800, 600), (640, 360), (1290, 540), (600, 600)] {
        st.resize(gpu, w, h);
        let px = print(gpu, st, &bare);
        assert_eq!(px.len(), (w * h * 4) as usize);
        let inside = |p: glam::Vec3, edge: f32| {
            let [x, y] = st.spot(p);
            let (mx, my) = (w as f32 * edge, h as f32 * edge);
            assert!(x > mx && x < w as f32 - mx && y > my && y < h as f32 - my, "{w}x{h}: {p} is at {x} {y}");
        };
        heads.iter().for_each(|p| inside(*p, 0.08));
        inside(glam::vec3(0.0, 0.0, 20.0), 0.08); // the table
        // the light is red, and nowhere near an edge
        let at: Vec<usize> = (0..(w * h) as usize)
            .filter(|i| red([px[i * 4] as i32, px[i * 4 + 1] as i32, px[i * 4 + 2] as i32]))
            .collect();
        assert!(at.len() > 20, "{w}x{h}: the light");
        for i in at {
            let (x, y) = (i as u32 % w, i as u32 / w);
            assert!(x > w / 5 && x < w * 4 / 5 && y > h / 5 && y < h * 4 / 5, "{w}x{h}: red at {x} {y}");
        }
        // the text goes here
        let low = &px[(w * (h - h / 6) * 4) as usize..];
        assert!(share(low, dark) > 0.97, "{w}x{h}: {} dark below", share(low, dark));
    }
}

#[test]
fn windows_of_every_format_get_the_same_colours() {
    use wgpu::TextureFormat as F;
    let (gpu, st) = &mut *press();
    let plain = print(gpu, st, &hero());
    for format in [F::Rgba8UnormSrgb, F::Bgra8Unorm, F::Bgra8UnormSrgb] {
        let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        st.show(gpu, &t.create_view(&Default::default()), format, [0.0; 2], 0.0);
        let mut px = gpu.read(&t);
        if matches!(format, F::Bgra8Unorm | F::Bgra8UnormSrgb) {
            px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        }
        let worst = px.iter().zip(&plain).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(worst <= 1, "{format:?} is off by {worst}");
    }
}

#[test]
fn a_glance_slides_the_print_and_never_past_its_edge() {
    let (gpu, st) = &mut *press();
    let still = print(gpu, st, &hero());
    let mut look = |g: [f32; 2]| {
        let t = gpu.target(W, H);
        st.show(gpu, &t.create_view(&Default::default()), t.format(), g, 0.0);
        gpu.read(&t)
    };
    let margin = (W as f32 * MARGIN[0]).ceil() as usize;
    let right = look([1.0, 0.0]);
    let w = W as usize;
    for y in 0..H as usize {
        let row = |p: &[u8], x0: usize, x1: usize| p[(y * w + x0) * 4..(y * w + x1) * 4].to_vec();
        assert_eq!(row(&right, 0, w - margin), row(&still, margin, w), "row {y}");
    }
    assert_eq!(look([5.0, 0.0]), right, "further than the margin is the margin");
}

#[test]
fn a_veil_inks_the_print_over() {
    let (gpu, st) = &mut *press();
    st.print(gpu, &hero());
    let t = gpu.target(W, H);
    st.show(gpu, &t.create_view(&Default::default()), t.format(), [0.0; 2], 1.0);
    assert_eq!(share(&gpu.read(&t), dark), 1.0);
}

/// An elbow finds its own place. It may not jump there while a chest breathes or a hand moves by a hair.
#[test]
fn elbows_do_not_jump() {
    let cast = [cast::prisoner(), cast::inspector()];
    type Move = fn(&mut Pose, f32);
    let moves: [(&str, Move); 7] = [
        ("breath", |p, t| p.breath = t * 2.0 - 1.0),
        ("lean", |p, t| p.lean[0] += 16.0 * t - 8.0),
        ("shoulder", |p, t| p.shoulder = [4.0 * t - 1.0; 2]),
        ("wrist up", |p, t| p.arm.iter_mut().for_each(|a| a.wrist.y += 16.0 * t)),
        ("wrist in", |p, t| p.arm.iter_mut().for_each(|a| a.wrist.x *= 1.3 - 0.6 * t)),
        ("wrist forward", |p, t| p.arm.iter_mut().for_each(|a| a.wrist.z += 12.0 * t - 6.0)),
        ("fingers", |p, t| {
            p.arm.iter_mut().for_each(|a| a.fingers = glam::Quat::from_rotation_y(0.9 * t - 0.45) * a.fingers)
        }),
    ];
    for (w, spec) in cast.iter().enumerate() {
        let hero = if w == 0 { cast::prisoner_hero() } else { cast::inspector_hero() };
        for (what, f) in &moves {
            const N: usize = 400;
            let mut last: Option<[[glam::Vec3; 3]; 2]> = None;
            for k in 0..=N {
                let mut p = hero;
                f(&mut p, k as f32 / N as f32);
                let now = [0, 1].map(|s| spec.arm(&p, s));
                if let Some(l) = last {
                    for s in 0..2 {
                        let d = (now[s][1] - l[s][1]).length();
                        assert!(d < 0.3, "person {w}, {what}: elbow {s} jumps {d} cm at {k}");
                    }
                }
                last = Some(now);
            }
        }
    }
}

#[test]
fn any_window_can_be_printed() {
    let lay = |size, quality| Lay { size, margin: MARGIN, lower: LOWER, quality, longest: 16384 };
    for size in
        [(16, 16), (960, 600), (1920, 1080), (2560, 1440), (3840, 2160), (5120, 1440), (7680, 2160), (15000, 700)]
    {
        let mut last = 0.0;
        for q in Quality::ALL {
            let l = lay(size, q);
            let ((w, h), (pw, ph)) = (l.samples(), l.print());
            assert!(w.max(h) <= 8191, "{size:?}: places of edges are kept in thirteen bits, {w} do not fit");
            assert!(l.millions() < 12.6 && w >= pw && h >= ph);
            assert!(l.millions() >= last, "{size:?}: more quality is more samples");
            last = l.millions();
        }
        let small = Lay { longest: 4096, ..lay(size, Quality::High) };
        assert!(small.samples().0.max(small.samples().1) <= 4096);
        // the same window lies in its own print where its margin says
        let l = lay(size, Quality::Medium);
        let (at, step) = l.in_print(&l, [0.0; 2]);
        assert!((at[0] / step[0] - l.margins().0 as f32).abs() < 1e-2, "{at:?} {step:?}");
    }
    assert!(lay((2560, 1440), Quality::High).side() > 1.3, "there is something between one sample and four");
    assert_eq!(lay((1920, 1080), Quality::High).side(), 2.0);
    Quality::ALL.iter().for_each(|q| assert_eq!(Quality::named(q.name()), Some(*q)));
    assert_eq!(Quality::named("finest"), None);
}

#[test]
fn any_window_is_laid_out_round_the_table() {
    for (w, h) in [(960., 600.), (1024., 768.), (1920., 1080.), (3440., 1440.), (5120., 1440.), (900., 1200.)] {
        for lower in [0.0, LOWER, 0.4] {
            let [l, r, b, t] = window(w, h, lower);
            assert!(((r - l) / (t - b) - w / h).abs() < 1e-3, "nothing is stretched");
            assert!(r - l > 113.9 && t >= 53.0 && b < -4.9, "{w}x{h}: {l} {r} {b} {t}");
            assert!((-5.0 - b) / (t - b) > lower - 1e-3, "{w}x{h}: room for the text");
        }
    }
}

/// The square of the print round a point, as wide as `r` tenths of the window's height.
fn round(st: &Stage, px: &[u8], at: glam::Vec3, r: f32) -> Vec<u8> {
    let ([x, y], w) = (st.spot(at), st.size().0 as usize);
    let r = (st.size().1 as f32 * r * 0.1) as i32;
    let clip = |a: f32, r: i32, n: usize| (a as i32 + r).clamp(0, n as i32) as usize;
    let (x0, x1) = (clip(x, -r, w), clip(x, r, w));
    (clip(y, -r, px.len() / 4 / w)..clip(y, r, px.len() / 4 / w))
        .flat_map(|y| px[(y * w + x0) * 4..(y * w + x1) * 4].iter().copied())
        .collect()
}
fn face(st: &Stage, v: &View, who: usize) -> glam::Vec3 {
    st.cast[who].head_mat(&v.people[who]).transform_point3(glam::vec3(0.0, -1.0, 7.0))
}
fn half(p: [i32; 3]) -> bool {
    let inks = [[17, 14, 13], [213, 130, 30], [236, 221, 189], [199, 33, 22]];
    inks.iter().all(|i| (0..3).map(|k| (p[k] - i[k]).abs()).max().unwrap() > 26)
}

#[test]
fn a_lid_at_nothing_shuts_the_eye() {
    let (gpu, st) = &mut *press();
    for who in 0..2 {
        // where a shut eye looks cannot be seen
        let mut v = hero();
        let mut look = |lid: f32, x: f32| {
            (v.people[who].lid, v.people[who].gaze) = ([lid; 2], [x, 0.0]);
            print(gpu, st, &v)
        };
        assert_eq!(differ(&look(0.0, -20.0), &look(0.0, 20.0)), 0, "{who} looks through the lid");
        assert!(differ(&look(0.9, -20.0), &look(0.9, 20.0)) > 12, "{who} has no gaze");
    }
}

#[test]
fn small_feelings_show() {
    let (gpu, st) = &mut *press();
    st.resize(gpu, 960, 540);
    let small: [(&str, fn(&mut Pose)); 6] = [
        ("outer brows", |p| p.brow_out = p.brow_out.map(|b| b + 0.5)),
        ("inner brows", |p| p.brow_in = p.brow_in.map(|b| b + 0.5)),
        ("lids", |p| p.lid = p.lid.map(|l| l - 0.3)),
        ("mouth down", |p| p.corner = p.corner.map(|c| c - 0.6)),
        ("mouth up", |p| p.corner = p.corner.map(|c| c + 0.6)),
        ("frown", |p| p.frown += 0.5),
    ];
    for who in 0..2 {
        let v = hero();
        let at = face(st, &v, who);
        let whole = print(gpu, st, &v);
        let rest = round(st, &whole, at, 1.4);
        for (name, f) in small {
            let mut v = v.clone();
            f(&mut v.people[who]);
            let px = print(gpu, st, &v);
            let n = differ(&round(st, &px, at, 1.4), &rest);
            assert!(n * 200 > rest.len() / 4, "{who}: {name} changes {n} of {} pixels", rest.len() / 4);
        }
    }
}

#[test]
fn a_hand_shows_what_it_holds() {
    let (gpu, st) = &mut *press();
    st.resize(gpu, 480, 270);
    let all = [Hold::Cup, Hold::ChippedCup, Hold::Tin, Hold::Bread, Hold::Spoon, Hold::Paper];
    for (who, side) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let mut prints: Vec<Vec<u8>> = vec![];
        for h in all {
            let mut v = hero();
            v.holds = [[Hold::Nothing; 2]; 2];
            v.holds[who][side] = h;
            prints.push(print(gpu, st, &v));
        }
        for a in 0..all.len() {
            for b in 0..a {
                let n = differ(&prints[a], &prints[b]);
                let least = if a == 1 { 12 } else { 140 }; // the chip is only a bite out of the same cup
                assert!(n > least, "{who} {side}: {a} and {b} differ by {n} pixels");
            }
        }
    }
}

#[test]
fn without_the_lamp_there_is_the_recorder_and_the_window() {
    let (gpu, st) = &mut *press();
    let mut v = hero();
    v.room.recording = true;
    let mut lit = vec![];
    for lamp in [1.0, 0.4, 0.1, 0.0] {
        v.room.lamp = lamp;
        lit.push(share(&print(gpu, st, &v), |p| !dark(p) && !red(p)));
    }
    assert!(lit.windows(2).all(|w| w[0] > w[1]), "every step is darker: {lit:?}");
    assert!(lit[3] < 0.02, "still lit: {lit:?}");
    v.room.recording = false;
    let px = print(gpu, st, &v);
    // the window is in the upper left quarter; everything else is black
    let w = W as usize * 4;
    let rest: Vec<u8> = px
        .chunks_exact(w)
        .enumerate()
        .flat_map(|(y, r)| r[if y < H as usize / 3 { w / 12 * 4 } else { 0 }..].to_vec())
        .collect();
    assert_eq!(share(&rest, |p| !dark(p)), 0.0);
}

#[test]
fn no_half_tones_on_the_folder() {
    let (gpu, st) = &mut *press();
    st.resize(gpu, 960, 540);
    for open in [0.3, 0.6, 1.2, 1.8] {
        let mut v = hero();
        v.room.things[Thing::Pad as usize] = None;
        v.room.put_at(Thing::Folder, Thing::Folder.place().amount(open));
        let px = print(gpu, st, &v);
        let at = Thing::Folder.place().at.transform_point3(glam::vec3(0.0, 6.0, 0.0));
        let n = share(&round(st, &px, at, 1.2), half);
        assert!(n < 0.12, "open by {open}: {n} of it is neither ink nor paper");
    }
}
