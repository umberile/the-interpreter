//! The game from page to page: the title, a night, its end, and what is kept of it. `window.rs` shows it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use interp_gfx::*;
use interp_sim::players::{Player, play_many};
use interp_sim::*;
use interp_stage::{Detail, Quality};

use crate::backdrop::Backdrop;
use crate::book::{self, After, Turned};
use crate::content;
use crate::play::*;
use crate::room::Scene;
use crate::save::{self, Found, Look, Settings};
use crate::ui::*;
use crate::voices::{self, Cue};

enum Screen {
    Title,
    /// With the time on the clock of the night that is lost by beginning another.
    Intro(Option<i32>),
    Play(Box<Play>),
    Ending(Box<Play>, Box<book::Account>),
}

impl Screen {
    fn ending(mut p: Play) -> Screen {
        p.settle();
        let account = book::Account::of(&p.night);
        Screen::Ending(Box::new(p), Box::new(account))
    }
}

/// After a new page or an open sheet, buttons wait this long, so that the second half
/// of a double click does not press what has just appeared under it.
const HOLD: f32 = 0.35;
/// Settings are stored when nobody has changed them for this long.
const SETTLED: Duration = Duration::from_millis(400);

/// The night there is to go back to.
enum Saved {
    Nothing,
    Night {
        night: Box<Night>,
        /// Its end could not be read.
        torn: bool,
    },
    /// There was one, but it cannot be played. Says why.
    Lost(&'static str),
}

/// A night that could not be stored, and why.
struct Unsaved {
    choices: Vec<Choice>,
    why: String,
}

/// What somebody does who wants to quit with a night that is on no disk.
enum Unkept {
    GoOn,
    TryAgain,
    Quit,
}

pub struct Game {
    script: Arc<Script>,
    content: u64,
    screen: Screen,
    pub settings: Settings,
    /// The settings on the disk, those of the last frame and since when they are the same, and why they could
    /// not be stored.
    stored: Settings,
    steady: (Settings, Instant),
    not_stored: Option<String>,
    warm: HashMap<u64, f32>,
    /// Which page of the introduction or the ending is open.
    page: usize,
    cursor: Cursor,
    pub quit: bool,
    /// The settings are open on top of whatever is there.
    options: bool,
    /// Whether to quit without having saved the night.
    asking: bool,
    /// Looked up when the title page appears, with how many endings have been seen.
    saved: Option<Saved>,
    endings: usize,
    unsaved: Option<Unsaved>,
    hold: f32,
    spots: Vec<(u64, Rect)>,
    /// Tests must not touch the player's own saves.
    pub keep: bool,
    /// Whether there is sound to show settings for.
    pub aloud: bool,
    /// Whether there is a picture of the room. Without one, a night is words alone.
    pub room: bool,
    /// How far it is with getting ready, 0 to 1.
    pub loading: f32,
    /// What the player should know about this computer.
    pub notice: Option<&'static str>,
    /// For the ears, since the last frame.
    pub cues: Vec<Cue>,
}

impl Game {
    pub fn new(settings: Settings) -> Game {
        Game {
            script: content::load(),
            content: content::fingerprint(),
            screen: Screen::Title,
            settings,
            stored: settings,
            steady: (settings, Instant::now()),
            not_stored: None,
            warm: HashMap::new(),
            page: 0,
            cursor: Cursor::default(),
            quit: false,
            options: false,
            asking: false,
            saved: None,
            endings: 0,
            unsaved: None,
            hold: 0.0,
            spots: vec![],
            keep: true,
            aloud: false,
            room: false,
            loading: 1.0,
            notice: None,
            cues: vec![],
        }
    }

    // ---- what is kept ----------------------------------------------------------

    fn store(&mut self, choices: Vec<Choice>) {
        if self.keep {
            let kept = save::store_night(self.content, &choices);
            self.unsaved = kept.err().map(|e| Unsaved { choices, why: e.to_string() });
            save::AT_RISK.store(self.unsaved.is_some(), Ordering::Relaxed);
        }
    }

    /// Try once more with a night that could not be stored.
    fn store_again(&mut self) {
        if let Some(u) = self.unsaved.take() {
            self.store(u.choices);
        }
    }

    /// Store the settings when they have been the same for a moment, or `now`. True if that is still to come.
    pub fn store_settings(&mut self, now: bool) -> bool {
        if self.settings != self.steady.0 {
            self.steady = (self.settings, Instant::now());
        }
        if !self.keep || self.settings == self.stored && !(now && self.not_stored.is_some()) {
            return false;
        }
        if !now && self.steady.1.elapsed() < SETTLED {
            return true;
        }
        self.not_stored = self.settings.store().err().map(|e| e.to_string());
        self.stored = self.settings;
        false
    }

    /// Somebody wants to close the game. False if there is something they have to know first. Whoever asks a
    /// second time knows it.
    pub fn close(&mut self) -> bool {
        self.store_settings(true);
        self.store_again();
        let told = std::mem::replace(&mut self.asking, self.unsaved.is_some());
        if self.asking && !told {
            (self.cursor, self.hold) = (Cursor::default(), HOLD);
            return false;
        }
        true
    }

    /// See what there is to go on with.
    fn find_saved(&mut self) -> Saved {
        if !self.keep {
            return Saved::Nothing;
        }
        self.store_again();
        let seen = save::endings();
        self.endings = self.script.endings.iter().filter(|e| seen.contains(&e.id)).count();
        let damaged = Saved::Lost("The saved night is damaged and cannot be continued.");
        let found = match &self.unsaved {
            Some(u) => Found::Night { choices: u.choices.clone(), lost: false },
            None => save::load_night(self.content),
        };
        let (choices, mut torn) = match found {
            Found::Night { choices, lost } => (choices, lost),
            Found::Nothing => return Saved::Nothing,
            Found::Damaged => return damaged,
            Found::Older => {
                return Saved::Lost(
                    "The saved night belongs to an earlier version of the game and cannot be continued.",
                );
            }
            Found::Newer => {
                return Saved::Lost(
                    "The saved night belongs to a later version of the game. This one cannot go on with it.",
                );
            }
        };
        // As far as it can be played.
        let mut night = Night::new(self.script.clone());
        for (i, c) in choices.iter().enumerate() {
            if night.choose(c).is_err() {
                if i == 0 {
                    return damaged;
                }
                torn = true;
                break;
            }
        }
        Saved::Night { night: Box::new(night), torn }
    }

    /// The window is out of sight, or back: whoever is talking waits.
    pub fn rest(&mut self, out: bool) {
        if let Screen::Play(p) = &self.screen
            && let Some(s) = &p.saying
        {
            s.hold(out || p.sheet != Sheet::None);
        }
    }

    // ---- one frame -------------------------------------------------------------

    /// Run one frame. Returns the picture and whether another is wanted soon.
    pub fn frame(&mut self, fonts: &[Font], w: f32, h: f32, dt: f32, input: Input) -> (Canvas, bool) {
        if matches!(self.screen, Screen::Title) && self.saved.is_none() {
            self.saved = Some(self.find_saved());
        }
        let mut ui = Ui::new(w, h, fonts, input, self.settings.text, dt, &mut self.warm);
        if ui.key(Key::Bigger) || ui.key(Key::Smaller) {
            self.settings.text = (self.settings.text + if ui.key(Key::Bigger) { 10 } else { -10 }).clamp(70, 170);
        }
        if self.hold > 0.0 {
            self.hold -= dt;
            ui.moving = true;
            ui.input.clicked = false;
            ui.input.keys.retain(|k| !matches!(k, Key::Enter | Key::Space));
        }
        let mut next = None;
        // The night went on: this is what there is of it now.
        let mut said = None;
        let mut quit = false;
        let over = (self.options, self.asking);
        let look = if self.room { self.settings.look } else { Look::Text };
        match &mut self.screen {
            _ if self.asking => {
                let why = self.unsaved.as_ref().map_or("", |u| &u.why);
                match not_saved(&mut ui, why, &mut self.cursor) {
                    None => {}
                    Some(Unkept::GoOn) => self.asking = false,
                    Some(Unkept::TryAgain) => (self.asking, quit) = (false, true),
                    Some(Unkept::Quit) => quit = true,
                }
            }
            // A page of its own. The night waits underneath.
            screen if self.options => {
                if matches!(screen, Screen::Play(p) if p.look == Look::Room) {
                    crate::room::foot_of_ink(&mut ui);
                }
                self.options = !book::settings(&mut ui, &mut self.settings, &mut self.cursor, self.aloud, self.room);
                if let Some(why) = &self.not_stored {
                    book::settings_not_kept(&mut ui, why);
                }
            }
            Screen::Title => {
                // Few words here, so there is no need for them to grow off the page.
                ui.u = ui.small();
                let u = ui.u;
                let mut y = book::title(&mut ui);
                let (go, torn, lost) = match &self.saved {
                    Some(Saved::Night { night, torn }) if night.over() => (Some("How the night ended"), *torn, None),
                    Some(Saved::Night { torn, .. }) => (Some("Go on with the night"), *torn, None),
                    Some(Saved::Lost(why)) => (None, false, Some(*why)),
                    _ => (None, false, None),
                };
                let wrong = match &self.unsaved {
                    Some(n) => Some(format!("The night could not be saved. {}", in_words(&n.why))),
                    None if torn => Some("The last thing you said was lost.".to_string()),
                    None => lost.map(str::to_string),
                };
                // What went wrong is known before the page is. What is only worth knowing may come later, and
                // then the buttons must not move away from under the mouse: it stands beside them.
                let side = (w - 330.0 * u) * 0.5 - 96.0 * u;
                let beside = side >= 200.0 * u;
                let note = wrong.map(|t| (t, ink::RED));
                let above = note.or(self.notice.filter(|_| !beside).map(|t| (t.to_string(), ink::PLAIN)));
                if let Some((words, colour)) = above {
                    let s = ui.style(ITALIC, 19.0, colour);
                    let wide = (w - 80.0 * u).min(720.0 * u);
                    y += ui.text_center(&words, s, (w - wide) * 0.5, y - 14.0 * u, wide);
                }
                if let Some(t) = self.notice.filter(|_| beside) {
                    let s = ui.style(ITALIC, 18.0, ink::PLAIN);
                    let l = ui.lay(&[Span::new(t, s)], side.min(290.0 * u), 1.3);
                    ui.c.text(&l, 48.0 * u, y);
                }
                let n = if go.is_some() { 4.0 } else { 3.0 };
                let marks = if self.endings > 0 { 26.0 * u } else { 0.0 };
                let step = ((h - 24.0 * ui.fit - marks - y) / n).min(62.0 * u);
                ui.begin_menu(self.cursor);
                let mut b = |ui: &mut Ui, n: u64, label: &str| {
                    let r = Rect::new((w - 330.0 * u) * 0.5, y, 330.0 * u, step - 12.0 * u);
                    y += step;
                    ui.button(id(&[n]), r, label, "", false)
                };
                let waiting = match &self.saved {
                    Some(Saved::Night { night, .. }) if !night.over() => Some(night.clock),
                    _ => None,
                };
                if go.is_some_and(|name| b(&mut ui, 100, name))
                    && let Some(Saved::Night { night, .. }) = self.saved.take()
                {
                    let over = night.over();
                    let p = Play::new(*night);
                    next = Some(if over { Screen::ending(p) } else { Screen::Play(Box::new(p)) });
                }
                if b(&mut ui, 101, if go.is_some() { "Begin again" } else { "Begin" }) {
                    next = Some(Screen::Intro(waiting));
                }
                if b(&mut ui, 104, "Settings") {
                    self.options = true;
                }
                quit |= b(&mut ui, 102, "Quit");
                self.cursor = ui.end_menu();
                book::ways(&mut ui, self.endings, self.script.endings.len(), y + 10.0 * u);
            }
            Screen::Intro(waiting) => {
                let paras: Vec<&str> = self.script.intro.iter().map(String::as_str).collect();
                next = match book::introduction(&mut ui, &self.script.title, &paras, &mut self.page, *waiting) {
                    Turned::Stay => None,
                    Turned::Back => Some(Screen::Title),
                    // The night that was left stays where it is until something is said in this one.
                    Turned::On => Some(Screen::Play(Box::new(Play::new(Night::new(self.script.clone()))))),
                };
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
                p.trouble = self.unsaved.as_ref().map(|u| u.why.clone());
                let leave = p.frame(&mut ui);
                self.cues.append(&mut p.cues);
                match leave {
                    Leave::Stay => {}
                    Leave::Spoke => {
                        // Kept when it is over too, until another begins: the ending can be read again.
                        said = Some(p.night.choices.clone());
                        ui.moving = true;
                    }
                    Leave::Title => next = Some(Screen::Title),
                    Leave::Quit => quit = true,
                    Leave::Settings => self.options = true,
                    Leave::Ended => {
                        if self.keep
                            && let Some(e) = p.night.ending.and_then(|e| self.script.endings.get(e))
                        {
                            save::saw_ending(&e.id);
                        }
                        next = Some(Screen::ending(Play::new(p.night.clone())));
                    }
                }
            }
            Screen::Ending(p, _) if p.sheet != Sheet::None => {
                // The notebook can still be read when it is over.
                if p.frame(&mut ui) != Leave::Stay {
                    next = Some(Screen::Title);
                }
                if p.sheet == Sheet::None {
                    self.hold = HOLD;
                }
            }
            Screen::Ending(p, account) => {
                match book::ending(&mut ui, &p.night, account, &mut self.page, &mut self.cursor) {
                    After::Stay => {}
                    After::Again => next = Some(Screen::Intro(None)),
                    After::Moment(k) => {
                        // Everything up to there was played before, so it can be played again.
                        let night = Night::replay(self.script.clone(), &p.night.choices[..k]);
                        next = night.ok().map(|n| Screen::Play(Box::new(Play::new(n))));
                    }
                    After::Notebook => p.open(Sheet::Notebook),
                    After::Leave => next = Some(Screen::Title),
                }
            }
        }
        let turned = over != (self.options, self.asking);
        if turned {
            self.cursor = Cursor::default();
            self.hold = HOLD;
        }
        let mut moving = ui.moving || next.is_some() || turned;
        self.spots = std::mem::take(&mut ui.spots);
        let c = ui.c;
        if let Some(s) = next {
            // The room goes quiet when you leave it.
            voices::leave(&mut self.cues);
            self.screen = s;
            self.saved = None;
            self.hold = HOLD;
            self.page = 0;
            self.cursor = Cursor::default();
            self.warm.clear();
        }
        if let Some(choices) = said {
            self.store(choices);
        }
        if quit {
            self.quit = self.close();
            moving = true;
        }
        moving |= self.store_settings(false);
        (c, moving)
    }

    // ---- for the window, trials and tests --------------------------------------

    /// Where the game is, in words.
    pub fn place(&self) -> String {
        match &self.screen {
            Screen::Title => "the title".into(),
            Screen::Intro(_) => "the introduction".into(),
            Screen::Play(p) => format!("a night, {:?}, {:?} open", p.look, p.sheet),
            Screen::Ending(..) => "the ending".into(),
        }
    }

    /// How many lines have been said in the night that is open.
    pub fn said(&self) -> usize {
        match &self.screen {
            Screen::Play(p) | Screen::Ending(p, _) => p.night.choices.len(),
            _ => 0,
        }
    }

    /// What somebody presses who only wants to get on. Enter alone says nothing.
    pub fn press(&self) -> Key {
        match &self.screen {
            _ if self.options || self.asking => Key::Escape,
            Screen::Play(p) if p.sheet != Sheet::None => Key::Escape,
            Screen::Play(p) if p.choosing() && !p.touched => Key::Down,
            Screen::Ending(..) if self.cursor.at == NOWHERE && self.cursor.idle > 0.0 => Key::Right,
            _ => Key::Enter,
        }
    }

    /// The title page as full as it gets, for pictures and tests.
    fn worst_title(&mut self) {
        self.screen = Screen::Title;
        self.saved = Some(Saved::Night { night: Box::new(Night::new(self.script.clone())), torn: false });
        self.endings = 2;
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

/// Before the game is closed with a night that is on no disk.
fn not_saved(ui: &mut Ui, why: &str, cursor: &mut Cursor) -> Option<Unkept> {
    let (w, h) = (ui.c.w, ui.c.h);
    ui.u = ui.small();
    let u = ui.u;
    let margin = 48.0 * ui.fit;
    let words = format!("{} If you quit now, the last of what you said is lost.", in_words(why));
    let words = &[Span::new(&words, ui.style(FELL, 22.0, ink::TYPE))];
    let words = layout(ui.fonts, words, 520.0 * u - 2.0 * margin, 1.36, Align::Center);
    let tall = 280.0 * u + words.h + 2.0 * margin;
    let r = ui.page(Rect::new((w - 520.0 * u) * 0.5, (h - tall) * 0.5, 520.0 * u, tall), 307);
    let s = ui.style(FELL, 36.0, ink::TYPE);
    ui.text_center("The night is not saved", s, r.x, r.y - 4.0 * u, r.w);
    ui.flourish(w * 0.5, r.y + 60.0 * u, 17.0 * u, ink::AMBER);
    ui.c.text(&words, r.x, r.y + 92.0 * u);
    ui.begin_menu(*cursor);
    let b = |i: f32| Rect::new(r.x + 38.0 * u, r.bottom() - (168.0 - i * 60.0) * u, r.w - 76.0 * u, 48.0 * u);
    let mut done = None;
    if ui.button(id(&[65]), b(0.0), "Go on", "Esc", true) || ui.key(Key::Escape) {
        done = Some(Unkept::GoOn);
    }
    if ui.button(id(&[66]), b(1.0), "Try to save it again", "", false) {
        done = Some(Unkept::TryAgain);
    }
    if ui.button(id(&[67]), b(2.0), "Quit all the same", "", false) {
        done = Some(Unkept::Quit);
    }
    *cursor = ui.end_menu();
    done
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
    let mut backdrop = Some(Backdrop::new(&gpu, FORMAT, (1920, 1080), Detail::Fixed(Quality::Medium), None, None));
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
    // A small screen, and windows of an unusual shape, only where the room is behind the page.
    let shapes = [("-low", 1280, 720, 100), ("-wide", 2560, 1080, 100), ("-tall", 1080, 1400, 100)];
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
        game.worst_title();
        for (i, notice) in crate::window::NOTICES.into_iter().enumerate() {
            game.notice = Some(notice);
            shoot(&format!("title-notice-{i}{size}"), &mut game, w, h, text);
        }
        game.unsaved = Some(Unsaved { choices: vec![], why: "The disk is full. (os error 112)".into() });
        shoot(&format!("title-not-saved{size}"), &mut game, w, h, text);
        game.asking = true;
        shoot(&format!("quit-not-saved{size}"), &mut game, w, h, text);
        (game.asking, game.unsaved, game.notice, game.endings, game.saved) = (false, None, None, 0, None);
        let mut p = Play::new(night.clone());
        p.settle();
        for (n, page) in [("intro", 0), ("intro-last", 99), ("ending", 0), ("ending-last", 99)] {
            game.screen = if n.starts_with('i') { Screen::Intro(None) } else { Screen::ending(p.again()) };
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
        for (size, w, h, text) in sizes.into_iter().chain([("-low", 1366, 768, 100)]) {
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
    /// How long the one who plays has been looking at the choices, or at a paper.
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
            && (p.choosing() || p.paper_up().is_some())
        {
            self.thinking += 1.0 / 60.0;
            if self.thinking > 2.5 {
                self.thinking = 0.0;
                // A paper only has to be put down.
                if p.choosing() {
                    let c = players::choose(self.who, &p.night, &mut self.dice);
                    p.set_choice(&c);
                }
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
    let mut backdrop = Backdrop::new(&gpu, FORMAT, (w, h), Detail::Fixed(Quality::Medium), None, None);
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
            let was_ending = matches!(g.screen, Screen::Ending(..));
            let night = if let Screen::Play(p) = &g.screen { Some(p.night.clone()) } else { None };
            g.frame(&fonts, w, h, 0.5, input);
            // The way it is shown must not wander off as well.
            (g.settings.look, g.settings.text) = (look, text);
            // A night that was left can be gone on with, as from the title page.
            if let (Some(n), Screen::Title) = (night, &g.screen) {
                g.screen = Screen::Play(Box::new(Play::new(n)));
            }
            if !was_ending && matches!(g.screen, Screen::Ending(..)) {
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
        g.screen = Screen::ending(Play::new(n));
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
        // Only a page with two papers and a long question on it grows less than by half, and only in the smallest window.
        for (script, least, name) in [(crate::trial::stretched(&real), 1.0, "stretched"), (real, 1.2, "written")] {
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
            // With everything there can be to say.
            for notice in crate::window::NOTICES {
                g.notice = Some(notice);
                g.worst_title();
                inspect(&mut g, &fonts, size, "the title with a notice");
                g.unsaved = Some(Unsaved { choices: vec![], why: "Permission denied (os error 13)".into() });
                inspect(&mut g, &fonts, size, "the title with a night that is not saved");
                g.asking = true;
                inspect(&mut g, &fonts, size, "the question");
                (g.asking, g.unsaved) = (false, None);
            }
            // An introduction as long as one can get.
            let mut s = (*g.script).clone();
            s.intro = vec!["It was late, and nobody in the building was asleep. ".repeat(9).trim().to_string(); 5];
            g.script = Arc::new(s);
            g.screen = Screen::Intro(Some(1241));
            for page in 0..9 {
                g.page = page;
                inspect(&mut g, &fonts, size, "the introduction");
            }
        }
    }

    // ---- what is kept ----------------------------------------------------------

    /// A game that keeps what is done in it, with a night of its own.
    fn keeping() -> Game {
        let mut g = game(100, Look::Room, None);
        (g.keep, g.aloud) = (true, true);
        g
    }
    fn look(g: &mut Game, dt: f32, input: Input) -> Vec<String> {
        let c = g.frame(&fonts(), 1600.0, 900.0, dt, input).0;
        c.written.into_iter().map(|t| t.words).collect()
    }
    fn wait(g: &mut Game) -> Vec<String> {
        look(g, 0.5, Input { mouse: (-9.0, -9.0), ..Default::default() });
        look(g, 0.5, Input { mouse: (-9.0, -9.0), ..Default::default() })
    }
    /// Click on a button of the page that is open, by its number.
    fn press_button(g: &mut Game, n: u64) -> Vec<String> {
        wait(g);
        let (_, r) = *g.spots.iter().find(|s| s.0 == id(&[n])).unwrap_or_else(|| panic!("there is no button {n}"));
        let mouse = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        look(g, 0.1, Input { mouse, clicked: true, ..Default::default() });
        wait(g)
    }
    fn says(page: &[String], words: &str) -> bool {
        page.join(" ").contains(words)
    }
    /// Say the next line of the night that is open.
    fn say(g: &mut Game) {
        let Screen::Play(p) = &mut g.screen else { panic!("not at the table") };
        p.settle();
        let c = players::choose(Player::Honest, &p.night, &mut players::Dice::new(1));
        p.set_choice(&c);
        let said = p.night.choices.len();
        look(g, 0.5, Input { mouse: (-9.0, -9.0), keys: vec![Key::Enter], ..Default::default() });
        assert_eq!(g.said(), said + 1);
    }

    #[test]
    fn a_night_that_was_left_is_there_until_something_is_said_in_another() {
        save::tests::in_a_folder("again", |_| {
            let mut g = keeping();
            assert!(says(&wait(&mut g), "Begin") && g.saved.is_some());
            g.screen = Screen::Play(Box::new(Play::new(Night::new(g.script.clone()))));
            (0..3).for_each(|_| say(&mut g));
            let kept = |g: &Game| match save::load_night(g.content) {
                Found::Night { choices, lost: false } => choices.len(),
                other => panic!("{other:?}"),
            };
            // The game is closed, and somebody begins again without having meant it.
            let mut g = keeping();
            let mut told = says(&press_button(&mut g, 101), "You left a night");
            while matches!(g.screen, Screen::Intro(_)) {
                assert_eq!(kept(&g), 3);
                told |= says(&wait(&mut g), "You left a night");
                let turns = g.spots.iter().any(|s| s.0 == id(&[105]));
                press_button(&mut g, if turns { 105 } else { 103 });
            }
            assert!(told, "nobody was told");
            assert_eq!((g.said(), kept(&g)), (0, 3), "sitting down is not saying something");
            g.screen = Screen::Title;
            g.saved = None;
            press_button(&mut g, 100);
            assert_eq!(g.said(), 3, "it can still be gone on with");
            // Now they mean it.
            g.screen = Screen::Play(Box::new(Play::new(Night::new(g.script.clone()))));
            say(&mut g);
            assert_eq!(kept(&g), 1);
        });
    }

    #[test]
    fn a_night_that_cannot_be_saved_is_not_lost_without_asking() {
        save::tests::in_a_folder("full", |dir| {
            // There is a file where the folder should be.
            std::fs::write(dir, "in the way").unwrap();
            let mut g = keeping();
            g.screen = Screen::Play(Box::new(Play::new(Night::new(g.script.clone()))));
            say(&mut g);
            assert!(says(&wait(&mut g), "Not saved"));
            // It is still there on the title page, which says what is wrong.
            (g.screen, g.saved) = (Screen::Title, None);
            assert!(says(&wait(&mut g), "could not be saved"));
            // Quitting asks, and one can go back.
            assert!(says(&press_button(&mut g, 102), "The night is not saved") && !g.quit);
            assert!(!says(&press_button(&mut g, 65), "The night is not saved") && !g.quit);
            press_button(&mut g, 100);
            assert_eq!(g.said(), 1);
            // Closing the window does the same. Trying again helps only once there is room.
            assert!(!g.close());
            assert!(says(&press_button(&mut g, 66), "The night is not saved") && !g.quit);
            std::fs::remove_file(dir).unwrap();
            press_button(&mut g, 66);
            assert!(g.quit && matches!(save::load_night(g.content), Found::Night { .. }));
            // And whoever does not care can leave.
            std::fs::remove_dir_all(dir).unwrap();
            std::fs::write(dir, "in the way").unwrap();
            let mut g = keeping();
            g.screen = Screen::Play(Box::new(Play::new(Night::new(g.script.clone()))));
            say(&mut g);
            assert!(!g.close() && g.close());
            std::fs::remove_file(dir).unwrap();
            save::AT_RISK.store(false, Ordering::Relaxed);
        });
    }

    #[test]
    fn what_is_set_is_stored_at_once() {
        save::tests::in_a_folder("at-once", |dir| {
            let mut g = keeping();
            g.options = true;
            press_button(&mut g, 126);
            assert!(g.options && g.settings.volume == 90);
            std::thread::sleep(SETTLED);
            wait(&mut g);
            assert_eq!(Settings::load().volume, 90, "the page is still open");
            press_button(&mut g, 126);
            assert!(g.close());
            assert_eq!(Settings::load().volume, 100, "the window was closed at once");
            // Nobody has to find out the next day that nothing was stored.
            std::fs::remove_dir_all(dir).unwrap();
            std::fs::write(dir, "in the way").unwrap();
            press_button(&mut g, 125);
            std::thread::sleep(SETTLED);
            wait(&mut g);
            assert!(says(&wait(&mut g), "could not be saved"));
            std::fs::remove_file(dir).unwrap();
        });
    }

    #[test]
    fn a_night_that_is_over_can_be_gone_back_to() {
        save::tests::in_a_folder("over", |_| {
            let mut g = keeping();
            let night = players::play(&g.script, Player::Reckless, 1);
            save::store_night(g.content, &night.choices).unwrap();
            save::saw_ending(&g.script.endings[night.ending.unwrap()].id);
            assert!(says(&wait(&mut g), &format!("1 of {}", g.script.endings.len())));
            press_button(&mut g, 100);
            while g.spots.iter().any(|s| s.0 == id(&[105])) {
                press_button(&mut g, 105);
            }
            let Screen::Ending(_, account) = &g.screen else { panic!("not at the end") };
            let before = account.turned.as_ref().expect("this one turned somewhere").before;
            press_button(&mut g, 113);
            assert_eq!(g.said(), before);
            assert!(!says(&press_button(&mut g, 2), "Not saved"));
        });
    }
}
