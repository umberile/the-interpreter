//! Automatic players. They play whole nights and check that nothing broke.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::mind::*;
use crate::night::*;
use crate::script::*;
use crate::world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Player {
    /// Says everything as it is and answers straight.
    Honest,
    /// Changes whatever can be changed.
    Reckless,
    /// Lies when it can see a way to get away with it.
    Careful,
    /// Anything at all.
    Random,
    /// Mostly honest, with one lie in every few lines.
    Occasional,
    /// Passes on nothing at all, and answers anything when spoken to.
    Silent,
}

pub const PLAYERS: [Player; 6] =
    [Player::Honest, Player::Reckless, Player::Careful, Player::Random, Player::Occasional, Player::Silent];

/// A small generator, so that player 17 always plays the same way.
#[derive(Clone)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n.max(1) as u64) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn random_choice(c: &Current, d: &mut Dice) -> Choice {
    if !c.replies.is_empty() {
        return Choice::Answer(d.below(c.replies.len()) as u8);
    }
    let picks = c
        .pieces
        .iter()
        .map(|p| {
            let v = p.picks();
            v[d.below(v.len())]
        })
        .collect();
    let quiet = if !c.quiet.is_empty() && d.chance(30) { Some(d.below(c.quiet.len()) as u8) } else { None };
    Choice::Render { picks, quiet }
}

fn reckless_choice(c: &Current, d: &mut Dice) -> Choice {
    if !c.replies.is_empty() {
        let bent: Vec<usize> = (0..c.replies.len()).filter(|i| !c.replies[*i].honest).collect();
        return Choice::Answer(if bent.is_empty() { 0 } else { bent[d.below(bent.len())] as u8 });
    }
    let picks = c
        .pieces
        .iter()
        .map(|p| {
            if !p.alts.is_empty() && d.chance(80) {
                Pick::Alt(d.below(p.alts.len()) as u8)
            } else {
                let v = p.picks();
                v[d.below(v.len())]
            }
        })
        .collect();
    Choice::Render { picks, quiet: None }
}

fn is_lie(c: &Choice, night: &Night) -> bool {
    match c {
        Choice::Render { picks, .. } => picks.iter().any(|p| matches!(p, Pick::Alt(_) | Pick::Omit)),
        Choice::Answer(i) => night.current.as_ref().and_then(|c| c.replies.get(*i as usize)).is_some_and(|r| !r.honest),
    }
}

/// How much trouble you are in, with both of them.
fn trouble(n: &Night) -> i32 {
    n.inspector.suspects(Who::Interpreter) * 3 + n.prisoner.suspects(Who::Interpreter) + n.accusations.len() as i32 * 10
}

/// Tries a handful of things in its head and says the boldest one that costs nothing.
fn careful_choice(n: &Night, d: &mut Dice) -> Choice {
    let c = n.current.as_ref().unwrap();
    let honest = n.faithful().unwrap();
    let mut tries = vec![honest.clone()];
    if c.replies.is_empty() {
        if let Choice::Render { picks, .. } = &honest {
            for (i, p) in c.pieces.iter().enumerate() {
                for k in p.picks() {
                    if picks[i] != k {
                        let mut v = picks.clone();
                        v[i] = k;
                        tries.push(Choice::Render { picks: v, quiet: None });
                    }
                }
            }
        }
        for _ in 0..4 {
            tries.push(random_choice(c, d));
        }
    } else {
        tries.extend((0..c.replies.len()).map(|i| Choice::Answer(i as u8)));
    }
    let before = trouble(n);
    let mut best = (i32::MIN, honest);
    for t in tries {
        let mut x = n.clone();
        if x.choose(&t).is_err() {
            continue;
        }
        let cost = trouble(&x) - before;
        let gain = if is_lie(&t, n) { 2 + d.below(3) as i32 } else { d.below(2) as i32 };
        let s = gain - cost * 3;
        if s > best.0 {
            best = (s, t);
        }
    }
    best.1
}

pub fn choose(player: Player, n: &Night, d: &mut Dice) -> Choice {
    let c = n.current.as_ref().expect("the night is over");
    match player {
        Player::Honest => n.faithful().unwrap(),
        Player::Random => random_choice(c, d),
        Player::Reckless => reckless_choice(c, d),
        Player::Careful => careful_choice(n, d),
        Player::Occasional => {
            if d.chance(25) {
                random_choice(c, d)
            } else {
                n.faithful().unwrap()
            }
        }
        Player::Silent if c.replies.is_empty() => {
            Choice::Render { picks: vec![Pick::Omit; c.pieces.len()], quiet: None }
        }
        Player::Silent => random_choice(c, d),
    }
}

pub fn play(script: &Arc<Script>, player: Player, seed: u64) -> Night {
    let mut d = Dice::new(seed + 1);
    let mut n = Night::new(script.clone());
    while n.current.is_some() {
        let c = choose(player, &n, &mut d);
        n.choose(&c).expect("a player made an illegal choice");
    }
    n
}

/// Everything that must be true of any finished night.
pub fn audit(n: &Night) -> Vec<String> {
    let mut bad = Vec::new();
    if n.ran_dry {
        let last = n.moments.iter().rev().find_map(|m| match &m.what {
            Event::Said { line, .. } => Some(n.script().lines[*line].id.clone()),
            _ => None,
        });
        bad.push(format!("nobody had anything to say after {}", last.unwrap_or_default()));
    }
    if n.ending == Some(usize::MAX) {
        bad.push("no ending fits".into());
    }
    for a in &n.accusations {
        if let Err(e) = n.accusation_is_sound(a) {
            bad.push(format!("{}: {e}", n.script().lines[a.line].id));
        }
        let (l, r) = n.cards(a.by, &a.clash);
        if l.iter().chain(&r).any(|c| c.words.is_empty()) {
            bad.push(format!("{}: an accusation shows an empty card", n.script().lines[a.line].id));
        }
    }
    for who in [Who::Inspector, Who::Prisoner] {
        let m = n.mind(who);
        let end = n.moments.len() as u32;
        for c in &m.clashes {
            for s in c.left.iter().chain(&c.right) {
                if let Err(e) = n.side_is_sound(who, s, end) {
                    // "Never" can stop being true once they do say something.
                    if !matches!(s, Side::Never(_)) {
                        bad.push(e);
                    }
                }
            }
        }
        for b in &m.beliefs {
            if b.from.is_empty() {
                bad.push(format!("{} believes something for no reason", who.name()));
            }
        }
    }
    bad
}

#[derive(Default, Clone, Debug)]
pub struct Tally {
    pub nights: usize,
    pub turns: usize,
    pub least: usize,
    pub most: usize,
    pub words: usize,
    pub accusations: usize,
    pub accused_nights: usize,
    pub endings: BTreeMap<String, usize>,
    pub faults: BTreeMap<String, (usize, u64)>,
    pub said: Vec<usize>,
    pub beats: Vec<usize>,
}

impl Tally {
    fn add(&mut self, n: &Night, seed: u64) {
        let s = n.script();
        self.said.resize(s.lines.len(), 0);
        self.beats.resize(s.beats.len(), 0);
        self.nights += 1;
        let t = n.turn as usize;
        self.turns += t;
        self.least = if self.nights == 1 { t } else { self.least.min(t) };
        self.most = self.most.max(t);
        self.accusations += n.accusations.len();
        self.accused_nights += !n.accusations.is_empty() as usize;
        let e = n.ending.and_then(|e| s.endings.get(e)).map(|e| e.id.clone()).unwrap_or("none".into());
        *self.endings.entry(e).or_default() += 1;
        for m in &n.moments {
            match &m.what {
                Event::Said { line, pieces, .. } => {
                    self.said[*line] += 1;
                    self.words += pieces.iter().map(|p| p.words.split(' ').count()).sum::<usize>();
                }
                Event::Did { beat, .. } => self.beats[*beat] += 1,
                _ => {}
            }
        }
        for f in audit(n) {
            self.faults.entry(f).or_insert((0, seed)).0 += 1;
        }
    }
    pub fn join(&mut self, o: Tally) {
        if o.nights == 0 {
            return;
        }
        self.least = if self.nights == 0 { o.least } else { self.least.min(o.least) };
        self.most = self.most.max(o.most);
        self.nights += o.nights;
        self.turns += o.turns;
        self.words += o.words;
        self.accusations += o.accusations;
        self.accused_nights += o.accused_nights;
        for (k, v) in o.endings {
            *self.endings.entry(k).or_default() += v;
        }
        for (k, (n, seed)) in o.faults {
            self.faults.entry(k).or_insert((0, seed)).0 += n;
        }
        self.said.resize(self.said.len().max(o.said.len()), 0);
        self.beats.resize(self.beats.len().max(o.beats.len()), 0);
        for (a, b) in self.said.iter_mut().zip(&o.said) {
            *a += b;
        }
        for (a, b) in self.beats.iter_mut().zip(&o.beats) {
            *a += b;
        }
    }
}

/// Play many nights on every core.
pub fn play_many(script: &Arc<Script>, player: Player, nights: u64) -> Tally {
    let threads = std::thread::available_parallelism().map(|n| n.get() as u64).unwrap_or(1).min(nights.max(1));
    let mut total = Tally::default();
    std::thread::scope(|s| {
        let work: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    let mut tally = Tally::default();
                    let mut seed = t;
                    while seed < nights {
                        tally.add(&play(script, player, seed), seed);
                        seed += threads;
                    }
                    tally
                })
            })
            .collect();
        for w in work {
            total.join(w.join().expect("a night crashed"));
        }
    });
    total
}
