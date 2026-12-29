//! One person, print after print. Everything that wants something of the body (how they feel, what they play,
//! what they say, where they look) comes together here, and one pose comes out that a body can get into from
//! the one before.

use crate::body::Solid;
use crate::dice::Dice;
use crate::gestures::{Scene, gesture, known};
use crate::hold::*;
use crate::laid::Push;
use crate::limb::{Limb, Order, step};
use crate::look::{Look, Mood, mood};
use crate::room;
use crate::score::*;
use crate::sit::{Sit, sits};
use crate::stove;
use crate::things::{Handling, Kind, Thing, between as pencil_between, home};
use glam::{Mat4, Vec3, vec3};
use interp_sim::Who;
use interp_sound::Mouth;
use interp_stage::chr::{Arm, Pose};
use interp_stage::hand;

/// Prints in a second.
pub const PRINTS: f32 = 12.0;
/// How far eyes turn in a head before they look wrong.
const SIDE: f32 = 19.0;
const HIGH: f32 = 17.0;

/// How much a gesture matters: a later one of the same weight takes the place of the one before.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rank {
    /// Something small nobody asked for.
    Idle,
    /// Hands and brows that go with the words.
    Talk,
    /// A look, a flinch: adds itself to whatever else is going on.
    Answer,
    /// What the night says they do.
    Deed,
}

#[derive(Clone, Debug)]
struct Play {
    id: u64,
    score: Score,
    rank: Rank,
    start: i64,
    gone: Option<i64>,
    /// From here on only its hands go on, to put away what they hold: the face is with something else already.
    hushed: Option<i64>,
    /// At this print it is over, whatever was still to come of it.
    ends: Option<i64>,
    done: usize,
    /// For how many prints it has been held where it is.
    held: i64,
}
/// Not at a print, but once there is nothing in a hand any more.
const EMPTY: i64 = i64::MAX;
/// The longest anybody holds out a hand, in prints.
const PATIENCE: i64 = 45 * PRINTS as i64;
/// Prints it takes a gesture to fade out when another takes its place.
const FADE: f32 = 5.0;

impl Play {
    fn t(&self, print: i64) -> f32 {
        (print - self.start) as f32 / PRINTS
    }
    fn share(&self, print: i64) -> f32 {
        match self.gone {
            Some(g) => 1.0 - curve(Pace::Soft, (print - g) as f32 / FADE),
            None => 1.0,
        }
    }
    /// How much of its face and body is left.
    fn face(&self, print: i64) -> f32 {
        let hushed = self.hushed.map_or(1.0, |h| 1.0 - curve(Pace::Soft, (print - h) as f32 / FADE));
        self.share(print).min(hushed)
    }
}

/// What somebody wants of the body for this print, besides what is being played.
#[derive(Clone, Copy, Debug)]
pub struct Wish {
    /// How they feel, as a way to sit and a face.
    pub base: Look,
    pub gaze: Gaze,
    pub mouth: Option<Mouth>,
    /// 0 calm, 1 terrified: breath, blinking.
    pub alarm: f32,
    /// The face of the other person, in the room.
    pub other: Vec3,
    /// What lies on the table to look at.
    pub paper: Vec3,
}

#[derive(Clone, Debug)]
struct Turn {
    to: Gaze,
    from: [f32; 2],
    start: i64,
    prints: f32,
}

#[derive(Clone, Debug)]
struct Held {
    kind: Kind,
    side: usize,
    /// In the hand's own space.
    at: Mat4,
}
#[derive(Clone, Debug)]
struct Change {
    kind: Kind,
    from: f32,
    to: f32,
    start: i64,
    prints: f32,
}

/// On the way round on the chair: 0 at the table, 1 with the back to it.
#[derive(Clone, Copy, Debug, Default)]
struct Swing {
    from: f32,
    to: f32,
    start: i64,
    prints: f32,
}
impl Swing {
    fn at(&self, print: i64) -> f32 {
        let u = (print - self.start) as f32 / self.prints.max(1.0);
        self.from + (self.to - self.from) * curve(Pace::Soft, u)
    }
}

pub struct Actor {
    pub p: Person,
    pub dice: Dice,
    pub sits: Vec<Sit>,
    /// The way of sitting it wants to be in, and when it was taken up.
    pub sit: usize,
    pub sat: i64,
    limbs: [Limb; 2],
    plays: Vec<Play>,
    count: u64,
    /// Without the head's turning and without blinks.
    look: Look,
    head: [f32; 2],
    turn: Turn,
    /// How far the head may go down.
    bow: f32,
    blink: Option<i64>,
    next_blink: i64,
    breath: f32,
    /// How much of it is in the chest.
    air: f32,
    /// The back is turned to the table, for as long as nobody says otherwise. See `stove`.
    pub away: bool,
    swing: Swing,
    /// The water runs.
    pub tap: bool,
    pub pencil: bool,
    held: Vec<Held>,
    brought: Vec<(Kind, Mat4)>,
    amounts: Vec<(Kind, f32)>,
    changes: Vec<Change>,
    orders: [Option<(u64, Order)>; 2],
    /// Wants to begin, but something has to be put down first.
    waiting: Option<(String, Scene)>,
    pub pose: Pose,
    pub print: i64,
    /// The last thing each hand was told, for reports.
    pub told: [u64; 2],
}

/// What each number may change from one print to the next. Quick is fine, a hole in the drawing is not.
pub const STEP: Look = Look {
    yaw: 13.0,
    pitch: 12.0,
    roll: 8.0,
    frown: 0.8,
    wide: 0.9,
    jaw: 0.75,
    press: 1.2,
    upper_lip: 0.8,
    pout: 0.8,
    cheek: 0.7,
    flare: 0.8,
    twist: 7.0,
    breath: 1.3,
    neck: [7.0, 5.0],
    brow_in: [1.0; 2],
    brow_out: [1.0; 2],
    lid: [0.9; 2],
    lower: [0.5; 2],
    corner: [0.8; 2],
    shoulder: [4.0; 2],
    lean: [5.0, 4.5],
};
const LEAST: Look = Look {
    yaw: -68.0,
    pitch: -20.0,
    roll: -16.0,
    frown: 0.0,
    wide: -1.0,
    jaw: 0.0,
    press: 0.0,
    upper_lip: 0.0,
    pout: 0.0,
    cheek: 0.0,
    flare: 0.0,
    twist: -48.0,
    breath: -1.0,
    neck: [-10.0, -8.0],
    brow_in: [-1.6; 2],
    brow_out: [-1.3; 2],
    lid: [-0.45; 2],
    lower: [0.25; 2],
    corner: [-1.4; 2],
    shoulder: [-4.5; 2],
    lean: [-12.0, -11.0],
};
const MOST: Look = Look {
    yaw: 68.0,
    pitch: 30.0,
    roll: 16.0,
    frown: 1.4,
    wide: 0.9,
    jaw: 0.75,
    press: 1.3,
    upper_lip: 0.9,
    pout: 1.1,
    cheek: 1.0,
    flare: 1.6,
    twist: 26.0,
    breath: 1.7,
    neck: [34.0, 8.0],
    brow_in: [1.7; 2],
    brow_out: [1.7; 2],
    lid: [1.8; 2],
    lower: [1.35; 2],
    corner: [1.1; 2],
    shoulder: [11.0; 2],
    lean: [19.0, 9.0],
};

fn hash(a: u64, b: u64) -> u64 {
    let mut h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_add(0x6A09_E667_F3BC_C909);
    h ^= h >> 29;
    (h.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ (h >> 31)) | 1
}

impl Actor {
    pub fn new(who: Who, seed: u64, sit: usize, wish: &Wish) -> Actor {
        let p = Person::new(who);
        let zero = Arm { wrist: Vec3::ZERO, fingers: Vec3::Z, back: Vec3::Y, pole: Vec3::NEG_Y, pose: hand::RELAX };
        let look = wish.base;
        let pose = look.pose(who, [0.0; 2], [zero; 2]);
        let mut sits: Vec<Sit> = sits(who).iter().map(|s| settled(&p, s, &pose)).collect();
        let s = sits[sit];
        sits.push(stove::sit(who));
        let limbs = [Limb::new(p.resolve(&s.hands[0], 0, &pose)), Limb::new(p.resolve(&s.hands[1], 1, &pose))];
        let mut a = Actor {
            away: false,
            swing: Swing::default(),
            tap: false,
            pencil: s.pencil,
            p,
            dice: Dice::new(seed),
            sits,
            sit,
            sat: 0,
            limbs,
            plays: vec![],
            count: 0,
            look,
            head: [0.0; 2],
            bow: 17.0,
            turn: Turn { to: wish.gaze, from: [0.0; 2], start: -100, prints: 1.0 },
            blink: None,
            next_blink: 20,
            breath: 0.0,
            air: 0.0,
            held: vec![],
            brought: vec![],
            amounts: vec![],
            changes: vec![],
            orders: [None, None],
            waiting: None,
            pose,
            print: 0,
            told: [0; 2],
        };
        a.breath = a.dice.unit();
        a.next_blink = 6 + a.dice.below(30) as i64;
        a.head = a.aim(&wish.gaze, wish, &look);
        let orders = a.resting();
        for s in 0..2 {
            a.limbs[s].key = orders[s].key;
        }
        a
    }

    /// Somebody who has had their back to the table for a while: what a door that opens on them shows.
    pub fn turned_away(mut self, print: i64, wish: &Wish) -> Actor {
        let who = self.p.who;
        self.away = true;
        self.pencil = false;
        self.swing = Swing { from: 1.0, to: 1.0, start: print, prints: 1.0 };
        let look = self.look.plus(&stove::BEHIND, 1.0);
        self.pose = look.pose(who, [0.0; 2], self.pose.arm);
        let s = self.seat();
        self.limbs = [0, 1].map(|i| Limb::new(self.p.resolve(&s.hands[i], i, &self.pose)));
        if who == Who::Inspector {
            self.held = vec![Held { kind: Kind::Kettle, side: 1, at: Mat4::IDENTITY }];
            self.tap = true;
        }
        self.turn = Turn { to: wish.gaze, from: [0.0; 2], start: -100, prints: 1.0 };
        self.head = self.aim(&wish.gaze, wish, &look);
        let orders = self.resting();
        for s in 0..2 {
            self.limbs[s].key = orders[s].key;
        }
        self
    }
    /// Round on the chair, with the back to the table or to it again.
    pub fn swing(&mut self, print: i64, away: bool, seconds: f32) {
        if self.away != away {
            let from = self.swing.at(print - 1);
            self.away = away;
            self.swing = Swing { from, to: away as u8 as f32, start: print - 1, prints: (seconds * PRINTS).round() };
        }
    }
    /// They are, or are not, where the night wants them, and no gesture brings them there: they go by themselves.
    pub fn behind(&mut self, print: i64, away: bool) {
        self.swing(print, away, stove::ROUND);
        if self.p.who == Who::Inspector {
            self.tap = away;
            if away && !self.has(Kind::Kettle) {
                self.held.push(Held { kind: Kind::Kettle, side: 1, at: Mat4::IDENTITY });
            }
        }
    }
    /// The first print from `print` on at which there is a table in front of them again.
    pub fn back_at(&self, print: i64) -> i64 {
        let s = &self.swing;
        if self.away {
            print + (stove::HURRY * PRINTS) as i64
        } else if s.from > 0.0 {
            print.max(s.start + (s.prints * 0.85) as i64)
        } else {
            print
        }
    }
    /// How far round they are: 0 at the table, 1 with the back to it.
    pub fn round(&self) -> f32 {
        self.swing.at(self.print)
    }
    /// The kettle is not in anybody's hand.
    pub fn has(&self, kind: Kind) -> bool {
        self.held.iter().any(|h| h.kind == kind) || self.brought.iter().any(|b| b.0 == kind)
    }
    /// Something is in a hand, or not yet back where it belongs.
    pub fn holding(&self) -> bool {
        !self.held.is_empty() || !self.brought.is_empty()
    }
    /// How they sit now.
    fn seat(&self) -> Sit {
        if self.away { *self.sits.last().unwrap() } else { self.sits[self.sit] }
    }

    /// Start something. Returns its number.
    pub fn play(&mut self, print: i64, rank: Rank, score: Score) -> u64 {
        for p in &mut self.plays {
            let over = match rank {
                Rank::Answer => p.rank == Rank::Answer || p.rank == Rank::Idle,
                Rank::Deed => p.rank != Rank::Talk,
                _ => p.rank == rank || p.rank == Rank::Idle,
            };
            // Words go on under a gesture; only their hands stop.
            if over && p.gone.is_none() {
                p.gone = Some(print - 1);
            }
        }
        self.start(print, rank, score)
    }
    fn start(&mut self, print: i64, rank: Rank, score: Score) -> u64 {
        self.count += 1;
        self.plays.push(Play {
            id: self.count,
            score,
            rank,
            start: print,
            gone: None,
            hushed: None,
            ends: None,
            done: 0,
            held: 0,
        });
        self.count
    }
    /// Play a word of the night. If a hand holds something it is put down first. False if nobody knows the word.
    pub fn perform(&mut self, print: i64, word: &str, scene: &Scene) -> bool {
        self.waiting = None;
        let busy = self.put_away(print, false);
        let scene = Scene { who: self.p.who, pencil: self.pencil, ..*scene };
        if busy {
            // A look, a nod: nobody waits with that until the cup is back. Hands wait.
            match gesture(word, &scene) {
                Some(mut score) if score.empty_handed() => {
                    score.name = known(word).unwrap_or("");
                    for p in self.plays.iter_mut().filter(|p| p.rank != Rank::Talk && p.gone.is_none()) {
                        if p.score.empty_handed() {
                            p.gone = Some(print - 1);
                        } else {
                            p.hushed.get_or_insert(print - 1);
                        }
                    }
                    self.start(print, Rank::Deed, score);
                }
                _ => self.waiting = Some((word.to_string(), scene)),
            }
            return known(word).is_some();
        }
        let Some(mut score) = gesture(word, &scene) else { return false };
        score.name = known(word).unwrap_or("");
        // A cover or a page that the next thing does not need falls back by itself.
        for (k, x) in self.amounts.clone() {
            let used = score.things.iter().any(|t| matches!(t.1, Handling::Turn(q, ..) if q == k));
            if matches!(k, Kind::Folder | Kind::Page) && !used {
                self.changes.retain(|c| c.kind != k);
                self.changes.push(Change { kind: k, from: x, to: 0.0, start: print, prints: 5.0 });
            }
        }
        self.play(print, Rank::Deed, score);
        true
    }
    /// Make an end of what is in the hands. True while something still is.
    fn put_away(&mut self, print: i64, veiled: bool) -> bool {
        let cup = |k: Kind| matches!(k, Kind::CupHers | Kind::CupHis);
        let holding = self.held.iter().any(|h| h.kind != Kind::Sheet || self.brought.is_empty())
            || self.brought.iter().any(|b| cup(b.0));
        let mut busy = false;
        for p in self.plays.iter_mut().filter(|p| p.gone.is_none() && (!veiled || p.score.veiled)) {
            let Some(away) = p.score.away else {
                if veiled {
                    p.gone = Some(print - 1);
                }
                continue;
            };
            let t = p.t(print);
            if t < away {
                if holding {
                    // Straight on to where it is put down. What was still to come of it does not happen.
                    p.start = print - (away * PRINTS).round() as i64;
                    while p.done < p.score.things.len() && p.score.things[p.done].0 < away {
                        p.done += 1;
                    }
                } else {
                    p.gone = Some(print - 1);
                    continue;
                }
            }
            busy |= holding;
        }
        busy
    }
    /// What is held out is taken back.
    pub fn let_go(&mut self) {
        for p in &mut self.plays {
            p.held = PATIENCE;
        }
    }
    /// Somebody speaks to them, and they are only passing the time: that stops, and the face comes up.
    pub fn attend(&mut self, print: i64) {
        for p in self.plays.iter_mut().filter(|p| p.rank == Rank::Idle && p.gone.is_none()) {
            p.hushed.get_or_insert(print + 2);
            p.ends.get_or_insert(print + 4);
        }
    }
    /// They speak: the mouth is needed, and then the face and the hands. What they were doing has been on the page
    /// for a while, and comes to its end over the first words, or nobody sees who says them. Something in a hand is
    /// still put back where it was, with the face elsewhere already.
    pub fn speak_up(&mut self, print: i64) {
        self.put_away(print, true);
        self.waiting = None;
        let holding = self.holding();
        for p in self.plays.iter_mut().filter(|p| p.rank == Rank::Deed && p.gone.is_none()) {
            if p.score.things.iter().any(|t| matches!(t.1, Handling::Turned(..))) {
                continue;
            }
            // Whoever clicked ahead still sees what it was.
            let end = (print + 5).max(p.start + 11);
            p.hushed.get_or_insert(end - 1);
            p.ends.get_or_insert(if holding { EMPTY } else { end });
        }
    }
    /// Whatever is being done stops where it is, unless something would fall.
    pub fn pause(&mut self, print: i64) {
        let holding = !self.held.is_empty();
        for p in self.plays.iter_mut().filter(|p| p.rank != Rank::Talk && p.gone.is_none()) {
            if !(holding && !p.score.things.is_empty()) {
                p.gone = Some(print - 1);
            }
        }
        if !holding {
            self.waiting = None;
        }
    }
    /// Let go of everything of this kind.
    pub fn stop(&mut self, print: i64, rank: Rank) {
        for p in self.plays.iter_mut().filter(|p| p.rank == rank && p.gone.is_none()) {
            p.gone = Some(print - 1);
        }
    }
    pub fn busy(&self, rank: Rank) -> bool {
        self.plays.iter().any(|p| p.rank >= rank && p.gone.is_none())
    }
    /// This word is being played, or will be as soon as the hands are free.
    pub fn doing(&self, word: &str) -> bool {
        self.plays.iter().any(|p| p.gone.is_none() && p.score.name == word)
            || self.waiting.as_ref().is_some_and(|w| w.0 == word)
    }
    /// This word can be seen already.
    pub fn plays(&self, word: &str) -> bool {
        self.plays.iter().any(|p| p.gone.is_none() && p.score.name == word)
    }
    /// What is being played, for reports: rank and time.
    pub fn playing(&self) -> Vec<String> {
        let name = |p: &Play| {
            format!(
                "{}{:?} {:.2}{}",
                p.score.name,
                p.rank,
                p.t(self.print),
                if p.gone.is_some() { " gone" } else { "" }
            )
        };
        self.plays.iter().map(name).collect()
    }
    /// Both hands lie where they lie.
    pub fn at_rest(&self) -> bool {
        self.limbs.iter().all(|l| !l.moving())
    }
    pub fn scene(&mut self, lines: f32) -> Scene {
        let push = Push { stays: true, ..Push::default() };
        Scene { who: self.p.who, pencil: self.pencil, lines, push, number: None, take: self.dice.next() }
    }
    /// The face, in the room.
    pub fn face(&self) -> Vec3 {
        (self.p.spec.root * self.p.spec.skull(&self.pose)).transform_point3(vec3(0.0, -1.5, 7.0))
    }

    fn point(&self, at: At, w: &Wish) -> Vec3 {
        match at {
            At::Other => w.other,
            At::Past => w.other + vec3(0.0, 0.0, 15.0),
            At::You => room::YOU,
            At::Mouth => room::YOUR_MOUTH,
            At::Spot(p) => self.p.flip(p),
            At::Tape => room::tape_light(),
            At::Window => room::window(self.p.who),
            At::Paper => w.paper,
            At::Hands => {
                let busy = |s: usize| self.orders[s].is_some();
                let at = |s: usize| self.limbs[s].hand.at + self.limbs[s].hand.turn * vec3(0.0, 0.0, 7.0);
                let q = match (busy(0), busy(1)) {
                    (true, false) => at(0),
                    (false, true) => at(1),
                    _ => (at(0) + at(1)) * 0.5,
                };
                self.p.spec.root.transform_point3(q)
            }
            At::Nowhere => self.p.flip(vec3(-6.0, 1.0, 30.0)),
        }
    }
    /// The way the head turns to look somewhere: towards the other person, and down.
    fn aim(&self, g: &Gaze, w: &Wish, look: &Look) -> [f32; 2] {
        let mut p = look.pose(self.p.who, [0.0; 2], self.pose.arm);
        (p.yaw, p.pitch, p.roll) = (0.0, 0.0, 0.0);
        let b = self.p.spec.bearing(&p, self.point(g.at, w));
        let mut far = if self.p.who == Who::Inspector { -b[0] } else { b[0] };
        // Round by your side, whichever way is shorter: that is how the trunk goes too.
        let round = self.round();
        if round > 0.0 || self.swing.to > 0.0 {
            if round < 0.5 && far > 125.0 {
                far -= 360.0;
            } else if round >= 0.5 && far < -125.0 {
                far += 360.0;
            }
        }
        // What the eyes cannot do the head has to.
        let part = |x: f32, most: f32| (x * g.turn).clamp(x.min(0.0).max(x - most), x.max(0.0).min(x + most));
        let yaw = part(far, SIDE);
        [yaw.clamp(-62.0, 62.0), -part(b[1], HIGH).clamp(-24.0, 20.0)]
    }

    fn resting(&self) -> [Order; 2] {
        let s = self.seat();
        let n = if self.away { self.sits.len() } else { self.sit };
        let key = |i: usize, alone: bool| hash(0x517 + n as u64 * 8 + i as u64 * 2, alone as u64);
        std::array::from_fn(|i| Order { key: key(i, false), hold: s.hands[i], prints: None, pace: Pace::Soft })
    }

    /// What each hand is told, from the most important thing that has something to say to it.
    fn hands(&mut self, print: i64) -> ([Order; 2], Option<usize>) {
        let mut told: [Option<(u64, Order)>; 2] = [None, None];
        let mut back: [Option<f32>; 2] = [None, None];
        for (s, slot) in told.iter_mut().enumerate() {
            let mut best: Option<(Rank, u64)> = None;
            for p in self.plays.iter().filter(|p| p.gone.is_none()) {
                let t = p.t(print);
                let Some((i, c)) = p.score.hand_at(s, t) else { continue };
                if best.is_some_and(|b| b > (p.rank, p.id)) {
                    continue;
                }
                match c.to {
                    Some(hold) => {
                        best = Some((p.rank, p.id));
                        let prints = Some((c.over * PRINTS).round().max(1.0));
                        let key = hash(p.id, i as u64 * 2 + s as u64);
                        *slot = Some((p.id, Order { key, hold, prints, pace: c.pace }));
                    }
                    None => {
                        // Home, unless something under it still wants the hand.
                        back[s] = Some((c.over * PRINTS).round().max(1.0));
                    }
                }
            }
        }
        // Where they lie on each other the upper one leaves first and comes back last.
        let sit = self.seat();
        let mut orders = self.resting();
        for s in 0..2 {
            orders[s].prints = back[s];
        }
        if let Some(over) = sit.over {
            let under = 1 - over;
            let rest = [orders[0].key, orders[1].key];
            let lies = self.limbs[under].key == rest[under] && !self.limbs[under].moving();
            if told[under].is_some() || !lies {
                orders[over].hold = sit.alone[over];
                orders[over].key = hash(rest[over], 77);
            }
            // The one below waits until the weight is off it.
            if self.limbs[over].key == rest[over] && lies {
                told[under] = None;
            }
        }
        for s in 0..2 {
            if let Some((_, o)) = told[s] {
                orders[s] = o;
            }
        }
        self.orders = told;
        (orders, sit.over.filter(|o| orders[*o].key == self.resting()[*o].key))
    }

    /// One print. `print` counts from the beginning of the evening.
    pub fn step(&mut self, print: i64, w: &Wish) -> &Pose {
        self.print = print;
        let who = self.p.who;
        for p in self.plays.iter_mut().filter(|p| p.gone.is_none() && p.held < PATIENCE) {
            if p.score.holds.is_some_and(|h| p.t(print) > h) {
                p.start += 1;
                p.held += 1;
            }
        }
        let holding = self.holding();
        let over = |e: i64| e <= print || e == EMPTY && !holding;
        for p in self.plays.iter_mut().filter(|p| p.gone.is_none() && p.ends.is_some_and(over)) {
            p.gone = Some(print - 1);
        }
        self.plays.retain(|p| p.share(print) > 0.0 && p.t(print) < p.score.len + 0.5);
        // --- things change hands
        let mut todo = vec![];
        for p in self.plays.iter_mut() {
            let t = (print - p.start) as f32 / PRINTS;
            while p.done < p.score.things.len() && p.score.things[p.done].0 <= t + 1e-3 {
                if p.gone.is_none() {
                    todo.push(p.score.things[p.done].1);
                }
                p.done += 1;
            }
        }
        for h in todo {
            self.handle(print, h);
        }
        self.clear_up(print);
        if self.held.is_empty() {
            if let Some((word, scene)) = self.waiting.take() {
                self.perform(print, &word, &scene);
            }
        }
        // --- the body
        let still = self.plays.iter().any(|p| p.score.still.is_some_and(|(a, b)| p.t(print) >= a && p.t(print) <= b));
        if !still {
            // Fewer and longer breaths when calm.
            self.breath = (self.breath + (0.015 + 0.022 * w.alarm)).fract();
        }
        // Three drawings for a breath, each held: full, going out, and a long rest in which nothing moves. Both
        // people change theirs in the same prints, twice a second at most, so that there are pauses between.
        if print % 6 == 0 {
            self.air = match self.breath {
                b if b < 0.30 => 1.0,
                b if b < 0.45 => 0.45,
                _ => 0.0,
            };
        }
        let air = self.air;
        let mut want = w.base;
        // In steps, or a slow fright would draw every breath anew.
        let deep = (w.alarm * 4.0).round() / 4.0;
        want.breath += air * (0.75 + 0.35 * deep) - 0.3;
        for s in 0..2 {
            want.shoulder[s] += air * (0.5 + 0.9 * deep);
        }
        // While somebody speaks their face belongs to what they say. What is left of the night in it is in the way they
        // sit, or a kind word would come out of an angry face.
        let voice = self.plays.iter().filter(|p| p.rank == Rank::Talk);
        let voice = voice.map(|p| p.face(print) * (p.t(print) / 0.4).clamp(0.0, 1.0)).fold(0.0, f32::max);
        if voice > 0.0 {
            want = want.spoken(&mood(who, Mood::Patience), voice * 0.7);
        }
        for p in &self.plays {
            want = want.plus(&p.score.body_at(p.t(print)), p.face(print));
        }
        // --- the mouth
        if let Some(m) = w.mouth {
            // Four drawings of a mouth, as print makers would cut them: shut, a gap, open, wide. A voice opens
            // it less than an eye needs from across the room, and hers less than his: her words are narrow ones.
            let from = if who == Who::Inspector { [0.07, 0.13, 0.32] } else { [0.08, 0.20, 0.48] };
            let k = from.iter().filter(|x| m.open >= **x).count();
            let jaw = [0.0, 0.17, 0.38, 0.62][k];
            let round = m.round * [0.0, 1.0, 1.0, 0.5][k];
            want.jaw = want.jaw * 0.4 + jaw;
            want.wide += [0.0, 0.10, 0.22, 0.32][k] - round * 1.05;
            want.pout += round * 0.55;
            want.press = if k == 0 { want.press + 0.30 } else { want.press * 0.15 };
            want.upper_lip += [0.0, 0.10, 0.20, 0.30][k] * (1.0 - round);
            want.cheek += [0.0, 0.0, 0.05, 0.12][k];
        }
        // --- where they look. Eyes at once, the head a print later.
        let mut gaze = w.gaze;
        let mut top = None;
        for p in self.plays.iter().filter(|p| p.gone.is_none() && p.hushed.is_none_or(|h| h >= print)) {
            if let Some(g) = p.score.eyes_at(p.t(print)) {
                if top.is_none_or(|t| t < (p.score.fixed, p.rank, p.id)) {
                    top = Some((p.score.fixed, p.rank, p.id));
                    gaze = g;
                }
            }
        }
        let fixed = top.is_some_and(|t| t.0);
        // Who writes needs room between the belly and the paper.
        if self.pencil {
            want.lean[0] = want.lean[0].min(10.0);
        }
        // The body gets there first, then the head finds its way from it.
        let look = want.zip(&LEAST, f32::max).zip(&MOST, f32::min);
        let d = look.less(&self.look);
        // What is slow is drawn every other print, both people in the same ones: a drawing that differs by a hair cuts
        // every line anew and shows nothing.
        let mut most = 0.0f32;
        d.zip(&STEP, |d, s| (d / s).abs()).each(|_, x| most = most.max(x));
        let idle = self.plays.iter().all(|p| p.rank == Rank::Idle);
        if most >= 0.3 || print % 2 == 0 || w.mouth.is_some() || !idle {
            self.look = self.look.plus(&d.zip(&STEP, |d, s| d.clamp(-s, s)), 1.0);
        }
        let look = self.look.plus(&stove::BEHIND, self.round());
        // Only the eyes: the head stays with what it was looking at, and comes as much of the way as it takes for
        // them to meet yours.
        let mut goal = self.aim(&gaze, w, &look);
        if gaze.turn == 0.0 {
            let stay = self.aim(&w.gaze, w, &look);
            goal = std::array::from_fn(|i| stay[i] + (goal[i] - stay[i]).clamp(-22.0, 22.0));
        }
        if gaze != self.turn.to {
            let d = (goal[0] - self.head[0]).hypot(goal[1] - self.head[1]);
            // A big turn of the eyes takes a blink with it.
            if d > 24.0 && !still && self.blink.is_none() {
                self.blink = Some(print);
            }
            let slow = if fixed {
                0.62
            } else if w.alarm > 0.5 {
                0.8
            } else {
                1.0
            };
            self.turn =
                Turn { to: gaze, from: self.head, start: print, prints: ((2.5 + d / 11.0) * slow).round().max(2.0) };
        }
        let u = (print - self.turn.start) as f32 / self.turn.prints;
        let head = if u < 1.0 {
            let e = curve(Pace::Soft, u * 0.75 + 0.25 * u * (2.0 - u));
            std::array::from_fn(|i| self.turn.from[i] + (goal[i] - self.turn.from[i]) * e)
        } else {
            // Settled. Small changes are for the eyes alone.
            let mut h = self.head;
            for i in 0..2 {
                let d: f32 = goal[i] - h[i];
                if d.abs() > 3.5 {
                    h[i] += (d - 3.0 * d.signum()).clamp(-6.0, 6.0);
                }
            }
            h
        };
        for i in 0..2 {
            let most = [15.0, 11.0][i];
            self.head[i] += (head[i] - self.head[i]).clamp(-most, most);
        }
        let mut face = look;
        face.yaw += self.head[0];
        // A head that is bowed any further is only hair.
        // And who speaks lets the mouth be seen.
        let bow = if who == Who::Inspector { [17.0, 8.0] } else { [23.0, 10.0] }[w.mouth.is_some() as usize];
        self.bow += (bow - self.bow).clamp(-2.5, 2.5);
        let bow = self.bow;
        face.pitch = (face.pitch + self.head[1]).clamp(-22.0, bow);
        face.roll -= self.head[0] * 0.07;
        // --- blinks
        if print >= self.next_blink && self.blink.is_none() && !still {
            self.blink = Some(print);
        }
        if let Some(b) = self.blink {
            // One drawing with the eyes shut, held for two prints.
            for s in 0..2 {
                face.lid[s] = -0.5;
                face.lower[s] *= 1.15;
            }
            if print > b {
                self.blink = None;
                let calm = 1.0 - w.alarm.clamp(0.0, 1.0);
                let wait = self.dice.within(0.9 + 2.1 * calm, 2.4 + 4.2 * calm);
                // Now and then two in a row.
                let wait = if self.dice.chance(0.12 + 0.2 * w.alarm) { 0.35 } else { wait };
                self.next_blink = print + (wait * PRINTS) as i64;
            }
        }
        if still {
            self.next_blink = self.next_blink.max(print + 4);
        }
        // Lids follow the eyes down.
        let mut pose = face.pose(who, [0.0; 2], self.pose.arm);
        let b = self.p.spec.bearing(&pose, self.point(gaze.at, w));
        pose.gaze = [b[0].clamp(-21.0, 21.0), b[1].clamp(-20.0, 20.0)];
        // Eyes rest on something. They do not follow every breath.
        let was = self.pose.gaze;
        if (pose.gaze[0] - was[0]).abs() < 1.8 && (pose.gaze[1] - was[1]).abs() < 1.8 {
            pose.gaze = was;
        }
        let low = (-pose.gaze[1] / 20.0).max(0.0) * 0.22;
        for s in 0..2 {
            pose.lid[s] = (pose.lid[s] - low).max(-0.55);
        }
        // --- the hands
        let (mut orders, laid) = self.hands(print);
        let shake = self.plays.iter().map(|p| p.score.shake * p.share(print)).fold(0.0, f32::max);
        if shake > 0.0 {
            for (s, o) in orders.iter_mut().enumerate() {
                let d =
                    |k: i64| ((hash(print as u64 / 2 * 2 + s as u64, k as u64) >> 40) as f32 / 8388608.0 - 1.0) * shake;
                if o.hold.on == On::Room || o.hold.on == On::Chest {
                    o.hold.at += vec3(d(1), d(2).abs() * 0.5, d(3));
                }
            }
        }
        // A cup is in the way unless it is what they want.
        let wants = self
            .plays
            .iter()
            .filter(|p| p.gone.is_none())
            .flat_map(|p| p.score.things.iter())
            .any(|t| matches!(t.1, Handling::Take(Kind::CupHers | Kind::CupHis | Kind::Kettle, _)));
        let mut solid = Solid::new(&self.p, &pose);
        if !wants {
            solid = solid.with_cups(None);
        }
        step(&self.p, &solid, &pose, &mut self.limbs, &orders, laid, print);
        for s in 0..2 {
            self.told[s] = orders[s].key;
            let l = &self.limbs[s];
            let shoulder = self.p.spec.shoulder_at(&pose, own(who, s));
            let mut arm = self.p.arm(&l.hand, l.elbow.unwrap_or(shoulder) - shoulder);
            // An elbow that has hardly moved has not moved, or the sleeve is never still.
            let was = self.pose.arm[own(who, s)].pole;
            if (arm.pole - was).length() < 0.3 {
                arm.pole = was;
            }
            // The last hair of a hand's way waits for the next print but one.
            let was = &self.pose.arm[own(who, s)];
            let near = |a: Vec3, b: Vec3, d: f32| (a - b).length() < d;
            if print % 2 != 0
                && near(arm.wrist, was.wrist, 0.12)
                && near(arm.fingers, was.fingers, 0.03)
                && near(arm.back, was.back, 0.03)
                && near(arm.pole, was.pole, 0.6)
            {
                arm = *was;
            }
            pose.arm[own(who, s)] = arm;
        }
        self.pose = pose;
        &self.pose
    }

    pub fn limb(&self, side: usize) -> &Limb {
        &self.limbs[side]
    }

    /// From a hand's own space to the room, as it is drawn.
    pub fn hand_mat(&self, side: usize) -> Mat4 {
        self.p.spec.root * self.p.spec.hand_mat(&self.pose, own(self.p.who, side))
    }
    /// Tip and end of the pencil in her far hand.
    pub fn pencil_line(&self) -> (Vec3, Vec3) {
        let m = self.hand_mat(0);
        let b = hand::bones(&self.p.spec.hand, &self.limbs[0].hand.pose);
        let (a, t, k) = hand::grip_points(&self.p.spec.hand, &b);
        let c = (a + t) * 0.5;
        let d = (k - c).normalize();
        (m.transform_point3(c - d * 4.1), m.transform_point3(c + d * 12.5))
    }
    /// The skull, in the room.
    pub fn skull(&self) -> Mat4 {
        self.p.spec.root * self.p.spec.skull(&self.pose)
    }

    fn whole(&self, k: Kind) -> Mat4 {
        self.brought
            .iter()
            .find(|b| b.0 == k)
            .map(|b| b.1)
            .unwrap_or_else(|| if k == Kind::Glasses { self.skull() } else { home(k) })
    }
    fn handle(&mut self, print: i64, h: Handling) {
        match h {
            Handling::Take(Kind::Pencil, _) => self.pencil = true,
            Handling::Leave(Kind::Pencil) => self.pencil = false,
            Handling::Take(kind, side) => {
                let at = match kind {
                    // Whatever comes out of a pocket is where the fingers are.
                    Kind::Bread => {
                        let c = contact(&self.p.spec.hand, &self.limbs[side].hand.pose, By::Pinch);
                        Mat4::from_translation(c + vec3(0.0, -0.8, 1.6))
                    }
                    _ => self.hand_mat(side).inverse() * self.whole(kind),
                };
                self.held.retain(|h| h.kind != kind);
                self.held.push(Held { kind, side, at });
            }
            Handling::Leave(kind) => {
                if let Some(h) = self.held.iter().find(|h| h.kind == kind).cloned() {
                    let m = self.carried(&h);
                    self.held.retain(|h| h.kind != kind);
                    self.brought.retain(|b| b.0 != kind);
                    // A sheet stays where it was put, and so does a cup that was moved; what has a place of its
                    // own and is as good as there goes back to it.
                    let cup = matches!(kind, Kind::CupHers | Kind::CupHis);
                    let off = m.w_axis.truncate() - home(kind).w_axis.truncate();
                    if kind == Kind::Sheet {
                        self.bring(kind, m);
                    } else if cup && off.length() > 2.5 {
                        let (_, q, at) = m.to_scale_rotation_translation();
                        let turn = Mat4::from_rotation_y(q.to_euler(glam::EulerRot::YXZ).0);
                        self.bring(kind, Mat4::from_translation(at * vec3(1.0, 0.0, 1.0)) * turn);
                    }
                }
            }
            Handling::Bring(kind, at) => {
                self.held.retain(|h| h.kind != kind);
                self.bring(kind, Mat4::from_translation(self.p.flip(Vec3::from(at))));
            }
            Handling::Gone(kind) => {
                self.held.retain(|h| h.kind != kind);
                self.brought.retain(|b| b.0 != kind);
                self.amounts.retain(|b| b.0 != kind);
            }
            Handling::Turned(away, over) => self.swing(print, away, over),
            Handling::Tap(on) => self.tap = on,
            Handling::Turn(kind, to, over) => {
                let from = self.amount(kind);
                self.changes.retain(|c| c.kind != kind);
                self.changes.push(Change { kind, from, to, start: print, prints: (over * PRINTS).max(1.0) });
            }
        }
    }
    /// Something in a hand, in the room.
    fn carried(&self, h: &Held) -> Mat4 {
        let m = self.hand_mat(h.side);
        let touch = |by: By| m.transform_point3(contact(&self.p.spec.hand, &self.limbs[h.side].hand.pose, by));
        if h.kind == Kind::Kettle {
            // It hangs from the hand by a handle that turns in it. It tips when it is tipped.
            let at = touch(BAIL);
            // Away from the stove it turns with whoever carries it, or the handle would be across the fingers.
            let k = self.round() * ((at - room::KETTLE).length() / 14.0).clamp(0.0, 1.0);
            let turn = Mat4::from_rotation_y(-1.4 * k);
            let still = room::kettle(self.p.who, at, self.amount(h.kind));
            return Mat4::from_translation(at) * turn * Mat4::from_translation(-at) * still;
        }
        if h.kind != Kind::Sheet {
            return m * h.at;
        }
        // A sheet lies flat under fingertips and hangs from them when they lift it.
        let tips = touch(By::Tips);
        let f = m.transform_vector3(Vec3::Z);
        let up = tips.y - room::floor(tips);
        let hang = ((up - 1.2) / 6.0).clamp(0.0, 1.0) * 1.0;
        Mat4::from_translation(vec3(tips.x, tips.y - 0.35, tips.z))
            * Mat4::from_rotation_y((-f.z).atan2(f.x))
            * Mat4::from_rotation_z(-hang)
            * Mat4::from_translation(vec3(3.0, 0.0, 0.0))
    }
    fn bring(&mut self, kind: Kind, m: Mat4) {
        self.brought.retain(|b| b.0 != kind);
        self.brought.push((kind, m));
    }
    fn amount(&self, k: Kind) -> f32 {
        self.amounts.iter().find(|a| a.0 == k).map(|a| a.1).unwrap_or(0.0)
    }
    /// Amounts that are on their way, and things dropped by a gesture that was cut short.
    fn clear_up(&mut self, print: i64) {
        for c in std::mem::take(&mut self.changes) {
            let u = (print - c.start) as f32 / c.prints;
            let x = c.from + (c.to - c.from) * curve(Pace::Soft, u);
            self.amounts.retain(|a| a.0 != c.kind);
            if u < 1.0 || c.to != 0.0 {
                self.amounts.push((c.kind, x));
            }
            if u < 1.0 {
                self.changes.push(c);
            }
        }
        if !self.plays.iter().any(|p| p.gone.is_none() && !p.score.things.is_empty()) {
            // With the back turned the kettle stays in the hand.
            let away = self.away;
            self.held.retain(|h| away && h.kind == Kind::Kettle);
            self.brought.clear();
            for (k, x) in self.amounts.clone() {
                if x != 0.0 && !self.changes.iter().any(|c| c.kind == k) {
                    self.changes.push(Change { kind: k, from: x, to: 0.0, start: print, prints: 5.0 });
                }
            }
        }
    }
    /// Everything this person has moved from its place.
    pub fn things(&self) -> Vec<Thing> {
        let mut v = vec![];
        if self.p.who == Who::Inspector {
            let at = if self.pencil {
                let (a, b) = self.pencil_line();
                pencil_between(a, b)
            } else {
                home(Kind::Pencil)
            };
            v.push(Thing { kind: Kind::Pencil, at, amount: self.pencil as u8 as f32 });
        }
        for h in &self.held {
            v.push(Thing { kind: h.kind, at: self.carried(h), amount: self.amount(h.kind) });
        }
        for (k, m) in &self.brought {
            if !v.iter().any(|t| t.kind == *k) {
                v.push(Thing { kind: *k, at: *m, amount: self.amount(*k) });
            }
        }
        for (k, x) in &self.amounts {
            if !v.iter().any(|t| t.kind == *k) {
                v.push(Thing { kind: *k, at: home(*k), amount: *x });
            }
        }
        v
    }
}

/// A way to sit with the fingers closed on what they lie on.
fn settled(p: &Person, s: &Sit, pose: &Pose) -> Sit {
    let mut out = *s;
    let lower = |h: &mut Hold, side: usize, other: Option<&Hold>, arch: f32| {
        if h.by != By::Wrist {
            return;
        }
        let mut hand = p.resolve(h, side, pose);
        // The palm decides how high it lies. The fingers find their own way down.
        let palm = &p.sticks(&hand, side)[..4];
        let low = palm.iter().map(|s| (p.above(s.a) - s.ra).min(p.above(s.b) - s.rb)).fold(99.0, f32::min);
        if low < 0.0 {
            h.at.y -= low;
            hand.at.y -= low;
        }
        let other = other.map(|o| p.resolve(o, 1 - side, pose));
        h.pose = p.settle(&hand, side, other.as_ref(), arch);
    };
    for i in 0..2 {
        lower(&mut out.alone[i], i, None, s.arch[i]);
    }
    let first = s.over.map(|o| 1 - o).unwrap_or(0);
    lower(&mut out.hands[first], first, None, s.arch[first]);
    let under = out.hands[first];
    lower(&mut out.hands[1 - first], 1 - first, s.over.is_some().then_some(&under), s.arch[1 - first]);
    out
}
