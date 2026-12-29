//! The window: it opens where it was, draws when there is something to draw, rests when nobody can see it, and
//! gets over a graphics card that goes away.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use interp_gfx::wgpu::{
    CurrentSurfaceTexture, DeviceType, PollType, PresentMode, Surface, SurfaceConfiguration, TextureFormat,
    TextureViewDescriptor,
};
use interp_gfx::*;
use interp_stage::Detail;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WinKey, ModifiersState, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::app::Game;
use crate::backdrop::Backdrop;
use crate::ears::Ears;
use crate::save::{self, Place, Settings};
use crate::system::{self, Area};
use crate::ui::*;

/// The smallest window that can be made.
const LEAST: (u32, u32) = (960, 600);
/// How long to leave a window alone that cannot be drawn to just now.
const PATIENCE: Duration = Duration::from_millis(250);
/// How often to look whether the room is ready.
const LOOK: Duration = Duration::from_millis(200);
/// The least time from one picture to the next. No screen shows more, and a window that nobody can see is drawn as
/// fast as the game can count, unless somebody holds it back. Without a graphics card the page must leave
/// something for the picture behind it.
const SHORTEST: Duration = Duration::from_millis(3);
const SHORTEST_WITHOUT_CARD: Duration = Duration::from_millis(20);
/// Setting everything up again is tried for this long, and how often it may be needed in this time.
const AGAIN: Duration = Duration::from_secs(60);

/// Raised on whatever thread notices that the graphics card does not answer any more.
#[derive(Clone, Default)]
struct Alarm(Arc<Mutex<Option<String>>>);

impl Alarm {
    /// The first reason is the one that counts. What follows is only more of the same.
    fn raise(&self, why: String) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(why);
    }
    fn raised(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Everything that lives on the graphics card.
struct Screenful {
    surface: Held,
    painter: Painter,
    /// The room, once there is one.
    backdrop: Option<Backdrop>,
    gpu: Gpu,
    /// There is no graphics card: the processor draws everything.
    slow: bool,
    alarm: Alarm,
}

impl Screenful {
    fn new(window: &Arc<Window>, software: bool, old: Option<Backdrop>, words: bool) -> Result<Screenful, String> {
        let w = window.clone();
        let (gpu, surface) = Gpu::new(move |i| i.create_surface(w.clone()).ok(), software)?;
        system::drawing_with(&described(&gpu));
        // Without these two the picture would stand still for ever, or the game would fall over.
        let alarm = Alarm::default();
        let a = alarm.clone();
        gpu.device.set_device_lost_callback(move |why, more| a.raise(format!("the device is gone, {why:?}: {more}")));
        let a = alarm.clone();
        gpu.device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| a.raise(e.to_string())));
        let size = window.inner_size();
        let surface = Held::new(&gpu, surface.ok_or("no surface to draw on")?, size.width, size.height)
            .ok_or("this graphics device cannot draw to the window")?;
        let painter = Painter::new(&gpu, surface.view_format);
        let backdrop = (!words).then(|| {
            Backdrop::new(
                &gpu,
                surface.view_format,
                (size.width, size.height),
                Detail::Auto,
                old.and_then(Backdrop::cast),
                Some(save::people()),
            )
        });
        let slow = gpu.adapter.get_info().device_type == DeviceType::Cpu;
        Ok(Screenful { surface, painter, backdrop, gpu, slow, alarm })
    }
}

fn described(gpu: &Gpu) -> String {
    let i = gpu.adapter.get_info();
    format!("{} ({:?}, {:?}, {} {})", i.name, i.backend, i.device_type, i.driver, i.driver_info)
}

/// Keeps the window's drawing surface set up as its size changes.
struct Held {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    view_format: TextureFormat,
}

impl Held {
    fn new(gpu: &Gpu, surface: Surface<'static>, w: u32, h: u32) -> Option<Held> {
        let mut config = surface.get_default_config(&gpu.adapter, w.max(1), h.max(1))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let srgb = caps.formats.iter().find(|f| f.remove_srgb_suffix() != **f).copied();
        config.format = srgb.unwrap_or(config.format);
        let view_format = config.format.add_srgb_suffix();
        if view_format != config.format {
            config.view_formats.push(view_format);
        }
        config.present_mode = PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);
        Some(Held { surface, config, view_format })
    }
    fn resize(&mut self, gpu: &Gpu, w: u32, h: u32) {
        if w > 0 && h > 0 {
            (self.config.width, self.config.height) = (w, h);
            self.surface.configure(&gpu.device, &self.config);
        }
    }
}

/// Where a window goes: where it was if that can still be seen, or into the middle of the first screen, and
/// always whole. `frame` is what goes round the inside of it.
fn fitting(last: Option<Place>, screens: &[Area], frame: (u32, u32)) -> Option<Place> {
    let shared = |a: &Area, p: &Place| {
        let along = |a0: i32, a1: u32, b0: i32, b1: u32| {
            (a0 as i64 + a1 as i64).min(b0 as i64 + b1 as i64) - (a0 as i64).max(b0 as i64)
        };
        let wide = along(a.at.0, a.size.0, p.at.0, p.size.0 + frame.0);
        let high = along(a.at.1, a.size.1, p.at.1, p.size.1 + frame.1);
        if wide < 60 || high < 60 { 0 } else { wide * high }
    };
    let seen = last.and_then(|p| {
        let best = screens.iter().max_by_key(|a| shared(a, &p))?;
        (shared(best, &p) > 0).then_some((*best, p))
    });
    let first = screens.first()?;
    // The frame has an edge to the left, to the right and below that cannot be seen.
    let edge = frame.0 / 2;
    let inside = |a: &Area, size: (u32, u32)| {
        let f = |k: u32, all: u32, frame: u32, least: u32| k.min(all.saturating_sub(frame)).max(least);
        (f(size.0, a.size.0, frame.0 - 2 * edge, LEAST.0), f(size.1, a.size.1, frame.1.saturating_sub(edge), LEAST.1))
    };
    let Some((a, p)) = seen else {
        let size = inside(first, (first.size.0 * 4 / 5, first.size.1 * 4 / 5));
        let middle = |at: i32, all: u32, n: u32| at + (all as i32 - n as i32).max(0) / 2;
        let at =
            (middle(first.at.0, first.size.0, size.0 + frame.0), middle(first.at.1, first.size.1, size.1 + frame.1));
        return Some(Place { at, size, most: false });
    };
    let size = inside(&a, p.size);
    let edge = edge as i32;
    let within =
        |at: i32, from: i32, all: u32, n: u32, edge: i32| at.min(from + all as i32 - n as i32 + edge).max(from - edge);
    let x = within(p.at.0, a.at.0, a.size.0, size.0 + frame.0, edge);
    let y = within(p.at.1, a.at.1, a.size.1, size.1 + frame.1, edge).max(a.at.1);
    Some(Place { at: (x, y), size, most: p.most })
}

/// Plays by itself and closes the window again: for the build machines. On the way the graphics card goes away
/// once, and the window is minimised for a while, because nothing else tries that on Windows.
struct Trial {
    /// How long, once the room is there. Nobody waits for that for ever.
    seconds: f32,
    begun: Instant,
    ready: Option<Instant>,
    pressed: Instant,
    /// How long the pages took to lay out and the pictures from one to the next, in seconds.
    took: Vec<f32>,
    each: Vec<f32>,
    /// The same with the room behind the page, and how many prints of the room there were meanwhile.
    room: Vec<f32>,
    prints: usize,
    /// The picture before this one was one of those.
    before: bool,
    quality: &'static str,
    said: usize,
    /// When the card went away, and how long it took until there was a picture again.
    lost: Option<Instant>,
    back: Option<f32>,
    /// Since when the window is minimised, and how often the loop went round meanwhile.
    minimised: Option<Instant>,
    turns: u32,
    restored: bool,
}

impl Trial {
    const LOADING: f32 = 120.0;
    const MINIMISED: Duration = Duration::from_secs(2);

    fn new(seconds: f32) -> Trial {
        let now = Instant::now();
        Trial {
            seconds,
            begun: now,
            ready: None,
            pressed: now,
            took: vec![],
            each: vec![],
            room: vec![],
            prints: 0,
            before: false,
            quality: "none",
            said: 0,
            lost: None,
            back: None,
            minimised: None,
            turns: 0,
            restored: false,
        }
    }
    /// How much of the time is over, from 0 to 1.
    fn done(&self) -> f32 {
        match self.ready {
            Some(t) => t.elapsed().as_secs_f32() / self.seconds.max(0.1),
            None if self.begun.elapsed().as_secs_f32() > Trial::LOADING => 1.0,
            None => 0.0,
        }
    }
    /// Say how it went. Nothing is well if this returns what was wrong.
    fn report(&self, place: &str) -> Vec<String> {
        let of = |v: &[f32]| {
            let mut v = v.to_vec();
            v.sort_by(f32::total_cmp);
            (v.get(v.len() / 2).copied().unwrap_or(0.0) * 1000.0, v.last().copied().unwrap_or(0.0) * 1000.0)
        };
        let ((page, page_most), (each, _)) = (of(&self.took), of(&self.each));
        println!("{} frames drawn in a real window with {}", self.each.len(), system::card());
        println!("a page took {page:.2} ms to lay out, {page_most:.2} ms at most");
        println!("from one picture to the next {each:.1} ms");
        let ((room, room_most), all) = (of(&self.room), self.room.iter().sum::<f32>().max(0.001));
        println!(
            "with the room behind the page {room:.1} ms, {room_most:.1} ms at most; {:.1} prints a second, quality {}",
            self.prints as f32 / all,
            self.quality
        );
        let mut wrong = vec![];
        match self.ready {
            Some(t) => println!("the room was there after {:.1} s", (t - self.begun).as_secs_f32()),
            None => wrong.push(format!("the room was not there after {:.0} s", Trial::LOADING)),
        }
        match (self.lost, self.back) {
            (Some(_), Some(s)) => println!("without its card the game had a picture again after {s:.1} s"),
            (Some(_), None) => wrong.push("without its card the game never had a picture again".into()),
            _ => {}
        }
        if self.restored {
            println!("minimised for {} s it went round {} times", Trial::MINIMISED.as_secs(), self.turns);
            if self.turns > 100 {
                wrong.push("a window that nobody sees keeps the computer busy".into());
            }
        }
        println!("it ended at {place}, {} lines said", self.said);
        if self.each.is_empty() {
            wrong.push("the window opened but nothing was drawn".into());
        } else if self.said == 0 && self.seconds >= 20.0 {
            wrong.push(format!("nobody said a line in {} s", self.seconds));
        }
        wrong
    }
}

struct App {
    game: Game,
    ears: Option<Ears>,
    fonts: Vec<Font>,
    window: Option<Arc<Window>>,
    screen: Option<Screenful>,
    /// When everything on the graphics card was set up anew, and since when that is being tried now.
    renewed: Vec<Instant>,
    trying: Option<Instant>,
    /// Not before this.
    later: Option<Instant>,
    input: Input,
    mods: ModifiersState,
    last: Instant,
    /// Frames still to draw before going quiet.
    awake: u32,
    /// Nothing moved after the last frame, so the time until the next one is nobody's.
    asleep: bool,
    /// The window has no size: it is minimised.
    away: bool,
    trial: Option<Trial>,
    /// Whether the window is full screen right now.
    full: bool,
    /// Why the game cannot go on.
    failed: Option<String>,
}

impl App {
    fn wake(&mut self) {
        self.awake = 3;
        self.redraw();
    }

    fn redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn apply_full(&mut self) {
        if self.full == self.game.settings.full {
            return;
        }
        self.full = self.game.settings.full;
        if let Some(w) = &self.window {
            w.set_fullscreen(self.full.then_some(Fullscreen::Borderless(None)));
        }
    }

    /// Remember where the window is, unless it fills the screen or cannot be seen.
    fn note_place(&mut self) {
        let Some(w) = &self.window else { return };
        let size = w.inner_size();
        if self.full || w.fullscreen().is_some() || size.width == 0 || w.is_minimized() == Some(true) {
            return;
        }
        let place = &mut self.game.settings.place;
        if w.is_maximized() {
            if let Some(p) = place {
                p.most = true;
            }
        } else if let Ok(at) = w.outer_position() {
            *place = Some(Place { at: (at.x, at.y), size: (size.width, size.height), most: false });
        }
    }

    /// Whether anybody can see the window. While it is minimised the night rests: the one who is talking, the
    /// sounds of the room and the time stop where they are and go on from there. A window that is only behind
    /// others goes on.
    fn look_away(&mut self, el: &ActiveEventLoop) {
        let Some(w) = &self.window else { return };
        let size = w.inner_size();
        let away = size.width == 0 || size.height == 0 || w.is_minimized() == Some(true);
        if away == self.away {
            return;
        }
        self.away = away;
        self.game.rest(away);
        if let Some(e) = &self.ears {
            e.rest(away);
        }
        if away {
            self.awake = 0;
            el.set_control_flow(ControlFlow::Wait);
        } else {
            self.last = Instant::now();
        }
    }

    /// Wait a little and try again. What was pressed meanwhile counts then.
    fn rest(&mut self, el: &ActiveEventLoop, input: Input) {
        self.input = input;
        self.later = Some(Instant::now() + PATIENCE);
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + PATIENCE));
    }

    /// The graphics card went away, as it does when its driver is changed or has stopped. The game itself knows
    /// nothing of it: everything that was on the card is made again, and nobody has to press anything.
    fn renew(&mut self, el: &ActiveEventLoop, why: &str) {
        let Some(window) = self.window.clone() else { return };
        if self.trying.is_none() {
            system::note(&format!("setting the picture up again: {why}"));
            self.renewed.retain(|t| t.elapsed() < AGAIN);
        }
        let since = *self.trying.get_or_insert_with(Instant::now);
        // The window can only belong to one of them, so the old one has to go first.
        let old = self.screen.take().and_then(|s| s.backdrop);
        let software = std::env::args().any(|a| a == "--software");
        // If it is the picture that the card cannot stand, there are still the words.
        let often = self.renewed.len();
        let words = no_picture() || often > 1;
        let made = if often > 2 {
            Err("it happened again and again".into())
        } else {
            Screenful::new(&window, software, old, words)
        };
        match made {
            Ok(s) => {
                self.screen = Some(s);
                self.trying = None;
                self.renewed.push(Instant::now());
                if words && !no_picture() {
                    self.game.notice = Some(BROKEN);
                }
                (self.game.room, self.game.loading) = (false, 1.0);
                self.look_at_room();
                self.wake();
            }
            Err(e) if often > 2 || since.elapsed() > Duration::from_secs(15) => {
                system::note(&format!("giving up: {e}"));
                let saved = if self.game.close() { "Your night is saved." } else { "Your night could not be saved." };
                self.failed =
                    Some(format!("The graphics card has stopped working. {saved} Please start the game again."));
                el.exit();
            }
            // A driver that is just being replaced needs a moment.
            Err(_) => {
                self.later = Some(Instant::now() + 2 * PATIENCE);
                el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + 2 * PATIENCE));
            }
        }
    }

    /// The room gets ready while the title is read.
    fn look_at_room(&mut self) {
        let Some(s) = &mut self.screen else { return };
        let ready = s.backdrop.as_mut().map(|b| b.ready());
        if let Some(None) = ready {
            self.game.notice = Some(BROKEN);
        }
        if s.slow && self.game.notice.is_none() && ready == Some(Some(1.0)) {
            self.game.notice = Some(SLOW);
        }
        let ready = ready.flatten();
        (self.game.room, self.game.loading) = (ready.is_some(), ready.unwrap_or(1.0));
        if let Some(t) = &mut self.trial
            && t.ready.is_none()
            && self.game.loading >= 1.0
        {
            t.ready = Some(Instant::now());
        }
    }

    fn draw(&mut self, el: &ActiveEventLoop) {
        el.set_control_flow(ControlFlow::Wait);
        let Some(window) = self.window.clone() else { return };
        // What is not there to be seen is not drawn.
        self.look_away(el);
        if self.away {
            self.awake = 0;
            return;
        }
        let size = window.inner_size();
        if let Some(t) = self.later {
            if Instant::now() < t {
                el.set_control_flow(ControlFlow::WaitUntil(t));
                return;
            }
            self.later = None;
        }
        if let (Some(t), Some(s)) = (&mut self.trial, &self.screen)
            && t.lost.is_none()
            && t.seconds >= 10.0
            && t.done() > 0.4
        {
            t.lost = Some(Instant::now());
            s.gpu.device.destroy();
        }
        // Before anything that was pressed counts: nobody may choose what they cannot see.
        let why = match &self.screen {
            None => Some("it is not there yet".to_string()),
            Some(s) => {
                s.gpu.device.poll(PollType::Poll).ok();
                s.alarm.raised()
            }
        };
        if let Some(why) = why {
            return self.renew(el, &why);
        }
        let s = self.screen.as_mut().unwrap();
        let next = self.last + if s.slow { SHORTEST_WITHOUT_CARD } else { SHORTEST };
        if Instant::now() < next {
            el.set_control_flow(ControlFlow::WaitUntil(next));
            return;
        }
        if size.width != s.surface.config.width || size.height != s.surface.config.height {
            s.surface.resize(&s.gpu, size.width, size.height);
        }
        let input = std::mem::take(&mut self.input);
        (self.input.mouse, self.input.down) = (input.mouse, input.down);
        use CurrentSurfaceTexture as T;
        let sheet = match s.surface.surface.get_current_texture() {
            T::Success(t) | T::Suboptimal(t) => t,
            T::Outdated => {
                s.surface.resize(&s.gpu, size.width, size.height);
                return self.rest(el, input);
            }
            T::Timeout | T::Occluded => return self.rest(el, input),
            // Nothing but making everything anew helps here.
            T::Lost | T::Validation => {
                s.alarm.raise("the window's surface is gone".into());
                return self.rest(el, input);
            }
        };
        self.show(el, &window, sheet, input);
        if self.game.quit {
            el.exit();
        }
        self.apply_full();
    }

    fn show(&mut self, el: &ActiveEventLoop, window: &Window, sheet: wgpu::SurfaceTexture, mut input: Input) {
        // The time that has passed is the player's, however long a picture takes. Only what was slept through
        // counts little: nothing was moving then.
        let gone = self.last.elapsed().as_secs_f32();
        let dt = gone.min(if self.asleep { 0.1 } else { 0.5 });
        self.last = Instant::now();
        if let Some(t) = &mut self.trial {
            t.each.push(gone);
            if t.pressed.elapsed().as_secs_f32() > 0.35 {
                t.pressed = Instant::now();
                input.keys.push(self.game.press());
            }
        }
        self.look_at_room();
        let size = (window.inner_size().width as f32, window.inner_size().height as f32);
        let begun = Instant::now();
        let (page, moving) = self.game.frame(&self.fonts, size.0, size.1, dt, input);
        if let Some(t) = &mut self.trial {
            t.took.push(begun.elapsed().as_secs_f32());
            t.said = t.said.max(self.game.said());
        }
        let cues = std::mem::take(&mut self.game.cues);
        if let Some(e) = &self.ears {
            e.volume(self.game.settings.volume as f32 / 100.0);
            e.hear(cues);
        }
        let s = self.screen.as_mut().unwrap();
        let view = sheet
            .texture
            .create_view(&TextureViewDescriptor { format: Some(s.surface.view_format), ..Default::default() });
        let mut due = None;
        let clear = match (self.game.scene(size.0, size.1), &mut s.backdrop) {
            (Some(scene), Some(b)) => {
                b.calm(!moving);
                let printed = b.print(&s.gpu, &view, size, &scene, false);
                due = b.due();
                if let Some(t) = &mut self.trial {
                    if t.before {
                        t.room.push(gone);
                        t.prints += printed as usize;
                    }
                    (t.before, t.quality) = (true, b.quality());
                }
                None
            }
            _ => {
                self.trial.iter_mut().for_each(|t| t.before = false);
                Some(ink::INK)
            }
        };
        s.painter.paint(&s.gpu, &self.fonts, &page, &view, clear);
        window.pre_present_notify();
        s.gpu.queue.present(sheet);
        // The room gets ready on its own, and what the page says about it has to appear without a hand on the mouse.
        if self.game.loading < 1.0 {
            due = Some(due.unwrap_or(self.last + LOOK).min(self.last + LOOK));
        }
        // Sleep until something happens, or until the picture has moved on.
        if let Some(due) = due {
            el.set_control_flow(ControlFlow::WaitUntil(due));
        }
        self.awake = if moving { 2 } else { self.awake.saturating_sub(1) };
        self.asleep = self.awake == 0 && due.is_none();
        if let Some(t) = &mut self.trial {
            self.awake = 2;
            if let (Some(lost), None, true) = (t.lost, t.back, self.game.loading >= 1.0) {
                t.back = Some(lost.elapsed().as_secs_f32());
            }
            if t.done() > 0.75 && t.minimised.is_none() && t.seconds >= 10.0 {
                (t.minimised, t.before) = (Some(Instant::now()), false);
                window.set_minimized(true);
            }
            if t.done() >= 1.0 {
                el.exit();
            }
        }
        if self.awake > 0 {
            window.request_redraw();
        }
    }

    /// Open the window where it was. On Windows nobody sees it before there is something in it.
    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let hidden = cfg!(windows);
        let screens = || {
            let first = el.primary_monitor();
            let others = el.available_monitors().filter(|m| Some(m) != first.as_ref());
            let all = first.iter().cloned().chain(others).filter(|m| m.size().width > 0);
            all.map(|m| system::free(&m)).collect::<Vec<_>>()
        };
        let screens = screens();
        let last = self.game.settings.place;
        let pixels = |s: (u32, u32)| PhysicalSize::new(s.0, s.1);
        // Good enough to begin with. How wide the frame is, only the window knows.
        let guess = fitting(last, &screens, (0, 0));
        let mut attrs = Window::default_attributes()
            .with_title("The Interpreter")
            .with_window_icon(winit::window::Icon::from_rgba(crate::icon::draw(64), 64, 64).ok())
            .with_inner_size(pixels(guess.map_or((1440, 810), |p| p.size)))
            .with_min_inner_size(pixels(LEAST))
            .with_visible(!hidden);
        if let Some(p) = guess {
            attrs = attrs.with_position(PhysicalPosition::new(p.at.0, p.at.1));
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_class_name(system::CLASS);
        }
        let window = Arc::new(el.create_window(attrs).map_err(|e| format!("could not open a window: {e}"))?);
        let (outer, inner) = (window.outer_size(), window.inner_size());
        let frame = (outer.width.saturating_sub(inner.width), outer.height.saturating_sub(inner.height));
        if let Some(p) = fitting(last, &screens, frame) {
            // On a screen with larger letters it may have been given another size.
            if guess != Some(p) || inner != pixels(p.size) {
                window.set_outer_position(PhysicalPosition::new(p.at.0, p.at.1));
                let _ = window.request_inner_size(pixels(p.size));
            }
            self.game.settings.place = Some(p);
        }
        self.window = Some(window.clone());
        let software = std::env::args().any(|a| a == "--software");
        self.screen = Some(Screenful::new(&window, software, None, no_picture())?);
        if hidden {
            self.apply_full();
            self.wake();
            self.draw(el);
            window.set_visible(true);
        }
        if self.game.settings.place.is_some_and(|p| p.most) && !self.game.settings.full {
            window.set_maximized(true);
        }
        self.apply_full();
        self.wake();
        Ok(())
    }
}

/// What the title page says about a computer.
pub const NOTICES: [&str; 2] = [BROKEN, SLOW];
const BROKEN: &str = "The picture could not be set up on this computer. The night is told in words.";
const SLOW: &str = "The game has found no graphics card here, so the room moves slowly. \
    In the settings you can have the words alone.";

/// On request there are only words, for machines that have trouble with the picture.
fn no_picture() -> bool {
    std::env::args().any(|a| a == "--words")
}

impl ApplicationHandler for App {
    fn new_events(&mut self, _: &ActiveEventLoop, why: StartCause) {
        if matches!(why, StartCause::ResumeTimeReached { .. }) && !self.away {
            self.redraw();
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        if let Err(e) = self.open(el) {
            system::note(&e);
            self.failed = Some(
                "The game has found no way to draw on this computer. A newer driver for the graphics card may help."
                    .into(),
            );
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => {
                // Whoever has a night that could not be saved is asked first, and that has to be seen.
                if self.game.close() || self.away || self.trial.is_some() {
                    return el.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                self.draw(el);
                return;
            }
            WindowEvent::CursorMoved { position, .. } => self.input.mouse = (position.x as f32, position.y as f32),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.input.down = state == ElementState::Pressed;
                self.input.clicked |= self.input.down;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.input.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                }
            }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let Some(key) = key(&event.logical_key, self.mods) else { return };
                // Holding a key down must not talk for you.
                let repeats = matches!(key, Key::Up | Key::Down | Key::Left | Key::Right | Key::PageUp | Key::PageDown);
                if event.repeat && !repeats {
                    return;
                }
                if key == Key::Full {
                    self.game.settings.full = !self.game.settings.full;
                    self.apply_full();
                } else {
                    self.input.keys.push(key);
                }
            }
            WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                self.look_away(el);
                self.note_place();
            }
            WindowEvent::Focused(_) | WindowEvent::Occluded(_) => self.look_away(el),
            WindowEvent::ScaleFactorChanged { .. } => {}
            _ => return,
        }
        self.wake();
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let (Some(t), Some(w)) = (&mut self.trial, &self.window) else { return };
        let Some(since) = t.minimised.filter(|_| !t.restored) else { return };
        t.turns += 1;
        if since.elapsed() >= Trial::MINIMISED {
            t.restored = true;
            w.set_minimized(false);
        } else if self.away {
            el.set_control_flow(ControlFlow::WaitUntil(since + Trial::MINIMISED));
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // Also when Windows is shut down.
        self.game.store_settings(true);
    }
}

fn key(k: &WinKey, mods: ModifiersState) -> Option<Key> {
    Some(match k {
        WinKey::Named(NamedKey::F11) => Key::Full,
        WinKey::Named(NamedKey::Enter) if mods.alt_key() => Key::Full,
        WinKey::Named(n) => match n {
            NamedKey::Enter => Key::Enter,
            NamedKey::Space => Key::Space,
            NamedKey::Escape => Key::Escape,
            NamedKey::ArrowLeft => Key::Left,
            NamedKey::ArrowRight => Key::Right,
            NamedKey::ArrowUp => Key::Up,
            NamedKey::ArrowDown => Key::Down,
            NamedKey::PageUp => Key::PageUp,
            NamedKey::PageDown => Key::PageDown,
            NamedKey::Tab => Key::Tab,
            _ => return None,
        },
        WinKey::Character(c) if mods.control_key() => match c.as_str() {
            "+" | "=" => Key::Bigger,
            "-" => Key::Smaller,
            _ => return None,
        },
        WinKey::Character(c) => Key::Char(c.chars().next()?.to_ascii_lowercase()),
        _ => return None,
    })
}

/// Play. With `trial`, play by itself and close again after that many seconds with the room.
pub fn run(trial: Option<u64>) {
    // Two of them would write over each other's nights. Whoever starts a second one wants to see the first.
    if trial.is_none() && !save::alone() {
        eprintln!("the game is running already");
        return system::bring_forward();
    }
    let hopeless = |e: String| -> ! {
        system::note(&e);
        system::farewell("The game could not open a window on this computer.");
        std::process::exit(1)
    };
    let el = EventLoop::new().unwrap_or_else(|e| hopeless(format!("could not start the window system: {e}")));
    let settings = Settings::load();
    let ears = (!std::env::args().any(|a| a == "--quiet")).then(|| Ears::open(settings.volume as f32 / 100.0));
    let mut game = Game::new(settings);
    game.aloud = ears.is_some();
    // A trial presses its way through a night, and leaves the player's own alone.
    game.keep = trial.is_none();
    let now = Instant::now();
    let mut app = App {
        game,
        ears,
        fonts: fonts(),
        window: None,
        screen: None,
        renewed: vec![],
        trying: None,
        later: None,
        input: Input::default(),
        mods: ModifiersState::default(),
        last: now,
        awake: 0,
        asleep: true,
        away: false,
        trial: trial.map(|s| Trial::new(s as f32)),
        full: false,
        failed: None,
    };
    let ran = el.run_app(&mut app);
    if let Err(e) = ran {
        hopeless(format!("the window system stopped: {e}"));
    }
    if let Some(why) = &app.failed {
        drop(app.window);
        system::farewell(why);
        std::process::exit(1);
    }
    if let Some(t) = &app.trial {
        let wrong = t.report(&app.game.place());
        if let Some(e) = &app.ears {
            println!("sound: {}", e.state());
        }
        for w in &wrong {
            eprintln!("{w}");
        }
        if !wrong.is_empty() {
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: Area = Area { at: (0, 0), size: (1920, 1040) };
    const LEFT: Area = Area { at: (-2560, -200), size: (2560, 1400) };
    const FRAME: (u32, u32) = (16, 39);

    /// The window with its frame, but without the edges nobody sees.
    fn whole(p: &Place, a: &Area) -> bool {
        let (x, y) = (p.at.0 + 8, p.at.1);
        let (w, h) = (p.size.0 as i32, (p.size.1 + FRAME.1) as i32 - 8);
        x >= a.at.0 && y >= a.at.1 && x + w <= a.at.0 + a.size.0 as i32 && y + h <= a.at.1 + a.size.1 as i32
    }

    #[test]
    fn a_window_opens_whole_and_where_it_was() {
        let screens = [DESK, LEFT];
        let fresh = fitting(None, &screens, FRAME).unwrap();
        assert!(whole(&fresh, &DESK) && !fresh.most, "{fresh:?}");
        let p = |x, y, w, h| Some(Place { at: (x, y), size: (w, h), most: false });
        // Where it was, on either screen, and against an edge.
        for (last, on) in [
            (p(300, 200, 1200, 700), DESK),
            (p(-2000, 100, 1600, 900), LEFT),
            (p(-8, 0, 960, 1009), DESK),
            (p(952, 0, 960, 1009), DESK),
        ] {
            assert_eq!(fitting(last, &screens, FRAME), last);
            assert!(whole(&last.unwrap(), &on), "{last:?}");
        }
        // Behind the taskbar, half out of the screen, larger than it, on one that is not there any more.
        for last in [p(300, 700, 1200, 700), p(1500, -300, 1200, 700), p(-8, -8, 3000, 2000), p(5000, 90, 1200, 700)] {
            let now = fitting(last, &screens, FRAME).unwrap();
            assert!(whole(&now, &DESK), "{last:?} became {now:?}");
        }
        // The other screen was taken away.
        let now = fitting(p(-2000, 100, 1600, 900), &[DESK], FRAME).unwrap();
        assert!(whole(&now, &DESK), "{now:?}");
        // It filled the screen, and does so again.
        let most = Some(Place { most: true, ..p(300, 200, 1200, 700).unwrap() });
        assert_eq!(fitting(most, &screens, FRAME), most);
        // A screen that is too small for it gets the smallest one, with its title in sight.
        let small = Area { at: (0, 0), size: (1024, 560) };
        let now = fitting(None, &[small], FRAME).unwrap();
        assert_eq!((now.size, now.at.1), (LEAST, 0));
        assert_eq!(fitting(None, &[], FRAME), None);
    }

    #[test]
    fn the_first_reason_is_kept() {
        let a = Alarm::default();
        assert_eq!(a.raised(), None);
        a.raise("the first".into());
        a.raise("the second".into());
        assert_eq!(a.raised().as_deref(), Some("the first"));
        assert_eq!(a.raised(), None);
    }
}
