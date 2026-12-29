//! The window, the title page and the end of the night.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use interp_gfx::*;
use interp_sim::players::{Player, play_many};
use interp_sim::*;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WinKey, ModifiersState, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::content;
use crate::ears::Ears;
use crate::play::*;
use crate::save::{self, Found, Settings};
use crate::ui::*;
use crate::voices::Cue;

enum Screen {
    Title,
    Intro,
    Play(Box<Play>),
    Ending(Box<Play>),
}

/// After a new page or an open sheet, buttons wait this long, so that the second half
/// of a double click does not press what has just appeared under it.
const HOLD: f32 = 0.35;

/// The night there is to go back to.
enum Saved {
    Nothing,
    Night(Box<Night>),
    /// There was one, but it cannot be played. Says why.
    Lost(&'static str),
}

pub struct Game {
    script: Arc<Script>,
    content: u64,
    screen: Screen,
    pub settings: Settings,
    warm: HashMap<u64, f32>,
    scroll: f32,
    /// How much of a long page is below the edge of the window.
    below: f32,
    quit: bool,
    /// The settings are open on top of whatever is there.
    options: bool,
    /// Looked up when the title page appears.
    saved: Option<Saved>,
    /// Which button Enter would press, on the title page and at the end.
    at: usize,
    hold: f32,
    spots: Vec<(u64, Rect)>,
    /// Tests must not touch the player's own saves.
    keep: bool,
    /// Whether there is sound to show settings for.
    aloud: bool,
    /// For the ears, since the last frame.
    cues: Vec<Cue>,
}

impl Game {
    pub fn new(settings: Settings) -> Game {
        Game {
            script: content::load(),
            content: content::fingerprint(),
            screen: Screen::Title,
            settings,
            warm: HashMap::new(),
            scroll: 0.0,
            below: 0.0,
            quit: false,
            options: false,
            saved: None,
            at: 0,
            hold: 0.0,
            spots: vec![],
            keep: true,
            aloud: false,
            cues: vec![],
        }
    }

    /// See what there is to go on with, and put it aside if it is of no use.
    fn look(&self) -> Saved {
        if !self.keep {
            return Saved::Nothing;
        }
        let why = match save::load_night(self.content) {
            Found::Nothing => return Saved::Nothing,
            Found::Older => "The saved night belongs to an earlier version of the game and cannot be continued.",
            Found::Night(c) => match Night::replay(self.script.clone(), &c) {
                Ok(n) => return Saved::Night(Box::new(n)),
                Err(_) => "The saved night is damaged and cannot be continued.",
            },
            Found::Damaged => "The saved night is damaged and cannot be continued.",
        };
        save::set_aside();
        Saved::Lost(why)
    }

    /// Run one frame. Returns the picture and whether another is wanted soon.
    pub fn frame(&mut self, fonts: &[Font], w: f32, h: f32, dt: f32, input: Input) -> (Canvas, bool) {
        let fit = (w / 1600.0).min(h / 900.0);
        if matches!(self.screen, Screen::Title) && self.saved.is_none() {
            self.saved = Some(self.look());
        }
        let mut ui = Ui {
            c: Canvas::new(w, h),
            fonts,
            input,
            u: fit * self.settings.text as f32 / 100.0,
            dt,
            warm: &mut self.warm,
            moving: false,
            blocked: false,
            spots: vec![],
        };
        if ui.key(Key::Bigger) || ui.key(Key::Smaller) {
            self.settings.text = (self.settings.text + if ui.key(Key::Bigger) { 10 } else { -10 }).clamp(70, 170);
            if self.keep {
                self.settings.store();
            }
        }
        if self.hold > 0.0 {
            self.hold -= dt;
            ui.moving = true;
            ui.input.clicked = false;
            ui.input.keys.retain(|k| !matches!(k, Key::Enter | Key::Space));
        }
        let mut next = None;
        // What is underneath stays in sight but does not react.
        let options = self.options;
        let input = ui.input.clone();
        if options {
            ui.input = Input { mouse: (-9.0, -9.0), ..Default::default() };
        }
        match &mut self.screen {
            Screen::Title => {
                // Few words here, so there is no need for them to grow off the page.
                ui.u = ui.u.min(fit * 1.3);
                let u = ui.u;
                let s = ui.style(SERIF, 74.0, ink::BONE);
                ui.text_center("The Interpreter", s, 0.0, h * 0.24, w);
                let s = ui.style(ITALIC, 21.0, ink::DIM);
                ui.text_center("One room. Two languages. Only you speak both.", s, 0.0, h * 0.24 + 112.0 * u, w);
                let (go, lost) = match &self.saved {
                    Some(Saved::Night(n)) if n.over() => (Some("How the night ended"), None),
                    Some(Saved::Night(_)) => (Some("Go on with the night"), None),
                    Some(Saved::Lost(why)) => (None, Some(*why)),
                    _ => (None, None),
                };
                if let Some(why) = lost {
                    let s = ui.style(ITALIC, 17.0, Color::hex(0xf0937f));
                    ui.text_center(why, s, 40.0 * u, h * 0.52 - 48.0 * u, w - 80.0 * u);
                }
                let mut rows = match go {
                    Some(name) => vec![(100, name), (101, "Begin again")],
                    None => vec![(101, "Begin")],
                };
                rows.extend([(104, "Settings"), (102, "Quit")]);
                ui.step(&mut self.at, rows.len(), Key::Up, Key::Down);
                let enter = ui.key(Key::Enter) || ui.key(Key::Space);
                for (k, (i, name)) in rows.into_iter().enumerate() {
                    let b = Rect::new((w - 320.0 * u) * 0.5, h * 0.52 + 68.0 * u * k as f32, 320.0 * u, 54.0 * u);
                    let on = self.at == k;
                    if !(ui.button(id(&[i]), b, name, if on { "Enter" } else { "" }, on) || (on && enter)) {
                        continue;
                    }
                    match i {
                        100 => {
                            if let Some(Saved::Night(n)) = self.saved.take() {
                                let over = n.over();
                                let mut p = Box::new(Play::new(*n));
                                next = Some(if over {
                                    p.settle();
                                    Screen::Ending(p)
                                } else {
                                    Screen::Play(p)
                                });
                            }
                        }
                        101 => next = Some(Screen::Intro),
                        104 => self.options = true,
                        _ => self.quit = true,
                    }
                }
                let s = ui.style(SERIF, 15.0, ink::FAINT);
                ui.text_center("F11 full screen     Ctrl + and Ctrl \u{2212} text size", s, 0.0, h - 36.0 * u, w);
            }
            Screen::Intro => {
                let u = ui.u;
                let col = 720.0 * u;
                let x = (w - col) * 0.5;
                let s = ui.style(SERIF, 34.0, ink::BONE);
                self.scroll = (self.scroll + ui.roll(h - 120.0 * u)).clamp(0.0, self.below);
                let mut y = h * 0.13 - self.scroll;
                y += ui.text(&self.script.title, s, x, y, col) + 22.0 * u;
                for p in &self.script.intro {
                    let s = ui.style(SERIF, 21.0, ink::BONE.alpha(0.92));
                    let l = ui.lay(&[Span::new(p, s)], col, 1.45);
                    ui.c.text(&l, x, y);
                    y += l.h + 15.0 * u;
                }
                y += 18.0 * u;
                let b = Rect::new(x, foot(&mut ui, y, 52.0), 260.0 * u, 52.0 * u);
                if ui.button(id(&[103]), b, "Sit down", "Enter", true) || ui.key(Key::Enter) || ui.key(Key::Space) {
                    if self.keep {
                        save::forget_night();
                    }
                    next = Some(Screen::Play(Box::new(Play::new(Night::new(self.script.clone())))));
                }
                if ui.key(Key::Escape) {
                    next = Some(Screen::Title);
                }
                self.below = (y + self.scroll + 90.0 * u - h).max(0.0);
                self.scroll = self.scroll.min(self.below);
            }
            Screen::Play(p) => match {
                p.aloud = self.aloud;
                let leave = p.frame(&mut ui);
                self.cues.append(&mut p.cues);
                leave
            } {
                Leave::Stay => {}
                Leave::Spoke => {
                    // Kept when it is over too, until another begins: the ending can be read again.
                    if self.keep {
                        let kept = save::store_night(self.content, &p.night.choices);
                        p.trouble = kept.err().map(|e| e.to_string());
                    }
                    ui.moving = true;
                }
                Leave::Title => next = Some(Screen::Title),
                Leave::Quit => self.quit = true,
                Leave::Settings => self.options = true,
                Leave::Ended => {
                    let night = p.night.clone();
                    let mut p = Play::new(night);
                    p.settle();
                    self.scroll = 0.0;
                    next = Some(Screen::Ending(Box::new(p)));
                }
            },
            Screen::Ending(p) => {
                if p.sheet != Sheet::None {
                    // The notebook can still be read when it is over.
                    if p.frame(&mut ui) != Leave::Stay {
                        next = Some(Screen::Title);
                    }
                    if p.sheet == Sheet::None {
                        self.hold = HOLD;
                    }
                } else {
                    let u = ui.u;
                    let col = 760.0 * u;
                    let x = (w - col) * 0.5;
                    let n = &p.night;
                    self.scroll = (self.scroll + ui.roll(h - 120.0 * u)).clamp(0.0, self.below);
                    let mut y = h * 0.12 - self.scroll;
                    let title =
                        n.ending.and_then(|e| n.script().endings.get(e)).map(|e| e.title.as_str()).unwrap_or("");
                    let s = ui.style(SERIF, 38.0, ink::BONE);
                    y += ui.text(title, s, x, y, col) + 20.0 * u;
                    for t in n.ending_text() {
                        let s = ui.style(SERIF, 21.0, ink::BONE.alpha(0.92));
                        let l = ui.lay(&[Span::new(t, s)], col, 1.45);
                        ui.c.text(&l, x, y);
                        y += l.h + 15.0 * u;
                    }
                    y += 20.0 * u;
                    let bw = 236.0 * u;
                    let by = foot(&mut ui, y, 50.0);
                    ui.step(&mut self.at, 3, Key::Left, Key::Right);
                    let enter = ui.key(Key::Enter) || ui.key(Key::Space);
                    let rows = [
                        (110, "The same night again", "Enter", None),
                        (111, "Read the notebook", "N", Some(Key::Char('n'))),
                        (112, "Leave", "Esc", Some(Key::Escape)),
                    ];
                    for (k, (i, name, hint, key)) in rows.into_iter().enumerate() {
                        let b = Rect::new(x + k as f32 * (bw + 16.0 * u), by, bw, 50.0 * u);
                        let on = self.at == k;
                        let hint = if on {
                            "Enter"
                        } else if k == 0 {
                            ""
                        } else {
                            hint
                        };
                        let hit = ui.button(id(&[i]), b, name, hint, on);
                        if hit || (on && enter) || key.is_some_and(|k| ui.key(k)) {
                            match k {
                                0 => next = Some(Screen::Intro),
                                1 => p.open(Sheet::Notebook),
                                _ => next = Some(Screen::Title),
                            }
                        }
                    }
                    self.below = (y + self.scroll + 90.0 * u - h).max(0.0);
                    self.scroll = self.scroll.min(self.below);
                }
            }
        }
        if options {
            ui.input = input;
            ui.blocked = false;
            ui.spots.clear();
            self.options = !settings_page(&mut ui, &mut self.settings, self.aloud);
            if !self.options {
                self.hold = HOLD;
                if self.keep {
                    self.settings.store();
                }
            }
        }
        let moving = ui.moving || next.is_some() || options != self.options;
        self.spots = std::mem::take(&mut ui.spots);
        let c = ui.c;
        if let Some(s) = next {
            // The room goes quiet when you leave it.
            self.cues.push(Cue::Hush);
            self.cues.push(Cue::Tape(false));
            self.screen = s;
            self.saved = None;
            self.at = 0;
            self.hold = HOLD;
            self.scroll = 0.0;
            self.warm.clear();
        }
        (c, moving)
    }
}

/// Where the buttons of a page go: below the text, or at the foot of the window if
/// the text is longer than that, with the text passing underneath.
fn foot(ui: &mut Ui, y: f32, tall: f32) -> f32 {
    let (w, h, u) = (ui.c.w, ui.c.h, ui.u);
    let low = h - (tall + 32.0) * u;
    if y > low + 1.0 {
        let top = low - 18.0 * u;
        ui.c.fade(Rect::new(0.0, top - 40.0 * u, w, 40.0 * u), ink::NIGHT.alpha(0.0), ink::NIGHT);
        ui.c.fill(Rect::new(0.0, top, w, h - top), ink::NIGHT);
        let s = ui.style(ITALIC, 16.0, ink::DIM);
        ui.text_right("more below", s, w - 16.0 * u, low + (tall * 0.5 - 11.0) * u);
    }
    y.min(low)
}

/// Returns true when it is done.
fn settings_page(ui: &mut Ui, set: &mut Settings, aloud: bool) -> bool {
    // Its own size, so that the buttons stay put while the text size changes.
    let (w, h) = (ui.c.w, ui.c.h);
    let text = ui.u;
    ui.u = (w / 1600.0).min(h / 900.0) * 1.1;
    let u = ui.u;
    ui.c.fill(Rect::new(0.0, 0.0, w, h), Color::hex(0x070605).alpha(0.8));
    let tall = if aloud { 460.0 } else { 400.0 } * u;
    let r = Rect::new((w - 620.0 * u) * 0.5, (h - tall) * 0.5, 620.0 * u, tall);
    ui.c.round(r, ink::PANEL, 8.0 * u);
    ui.c.outline(r, ink::RULE, 8.0 * u, u.max(1.0));
    let s = ui.style(SERIF, 26.0, ink::BONE);
    ui.text_center("Settings", s, r.x, r.y + 22.0 * u, r.w);
    let (left, right) = (r.x + 48.0 * u, r.right() - 48.0 * u);
    let label = ui.style(SERIF, 20.0, ink::BONE);
    let mut y = r.y + 88.0 * u;

    ui.text("Text size", label, left, y + 9.0 * u, 300.0 * u);
    let b = 46.0 * u;
    if ui.button(id(&[121]), Rect::new(right - 210.0 * u, y, b, b), "\u{2212}", "", false) {
        set.text = (set.text - 10).max(70);
    }
    if ui.button(id(&[122]), Rect::new(right - b, y, b, b), "+", "", false) {
        set.text = (set.text + 10).min(170);
    }
    ui.text_center(&format!("{} %", set.text), label, right - 210.0 * u + b, y + 9.0 * u, 210.0 * u - 2.0 * b);
    y += 58.0 * u;
    // Shown at the size it will have.
    ui.c.push_clip(Rect::new(r.x, y, r.w, 74.0 * u));
    let s = Style::new(SERIF, 21.0 * text, ink::HASKAN);
    ui.text("Where were you that night?", s, left, y, r.w);
    ui.c.pop_clip();
    y += 78.0 * u;

    ui.text("Window", label, left, y + 9.0 * u, 300.0 * u);
    for (i, (name, full)) in [("In a window", false), ("Full screen", true)].into_iter().enumerate() {
        let b = Rect::new(right - 330.0 * u + i as f32 * 170.0 * u, y, 160.0 * u, b);
        if ui.button(id(&[123, i as u64]), b, name, "", set.full == full) {
            set.full = full;
        }
    }
    if aloud {
        y += 60.0 * u;
        ui.text("Volume", label, left, y + 9.0 * u, 300.0 * u);
        if ui.button(id(&[125]), Rect::new(right - 210.0 * u, y, b, b), "\u{2212}", "", false) {
            set.volume = (set.volume - 10).max(0);
        }
        if ui.button(id(&[126]), Rect::new(right - b, y, b, b), "+", "", false) {
            set.volume = (set.volume + 10).min(100);
        }
        let now = if set.volume == 0 { "off".to_string() } else { format!("{} %", set.volume) };
        ui.text_center(&now, label, right - 210.0 * u + b, y + 9.0 * u, 210.0 * u - 2.0 * b);
    }
    let b = Rect::new(r.x + (r.w - 220.0 * u) * 0.5, r.bottom() - 74.0 * u, 220.0 * u, 50.0 * u);
    ui.button(id(&[124]), b, "Done", "Esc", true) || ui.key(Key::Escape) || ui.key(Key::Enter)
}

// ---- the window ----------------------------------------------------------------

struct Screenful {
    window: Arc<Window>,
    gpu: Gpu,
    surface: wgpu_surface::Held,
    painter: Painter,
}

mod wgpu_surface {
    //! Keeps the window's drawing surface set up as its size changes.
    use interp_gfx::Gpu;
    use interp_gfx::wgpu::*;

    pub struct Held {
        pub surface: Surface<'static>,
        pub config: SurfaceConfiguration,
        pub view_format: TextureFormat,
    }

    impl Held {
        pub fn new(gpu: &Gpu, surface: Surface<'static>, w: u32, h: u32) -> Option<Held> {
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
        pub fn resize(&mut self, gpu: &Gpu, w: u32, h: u32) {
            if w > 0 && h > 0 {
                self.config.width = w;
                self.config.height = h;
                self.surface.configure(&gpu.device, &self.config);
            }
        }
    }
}

struct App {
    game: Game,
    ears: Option<Ears>,
    fonts: Vec<Font>,
    screen: Option<Screenful>,
    input: Input,
    mods: ModifiersState,
    last: Instant,
    /// Frames still to draw before going quiet.
    awake: u32,
    /// Close by itself after this long: for the build machines.
    until: Option<Instant>,
    /// Whether the window is full screen right now.
    full: bool,
    drawn: u32,
}

impl App {
    fn wake(&mut self) {
        self.awake = 3;
        if let Some(s) = &self.screen {
            s.window.request_redraw();
        }
    }

    fn apply_full(&mut self) {
        if self.full == self.game.settings.full {
            return;
        }
        self.full = self.game.settings.full;
        if let Some(s) = &self.screen {
            s.window.set_fullscreen(self.game.settings.full.then_some(Fullscreen::Borderless(None)));
        }
    }

    fn draw(&mut self, el: &ActiveEventLoop) {
        let Some(s) = &mut self.screen else { return };
        let size = s.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        if size.width != s.surface.config.width || size.height != s.surface.config.height {
            s.surface.resize(&s.gpu, size.width, size.height);
        }
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        let input = std::mem::take(&mut self.input);
        self.input.mouse = input.mouse;
        self.input.down = input.down;
        let (c, moving) = self.game.frame(&self.fonts, size.width as f32, size.height as f32, dt, input);
        let cues = std::mem::take(&mut self.game.cues);
        if let Some(e) = &self.ears {
            e.volume(self.game.settings.volume as f32 / 100.0);
            e.hear(cues);
        }
        use interp_gfx::wgpu::{CurrentSurfaceTexture as T, TextureViewDescriptor};
        match s.surface.surface.get_current_texture() {
            T::Success(t) | T::Suboptimal(t) => {
                let view = t
                    .texture
                    .create_view(&TextureViewDescriptor { format: Some(s.surface.view_format), ..Default::default() });
                s.painter.paint(&s.gpu, &self.fonts, &c, &view, Some(ink::NIGHT));
                s.window.pre_present_notify();
                s.gpu.queue.present(t);
                self.drawn += 1;
            }
            T::Outdated | T::Lost => {
                let (w, h) = (size.width, size.height);
                s.surface.resize(&s.gpu, w, h);
                self.awake = self.awake.max(2);
            }
            _ => {}
        }
        if self.game.quit {
            el.exit();
        }
        self.awake = if moving { 2 } else { self.awake.saturating_sub(1) };
        if let Some(t) = self.until {
            self.awake = 2;
            if Instant::now() > t {
                println!("{} frames drawn in a real window with {}", self.drawn, s.gpu.name());
                if let Some(e) = &self.ears {
                    println!("sound: {}", e.state());
                }
                el.exit();
            }
        }
        if self.awake > 0 {
            s.window.request_redraw();
        }
        self.apply_full();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        let size = el
            .primary_monitor()
            .or_else(|| el.available_monitors().next())
            .map(|m| m.size())
            .filter(|s| s.width > 0)
            .map(|s| ((s.width as f32 * 0.8) as u32, (s.height as f32 * 0.8) as u32))
            .unwrap_or((1440, 810));
        let attrs = Window::default_attributes()
            .with_title("The Interpreter")
            .with_window_icon(winit::window::Icon::from_rgba(crate::icon::draw(64), 64, 64).ok())
            .with_inner_size(winit::dpi::PhysicalSize::new(size.0, size.1))
            .with_min_inner_size(winit::dpi::PhysicalSize::new(960, 600));
        let window = Arc::new(el.create_window(attrs).expect("could not open a window"));
        let w = window.clone();
        let software = std::env::args().any(|a| a == "--software");
        let made = Gpu::new(move |i| i.create_surface(w.clone()).ok(), software);
        let (gpu, surface) = made.unwrap_or_else(|e| panic!("{e}"));
        let size = window.inner_size();
        let surface = wgpu_surface::Held::new(&gpu, surface.expect("no surface to draw on"), size.width, size.height)
            .expect("this graphics device cannot draw to the window");
        let painter = Painter::new(&gpu, surface.view_format);
        self.screen = Some(Screenful { window, gpu, surface, painter });
        self.apply_full();
        self.wake();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => el.exit(),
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
                let alt_enter = self.mods.alt_key() && event.logical_key == WinKey::Named(NamedKey::Enter);
                let key = match &event.logical_key {
                    WinKey::Named(NamedKey::F11) => Some(Key::Full),
                    _ if alt_enter => Some(Key::Full),
                    WinKey::Named(n) => match n {
                        NamedKey::Enter => Some(Key::Enter),
                        NamedKey::Space => Some(Key::Space),
                        NamedKey::Escape => Some(Key::Escape),
                        NamedKey::ArrowLeft => Some(Key::Left),
                        NamedKey::ArrowRight => Some(Key::Right),
                        NamedKey::ArrowUp => Some(Key::Up),
                        NamedKey::ArrowDown => Some(Key::Down),
                        NamedKey::PageUp => Some(Key::PageUp),
                        NamedKey::PageDown => Some(Key::PageDown),
                        NamedKey::Tab => Some(Key::Tab),
                        _ => None,
                    },
                    WinKey::Character(c) if self.mods.control_key() => match c.as_str() {
                        "+" | "=" => Some(Key::Bigger),
                        "-" => Some(Key::Smaller),
                        _ => None,
                    },
                    WinKey::Character(c) => c.chars().next().map(|c| Key::Char(c.to_ascii_lowercase())),
                    _ => None,
                };
                // Holding a key down must not talk for you.
                let repeats =
                    matches!(key, Some(Key::Up | Key::Down | Key::Left | Key::Right | Key::PageUp | Key::PageDown));
                if event.repeat && !repeats {
                    return;
                }
                if key == Some(Key::Full) {
                    self.game.settings.full = !self.game.settings.full;
                    self.game.settings.store();
                    self.apply_full();
                } else if let Some(k) = key {
                    self.input.keys.push(k);
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Focused(_) => {}
            _ => return,
        }
        self.wake();
    }
}

/// Play. With `trial`, close again after that many seconds.
pub fn run(trial: Option<u64>) {
    let el = EventLoop::new().expect("could not start the window system");
    el.set_control_flow(ControlFlow::Wait);
    let settings = Settings::load();
    // Off until the voices belong to people: the first version is text alone.
    let ears = std::env::args().any(|a| a == "--sound").then(|| Ears::open(settings.volume as f32 / 100.0));
    let mut game = Game::new(settings);
    game.aloud = ears.is_some();
    let mut app = App {
        game,
        ears,
        fonts: fonts(),
        screen: None,
        input: Input::default(),
        mods: ModifiersState::default(),
        last: Instant::now(),
        awake: 0,
        until: trial.map(|s| Instant::now() + std::time::Duration::from_secs(s)),
        drawn: 0,
        full: false,
    };
    el.run_app(&mut app).expect("the window system stopped");
    if trial.is_some() && app.drawn == 0 {
        eprintln!("the window opened but nothing was drawn");
        std::process::exit(1);
    }
}

// ---- without a window -------------------------------------------------------------

/// Draw a set of screens to files, for looking at.
pub fn pictures(dir: &str) {
    let dir = Path::new(dir);
    std::fs::create_dir_all(dir).expect("could not make the folder for pictures");
    let (gpu, _) = Gpu::new(|_| None, false).unwrap_or_else(|e| panic!("{e}"));
    println!("drawing with {}", gpu.name());
    let fonts = fonts();
    let mut painter = Painter::new(&gpu, FORMAT);
    let mut shoot = |name: &str, game: &mut Game, w: u32, h: u32| {
        let mut c = None;
        for _ in 0..30 {
            c = Some(
                game.frame(&fonts, w as f32, h as f32, 0.05, Input { mouse: (-9.0, -9.0), ..Default::default() }).0,
            );
        }
        let t = gpu.target(w, h);
        painter.paint(&gpu, &fonts, &c.unwrap(), &t.create_view(&Default::default()), Some(ink::NIGHT));
        let path = dir.join(format!("{name}.png"));
        write_png(&path, w, h, &gpu.read(&t)).expect("could not write a picture");
        println!("{}", path.display());
    };
    write_png(&dir.join("icon.png"), 256, 256, &crate::icon::draw(256)).expect("could not write a picture");
    let mut game = Game::new(Settings::default());
    shoot("title", &mut game, 1600, 900);
    game.options = true;
    shoot("settings", &mut game, 1600, 900);
    game.options = false;
    game.screen = Screen::Intro;
    shoot("intro", &mut game, 1600, 900);
    game.settings.text = 170;
    shoot("intro_large", &mut game, 1280, 720);
    game.screen = Screen::Play(Box::new(Play::new(Night::new(content::load()))));
    if let Screen::Play(p) = &mut game.screen {
        p.settle();
    }
    shoot("first_large", &mut game, 1280, 720);
    game.settings.text = 100;
    // A reckless night, stopping at interesting places.
    let script = content::load();
    let mut done = [false; 6];
    'seeds: for seed in 0..200u64 {
        let mut d = players::Dice::new(seed);
        let mut n = Night::new(script.clone());
        while n.current.is_some() {
            let k = n.current.as_ref().unwrap();
            let spot = if !n.accusations.is_empty() && n.accusations.last().unwrap().moment == k.moment {
                0
            } else if !k.replies.is_empty() {
                1
            } else if k.pieces.len() >= 3 && n.turn > 4 {
                2
            } else if n.turn > 9 {
                3
            } else if !k.quiet.is_empty() {
                4
            } else {
                5
            };
            if !done[spot] {
                done[spot] = true;
                let name = ["accused", "asked", "three", "later", "quiet", "first"][spot];
                let mut p = Play::new(n.clone());
                p.settle();
                if spot == 2 {
                    let picks: Vec<Pick> = k.pieces.iter().map(|p| *p.picks().last().unwrap()).collect();
                    p.set_picks(&picks);
                }
                game.screen = Screen::Play(Box::new(p));
                shoot(name, &mut game, 1600, 900);
                if spot == 3 {
                    if let Screen::Play(p) = &mut game.screen {
                        p.open(Sheet::Notebook);
                    }
                    shoot("notebook", &mut game, 1600, 900);
                    for (sheet, name) in [(Sheet::Folder, "papers"), (Sheet::Menu, "menu")] {
                        if let Screen::Play(p) = &mut game.screen {
                            p.open(sheet);
                        }
                        shoot(name, &mut game, 1600, 900);
                    }
                    game.settings.text = 130;
                    if let Screen::Play(p) = &mut game.screen {
                        p.sheet = Sheet::None;
                    }
                    shoot("small_window_big_text", &mut game, 1280, 720);
                    game.settings.text = 100;
                }
            }
            if done.iter().all(|d| *d) {
                break 'seeds;
            }
            let who = if seed % 2 == 0 { Player::Reckless } else { Player::Occasional };
            let c = players::choose(who, &n, &mut d);
            n.choose(&c).unwrap();
        }
    }
    let n = players::play(&script, Player::Honest, 0);
    let mut p = Play::new(n);
    p.settle();
    game.screen = Screen::Ending(Box::new(p));
    shoot("ending", &mut game, 1600, 900);
}

/// Play a night by itself for a while and write down what would be heard, since
/// the machine this was made on has no loudspeakers.
pub fn listen(path: &str, seconds: usize) {
    use interp_sound::{Mixer, RATE, noise, wav};
    let fonts = fonts();
    let mut g = Game::new(Settings::default());
    g.keep = false;
    g.aloud = true;
    g.screen = Screen::Play(Box::new(Play::new(Night::new(g.script.clone()))));
    let mut mixer = Mixer::new(1.0);
    let mut out = Vec::with_capacity(seconds * RATE * 2);
    let mut thinking = 0.0;
    for _ in 0..seconds * 60 {
        let mut input = Input { mouse: (-9.0, -9.0), ..Default::default() };
        if matches!(&g.screen, Screen::Play(p) if p.choosing()) {
            thinking += 1.0 / 60.0;
            if thinking > 1.2 {
                thinking = 0.0;
                input.keys.extend([Key::Char('1'), Key::Enter]);
            }
        }
        let _ = g.frame(&fonts, 1600.0, 900.0, 1.0 / 60.0, input);
        for c in g.cues.drain(..) {
            match c {
                Cue::Speak { samples, pan, loud } => mixer.speak(samples, pan, loud),
                Cue::Noise { which, take, pan } => mixer.play(noise(which, take), pan, 1.0),
                Cue::Tape(on) => mixer.air.tape = on,
                Cue::Hush => mixer.hush(),
            }
        }
        for _ in 0..RATE / 60 {
            let (l, r) = mixer.next();
            out.extend([l, r]);
        }
    }
    std::fs::write(path, wav(&out, 2)).expect("could not write the sound");
}

/// Compare pictures drawn by two graphics drivers. They may differ by a hair, no more.
pub fn compare(a: &str, b: &str) -> i32 {
    let mut bad = 0;
    let mut names: Vec<_> = std::fs::read_dir(a).expect("no such folder").flatten().map(|e| e.file_name()).collect();
    names.sort();
    for n in &names {
        let (x, y) = (read_png(&Path::new(a).join(n)), read_png(&Path::new(b).join(n)));
        let (Ok(x), Ok(y)) = (x, y) else {
            println!("{}: missing or broken", n.display());
            bad += 1;
            continue;
        };
        let far = x.iter().zip(&y).filter(|(a, b)| a.abs_diff(**b) > 24).count();
        let mean = x.iter().zip(&y).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / x.len().max(1) as f64;
        let share = far as f64 / x.len().max(1) as f64 * 100.0;
        println!("{}: differs by {mean:.4} of 255 on average, {share:.3}% clearly different", n.display());
        bad += (x.len() != y.len() || mean > 0.5 || share > 0.2) as i32;
    }
    (bad > 0 || names.is_empty()) as i32
}

/// Whole nights with no window. Used on the build machines, where the finished
/// program itself is run.
pub fn check() -> i32 {
    let script = content::load();
    let mut bad = 0;
    for p in players::PLAYERS {
        let t = play_many(&script, p, 200);
        println!("{p:?}: {} nights, {} accusations, {} faults", t.nights, t.accusations, t.faults.len());
        bad += t.faults.len();
    }
    (bad > 0) as i32
}

/// Leave a note if the game falls over, and say where it is.
pub fn catch_crashes() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!("The Interpreter {} stopped.\n\n{info}\n", env!("CARGO_PKG_VERSION"));
        eprintln!("{text}");
        let path = save::folder().join("crash.txt");
        let _ = std::fs::create_dir_all(save::folder());
        let kept = std::fs::write(&path, &text).is_ok();
        let windowed = std::env::args().len() == 1;
        if windowed {
            let place = if kept { format!("\nThis note was saved as\n{}", path.display()) } else { String::new() };
            message(&format!("{text}{place}"));
        }
    }));
}

#[cfg(windows)]
fn message(text: &str) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain([0]).collect::<Vec<u16>>();
    // Both strings end in a zero and live until the box is closed.
    unsafe { MessageBoxW(0, wide(text).as_ptr(), wide("The Interpreter").as_ptr(), 0x10) };
}
#[cfg(not(windows))]
fn message(_: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Click about at random, as a mouse would, and see that every screen can
    /// be used at every size and nothing falls over.
    fn wander(seed: u64, w: f32, h: f32, text: i32, mouse_only: bool) -> u32 {
        let fonts = fonts();
        let mut g = Game::new(Settings { text, full: false, volume: 80 });
        g.keep = false;
        let mut d = players::Dice::new(seed);
        let mut ended = 0;
        for step in 0..5000 {
            let mut input = Input { mouse: (-9.0, -9.0), ..Default::default() };
            if step % 2 == 1 && !g.spots.is_empty() {
                if mouse_only || d.below(2) == 0 {
                    // The things that move the night on come up more often.
                    let on: Vec<_> = g
                        .spots
                        .iter()
                        .filter(|(i, _)| [9, 40, 41, 60, 101, 103, 110, 124].iter().any(|k| *i == id(&[*k])))
                        .collect();
                    let talking = matches!(&g.screen, Screen::Play(p) if p.sheet == Sheet::None && !p.choosing());
                    let (_, r) = if talking && d.below(4) > 0 {
                        (0, Rect::new(0.0, h * 0.25, w, h * 0.5))
                    } else if !on.is_empty() && d.below(3) > 0 {
                        *on[0]
                    } else {
                        g.spots[d.below(g.spots.len())]
                    };
                    input.mouse = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                    input.clicked = true;
                    input.wheel = d.below(5) as f32 - 2.0;
                } else {
                    let keys = [
                        Key::Enter,
                        Key::Space,
                        Key::Left,
                        Key::Right,
                        Key::Up,
                        Key::Down,
                        Key::Char('n'),
                        Key::Char('f'),
                        Key::Escape,
                        Key::Tab,
                        Key::PageUp,
                        Key::PageDown,
                        Key::Char('2'),
                        Key::Char('4'),
                    ];
                    input.keys.push(keys[d.below(keys.len())]);
                }
            }
            let was_ending = matches!(g.screen, Screen::Ending(_));
            g.frame(&fonts, w, h, 0.5, input);
            if !was_ending && matches!(g.screen, Screen::Ending(_)) {
                ended += 1;
            }
            // Buttons are always on the screen, except where the page scrolls.
            for (i, r) in &g.spots {
                if *i != 0 {
                    assert!(
                        r.x >= -1.0 && r.right() <= w + 1.0 && r.y >= -1.0 && r.bottom() <= h + 1.0,
                        "{r:?} is outside {w} by {h}, text {text}"
                    );
                }
            }
        }
        if ended == 0 {
            let at = match &g.screen {
                Screen::Title => "title".to_string(),
                Screen::Intro => "intro".to_string(),
                Screen::Play(p) => {
                    format!("play, sheet {:?}, {} choices, over {}", p.sheet, p.night.choices.len(), p.night.over())
                }
                Screen::Ending(_) => "ending".to_string(),
            };
            eprintln!("{w} by {h}: {at}, spots {:?}", g.spots);
        }
        ended
    }

    /// A game at the table with nothing saved, and a way to run it for a while.
    fn at_the_table(n: Night) -> Game {
        let mut g = Game::new(Settings::default());
        g.keep = false;
        g.screen = Screen::Play(Box::new(Play::new(n)));
        g
    }
    fn run(g: &mut Game, fonts: &[Font], mouse: (f32, f32), seconds: f32, click: bool, keys: &[Key]) {
        let mut input = Input { mouse, clicked: click, keys: keys.to_vec(), ..Default::default() };
        for _ in 0..(seconds * 60.0).round().max(1.0) as usize {
            g.frame(fonts, 1600.0, 900.0, 1.0 / 60.0, input);
            input = Input { mouse, ..Default::default() };
        }
    }
    fn table(g: &Game) -> &Play {
        match &g.screen {
            Screen::Play(p) => p,
            _ => panic!("not at the table"),
        }
    }
    fn middle(g: &Game, i: &[u64]) -> (f32, f32) {
        let (_, r) = g.spots.iter().find(|(k, _)| *k == id(i)).expect("no such button");
        (r.x + r.w * 0.5, r.y + r.h * 0.5)
    }

    #[test]
    fn a_click_that_comes_late_says_nothing() {
        let fonts = fonts();
        for late in [0.02, 0.06, 0.15, 0.25, 0.4] {
            for keys in [&[][..], &[Key::Enter], &[Key::Space]] {
                let mut g = at_the_table(Night::new(content::load()));
                while !table(&g).choosing() {
                    run(&mut g, &fonts, (-9.0, -9.0), 0.1, false, &[]);
                }
                run(&mut g, &fonts, (-9.0, -9.0), 1.0, false, &[]);
                let say = middle(&g, &[40]);
                run(&mut g, &fonts, say, 0.1, keys.is_empty(), keys);
                assert_eq!(table(&g).night.choices.len(), 1);
                // They talk until the end. Then the click that was meant for them.
                while !table(&g).choosing() {
                    run(&mut g, &fonts, say, 0.0, false, &[]);
                }
                run(&mut g, &fonts, say, late, false, &[]);
                run(&mut g, &fonts, say, 0.0, keys.is_empty(), keys);
                run(&mut g, &fonts, say, 0.3, false, &[]);
                assert_eq!(table(&g).night.choices.len(), 1, "{late} seconds late, {keys:?}");
                run(&mut g, &fonts, say, 0.6, false, &[]);
                assert!(table(&g).choosing());
            }
        }
    }

    #[test]
    fn the_buttons_at_the_top_work_while_they_talk() {
        let fonts = fonts();
        for (button, sheet) in [(2, Sheet::Menu), (3, Sheet::Notebook)] {
            let mut g = at_the_table(Night::new(content::load()));
            run(&mut g, &fonts, (-9.0, -9.0), 0.1, false, &[]);
            assert!(!table(&g).choosing());
            let b = middle(&g, &[button]);
            run(&mut g, &fonts, b, 0.0, true, &[]);
            assert_eq!(table(&g).sheet, sheet);
            assert!(!table(&g).choosing(), "the talk was skipped");
        }
    }

    /// The first turn of some night that has what you ask for.
    fn turn_with(f: impl Fn(&Current) -> bool) -> Night {
        let script = content::load();
        for seed in 0..60 {
            let mut d = players::Dice::new(seed);
            let mut n = Night::new(script.clone());
            while let Some(c) = &n.current {
                if f(c) {
                    return n;
                }
                let c = players::choose(Player::Random, &n, &mut d);
                n.choose(&c).unwrap();
            }
        }
        panic!("no such turn in sixty nights");
    }

    #[test]
    fn a_whisper_can_be_chosen_by_keys() {
        let fonts = fonts();
        let n = turn_with(|c| c.replies.is_empty() && !c.quiet.is_empty());
        let (turns, pieces) = (n.choices.len(), n.current.as_ref().unwrap().pieces.len());
        let mut g = at_the_table(n);
        run(&mut g, &fonts, (-9.0, -9.0), 20.0, false, &[]);
        for _ in 0..pieces {
            run(&mut g, &fonts, (-9.0, -9.0), 0.0, false, &[Key::Right]);
        }
        run(&mut g, &fonts, (-9.0, -9.0), 0.0, false, &[Key::Down]);
        run(&mut g, &fonts, (-9.0, -9.0), 0.1, false, &[Key::Enter]);
        let p = table(&g);
        assert_eq!(p.night.choices.len(), turns + 1);
        assert!(matches!(p.night.choices.last(), Some(Choice::Render { quiet: Some(0), .. })));
    }

    #[test]
    fn nothing_moves_under_the_mouse_while_you_choose() {
        let fonts = fonts();
        let script = content::load();
        let mut d = players::Dice::new(5);
        for (seed, w, h) in [(1, 1600.0, 900.0), (2, 1280.0, 720.0), (3, 960.0, 600.0)] {
            let mut e = players::Dice::new(seed);
            let mut n = Night::new(script.clone());
            while let Some(c) = n.current.clone() {
                if c.replies.is_empty() {
                    let mut g = at_the_table(n.clone());
                    if let Screen::Play(p) = &mut g.screen {
                        p.settle();
                    }
                    let mut tall = vec![];
                    for _ in 0..6 {
                        let picks: Vec<Pick> = c.pieces.iter().map(|p| p.picks()[d.below(p.picks().len())]).collect();
                        if let Screen::Play(p) = &mut g.screen {
                            p.set_picks(&picks);
                        }
                        g.frame(&fonts, w, h, 0.02, Input { mouse: (-9.0, -9.0), ..Default::default() });
                        tall.push(table(&g).tall);
                    }
                    assert!(tall.iter().all(|t| (t - tall[0]).abs() < 0.5), "{tall:?} at {}", script.lines[c.line].id);
                }
                let c = players::choose(Player::Random, &n, &mut e);
                n.choose(&c).unwrap();
            }
        }
    }

    #[test]
    fn nights_can_be_played_with_the_mouse_alone() {
        assert!(wander(1, 1600.0, 900.0, 100, true) > 0);
    }

    #[test]
    fn every_size_of_window_and_text_works() {
        std::thread::scope(|s| {
            for (i, (w, h, t)) in [
                (960.0, 600.0, 100),
                (1280.0, 720.0, 170),
                (1920.0, 1080.0, 70),
                (3840.0, 2160.0, 130),
                (2560.0, 1080.0, 170),
            ]
            .into_iter()
            .enumerate()
            {
                s.spawn(move || assert!(wander(i as u64 + 2, w, h, t, false) > 0, "no night ended at {w} by {h}"));
            }
        });
    }
}
