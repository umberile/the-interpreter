//! The room and the two people in it, printed as a linocut.
//!
//! Everything is sculpted once by `Stage::new` and then posed, lit, carved and printed.
//! `chr::Pose` is everything the game may change about a person.

pub mod cast;
pub mod chr;
pub mod hand;
pub mod head;
pub mod light;
pub mod press;
pub mod props;
pub mod rib;
pub mod rig;
pub mod sdf;
pub mod table;

use glam::{Mat4, Vec3};
use interp_gfx::Gpu;
use press::*;
use sdf::*;

pub fn base_globals(vp: Mat4, cam: Vec3, lamp: Vec3) -> Globals {
    let mut g: Globals = bytemuck::Zeroable::zeroed();
    g.vp = vp.to_cols_array_2d();
    g.lvp = light_mats(lamp);
    g.lamp = [lamp.x, lamp.y, lamp.z, 0.1];
    g.cam = [cam.x, cam.y, cam.z, 1.0];
    g.fill = [0.0, 0.0, 1.0, 0.2];
    g.lamp2 = [1.0, 40.0, 1.0, 0.0];
    g.flags = [0.0, 6.0, 1.0, 0.0];
    g
}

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

pub struct Stage {
    pub cast: [chr::Asset; 2],
    pub press: Press,
}
impl Stage {
    pub fn new(gpu: &Gpu) -> Stage {
        let (a, b) = std::thread::scope(|s| {
            let a = s.spawn(|| chr::Asset::build(cast::prisoner()));
            let b = s.spawn(|| chr::Asset::build(cast::inspector()));
            (a.join().unwrap(), b.join().unwrap())
        });
        let press =
            Press::new(gpu, &[a.chart[0].clone(), a.chart[1].clone(), b.chart[0].clone(), b.chart[1].clone()], 1024);
        Stage { cast: [a, b], press }
    }
    pub fn person(&self, k: usize, p: &chr::Pose, hold: bool, geo: &mut chr::Geo, lamp: Vec3) -> CharU {
        use props::*;
        if k == 0 {
            self.cast[0].emit(p, geo, 1, SKIN_P, HAND_P, HAIR, COAT_P, KNIT, lamp)
        } else {
            let u = self.cast[1].emit(p, geo, 20, SKIN_I, HAND_I, HAIR, COAT_I, BLOUSE, lamp);
            if hold {
                let (a, b) = self.cast[1].pencil_line(p, 1);
                props::pencil(geo, &Mat4::IDENTITY, a, b, 39);
            }
            u
        }
    }

    /// The whole room as the mock-up had it.
    pub fn room(&self, gpu: &Gpu, pp: &chr::Pose, ip: &chr::Pose, w: u32, h: u32) -> Vec<u8> {
        let hh = 72.0;
        let top = 53.0;
        let hw = hh * w as f32 / h as f32 * 0.5;
        let mut g = globals(-hw, hw, top - hh, top, 0.0);
        let mut geo = chr::Geo::default();
        let (mut pp, mut ip) = (*pp, *ip);
        pp = self.cast[0].settle(&pp, 0, Some(1), 0.0, 0.35);
        ip = self.cast[1].settle(&ip, 0, None, 1.0, 0.0);
        ip.arm[1].pose = hand::pinch(&self.cast[1].spec.hand, &ip.arm[1].pose, 0.75);
        let tip = self.cast[1].pencil_line(&ip, 1).0;
        ip.arm[1].wrist.y -= tip.y - 1.0;
        // each looks at the other's nearer eye
        let (pe, ie) = (self.cast[0].eye(&pp, 1), self.cast[1].eye(&ip, 0));
        self.cast[0].look(&mut pp, ie);
        self.cast[1].look(&mut ip, pe);
        g.chars[0] = self.person(0, &pp, false, &mut geo, LAMP);
        g.chars[1] = self.person(1, &ip, true, &mut geo, LAMP);
        props::casters(&mut geo, 0.4);
        let n = geo.i.len();
        props::spectacles(&mut geo, &self.cast[1].head_mat(&ip), 38);
        props::scenery(&mut geo, BULB, 23.0 * 60.0 + 47.0);
        self.press.render(gpu, &Frame { g, v: &geo.v, i: &geo.i, cast: n, w, h, ss: 2, text: None }).0
    }
}

/// The picture frame at the characters' plane (z = 0), in centimetres above the table: an off-axis
/// (shift lens) projection keeps every upright of the room upright.
pub fn camera(cam: Vec3, l: f32, r: f32, b: f32, t: f32) -> Mat4 {
    let (n, f) = (4.0, 420.0);
    let k = n / cam.z;
    let (l, r, b, t) = ((l - cam.x) * k, (r - cam.x) * k, (b - cam.y) * k, (t - cam.y) * k);
    let m = Mat4::from_cols_array(&[
        2. * n / (r - l),
        0.,
        0.,
        0.,
        0.,
        2. * n / (t - b),
        0.,
        0.,
        (r + l) / (r - l),
        (t + b) / (t - b),
        f / (n - f),
        -1.,
        0.,
        0.,
        n * f / (n - f),
        0.,
    ]);
    m * Mat4::from_translation(-cam)
}

/// Where everything stands. The key light hangs a hand's width in front of the bulb that is drawn.
pub const CAM: Vec3 = Vec3::new(0., 42., 168.);
pub const BULB: Vec3 = Vec3::new(1.5, 44.0, 6.0);
pub const LAMP: Vec3 = Vec3::new(1.5, 41.5, 12.0);
pub fn globals(l: f32, r: f32, b: f32, t: f32, flag: f32) -> Globals {
    let mut g = base_globals(camera(CAM, l, r, b, t), CAM, LAMP);
    g.mats = materials();
    g.flags = [flag, 6.0, 1.0, 0.0];
    g.lamp[3] = 0.02;
    g.lamp2 = [1.25, 36.0, 1.1, 0.0];
    let f = v(0., 0.25, 1.0).normalize();
    g.fill = [f.x, f.y, f.z, 0.12];
    g
}
