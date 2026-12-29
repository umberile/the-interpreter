//! Small pictures of the room without its picture frame or captions, with the things that move.

use glam::*;
use interp_acting::room;
use interp_acting::things::{Kind, Thing, home};
use interp_gfx::Gpu;
use interp_sim::Who;
use interp_stage::chr::{Geo, Pose};
use interp_stage::press::Frame;
use interp_stage::props::{self, DARK, LIGHT, METAL, PAPER, WOOD};
use interp_stage::*;

pub struct View {
    pub gpu: Gpu,
    pub stage: Stage,
}
#[derive(Clone, Copy)]
pub struct Cut {
    /// Left, right, bottom, top in centimetres.
    pub r: [f32; 4],
    pub w: u32,
    pub h: u32,
}
pub const ROOM: [f32; 4] = [-64.0, 64.0, -19.0, 53.0];

pub fn cut(r: [f32; 4], w: u32) -> Cut {
    Cut { r, w, h: (w as f32 * (r[3] - r[2]) / (r[1] - r[0])).round() as u32 }
}

impl View {
    pub fn new() -> View {
        let (gpu, _) = Gpu::new(|_| None, false).unwrap();
        let stage = Stage::new(&gpu);
        View { gpu, stage }
    }
    pub fn draw(&self, poses: [Option<&Pose>; 2], things: &[Thing], minutes: f32, reel: f32, c: Cut) -> Vec<u8> {
        let mut g = globals(c.r[0], c.r[1], c.r[2], c.r[3], 0.0);
        let mut geo = Geo::default();
        let mut skull = None;
        for k in 0..2 {
            if let Some(p) = poses[k] {
                g.chars[k] = self.stage.person(k, p, false, &mut geo, LAMP);
                if k == 1 {
                    skull = Some(self.stage.cast[1].head_mat(p));
                }
            }
        }
        for t in things {
            solid(&mut geo, t, 45);
        }
        if !things.iter().any(|t| t.kind == Kind::Kettle) {
            solid(&mut geo, &Thing { kind: Kind::Kettle, at: home(Kind::Kettle), amount: 0.0 }, 45);
        }
        // The top of the stove it stands on.
        let hob = Mat4::from_translation(room::KETTLE + vec3(3.0, -14.5, -2.0));
        geo.boxm(&hob, vec3(0.0, -0.6, 0.0), vec3(17.0, 0.8, 12.5), DARK, 44);
        geo.boxm(&hob, vec3(0.0, 0.25, 12.4), vec3(17.0, 0.12, 0.3), LIGHT, 44);
        props::casters(&mut geo, reel);
        let n = geo.i.len();
        let off = things.iter().find(|t| t.kind == Kind::Glasses).map(|t| t.at);
        if let Some(m) = off.or(skull) {
            props::spectacles(&mut geo, &m, 38);
        }
        props::scenery(&mut geo, BULB, minutes);
        let f = Frame { g, v: &geo.v, i: &geo.i, cast: n, w: c.w, h: c.h, ss: 2, text: None };
        self.stage.press.render(&self.gpu, &f).0
    }
}

/// Plain stand-ins for the things of the table: only their size and place are meant.
fn solid(g: &mut Geo, t: &Thing, id: u32) {
    let m = t.at;
    match t.kind {
        Kind::Pencil => props::pencil(g, &m, Vec3::ZERO, vec3(0.0, 16.6, 0.0), id),
        Kind::Glasses => {}
        Kind::CupHers | Kind::CupHis => {
            let (r, h) = room::cup_size(if t.kind == Kind::CupHers { Who::Inspector } else { Who::Prisoner });
            g.lathe(
                &m,
                &[(r * 0.8, 0.0), (r, h * 0.5), (r * 1.06, h), (r * 0.95, h), (0.0, h - 1.0)],
                24,
                LIGHT,
                id + 2,
            );
        }
        Kind::Bread => g.boxm(&m, Vec3::ZERO, vec3(3.4, 1.8, 2.4), LIGHT, id + 3),
        Kind::Kettle => {
            let k = m * Mat4::from_translation(vec3(0.0, -14.2, 0.0));
            let body = [(6.4, 0.0), (7.4, 1.5), (6.9, 5.0), (4.0, 8.3), (1.0, 9.4), (0.0, 10.4)];
            g.lathe(&k, &body, 32, METAL, id + 4);
            let spout = [(vec3(6.4, 2.6, 0.0), 1.5), (vec3(8.6, 4.2, 0.0), 1.15), (vec3(11.3, 7.5, 0.0), 0.8)];
            g.pipe(&k, &spout, 10, METAL, id + 4);
            let arc: Vec<(Vec3, f32)> = (0..=10)
                .map(|i| (i as f32 / 10.0 * std::f32::consts::PI).sin_cos())
                .map(|(s, c)| (vec3(c * 5.6, 7.6 + s * 6.6, 0.0), 0.42))
                .collect();
            g.pipe(&k, &arc, 8, METAL, id + 5);
            if t.amount > room::TIPPED {
                // Water, for looking at: where the spout is and how high the cup.
                let from = m.transform_point3(room::SPOUT);
                let to = vec3(from.x, 6.0, from.z);
                g.pipe(&Mat4::IDENTITY, &[(from, 0.25), (to, 0.25)], 6, LIGHT, id + 6);
            }
        }
        Kind::Folder => {
            let hinge = m * Mat4::from_translation(vec3(-10.5, 0.6, 0.0)) * Mat4::from_rotation_z(t.amount);
            g.boxm(&hinge, vec3(10.6, 0.3, 0.0), vec3(10.6, 0.1, 7.5), WOOD, id + 6);
        }
        Kind::Page => {
            let hinge = m * Mat4::from_translation(vec3(-7.6, 0.1, 0.0)) * Mat4::from_rotation_z(t.amount * 2.9);
            g.boxm(&hinge, vec3(7.6, 0.05, 0.0), vec3(7.6, 0.04, 5.8), PAPER, id + 7);
        }
        Kind::Sheet => {
            let f = t.amount.clamp(0.0, 2.0);
            let w = 7.0 * (1.0 - f / 3.0);
            g.boxm(&m, vec3(w - 7.0, 0.05 + 0.05 * f, 0.0), vec3(w, 0.05 + 0.05 * f, 5.0), PAPER, id + 8);
        }
    }
}

/// Pictures side by side.
pub fn sheet(cells: &[Vec<u8>], c: Cut, cols: u32, gap: u32) -> (Vec<u8>, u32, u32) {
    let rows = (cells.len() as u32).div_ceil(cols);
    let (cw, ch) = (c.w + gap, c.h + gap);
    let (tw, th) = (cw * cols, ch * rows);
    let mut o = [150u8, 140, 125, 255].repeat((tw * th) as usize);
    for (k, px) in cells.iter().enumerate() {
        let (x, y) = (k as u32 % cols * cw, k as u32 / cols * ch);
        for r in 0..c.h {
            let d = (((y + r) * tw + x) * 4) as usize;
            let s = (r * c.w * 4) as usize;
            o[d..d + c.w as usize * 4].copy_from_slice(&px[s..s + c.w as usize * 4]);
        }
    }
    (o, tw, th)
}
