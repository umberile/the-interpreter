//! The room as data, and the shapes that data stands for. Nothing in here moves by itself: the same `Room` is
//! always the same picture. `Room::tick` is the one place where time passes.
use crate::geo::*;
pub use crate::hold::Hold;
use crate::props::*;
use crate::sdf::*;
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// What can lie on the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Thing {
    /// The inspector's cardboard folder, closed, with its index card.
    Folder,
    /// Her pad. `Room::lines` is how much is written on it.
    Pad,
    /// A typed sheet.
    Typed,
    /// A letter written by hand, folded once.
    Letter,
    /// A small printed form filled in by hand, the top third folded under.
    Receipt,
    /// A round flat tin with a paper label.
    Tin,
    /// Half a loaf.
    Bread,
    /// A bowl of soup with its spoon.
    Soup,
    /// An enamel cup.
    Cup,
    /// The same with a bite out of the rim.
    ChippedCup,
    /// A pair of a small child's shoes with the tissue still in them.
    Shoes,
    /// A glass of water.
    Water,
    /// The corner of the player's own notebook, low on the right.
    Notebook,
    /// A loose paper, 14 by 10 and 7 lines long. The amount is how many of its two folds are made.
    Sheet,
    /// The pencil when no hand holds it: its tip at the origin, the shaft along +y.
    Pencil,
    /// The inspector's glasses when she does not wear them, in the space of her skull. While this is `None` they are
    /// on her nose.
    Glasses,
    /// The kettle. Its origin is the middle of its handle; the spout points along +x.
    Kettle,
}
impl Thing {
    pub const COUNT: usize = 17;
    pub const ALL: [Thing; Thing::COUNT] = [
        Thing::Folder,
        Thing::Pad,
        Thing::Typed,
        Thing::Letter,
        Thing::Receipt,
        Thing::Tin,
        Thing::Bread,
        Thing::Soup,
        Thing::Cup,
        Thing::ChippedCup,
        Thing::Shoes,
        Thing::Water,
        Thing::Notebook,
        Thing::Sheet,
        Thing::Pencil,
        Thing::Glasses,
        Thing::Kettle,
    ];
    /// Where it is when nobody says otherwise.
    pub fn place(self) -> Place {
        let p = Place::flat;
        match self {
            Thing::Folder => folder().into(),
            Thing::Pad => pad().into(),
            Thing::Typed => p(1.5, 9.5, -7.0),
            Thing::Letter => p(-2.0, 11.0, 9.0),
            Thing::Receipt => p(6.0, 13.0, -14.0),
            Thing::Tin => p(-4.0, 7.0, 0.0),
            Thing::Bread => p(-3.0, 6.0, 24.0),
            Thing::Soup => p(-3.0, 13.0, 0.0),
            Thing::Cup => p(-9.5, 17.0, -30.0),
            Thing::ChippedCup => p(13.0, -3.0, 35.0),
            Thing::Shoes => p(0.5, 11.0, 24.0),
            Thing::Water => p(-9.5, 17.0, 0.0),
            Thing::Notebook => p(44.0, 52.0, 17.0),
            Thing::Sheet => p(1.0, 9.0, -12.6),
            Thing::Pencil => pencil_down().into(),
            Thing::Glasses => Mat4::IDENTITY.into(),
            Thing::Kettle => (Mat4::from_translation(KETTLE) * Mat4::from_rotation_y(PI)).into(),
        }
    }
}
/// A place in the room: x to the right, y up from the table, z towards the player, centimetres.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub at: Mat4,
    /// What a hand has done to it. Folder: how far its cover is lifted, in radians. Pad: how far the top sheet is
    /// turned over, 0 to 1. Sheet: how many of its two folds are made.
    pub amount: f32,
}
impl Place {
    /// Lying or standing on the table, turned by some degrees.
    pub fn flat(x: f32, z: f32, turn: f32) -> Place {
        (Mat4::from_translation(v(x, 0.0, z)) * Mat4::from_rotation_y(turn.to_radians())).into()
    }
    pub fn amount(self, amount: f32) -> Place {
        Place { amount, ..self }
    }
}
impl From<Mat4> for Place {
    fn from(at: Mat4) -> Place {
        Place { at, amount: 0.0 }
    }
}

// Where things are that hands and eyes go to.
/// The window high in the wall, and the lamp on the water tower far behind it.
pub const WINDOW: Vec3 = Vec3::new(-72.0, 46.5, WZ + 1.0);
/// The kettle on the stove behind the inspector, by its handle.
pub const KETTLE: Vec3 = Vec3::new(72.0, 36.0, -44.0);
/// The folder under the pad, closed. It opens along its left edge.
pub fn folder() -> Mat4 {
    Mat4::from_translation(v(24.0, 0.3, 10.0)) * Mat4::from_rotation_y(0.30)
}
/// The page she writes on. Its own x runs down the page (towards her), its z from the end of a line to the beginning,
/// y out of the paper.
pub fn pad() -> Mat4 {
    Mat4::from_translation(v(24.0, 0.0, 10.0))
        * Mat4::from_rotation_y(0.30)
        * Mat4::from_translation(v(-10.5, 0.9, 0.0))
        * Mat4::from_rotation_z(COVER)
        * Mat4::from_translation(v(11.4, 0.2, -0.9))
        * Mat4::from_rotation_y(-0.10)
}
/// How the closed cover lies on the papers under it.
const COVER: f32 = 0.05;
/// The pencil when it is put down, on the pad.
pub fn pencil_down() -> Mat4 {
    let p = pad();
    let (a, b) = (p.transform_point3(v(-7.0, 0.6, -7.2)), p.transform_point3(v(8.0, 0.6, -6.4)));
    Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()), a)
}
/// Lines that fit on her page.
pub const LINES: usize = 8;

/// Everything in the room that can be otherwise.
#[derive(Clone, PartialEq, Debug)]
pub struct Room {
    /// Minutes since midnight, for the clock on the wall.
    pub minutes: f32,
    /// The recorder runs: its light is red and `tick` turns its reels.
    pub recording: bool,
    /// How far the reels have turned, in radians.
    pub reels: f32,
    /// How bright the lamp burns: 1 steady, less when it flickers, 0 out.
    pub lamp: f32,
    /// Ask the lamp to flicker for this many more seconds. `tick` counts it down.
    pub flicker: f32,
    /// The lamp on the water tower, seen through the window.
    pub tower: bool,
    /// How hot the kettle is, 0 to 1: the length of its line of steam.
    pub steam: f32,
    /// Where the line of steam is in its slow wandering.
    pub drift: f32,
    /// Ink on the inspector's chin.
    pub chin: bool,
    /// Lines written on her pad; 3.5 is three lines and a half. Eight fill the page.
    pub lines: f32,
    pub things: [Option<Place>; Thing::COUNT],
}
impl Default for Room {
    /// The room before anything has been put on the table.
    fn default() -> Room {
        let mut r = Room {
            minutes: 20.0 * 60.0 + 5.0,
            recording: false,
            reels: 0.4,
            lamp: 1.0,
            flicker: 0.0,
            tower: false,
            steam: 0.0,
            drift: 0.0,
            chin: false,
            lines: 0.0,
            things: [None; Thing::COUNT],
        };
        for t in [Thing::Folder, Thing::Pad, Thing::Water, Thing::Kettle] {
            r.put(t);
        }
        r
    }
}
impl Room {
    /// Put a thing in its usual place.
    pub fn put(&mut self, t: Thing) {
        self.things[t as usize] = Some(t.place());
    }
    pub fn put_at(&mut self, t: Thing, p: impl Into<Place>) {
        self.things[t as usize] = Some(p.into());
    }
    pub fn take(&mut self, t: Thing) {
        self.things[t as usize] = None;
    }
    pub fn has(&self, t: Thing) -> bool {
        self.things[t as usize].is_some()
    }
    /// Let `dt` seconds pass for the things that move by themselves: reels, steam and a flickering lamp.
    /// The clock is the game's own business. True if something changed that can be seen.
    pub fn tick(&mut self, dt: f32) -> bool {
        let was = self.clone();
        if self.recording {
            self.reels = (self.reels + 1.05 * dt) % (TAU * 4.0);
        }
        if self.steam > 0.0 {
            self.drift = (self.drift + dt * 0.55) % 64.0;
        }
        if self.flicker > 0.0 {
            self.flicker = (self.flicker - dt).max(0.0);
            // three or four bad moments a second, never the same length
            let h = hash((self.flicker * 9.0).floor() + 3.0);
            self.lamp = if self.flicker == 0.0 || h > 0.45 { 1.0 } else { 0.38 + 0.9 * h };
        }
        *self != was
    }
    /// Where the point of the pencil belongs for the word she is writing, in the room.
    pub fn pencil_at(&self) -> Vec3 {
        let l = self.lines.clamp(0.0, LINES as f32 - 0.01);
        self.page().transform_point3(v(line_x(l.floor()), 0.05, LINE_Z - LINE_LONG * l.fract()))
    }
    /// The pad where it is now: on the cover of the folder it goes up with the cover.
    fn page(&self) -> Mat4 {
        let p = self.things[Thing::Pad as usize].unwrap_or(Thing::Pad.place()).at;
        match self.things[Thing::Folder as usize] {
            Some(f) if f.amount > 0.0 && (f.at.w_axis - p.w_axis).truncate().length() < 6.0 => {
                let h = v(-10.5, 0.6, 0.0);
                f.at * Mat4::from_translation(h)
                    * Mat4::from_rotation_z(f.amount)
                    * Mat4::from_translation(-h)
                    * f.at.inverse()
                    * p
            }
            _ => p,
        }
    }
}
const LINE_Z: f32 = 4.6;
const LINE_LONG: f32 = 9.0;
fn line_x(l: f32) -> f32 {
    -6.2 + 1.5 * l
}

/// Shapes that are sculpted once, like the people.
pub struct Sculpts {
    pub(crate) bread: Geo,
    shoe: Geo,
}
impl Sculpts {
    pub fn new() -> Sculpts {
        Sculpts { bread: bread(), shoe: shoe() }
    }
}
impl Default for Sculpts {
    fn default() -> Self {
        Self::new()
    }
}

// part numbers; the ranges decide how ragged an edge is cut
const RECORDER: u32 = 44;
const PAPERS: u32 = 60;
const TABLE_ID: u32 = 80;
const WALLS: u32 = 83;
const CLOCK: u32 = 88;
const LAMP_ID: u32 = 93;
const LIGHT_ID: u32 = 97;
const POTS: u32 = 100;
const BOOK: u32 = 116;
const STOVE: u32 = 120;

/// How ragged the edges of a part are, and how much of a cut line it gets where dark stands against dark.
pub fn part_look(id: u32) -> (f32, f32) {
    match id {
        1 | 20 => (0.85, 0.6),                   // faces
        2 | 5 | 6 | 21 | 24 | 25 => (0.95, 1.0), // coats
        3 | 22 => (0.85, 0.5),                   // under them
        23 => (0.95, 0.7),                       // her hair
        7..=18 | 26..=37 => (0.7, 0.8),          // hands
        40 | 41 => (0.6, 0.5),
        RECORDER..PAPERS => (0.35, 0.0),
        PAPERS..TABLE_ID => (0.5, 0.0),
        TABLE_ID..WALLS => (1.5, 0.0),
        WALLS..CLOCK => (1.4, 0.0),
        CLOCK..POTS => (0.35, 0.0),
        POTS..BOOK => (0.45, 0.7),
        STOVE.. => (0.6, 0.8),
        _ => (0.85, 0.0),
    }
}

pub(crate) fn at(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(v(x, y, z))
}
fn recorder() -> Mat4 {
    at(13.0, 0.0, -21.0) * Mat4::from_rotation_y(-0.30) * Mat4::from_scale(Vec3::splat(0.78))
}
fn deck() -> Mat4 {
    // deck plane: x right, y away, z up out of it; sloped so that the player always sees the reels and the light
    recorder() * at(0., 7.2, 7.5) * Mat4::from_rotation_x(-PI / 2.0 + 0.62)
}
const REELS: [(f32, f32, f32); 2] = [(-7.6, 9.4, 4.6), (6.6, 9.4, 2.6)];
fn reel(k: usize, turn: f32) -> Mat4 {
    deck()
        * at(REELS[k].0, REELS[k].1, 0.3)
        * Mat4::from_rotation_x(PI / 2.0)
        * Mat4::from_rotation_y(-turn * [1.0, 1.35][k] + k as f32 * 0.7)
}
const WZ: f32 = -120.0;

/// The room without anything on the table: throws shadows, never changes.
fn furniture(g: &mut Geo) {
    let r = recorder();
    let id = RECORDER;
    let tilt = deck();
    g.boxm(&r, v(0., 3.6, 0.), v(16.5, 3.6, 7.4), DARK, id + 1);
    g.boxm(&tilt, v(0., 8.4, -2.0), v(16.5, 8.6, 2.0), DARK, id);
    g.boxm(&tilt, v(0., 8.4, 0.1), v(15.7, 7.9, 0.12), METAL, id + 2);
    for (k, (_, _, rad)) in REELS.iter().enumerate() {
        // wound tape: round, so it need not turn
        g.lathe(&reel(k, 0.0), &[(0.0, 0.5), (*rad, 0.5), (*rad, 1.3), (1.3, 1.3)], 48, DARK, id + 3 + k as u32 * 4);
    }
    let tp = |x: f32, y: f32| (v(x, y, 1.0), 0.1);
    g.pipe(&tilt, &[tp(-12.0, 7.6), tp(-6.4, 1.9), tp(-3.0, 1.5), tp(4.0, 1.5), tp(9.4, 8.0)], 6, DARK, id + 11);
    g.boxm(&tilt, v(0.8, 1.9, 0.9), v(4.2, 1.1, 0.9), LIGHT, id + 12);
    for k in 0..7 {
        g.boxm(&r, v(5.9 + 1.25 * k as f32, 3.7, 7.5), v(0.28, 2.2, 0.12), LIGHT, id + 13);
    } // grille
    for k in 0..3 {
        g.lathe(
            &(r * at(-6.6 + 3.6 * k as f32, 3.6, 7.4) * Mat4::from_rotation_x(PI / 2.0)),
            &[(0.0, 1.3), (1.05, 1.3), (1.25, 0.0)],
            24,
            LIGHT,
            id + 14 + (k as u32 & 1),
        );
    }
}
/// Table, door, window, clock, lamp, stove: lit or cut, but throwing no shadow that matters.
fn walls(g: &mut Geo, lamp: Vec3) {
    let id = Mat4::IDENTITY;
    // the board, with a place cut out for each of them, and its edge at the back
    for q in crate::table::TOP {
        g.quad(&id, q, q.map(|p| [p.z, p.x]), TABLE, TABLE_ID);
    }
    g.boxm(&id, v(2.0, -1.6, -34.2), v(27.0, 1.5, 0.3), DARK, TABLE_ID + 1);
    let mut bar = |c: Vec3, h: Vec3| g.boxm(&id, c + v(0., 0., WZ + 1.0), h, LINE, WALLS);
    // everything upright ends behind the table: a tall window sees under it
    // the door behind the prisoner: only its near post, its edge and its handle are cut out of the black
    bar(v(-101.0, 42.0, 0.), v(0.65, 84.0, 0.3));
    bar(v(-97.0, 40.5, 0.), v(0.32, 82.5, 0.3));
    // the water pipe
    bar(v(-23.0, 40.5, 0.), v(0.32, 82.5, 0.3));
    bar(v(-19.0, 42.0, 0.), v(0.65, 84.0, 0.3));
    let kn = at(-105.5, 12.5, WZ + 3.0) * Mat4::from_rotation_x(PI / 2.0);
    g.lathe(&kn, &[(0.0, 2.6), (1.5, 2.3), (2.0, 1.4), (2.1, 0.6)], 24, CUT, WALLS + 4);
    // and the keyhole under it
    g.lathe(&(kn * at(0.0, 0.0, 6.6)), &[(0.0, 0.5), (0.75, 0.4)], 12, CUT, WALLS + 4);
    g.boxm(&(kn * at(0.0, 0.0, 7.8)), Vec3::ZERO, v(0.32, 0.4, 1.3), CUT, WALLS + 4);
    window(g);
    // clock: black face, cut marks
    let c = clock();
    g.lathe(&c, &[(13.0, 3.4), (14.2, 3.2)], 64, CUT, CLOCK);
    g.lathe(&c, &[(0.0, 1.6), (12.6, 1.6)], 64, DARK, CLOCK + 1);
    for k in 0..12 {
        let m = c * Mat4::from_rotation_y(k as f32 / 12.0 * TAU);
        let big = k % 3 == 0;
        g.boxm(
            &m,
            v(0., 1.9, if big { 10.0 } else { 10.6 }),
            v(if big { 0.55 } else { 0.3 }, 0.2, if big { 1.5 } else { 0.9 }),
            CUT,
            CLOCK + 2,
        );
    }
    // lamp: stem over the top, shade
    let sh = shade(lamp);
    g.pipe(&id, &[(lamp + v(0.1, 8.0, 0.0), 0.34), (lamp + v(0.5, 60.0, 0.0), 0.32)], 10, LINE, LAMP_ID);
    g.lathe_v(&sh, &[(0.9, 9.2), (1.7, 8.8), (2.1, 6.2), (3.0, 5.4), (9.0, 1.0), (9.3, 0.3)], 56, SHADE, LAMP_ID + 1);
    g.lathe(&sh, &[(9.3, 0.3), (9.0, 0.35)], 56, LIGHT, LAMP_ID + 2);
    // the recorder light's socket
    g.lathe(&light(), &[(1.75, 0.3), (1.75, 0.0)], 24, DARK, LIGHT_ID);
    stove(g);
}
fn clock() -> Mat4 {
    at(29.0, 46.5, WZ + 1.0) * Mat4::from_rotation_x(PI / 2.0) * Mat4::from_scale(Vec3::splat(0.60))
}
fn shade(lamp: Vec3) -> Mat4 {
    Mat4::from_translation(lamp) * Mat4::from_rotation_z(0.05) * Mat4::from_rotation_x(-0.10)
}
fn light() -> Mat4 {
    recorder() * at(-12.4, 3.9, 7.4) * Mat4::from_rotation_x(PI / 2.0)
}
/// High in the wall: a small barred window, and far off, on its legs, the water tower. From the middle of the window:
const TOWER: (f32, f32) = (4.6, 1.2);
fn window(g: &mut Geo) {
    let m = Mat4::from_translation(WINDOW);
    let (w, h) = (13.5f32, 12.0f32);
    let mut bar = |c: Vec3, b: Vec3, id: u32| g.boxm(&m, c, b, LINE, id);
    for s in [-1.0f32, 1.0] {
        bar(v(s * w, 0., 0.), v(0.55, h + 0.5, 0.3), WALLS + 1);
        bar(v(0., s * h, 0.), v(w + 0.6, if s < 0.0 { 0.75 } else { 0.45 }, 0.3), WALLS + 2);
    }
    bar(v(-3.9, -h - 1.9, 0.), v(w - 1.7, 0.3, 0.3), WALLS + 2); // sill, short of his head
    bar(v(-4.7, 0., 0.), v(0.3, h, 0.3), WALLS + 1);
    bar(v(0.0, 3.9, 0.), v(w, 0.24, 0.3), WALLS + 2);
    // the tower: a tank with a cone on it, four legs and a brace, no more than a few cuts
    let (tx, ty) = TOWER;
    let mut cut = |a: (f32, f32), b: (f32, f32), r: f32| {
        g.pipe(&m, &[(v(tx + a.0, ty + a.1, -0.4), r), (v(tx + b.0, ty + b.1, -0.4), r)], 4, CUT, WALLS + 3)
    };
    cut((-2.4, -1.2), (2.4, -1.2), 0.16);
    cut((-2.4, -3.9), (2.4, -3.9), 0.16);
    cut((-2.4, -1.2), (-2.4, -3.9), 0.13);
    cut((2.4, -1.2), (2.4, -3.9), 0.10);
    cut((-1.7, -4.0), (-2.6, -12.8), 0.11);
    cut((1.7, -4.0), (2.6, -12.8), 0.11);
    cut((-2.0, -7.2), (2.2, -9.6), 0.07);
    cut((2.0, -7.2), (-2.2, -9.6), 0.07);
}
/// An iron stove against the wall behind the inspector, and the kettle on it.
const HOB: Vec3 = Vec3::new(KETTLE.x + 3.0, KETTLE.y - 14.5, KETTLE.z - 2.0);
fn stove(g: &mut Geo) {
    let m = Mat4::from_translation(HOB);
    g.boxm(&m, v(0., -22.0, 0.), v(15.0, 21.0, 11.0), DARK, STOVE);
    g.boxm(&m, v(0., -0.6, 0.), v(17.0, 0.8, 12.5), DARK, STOVE + 1);
    g.boxm(&m, v(0., 0.25, 12.4), v(17.0, 0.12, 0.3), LINE, STOVE + 1); // its lit front edge
    // the pipe
    let q = |s: f32| [(v(s, 0.0, -8.0), 0.22), (v(s, 120.0, -8.0), 0.22)];
    g.pipe(&m, &q(13.5), 6, LINE, STOVE + 2);
    g.pipe(&m, &q(18.5), 6, LINE, STOVE + 2);
    for y in [12.0f32, 13.2] {
        g.boxm(&m, v(16.0, y, -5.5), v(3.4, 0.22, 0.2), LINE, STOVE + 2);
    }
}
/// An iron kettle, hung from the middle of its handle.
fn kettle(g: &mut Geo, m: &Mat4) {
    let k = *m * at(0.0, -14.2, 0.0);
    let body = [
        (6.4, 0.0),
        (7.3, 0.9),
        (7.5, 2.6),
        (6.9, 5.0),
        (5.6, 7.0),
        (4.0, 8.3),
        (3.2, 8.7),
        (1.0, 9.4),
        (0.9, 10.2),
        (0.0, 10.4),
    ];
    g.lathe(&k, &body, 40, IRON, STOVE + 3);
    g.pipe(
        &k,
        &[(v(6.4, 2.6, 0.), 1.5), (v(8.6, 4.2, 0.), 1.15), (v(10.0, 6.4, 0.), 0.85), (v(11.3, 7.5, 0.), 0.8)],
        14,
        IRON,
        STOVE + 4,
    );
    let arc: Vec<(Vec3, f32)> = (0..=14)
        .map(|i| {
            let a = i as f32 / 14.0 * PI;
            (v(a.cos() * 5.6, 7.6 + a.sin() * 6.6, 0.), 0.42)
        })
        .collect();
    g.pipe(&k, &arc, 8, IRON, STOVE + 5);
}
const SPOUT: Vec3 = Vec3::new(11.8, -5.9, 0.0);
/// What moves without a hand: the hands of the clock, the reels, the recorder's light, the bulb, the lamp on the
/// tower, the steam. Each for itself, so that the press can tell where something changed.
pub const MOVING: usize = 6;
pub fn moving(r: &Room, lamp: Vec3) -> [Geo; MOVING] {
    let id = Mat4::IDENTITY;
    let mut all: [Geo; MOVING] = Default::default();
    let [clock_g, reels_g, light_g, lamp_g, tower_g, steam_g] = &mut all;
    let g = clock_g;
    let c = clock();
    let hand = |g: &mut Geo, a: f32, l: f32, w: f32, id: u32| {
        g.boxm(&(c * Mat4::from_rotation_y(-a + PI)), v(0., 2.4, l * 0.40), v(w, 0.2, l * 0.60), CUT, id);
    };
    hand(g, r.minutes / 60.0 * TAU, 9.4, 0.36, CLOCK + 3);
    hand(g, r.minutes / 720.0 * TAU, 6.2, 0.62, CLOCK + 4);
    let g = reels_g;
    for k in 0..2 {
        let (m, i) = (reel(k, r.reels), RECORDER + 3 + k as u32 * 4);
        g.lathe(&m, &[(0.75, 1.65), (5.1, 1.65), (5.1, 1.45)], 72, REEL, i + 1);
        g.lathe(&m, &[(0.0, 2.6), (0.6, 2.6), (0.75, 1.65)], 16, DARK, i + 2);
    }
    let g = light_g;
    let l = light();
    if r.recording {
        g.lathe(&l, &[(0.0, 1.7), (0.75, 1.5), (1.3, 1.0), (1.35, 0.2)], 24, RED, LIGHT_ID + 1);
        for k in 0..9 {
            let q = l * Mat4::from_rotation_y(k as f32 / 9.0 * TAU + 0.2);
            let n = if k % 2 == 0 { 1.15 } else { 0.7 };
            g.boxm(&q, v(0., 0.15, 2.4 + n), v(0.16, 0.05, n), RED, LIGHT_ID + 1);
        }
    } else {
        // dead glass: a thin ring and a glint
        g.lathe(&l, &[(1.15, 1.0), (1.45, 0.6)], 24, LIGHT, LIGHT_ID + 1);
        g.lathe(&l, &[(0.0, 1.5), (0.75, 1.4), (1.2, 1.0)], 24, INKED, LIGHT_ID + 1);
    }
    // the bulb and the light it throws on the wall: long wedges, wide at the lamp, gone before they reach a head
    let g = lamp_g;
    let sh = shade(lamp);
    let b = r.lamp.clamp(0.0, 1.0);
    let bulb: Vec<(f32, f32)> = (0..=12)
        .map(|i| {
            let a = i as f32 / 12.0 * PI;
            (a.sin() * 2.3, 1.3 - a.cos() * 2.3)
        })
        .collect();
    g.lathe(
        &sh,
        &bulb,
        32,
        if b > 0.62 {
            BULB
        } else if b > 0.05 {
            CUT
        } else {
            INKED
        },
        LAMP_ID + 3,
    );
    if b > 0.05 {
        g.lathe(&sh, &[(9.0, 0.35), (2.9, 5.2), (0.0, 5.4)], 56, INSIDE, LAMP_ID + 2);
        rays(g, lamp, b);
    }
    let g = tower_g;
    if r.tower {
        let t = WINDOW + v(TOWER.0, TOWER.1, 0.6);
        let m = Mat4::from_translation(t) * Mat4::from_rotation_x(PI / 2.0);
        g.lathe(&m, &[(0.0, 0.3), (0.95, 0.3), (1.0, 0.0)], 20, BULB, WALLS + 3);
        for k in 0..8 {
            let q = m * Mat4::from_rotation_y(k as f32 / 8.0 * TAU + 0.12);
            let (a, l) = (1.9, if k % 2 == 0 { 2.7 } else { 1.5 });
            g.quad(
                &q,
                [v(-0.24, 0.1, a), v(0.24, 0.1, a), v(0.03, 0.1, a + l), v(-0.03, 0.1, a + l)],
                [[0.; 2]; 4],
                CUT,
                WALLS + 3,
            );
        }
    }
    let g = steam_g;
    if r.steam > 0.02
        && let Some(k) = r.things[Thing::Kettle as usize]
    {
        let spout = k.at.transform_point3(SPOUT);
        // one line that swells, wanders and is lifted off the block; a second, shorter, beside it
        for (k, (dx, long, w)) in [(0.0f32, 40.0f32, 1.0f32), (2.4, 25.0, 0.62)].into_iter().enumerate() {
            let n = 26;
            let l = long * r.steam.min(1.0);
            let ph = r.drift + k as f32 * 2.1;
            let q = |t: f32| {
                let y = l * t;
                let sway = (y * 0.17 - ph * 1.9).sin() * (0.4 + 2.6 * t) + (y * 0.075 - ph * 1.1 + 1.0).sin() * 2.4 * t;
                spout + v(dx * (0.3 + t) - 1.2 * t + sway, y + k as f32 * 1.5, 0.0)
            };
            let mut last: Option<(Vec3, Vec3)> = None;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let d = (q(t + 0.01) - q(t - 0.01)).normalize();
                let breath = 0.65 + 0.35 * (t * 11.0 - ph * 2.2).sin();
                let h = v(d.y, -d.x, 0.0) * (0.52 * w * (t / 0.12).min(1.0) * (1.0 - t).powf(0.6) * breath + 0.02);
                let e = (q(t) - h, q(t) + h);
                if let Some(p) = last {
                    g.quad(&id, [p.0, p.1, e.1, e.0], [[0.; 2]; 4], CUT, STOVE + 6);
                }
                last = Some(e);
            }
        }
    }
    all
}
fn rays(g: &mut Geo, lamp: Vec3, b: f32) {
    let c = v(lamp.x * 1.7, lamp.y * 1.05, WZ + 0.6);
    for (k, (deg, r0, r1, w)) in [
        (-46.0f32, 22.0f32, 37.0f32, 0.5f32),
        (-38.5, 23.0, 46.0, 0.9),
        (-31.0, 21.0, 42.0, 0.5),
        (-24.5, 24.0, 72.0, 1.05),
        (-17.0, 21.5, 49.0, 0.6),
        (-10.0, 23.0, 74.0, 1.1),
        (-3.5, 21.0, 45.0, 0.55),
        (3.5, 24.0, 76.0, 1.1),
        (11.0, 21.5, 50.0, 0.65),
        (18.5, 23.0, 70.0, 1.0),
        (26.0, 21.0, 44.0, 0.55),
        (33.5, 24.0, 64.0, 1.0),
        (41.0, 21.5, 42.0, 0.55),
        (49.0, 23.0, 54.0, 0.85),
        (57.0, 21.5, 33.0, 0.45),
    ]
    .into_iter()
    .enumerate()
    {
        let a = deg.to_radians();
        let d = v(a.sin(), -a.cos(), 0.0);
        let n = v(d.y, -d.x, 0.0);
        let bend = 0.35 * (k as f32 * 2.3).sin();
        let r1 = mix(r0, r1, 0.35 + 0.65 * b);
        let mut last: Option<(Vec3, Vec3)> = None;
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let p = c + d * mix(r0, r1, t) + n * bend * (t * PI).sin();
            let h = w * b.sqrt() * (t / 0.08).min(1.0).sqrt() * (1.0 - t).powf(0.85);
            let e = (p - n * h, p + n * h);
            if let Some(q) = last {
                g.quad(&Mat4::IDENTITY, [q.0, q.1, e.1, e.0], [[0.; 2]; 4], CUT, WALLS);
            }
            last = Some(e);
        }
    }
}

// ---------------------------------------------------------------- things on the table
/// A sheet with a bend in it: `bow` lifts the middle, `curl` lifts the far right corner.
pub(crate) fn sheet(g: &mut Geo, m: &Mat4, w: f32, h: f32, y: f32, bow: f32, curl: f32, mat: u32, id: u32) {
    let n = 10;
    let f = |x: f32, z: f32| {
        let c = ((x / w + z.abs() / h - 1.25).max(0.0) * if z < 0.0 { 1.0 } else { 0.25 }).powi(2);
        v(x - c * curl * 0.6, y + bow * (1.0 - (x / w).powi(2)) + c * curl * 3.0, z)
    };
    for i in 0..n {
        for j in 0..n {
            let x = |i: usize| -w + 2.0 * w * i as f32 / n as f32;
            let z = |j: usize| h - 2.0 * h * j as f32 / n as f32;
            let p = [f(x(i), z(j)), f(x(i + 1), z(j)), f(x(i + 1), z(j + 1)), f(x(i), z(j + 1))];
            g.quad(m, p, p.map(|q| [q.z, q.x]), mat, id);
        }
    }
}
/// A line of writing along x at height `z` on a sheet: quick strokes that never quite join.
pub(crate) fn script(g: &mut Geo, m: &Mat4, x0: f32, x1: f32, z: f32, y: f32, tall: f32, seed: f32, id: u32) {
    let (mut x, mut w) = (x0, seed);
    while x < x1 - 0.4 {
        w += 1.3;
        let l = (0.9 + 1.5 * hash(w)).min(x1 - x);
        let n = 3 + (l * 2.4) as usize;
        let pts: Vec<(Vec3, f32)> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let up = if i % 2 == 0 { -1.0 } else { 1.0 } * tall * (0.45 + 0.75 * hash(w + i as f32));
                (v(x + l * t + up * 0.25, y, z + up), 0.062)
            })
            .collect();
        ribbon(g, m, &pts, id);
        x += l + 0.45;
    }
}
/// A line of ink lying on a sheet, half as wide as each point says: a mark like those on the people, so that it stays a
/// line however small it gets.
fn ribbon(g: &mut Geo, m: &Mat4, p: &[(Vec3, f32)], id: u32) {
    let (mut last, mut len): (Option<[u32; 2]>, f32) = (None, 0.0);
    for i in 0..p.len() {
        let d = (p[(i + 1).min(p.len() - 1)].0 - p[i.saturating_sub(1)].0).normalize_or(Vec3::X);
        if i > 0 {
            len += (p[i].0 - p[i - 1].0).length();
        }
        let (q, w) = p[i];
        let n = m.transform_vector3(Vec3::Y).normalize().to_array();
        let e = [-1.0f32, 1.0].map(|s| {
            let r = s * (w * 1.25 + 0.05);
            let pos = m.transform_point3(q + v(-d.z, 0., d.x) * r).to_array();
            let a = [1.0, w, crate::rib::INK + 16.0, 0.5];
            g.v.push(Vtx { pos, nrm: n, rest: q.to_array(), st: [r, len], a, ids: RIB | id << 16 });
            g.v.len() as u32 - 1
        });
        if let Some(l) = last {
            g.i.extend_from_slice(&[l[0], l[1], e[0], e[0], l[1], e[1]]);
        }
        last = Some(e);
    }
}
fn block(g: &mut Geo, m: &Mat4, x0: f32, x1: f32, z: f32, y: f32, h: f32, mat: u32, id: u32) {
    g.quad(m, [v(x0, y, z + h), v(x1, y, z + h), v(x1, y, z - h), v(x0, y, z - h)], [[0.; 2]; 4], mat, id);
}

/// Everything on the table that throws a shadow, and what does not.
fn thing(t: Thing, p: Place, r: &Room, s: &Sculpts, g: &mut Geo, thin: &mut Geo) {
    let m = p.at;
    let id = PAPERS;
    match t {
        Thing::Folder => {
            g.boxm(&m, v(0., -0.05, 0.), v(10.5, 0.12, 7.4), WOOD, id);
            g.boxm(&m, v(0.3, 0.25, 0.2), v(9.9, 0.12, 6.9), PAPER, id + 1);
            let open = m * at(-10.5, 0.6, 0.) * Mat4::from_rotation_z(COVER + p.amount);
            g.boxm(&open, v(10.6, 0.0, 0.0), v(10.6, 0.08, 7.5), BOARD, id + 2);
            // the edge of the board catches the light, whichever way it stands
            let edge = [v(0.4, 0.0, 7.5), v(21.2, 0.0, 7.5), v(21.2, 0.0, -7.5), v(0.4, 0.0, -7.5)];
            if p.amount > 0.05 {
                g.pipe(&open, &edge.map(|e| (e, 0.13)), 6, LABEL, id + 2);
            }
        }
        Thing::Pad => {
            let m = r.page();
            g.boxm(&m, v(0., -0.09, 0.), v(7.6, 0.09, 5.8), PAPER, id + 4);
            // the lines run away from us because it faces her
            let turn = m * Mat4::from_rotation_y(PI / 2.0);
            let turned = p.amount.clamp(0.0, 1.0);
            // what is under the top sheet is an older page, written full
            let full = if turned > 0.02 { LINES as f32 } else { r.lines.clamp(0.0, LINES as f32) };
            for l in 0..LINES {
                let some = (full - l as f32).clamp(0.0, 1.0);
                if some > 0.02 {
                    let ragged = 1.0 - 0.14 * hash(l as f32 * 2.7 + 1.0 + turned.ceil() * 9.0);
                    let end = -LINE_Z + LINE_LONG * some.min(ragged);
                    script(thin, &turn, -LINE_Z, end, line_x(l as f32), 0.04, 0.20, l as f32 * 7.7, id + 4);
                }
            }
            if turned > 0.02 {
                // the top sheet goes over in a curve, held at the edge far from her
                let n = 12;
                let (mut q, mut last) = (v(-7.6, 0.05, 0.), None::<[Vec3; 2]>);
                for i in 0..=n {
                    let t = i as f32 / n as f32;
                    let a = turned * (2.2 + 0.85 * turned) * (1.0 - 0.35 * (1.0 - t) * (1.0 - turned));
                    let e = [q + v(0., 0., 5.8), q - v(0., 0., 5.8)];
                    if let Some([b, c]) = last {
                        g.quad(&m, [b, e[0], e[1], c], [[0.; 2]; 4], PAPER, id + 9);
                        // its empty back, which is what lies there in the light once it is over
                        let out = (e[0] - b).cross(e[1] - b).normalize() * -0.06;
                        g.quad(&m, [c + out, e[1] + out, e[0] + out, b + out], [[0.; 2]; 4], PAPER, id + 9);
                    }
                    last = Some(e);
                    q += v(a.cos(), a.sin().max(0.02), 0.0) * (15.2 / n as f32);
                }
            }
        }
        Thing::Sheet => {
            // folded in three along its short sides: the right third over, then both over the left one
            let (f1, f2) = (p.amount.clamp(0.0, 1.0) * 3.1, (p.amount - 1.0).clamp(0.0, 1.0) * 3.1);
            let two = m * at(-2.33, 0.05, 0.) * Mat4::from_rotation_z(f2);
            let one = two * at(4.66, 0.03, 0.) * Mat4::from_rotation_z(f1);
            for (k, (m, x0, x1)) in [(m, -7.0f32, -2.33f32), (two, 0.0, 4.66), (one, 0.0, 4.67)].iter().enumerate() {
                g.quad(
                    m,
                    [v(*x0, 0.05, 5.), v(*x1, 0.05, 5.), v(*x1, 0.05, -5.), v(*x0, 0.05, -5.)],
                    [[5., *x0], [5., *x1], [-5., *x1], [-5., *x0]],
                    PAPER,
                    id + 9 + k as u32,
                );
                // and its empty back, which is on top once it is folded over
                let back = [v(*x0, 0.02, -5.), v(*x1, 0.02, -5.), v(*x1, 0.02, 5.), v(*x0, 0.02, 5.)];
                g.quad(m, back, [[0.; 2]; 4], PAPER, id + 9 + k as u32);
                for l in 0..5 {
                    let end = if k == 2 { x1 - 1.0 - 1.5 * hash(l as f32) } else { x1 - 0.1 };
                    let from = if k == 0 { x0 + 0.9 } else { x0 + 0.1 };
                    script(thin, m, from, end, -3.4 + 1.7 * l as f32, 0.09, 0.3, (l * 3 + k) as f32 * 3.0, id + 9);
                }
            }
        }
        Thing::Pencil => pencil(g, &m, Vec3::ZERO, v(0., 16.0, 0.), 39),
        Thing::Glasses => spectacles(g, &m, 38),
        Thing::Kettle => kettle(g, &m),
        Thing::Typed => {
            sheet(thin, &m, 9.0, 12.0, 0.08, 0.15, 0.5, PAPER, id + 5);
            // a date set apart, then even lines of even words, no name under it
            block(thin, &m, 3.0, 7.4, -9.6, 0.34, 0.28, INKED, id + 5);
            for l in 0..9 {
                let z = -6.6 + 1.75 * l as f32;
                let end = if l == 8 || l == 3 { 1.5 } else { 7.2 + 0.5 * hash(l as f32) };
                let (mut x, mut w) = (-7.4 + if l == 0 || l == 4 { 1.4 } else { 0.0 }, l as f32 * 3.1);
                while x < end - 0.8 {
                    w += 1.0;
                    let e = (x + 1.0 + 2.2 * hash(w)).min(end);
                    block(thin, &m, x, e, z, 0.30 + 0.06 * (1.0 - (x / 9.0).powi(2)), 0.30, INKED, id + 5);
                    x = e + 0.55;
                }
            }
        }
        Thing::Letter => {
            // folded once across the middle and never quite flat again
            for s in [-1.0f32, 1.0] {
                let q = m * at(0., 1.0, 0.) * Mat4::from_rotation_x(s * 0.13);
                let h = 5.4;
                g.quad(
                    &q,
                    [
                        v(-7.6, 0., h * (1.0 + s)),
                        v(7.6, 0., h * (1.0 + s)),
                        v(7.6, 0., h * (s - 1.0)),
                        v(-7.6, 0., h * (s - 1.0)),
                    ],
                    [[h, -7.], [h, 7.], [-h, 7.], [-h, -7.]],
                    PAPER,
                    id + 6 + (s > 0.0) as u32,
                );
                for l in 0..4 {
                    let z = s * h + (l as f32 - 1.5) * 2.4;
                    let k = l as f32 + if s > 0.0 { 4.0 } else { 0.0 };
                    let x1 = if k == 7.0 { -0.5 } else { 6.4 - 1.2 * hash(k * 1.3) };
                    let id = id + 6 + (s > 0.0) as u32;
                    script(thin, &q, -6.4 + 0.5 * hash(k), x1, z, 0.05, 0.42, 40.0 + k * 5.0, id);
                }
            }
        }
        Thing::Receipt => {
            // printed frame and boxes, writing in them, two large letters, the upper edge folded under
            let (w, h) = (6.0, 5.6);
            sheet(thin, &m, w, h, 0.10, 0.45, 0.0, PAPER, id + 8);
            let y = 0.62;
            for z in [-3.9f32, -2.1, 0.2, 2.5] {
                block(thin, &m, -w + 0.8, w - 0.8, z, y, 0.10, INKED, id + 8);
            }
            block(thin, &m, -w + 0.8, -w + 1.0, -0.7, y, 3.2, INKED, id + 8);
            block(thin, &m, 1.2, 1.4, -0.9, y, 1.2, INKED, id + 8);
            block(thin, &m, -4.6, 0.4, -4.7, y, 0.36, INKED, id + 8);
            script(thin, &m, -4.4, 0.6, -0.95, y + 0.02, 0.45, 61.0, id + 8);
            script(thin, &m, 2.0, 4.8, -0.95, y + 0.02, 0.45, 63.0, id + 8);
            script(thin, &m, -4.4, -0.6, 1.35, y + 0.02, 0.45, 67.0, id + 8);
            script(thin, &m, 1.6, 4.4, 4.0, y + 0.02, 0.75, 71.0, id + 8);
        }
        Thing::Tin => tin(g, thin, &m, POTS),
        Thing::Bread => place(g, &s.bread, &m),
        Thing::Soup => {
            let id = POTS + 4;
            // a dark bowl with one long light round it, a wide pale rim, and level soup
            let bowl = [(3.4, 0.0), (3.5, 0.7), (5.4, 1.5), (7.0, 3.0), (7.8, 4.5)];
            g.lathe(&m, &bowl, 56, INKED, id);
            for (y, a0, a1, w) in [(3.3f32, -0.95f32, 0.75f32, 0.36f32), (2.2, -0.70, 0.05, 0.16)] {
                let q = |y: f32, a: f32| {
                    let k = (0..4).find(|k| y <= bowl[k + 1].1).unwrap_or(3);
                    let r = mix(bowl[k].0, bowl[k + 1].0, (y - bowl[k].1) / (bowl[k + 1].1 - bowl[k].1)) + 0.05;
                    v(a.sin() * r, y, a.cos() * r)
                };
                let e = |k: i32| (mix(a0, a1, k as f32 / 14.0), w * (k as f32 / 14.0 * PI).sin().max(0.02));
                for k in 0..14 {
                    let ((aa, wa), (ab, wb)) = (e(k), e(k + 1));
                    for (l, h) in [(-1.0, 0.0), (0.0, 1.0)] {
                        let p = [q(y + wa * l, aa), q(y + wb * l, ab), q(y + wb * h, ab), q(y + wa * h, aa)];
                        thin.quad(&m, p, [[0.; 2]; 4], CUT, id);
                    }
                }
            }
            thin.lathe(&m, &[(9.1, 5.3), (7.3, 4.65)], 56, LABEL, id + 1);
            thin.lathe(&m, &[(7.8, 4.5), (9.1, 5.1), (9.3, 5.25), (9.1, 5.4), (8.9, 5.3)], 56, CUT, id + 1);
            thin.lathe(&m, &[(7.62, 4.85), (7.3, 4.73), (6.9, 3.95)], 56, INKED, id + 1);
            thin.lathe(&m, &[(6.95, 3.95), (0.0, 3.95)], 48, SOUP, id + 3);
            for (x, z, r) in [(-2.4f32, 2.6f32, 0.5f32), (0.9, 4.0, 0.42), (-4.6, 0.2, 0.36), (-1.0, -2.0, 0.34)] {
                thin.lathe(&(m * at(x, 3.97, z)), &[(r, 0.0), (0.0, 0.06)], 10, INKED, id + 3); // what swims in it
            }
            // the spoon stands in it
            let sp = [
                (v(2.0, 3.4, 0.5), 0.5),
                (v(5.6, 5.6, -1.4), 0.36),
                (v(9.5, 8.0, -3.4), 0.42),
                (v(11.2, 9.0, -4.3), 0.62),
            ];
            g.pipe(&m, &sp, 8, LIGHT, id + 2);
        }
        Thing::Cup => cup(g, thin, &m, None, POTS + 7),
        Thing::ChippedCup => cup(g, thin, &m, Some(0.0), POTS + 10),
        Thing::Shoes => {
            for k in [-1.0f32, 1.0] {
                let q = m * at(k * 3.6, 0., if k > 0.0 { 1.4 } else { 0.0 }) * Mat4::from_rotation_y(k * -0.10 + 0.05);
                let n = g.v.len();
                place(g, &s.shoe, &(q * Mat4::from_scale(v(k, 1., 1.))));
                if k > 0.0 {
                    for q in &mut g.v[n..] {
                        q.ids += 2 << 16; // the second is another part, so that a line keeps them apart
                    }
                }
            }
        }
        Thing::Water => {
            let w = m * Mat4::from_scale(Vec3::splat(0.84));
            thin.lathe(&w, &[(2.7, 0.3), (3.3, 10.5)], 48, GLASS, POTS + 13);
            for (r, y) in [(2.7, 0.35), (3.02, 6.4)] {
                let n = thin.v.len();
                thin.lathe(&w, &[(0.0, y), (r, y)], 40, GLASS, POTS + 14);
                thin.v[n..].iter_mut().for_each(|q| q.a[2] = r); // where the line round it runs
            }
        }
        Thing::Notebook => {
            thin.boxm(&m, v(0., 0.3, 0.), v(17., 0.3, 11.5), DARK, BOOK);
            for (s, k) in [(-1.0f32, 0u32), (1.0, 1)] {
                let (x0, x1) = (0.2 * s, 16.4 * s);
                let y = |t: f32| 0.75 + 0.9 * (t * PI).sin().max(0.0).powf(0.7);
                let seg = 12;
                for i in 0..seg {
                    let (a, b) = (i as f32 / seg as f32, (i + 1) as f32 / seg as f32);
                    let (xa, xb) = (x0 + (x1 - x0) * a, x0 + (x1 - x0) * b);
                    thin.quad(
                        &m,
                        [v(xa, y(a), 11.0), v(xb, y(b), 11.0), v(xb, y(b), -11.0), v(xa, y(a), -11.0)],
                        [[11.0, xa], [11.0, xb], [-11.0, xb], [-11.0, xa]],
                        NOTE,
                        BOOK + 1 + k,
                    );
                }
            }
        }
    }
}
pub(crate) fn place(g: &mut Geo, what: &Geo, m: &Mat4) {
    let b = g.v.len() as u32;
    g.v.extend(what.v.iter().map(|q| Vtx {
        pos: m.transform_point3(q.pos.into()).to_array(),
        nrm: m.transform_vector3(q.nrm.into()).to_array(),
        ..*q
    }));
    g.i.extend(what.i.iter().map(|i| i + b));
}
/// A flat round tin with a band of paper round it, its middle turned to +z.
pub(crate) fn tin(g: &mut Geo, thin: &mut Geo, m: &Mat4, id: u32) {
    let (r, h) = (4.5, 3.5);
    g.lathe(m, &[(r - 0.2, 0.0), (r, 0.15), (r, 0.5)], 56, METAL, id);
    // the band, and what is printed on it: a frame, a sun, two lines of print
    thin.lathe(m, &[(r + 0.03, 0.5), (r + 0.03, 2.75)], 56, LABEL, id + 1);
    let on = |a: f32, y: f32| v(a.sin(), 0.0, a.cos()) * (r + 0.08) + v(0.0, y, 0.0);
    let line = |thin: &mut Geo, p: &[(f32, f32)], w: f32| {
        // lying on a round side: every piece has the normal of its own place
        for k in p.windows(2) {
            let (a, b) = (on(k[0].0, k[0].1), on(k[1].0, k[1].1));
            let n = v(a.x + b.x, 0.0, a.z + b.z).normalize();
            let d = (b - a).normalize().cross(n) * w;
            thin.quad(m, [a - d, b - d, b + d, a + d], [[0.; 2]; 4], INKED, id + 1);
        }
    };
    for y in [0.78, 2.48] {
        line(thin, &(0..=20).map(|k| (-1.2 + 0.12 * k as f32, y)).collect::<Vec<_>>(), 0.07);
    }
    let round: Vec<_> =
        (0..=14).map(|k| k as f32 / 14.0 * TAU).map(|a| (a.cos() * 0.125, 1.63 + a.sin() * 0.56)).collect();
    line(thin, &round, 0.09);
    line(thin, &[(-0.055, 1.63), (0.055, 1.63)], 0.22);
    for s in [-1.0f32, 1.0] {
        for (y, l) in [(1.95, 0.60), (1.35, 0.42)] {
            line(thin, &(0..=5).map(|k| (s * (0.30 + l * k as f32 / 5.0), y)).collect::<Vec<_>>(), 0.13);
        }
    }
    // the lid: its edge stands out over the band, its top is a plain disc inside a rim
    g.lathe(m, &[(r, 2.75), (r + 0.22, 2.85), (r + 0.22, h - 0.15), (r, h)], 56, METAL, id + 2);
    g.lathe(m, &[(r, h), (r - 0.35, h)], 56, LABEL, id + 2);
    g.lathe(m, &[(r - 0.35, h), (r - 0.5, h - 0.22), (0.0, h - 0.22)], 56, METAL, id + 3);
}
/// The handle of a cup: how far its outer side is from the middle, half its thickness, how high its own middle is.
pub(crate) const EAR: (f32, f32, f32) = (6.0, 0.48, 3.9);
/// An enamel cup: pale, a dark rim, a handle towards +x. The chip is a bite out of the rim down to the iron, at this
/// angle from +z towards +x.
pub fn cup(g: &mut Geo, thin: &mut Geo, m: &Mat4, chip: Option<f32>, id: u32) {
    let seg = 56;
    let (h, r0, r1) = (7.2, 3.0, 3.75);
    // depth of the bite at an angle
    let bite = |a: f32| -> f32 {
        let Some(chip) = chip else { return 0.0 };
        let d = (a - chip + PI).rem_euclid(TAU) - PI;
        let t = (d / 0.36).abs();
        if t >= 1.0 { 0.0 } else { 1.75 * (1.0 - t).powf(0.55) * (0.86 + 0.14 * (d * 31.0).sin()) }
    };
    let top = |a: f32| h - bite(a);
    let ring = |a: f32, y: f32, off: f32| {
        let r = mix(r0, r1, (y / h).clamp(0., 1.)) + off;
        v(a.sin() * r, y, a.cos() * r)
    };
    for i in 0..seg {
        let (a, b) = (i as f32 / seg as f32 * TAU, (i + 1) as f32 / seg as f32 * TAU);
        let bitten = bite(a) + bite(b) > 0.05;
        let band = if bitten { 0.75 } else { 0.42 };
        let wall = |g: &mut Geo, y0: [f32; 2], y1: [f32; 2], off: f32, mat: u32| {
            let p = [ring(a, y0[0], off), ring(b, y0[1], off), ring(b, y1[1], off), ring(a, y1[0], off)];
            let n = |q: f32| if off < 0.0 { -v(q.sin(), 0., q.cos()) } else { v(q.sin(), 0.1, q.cos()) };
            let nn = [n(a), n(b), n(b), n(a)];
            g.add(&p, &nn, &[0, 1, 2, 0, 2, 3], m, |k| {
                (p[k].to_array(), [p[k].y, [a, b, b, a][k] * r1], [1., 1., 9., 0.], mat | id << 16)
            });
        };
        let (ta, tb) = (top(a), top(b));
        wall(g, [0.3, 0.3], [ta - band, tb - band], 0.0, ENAMEL);
        wall(g, [ta - band, tb - band], [ta, tb], 0.0, INKED);
        wall(g, [4.0, 4.0], [ta, tb], -0.35, INSIDE_CUP);
        // the lip itself
        let p = [ring(a, ta, 0.0), ring(b, tb, 0.0), ring(b, tb, -0.35), ring(a, ta, -0.35)];
        thin.quad(m, p, [[0.; 2]; 4], if bitten { CUT } else { LABEL }, id);
    }
    thin.lathe(m, &[(3.4, 5.2), (0.0, 5.2)], 32, WOOD, id + 1);
    let ear: Vec<(Vec3, f32)> = (0..=12)
        .map(|i| {
            let a = -1.3 + i as f32 / 12.0 * 2.6;
            (v(3.3 + a.cos() * (EAR.0 - 3.3), EAR.2 + a.sin() * 2.75, 0.0), EAR.1)
        })
        .collect();
    g.pipe(m, &ear, 10, ENAMEL, id + 2);
}

/// Turn a sculpt into triangles, asking `look` for material and cut direction at each point.
fn sculpt(
    lo: Vec3,
    hi: Vec3,
    h: f32,
    f: &(dyn Fn(Vec3) -> f32 + Sync),
    id: u32,
    look: impl Fn(Vec3, Vec3) -> (u32, [f32; 2], u32),
) -> Geo {
    let r = mesh(lo, hi, h, f);
    let mut g = Geo::default();
    // a triangle takes the material of its first corner; corners are not shared, so that materials meet sharply
    let ao: Vec<f32> = r.pos.iter().zip(&r.nrm).map(|(p, n)| ao(f, *p, *n, 1.0)).collect();
    for t in r.idx.chunks_exact(3) {
        let c = (r.pos[t[0] as usize] + r.pos[t[1] as usize] + r.pos[t[2] as usize]) / 3.0;
        let (mat, _, add) = look(c, r.nrm[t[0] as usize]);
        for i in t {
            let i = *i as usize;
            let st = look(r.pos[i], r.nrm[i]).1;
            g.i.push(g.v.len() as u32);
            g.v.push(Vtx {
                pos: r.pos[i].to_array(),
                nrm: r.nrm[i].to_array(),
                rest: r.pos[i].to_array(),
                st,
                a: [ao[i], 1.0, 9.0, 0.0],
                ids: mat | (id + add) << 16,
            });
        }
    }
    g
}
/// The larger holes in a cut loaf: height, place across, size.
const CRUMB: [(f32, f32, f32); 7] = [
    (2.2, -2.4, 0.55),
    (4.6, -1.0, 0.40),
    (1.6, 0.6, 0.45),
    (3.3, 1.7, 0.62),
    (1.9, 3.2, 0.36),
    (3.6, -3.2, 0.34),
    (5.0, 1.0, 0.32),
];
/// Half a loaf, the cut side turned to the player: pale crumb with holes, dark crust slashed three times.
fn bread() -> Geo {
    let face = v(0.74, 0.42, 0.52).normalize();
    let slash = |k: usize| {
        let x = -5.6 + 3.0 * k as f32;
        [(v(x - 0.4, 6.4, -3.6), 0.1), (v(x + 0.7, 7.5, 0.2), 0.55), (v(x + 1.8, 6.4, 3.8), 0.1)]
    };
    let f = move |p: Vec3| {
        let mut d = ell(p, v(-1.0, 2.6, 0.0), v(9.6, 4.6, 5.6));
        d = smax(d, -p.y, 0.6);
        for k in 0..3 {
            d = scut(d, tube(p, &slash(k)), 0.5);
        }
        smax(d, (p - v(3.4, 1.6, 0.)).dot(face), 0.25)
    };
    sculpt(v(-11., -0.5, -7.), v(6., 9., 7.), 0.34, &f, POTS + 2, move |p, n| {
        let cut = (p - v(3.4, 1.6, 0.)).dot(face) > -0.22 && n.dot(face) > 0.8;
        if cut {
            let hole = CRUMB.iter().any(|(y, z, r)| v((p.y - y) * 1.5, p.z - z, 0.0).length() < *r);
            return (if hole { INKED } else { LABEL }, [p.y, p.z], 1);
        }
        let open =
            (0..3).any(|k| seg_d(p, slash(k)[0].0, slash(k)[1].0).min(seg_d(p, slash(k)[1].0, slash(k)[2].0)) < 0.85);
        (if open { PAPER } else { CRUST }, [p.x + 0.3 * p.y, p.z], 0)
    })
}
/// One shoe of a child of three, eighteen crowns: a strap, a button, a round toe, tissue in the opening. Toe to +z.
fn shoe() -> Geo {
    let hole = |p: Vec3| ell(p, v(0., 5.3, -2.7), v(1.75, 2.6, 3.0));
    let f = move |p: Vec3| {
        let sole = v(p.x / (1.0 - 0.10 * ss(0.0, -4.0, p.z)), p.y, p.z);
        let mut d = capf(sole, v(0., 0.7, -3.4), v(0.15, 0.7, 3.4), 2.2, 2.65, Vec3::Y, 0.42);
        let mut up = capf(p, v(0., 1.7, -3.4), v(0.1, 1.4, 3.2), 2.05, 2.4, Vec3::Y, 0.72);
        up = smin(up, ell(p, v(0., 3.0, -3.3), v(2.0, 2.2, 2.5)), 0.8);
        up = scut(up, hole(p), 0.35);
        d = d.min(up);
        // the strap goes over the opening
        let a = p.x.atan2(p.y - 1.8);
        let s = v((v(p.x, p.y - 1.8, 0.).length() - 2.35).abs() - 0.16, (p.z + 1.1).abs() - 0.52, 0.0);
        if a.abs() < 1.75 {
            d = smin(d, s.max(Vec3::ZERO).length() + s.x.max(s.y).min(0.0), 0.15);
        }
        d = d.min(sph(p, v(2.2, 3.1, -1.1), 0.42));
        // tissue, crumpled
        let t = v(p.x + 0.35 * (p.z * 2.9).sin(), p.y + 0.3 * (p.x * 3.3 + p.z * 2.1).sin(), p.z);
        d.min(ell(t, v(0., 4.3, -3.4), v(1.25, 1.75, 1.7)) * 0.8)
    };
    sculpt(v(-3.4, -0.6, -7.), v(3.4, 7.2, 7.2), 0.24, &f, POTS + 3, move |p, _| {
        let strap = (v(p.x, p.y - 1.8, 0.).length() - 2.35).abs() < 0.45 && (p.z + 1.1).abs() < 0.75 && p.y > 2.2;
        let paper = p.y > 2.9 && !strap && ell(p, v(0., 4.3, -3.4), v(1.7, 2.3, 2.2)) < 0.0;
        if paper {
            return (PAPER, [p.x + p.y, p.z], 1);
        }
        if p.y < 1.05 && !strap {
            return (INKED, [p.y, p.z], 0);
        }
        (LEATHER, [p.x.atan2(p.y - 1.0) * 2.4, p.z], 0)
    })
}

/// Walls, table, lamp and recorder: made once.
pub fn build(lamp: Vec3) -> Mesh {
    let mut m = Mesh::default();
    let mut g = Geo::default();
    furniture(&mut g);
    m.take(&g, true);
    let mut g = Geo::default();
    walls(&mut g, lamp);
    m.take(&g, false);
    m
}
/// Whatever lies about, each with its own shadow.
pub fn things(r: &Room, s: &Sculpts) -> Mesh {
    let mut m = Mesh::default();
    let mut thin = Geo::default();
    for t in Thing::ALL {
        if let Some(p) = r.things[t as usize] {
            let mut g = Geo::default();
            thing(t, p, r, s, &mut g, &mut thin);
            m.take(&g, true);
        }
    }
    m.take(&thin, false);
    m
}
