//! Pieces of the picture the game shows, side by side.

use interp_gfx::{Gpu, wgpu};
use interp_stage::{Detail, LOWER, Quality, Stage, View};

pub struct Press {
    gpu: Gpu,
    stage: Stage,
}
/// A piece of the picture.
#[derive(Clone, Copy)]
pub struct Cut {
    /// Left, right, bottom, top in centimetres at the people's distance.
    pub r: [f32; 4],
    pub w: u32,
    pub h: u32,
}
pub const ROOM: [f32; 4] = [-62.0, 62.0, -14.0, 52.0];

pub fn cut(r: [f32; 4], w: u32) -> Cut {
    Cut { r, w, h: (w as f32 * (r[3] - r[2]) / (r[1] - r[0])).round() as u32 }
}

impl Press {
    /// For cells like this one. They are printed twice as large where that is not too much, and made smaller.
    pub fn new(c: Cut) -> Press {
        let (gpu, _) = Gpu::new(|_| None, false).unwrap();
        let [l, r, _, _] = interp_stage::window(1920.0, 1080.0, LOWER);
        let wide = (c.w as f32 * 2.0 * (r - l) / (c.r[1] - c.r[0])).clamp(640.0, 1920.0);
        let size = (wide as u32 / 16 * 16, wide as u32 / 16 * 9);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let stage = Stage::start(&gpu, &[format], size, LOWER, Detail::Fixed(Quality::Medium)).finish();
        Press { gpu, stage }
    }
    pub fn draw(&mut self, v: &View, c: Cut) -> Vec<u8> {
        self.stage.print(&self.gpu, v);
        let px = self.stage.picture(&self.gpu);
        let (w, h) = self.stage.size();
        let [l, r, b, t] = interp_stage::window(w as f32, h as f32, LOWER);
        // Every pixel of the cell is the middle of what lies under it.
        let x = |i: f32| ((c.r[0] + (c.r[1] - c.r[0]) * i / c.w as f32 - l) / (r - l) * w as f32).clamp(0.0, w as f32);
        let y = |i: f32| ((t - c.r[3] + (c.r[3] - c.r[2]) * i / c.h as f32) / (t - b) * h as f32).clamp(0.0, h as f32);
        let mut out = Vec::with_capacity((c.w * c.h * 4) as usize);
        for j in 0..c.h {
            let (y0, y1) = (y(j as f32), y(j as f32 + 1.0));
            for i in 0..c.w {
                let (x0, x1) = (x(i as f32), x(i as f32 + 1.0));
                let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
                for yy in y0 as u32..(y1.ceil() as u32).max(y0 as u32 + 1).min(h) {
                    let wy = (y1.min(yy as f32 + 1.0) - y0.max(yy as f32)).max(1e-4);
                    for xx in x0 as u32..(x1.ceil() as u32).max(x0 as u32 + 1).min(w) {
                        let k = wy * (x1.min(xx as f32 + 1.0) - x0.max(xx as f32)).max(1e-4);
                        let at = ((yy * w + xx) * 4) as usize;
                        for (s, p) in sum.iter_mut().zip(&px[at..]) {
                            *s += *p as f32 * k;
                        }
                        n += k;
                    }
                }
                out.extend(sum.map(|s| (s / n.max(1e-6)) as u8));
                out.push(255);
            }
        }
        out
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
