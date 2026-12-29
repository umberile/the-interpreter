//! The room and the two people in it, printed as a linocut.
//!
//! ```text
//! // sculpts, compiles and measures on other threads; `progress()` is for the title page
//! let loading = Stage::start(&gpu, &[window_format], (width, height), LOWER, Detail::Auto);
//! let mut stage = loading.finish();               // when `loading.ready()`, or it waits
//! stage.resize(&gpu, width, height);              // whenever the window changes; the old print stays until then
//! // about twelve times a second, while something moves:
//! stage.ask(&View { people, holds, room });       // costs nothing: another thread bends the people
//! // every frame of the window:
//! stage.work(&gpu);                               // as much of the next print as there is time for
//! stage.show(&gpu, &target, format, glance, veil);
//! ```
//! `View` is everything there is to say about the picture; the same view always gives the same print.

pub mod body;
pub mod cast;
pub mod chr;
mod clock;
pub mod geo;
pub mod hand;
pub mod head;
pub mod hold;
mod keep;
pub mod lay;
pub mod light;
pub mod press;
pub mod props;
pub mod rib;
pub mod rig;
pub mod room;
pub mod sdf;
pub mod table;
pub mod work;

pub use chr::{Arm, Pose};
pub use lay::{LOWER, Lay, MARGIN, Quality, window};
pub use room::{Hold, Place, Room, Thing};
pub use work::{Model, Sculpting};

use clock::Clock;
use glam::{Mat4, Vec3};
use interp_gfx::{Gpu, wgpu};
use press::*;
use sdf::v;
use std::sync::Arc;
use std::time::{Duration, Instant};
use work::{Got, Helper, Made, Meter};

/// Everything the game says about the picture.
#[derive(Clone, PartialEq, Debug)]
pub struct View {
    /// The prisoner, then the inspector. Final poses: fingers settled, eyes aimed.
    pub people: [Pose; 2],
    /// What each hand holds, own left first. The hand closes on it by itself, and for anything but a pencil or a paper it
    /// also turns the way the thing is held.
    pub holds: [[Hold; 2]; 2],
    pub room: Room,
}
/// Who decides how fine the print is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    /// Measure now and take the finest this machine does comfortably, and go on measuring: what turns out to be too
    /// much is taken back.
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
    t[SOUP as usize] = m([0., 1., 1., 1.], [0., 1., 1.], [4., 0., 0., 0.8]);
    t[BOARD as usize] = m([0.02, 0.45, 1.5, 24.0], [1.5, 2.2, 1.0], [0., 1.2, 0.5, 0.9]);
    t[LABEL as usize] = m([0.02, 0.12, 0.5, 5.0], [0.34, 0.60, 1.0], [0., 2.4, 0., 0.8]);
    t[ENAMEL as usize] = m([0.06, 0.40, 0.5, 5.0], [0.45, 0.8, 1.0], [0., 2.4, 0.2, 0.9]);
    t
}

/// While the window is being pulled about its size changes with every frame. New plates are made when it has been the
/// same for this long.
const STILL: Duration = Duration::from_millis(150);

/// How a machine is judged by the milliseconds of a whole print, twelve of them a second: a finer print has to stay under
/// the first, and only one that is over the second is given up. What lies between stays as it is.
const GOOD: f32 = 28.0;
const TOO_LONG: f32 = 45.0;
/// Whoever takes longer has no graphics card to speak of.
const SLOW: f32 = 150.0;
/// Prints between two judgements, and before a finer one is tried.
const SOME: u32 = 12;
const MANY: u32 = 150;
/// What was too much once may have been something else that kept the card busy. It is tried again after this.
const FORGIVEN: Duration = Duration::from_secs(600);

/// The first print on the meter. With many a driver the programs are not finished until something is drawn with them.
const FIRST: u32 = 8000;

/// What the passes of a print take on this machine.
#[derive(Clone, Copy)]
struct Cost {
    /// Milliseconds for the whole picture, by the kind of pass.
    ms: [f32; Pass::KINDS],
    /// On these plates.
    lay: Lay,
}
impl Cost {
    /// What they will take on other plates.
    fn on(&self, lay: &Lay) -> Cost {
        let more = lay.millions() / self.lay.millions();
        let area = (lay.quality.shadow() as f32 / self.lay.quality.shadow() as f32).powi(2);
        let mut ms = self.ms;
        for (k, t) in ms.iter_mut().enumerate() {
            // more than half of the shadows is triangles, however large the maps are
            *t *= if k < 5 { 0.6 + 0.4 * area } else { more };
        }
        Cost { ms, lay: *lay }
    }
    fn whole(&self, press: &Press) -> f32 {
        self.ms.iter().enumerate().map(|(k, t)| t * press.times(k) as f32).sum()
    }
}

/// The quality for a machine that has `now` and `takes` so many milliseconds for a print of another, of those that are
/// `open` to it.
fn choose(now: Quality, takes: impl Fn(Quality) -> f32, open: impl Fn(Quality) -> bool) -> Quality {
    let finest = Quality::ALL.into_iter().rev().find(|q| takes(*q) < GOOD && open(*q));
    if takes(now) > TOO_LONG { finest.unwrap_or(Quality::Draft).min(now) } else { finest.unwrap_or(now).max(now) }
}

/// A stage being set up on another thread while the game shows its title.
pub struct Loading {
    meter: Arc<Meter>,
    job: std::thread::JoinHandle<Stage>,
}
impl Loading {
    /// 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.ready() { 1.0 } else { self.meter.get().min(0.99) }
    }
    pub fn ready(&self) -> bool {
        self.job.is_finished()
    }
    /// The finished stage; waits if it is not finished.
    pub fn finish(self) -> Stage {
        self.result().unwrap_or_else(|e| panic!("the stage could not be set up: {e}"))
    }
    /// The same, or why there is none.
    pub fn result(self) -> Result<Stage, String> {
        self.job.join().map_err(|e| work::reason(&*e))
    }
}

pub struct Stage {
    pub cast: Arc<[chr::Asset; 2]>,
    model: Arc<Model>,
    press: Press,
    helper: Helper,
    /// How a print for the window should be laid out, and since when. The plates may still be of another layout.
    want: Lay,
    since: Instant,
    /// The newest view asked for, and whether it still has to go to the helper.
    asked: Option<Box<View>>,
    waiting: bool,
    /// Bent and waiting for the press.
    next: Option<Made>,
    /// On the press or printed.
    now: Option<(Box<View>, [body::Drawn; 2])>,
    again: bool,
    /// Without it every pass gets a frame of its own.
    cost: Option<Cost>,
    clock: Option<Clock>,
    /// Whether the quality is found out here, how many whole prints there were since it changed, and how many samples,
    /// in millions, were too many, and when.
    auto: bool,
    prints: u32,
    too_many: Option<(f32, Instant)>,
    /// When `work` was called last, and the usual time between two calls in milliseconds.
    frame: (Option<Instant>, f32),
    /// Nothing but the room moves in the window, so nobody minds a longer wait for its next frame.
    pub calm: bool,
    /// 0: the print. 1: clay, 2: the shapes of light, both for judging the sculpt.
    pub look: u8,
    /// Milliseconds the helper needed for the last print, and what it drew.
    pub last_ms: f32,
    /// What went wrong last on the helper's thread, for the log. The picture stays as it was.
    pub trouble: Option<String>,
}

impl Stage {
    /// Sculpt and set up in one go. Takes seconds; the game uses `start`.
    pub fn new(gpu: &Gpu) -> Stage {
        Stage::with(gpu, Sculpting::start().finish())
    }
    pub fn with(gpu: &Gpu, model: Arc<Model>) -> Stage {
        Stage::on(gpu, model, Press::new(gpu, LAMP, &[], &Meter::default()))
    }
    /// Do everything slow on another thread: sculpt the people, compile the press for windows of these formats, get
    /// plates for this size and quality, and find out how fast this machine prints.
    pub fn start(gpu: &Gpu, formats: &[wgpu::TextureFormat], size: (u32, u32), lower: f32, detail: Detail) -> Loading {
        Stage::start_with(gpu, formats, size, lower, detail, Sculpting::start())
    }
    /// The same with people who are being sculpted, or were at another time: `Sculpting::kept_in` and `done`.
    pub fn start_with(
        gpu: &Gpu,
        formats: &[wgpu::TextureFormat],
        size: (u32, u32),
        lower: f32,
        detail: Detail,
        sculpting: Sculpting,
    ) -> Loading {
        // these are handles: both threads use the same graphics card
        let gpu = Gpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        };
        let formats = formats.to_vec();
        let meter = sculpting.meter();
        meter.expect(Press::PROGRAMS + FIRST);
        let m = meter.clone();
        let job = std::thread::Builder::new()
            .name("stage".into())
            .spawn(move || {
                let press = Press::new(&gpu, LAMP, &formats, &m);
                let mut s = Stage::on(&gpu, sculpting.finish(), press);
                s.want.lower = lower;
                s.resize(&gpu, size.0, size.1);
                if let Detail::Fixed(_) = detail {
                    s.measure(&gpu, &m);
                }
                s.settle(&gpu, detail, &m);
                // The right plates at once, so that nothing is left for the first picture but to print it.
                s.paper(&gpu, true);
                s
            })
            .expect("could not start a thread");
        Loading { meter, job }
    }
    fn on(gpu: &Gpu, model: Arc<Model>, mut press: Press) -> Stage {
        let c = &model.cast;
        press.charts(gpu, &[&c[0].chart[0], &c[0].chart[1], &c[1].chart[0], &c[1].chart[1]], 1024);
        for w in 0..2 {
            press.load(gpu, w, &model.bodies[w].mesh);
        }
        press.load(gpu, 3, &room::build(BULB));
        Stage {
            cast: c.clone(),
            helper: Helper::new(model.clone()),
            model,
            press,
            want: Lay {
                size: (0, 0),
                margin: MARGIN,
                lower: LOWER,
                quality: Quality::Medium,
                longest: gpu.device.limits().max_texture_dimension_2d,
            },
            since: Instant::now(),
            asked: None,
            waiting: false,
            next: None,
            now: None,
            again: false,
            cost: None,
            clock: Clock::new(gpu),
            auto: false,
            prints: 0,
            too_many: None,
            frame: (None, 16.0),
            calm: false,
            look: 0,
            last_ms: 0.0,
            trouble: None,
        }
    }

    pub fn model(&self) -> &Arc<Model> {
        &self.model
    }
    /// The window's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.want.size
    }
    /// How a print for this window is laid out.
    pub fn lay(&self) -> &Lay {
        &self.want
    }
    /// How long each program of the press took to compile, in milliseconds, for the log.
    pub fn compiled(&self) -> &[(&'static str, f32)] {
        &self.press.compiled
    }

    // ------------------------------------------------------------ size and quality
    /// The window has this many pixels now. The last print stays under it, and everything in it where it belongs, until
    /// the size has settled and a new one is finished. A window of no size is out of sight and changes nothing.
    pub fn resize(&mut self, _: &Gpu, w: u32, h: u32) {
        let size = (w.max(16), h.max(16));
        if w > 0 && h > 0 && size != self.want.size {
            self.change(Lay { size, ..self.want });
            if self.auto {
                self.change(Lay { quality: self.best(), ..self.want });
            }
        }
    }
    /// Keep this part of the window's height dark for the text.
    pub fn lower(&mut self, _: &Gpu, part: f32) {
        self.change(Lay { lower: part, ..self.want });
    }
    pub fn quality(&mut self, gpu: &Gpu, c: Detail) -> Quality {
        self.settle(gpu, c, &Meter::default())
    }
    fn settle(&mut self, gpu: &Gpu, c: Detail, meter: &Meter) -> Quality {
        self.auto = c == Detail::Auto;
        let q = match c {
            Detail::Fixed(q) => q,
            Detail::Auto => self.measure(gpu, meter),
        };
        self.change(Lay { quality: q, ..self.want });
        q
    }
    /// The quality this machine should have now, by what is known about it.
    fn best(&self) -> Quality {
        let (now, Some(cost)) = (self.want.quality, self.cost) else { return self.want.quality };
        let on = |q| Lay { quality: q, ..self.want };
        let barred = self.too_many.filter(|b| b.1.elapsed() < FORGIVEN).map_or(f32::MAX, |b| b.0 * 0.95);
        choose(now, |q| cost.on(&on(q)).whole(&self.press), |q| on(q).millions() < barred)
    }
    /// See whether the quality is still the right one. Down as soon as it is certain, up only after a long time.
    fn judge(&mut self) {
        self.prints += 1;
        if !self.auto || !self.prints.is_multiple_of(SOME) || self.press.lay() != Some(self.want) {
            return;
        }
        let best = self.best();
        if best < self.want.quality {
            self.too_many = Some((self.want.millions(), Instant::now()));
        } else if best == self.want.quality || self.prints < MANY {
            return;
        }
        self.prints = 0;
        self.change(Lay { quality: best, ..self.want });
    }
    /// Is this a machine without a graphics card to speak of?
    fn slow(&self) -> bool {
        self.cost.is_some_and(|c| c.on(&self.want).whole(&self.press) > SLOW)
    }
    fn change(&mut self, l: Lay) {
        if l != self.want {
            self.want = l;
            self.since = Instant::now();
        }
    }
    /// Get new plates if the ones there are do not fit the window any more. While it is still changing the old ones
    /// go on being used, unless `now`.
    fn paper(&mut self, gpu: &Gpu, now: bool) {
        let old = self.press.lay();
        if old != Some(self.want) && (now || old.is_none() || self.since.elapsed() >= STILL) {
            self.press.paper(gpu, &self.want);
            self.cost = self.cost.map(|c| c.on(&self.want));
            if let Some(c) = &mut self.clock {
                c.forget();
            }
            self.again = self.now.is_some();
        }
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
        // One print ahead, so that nobody waits for it. Where a print takes long that would be old news, until it is on
        // its last pass.
        let early = self.slow() && self.press.next().is_some_and(|n| n.0 != Pass::Print);
        if self.waiting && !self.helper.busy && self.next.is_none() && !early {
            self.helper.ask(self.asked.clone().unwrap());
            self.waiting = false;
        }
    }
    /// Take what the helper has finished.
    fn fetch(&mut self, wait: bool) {
        if self.next.is_none() {
            match self.helper.take(wait) {
                Got::Nothing => {}
                Got::Made(m) => self.next = Some(m),
                Got::Failed(why) => self.trouble = Some(why),
                Got::Gone(why) => {
                    self.trouble = Some(why);
                    self.waiting = true;
                }
            }
        }
        self.feed();
    }
    /// As much of the next print as there is time for, if there is one to make. Call it once for every frame of the
    /// window. True when a new print has just been finished.
    pub fn work(&mut self, gpu: &Gpu) -> bool {
        if self.want.size.0 == 0 {
            return false;
        }
        let t = self.frame.0.replace(Instant::now());
        if let Some(t) = t {
            self.frame.1 = self.frame.1 * 0.9 + (t.elapsed().as_secs_f32() * 1000.0).clamp(4.0, 40.0) * 0.1;
        }
        self.learn();
        self.fetch(false);
        if !self.press.busy() {
            self.paper(gpu, false);
            if !self.set(gpu) {
                return false;
            }
        }
        let cost = self.cost.map(|c| c.on(&self.press.lay().unwrap_or(self.want)));
        // A third of the time between two frames, and the rest is the window's. Where a print would take for ever like
        // that, more, and more still while nothing is moving on the page.
        let base = (self.frame.1 * 0.35).clamp(3.0, 12.0);
        let (parts, most) = if self.calm { (2.5, 100.0) } else { (5.0, 50.0) };
        let mut left = cost.map_or(base, |c| (c.whole(&self.press) / parts).min(most).max(base));
        let least = left * 0.25;
        let (mut e, mut finished, mut first) = (gpu.device.create_command_encoder(&Default::default()), false, true);
        let whole = self.press.wholly();
        if let Some(c) = &mut self.clock {
            c.begin();
        }
        while let Some((pass, part)) = self.press.next() {
            // whoever is not known takes all there is
            let price = cost.map_or(left, |c| c.ms[pass.kind()] * part);
            let mut share = part;
            if price > left {
                if !first && (left < least || !pass.in_strips()) {
                    break;
                }
                share = part * left / price;
            }
            finished = self.press.bite(&mut e, share, self.clock.as_mut());
            left -= price * (share / part.max(1e-6)).min(1.0) + 0.05;
            first = false;
            if finished || left <= 0.0 {
                break;
            }
        }
        if let Some(c) = &mut self.clock {
            c.end(&mut e);
        }
        self.press.submit(gpu, e);
        if let Some(c) = &mut self.clock {
            c.sent();
        }
        if finished && whole {
            self.judge();
        }
        finished
    }
    /// What the card says about the last few passes.
    fn learn(&mut self) {
        let (Some(clock), Some(cost)) = (&mut self.clock, &mut self.cost) else { return };
        clock.read(|pass, share, ms| {
            let c = &mut cost.ms[pass.kind()];
            *c += (ms / share - *c) * 0.15;
        });
    }
    /// The next pass, all of it.
    fn step(&mut self, gpu: &Gpu) {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        self.press.bite(&mut e, 1.0, None);
        self.press.submit(gpu, e);
    }
    /// Is there anything left to do before the last view asked for is showing?
    pub fn busy(&self) -> bool {
        let ill_fitting = self.want.size.0 > 0 && self.now.is_some() && self.press.lay() != Some(self.want);
        self.waiting || self.helper.busy || self.next.is_some() || self.press.busy() || self.again || ill_fitting
    }
    /// Print this view now, on plates that fit the window, and wait for it.
    pub fn print(&mut self, gpu: &Gpu, view: &View) {
        self.ask(view);
        while self.busy() {
            if self.press.busy() {
                self.step(gpu);
            } else {
                self.paper(gpu, true);
                self.fetch(true);
                self.set(gpu);
            }
        }
    }
    /// Lay the next print out on the press. False if there is nothing to print.
    fn set(&mut self, gpu: &Gpu) -> bool {
        if self.press.lay().is_none() {
            return false;
        }
        let mut places = None;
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
            places = m.places.take().filter(|_| !self.again && self.press.whole());
            self.helper.reuse(m);
            self.feed();
        } else if !self.again {
            return false;
        }
        if places.as_ref().is_some_and(|p| p.is_empty()) {
            return false; // nothing that can be seen
        }
        self.again = false;
        let mut g = self.globals();
        self.press.begin(gpu, &mut g, places.as_deref());
        true
    }
    fn globals(&self) -> Globals {
        // of the plates, not of the window: that may be changing already
        let [l, r, b, t] = self.press.lay().unwrap_or(self.want).area();
        let vp = camera(CAM, l, r, b, t);
        let mut g: Globals = bytemuck::Zeroable::zeroed();
        g.vp = vp.to_cols_array_2d();
        g.lamp = [LAMP.x, LAMP.y, LAMP.z, 0.02];
        g.cam = [CAM.x, CAM.y, CAM.z, 1.0];
        let f = v(0., 0.25, 1.0).normalize();
        g.fill = [f.x, f.y, f.z, 0.12];
        g.flags = [self.look as f32, 6.0, 1.0, 0.0];
        g.mats = materials();
        for (i, p) in g.parts.iter_mut().enumerate() {
            let (rough, rim) = room::part_look(i as u32);
            *p = [0.0, 0.0, rough, rim];
        }
        if let Some((view, drawn)) = &self.now {
            let b = view.room.lamp.clamp(0.0, 1.0);
            g.lamp2 = [1.25 * b, 36.0, 1.1, b];
            // when the lamp goes out everything goes with it but the recorder's red and the window
            let out = sdf::ss(0.0, 0.25, b);
            (g.fill[3], g.flags[3]) = (0.12 * out, out);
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
    /// Lay the last finished print under the whole of `target`, which is as large as the last `resize` said. `glance`
    /// goes from -1 to 1 each way and moves the view by the margin; `veil` from 0 to 1 inks the picture over, for menus.
    /// Cheap enough for every frame.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        glance: [f32; 2],
        veil: f32,
    ) {
        let g = glance.map(|x| x.clamp(-1.0, 1.0));
        let quick = self.slow();
        self.press.show(gpu, target, format, &self.want, g, veil.clamp(0.0, 1.0), quick);
    }
    /// Where a point of the room is in the window, in pixels, at rest. For placing text next to somebody.
    pub fn spot(&self, p: Vec3) -> [f32; 2] {
        let (w, h) = (self.want.size.0 as f32, self.want.size.1 as f32);
        let [l, r, b, t] = self.want.window();
        let q = camera(CAM, l, r, b, t) * p.extend(1.0);
        [(q.x / q.w * 0.5 + 0.5) * w, (0.5 - q.y / q.w * 0.5) * h]
    }
    /// What the window shows now, as rows of RGBA. For pictures and tests.
    pub fn picture(&mut self, gpu: &Gpu) -> Vec<u8> {
        let t = gpu.target(self.want.size.0, self.want.size.1);
        self.show(gpu, &t.create_view(&Default::default()), t.format(), [0.0; 2], 0.0);
        gpu.read(&t)
    }

    // ------------------------------------------------------------ measuring
    /// Milliseconds of a whole print at the present size and quality: shadows, carving, contours and paper. Waits for
    /// the graphics card, so it is for start-up and for tests. From then on `work` knows how much fits between two
    /// frames of the window.
    pub fn time(&mut self, gpu: &Gpu, times: usize) -> [f32; 3] {
        let v = self.asked.take().unwrap_or_else(|| Box::new(cast::hero(&self.cast)));
        self.print(gpu, &v);
        let mut best = [f32::MAX; Pass::KINDS];
        for _ in 0..times {
            self.press.stale();
            let mut g = self.globals();
            self.press.begin(gpu, &mut g, None);
            let one = self.wait(gpu, &Meter::default());
            best.iter_mut().zip(one).for_each(|(b, t)| *b = b.min(t));
        }
        self.cost = Some(Cost { ms: best, lay: self.want });
        self.takes().unwrap_or_default()
    }
    /// Print what is showing again, in strips of this share of the picture. For tests.
    pub fn strips(&mut self, gpu: &Gpu, share: f32) {
        self.press.stale();
        let mut g = self.globals();
        self.press.begin(gpu, &mut g, None);
        while self.press.busy() {
            let mut e = gpu.device.create_command_encoder(&Default::default());
            self.press.bite(&mut e, share, None);
            self.press.submit(gpu, e);
        }
    }
    /// What a whole print takes now, as far as is known: shadows, carving, contours and paper.
    pub fn takes(&self) -> Option<[f32; 3]> {
        let c = self.cost?;
        let shadows = c.ms[..5].iter().sum();
        Some([shadows, c.ms[5], c.whole(&self.press) - shadows - c.ms[5]])
    }
    /// Make the print that has been begun, and wait after every pass.
    fn wait(&mut self, gpu: &Gpu, meter: &Meter) -> [f32; Pass::KINDS] {
        let mut ms = [0.0; Pass::KINDS];
        while let Some((pass, _)) = self.press.next() {
            let t = Instant::now();
            self.step(gpu);
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok();
            ms[pass.kind()] += t.elapsed().as_secs_f32() * 1000.0 / self.press.times(pass.kind()) as f32;
            meter.add(match pass {
                Pass::Carve => FIRST * 6 / 10,
                Pass::Print => FIRST * 2 / 10,
                Pass::Shadow(0) | Pass::Find => FIRST / 10,
                _ => 0,
            });
        }
        ms
    }
    /// Forget the people and the room that were printed only to measure.
    fn wipe(&mut self) {
        (self.asked, self.now, self.again) = (None, None, false);
        self.press.clear();
    }
    /// The finest print this machine makes without the window noticing: twelve a second leave most of the card idle.
    /// The coarsest is made to find out, and the others reckoned.
    fn measure(&mut self, gpu: &Gpu, meter: &Meter) -> Quality {
        let (was, fresh) = (self.want, self.now.is_none());
        let size = if was.size.0 == 0 { (1920, 1080) } else { was.size };
        // The first print is not counted, because many a driver finishes its programs only now. A small one will do.
        self.want = Lay { size: (480, 270), quality: Quality::ALL[0], ..was };
        self.paper(gpu, true);
        let v = self.asked.take().unwrap_or_else(|| Box::new(cast::hero(&self.cast)));
        self.ask(&v);
        self.fetch(true);
        self.set(gpu);
        self.wait(gpu, meter);
        self.want.size = size;
        self.time(gpu, 1);
        // Where it takes long, once says enough.
        if !self.slow() {
            self.time(gpu, 3);
        }
        self.too_many = None;
        self.prints = 0;
        let pick = self.best();
        self.want = was;
        if fresh {
            self.wipe();
        }
        pick
    }
    /// What the last print took in triangles, reads and bytes, whatever the machine.
    pub fn account(&self) -> Account {
        let (textures, triangles) = self.press.memory();
        let (w, h) = self.press.lay().map_or((0, 0), |l| l.samples());
        Account {
            drawn: self.press.drawn,
            samples: w as usize * h as usize,
            textures,
            triangles,
            submitting: self.press.submitting,
        }
    }

    /// The whole room as the mock-up had it, without a margin.
    pub fn room(&self, gpu: &Gpu, pp: &Pose, ip: &Pose, w: u32, h: u32) -> Vec<u8> {
        let mut s = Stage::with(gpu, self.model.clone());
        s.want = Lay { size: (w, h), margin: [0.0; 2], quality: Quality::High, ..s.want };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn lay(q: Quality, size: (u32, u32)) -> Lay {
        Lay { size, margin: MARGIN, lower: LOWER, quality: q, longest: 16384 }
    }
    /// Milliseconds of a print on a card that makes this many million samples in a millisecond.
    fn takes(speed: f32, size: (u32, u32)) -> impl Fn(Quality) -> f32 {
        move |q| 2.0 + lay(q, size).millions() / speed
    }

    #[test]
    fn a_better_card_never_gets_a_coarser_print() {
        for size in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let mut last = Quality::Draft;
            for k in 0..60 {
                let q = choose(Quality::Draft, takes(0.001 * 1.2f32.powi(k), size), |_| true);
                assert!(q >= last, "{size:?}: {q:?} after {last:?}");
                last = q;
            }
            assert_eq!(last, Quality::High);
        }
    }

    /// Whatever a card does, and however unevenly, it comes to rest.
    #[test]
    fn the_quality_does_not_swing() {
        for size in [(1920, 1080), (3840, 2160)] {
            for k in 0..60 {
                let speed = 0.001 * 1.2f32.powi(k);
                for start in Quality::ALL {
                    let (mut now, mut barred, mut turns) = (start, f32::MAX, vec![]);
                    for n in 0..200u32 {
                        // a quarter more or less from one look to the next
                        let uneven = 1.0 + 0.25 * ((n * 7919 % 13) as f32 / 6.0 - 1.0);
                        let q = choose(now, takes(speed * uneven, size), |q| lay(q, size).millions() < barred);
                        if q < now {
                            barred = lay(now, size).millions() * 0.95;
                        }
                        if q != now {
                            turns.push(q);
                            now = q;
                        }
                    }
                    assert!(turns.len() <= 5, "{size:?}, {speed}: {start:?} and then {turns:?}");
                }
            }
        }
    }
}
