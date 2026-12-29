//! A whole night shown the way the game shows it, by itself: for tests and for looking at. An automatic player
//! chooses, waits a while before that, and now and then clicks ahead.

use crate::dice::Dice;
use crate::night::{Acting, Frame, Now};
use crate::talk::{Speech, silent};
use interp_sim::players::{self, Player};
use interp_sim::*;
use interp_sound::{MOUTHS, Manner, Mouth, Tongue, Voice, say};
use std::sync::Arc;

/// What a moment sounds like, without the sound.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub seconds: f32,
    pub mouth: Vec<Mouth>,
    pub words: Vec<f32>,
}

fn manner(l: &Live) -> Manner {
    match (l.shows.first(), l.tone) {
        (Some(Show::Weeping), _) => Manner::Weeping,
        (Some(Show::Laughing), _) => Manner::Laughing,
        (_, Tone::Gentle) => Manner::Gentle,
        (_, Tone::Cold) => Manner::Cold,
        (_, Tone::Hard) => Manner::Hard,
        (_, Tone::Pleading) => Manner::Pleading,
        (_, Tone::Bitter) => Manner::Bitter,
        (_, Tone::Warm) => Manner::Warm,
        (_, Tone::Afraid) => Manner::Afraid,
        (_, Tone::Mocking) => Manner::Mocking,
        (_, Tone::Formal) => Manner::Formal,
        _ => Manner::Plain,
    }
}

/// The voice for moment `i`, if somebody says something in it.
pub fn hear(night: &Night, i: usize) -> Option<Heard> {
    let own = |who: Who| if who == Who::Prisoner { Tongue::Veluan } else { Tongue::Haskan };
    let (voice, tongue, pieces): (_, _, Vec<&Live>) = match &night.moments[i].what {
        Event::Said { by, pieces, .. } => {
            let v = if *by == Who::Prisoner { Voice::PRISONER } else { Voice::INSPECTOR };
            (v, own(*by), pieces.iter().collect())
        }
        Event::Told { to, pieces, .. } => (Voice::INTERPRETER, own(*to), pieces.iter().collect()),
        Event::Voice { to, words, .. } => (Voice::INTERPRETER, own(*to), vec![words]),
        _ => return None,
    };
    let mut h = Heard::default();
    for p in pieces.iter().filter(|p| p.words.contains(char::is_alphanumeric)) {
        let u = say(&p.words, tongue, &voice, manner(p), |w| w.starts_with(char::is_uppercase));
        h.words.extend(u.words.iter().map(|w| w + h.seconds));
        h.seconds += u.seconds();
        // As many mouths as there are seconds, or the next piece speaks with the lips of this one.
        h.mouth.extend(&u.mouth);
        h.mouth.resize((h.seconds * MOUTHS as f32).round() as usize, Mouth { open: 0.0, round: 0.0 });
    }
    (h.seconds > 0.0).then_some(h)
}

pub struct Rehearsal {
    pub night: Night,
    pub acting: Acting,
    pub moment: usize,
    pub time: f64,
    begun: f64,
    player: Player,
    players: players::Dice,
    dice: Dice,
    /// Clicks in a second.
    hurry: f32,
    voiced: bool,
    heard: Option<Heard>,
    think: f32,
}

impl Rehearsal {
    pub fn new(script: Arc<Script>, player: Player, seed: u64, hurry: f32, voiced: bool) -> Rehearsal {
        let night = Night::new(script);
        let mut r = Rehearsal {
            night,
            acting: Acting::new(seed),
            moment: 0,
            time: 0.0,
            begun: 0.0,
            player,
            players: players::Dice::new(seed + 1),
            dice: Dice::new(seed ^ 0xC11C),
            hurry,
            voiced,
            heard: None,
            think: 3.0,
        };
        r.listen();
        r
    }
    fn listen(&mut self) {
        self.heard =
            if self.voiced && self.moment < self.night.moments.len() { hear(&self.night, self.moment) } else { None };
        self.think = self.dice.within(1.0, 6.0) * if self.hurry > 0.0 { 0.4 } else { 1.0 };
    }
    /// How long the game leaves a moment on the page: `Playing::length` there. What somebody does stays until it has
    /// been read, and after your words nobody says anything for a while.
    fn length(&self) -> f32 {
        let heard = self.heard.as_ref().map(|h| h.seconds);
        let last = self.moment + 1 == self.night.moments.len();
        let reading = |words: &str| (0.6 + 0.22 * words.split_whitespace().count() as f32).max(2.0);
        match self.night.moments.get(self.moment).map(|m| &m.what) {
            Some(Event::Said { pieces, .. }) => match heard {
                Some(s) => s + if last { -0.13 } else { 0.12 },
                None => silent(&pieces.iter().collect::<Vec<_>>()),
            },
            Some(Event::Told { pieces, .. }) => {
                let beats = pieces.iter().map(|p| p.beats).sum::<u32>();
                heard.unwrap_or(0.5 + beats as f32 * 0.03).max(1.0) + self.landing()
            }
            Some(Event::Voice { words, .. }) => {
                heard.unwrap_or(0.5 + words.beats as f32 * 0.03).max(1.0) + self.landing()
            }
            Some(Event::Did { text, .. }) => reading(text),
            Some(Event::Shown { .. }) => 1.4,
            Some(Event::Tape(_) | Event::Silence { .. }) => reading(""),
            None => self.think,
        }
    }
    /// `Playing::landing` of the game.
    fn landing(&self) -> f32 {
        let i = self.moment;
        let both = [Who::Prisoner, Who::Inspector].map(|w| self.night.mind(w));
        let noticed = both.iter().any(|m| m.clashes.iter().any(|c| c.found as usize == i));
        let felt = both.iter().any(|m| m.feelings.iter().any(|f| f.moment as usize == i && f.by != 0));
        let next = self.night.moments.get(i + 1).map(|m| &m.what);
        let does = matches!(next, Some(Event::Did { .. } | Event::Silence { .. } | Event::Tape(_)));
        match (noticed, felt, does) {
            (true, _, false) => 1.5,
            (true, _, true) => 0.6,
            (_, true, false) => 1.1,
            (_, _, false) => 0.7,
            _ => -0.6,
        }
    }
    /// One refresh of a screen later. Nothing when the night has been over for a while.
    pub fn next(&mut self) -> Option<&Frame> {
        // No screen is quite regular.
        let dt = self.dice.within(0.012, 0.045);
        self.time += dt as f64;
        let mut since = (self.time - self.begun) as f32;
        let last = self.night.moments.len();
        if self.moment < last && self.dice.chance(self.hurry * dt) {
            self.moment = last;
            self.begun = self.time;
            since = 0.0;
            self.listen();
        } else if since > self.length() {
            if self.moment < last {
                self.begun += self.length() as f64;
                self.moment += 1;
            } else if self.night.current.is_some() {
                let c = players::choose(self.player, &self.night, &mut self.players);
                self.night.choose(&c).unwrap();
                self.begun = self.time;
            } else {
                return None;
            }
            since = (self.time - self.begun) as f32;
            self.listen();
        }
        let speech = self.heard.as_ref().map(|h| Speech { seconds: h.seconds, mouth: &h.mouth, words: &h.words });
        Some(self.acting.at(&Now { night: &self.night, moment: self.moment, since, speech }, self.time))
    }
}

/// A script in which people do everything there is to do: `text` with a beat for every word and both people, in
/// an order that depends on `seed`.
pub fn everything(text: &str, seed: u64) -> String {
    let mut d = Dice::new(seed);
    let mut beats = vec![];
    for (n, w) in GESTURES.iter().enumerate() {
        for who in ["inspector", "prisoner"] {
            beats.push(format!("beat all.{who}.{n}\n  by {who}\n  does {w}\n  text .\n\n"));
        }
    }
    for i in (1..beats.len()).rev() {
        beats.swap(i, d.below(i + 1));
    }
    format!("{text}\n\n{}", beats.concat())
}
