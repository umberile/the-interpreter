//! The room behind the page: the stage prints it, and this decides when and what.
//!
//! `print` is called before the page is drawn, on every frame that shows the room. The page can be drawn
//! sixty times a second while words arrive; the people move twelve times a second, and between two prints
//! the last one is only laid down again, shifted by `scene.glance`. `due` says when the window has to wake
//! up for the next one.

use crate::room::Scene;
use crate::system::note;
use interp_acting::{Acting, Now, Speech};
use interp_gfx::wgpu::{TextureFormat, TextureView};
use interp_gfx::*;
use interp_stage::{Detail, LOWER, Loading, Model, Sculpting, Stage};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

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
    /// The two of them, and which night they are in.
    acting: Option<(u64, Acting)>,
    format: TextureFormat,
    due: Option<Instant>,
}

impl Backdrop {
    /// `cast` is the two of them, if they have been sculpted before. If not they may be in the file `kept`, and will
    /// be there the next time.
    pub fn new(
        gpu: &Gpu,
        format: TextureFormat,
        size: (u32, u32),
        detail: Detail,
        cast: Option<Arc<Model>>,
        kept: Option<PathBuf>,
    ) -> Backdrop {
        let sculpting = cast.map_or_else(|| Sculpting::kept_in(kept), Sculpting::done);
        let press = Press::Loading(Stage::start_with(gpu, &[format], size, LOWER, detail, sculpting));
        Backdrop { press, acting: None, format, due: None }
    }

    /// All that can be used again when everything on the graphics card is lost.
    pub fn cast(self) -> Option<Arc<Model>> {
        if let Press::Ready(s) = self.press { Some(s.model().clone()) } else { None }
    }

    /// How far it is with getting ready, 0 to 1. Nothing if there will never be a picture.
    pub fn ready(&mut self) -> Option<f32> {
        if let Press::Loading(l) = &self.press {
            if !l.ready() {
                return Some(l.progress());
            }
            let Press::Loading(l) = std::mem::replace(&mut self.press, Press::Broken) else { unreachable!() };
            match l.result() {
                Ok(s) => self.press = Press::Ready(Box::new(s)),
                Err(why) => note(&format!("the room could not be set up: {why}")),
            }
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
    /// pictures and tests. True if there is a new print.
    pub fn print(&mut self, gpu: &Gpu, to: &TextureView, window: (f32, f32), scene: &Scene, whole: bool) -> bool {
        self.due = None;
        let Press::Ready(stage) = &mut self.press else { return false };
        stage.resize(gpu, window.0 as u32, window.1 as u32);
        stage.lower(gpu, scene.view.lower);
        // Somebody who comes back to a night finds two people who have been sitting there all along.
        if self.acting.as_ref().is_none_or(|a| a.0 != scene.number) {
            self.acting = Some((scene.number, Acting::new(1)));
        }
        let (_, acting) = self.acting.as_mut().unwrap();
        let speech = scene.saying.map(|s| Speech { seconds: s.seconds, mouth: &s.mouth, words: &s.words });
        let view = acting.view(&Now { night: scene.night, moment: scene.seen, since: scene.into, speech });
        let printed = if whole {
            stage.print(gpu, view);
            true
        } else {
            stage.ask(view);
            stage.work(gpu)
        };
        if let Some(t) = stage.trouble.take() {
            note(&format!("the press: {t}"));
        }
        let g = scene.glance;
        stage.show(gpu, to, self.format, [g.0, g.1], scene.veil);
        // A print under way takes a bite of every frame. Otherwise it is time for the next in a twelfth of a second.
        let wait = if stage.busy() { 0.0 } else { 1.0 / PRINTS };
        self.due = Some(Instant::now() + Duration::from_secs_f32(wait));
        printed
    }

    /// Whether nothing on the page is moving. Then a slow machine may take more time for the picture.
    pub fn calm(&mut self, calm: bool) {
        if let Press::Ready(s) = &mut self.press {
            s.calm = calm;
        }
    }

    /// How fine the prints are, for the log.
    pub fn quality(&self) -> &'static str {
        if let Press::Ready(s) = &self.press { s.lay().quality.name() } else { "none" }
    }

    /// When the next print is due, if the picture moves. The window wakes up for it.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }
}
