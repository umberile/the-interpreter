//! What is printed behind the page. **This is where the real stage goes.**
//!
//! `print` is called before the page is drawn, on every frame that shows the room, with everything that
//! is known about the moment. The page can be drawn sixty times a second while words arrive, so the
//! stage should keep its last print and only lay it down again, shifted by `scene.glance`, until the
//! next one is due. `due` says when that is, and the window wakes up for it.
//!
//! With `interp_stage` it is: `resize` to the window, `lower(gpu, scene.view.lower)`, `ask` for the people
//! as they are at `scene.seen` and `scene.into`, `work`, and `show` over the whole window. `View::of` follows
//! `interp_stage::window`, so faces and hands are where the page leaves room for them.
//!
//! Until then this holds the still picture of the style study, loaded only by `--pictures` and `--room`.

use crate::room::Scene;
use crate::ui::ink;
use interp_gfx::wgpu::{TextureFormat, TextureView};
use interp_gfx::*;
use std::time::Instant;

pub struct Backdrop {
    still: Plate,
}

impl Backdrop {
    /// The still, if this copy of the project has it.
    pub fn still(gpu: &Gpu, format: TextureFormat) -> Option<Backdrop> {
        let here = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mockups/linocut/room.png");
        let (w, h, rgba) = read_picture(here.as_ref()).ok()?;
        Some(Backdrop { still: Plate::new(gpu, format, w, h, &rgba) })
    }

    /// Print the room into `scene.view.picture` and leave plain ink everywhere else.
    pub fn print(&mut self, gpu: &Gpu, to: &TextureView, window: (f32, f32), scene: &Scene) {
        // Like the stage's own camera: always as tall as the frame, and wider or narrower at the sides.
        let r = scene.view.picture;
        let w = r.h * self.still.size.0 as f32 / self.still.size.1 as f32;
        self.still.print(gpu, to, window, Rect::new(r.x + (r.w - w) * 0.5, r.y, w, r.h), ink::INK);
    }

    /// When the next print is due, if the picture moves. The window wakes up for it.
    pub fn due(&self) -> Option<Instant> {
        None
    }
}
