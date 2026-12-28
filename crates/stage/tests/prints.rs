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

/// The way the game does it: ask, and take one bite for every frame of the window.
#[test]
fn bites_make_the_same_print() {
    let (gpu, st) = &mut *press();
    let mut v = hero();
    v.people[0].pitch += 6.0;
    let whole = print(gpu, st, &v);
    st.print(gpu, &hero());
    st.ask(&v);
    let (t, mut finished) = (Instant::now(), 0);
    while st.busy() {
        finished += st.work(gpu) as usize;
        std::thread::sleep(Duration::from_millis(1));
        assert!(t.elapsed() < Duration::from_secs(30), "it never ends");
    }
    assert_eq!(finished, 1);
    assert_eq!(differ(&whole, &st.picture(gpu)), 0);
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
