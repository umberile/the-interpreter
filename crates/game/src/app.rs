//! The window, the title page and the end of the night.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use interp_gfx::*;
use interp_sim::players::{Player, play_many};
use interp_sim::*;
use interp_stage::{Detail, Quality};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WinKey, ModifiersState, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::backdrop::Backdrop;
use crate::book;
use crate::content;
use crate::ears::Ears;
use crate::play::*;
use crate::room::Scene;
use crate::save::{self, Found, Look, Settings};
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
    /// Which page of the introduction or the ending is open.
    page: usize,
    cursor: Cursor,
    quit: bool,
    /// The settings are open on top of whatever is there.
    options: bool,
    /// Looked up when the title page appears.
    saved: Option<Saved>,
    hold: f32,
    spots: Vec<(u64, Rect)>,
    /// Tests must not touch the player's own saves.
    keep: bool,
    /// Whether there is sound to show settings for.
    aloud: bool,
    /// Whether there is a picture of the room. Without one, a night is words alone.
    pub room: bool,
    /// How far it is with getting ready, 0 to 1.
    pub loading: f32,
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
            page: 0,
            cursor: Cursor::default(),
            quit: false,
            options: false,
            saved: None,
            hold: 0.0,
            spots: vec![],
            keep: true,
            aloud: false,
            room: false,
            loading: 1.0,
            cues: vec![],
        }
    }

    /// See what there is to go on with, and put it aside if it is of no use.
    fn find_saved(&self) -> Saved {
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
        if matches!(self.screen, Screen::Title) && self.saved.is_none() {
            self.saved = Some(self.find_saved());
        }
        let mut ui = Ui::new(w, h, fonts, input, self.settings.text, dt, &mut self.warm);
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
        let options = self.options;
        let look = if self.room { self.settings.look } else { Look::Text };
        match &mut self.screen {
            // A page of its own. The night waits underneath.
            screen if options => {
                if matches!(screen, Screen::Play(p) if p.look == Look::Room) {
                    crate::room::foot_of_ink(&mut ui);
                }
                self.options = !book::settings(&mut ui, &mut self.settings, &mut self.cursor, self.aloud, self.room);
                if !self.options {
                    self.cursor = Cursor::default();
                    if self.keep {
                        self.settings.store();
                    }
                }
            }
            Screen::Title => {
                // Few words here, so there is no need for them to grow off the page.
                ui.u = ui.small();
                let u = ui.u;
                let mut y = book::title(&mut ui);
                let (go, lost) = match &self.saved {
                    Some(Saved::Night(n)) if n.over() => (Some("How the night ended"), None),
                    Some(Saved::Night(_)) => (Some("Go on with the night"), None),
                    Some(Saved::Lost(why)) => (None, Some(*why)),
                    _ => (None, None),
                };
                if let Some(why) = lost {
                    let s = ui.style(ITALIC, 19.0, ink::RED);
                    y += ui.text_center(why, s, 40.0 * u, y - 14.0 * u, w - 80.0 * u);
                }
                let n = if go.is_some() { 4.0 } else { 3.0 };
                let step = ((h - 24.0 * ui.fit - y) / n).min(62.0 * u);
                ui.begin_menu(self.cursor);
                let mut b = |ui: &mut Ui, n: u64, label: &str| {
                    let r = Rect::new((w - 330.0 * u) * 0.5, y, 330.0 * u, step - 12.0 * u);
                    y += step;
                    ui.button(id(&[n]), r, label, "", false)
                };
                if go.is_some_and(|name| b(&mut ui, 100, name))
                    && let Some(Saved::Night(n)) = self.saved.take()
                {
                    let over = n.over();
                    let mut p = Box::new(Play::new(*n));
                    next = Some(if over {
                        p.settle();
                        Screen::Ending(p)
                    } else {
                        Screen::Play(p)
                    });
                }
                if b(&mut ui, 101, if go.is_some() { "Begin again" } else { "Begin" }) {
                    next = Some(Screen::Intro);
                }
                if b(&mut ui, 104, "Settings") {
                    self.options = true;
                }
                if b(&mut ui, 102, "Quit") {
                    self.quit = true;
                }
                self.cursor = ui.end_menu();
            }
            Screen::Intro => {
                let paras: Vec<&str> = self.script.intro.iter().map(String::as_str).collect();
                let pages = book::Pages::set(&ui, &self.script.title, &paras);
                self.page = self.page.min(pages.len() - 1);
                let foot = pages.draw(&mut ui, self.page);
                if book::turn(&mut ui, foot, &mut self.page, pages.len()) {
                    if self.keep {
                        save::forget_night();
                    }
                    next = Some(Screen::Play(Box::new(Play::new(Night::new(self.script.clone())))));
                }
                if ui.key(Key::Escape) {
                    next = Some(Screen::Title);
                }
            }
            // Nobody sits down in a room that is not there yet.
            Screen::Play(_) if look == Look::Room && self.loading < 1.0 => {
                book::inking(&mut ui, self.loading);
                ui.moving = true;
                if ui.key(Key::Escape) {
                    next = Some(Screen::Title);
                }
            }
            Screen::Play(p) => {
                p.aloud = self.aloud;
                p.look = look;
                let leave = p.frame(&mut ui);
                self.cues.append(&mut p.cues);
                match leave {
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
                        let mut p = Play::new(p.night.clone());
                        p.settle();
                        next = Some(Screen::Ending(Box::new(p)));
                    }
                }
            }
            Screen::Ending(p) if p.sheet != Sheet::None => {
                // The notebook can still be read when it is over.
                if p.frame(&mut ui) != Leave::Stay {
                    next = Some(Screen::Title);
                }
                if p.sheet == Sheet::None {
                    self.hold = HOLD;
                }
            }
            Screen::Ending(p) => {
                let n = &p.night;
                let title = n.ending.and_then(|e| n.script().endings.get(e)).map(|e| e.title.as_str()).unwrap_or("");
                let paras = n.ending_text();
                let pages = book::Pages::set(&ui, title, &paras);
                self.page = self.page.min(pages.len() - 1);
                let foot = pages.draw(&mut ui, self.page);
                if self.page + 1 < pages.len() {
                    book::turn(&mut ui, foot, &mut self.page, pages.len());
                } else {
                    if ui.key(Key::PageUp) && self.page > 0 {
                        self.page -= 1;
                    }
                    let size = ui.u;
                    ui.u = ui.small().min(foot.w / 700.0);
                    let u = ui.u;
                    ui.begin_menu(self.cursor);
                    let (gap, tall) = (14.0 * u, 46.0 * u);
                    let wide = (foot.w - 2.0 * gap) / 3.0;
                    let b = |i: f32| Rect::new(foot.x + i * (wide + gap), foot.bottom() - tall, wide, tall);
                    if ui.button(id(&[110]), b(0.0), "The same night again", "", true) {
                        next = Some(Screen::Intro);
                    }
                    if ui.button(id(&[111]), b(1.0), "Read the notebook", "N", false) || ui.key(Key::Char('n')) {
                        p.open(Sheet::Notebook);
                    }
                    if ui.button(id(&[112]), b(2.0), "Leave", "Esc", false) || ui.key(Key::Escape) {
                        next = Some(Screen::Title);
                    }
                    self.cursor = ui.end_menu();
                    ui.u = size;
                }
            }
        }
        if options != self.options {
            self.cursor = Cursor::default();
            self.hold = HOLD;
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
            self.hold = HOLD;
            self.page = 0;
            self.cursor = Cursor::default();
            self.warm.clear();
        }
        (c, moving)
    }

    /// Where the game is, in words, for tests and trials.
    fn place(&self) -> String {
        match &self.screen {
            Screen::Title => "the title".into(),
            Screen::Intro => "the introduction".into(),
            Screen::Play(p) => {
                format!("a night, {:?}, {:?} open, {} lines said", p.look, p.sheet, p.night.choices.len())
            }
            Screen::Ending(_) => "the ending".into(),
        }
    }

    /// The room, when it is to be printed behind the page that was just made. Nothing means plain ink.
    pub fn scene(&self, w: f32, h: f32) -> Option<Scene<'_>> {
        let (fit, u) = units(w, h, self.settings.text);
        match &self.screen {
            Screen::Play(_) if self.loading < 1.0 => None,
            Screen::Play(p) if p.look == Look::Room && !matches!(p.sheet, Sheet::Notebook | Sheet::Folder) => {
                Some(p.scene(w, h, u / fit))
            }
            _ => None,
        }
    }
}

// ---- the window ----------------------------------------------------------------

struct Screenful {
    window: Arc<Window>,
    gpu: Gpu,
    surface: wgpu_surface::Held,
    painter: Painter,
    /// The room, once there is one.
    backdrop: Option<Backdrop>,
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
    /// Play by itself and close after this long: for the build machines.
    until: Option<Instant>,
    /// When it last pressed Enter for that, and how long the pages took to lay out, in seconds.
    pressed: Instant,
    took: Vec<f32>,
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
        let mut input = std::mem::take(&mut self.input);
        self.input.mouse = input.mouse;
        self.input.down = input.down;
        if self.until.is_some() && self.pressed.elapsed().as_secs_f32() > 0.35 {
            self.pressed = Instant::now();
            input.keys.push(Key::Enter);
        }
        // The room gets ready while the title is read.
        if let Some(b) = &mut s.backdrop {
            let ready = b.ready();
            (self.game.room, self.game.loading) = (ready.is_some(), ready.unwrap_or(1.0));
        }
        let begun = Instant::now();
        let (c, moving) = self.game.frame(&self.fonts, size.width as f32, size.height as f32, dt, input);
        if self.until.is_some() {
            self.took.push(begun.elapsed().as_secs_f32());
        }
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
                let window = (size.width as f32, size.height as f32);
                let mut due = None;
                let clear = match (self.game.scene(window.0, window.1), &mut s.backdrop) {
                    (Some(scene), Some(b)) => {
                        b.print(&s.gpu, &view, window, &scene, false);
                        due = b.due();
                        None
                    }
                    _ => Some(ink::INK),
                };
                // Sleep until something happens, or until the picture has moved on.
                el.set_control_flow(due.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
                s.painter.paint(&s.gpu, &self.fonts, &c, &view, clear);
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
                let (sum, most) = (self.took.iter().sum::<f32>(), self.took.iter().copied().fold(0.0, f32::max));
                let each = sum / self.took.len().max(1) as f32;
                println!("a page took {:.2} ms to lay out, {:.2} ms at most", each * 1000.0, most * 1000.0);
                println!("it ended at {}", self.game.place());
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
    fn new_events(&mut self, _: &ActiveEventLoop, why: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(s)) = (why, &self.screen) {
            s.window.request_redraw();
        }
    }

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
        // On request there are only words, for machines that have trouble with the picture.
        let backdrop = (!std::env::args().any(|a| a == "--words"))
            .then(|| Backdrop::new(&gpu, surface.view_format, (size.width, size.height), Detail::Auto));
        self.screen = Some(Screenful { window, gpu, surface, painter, backdrop });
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
    let ears = (!std::env::args().any(|a| a == "--quiet")).then(|| Ears::open(settings.volume as f32 / 100.0));
    let mut game = Game::new(settings);
    game.aloud = ears.is_some();
    // A trial presses Enter all the way through a night, and leaves the player's own alone.
    game.keep = trial.is_none();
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
        pressed: Instant::now(),
        took: vec![],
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

/// Draw every screen to files, for looking at: both looks, at a common size, in between, and in the
/// smallest window with the largest text. More arguments are names, or parts of names, to draw only some.
pub fn pictures(dir: &str) {
    let dir = Path::new(dir);
    std::fs::create_dir_all(dir).expect("could not make the folder for pictures");
    let (gpu, _) = Gpu::new(|_| None, false).unwrap_or_else(|e| panic!("{e}"));
    println!("drawing with {}", gpu.name());
    let fonts = fonts();
    let mut painter = Painter::new(&gpu, FORMAT);
    let mut backdrop = Some(Backdrop::new(&gpu, FORMAT, (1920, 1080), Detail::Fixed(Quality::Medium)));
    backdrop.as_mut().unwrap().wait();
    // Only some of them, when their names are given.
    let only: Vec<String> = std::env::args().skip(3).collect();
    let mut shoot = |name: &str, game: &mut Game, w: u32, h: u32, text: i32| {
        if !only.is_empty() && !only.iter().any(|o| name.contains(o.as_str())) {
            return;
        }
        game.settings.text = text;
        let (wf, hf) = (w as f32, h as f32);
        let mut c = None;
        // Let whatever eases into place get there, without the night going on.
        let away = Input { mouse: (-9.0, -9.0), ..Default::default() };
        for dt in [0.3, 0.3, 0.3, 0.0] {
            let into = if let Screen::Play(p) = &game.screen { Some(p.into) } else { None };
            c = Some(game.frame(&fonts, wf, hf, dt, away.clone()).0);
            if let (Screen::Play(p), Some(into)) = (&mut game.screen, into) {
                p.into = into;
            }
        }
        let c = c.unwrap();
        // While it comes up, the lowest lines are still below the window.
        for f in crate::trial::faults(&c).iter().filter(|_| !name.starts_with("rise-")) {
            println!("{name}: {f}");
        }
        let t = gpu.target(w, h);
        let view = t.create_view(&Default::default());
        let clear = match (game.scene(wf, hf), &mut backdrop) {
            (Some(scene), Some(b)) => {
                b.print(&gpu, &view, (wf, hf), &scene, true);
                None
            }
            _ => Some(ink::INK),
        };
        painter.paint(&gpu, &fonts, &c, &view, clear);
        let path = dir.join(format!("{name}.png"));
        write_png(&path, w, h, &gpu.read(&t)).expect("could not write a picture");
        println!("{}", path.display());
    };
    write_png(&dir.join("icon.png"), 256, 256, &crate::icon::draw(256)).expect("could not write a picture");
    let sizes = [("", 1920, 1080, 100), ("-middle", 1280, 720, 130), ("-small", 960, 600, 170)];
    // Windows of an unusual shape, only where the room is behind the page.
    let shapes = [("-wide", 2560, 1080, 100), ("-tall", 1080, 1400, 100)];
    let mut game = Game::new(Settings::default());
    game.keep = false;
    game.aloud = true;
    game.room = true;
    game.script = crate::trial::with_papers(&crate::trial::writing());
    let night = players::play(&game.script, Player::Honest, 0);
    for (size, w, h, text) in sizes {
        game.screen = Screen::Title;
        shoot(&format!("title{size}"), &mut game, w, h, text);
        game.options = true;
        shoot(&format!("settings{size}"), &mut game, w, h, text);
        game.options = false;
        let mut p = Play::new(night.clone());
        p.settle();
        for (n, page) in [("intro", 0), ("intro-last", 99), ("ending", 0), ("ending-last", 99)] {
            game.screen = if n.starts_with('i') { Screen::Intro } else { Screen::Ending(Box::new(p.again())) };
            game.page = page;
            shoot(&format!("{n}{size}"), &mut game, w, h, text);
        }
    }
    // Reckless nights, stopping at interesting places.
    let places = ["accused", "asked", "breath", "pieces", "later", "first"];
    let hard = crate::trial::stretched(&game.script);
    for (script, kind) in [(game.script.clone(), ""), (hard, "-hard")] {
        let mut done = [false; 6];
        'seeds: for seed in 0..200u64 {
            let mut d = players::Dice::new(seed);
            let mut n = Night::new(script.clone());
            while let Some(k) = n.current.clone() {
                let spot = if n.accusations.last().is_some_and(|a| a.moment == k.moment) {
                    0
                } else if !k.replies.is_empty() {
                    1
                } else if !k.quiet.is_empty() {
                    2
                } else if k.pieces.len() >= 3 && n.turn > 4 {
                    3
                } else if n.turn > 9 {
                    4
                } else {
                    5
                };
                if !done[spot] {
                    done[spot] = true;
                    let mut p = Play::new(n.clone());
                    p.settle();
                    if k.replies.is_empty() && spot != 5 {
                        let picks: Vec<Pick> = k.pieces.iter().map(|p| *p.picks().last().unwrap()).collect();
                        p.set_picks(&picks);
                        p.set_focus(k.pieces.len().min(2) - 1);
                    }
                    // How the page comes up, print by print.
                    game.settings.look = Look::Room;
                    for i in (0..8).filter(|_| kind.is_empty() && spot < 2) {
                        let mut q = p.again();
                        q.pause_rise((i as f32 + 0.5) / 8.0);
                        game.screen = Screen::Play(Box::new(q));
                        shoot(&format!("rise-{}-{i}", places[spot]), &mut game, 960, 540, 100);
                    }
                    for (look, name) in [(Look::Room, "room"), (Look::Text, "text")] {
                        let more = if look == Look::Room && kind.is_empty() { &shapes[..] } else { &[] };
                        for (size, w, h, text) in sizes.iter().chain(more).copied() {
                            game.settings.look = look;
                            game.screen = Screen::Play(Box::new(p.again()));
                            shoot(&format!("{name}-{}{kind}{size}", places[spot]), &mut game, w, h, text);
                        }
                    }
                }
                let who = if seed % 2 == 0 { Player::Reckless } else { Player::Occasional };
                let c = players::choose(who, &n, &mut d);
                n.choose(&c).unwrap();
            }
            if done.iter().all(|d| *d) {
                break 'seeds;
            }
        }
        // One night, moment by moment.
        let n = players::play(&script, Player::Reckless, 4);
        let find = |f: &dyn Fn(&Event) -> bool| n.moments.iter().skip(6).position(|m| f(&m.what)).map(|i| i + 6);
        let moments = [
            ("he-speaks", find(&|e| matches!(e, Event::Said { by: Who::Prisoner, pieces, .. } if pieces.len() > 1))),
            ("she-speaks", find(&|e| matches!(e, Event::Said { by: Who::Inspector, .. }))),
            ("you-speak", find(&|e| matches!(e, Event::Told { pieces, .. } if !pieces.is_empty()))),
            ("reaction", find(&|e| matches!(e, Event::Did { .. }))),
            ("recorder", find(&|e| matches!(e, Event::Tape(true)))),
        ];
        for (look, name) in [(Look::Room, "room"), (Look::Text, "text")] {
            let more = if look == Look::Room && kind.is_empty() { &shapes[..] } else { &[] };
            for (size, w, h, text) in sizes.iter().chain(more).copied() {
                game.settings.look = look;
                for (what, at) in &moments {
                    let Some(at) = at else { continue };
                    let mut p = Play::new(n.clone());
                    p.pause_at(*at, 1.0);
                    game.screen = Screen::Play(Box::new(p));
                    shoot(&format!("{name}-{what}{kind}{size}"), &mut game, w, h, text);
                }
            }
        }
        // A paper as it is put down, and what can be opened over the night.
        game.settings.look = Look::Room;
        for (size, w, h, text) in sizes {
            let mut night = n.clone();
            for (at, item) in crate::trial::show_all(&mut night).into_iter().enumerate() {
                let mut p = Play::new(night.clone());
                p.pause_at(at, 1.0);
                game.screen = Screen::Play(Box::new(p));
                shoot(&format!("paper-{item}{kind}{size}"), &mut game, w, h, text);
            }
            for (what, sheet) in [("notebook", Sheet::Notebook), ("papers", Sheet::Folder), ("menu", Sheet::Menu)] {
                let mut p = Play::new(if sheet == Sheet::Folder { night.clone() } else { n.clone() });
                p.settle();
                p.open(sheet);
                game.screen = Screen::Play(Box::new(p));
                shoot(&format!("{what}{kind}{size}"), &mut game, w, h, text);
            }
        }
    }
}

/// A night that plays by itself, for looking at and listening to without a window.
struct Film {
    game: Game,
    fonts: Vec<Font>,
    mixer: interp_sound::Mixer,
    who: Player,
    dice: players::Dice,
    /// How long the one who plays has been looking at the choices.
    thinking: f32,
    sound: Vec<f32>,
}

impl Film {
    /// The night of this seed as this player plays it, after so many of their lines.
    fn new(who: Player, seed: u64, after: usize) -> Film {
        let mut game = Game::new(Settings::default());
        (game.keep, game.aloud, game.room) = (false, true, true);
        let mut dice = players::Dice::new(seed);
        let mut night = Night::new(game.script.clone());
        for _ in 0..after {
            if night.current.is_none() {
                break;
            }
            let c = players::choose(who, &night, &mut dice);
            night.choose(&c).unwrap();
        }
        game.screen = Screen::Play(Box::new(Play::new(night)));
        let mixer = interp_sound::Mixer::new(1.0);
        Film { game, fonts: fonts(), mixer, who, dice, thinking: 0.0, sound: vec![] }
    }

    /// One sixtieth of a second.
    fn tick(&mut self, w: f32, h: f32) -> Canvas {
        use interp_sound::{RATE, noise};
        let mut input = Input { mouse: (-9.0, -9.0), ..Default::default() };
        if let Screen::Play(p) = &mut self.game.screen
            && p.choosing()
        {
            self.thinking += 1.0 / 60.0;
            if self.thinking > 2.5 {
                self.thinking = 0.0;
                let c = players::choose(self.who, &p.night, &mut self.dice);
                p.set_choice(&c);
                input.keys.push(Key::Enter);
            }
        }
        let c = self.game.frame(&self.fonts, w, h, 1.0 / 60.0, input).0;
        for c in self.game.cues.drain(..) {
            match c {
                Cue::Speak { samples, pan, loud } => self.mixer.speak(samples, pan, loud),
                Cue::Noise { which, take, pan } => self.mixer.play(noise(which, take), pan, 1.0),
                Cue::Tape(on) => self.mixer.air.tape = on,
                Cue::Hush => self.mixer.hush(),
            }
        }
        for _ in 0..RATE / 60 {
            let (l, r) = self.mixer.next();
            self.sound.extend([l, r]);
        }
        c
    }

    fn write(&self, path: &Path) {
        std::fs::write(path, interp_sound::wav(&self.sound, 2)).expect("could not write the sound");
    }
}

/// Write down what would be heard in a night, since the machine this was made on has no loudspeakers.
pub fn listen(path: &str, seconds: usize) {
    let mut f = Film::new(Player::Careful, 0, 0);
    for _ in 0..seconds * 60 {
        f.tick(1600.0, 900.0);
    }
    f.write(path.as_ref());
}

/// The same with the picture: twelve a second as numbered files, the sound beside them, and what was on.
/// `--film FOLDER SECONDS [PLAYER SEED AFTER WIDTH]`
pub fn film(args: &[String]) {
    let n = |i: usize, or: usize| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let dir = Path::new(args.first().map(String::as_str).unwrap_or("film"));
    let named = |p: &&Player| Some(format!("{p:?}").to_lowercase()) == args.get(2).map(|a| a.to_lowercase());
    let who = players::PLAYERS.iter().find(named).copied().unwrap_or(Player::Reckless);
    let mut f = Film::new(who, n(3, 0) as u64, n(4, 0));
    let w = n(5, 1280) as u32;
    let h = w * 9 / 16;
    std::fs::create_dir_all(dir).expect("could not make the folder");
    let (gpu, _) = Gpu::new(|_| None, false).unwrap_or_else(|e| panic!("{e}"));
    let mut painter = Painter::new(&gpu, FORMAT);
    let mut backdrop = Backdrop::new(&gpu, FORMAT, (w, h), Detail::Fixed(Quality::Medium));
    backdrop.wait();
    let mut log = String::new();
    let mut last = usize::MAX;
    for i in 0..n(1, 20) * 60 {
        let c = f.tick(w as f32, h as f32);
        if let Screen::Play(p) = &f.game.screen
            && p.seen != last
        {
            last = p.seen;
            let what = p.night.moments.get(p.seen).map(|m| format!("{:?}", m.what));
            log += &format!("{:04} {}\n", i / 5, what.unwrap_or("your turn".into()));
        }
        if i % 5 != 0 {
            continue;
        }
        let t = gpu.target(w, h);
        let view = t.create_view(&Default::default());
        let clear = match f.game.scene(w as f32, h as f32) {
            Some(scene) => {
                backdrop.print(&gpu, &view, (w as f32, h as f32), &scene, true);
                None
            }
            None => Some(ink::INK),
        };
        painter.paint(&gpu, &f.fonts, &c, &view, clear);
        write_png(&dir.join(format!("{:04}.png", i / 5)), w, h, &gpu.read(&t)).expect("could not write a picture");
    }
    f.write(&dir.join("sound.wav"));
    std::fs::write(dir.join("what.txt"), log).expect("could not write what was on");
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
        let windowed =
            std::env::args().len() == 1 && !crate::backdrop::SETTING_UP.load(std::sync::atomic::Ordering::Relaxed);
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
    use crate::room::View;

    /// The smallest window with the largest text, the shapes in between, a very wide one and a very tall one.
    const HARD: [(f32, f32, i32); 8] = [
        (960.0, 600.0, 170),
        (960.0, 600.0, 100),
        (1280.0, 720.0, 170),
        (1366.0, 768.0, 130),
        (1920.0, 1080.0, 70),
        (3840.0, 2160.0, 170),
        (3440.0, 1440.0, 170),
        (1080.0, 1400.0, 170),
    ];

    fn game(text: i32, look: Look, script: Option<Arc<Script>>) -> Game {
        let mut g = Game::new(Settings { text, look, ..Default::default() });
        g.keep = false;
        g.room = true;
        g.script = script.unwrap_or_else(crate::trial::writing);
        g
    }

    #[derive(Clone, Copy, PartialEq)]
    enum With {
        Mouse,
        Keys,
        Both,
    }

    /// Click or type about at random and see that every screen can be used and nothing falls over.
    /// Returns how many nights came to an end.
    fn wander(seed: u64, w: f32, h: f32, text: i32, look: Look, with: With) -> u32 {
        let fonts = fonts();
        let mut g = game(text, look, None);
        let mut d = players::Dice::new(seed);
        let mut ended = 0;
        // Long nights take many steps, and nobody has to wander through the same one twice.
        for step in 0..20000 {
            if ended > 0 && step > 5000 {
                break;
            }
            let mut input = Input { mouse: (-9.0, -9.0), ..Default::default() };
            if step % 2 == 1 && !g.spots.is_empty() {
                if with == With::Mouse || with == With::Both && d.below(2) == 0 {
                    // The things that move the night on come up more often.
                    let on: Vec<_> = g
                        .spots
                        .iter()
                        .filter(|(i, _)| {
                            [8, 9, 40, 41, 60, 63, 101, 103, 105, 110, 124].iter().any(|k| *i == id(&[*k]))
                        })
                        .collect();
                    let (_, r) =
                        if !on.is_empty() && d.below(3) > 0 { *on[0] } else { g.spots[d.below(g.spots.len())] };
                    input.mouse = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                    input.clicked = true;
                    input.wheel = d.below(5) as f32 - 2.0;
                } else {
                    let keys = [
                        Key::Enter,
                        Key::Enter,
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
                        Key::Char('1'),
                        Key::Char('2'),
                        Key::Char('4'),
                    ];
                    input.keys.push(keys[d.below(keys.len())]);
                }
            }
            let was_ending = matches!(g.screen, Screen::Ending(_));
            let night = if let Screen::Play(p) = &g.screen { Some(p.night.clone()) } else { None };
            g.frame(&fonts, w, h, 0.5, input);
            // The way it is shown must not wander off as well.
            (g.settings.look, g.settings.text) = (look, text);
            // A night that was left can be gone on with, as from the title page.
            if let (Some(n), Screen::Title) = (night, &g.screen) {
                g.screen = Screen::Play(Box::new(Play::new(n)));
            }
            if !was_ending && matches!(g.screen, Screen::Ending(_)) {
                ended += 1;
            }
            // Buttons are always on the screen.
            for (_, r) in &g.spots {
                assert!(
                    r.x >= -1.0 && r.right() <= w + 1.0 && r.y >= -1.0 && r.bottom() <= h + 1.0,
                    "{r:?} is outside {w} by {h}, text {text}, {look:?}"
                );
            }
        }
        if ended == 0 {
            eprintln!("{w} by {h}: {}, spots {:?}", g.place(), g.spots);
        }
        ended
    }

    #[test]
    fn nights_can_be_played_with_the_mouse_alone() {
        for look in [Look::Room, Look::Text] {
            assert!(wander(1, 1600.0, 900.0, 100, look, With::Mouse) > 0, "{look:?}");
        }
    }

    #[test]
    fn nights_can_be_played_with_the_keys_alone() {
        for look in [Look::Room, Look::Text] {
            assert!(wander(1, 1600.0, 900.0, 100, look, With::Keys) > 0, "{look:?}");
        }
    }

    #[test]
    fn every_size_of_window_and_text_works() {
        for look in [Look::Room, Look::Text] {
            std::thread::scope(|s| {
                for (i, (w, h, t)) in HARD.into_iter().enumerate() {
                    s.spawn(move || {
                        assert!(
                            wander(i as u64 + 2, w, h, t, look, With::Both) > 0,
                            "no night ended at {w} by {h}, text {t}, {look:?}"
                        )
                    });
                }
            });
        }
    }

    /// Draw one page with everything in its place, and look for text that is cut off, covered or on
    /// top of other text.
    fn inspect(g: &mut Game, fonts: &[Font], (w, h, text): (f32, f32, i32), what: &str) -> Canvas {
        let into = if let Screen::Play(p) = &g.screen { p.into } else { 0.0 };
        let mut c = None;
        for dt in [1.0, 0.0] {
            c = Some(g.frame(fonts, w, h, dt, Input { mouse: (-9.0, -9.0), ..Default::default() }).0);
            if let Screen::Play(p) = &mut g.screen {
                p.into = into;
            }
        }
        let c = c.unwrap();
        let faults = crate::trial::faults(&c);
        let look = g.settings.look;
        assert!(faults.is_empty(), "{what}, {w} by {h}, text {text}, {look:?}: {faults:#?}");
        for t in &c.written {
            assert!(!t.words.contains(['\'', '"']), "{what}: a mark of a keyboard in {:?}", t.words);
        }
        c
    }

    /// The whole of a night, every line and every moment of it, at one size. Returns the size of the
    /// smallest letters in it, in pixels.
    fn read_a_night(script: Arc<Script>, size: (f32, f32, i32), look: Look, seed: u64) -> f32 {
        let fonts = fonts();
        let mut smallest = f32::MAX;
        let (w, h, text) = size;
        let mut g = game(text, look, Some(script.clone()));
        let mut d = players::Dice::new(seed);
        let (fit, u) = units(w, h, text);
        let v = View::of(w, h, u / fit);
        let mut n = Night::new(script);
        let mut seen = 0;
        while !n.over() {
            // Everything that happens, at its beginning and at its end.
            for at in seen..n.moments.len() - 1 {
                for into in [0.3, 99.0] {
                    let mut p = Play::new(n.clone());
                    p.pause_at(at, into);
                    g.screen = Screen::Play(Box::new(p));
                    let c = inspect(&mut g, &fonts, size, "listening");
                    smallest = c.written.iter().map(|t| t.size).fold(smallest, f32::min);
                    let paper = matches!(n.moments[at].what, Event::Shown { .. });
                    for t in c.written.iter().filter(|_| look == Look::Room && !paper) {
                        assert!(t.rect.y >= v.hands - 1.0, "a caption lies over the hands: {:?}, {size:?}", t.rect);
                    }
                }
            }
            seen = n.moments.len();
            // Every piece of the line on the table, with the longest and the shortest thing chosen.
            let cur = n.current.clone().unwrap();
            let mut p = Play::new(n.clone());
            p.settle();
            for stop in 0..p.stops(&cur) {
                for longest in [true, false] {
                    p.set_focus(stop);
                    let options = p.options(&cur, stop);
                    let by_length = |o: &&Opt| if longest { o.words.len() } else { usize::MAX - o.words.len() };
                    if let Some(o) = options.iter().max_by_key(by_length) {
                        p.take(stop, o.does);
                    }
                    let mut p = p.again();
                    p.set_focus(stop);
                    g.screen = Screen::Play(Box::new(p));
                    let c = inspect(&mut g, &fonts, size, "choosing");
                    smallest = c.written.iter().map(|t| t.size).fold(smallest, f32::min);
                    if look == Look::Room {
                        for t in &c.written {
                            assert!(t.rect.y >= v.faces - 1.0, "text lies over the faces: {:?}, {size:?}", t.rect);
                        }
                        for (_, r) in &c.fields {
                            assert!(r.y >= v.faces - 1.0, "ink lies over the faces: {r:?}, {size:?}");
                        }
                    }
                }
            }
            let c = players::choose(Player::Reckless, &n, &mut d);
            n.choose(&c).unwrap();
        }
        // Every kind of paper, held up and in the folder.
        let papers = crate::trial::show_all(&mut n);
        for at in 0..papers.len() {
            let mut p = Play::new(n.clone());
            p.pause_at(at, 1.0);
            g.screen = Screen::Play(Box::new(p));
            inspect(&mut g, &fonts, size, "a paper");
        }
        // What can be opened over it.
        for sheet in [Sheet::Menu, Sheet::Notebook, Sheet::Folder] {
            let mut p = Play::new(n.clone());
            p.settle();
            p.open(sheet);
            for page in 0..6 {
                p.page = page;
                let mut q = p.again();
                q.open(sheet);
                q.page = page;
                g.screen = Screen::Play(Box::new(q));
                inspect(&mut g, &fonts, size, &format!("{sheet:?}"));
            }
        }
        g.screen = Screen::Ending(Box::new(Play::new(n).again()));
        for page in 0..4 {
            g.page = page;
            inspect(&mut g, &fonts, size, "the ending");
        }
        smallest
    }

    fn read_nights(script: Arc<Script>, least: f32) {
        for look in [Look::Room, Look::Text] {
            std::thread::scope(|s| {
                for (i, size) in HARD.into_iter().enumerate() {
                    let script = script.clone();
                    s.spawn(move || {
                        let smallest = read_a_night(script, size, look, i as u64);
                        println!("{look:?}, {size:?}: the smallest letters are {smallest:.1} pixels");
                        assert!(smallest >= least, "{look:?}, {size:?}: letters of {smallest:.1} pixels");
                    });
                }
            });
        }
    }

    #[test]
    fn no_text_is_cut_off_or_overlaps_at_the_hardest_sizes() {
        // Hints and numbers are the smallest; the choices are a third larger.
        read_nights(crate::trial::stretched(&crate::trial::with_papers(&crate::trial::writing())), 8.5);
    }

    #[test]
    fn no_text_of_the_real_writing_is_cut_off_or_overlaps() {
        read_nights(crate::trial::with_papers(&crate::trial::writing()), 10.0);
    }

    /// Whatever you choose, the line you are choosing for and the button stay where they are.
    #[test]
    fn nothing_moves_while_you_choose() {
        let fonts = fonts();
        let real = crate::trial::with_papers(&crate::trial::writing());
        for (script, size) in
            [(crate::trial::stretched(&real), HARD[0]), (real.clone(), HARD[0]), (real, (1920.0, 1080.0, 100))]
        {
            let (w, h, text) = size;
            let mut g = game(text, Look::Room, Some(script.clone()));
            let mut d = players::Dice::new(3);
            let mut n = Night::new(script);
            while let Some(cur) = n.current.clone() {
                let mut p = Play::new(n.clone());
                p.settle();
                g.screen = Screen::Play(Box::new(p));
                let mut first = None;
                for _ in 0..24 {
                    let keys = vec![[Key::Down, Key::Down, Key::Right][d.below(3)]];
                    let input = Input { mouse: (-9.0, -9.0), keys, ..Default::default() };
                    g.frame(&fonts, w, h, 0.0, input);
                    let c = g.frame(&fonts, w, h, 0.0, Input { mouse: (-9.0, -9.0), ..Default::default() }).0;
                    let line = c.written.iter().find(|t| t.rect.y > 0.0).map(|t| (t.rect, t.size)).unwrap();
                    let button = g.spots.iter().find(|s| s.0 == id(&[40]) || s.0 == id(&[41])).unwrap().1;
                    let now = (line, button);
                    let first = *first.get_or_insert(now);
                    // Another part of a long line may be shown, but in the same place and size.
                    let near = |a: Rect, b: Rect| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.h - b.h).abs() < 0.01;
                    let still = near(first.0.0, line.0) && first.0.1 == line.1 && first.1 == button;
                    assert!(still, "{first:?} became {now:?}, {size:?}, {} pieces", cur.pieces.len());
                }
                let c = players::choose(Player::Occasional, &n, &mut d);
                n.choose(&c).unwrap();
            }
        }
    }

    /// Whoever hammers on Enter or the mouse sees every reaction all the same, and never says a line that
    /// was not read.
    #[test]
    fn nobody_can_hurry_past_a_reaction_or_into_a_line() {
        let fonts = fonts();
        let dt = 1.0 / 60.0;
        for (look, seed, mouse) in
            [(Look::Room, 4, true), (Look::Room, 1, false), (Look::Text, 4, false), (Look::Text, 1, true)]
        {
            let mut g = game(100, look, Some(crate::trial::practice()));
            let night = players::play(&g.script, Player::Reckless, seed);
            g.screen = Screen::Play(Box::new(Play::new(Night::new(g.script.clone()))));
            let mut reactions = 0;
            for c in &night.choices {
                // Ten presses a second, wherever the button is or will be.
                let (mut last, mut shown, mut waited) = (usize::MAX, 0.0, 0.0);
                for step in 0..6000 {
                    let Screen::Play(p) = &g.screen else { panic!("the night was left") };
                    let (seen, len, said) = (p.seen, p.night.moments.len(), p.night.choices.len());
                    if seen != last {
                        if last < len {
                            assert!(seen == last + 1, "{} moments at once", seen - last);
                            if matches!(
                                p.night.moments[last].what,
                                Event::Did { .. } | Event::Tape(_) | Event::Silence { .. }
                            ) {
                                reactions += 1;
                                assert!(shown >= 0.35, "a reaction was there for {shown} seconds");
                            }
                        }
                        (last, shown) = (seen, 0.0);
                    }
                    let mut input = Input { mouse: (-9.0, -9.0), ..Default::default() };
                    if step % 6 == 0 && mouse {
                        let at = g.spots.iter().find(|s| [8, 40, 41].iter().any(|k| s.0 == id(&[*k])));
                        input.mouse = at.map_or((800.0, 872.0), |(_, r)| (r.x + r.w * 0.5, r.y + r.h * 0.5));
                        input.clicked = true;
                    } else if step % 6 == 0 {
                        input.keys.push(Key::Enter);
                    }
                    let c = g.frame(&fonts, 1600.0, 900.0, dt, input).0;
                    shown += dt;
                    let Screen::Play(p) = &g.screen else { panic!("the night was left") };
                    assert_eq!(p.night.choices.len(), said, "a press that was meant for something else said a line");
                    if let Some(Event::Did { text, .. }) = p.night.moments.get(p.seen).map(|m| &m.what) {
                        let begins = text.split(' ').next().unwrap();
                        assert!(c.written.iter().any(|t| t.words.contains(begins)), "{text:?} is not on the page");
                    }
                    waited += if p.choosing() || p.night.over() { dt } else { 0.0 };
                    if waited > 2.0 {
                        break;
                    }
                }
                assert!(waited > 2.0, "it never became your turn");
                // Then somebody reads it, and says what was said in the night that this one follows.
                let away = Input { mouse: (-9.0, -9.0), ..Default::default() };
                for _ in 0..40 {
                    g.frame(&fonts, 1600.0, 900.0, dt, away.clone());
                }
                let Screen::Play(p) = &mut g.screen else { panic!("the night was left") };
                p.set_choice(c);
                let said = p.night.choices.len();
                g.frame(&fonts, 1600.0, 900.0, dt, Input { keys: vec![Key::Enter], ..away });
                let Screen::Play(p) = &g.screen else { panic!("the night was left") };
                assert_eq!(p.night.choices.len(), said + 1, "a press that was meant did not say it");
            }
            assert!(reactions > 3, "only {reactions} reactions in that night");
        }
    }

    /// A line has the colour of its language wherever it is written, and the red light goes on with the
    /// words that say so.
    /// The first turn of some night that has what you ask for.
    fn turn_with(f: impl Fn(&interp_sim::Current) -> bool) -> Night {
        let script = crate::trial::writing();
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
    fn the_buttons_work_while_they_talk() {
        let fonts = fonts();
        for look in [Look::Room, Look::Text] {
            for (button, sheet) in [(2, Sheet::Menu), (3, Sheet::Notebook)] {
                let mut g = game(100, look, None);
                g.screen = Screen::Play(Box::new(Play::new(Night::new(g.script.clone()))));
                g.frame(&fonts, 1600.0, 900.0, 0.1, Input { mouse: (-9.0, -9.0), ..Default::default() });
                let (_, r) = *g.spots.iter().find(|(k, _)| *k == id(&[button])).expect("no such button");
                let mouse = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                g.frame(&fonts, 1600.0, 900.0, 0.0, Input { mouse, clicked: true, ..Default::default() });
                let Screen::Play(p) = &g.screen else { panic!("not at the table") };
                assert_eq!(p.sheet, sheet);
                assert!(!p.choosing() && p.seen == 0, "the talk was skipped");
            }
        }
    }

    #[test]
    fn a_whisper_can_be_chosen_by_keys() {
        let fonts = fonts();
        let n = turn_with(|c| c.replies.is_empty() && !c.quiet.is_empty());
        let (turns, pieces) = (n.choices.len(), n.current.as_ref().unwrap().pieces.len());
        for look in [Look::Room, Look::Text] {
            let mut g = game(100, look, None);
            let mut p = Play::new(n.clone());
            p.settle();
            g.screen = Screen::Play(Box::new(p));
            let mut keys = vec![Key::Right; pieces];
            keys.extend([Key::Down, Key::Enter]);
            for k in keys {
                g.frame(
                    &fonts,
                    1600.0,
                    900.0,
                    0.02,
                    Input { mouse: (-9.0, -9.0), keys: vec![k], ..Default::default() },
                );
            }
            let Screen::Play(p) = &g.screen else { panic!("not at the table") };
            assert_eq!(p.night.choices.len(), turns + 1);
            assert!(matches!(p.night.choices.last(), Some(Choice::Render { quiet: Some(0), .. })), "{look:?}");
        }
    }

    #[test]
    fn both_looks_print_the_same_colours() {
        let fonts = fonts();
        let script = crate::trial::practice();
        let night = players::play(&script, Player::Reckless, 4);
        let mut kinds = [0; 4];
        for look in [Look::Room, Look::Text] {
            let mut g = game(100, look, Some(script.clone()));
            for (i, m) in night.moments.iter().enumerate() {
                let mut p = Play::new(night.clone());
                p.pause_at(i, 99.0);
                g.screen = Screen::Play(Box::new(p));
                let c = inspect(&mut g, &fonts, (1600.0, 900.0, 100), "a line");
                let (words, who, kind) = match &m.what {
                    Event::Said { by, pieces, .. } => (&pieces[0].words, *by, 0),
                    Event::Told { to, pieces, .. } if !pieces.is_empty() => (&pieces[0].words, *to, 1),
                    Event::Voice { to, words, .. } => (&words.words, *to, 2),
                    Event::Tape(on) => {
                        kinds[3] += 1;
                        let has = |t: &str| c.written.iter().any(|w| w.words == t);
                        assert!(has(if *on { "Recording" } else { "Not recording" }) && has(click(*on)), "{look:?}");
                        continue;
                    }
                    _ => continue,
                };
                kinds[kind] += 1;
                let begins: Vec<&str> = words.split(' ').take(3).collect();
                let begins = begins.join(" ");
                // The lowest of them, if it was said before.
                let lines = c.written.iter().filter(|t| t.words.contains(&begins));
                let line = lines.max_by(|a, b| a.rect.y.total_cmp(&b.rect.y));
                let line = line.unwrap_or_else(|| panic!("{words:?} is not on the page, {look:?}"));
                assert_eq!(line.color, language(who), "{words:?}, {look:?}");
            }
        }
        assert!(kinds.iter().all(|n| *n > 0), "{kinds:?}");
    }

    /// Whoever asks for large letters gets large letters, also when the line is long.
    #[test]
    fn large_text_is_large() {
        let fonts = fonts();
        let real = crate::trial::writing();
        // Only a page with two papers and a long question on it grows less than by half.
        for (script, least, name) in [(crate::trial::stretched(&real), 1.0, "stretched"), (real, 1.25, "written")] {
            for look in [Look::Room, Look::Text] {
                for (w, h) in [(960.0, 600.0), (1280.0, 720.0), (1920.0, 1080.0)] {
                    let mut d = players::Dice::new(3);
                    let mut n = Night::new(script.clone());
                    let mut worst = (f32::MAX, 0.0, 0.0);
                    while n.current.is_some() {
                        let choices = |text: i32| {
                            let mut g = game(text, look, Some(script.clone()));
                            let mut p = Play::new(n.clone());
                            p.settle();
                            let first = p.options(n.current.as_ref().unwrap(), 0)[0].words.clone();
                            g.screen = Screen::Play(Box::new(p));
                            let c = g.frame(&fonts, w, h, 0.0, Input { mouse: (-9.0, -9.0), ..Default::default() }).0;
                            let first = first.split(' ').next().unwrap();
                            c.written
                                .iter()
                                .filter(|t| t.words.contains(first))
                                .map(|t| t.size)
                                .fold(f32::MAX, f32::min)
                        };
                        let (usual, large) = (choices(100), choices(170));
                        if large / usual < worst.0 {
                            worst = (large / usual, usual, large);
                        }
                        let c = players::choose(Player::Reckless, &n, &mut d);
                        n.choose(&c).unwrap();
                    }
                    let (k, usual, large) = worst;
                    println!(
                        "{name}, {look:?}, {w} by {h}: choices of {usual:.1} pixels become {large:.1}, {k:.2} times"
                    );
                    assert!(k >= least, "{name}, {look:?}, {w} by {h}: {usual} pixels only become {large}");
                }
            }
        }
    }

    #[test]
    fn settings_can_be_changed_with_the_keys_alone() {
        let fonts = fonts();
        let mut g = game(100, Look::Room, None);
        g.options = true;
        g.aloud = true;
        let press = |g: &mut Game, k: Key| {
            let input = Input { mouse: (-9.0, -9.0), keys: vec![k], ..Default::default() };
            g.frame(&fonts, 1600.0, 900.0, 0.02, input);
        };
        let before = (g.settings.text, g.settings.full, g.settings.volume);
        // Nothing happens by accident on the way in.
        press(&mut g, Key::Enter);
        assert_eq!((g.settings.text, g.settings.full, g.settings.volume), before);
        press(&mut g, Key::Right);
        press(&mut g, Key::Right);
        press(&mut g, Key::Left);
        assert_eq!(g.settings.text, 110);
        press(&mut g, Key::Down);
        press(&mut g, Key::Right);
        assert_eq!(g.settings.look, Look::Text);
        press(&mut g, Key::Right);
        assert_eq!(g.settings.look, Look::Text, "the end of a row is its end");
        press(&mut g, Key::Down);
        press(&mut g, Key::Right);
        assert!(g.settings.full);
        press(&mut g, Key::Down);
        press(&mut g, Key::Left);
        assert_eq!(g.settings.volume, before.2 - 10);
        press(&mut g, Key::Down);
        assert!(g.options);
        press(&mut g, Key::Enter);
        assert!(!g.options, "Enter on the last row leaves");
        g.options = true;
        press(&mut g, Key::Escape);
        assert!(!g.options, "and Escape leaves from anywhere");
    }

    /// A page that is slow to lay out makes the picture behind it stumble.
    #[test]
    fn the_heaviest_pages_are_quick_to_lay_out() {
        let fonts = fonts();
        let script = crate::trial::stretched(&crate::trial::with_papers(&crate::trial::writing()));
        let night = players::play(&script, Player::Reckless, 1);
        let first = Night::new(script.clone());
        let last = Night::replay(script.clone(), &night.choices[..night.choices.len() - 1]).unwrap();
        for (what, n, sheet) in [
            ("the notebook of a whole night", &night, Sheet::Notebook),
            ("the longest line to choose for", &first, Sheet::None),
            ("the last line of a night", &last, Sheet::None),
        ] {
            for look in [Look::Room, Look::Text] {
                let mut g = game(170, look, Some(script.clone()));
                let mut p = Play::new(n.clone());
                p.settle();
                p.open(sheet);
                g.screen = Screen::Play(Box::new(p));
                // The quickest of them: other tests run beside this one, and what they take says nothing.
                let mut each = f32::MAX;
                for _ in 0..20 {
                    let begun = Instant::now();
                    g.frame(&fonts, 960.0, 600.0, 0.0, Input { mouse: (-9.0, -9.0), ..Default::default() });
                    each = each.min(begun.elapsed().as_secs_f32() * 1000.0);
                }
                println!("{what}, {look:?}: {each:.2} ms, {} exchanges", n.choices.len());
                // Generous: build machines are busy, and this one is not built for speed.
                assert!(each < 30.0, "{what} takes {each} ms");
            }
        }
    }

    #[test]
    fn the_pages_of_the_book_are_whole() {
        let fonts = fonts();
        for size in HARD {
            let mut g = game(size.2, Look::Room, None);
            g.aloud = true;
            inspect(&mut g, &fonts, size, "the title");
            g.options = true;
            inspect(&mut g, &fonts, size, "the settings");
            g.options = false;
            // An introduction as long as one can get.
            let mut s = (*g.script).clone();
            s.intro = vec!["It was late, and nobody in the building was asleep. ".repeat(9).trim().to_string(); 5];
            g.script = Arc::new(s);
            g.screen = Screen::Intro;
            for page in 0..9 {
                g.page = page;
                inspect(&mut g, &fonts, size, "the introduction");
            }
        }
    }
}
