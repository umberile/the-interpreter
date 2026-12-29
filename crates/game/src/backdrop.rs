//! The room behind the page: the stage prints it, and this decides when and what.
//!
//! `print` is called before the page is drawn, on every frame that shows the room. The page can be drawn
//! sixty times a second while words arrive; the people move twelve times a second, and between two prints
//! the last one is only laid down again, shifted by `scene.glance`. `due` says when the window has to wake
//! up for the next one.

use crate::room::Scene;
use interp_gfx::wgpu::{TextureFormat, TextureView};
use interp_gfx::*;
use interp_stage::{Detail, LOWER, Loading, Stage};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The room is being set up. If that fails, the night goes on in words, and nobody has to be told in a box.
pub static SETTING_UP: AtomicBool = AtomicBool::new(false);

/// Prints in a second.
const PRINTS: f32 = 12.0;

enum Press {
    /// Being set up on other threads.
    Loading(Loading),
    Ready(Box<Stage>),
    /// It could not be set up. The night goes on in words.
    Broken,
}

pub struct Backdrop {
    press: Press,
    format: TextureFormat,
    due: Option<Instant>,
}

impl Backdrop {
    pub fn new(gpu: &Gpu, format: TextureFormat, size: (u32, u32), detail: Detail) -> Backdrop {
        SETTING_UP.store(true, Ordering::Relaxed);
        let press = Press::Loading(Stage::start(gpu, &[format], size, LOWER, detail));
        Backdrop { press, format, due: None }
    }

    /// How far it is with getting ready, 0 to 1. Nothing if there will never be a picture.
    pub fn ready(&mut self) -> Option<f32> {
        if let Press::Loading(l) = &self.press {
            if !l.ready() {
                return Some(l.progress());
            }
            let Press::Loading(l) = std::mem::replace(&mut self.press, Press::Broken) else { unreachable!() };
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.finish())) {
                Ok(s) => self.press = Press::Ready(Box::new(s)),
                Err(_) => eprintln!("the room could not be set up"),
            }
            SETTING_UP.store(false, Ordering::Relaxed);
        }
        matches!(self.press, Press::Ready(_)).then_some(1.0)
    }

    /// Wait until it is ready.
    pub fn wait(&mut self) {
        while self.ready().is_some_and(|p| p < 1.0) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Lay the room under the whole window. With `whole`, everything is printed before this returns: for
    /// pictures and tests.
    pub fn print(&mut self, gpu: &Gpu, to: &TextureView, window: (f32, f32), scene: &Scene, whole: bool) {
        self.due = None;
        let Press::Ready(stage) = &mut self.press else { return };
        stage.resize(gpu, window.0 as u32, window.1 as u32);
        stage.lower(gpu, scene.view.lower);
        let view = people(stage, scene);
        if whole {
            stage.print(gpu, &view);
        } else {
            stage.ask(&view);
            stage.work(gpu);
        }
        if let Some(t) = stage.trouble.take() {
            eprintln!("the press: {t}");
        }
        let g = scene.glance;
        stage.show(gpu, to, self.format, [g.0, g.1], scene.veil);
        // A print under way takes a bite of every frame. Otherwise it is time for the next in a twelfth of a second.
        let wait = if stage.busy() { 0.0 } else { 1.0 / PRINTS };
        self.due = Some(Instant::now() + Duration::from_secs_f32(wait));
    }

    /// When the next print is due, if the picture moves. The window wakes up for it.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }
}

/// Both people and the room at this moment.
fn people(stage: &Stage, scene: &Scene) -> interp_stage::View {
    let mut v = interp_stage::cast::hero(&stage.cast);
    v.room.minutes = scene.night.moments.get(scene.seen).map_or(0.0, |m| m.clock as f32);
    v
}
