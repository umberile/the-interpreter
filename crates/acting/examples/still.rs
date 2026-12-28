//! Scratch: single poses.
use glam::*;
use interp_acting::body::*;
use interp_acting::hold::*;
use interp_acting::look::*;
use interp_acting::sit::*;
use interp_sim::Who;
use interp_stage::chr::{Geo, Pose};
use interp_stage::press::Frame;
use interp_stage::*;

pub fn pose(p: &Person, look: &Look, holds: &[Hold; 2], over: Option<usize>, arch: Option<[f32; 2]>) -> Pose {
    let zero = interp_stage::cast::NEUTRAL.arm;
    let mut q = look.pose(p.who, [0.0; 2], zero);
    let mut h = [p.resolve(&holds[0], 0, &q), p.resolve(&holds[1], 1, &q)];
    if let Some(a) = arch {
        let o = over.map(|o| 1 - o).unwrap_or(0);
        for s in [o, 1 - o] {
            let other = h[1 - s];
            h[s].pose = p.settle(&h[s], s, (over == Some(s)).then_some(&other), 0.0, a[s]);
        }
    }
    let solid = Solid::new(p, &q);
    let st = [p.sticks(&h[0], 0), p.sticks(&h[1], 1)];
    let gap = between(&st[0], &st[1]).0;
    print!("{:?} hands {gap:.1}", p.who);
    for s in 0..2 {
        let o = own(p.who, s);
        let sh = p.spec.shoulder_at(&q, o);
        let e = elbow(p, &solid, sh, &h[s], s, None);
        q.arm[o] = p.arm(&h[s], e);
        let j = p.spec.arm(&q, o);
        let bend = (j[2] - j[1]).normalize().dot(h[s].turn * Vec3::Z).acos().to_degrees();
        print!(
            " | {} table {:.1} body {:.1} reach {:.0}/{:.0} bend {bend:.0} elbow {:.0},{:.0},{:.0}",
            ["far", "near"][s],
            solid.lowest(&st[s]),
            solid.deepest(&st[s]).0,
            (h[s].at - sh).length(),
            p.spec.upper + p.spec.fore,
            j[1].x,
            j[1].y,
            j[1].z,
        );
    }
    println!();
    q
}
pub fn draw(stage: &Stage, gpu: &interp_gfx::Gpu, a: &Pose, b: &Pose, r: [f32; 4], w: u32, h: u32, ss: u32) -> Vec<u8> {
    let mut g = globals(r[0], r[1], r[2], r[3], 0.0);
    let mut geo = Geo::default();
    g.chars[0] = stage.person(0, a, false, &mut geo, LAMP);
    g.chars[1] = stage.person(1, b, false, &mut geo, LAMP);
    props::casters(&mut geo, 0.4);
    let n = geo.i.len();
    props::spectacles(&mut geo, &stage.cast[1].head_mat(b), 38);
    props::scenery(&mut geo, BULB, 23.0 * 60.0 + 47.0);
    stage.press.render(gpu, &Frame { g, v: &geo.v, i: &geo.i, cast: n, w, h, ss, text: None }).0
}
pub fn sheet(cells: &[Vec<u8>], w: u32, h: u32, cols: u32) -> (Vec<u8>, u32, u32) {
    let rows = (cells.len() as u32).div_ceil(cols);
    let (tw, th) = (w * cols, h * rows);
    let mut o = vec![255u8; (tw * th * 4) as usize];
    for (k, c) in cells.iter().enumerate() {
        let (x, y) = (k as u32 % cols * w, k as u32 / cols * h);
        for r in 0..h {
            let d = (((y + r) * tw + x) * 4) as usize;
            let s = (r * w * 4) as usize;
            o[d..d + w as usize * 4].copy_from_slice(&c[s..s + w as usize * 4]);
        }
    }
    (o, tw, th)
}

fn main() {
    let (gpu, _) = interp_gfx::Gpu::new(|_| None, false).unwrap();
    let stage = Stage::new(&gpu);
    let p = [Person::new(Who::Prisoner), Person::new(Who::Inspector)];
    let out = std::env::args().nth(1).unwrap();
    let mut cells = vec![];
    let m = [Mood::Patience, Mood::Doubt, Mood::Fear, Mood::Fear, Mood::Anger, Mood::Grief, Mood::Relief];
    let m2 = [Mood::Patience, Mood::Patience, Mood::Doubt, Mood::Patience, Mood::Anger, Mood::Grief, Mood::Relief];
    let (a, b) = (sits(Who::Prisoner), sits(Who::Inspector));
    for k in 0..7 {
        println!("{} / {}", a[k].name, b[k].name);
        let mut l = mood(Who::Prisoner, m[k]);
        l.yaw = 20.0;
        let q0 = pose(&p[0], &l, &a[k].hands, a[k].over, Some(a[k].arch));
        let mut l = mood(Who::Inspector, m2[k]);
        l.yaw = 20.0;
        let q1 = pose(&p[1], &l, &b[k].hands, b[k].over, Some(b[k].arch));
        cells.push(draw(&stage, &gpu, &q0, &q1, [-64.0, 64.0, -10.0, 53.0], 640, 315, 2));
    }
    let (px, w, h) = sheet(&cells, 640, 315, 2);
    interp_gfx::write_png(std::path::Path::new(&out), w, h, &px).unwrap();
}
