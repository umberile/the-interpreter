//! The night, acted. Give it the night, which moment is being shown and for how long already, and the time;
//! it gives back both people and the few things in the room that change.
//!
//! Everything is made print by print, `actor::PRINTS` in a second. Between two prints nothing changes, and
//! the same night shown in the same way moves in the same way.

use crate::actor::{Actor, PRINTS, Rank, Wish};
use crate::dice::Dice;
use crate::exactly::{also, exactly};
use crate::gestures::{self, Scene, gesture};
use crate::idle;
use crate::laid::{self, Laid, Push};
use crate::look::{Look, Mood, mood};
use crate::rest::{Rest, heart};
use crate::room;
use crate::score::{At, Gaze, Pace, Score};
use crate::stove;
use crate::talk::{self, Plan, Speech};
use crate::things::{Handling, Kind, Thing};
use glam::{Mat4, Quat, Vec3, vec3};
use interp_sim::*;
use interp_stage::View;
use interp_stage::chr::Pose;
use interp_stage::table;

const Z: Look = Look::ZERO;
/// Who sits where in every pair of this file, as in `interp_stage::cast`.
const BOTH: [Who; 2] = [Who::Prisoner, Who::Inspector];
fn seat(w: Who) -> Option<usize> {
    BOTH.iter().position(|b| *b == w)
}

/// What the screen is showing.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub night: &'a Night,
    /// Which of `night.moments` is on; all of them are over when it is their number, and then it is either the
    /// player's turn or the end.
    pub moment: usize,
    /// Seconds since it began.
    pub since: f32,
    /// What it sounds like, if it is spoken. Without it the time comes from the length of the words.
    pub speech: Option<Speech<'a>>,
}

/// One picture.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Prisoner, inspector.
    pub pose: [Pose; 2],
    /// What is in somebody's hand or not where it always is. Everything else is at `things::home`.
    pub things: Vec<Thing>,
    pub tape: bool,
    /// Minutes for the clock on the wall, as in `Moment::clock`.
    pub clock: f32,
    /// How far the reels have turned, in radians.
    pub reel: f32,
    /// What the night has brought to the table, wherever it lies or is on its way.
    pub laid: Vec<(interp_stage::Thing, Mat4)>,
    /// The water runs at the tap behind her.
    pub water: bool,
    /// The kettle stands on the stove: it is not in her hand.
    pub on_stove: bool,
    /// The lamp on the water tower is lit.
    pub tower: bool,
    /// How hot the kettle is, 0 to 1, and where its line of steam is in its wandering.
    pub steam: f32,
    pub drift: f32,
    /// The ink on the chin.
    pub ink: bool,
    /// Lines written on the pad. `room::pad_at` says where the last one ends.
    pub lines: f32,
    /// The number of this print, and whether anything in it is different from the one before.
    pub print: i64,
    pub changed: bool,
}

/// Once a mind remembers this, the ink is gone.
pub const INK_GONE: &str = "ink_gone";

/// One of the two, and what they are about to do.
struct Part {
    actor: Actor,
    rest: Rest,
    dice: Dice,
    /// Where the eyes go during this moment, and from when.
    looks: Vec<(f32, Gaze)>,
    /// They do not believe you, from this print on, this much, and for so many prints their eyes stay on you.
    doubt: Option<(i64, f32, i64)>,
    /// Until this print they do not take their eyes off you.
    held: i64,
    /// Until this print nothing else is begun: what they think of what you said has to be seen first.
    free: i64,
    /// What they do after that.
    next: Option<(i64, String, Scene)>,
    /// They speak by then. It is from the moment before, and nobody waits with their words until it is done.
    late: bool,
    /// What will show on them soon.
    due: Vec<(i64, Score)>,
    /// Small signs that somebody is listening, for as long as the line lasts.
    heed: Vec<(i64, Score)>,
    next_idle: i64,
    last_idle: usize,
    next_sit: i64,
    top: Mood,
    /// Laughing or crying goes on after the words.
    line: Option<Plan>,
    shut: f32,
}

impl Part {
    /// The first print at which something new may begin.
    fn ready(&self, print: i64) -> i64 {
        let after = self.doubt.map(|d| d.0.min(print + AFTER) + BEAT).unwrap_or(i64::MIN);
        print.max(self.free).max(after).max(self.actor.back_at(print))
    }
}

/// Something on its way across the table.
#[derive(Clone, Copy)]
struct Sliding {
    start: i64,
    /// Since when a hand has it, and where that was: his comes out of a pocket, hers from under the folder.
    seen: Option<(i64, Mat4)>,
    push: Push,
}
/// How long somebody who doubts you does nothing else, in prints: long enough for a head to come round and be seen.
const BEAT: i64 = 14;
/// Two people who doubt you do not do it like one: the one you did not speak to is that many prints behind.
const AFTER: i64 = 5;
/// How long it is on its way, in prints, once it can be seen.
const SLIDE: f32 = 13.0;
/// A line being written.
#[derive(Clone, Copy)]
struct Writing {
    from: f32,
    to: f32,
    start: i64,
    /// How long after its word has begun.
    after: i64,
    prints: f32,
}

pub struct Acting {
    seed: u64,
    parts: Option<[Part; 2]>,
    /// The moment being acted, whether that is a wait for the player, and the time it began. The first thing
    /// after a wait has the number the wait had.
    moment: usize,
    waiting: bool,
    begun: f64,
    print: i64,
    sliding: [Option<Sliding>; 2],
    /// Who has their back to the table in this moment, as the night has it.
    gone: [bool; 2],
    laid: Laid,
    writing: Option<Writing>,
    lines: f32,
    /// How long the words of this moment take.
    seconds: f32,
    tape: (bool, i64),
    reel: f32,
    frame: Option<Frame>,
    /// For `view`: its own clock, and what it was asked for the last time.
    clock: f64,
    asked: Option<Asked>,
    view: Option<View>,
}
/// What was on when somebody looked last.
struct Asked {
    moment: usize,
    waiting: bool,
    since: f32,
    /// The newest moment that had begun, to know the night by.
    seen: Option<(usize, Moment)>,
}
/// Somebody who clicks goes through this many moments at once at most. More is another place in the night, and
/// nobody has to act what was between.
const LEAP: usize = 16;

fn mix(a: u64, b: u64) -> u64 {
    Dice::new(a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15)).next() as u64
}
fn look(at: At, turn: f32) -> Gaze {
    Gaze { at, turn }
}
fn prints(s: f32) -> i64 {
    (s * PRINTS).round() as i64
}

/// How long your own words take: unheard, only as long as it takes to see that they were said.
fn told_in(all: &[&Live], speech: Option<&Speech>) -> f32 {
    let beats: u32 = all.iter().map(|p| p.beats).sum();
    speech.map(|s| s.seconds).filter(|s| *s > 0.0).unwrap_or(0.5 + beats as f32 * 0.03)
}

/// What somebody does in this moment, by the word that is played for it, and what the other one does meanwhile.
pub fn deed(night: &Night, e: &Event) -> Option<(Who, &'static str)> {
    let Event::Did { beat, who, text } = e else { return None };
    let does = &night.script().beats[*beat].does;
    exactly(*who, does, text).or_else(|| gestures::known(does)).map(|w| (*who, w))
}
/// Whatever is written in this moment, and by which word.
fn penned(night: &Night, e: &Event) -> Option<&'static str> {
    let Event::Did { who, text, .. } = e else { return None };
    match (who, also(*who, text)) {
        (Who::Prisoner, Some((_, w))) => Some(w),
        _ => deed(night, e).filter(|d| d.0 == Who::Inspector).map(|d| d.1),
    }
}
/// What is on the pad after a word, and from when to when in it that is written. Nothing for words without ink.
fn ink(seed: u64, moment: usize, word: &str, lines: f32, pencil: bool) -> Option<(f32, f32, f32)> {
    let take = mix(seed, moment as u64) as u32;
    let s = Scene { who: Who::Inspector, pencil, lines, push: Push::default(), number: None, take };
    let g = gesture(word, &s).filter(|g| g.ink.1 > 0.0)?;
    let to = g.things.iter().find_map(|t| match t.1 {
        Handling::Turn(Kind::Pencil, x, _) => Some(x),
        _ => None,
    })?;
    Some((to, g.ink.0, g.ink.1))
}

impl Acting {
    pub fn new(seed: u64) -> Acting {
        Acting {
            seed,
            parts: None,
            moment: 0,
            waiting: false,
            begun: 0.0,
            print: 0,
            sliding: [None; 2],
            gone: [false; 2],
            laid: Laid::default(),
            writing: None,
            lines: 0.0,
            seconds: 0.0,
            tape: (false, 0),
            reel: 0.4,
            frame: None,
            clock: 0.0,
            asked: None,
            view: None,
        }
    }

    /// **The way in.** What the stage prints while `now` is on the screen: `stage.ask(acting.view(&now))`.
    ///
    /// Ask as often as you like, about twelve times a second or at every refresh. Between two prints the same comes
    /// back, and the stage prints nothing for that. Time is `now.since` and nothing else:
    /// - it stands still, and so do they: that is a pause;
    /// - it runs on, or the next moment begins, and they go on. What was clicked away still leaves its mark;
    /// - it goes back, or leaps, or belongs to another night: they sit there as they would at that place, with
    ///   everything on the table that has been put there. The same place always opens with the same picture.
    pub fn view(&mut self, now: &Now) -> &View {
        let night = now.night;
        let over = night.moments.len();
        let since = if now.since.is_finite() { now.since.max(0.0) } else { 0.0 };
        let now = Now { moment: now.moment.min(over), since, ..*now };
        let waiting = now.moment == over;
        let go = self.asked.as_ref().and_then(|l| {
            let known = l.seen.as_ref().is_none_or(|(i, m)| night.moments.get(*i) == Some(m));
            let on = (l.moment..=l.moment + LEAP).contains(&now.moment);
            // The first thing after a wait has the number the wait had.
            let same = l.moment == now.moment && l.waiting == waiting;
            match (known && on, same) {
                (true, true) => (since >= l.since - 1e-3).then_some((since - l.since).max(0.0)),
                (true, false) => Some(since),
                _ => None,
            }
        });
        if let Some(dt) = go {
            self.clock += dt as f64;
        } else {
            (self.parts, self.view) = (None, None);
            (self.reel, self.clock) = (0.4, since as f64);
        }
        let seen = over.checked_sub(1).map(|n| n.min(now.moment)).map(|n| (n, night.moments[n].clone()));
        self.asked = Some(Asked { moment: now.moment, waiting, since, seen });
        let was = self.frame.as_ref().map(|f| f.print);
        let clock = self.clock;
        self.at(&now, clock);
        let f = self.frame.as_ref().unwrap();
        if self.view.is_none() || was != Some(f.print) {
            self.view = Some(crate::view::view(f));
        }
        self.view.as_ref().unwrap()
    }
    /// What `view` was made from, for whoever wants to know more than the stage.
    pub fn last(&self) -> Option<&Frame> {
        self.frame.as_ref()
    }

    /// The same with a clock of your own: the picture at `time` seconds from any beginning, never backwards.
    pub fn at(&mut self, now: &Now, time: f64) -> &Frame {
        let print = (time * PRINTS as f64 + 1e-6).floor() as i64;
        let begun = time - now.since as f64;
        let new = self.parts.is_none() || self.moment > now.moment;
        if new {
            self.enter(now, print, begun);
        }
        // After an absence nobody has to catch up on every print of it.
        if print - self.print > 6 {
            self.print = print - 3;
        }
        while self.print < print {
            self.print += 1;
            // A moment begins on the first print after it began.
            let start = (begun * PRINTS as f64 - 1e-6).ceil() as i64;
            let here = (self.moment, self.waiting) == (now.moment, now.moment >= now.night.moments.len());
            if !here && (self.print >= start || self.print == print) {
                self.turn_to(now, begun);
            }
            self.step(now);
        }
        self.frame.as_ref().unwrap()
    }
    /// Who is showing at this moment that they do not believe what you made of it: the one on the left, the one
    /// on the right. Nothing else is begun by them until that has been seen.
    pub fn doubting(&self) -> [bool; 2] {
        self.parts.as_ref().map(|p| [0, 1].map(|k| self.print < p[k].free)).unwrap_or_default()
    }
    /// Who is saying something in this print: the one on the left, the one on the right.
    pub fn speaking(&self) -> [bool; 2] {
        let t = (self.print as f64 / PRINTS as f64 - self.begun) as f32;
        let on = |p: &Part| p.line.as_ref().is_some_and(|l| t < l.seconds);
        self.parts.as_ref().map(|p| [on(&p[0]), on(&p[1])]).unwrap_or_default()
    }
    /// The water runs. It begins when her hand opens the tap and ends when she closes it, and it runs on for as long
    /// as she stands there: also in a night that is opened there, from the first picture on.
    pub fn water(&self) -> bool {
        self.frame.as_ref().is_some_and(|f| f.water)
    }
    /// The kettle stands on the stove. It is false from the moment in which she lifts it until she puts it down: that
    /// is the moment in which iron meets iron.
    pub fn on_stove(&self) -> bool {
        self.frame.as_ref().is_none_or(|f| f.on_stove)
    }
    pub fn actors(&self) -> Option<[&Actor; 2]> {
        self.parts.as_ref().map(|p| [&p[0].actor, &p[1].actor])
    }

    /// Open the door on whatever is going on: a new night, or one that was saved.
    fn enter(&mut self, now: &Now, print: i64, begun: f64) {
        let night = now.night;
        self.print = print - 1;
        self.lines = 0.0;
        for (i, m) in night.moments.iter().enumerate().take(now.moment) {
            if let Some(l) = penned(night, &m.what).and_then(|w| ink(self.seed, i, w, self.lines, true)) {
                self.lines = l.0;
            }
        }
        self.tape = (night.moments.get(now.moment).map(|m| m.taped).unwrap_or(night.tape), i64::MIN / 2);
        (self.sliding, self.writing) = ([None; 2], None);
        self.laid = Laid::before(night, now.moment);
        self.gone = now.moment.checked_sub(1).map(|i| gone(night, i)).unwrap_or_default();
        let behind = self.gone;
        let seed = self.seed;
        self.parts = Some(std::array::from_fn(|k| {
            let who = BOTH[k];
            let mut dice = Dice::new(mix(seed, 100 + k as u64 + now.moment as u64 * 7));
            let rest = Rest::new(who, heart(night.mind(who), who, now.moment as u32));
            let sit = if now.moment == 0 { k } else { dice.weighted(&rest.heart.sits(who)) };
            let w = Wish {
                base: rest.look,
                gaze: look(At::Other, 0.8),
                mouth: None,
                alarm: rest.alarm(),
                other: Vec3::new(if k == 0 { 20.0 } else { -20.0 }, 28.0, 0.0),
                paper: room::pad_at(self.lines),
            };
            let mut actor = Actor::new(who, dice.next() as u64, sit, &w);
            if behind[k] {
                actor = actor.turned_away(print - 1, &Wish { gaze: look(stove::work(who), 0.95), ..w });
            }
            actor.print = print - 1;
            Part {
                top: rest.heart.top(),
                rest,
                looks: vec![(0.0, look(At::Other, 0.8))],
                doubt: None,
                held: i64::MIN,
                free: i64::MIN,
                next: None,
                late: false,
                due: vec![],
                heed: vec![],
                next_idle: print + 20 + dice.below(50) as i64,
                last_idle: usize::MAX,
                next_sit: print + 300 + dice.below(400) as i64,
                dice,
                actor,
                line: None,
                shut: 0.0,
            }
        }));
        self.moment = now.moment;
        self.begun = begun;
        self.begin(now, now.moment, false);
    }

    /// Everything up to the moment that is on now. What was clicked away still leaves its mark.
    fn turn_to(&mut self, now: &Now, begun: f64) {
        let from = if self.waiting { self.moment } else { self.moment + 1 };
        self.begun = begun;
        for i in from..=now.moment {
            self.moment = i;
            self.begin(now, i, i < now.moment);
        }
    }

    /// What the gesture of moment `i` has to know. Who it is and what they hold, they know themselves.
    fn scene(&self, night: &Night, i: usize) -> Scene {
        let number = match night.moments.get(i).map(|m| &m.what) {
            Some(Event::Did { text, .. }) => laid::number(text),
            _ => None,
        };
        let take = mix(self.seed, i as u64) as u32;
        Scene { who: Who::Inspector, pencil: false, lines: self.lines, push: Push::default(), number, take }
    }
    /// The page fills while this word is played from print `start` on.
    fn pen(&mut self, p: &Part, i: usize, word: &str, start: i64) {
        let from = self.lines;
        if let Some((to, at, over)) = ink(self.seed, i, word, from, p.actor.pencil) {
            let start = start + prints(at);
            self.writing = Some(Writing { from, to, start, after: prints(at), prints: over * PRINTS });
            self.lines = to;
        }
    }
    /// The pencil stops, because its owner speaks.
    fn lay_off(&mut self, print: i64) {
        if let Some(w) = &mut self.writing {
            w.prints = w.prints.min((print + 4 - w.start).max(2) as f32);
        }
    }
    /// Something is pushed over the table. Whoever does it may have something else to do before that.
    fn slide(&mut self, parts: &mut [Part; 2], k: usize, push: Push, scene: Scene, past: bool) {
        self.laid.done(&push);
        if !past {
            let start = self.does(parts, k, "slide", &Scene { push, ..scene });
            if push.stays {
                self.sliding[k] = Some(Sliding { start, seen: None, push });
            }
        }
    }

    /// The first print of a moment. `past` if it was over before anybody could see it.
    fn begin(&mut self, now: &Now, i: usize, past: bool) {
        let night = now.night;
        let print = self.print;
        let speech = if past { None } else { now.speech };
        self.waiting = i >= night.moments.len();
        let mut parts = self.parts.take().unwrap();
        // The words before are over, whether or not they were finished.
        let first = parts.iter().filter_map(|p| p.doubt).map(|d| d.0).min();
        for p in &mut parts {
            if p.line.take().is_some() {
                p.actor.stop(print, Rank::Talk);
            }
            p.heed.clear();
            // What was still to come from the moment before comes now.
            for d in &mut p.due {
                d.0 = d.0.min(print + 1);
            }
            if let Some(d) = &mut p.doubt {
                let behind = first.filter(|f| *f < d.0).map_or(0, |_| AFTER);
                d.0 = d.0.min(print + behind);
            }
        }
        self.seconds = 0.0;
        let was = std::mem::replace(&mut self.gone, gone(night, i));
        let mut did = [false; 2];
        let push = if self.waiting { None } else { self.laid.push(night, i) };
        match night.moments.get(i).map(|m| &m.what) {
            Some(Event::Said { by, to, pieces, line }) => {
                let all: Vec<&Live> = pieces.iter().collect();
                self.seconds = speech.map(|s| s.seconds).filter(|s| *s > 0.0).unwrap_or_else(|| talk::silent(&all));
                let Some(k) = seat(*by) else {
                    self.parts = Some(parts);
                    return;
                };
                parts[k].actor.let_go();
                if !past {
                    let accuses = night.script().lines[*line].accuses;
                    self.say(night, &mut parts, k, &all, *to, speech.as_ref(), accuses);
                }
                if let Some((_, push)) = push {
                    self.slide(&mut parts, k, push, self.scene(night, i), past);
                }
            }
            Some(Event::Told { of, to, pieces, .. }) => {
                let all: Vec<&Live> = pieces.iter().collect();
                self.seconds = told_in(&all, speech.as_ref());
                self.told(night, &mut parts, i, *of, *to, &all, past);
            }
            Some(Event::Voice { of, to, words }) => {
                self.seconds = told_in(&[words], speech.as_ref());
                self.told(night, &mut parts, i, *of, *to, &[words], past);
            }
            Some(Event::Did { who, text, .. }) => {
                let mut word = deed(night, &night.moments[i].what).map(|d| d.1).unwrap_or_default().to_string();
                if let Some(k) = seat(*who).filter(|k| was[*k] != self.gone[*k]) {
                    word = if self.gone[k] { "goes" } else { "back" }.into();
                    did[k] = true;
                }
                let after = night.moments[i + 1..now.moment.min(night.moments.len()).max(i + 1)].iter();
                // Of several things clicked away only the last one is still played.
                let late = past && after.clone().any(|m| matches!(&m.what, Event::Did { who: w, .. } if w == who));
                if let Some(k) = seat(*who) {
                    let scene = self.scene(night, i);
                    if *who == Who::Inspector {
                        let start = parts[k].ready(print);
                        self.pen(&parts[k], i, &word, start);
                    }
                    if word == "slide" {
                        // Without one it is what is shown next.
                        if let Some((_, push)) = push {
                            self.slide(&mut parts, k, push, scene, late || past && push.stays);
                        }
                    } else if !late && !word.is_empty() {
                        self.does(&mut parts, k, &word, &scene);
                    }
                    // Some sentences say what the other one does as well.
                    if let Some((after, word)) = also(*who, text) {
                        let start = parts[1 - k].ready(print).max(print + prints(after));
                        if BOTH[1 - k] == Who::Inspector {
                            self.pen(&parts[1 - k], i, word, start);
                        }
                        if !past {
                            parts[1 - k].next = Some((start, word.to_string(), scene));
                        }
                    }
                }
            }
            Some(Event::Shown { by, .. }) => {
                if let (Some(k), Some((_, push))) = (seat(*by), push) {
                    self.slide(&mut parts, k, push, self.scene(night, i), past);
                }
                if let (Some(k), false) = (seat(*by), past) {
                    let o = &mut parts[1 - k];
                    o.looks =
                        vec![(0.0, look(At::Other, 0.8)), (0.9, look(At::Paper, 0.75)), (3.2, look(At::Other, 0.8))];
                    let lean = Look { lean: [4.0, 0.0], neck: [4.0, 0.0], pitch: 3.0, frown: 0.2, ..Z };
                    o.due.push((print + 12, Score::new(3.0).body(0.0, 0.5, lean).body(2.2, 0.7, Z)));
                }
            }
            Some(Event::Tape(on)) => {
                let does_it = |m: &Moment| matches!(&m.what, Event::Did { beat, .. } if night.script().beats[*beat].does == "tape");
                let done = i > 0 && night.moments[i.saturating_sub(2)..i].iter().any(does_it);
                let who = night.moments[i].cause.map(|c| c.0).unwrap_or(Who::Inspector);
                let k = seat(who).unwrap_or(1);
                let mut start = print;
                if !done && !past {
                    start = self.does(&mut parts, k, "tape", &self.scene(night, i)) + 8;
                }
                self.tape = (*on, start);
                if !past {
                    parts[1 - k].looks = vec![(0.0, look(At::Tape, 0.6)), (0.9, look(At::Other, 0.7))];
                }
            }
            Some(Event::Silence { who }) => {
                if let (Some(k), false) = (seat(*who), past) {
                    parts[k].looks = vec![(0.0, look(At::Nowhere, 0.6)), (0.8, look(At::Hands, 0.7))];
                    let l = Look { press: 0.6, pitch: 3.0, lid: [-0.1; 2], corner: [-0.1; 2], ..Z };
                    parts[k].due.push((print + 1, Score::new(2.4).body(0.0, 0.5, l).body(1.7, 0.6, Z)));
                    parts[1 - k].looks = vec![(0.0, look(At::Other, 0.9)), (1.1, look(At::You, 0.6))];
                }
            }
            None if !past => self.wait(night, &mut parts),
            None => {}
        }
        for k in 0..2 {
            let speaks =
                matches!(night.moments.get(i).map(|m| &m.what), Some(Event::Said { by, .. }) if *by == BOTH[k]);
            if self.gone[k] == was[k] || did[k] || past {
                continue;
            }
            // Nobody has written how they come back. They do.
            let word = if speaks { "hurries" } else { "back" };
            if !self.gone[k] {
                self.does(&mut parts, k, word, &self.scene(night, i));
            }
        }
        // Whoever has said that they go is on their way while you still say it for them.
        let leaves = |k: usize| !self.gone[k] && gone(night, i + 1)[k] && i + 1 < night.moments.len();
        if !past && matches!(night.moments.get(i).map(|m| &m.what), Some(Event::Told { .. })) {
            for k in (0..2).filter(|k| leaves(*k)) {
                if parts[k].doubt.is_none() {
                    self.does(&mut parts, k, "rises", &self.scene(night, i));
                }
            }
        }
        for (p, _) in parts.iter_mut().zip(self.gone).filter(|(p, gone)| *gone || p.actor.away) {
            (p.doubt, p.held, p.free) = (None, i64::MIN, i64::MIN);
            p.due.clear();
            p.heed.clear();
        }
        self.parts = Some(parts);
    }

    /// Somebody does something, now or as soon as they have been seen to doubt you. When that is.
    fn does(&self, parts: &mut [Part; 2], k: usize, word: &str, scene: &Scene) -> i64 {
        let turns = TURNS.contains(&word);
        let start = if turns { self.print } else { parts[k].ready(self.print) };
        if !turns && parts[k].actor.away && !self.gone[k] {
            // Nobody writes on a table that is behind them.
            self.do_it(parts, k, "hurries", scene);
        }
        if start > self.print {
            (parts[k].next, parts[k].late) = (Some((start, word.to_string(), *scene)), false);
        } else {
            self.do_it(parts, k, word, scene);
        }
        start
    }
    fn do_it(&self, parts: &mut [Part; 2], k: usize, word: &str, scene: &Scene) {
        let p = &mut parts[k];
        let print = self.print;
        let played = gesture(word, &Scene { who: BOTH[k], ..*scene });
        let ink = played.as_ref().is_some_and(|g| g.ink.1 > 0.0);
        if BOTH[k] == Who::Inspector && ink && !p.actor.sits[p.actor.sit].pencil {
            // Somebody who has begun to write goes on holding the pencil.
            p.actor.sit = 1;
            p.next_sit = print + 260;
        }
        if BOTH[k] == Who::Inspector && word == "pencil_down" {
            // And somebody who has laid it down leaves it there.
            p.actor.sit = 0;
            p.next_sit = print + 200;
        }
        p.next = None;
        p.due.clear();
        if word == "glance" {
            // Eyes that rest on you already cannot glance at you. They go down first.
            let t = (print as f64 / PRINTS as f64 - self.begun).max(0.0) as f32;
            let on_you = print < p.held || p.looks.iter().rfind(|l| l.0 <= t).is_some_and(|l| l.1.at == At::You);
            p.held = p.held.min(print);
            if on_you {
                p.looks = vec![(0.0, look(At::Hands, 0.5))];
                p.next = Some((print + 7, word.to_string(), *scene));
                return;
            }
        }
        let there = word == "goes" && p.actor.doing("rises") && p.actor.round() > 0.6;
        p.actor.perform(print, if there { "lifts" } else { word }, scene);
        // The other one sees it, unless it is only a look.
        let small = ["glance", "stare", "watch_mouth", "look_across", "look_down", "look_paper", "smile", "freeze"];
        let eyes = !interp_sim::GESTURES.contains(&word) && played.is_none_or(|g| g.hands.iter().all(Vec::is_empty));
        if !small.contains(&word) && !eyes {
            let o = &mut parts[1 - k];
            let back = o.looks.last().map(|l| l.1).unwrap_or(look(At::Other, 0.8));
            let t = 0.35 + o.dice.within(0.0, 0.25);
            o.looks = vec![(0.0, back), (t, look(At::Other, 0.9))];
        }
    }

    /// Somebody speaks.
    #[allow(clippy::too_many_arguments)]
    fn say(
        &mut self,
        night: &Night,
        parts: &mut [Part; 2],
        k: usize,
        all: &[&Live],
        to: Who,
        speech: Option<&Speech>,
        accuses: bool,
    ) {
        let print = self.print;
        let world = &night.script().world;
        let names: Vec<String> = all
            .iter()
            .flat_map(|p| world.names_in(&p.words))
            .flat_map(|a| world.info(a).names.iter())
            .flat_map(|n| n.split_whitespace())
            .filter(|n| n.starts_with(char::is_uppercase))
            .map(str::to_string)
            .collect();
        let plan = talk::plan(all, speech, |w| {
            names.iter().any(|n| n == w) || w.strip_suffix("'s").is_some_and(|w| names.iter().any(|n| n == w))
        });
        let seconds = plan.seconds;
        // --- who speaks
        let p = &mut parts[k];
        p.actor.speak_up(print);
        p.late = p.next.is_some();
        if BOTH[k] == Who::Inspector {
            self.lay_off(print);
        }
        parts[1 - k].actor.attend(print);
        let p = &mut parts[k];
        let close = p.rest.heart.share[0] / 0.72;
        if BOTH[k] == Who::Inspector && p.actor.pencil != p.actor.sits[p.actor.sit].pencil {
            // Nobody takes up a pencil or lays one down between two words.
            p.actor.sit = p.actor.pencil as usize;
            p.next_sit = print + 160;
        }
        let sit = p.actor.sits[p.actor.sit];
        let score = talk::talk(BOTH[k], all, &plan, &sit, close, &mut p.dice);
        p.actor.play(print, Rank::Talk, score);
        let you = to == Who::Interpreter;
        // Who speaks turns their face out, as actors do; who listens shows a profile. That tells the two apart
        // before anything has moved.
        let tone = all.first().map(|p| p.tone).unwrap_or(Tone::Plain);
        let there = |tone: Tone| match (you, tone) {
            (true, Tone::Cold | Tone::Mocking | Tone::Bitter) => look(At::You, 0.6),
            (true, _) => look(At::You, 0.9),
            _ => talk::facing(tone),
        };
        let mut looks = vec![];
        let shy = matches!(tone, Tone::Afraid | Tone::Pleading | Tone::Bitter | Tone::Gentle);
        // Looking for the first word somewhere on the table.
        if !accuses && (shy || BOTH[k] == Who::Prisoner) && p.dice.chance(if shy { 0.75 } else { 0.4 }) {
            looks.push((0.0, look(if p.dice.chance(0.5) { At::Nowhere } else { At::Hands }, 0.45)));
            looks.push((p.dice.within(0.3, 0.55), there(tone)));
        } else {
            looks.push((0.0, there(tone)));
        }
        for (j, (a, b)) in plan.pieces.iter().enumerate() {
            let Some(l) = all.get(j) else { break };
            let there = there(l.tone);
            if j > 0 {
                looks.push((*a, there));
            }
            if l.tone == Tone::Formal && b - a > 1.0 {
                // It stands on the paper, and is read out from there.
                let paper = if BOTH[k] == Who::Inspector { At::Paper } else { At::Nowhere };
                looks.push((*a, look(paper, 0.5)));
                looks.push((a + ((b - a) * p.dice.within(0.40, 0.55)).min(1.3), there));
                continue;
            }
            // Some things are not said into anybody's face.
            let away = l.shows.contains(&Show::Weeping)
                || matches!(l.tone, Tone::Bitter)
                || !matches!(l.tone, Tone::Hard | Tone::Cold | Tone::Mocking) && j > 0 && p.dice.chance(0.22);
            if away && !accuses && b - a > 0.9 {
                let at = if p.dice.chance(0.4) { At::Hands } else { At::Nowhere };
                looks.push((*a, look(at, p.dice.within(0.35, 0.7))));
                // A face that is not seen for longer says nothing.
                looks.push((a + ((b - a) * p.dice.within(0.35, 0.6)).min(1.1), there));
            }
            if l.tone == Tone::Afraid && !accuses {
                // Eyes that do not stay anywhere.
                let mut t = a + p.dice.within(0.5, 0.9);
                while t < b - 0.6 {
                    looks.push((t, look(if p.dice.chance(0.5) { At::Nowhere } else { At::Hands }, 0.1)));
                    looks.push((t + p.dice.within(0.25, 0.4), there));
                    t += p.dice.within(1.0, 1.7);
                }
            }
        }
        if !you {
            // Your turn.
            looks.push(((seconds - 0.3).max(0.2), look(At::You, 0.6)));
        }
        p.looks = looks;
        p.line = Some(plan);
        // --- who listens
        let o = &mut parts[1 - k];
        let watch = look(At::Other, 0.95);
        let mut looks = vec![(0.0, watch)];
        // Nobody sits through a long line like a photograph. Something small every few seconds, never the hands.
        let mut t = o.dice.within(2.6, 4.2);
        while t < seconds - 1.6 {
            if o.dice.chance(0.4) {
                looks.push((t, look(if o.dice.chance(0.6) { At::Hands } else { At::Paper }, 0.45)));
                looks.push((t + o.dice.within(0.7, 1.2), watch));
            } else {
                o.heed.push((print + prints(t), heeding(&mut o.dice)));
            }
            t += o.dice.within(2.6, 4.6);
        }
        looks.push((seconds + 0.12, look(At::You, 0.75)));
        o.looks = looks;
        // They do not know the words, but they know a voice.
        let loud = all.iter().zip(0..).find(|(l, _)| {
            matches!(l.tone, Tone::Hard)
                || l.shows.iter().any(|s| matches!(s, Show::Anger | Show::Weeping | Show::Laughing))
        });
        if let Some((l, j)) = loud {
            let at = parts[k].line.as_ref().unwrap().pieces[j].0;
            let s = if l.shows.contains(&Show::Weeping) {
                soften(0.6)
            } else if l.shows.contains(&Show::Laughing) {
                puzzled()
            } else {
                flinch(if BOTH[k] == Who::Inspector { 0.75 } else { 0.35 })
            };
            parts[1 - k].due.push((print + prints(at + 0.25), s));
        }
    }

    /// You speak. Both watch your mouth; one of them understands.
    #[allow(clippy::too_many_arguments)]
    fn told(&mut self, night: &Night, parts: &mut [Part; 2], i: usize, of: u32, to: Who, all: &[&Live], past: bool) {
        let Some(k) = seat(to) else { return };
        let print = self.print;
        let seconds = self.seconds;
        let end = if past { 0.0 } else { seconds };
        let from = night.moments.get(of as usize).map(|m| &m.what);
        let said: u32 = match from {
            Some(Event::Said { pieces, .. }) => pieces.iter().map(|p| p.beats).sum(),
            _ => 0,
        };
        let heard: u32 = all.iter().map(|p| p.beats).sum();
        let answer = matches!(night.moments[i].what, Event::Voice { .. });
        parts[k].actor.attend(print);
        for (j, p) in parts.iter_mut().enumerate() {
            // The one it is meant for turns to you and stays with you. The other one watches how it is taken.
            let watch = look(At::Other, 0.95);
            let mut looks = vec![(0.0, if j == k { look(At::Mouth, 0.85) } else { watch })];
            if j != k && !answer {
                // In a long one the eyes go down to the table and come back.
                let mut t = p.dice.within(2.6, 5.0);
                while t < seconds - 2.0 {
                    looks.push((t, look(if p.dice.chance(0.5) { At::Hands } else { At::Paper }, 0.6)));
                    t += p.dice.within(0.6, 1.2);
                    looks.push((t, watch));
                    t += p.dice.within(2.5, 5.0);
                }
            }
            // The one it is meant for hangs on your words.
            let mut t = p.dice.within(2.6, 4.2);
            while j == k && !past && t < seconds - 1.6 {
                p.heed.push((print + prints(t), heeding(&mut p.dice)));
                t += p.dice.within(2.6, 4.6);
            }
            if j == k && !answer {
                // To whoever said it, once it is understood.
                looks.push((seconds * 0.96, look(At::Other, 0.8)));
            }
            p.looks = looks;
            // --- what they make of it
            let mind = night.mind(BOTH[j]);
            let new =
                |kinds: &[ClashKind]| mind.clashes.iter().any(|c| c.found as usize == i && kinds.contains(&c.kind));
            use ClashKind::*;
            let length = !answer && said > 0 && (too_short(said, heard) > 0 || too_long(said, heard) > 0);
            let about_you = new(&[
                Name, Added, Short, Long, Look, Astray, Misquote, Denial, MineName, MineLength, Sidetalk, Excuse,
            ]);
            let at = print + prints(end * 0.85);
            if about_you || length {
                // The eyes come to you and stay a little too long.
                let long = if about_you { p.dice.within(1.9, 2.6) } else { p.dice.within(1.3, 1.7) };
                p.doubt = Some((at, if about_you { 1.0 } else { 0.7 }, prints(long)));
            } else if let Some(s) = lands(mind, i as u32) {
                p.due.push((at, s));
            } else if new(&[Facts]) {
                p.due.push((at, puzzled()));
            } else if j == k && all.iter().any(|l| !l.names.is_empty()) {
                // Everybody hears a name.
                p.due.push((print + prints(end * 0.6), caught()));
            } else if j == k && !past && p.dice.chance(0.45) {
                p.due.push((at, Score::new(0.8).body(0.0, 0.2, l_nod(4.0)).body(0.25, 0.35, Z)));
            }
        }
        // First the one it was said to. What the other one makes of it is a second thing to see.
        if parts.iter().all(|p| p.doubt.is_some()) {
            parts[1 - k].doubt.as_mut().unwrap().0 += AFTER;
        }
    }

    /// Your turn, or nobody's.
    fn wait(&mut self, night: &Night, parts: &mut [Part; 2]) {
        if night.current.is_none() {
            parts[0].looks = vec![(0.0, look(At::Other, 0.6)), (1.5, look(At::Hands, 0.7))];
            parts[1].looks = vec![(0.0, look(At::Other, 0.6)), (2.0, look(At::Paper, 0.8))];
            return;
        }
        let cur = night.current.as_ref().unwrap();
        let mine = cur.to == Who::Interpreter;
        let print = self.print;
        for (j, p) in parts.iter_mut().enumerate() {
            let spoke = BOTH[j] == cur.by;
            // Whoever spoke turns to you. The other one waits with the eyes.
            let you = look(
                At::You,
                if mine && spoke {
                    0.95
                } else if spoke {
                    0.8
                } else {
                    0.42
                },
            );
            let mut looks = vec![(if spoke { 0.0 } else { 0.25 }, you)];
            // Nobody looks at anybody for minutes. They wait, look at each other, at the table, and at you again.
            let mut t = p.dice.within(3.5, 7.0) + if mine && spoke { 4.0 } else { 0.0 };
            for _ in 0..30 {
                let to = [At::Other, At::Hands, At::Nowhere, At::Paper, At::Window, At::Tape];
                let w = if j == 0 { [1.0, 1.0, 0.9, 0.4, 0.4, 0.3] } else { [1.4, 0.3, 0.3, 1.3, 0.1, 0.4] };
                let at = to[p.dice.weighted(&w)];
                looks.push((t, look(at, p.dice.within(0.35, 0.85))));
                t += p.dice.within(1.5, 4.0);
                looks.push((t, look(At::You, p.dice.within(0.35, 0.85))));
                t += p.dice.within(4.5, 11.0);
            }
            p.looks = looks;
            if spoke && p.ready(print) == print {
                // Go on, then.
                let l = Look { pitch: -2.5, brow_out: [0.45; 2], brow_in: [0.2; 2], neck: [1.5, 0.0], ..Z };
                p.due.push((print + 4, Score::new(1.1).body(0.0, 0.17, l).body(0.45, 0.5, Z)));
            }
            p.next_idle = p.next_idle.max(print + 18);
        }
    }

    fn step(&mut self, now: &Now) {
        let mut parts = self.parts.take().unwrap();
        let print = self.print;
        let night = now.night;
        let faces = [parts[0].actor.face(), parts[1].actor.face()];
        // Time in this moment at this print.
        let t = (print as f64 / PRINTS as f64 - self.begun).max(0.0) as f32;
        let lies = self.laid.0.iter().rfind(|l| l.0 != interp_stage::Thing::Soup).map(|l| l.1.w_axis.truncate());
        for k in 0..2 {
            if parts[k].next.as_ref().is_none_or(|n| n.0 > print) {
                continue;
            }
            let (_, word, scene) = parts[k].next.take().unwrap();
            // Already the next thing they do not believe? Then that first, or it would be cut off as it begins.
            let start = parts[k].ready(print);
            if start == print {
                self.do_it(&mut parts, k, &word, &scene);
                if std::mem::take(&mut parts[k].late) {
                    parts[k].actor.speak_up(print);
                }
                continue;
            }
            match (word.as_str(), &mut self.sliding[k]) {
                ("slide", Some(s)) => s.start = start,
                ("tape", _) => self.tape.1 = start + 8,
                _ => {}
            }
            if let (Who::Inspector, Some(w)) = (BOTH[k], &mut self.writing) {
                w.start = w.start.max(start + w.after);
            }
            parts[k].next = Some((start, word, scene));
        }
        let on = night.moments.get(self.moment).map(|m| &m.what);
        let words =
            matches!(on, Some(Event::Said { .. } | Event::Told { .. } | Event::Voice { .. })) && t < self.seconds;
        for (k, p) in parts.iter_mut().enumerate() {
            let who = BOTH[k];
            p.rest.step(who, print, heart(night.mind(who), who, self.moment as u32));
            // --- they have their back to you
            let moving = TURNS.iter().any(|w| p.actor.doing(w) || p.next.as_ref().is_some_and(|n| n.1 == *w));
            if !moving {
                p.actor.behind(print, self.gone[k]);
            }
            let away = p.actor.away;
            if away {
                p.due.clear();
                p.heed.clear();
                p.held = i64::MIN;
                if !p.actor.busy(Rank::Idle) && p.actor.at_rest() && print >= p.next_idle {
                    p.last_idle = (p.last_idle.min(100) + 1 + p.dice.below(4)) % 6;
                    let s = stove::busy(p.last_idle, &mut p.dice, who);
                    p.next_idle = print + prints(s.len + p.dice.within(0.8, 4.0));
                    p.actor.play(print, Rank::Idle, s);
                }
            }
            // --- they do not believe you
            if let Some((_, much, long)) = p.doubt.filter(|d| d.0 <= print) {
                p.doubt = None;
                (p.free, p.held) = (print + BEAT, print + long);
                p.due.clear();
                p.heed.clear();
                p.actor.pause(print);
                p.actor.play(print, Rank::Answer, suspicion(who, much));
            }
            // --- what shows on them now
            let upto = if print < p.free { i64::MIN } else { print };
            let due: Vec<_> = p.due.iter().filter(|d| d.0 <= upto).cloned().collect();
            p.due.retain(|d| d.0 > upto);
            if let Some((_, s)) = due.into_iter().last() {
                p.actor.play(print, Rank::Answer, s);
            }
            if let Some(n) = p.heed.iter().position(|d| d.0 <= print) {
                let (_, s) = p.heed.remove(n);
                if !p.actor.busy(Rank::Idle) {
                    p.actor.play(print, Rank::Idle, s);
                }
            }
            // --- the mouth
            let mouth = p.line.as_ref().and_then(|l| {
                talk::mouth(now.speech.as_ref().filter(|_| self.moment == now.moment), l, t, 1.0 / PRINTS, p.shut)
            });
            p.shut = mouth.map(|m| m.open).unwrap_or(0.0);
            // Who listens listens with the whole body: no hands, no other way to sit, and the lips closed.
            let quiet = !away && mouth.is_none() && !p.actor.busy(Rank::Talk) && !words && print >= p.free;
            // --- by themselves
            if quiet && p.actor.at_rest() && !p.actor.busy(Rank::Idle) {
                self.settle(p, who, print);
            }
            if quiet && print >= p.next_idle && !p.actor.busy(Rank::Idle) && print > p.held {
                let n = idle::pick(&mut p.dice, &p.rest.heart, who, p.last_idle);
                let sit = p.actor.sits[p.actor.sit];
                let s = idle::idle(n, &mut p.dice, who, &sit, &p.rest.heart);
                let restless = 1.0 - 0.45 * p.rest.alarm();
                p.next_idle = print + prints(s.len + p.dice.within(5.0, 15.0) * restless);
                p.last_idle = n;
                p.actor.play(print, Rank::Idle, s);
            }
            // --- the eyes
            let planned = p.looks.iter().take_while(|l| l.0 <= t + 1e-3).last().map(|l| l.1);
            let mut gaze = planned.unwrap_or(p.looks.first().map(|l| l.1).unwrap_or(look(At::Other, 0.8)));
            if print < p.held && !words {
                gaze = look(At::You, 0.85);
            }
            if away {
                gaze = look(stove::work(who), 0.95);
            }
            let paper =
                lies.unwrap_or(if who == Who::Inspector { room::pad_at(self.lines) } else { vec3(1.0, 0.0, 9.0) });
            let mut base = p.rest.look;
            if words && mouth.is_none() {
                base.jaw = 0.0;
            }
            let w = Wish { base, gaze, mouth, alarm: p.rest.alarm(), other: faces[1 - k], paper };
            p.actor.step(print, &w);
        }
        self.parts = Some(parts);
        self.draw(now);
    }

    /// Another way to sit, and the pencil where that wants it.
    fn settle(&self, p: &mut Part, who: Who, print: i64) {
        let top = p.rest.heart.top();
        if top != p.top {
            p.top = top;
            p.next_sit = p.next_sit.min(print + 10 + p.dice.below(40) as i64);
        }
        if print >= p.next_sit {
            let mut w = p.rest.heart.sits(who);
            w[p.actor.sit] *= 0.15;
            p.actor.sit = p.dice.weighted(&w);
            p.next_sit = print + prints(p.dice.within(16.0, 46.0));
            // A new place for the hands goes with a new place for everything.
            let x = p.dice.within(-2.0, 2.0);
            let l = Look { lean: [4.5, x], shoulder: [1.5, 1.0], neck: [-1.0, 0.0], ..Z };
            p.actor.play(print, Rank::Idle, Score::new(1.3).body(0.0, 0.3, l).body(0.45, 0.6, Z));
        }
        if who == Who::Inspector && p.actor.pencil != p.actor.sits[p.actor.sit].pencil {
            let s = p.actor.scene(self.lines);
            let c = if p.actor.pencil { gestures::lay_pencil(&s) } else { gestures::take_pencil(&s) };
            let t = c.len;
            let mut c = c.home(0, t, 0.45);
            c.len = t + 0.5;
            p.actor.play(print, Rank::Idle, c);
        }
    }

    fn draw(&mut self, now: &Now) {
        let night = now.night;
        let parts = self.parts.as_ref().unwrap();
        let print = self.print;
        let on = night.moments.get(self.moment);
        let mut held = [parts[0].actor.things(), parts[1].actor.things()];
        let mut lying = self.laid.0.clone();
        for (k, slot) in self.sliding.iter_mut().enumerate() {
            let Some(m) = slot else { continue };
            let sheet = held[k].iter().position(|t| t.kind == Kind::Sheet).filter(|_| print >= m.start);
            // Whoever never gets round to it does not keep it for ever.
            let idle = print > m.start + 18 && !parts[k].actor.doing("slide");
            if sheet.is_none() && (m.seen.is_some() || idle) {
                *slot = None;
                continue;
            }
            // Under the hand it is itself and not any paper.
            let at = match sheet.map(|n| held[k].remove(n).at) {
                // Below the edge of the table nobody sees it.
                Some(hand) if m.push.from.is_none() && m.seen.is_none() && hand.w_axis.y - m.push.tall() < -1.0 => None,
                Some(hand) => {
                    let (since, first) = *m.seen.get_or_insert((print, hand));
                    Some(on_the_way(&m.push, &first, &hand, (print - since) as f32 / SLIDE))
                }
                None => m.push.from,
            };
            let along = m.push.along();
            lying.retain(|l| l.0 != m.push.what && Some(l.0) != along.map(|a| a.0));
            if let Some(at) = at {
                lying.extend(along.map(|(t, rel)| (t, at * rel)));
                lying.push((m.push.what, at));
            }
        }
        let mut things: Vec<Thing> = held.concat();
        things.sort_by_key(|t| t.kind);
        let tape = if print >= self.tape.1 { self.tape.0 } else { !self.tape.0 };
        if tape && print % 2 == 0 {
            self.reel += 0.22;
        }
        let lines = match self.writing {
            Some(w) if (print - w.start) as f32 <= w.prints => {
                w.from + (w.to - w.from) * ((print - w.start) as f32 / w.prints).clamp(0.0, 1.0)
            }
            _ => self.lines,
        };
        let clock = on.or(night.moments.last()).map(|m| m.clock).unwrap_or(night.clock) as f32;
        let ink = !BOTH.iter().any(|w| night.mind(*w).flags.iter().any(|f| f == INK_GONE));
        let pose = [parts[0].actor.pose, parts[1].actor.pose];
        let tower = clock >= TOWER;
        let steam = heat(night, self.moment, clock);
        let drift = if steam > 0.0 { (print / 4) as f32 * 4.0 / PRINTS * 0.55 % 64.0 } else { 0.0 };
        let reel = self.reel;
        let her = &parts[1].actor;
        let (water, on_stove) = (her.tap, !her.has(Kind::Kettle));
        let f = Frame {
            water,
            on_stove,
            pose,
            things,
            tape,
            clock,
            reel,
            laid: lying,
            tower,
            steam,
            drift,
            ink,
            lines,
            print,
            changed: true,
        };
        let same = self.frame.as_ref().is_some_and(|o| {
            o.pose == f.pose
                && o.things == f.things
                && (o.tape, o.clock, o.reel, o.ink, o.lines) == (f.tape, f.clock, f.reel, f.ink, f.lines)
                && (o.tower, o.steam, o.drift) == (f.tower, f.steam, f.drift)
                && o.laid == f.laid
        });
        self.frame = Some(Frame { changed: !same, ..f });
    }
}

/// The gestures in which somebody turns their back or comes round again.
const TURNS: [&str; 5] = ["goes", "rises", "lifts", "back", "hurries"];

/// Whether whoever does this turns their back with it, or comes round.
fn turns(night: &Night, b: &Beat) -> Option<bool> {
    let b = b.of.map(|p| &night.script().beats[p]).unwrap_or(b);
    b.then.iter().rev().find_map(|e| if let Effect::Turn { away } = e { Some(*away) } else { None })
}
/// Who has their back to the table in moment `i`: from when the night says so until it says otherwise. Nobody speaks
/// with their back to you.
fn gone(night: &Night, i: usize) -> [bool; 2] {
    if i >= night.moments.len() && night.current.is_some() {
        return BOTH.map(|w| night.mind(w).away);
    }
    let mut o = [false; 2];
    for m in night.moments.iter().take(i + 1) {
        match &m.what {
            Event::Did { beat, who, .. } => {
                if let (Some(k), Some(away)) = (seat(*who), turns(night, &night.script().beats[*beat])) {
                    o[k] = away;
                }
            }
            Event::Said { by, .. } => {
                if let Some(k) = seat(*by) {
                    o[k] = false;
                }
            }
            _ => {}
        }
    }
    o
}

/// When the lamp on the tower goes on, by the clock on the wall: four minutes late.
const TOWER: f32 = 21.0 * 60.0 + 4.0;
/// How hot the kettle is. It has been standing there all evening. Filled, it takes ten minutes, and it cools slowly.
fn heat(night: &Night, upto: usize, clock: f32) -> f32 {
    let mut filled: Option<f32> = None;
    for m in night.moments.iter().take(upto + 1) {
        if let Event::Did { beat, who: Who::Inspector, .. } = m.what {
            let b = &night.script().beats[beat];
            // Where she turns her back it is on the stove again when she turns round.
            if b.does == "kettle" || turns(night, b).is_some() {
                filled = Some(m.clock as f32);
            }
        }
    }
    let Some(t) = filled else { return 0.3 };
    if gone(night, upto)[1] {
        return 0.0;
    }
    let on = clock - t;
    let h = if on < 10.0 { ((on - 2.0) / 8.0).max(0.0) } else { (1.0 - (on - 16.0).max(0.0) / 30.0).max(0.3) };
    // In steps, or every minute would be another line.
    (h * 5.0).round() / 5.0
}
/// Where something is that a hand pushes: under the hand at first, in its place at last. `first` and `hand` are
/// a sheet under the same fingers, then and now.
fn on_the_way(p: &Push, first: &Mat4, hand: &Mat4, way: f32) -> Mat4 {
    let w = way.clamp(0.0, 1.0).powi(3);
    let tall = p.tall();
    let at = |m: &Mat4| m.w_axis.truncate() - Vec3::Y * tall;
    let spin = |m: &Mat4| m.to_scale_rotation_translation().1;
    let to = p.to.w_axis.truncate();
    let (from, turn) = match &p.from {
        // It lay there. It comes along as far as the hand goes.
        Some(f) => (f.w_axis.truncate() + at(hand) - at(first), spin(f)),
        None => (at(hand), Quat::from_rotation_y(0.35) * spin(&p.to)),
    };
    let mut q = from.lerp(to, w);
    if table::over(q) > 0.0 {
        q.y = q.y.max(to.y.min(0.3));
    }
    // Paper hangs from the fingers that lift it.
    let hang = if tall > 0.0 || p.from.is_some() {
        Quat::IDENTITY
    } else {
        Quat::from_rotation_arc(Vec3::Y, hand.y_axis.truncate())
    };
    Mat4::from_rotation_translation(hang.slerp(Quat::IDENTITY, w) * turn.slerp(spin(&p.to), w), q)
}

// ---------------------------------------------------------------- how things land

fn l_nod(x: f32) -> Look {
    Look { pitch: x, neck: [x * 0.3, 0.0], ..Z }
}
/// Back and up, before anybody has decided to.
fn flinch(k: f32) -> Score {
    let l = |k: f32| Look {
        neck: [-6.0 * k, 0.0],
        lean: [-3.5 * k, 0.0],
        pitch: -3.0 * k,
        shoulder: [4.5 * k; 2],
        lid: [0.55 * k; 2],
        lower: [0.1 * k; 2],
        brow_in: [0.8 * k; 2],
        brow_out: [0.6 * k; 2],
        jaw: 0.07 * k,
        corner: [-0.25 * k; 2],
        ..Z
    };
    Score::new(2.2).body_by(0.0, 0.16, l(k), Pace::Quick).body(0.5, 0.5, l(k * 0.45)).body(1.4, 0.7, Z)
}
/// Something in the shoulders lets go.
fn soften(k: f32) -> Score {
    let l = Look {
        shoulder: [-2.4 * k; 2],
        brow_in: [0.5 * k; 2],
        brow_out: [0.25 * k; 2],
        frown: -0.2 * k,
        lid: [-0.12 * k; 2],
        corner: [0.28 * k; 2],
        press: -0.2 * k,
        breath: -0.4 * k,
        roll: 3.0 * k,
        pitch: 1.5 * k,
        ..Z
    };
    let air = Look { breath: 0.7 * k, shoulder: [1.2 * k; 2], ..Z };
    Score::new(3.2).body(0.0, 0.4, air).body(0.4, 0.7, l).body(2.2, 0.9, Z)
}
/// It is swallowed. The jaw says so.
fn stung(k: f32) -> Score {
    let l = Look {
        press: 0.9 * k,
        frown: 0.8 * k,
        brow_in: [-0.8 * k; 2],
        lower: [-0.14 * k; 2],
        flare: 1.0 * k,
        pitch: -2.5 * k,
        neck: [-1.0 * k, 0.0],
        cheek: 0.15 * k,
        breath: 0.6 * k,
        ..Z
    };
    Score::new(2.6).body_by(0.0, 0.25, l, Pace::Quick).body(1.6, 0.9, Z)
}
/// It went in and is still going.
fn heavy(k: f32) -> Score {
    let l = Look {
        pitch: 6.0 * k,
        neck: [4.0 * k, 0.0],
        shoulder: [-2.2 * k; 2],
        lid: [-0.38 * k; 2],
        brow_in: [0.8 * k; 2],
        brow_out: [-0.3 * k; 2],
        corner: [-0.5 * k; 2],
        frown: 0.3 * k,
        breath: -0.4 * k,
        ..Z
    };
    Score::new(3.4).eyes(0.3, At::Nowhere, 0.5).eyes_free(2.0).body(0.0, 0.7, l).body(2.4, 0.9, Z)
}
/// Listening: the head to one side, a little nearer, or slowly up and down once.
fn heeding(d: &mut Dice) -> Score {
    let side = if d.chance(0.5) { 1.0 } else { -1.0 };
    let long = d.within(1.3, 2.4);
    let l = match d.below(3) {
        0 => Look { roll: 6.0 * side, neck: [2.0, side], lid: [-0.12; 2], brow_in: [-0.25; 2], ..Z },
        1 => Look { lean: [4.0, 0.0], neck: [4.0, 0.0], lid: [0.10; 2], brow_out: [0.25; 2], ..Z },
        _ => return Score::new(1.3).body(0.0, 0.33, l_nod(6.0)).body(0.4, 0.5, Z),
    };
    Score::new(long + 0.7).body(0.0, 0.4, l).body(long, 0.6, Z)
}
/// That does not go with what was there before. One brow says it.
fn puzzled() -> Score {
    let l = Look {
        roll: 6.0,
        brow_out: [0.0, 0.9],
        brow_in: [-0.4, 0.2],
        frown: 0.4,
        lid: [-0.16, 0.05],
        lower: [-0.1; 2],
        pout: 0.25,
        press: 0.3,
        neck: [2.0, 1.0],
        ..Z
    };
    Score::new(2.6).eyes(0.0, At::Other, 0.8).eyes_free(1.7).body(0.0, 0.35, l).body(1.7, 0.7, Z)
}
/// Was that all? Was that what was said? Everything stops, the head comes up and round to you, one brow goes up
/// and stays there for as long as it takes to be seen. Then they go on, and some of it stays.
pub fn suspicion(who: Who, k: f32) -> Score {
    let d = mood(who, Mood::Doubt).less(&mood(who, Mood::Patience));
    // The side towards the lamp is the one that is seen: there the brow goes up, and the eye under it is open.
    // His brows are heavier: as high as hers there would be more brow than eye.
    let (inner, outer, lid) = if who == Who::Prisoner { (0.05, 1.0, 0.3) } else { (0.4, 1.7, 0.35) };
    let d = Look {
        press: d.press.max(0.3),
        jaw: 0.0,
        brow_in: [inner, -1.1],
        frown: 0.1,
        brow_out: [outer, -0.8],
        lid: [lid, -0.35],
        lower: [0.0, -0.3],
        corner: [-0.9, 0.3],
        ..d
    };
    let full = BEAT as f32 / PRINTS;
    Score::new(3.4)
        .fixed()
        .eyes(0.0, At::You, 1.0)
        .eyes_free(full)
        .body(0.0, 0.33, Z.plus(&d, 0.95 * k))
        .body(full, 0.4, Z.plus(&d, 0.4 * k))
        .body(2.6, 0.7, Z)
}
/// A name.
fn caught() -> Score {
    let l = Look { pitch: -2.0, lid: [0.16; 2], brow_out: [0.35; 2], brow_in: [0.15; 2], neck: [1.0, 0.0], ..Z };
    Score::new(1.4).body_by(0.0, 0.16, l, Pace::Quick).body(0.55, 0.6, Z)
}

/// What the words did to somebody, if they did anything: the strongest thing they felt at that moment.
fn lands(mind: &Mind, moment: u32) -> Option<Score> {
    let mut sum: Vec<(Feel, i32)> = vec![];
    for f in mind.feelings.iter().filter(|f| f.moment == moment) {
        match sum.iter_mut().find(|s| s.0 == f.feel) {
            Some(s) => s.1 += f.by,
            None => sum.push((f.feel, f.by)),
        }
    }
    let (feel, by) = sum.into_iter().filter(|s| s.1 != 0).max_by_key(|s| s.1.abs())?;
    let k = (0.45 + 0.22 * by.abs() as f32).min(1.1);
    Some(match (feel, by > 0) {
        (Feel::Fear, true) => flinch(k),
        (Feel::Anger, true) | (Feel::Trust | Feel::Respect, false) => stung(k * 0.9),
        (Feel::Grief, true) | (Feel::Hope, false) | (Feel::Tired, true) => heavy(k),
        _ => soften(k),
    })
}
