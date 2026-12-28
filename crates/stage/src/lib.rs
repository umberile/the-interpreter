//! The room and the two people in it, printed as a linocut.
//!
//! ```text
//! let sculpting = Sculpting::start();             // three seconds on other threads; `progress()` for the title page
//! let mut stage = Stage::with(&gpu, sculpting.finish());
//! stage.resize(&gpu, width, height);              // whenever the window changes
//! stage.quality(&gpu, Detail::Auto);              // after the size is known: it measures
//! // about twelve times a second, while something moves:
//! stage.ask(&View { people, holds, room });       // costs nothing: another thread bends the people
//! // every frame of the window:
//! stage.work(&gpu);                               // one bite of the next print
//! stage.show(&gpu, &target, format, glance, veil);
//! ```
//! `View` is everything there is to say about the picture; the same view always gives the same print.

pub mod body;
pub mod cast;
pub mod chr;
pub mod geo;
pub mod hand;
pub mod head;
pub mod light;
pub mod press;
pub mod props;
pub mod rib;
pub mod rig;
pub mod room;
pub mod sdf;
pub mod work;

pub use chr::{Arm, Pose};
pub use press::Quality;
pub use room::{Hold, Place, Room, Thing};
pub use work::{Model, Sculpting};

use glam::{Mat4, Vec3};
use interp_gfx::{Gpu, wgpu};
use press::*;
use sdf::v;
use std::sync::Arc;
use work::{Helper, Made};

/// Everything the game says about the picture.
#[derive(Clone, PartialEq, Debug)]
pub struct View {
    /// The prisoner, then the inspector. Final poses: fingers settled, eyes aimed.
    pub people: [Pose; 2],
    /// What each hand holds, own left first. A hand closes on a pencil or a cup by itself.
    pub holds: [[Hold; 2]; 2],
    pub room: Room,
}
/// Who decides how fine the print is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    /// Print a few times now, measure, and take the finest this machine does comfortably.
    Auto,
    Fixed(Quality),
}

fn materials() -> [MatU; props::MATERIALS] {
    use props::*;
    // key: tone where cutting starts / tone fully cleared / pitch cm / cut length cm
    // amb: amber starts to clear / fully cleared / pitch factor;  ext: kind, fill share, -, contour strength
    let m = |k: [f32; 4], a: [f32; 3], e: [f32; 4]| MatU { key: k, amb: [a[0], a[1], a[2], 0.], ext: e };
    let mut t = [MatU::default(); props::MATERIALS];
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
    t[RED as usize] = m([0., 1., 1., 1.], [0., 1., 1.], [5., 0., 0., 0.]);
    t[GLASS as usize] = m([0., 1., 1., 1.], [0., 1., 1.], [6., 0., 0., 0.5]);
    t[DARK as usize] = m([0.7, 1.6, 0.6, 6.0], [1.5, 2.0, 1.0], [0., 0.0, 0., 0.7]);
    t[LIGHT as usize] = m([0.10, 0.45, 0.5, 5.0], [0.45, 0.8, 1.0], [0., 0.6, 0., 0.8]);
    t[WOOD as usize] = m([0.12, 0.5, 0.5, 8.0], [0.9, 1.3, 1.0], [0., 0.4, 0., 0.8]);
    t[NOTE as usize] = m([0.16, 0.85, 0.6, 8.0], [0.9, 1.3, 1.0], [8., 0.0, 0., 0.8]);
    t[LINE as usize] = m([0.08, 1., 1., 1.], [0., 1., 1.], [10., 0., 0., 0.]);
    t[CUT as usize] = m([0.0, 1., 1., 1.], [0., 1., 1.], [4., 0., 0., 0.]);
    t[SHADE as usize] = m([0.10, 0.75, 1.1, 14.0], [0.9, 1.4, 1.0], [0., 1.9, 0.5, 1.0]);
    t[INSIDE as usize] = m([0., 1., 1., 1.], [0., 1., 1.], [11., 0., 0., 0.8]);
    t[RIB as usize] = m([0.10, 0.75, 1., 1.], [0.55, 0.56, 1.], [12., 0., 0., 1.]);
    t[REEL as usize] = m([0.08, 0.4, 0.5, 5.0], [0.3, 0.6, 1.0], [9., 0.4, 0., 0.8]);
    t[INKED as usize] = m([0., 0., 1., 1.], [0., 1., 1.], [4., 0., 0., 0.]);
    t[IRON as usize] = m([0.10, 0.9, 0.9, 7.0], [1.4, 2.0, 1.0], [0., 0.5, 0.3, 0.9]);
    t[LEATHER as usize] = m([0.12, 0.55, 0.45, 4.0], [0.95, 1.4, 1.0], [0., 0.5, 0.2, 1.]);
    t[CRUST as usize] = m([0.18, 0.8, 0.55, 4.0], [1.6, 2.2, 1.0], [0., 0.5, 0.5, 1.]);
    t[INSIDE_CUP as usize] = m([0.10, 0.6, 0.5, 4.0], [0.7, 1.2, 1.0], [0., 0.6, 0., 0.8]);
    t[ENAMEL as usize] = m([0.06, 0.40, 0.5, 5.0], [0.45, 0.8, 1.0], [0., 2.4, 0.2, 0.9]);
    t
}

/// How much more is printed than the window shows, on each side, as a part of its width and height.
pub const MARGIN: [f32; 2] = [0.045, 0.035];
/// Part of the window's height kept dark below the table for the text, unless `lower` says otherwise.
pub const LOWER: f32 = 0.2;
/// What has to be in the picture whatever the window's shape: from the top of the clock to the near edge of the
/// table, and from the prisoner's hands to the inspector's elbow. Centimetres at the people's distance.
const TOP: f32 = 53.0;
const FRONT: f32 = -5.0;
const WIDE: f32 = 114.0;

/// Left, right, bottom and top of the window, in centimetres at the people's distance.
pub fn window(w: f32, h: f32, lower: f32) -> [f32; 4] {
    let mut high = (TOP - FRONT) / (1.0 - lower.clamp(0.0, 0.6));
    let need = WIDE * h / w;
    let more = (need - high).max(0.0);
    high += more;
    // a tall window gives most of what is left over to the text
    let top = TOP + more * 0.3;
    let half = high * w / h * 0.5;
    [-half, half, top - high, top]
}

pub struct Stage {
    pub cast: Arc<[chr::Asset; 2]>,
    model: Arc<Model>,
    press: Press,
    helper: Helper,
    size: (u32, u32),
    margin: [f32; 2],
    lower: f32,
    quality: Quality,
    /// The newest view asked for, and whether it still has to go to the helper.
    asked: Option<Box<View>>,
    waiting: bool,
    /// Bent and waiting for the press.
    next: Option<Made>,
    /// On the press or printed.
    now: Option<(Box<View>, [body::Drawn; 2])>,
    again: bool,
    /// Milliseconds the helper needed for the last print, and what it drew.
    pub last_ms: f32,
}

impl Stage {
    /// Sculpt and set up in one go. Takes seconds; the game uses `Sculpting` and `with`.
    pub fn new(gpu: &Gpu) -> Stage {
        Stage::with(gpu, Sculpting::start().finish())
    }
    pub fn with(gpu: &Gpu, model: Arc<Model>) -> Stage {
        let c = &model.cast;
        let mut press = Press::new(gpu, &[&c[0].chart[0], &c[0].chart[1], &c[1].chart[0], &c[1].chart[1]], 1024, LAMP);
        for w in 0..2 {
            press.load(gpu, w, &model.bodies[w].mesh);
        }
        press.load(gpu, 3, &room::build(BULB));
        Stage {
            cast: c.clone(),
            helper: Helper::new(model.clone()),
            model,
            press,
            size: (0, 0),
            margin: MARGIN,
            lower: LOWER,
            quality: Quality::Medium,
            asked: None,
            waiting: false,
            next: None,
            now: None,
            again: false,
            last_ms: 0.0,
        }
    }

    pub fn model(&self) -> &Arc<Model> {
        &self.model
    }
    /// The window's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    // ------------------------------------------------------------ size and quality
    /// The window has this many pixels now. Prints again if its size is new.
    pub fn resize(&mut self, gpu: &Gpu, w: u32, h: u32) {
        let s = (w.max(16), h.max(16));
        if s != self.size {
            self.size = s;
            self.paper(gpu);
        }
    }
    /// Keep this part of the window's height dark for the text.
    pub fn lower(&mut self, gpu: &Gpu, part: f32) {
        if part != self.lower {
            self.lower = part;
            self.paper(gpu);
        }
    }
    pub fn quality(&mut self, gpu: &Gpu, c: Detail) -> Quality {
        let q = match c {
            Detail::Fixed(q) => q,
            Detail::Auto => self.measure(gpu),
        };
        if q != self.quality {
            self.quality = q;
            self.paper(gpu);
        }
        q
    }
    fn margins(&self) -> (u32, u32) {
        let f = |k: usize, n: u32| (n as f32 * self.margin[k]).ceil() as u32;
        (f(0, self.size.0), f(1, self.size.1))
    }
    fn scale(&self) -> f32 {
        Press::scale(self.quality, self.size.1)
    }
    fn paper(&mut self, gpu: &Gpu) {
        if self.size.0 == 0 {
            return;
        }
        let ((w, h), (mx, my), s) = (self.size, self.margins(), self.scale());
        let most = gpu.device.limits().max_texture_dimension_2d;
        let q = |n: u32, m: u32| (((n + 2 * m) as f32 * s).round() as u32).clamp(16, most);
        let f = window(w as f32, h as f32, self.lower);
        // the design has fifteen pixels to the centimetre
        let design = h as f32 * s / (f[3] - f[2]) / 15.0;
        self.press.paper(gpu, q(w, mx), q(h, my), design, self.quality);
        self.again = self.now.is_some();
    }

    // ------------------------------------------------------------ printing
    /// Say what the picture should be. The same view as before costs nothing and prints nothing.
    pub fn ask(&mut self, view: &View) {
        if self.asked.as_deref() != Some(view) {
            self.asked = Some(Box::new(view.clone()));
            self.waiting = true;
        }
        self.feed();
    }
    fn feed(&mut self) {
        if self.waiting && !self.helper.busy && self.next.is_none() {
            self.helper.ask(self.asked.clone().unwrap());
            self.waiting = false;
        }
    }
    /// One bite of the next print, if there is one to make. Call it once for every frame of the window. True when a new
    /// print has just been finished.
    pub fn work(&mut self, gpu: &Gpu) -> bool {
        if self.size.0 == 0 {
            return false;
        }
        if self.next.is_none() {
            self.next = self.helper.take(false);
        }
        self.feed();
        if !self.press.busy() && !self.set(gpu) {
            return false;
        }
        self.press.step(gpu)
    }
    /// Is there anything left to do before the last view asked for is showing?
    pub fn busy(&self) -> bool {
        self.waiting || self.helper.busy || self.next.is_some() || self.press.busy() || self.again
    }
    /// Print this view now and wait for it.
    pub fn print(&mut self, gpu: &Gpu, view: &View) {
        self.ask(view);
        while self.busy() {
            if self.next.is_none() {
                self.next = self.helper.take(!self.press.busy());
            }
            self.work(gpu);
        }
    }
    /// Lay the next print out on the press.
    fn set(&mut self, gpu: &Gpu) -> bool {
        if let Some(mut m) = self.next.take() {
            self.press.drawn.sent = 0;
            for (w, first, live) in &m.bent {
                self.press.bend(gpu, *w, *first, live);
            }
            for w in 0..2 {
                self.press.parts(w).clone_from(&m.parts[w]);
            }
            for (slot, mesh) in [(2, m.held.take()), (4, m.moving.take()), (5, m.things.take())] {
                if let Some(k) = mesh {
                    self.press.load(gpu, slot, &k);
                }
            }
            self.last_ms = m.ms;
            self.now = Some((m.view.take().unwrap(), std::mem::take(&mut m.drawn)));
            self.helper.reuse(m);
            self.feed();
        } else if !self.again {
            return false;
        }
        self.again = false;
        let mut g = self.globals();
        self.press.begin(gpu, &mut g);
        true
    }
    fn globals(&self) -> Globals {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let [l, r, b, t] = window(w, h, self.lower);
        let (mx, my) = self.margins();
        let (ex, ey) = ((r - l) * mx as f32 / w, (t - b) * my as f32 / h);
        let vp = camera(CAM, l - ex, r + ex, b - ey, t + ey);
        let mut g: Globals = bytemuck::Zeroable::zeroed();
        g.vp = vp.to_cols_array_2d();
        g.lamp = [LAMP.x, LAMP.y, LAMP.z, 0.02];
        g.cam = [CAM.x, CAM.y, CAM.z, 1.0];
        let f = v(0., 0.25, 1.0).normalize();
        g.fill = [f.x, f.y, f.z, 0.12];
        g.flags = [chr::quality("LINO_VIEW", 0.0), 6.0, 1.0, 0.0];
        g.mats = materials();
        for (i, p) in g.parts.iter_mut().enumerate() {
            let (rough, rim) = room::part_look(i as u32);
            *p = [0.0, 0.0, rough, rim];
        }
        if let Some((view, drawn)) = &self.now {
            let b = view.room.lamp.clamp(0.0, 1.0);
            g.lamp2 = [1.25 * b, 36.0, 1.1, b];
            for (w, d) in drawn.iter().enumerate() {
                g.chars[w] = d.ch;
                for (id, p) in &d.anchors {
                    let q = vp * p.extend(1.0);
                    let a = &mut g.parts[*id as usize & 127];
                    (a[0], a[1]) = (q.x / q.w, q.y / q.w);
                }
            }
        }
        g
    }

    // ------------------------------------------------------------ showing
    /// Lay the print under the whole of `target`. `glance` goes from -1 to 1 each way and moves the view by the margin;
    /// `veil` from 0 to 1 inks the picture over, for menus. Cheap enough for every frame.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        glance: [f32; 2],
        veil: f32,
    ) {
        let ((mx, my), s) = (self.margins(), self.scale());
        let g = glance.map(|x| x.clamp(-1.0, 1.0));
        let at = [mx as f32 * (1.0 + g[0]) * s, my as f32 * (1.0 + g[1]) * s];
        self.press.show(gpu, target, format, at, s, veil.clamp(0.0, 1.0));
    }
    /// Where a point of the room is in the window, in pixels, at rest. For placing text next to somebody.
    pub fn spot(&self, p: Vec3) -> [f32; 2] {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let [l, r, b, t] = window(w, h, self.lower);
        let q = camera(CAM, l, r, b, t) * p.extend(1.0);
        [(q.x / q.w * 0.5 + 0.5) * w, (0.5 - q.y / q.w * 0.5) * h]
    }
    /// The last print without its margin, as rows of RGBA. For pictures and tests.
    pub fn picture(&mut self, gpu: &Gpu) -> Vec<u8> {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: self.size.0, height: self.size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.show(gpu, &t.create_view(&Default::default()), format, [0.0; 2], 0.0);
        gpu.read(&t)
    }

    // ------------------------------------------------------------ measuring
    /// Milliseconds of each bite of a whole print at the present quality: shadows, carving, contours and paper. Waits
    /// for the graphics card, so it is for start-up and for tests.
    pub fn time(&mut self, gpu: &Gpu, times: usize) -> [f32; 3] {
        if self.now.is_none() {
            self.print(gpu, &cast::hero(&self.cast));
        }
        let mut best = [f32::MAX; 3];
        for _ in 0..times {
            self.press.stale();
            let mut g = self.globals();
            self.press.begin(gpu, &mut g);
            for b in &mut best {
                let t = std::time::Instant::now();
                self.press.step(gpu);
                gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok();
                *b = b.min(t.elapsed().as_secs_f32() * 1000.0);
            }
        }
        best
    }
    /// The finest print this machine makes without the window noticing: no bite longer than a good part of a frame, and
    /// twelve prints a second leaving most of the card idle.
    fn measure(&mut self, gpu: &Gpu) -> Quality {
        let (was, size) = (self.quality, self.size);
        if size.0 == 0 {
            self.size = (1920, 1080);
        }
        self.quality = Quality::Low;
        self.paper(gpu);
        let t = self.time(gpu, 3);
        let low = self.press.samples() as f32;
        let mut pick = Quality::Low;
        for q in [Quality::Medium, Quality::High] {
            self.quality = q;
            self.paper(gpu);
            let more = self.press.samples() as f32 / low;
            let (carve, print) = (t[1] * more, t[2] * more);
            let shadow = t[0] * if q == Quality::High { 2.0 } else { 1.4 };
            if carve.max(print).max(shadow) < 12.0 && carve + print + shadow < 28.0 {
                pick = q;
            }
        }
        self.quality = was;
        self.size = size;
        self.paper(gpu);
        pick
    }
    /// What the last print took in triangles, reads and bytes, whatever the machine.
    pub fn account(&self) -> Account {
        let (textures, triangles) = self.press.memory();
        Account {
            drawn: self.press.drawn,
            samples: self.press.samples(),
            textures,
            triangles,
            submitting: self.press.submitting,
        }
    }

    /// The whole room as the mock-up had it, without a margin.
    pub fn room(&self, gpu: &Gpu, pp: &Pose, ip: &Pose, w: u32, h: u32) -> Vec<u8> {
        let mut s = Stage::with(gpu, self.model.clone());
        s.margin = [0.0; 2];
        s.quality = Quality::High;
        s.resize(gpu, w, h);
        s.print(gpu, &cast::staged(&self.cast, pp, ip));
        s.picture(gpu)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Account {
    pub drawn: Drawing,
    pub samples: usize,
    pub textures: usize,
    pub triangles: usize,
    /// Milliseconds spent handing work to the driver since the start. A software driver draws in there.
    pub submitting: f32,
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
