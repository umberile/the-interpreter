//! A gesture written down: what each hand, the body, the face, the eyes and the things on the table do, and
//! when. Seconds from the start. Nothing here knows about the night.

use crate::hold::Hold;
use crate::look::Look;
use crate::things::Handling;
use glam::Vec3;

/// How something gets from where it was to where it goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pace {
    /// Starts gently, lands gently.
    Soft,
    /// Pulls back a little, is quick, and lands.
    Quick,
    /// Slows down for a long time before it arrives.
    Late,
    /// Falls: slow at first and stopped by what it meets.
    Fall,
    Even,
}

pub fn curve(p: Pace, u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    match p {
        Pace::Soft => u * u * u * (u * (u * 6.0 - 15.0) + 10.0),
        Pace::Quick => {
            // Back a little first, most of the way in the middle third.
            let v = u * u * (3.0 - 2.0 * u);
            let w = v * v * (3.0 - 2.0 * v);
            w - 0.09 * (std::f32::consts::PI * (u * 1.6).min(1.0)).sin() * (1.0 - u)
        }
        Pace::Late => 1.0 - (1.0 - u).powi(3),
        Pace::Fall => u * u,
        Pace::Even => u,
    }
}

/// From `at` on, over `over` seconds, to `to`. Stays there until the next one.
#[derive(Clone, Copy, Debug)]
pub struct Cue<T> {
    pub at: f32,
    pub over: f32,
    pub to: T,
    pub pace: Pace,
}

/// Where eyes go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At {
    Other,
    /// Their face, but the way actors do it: a little to your side of it, so that you see the face of who looks.
    Past,
    You,
    /// Your mouth, while you translate.
    Mouth,
    /// A place in the room (for the person on the left, as everything in a score).
    Spot(Vec3),
    /// Their own hands, wherever they are.
    Hands,
    Tape,
    Window,
    /// The sheet she writes on; for him, whatever lies on the table.
    Paper,
    /// Nothing: past the table's edge.
    Nowhere,
}

/// Eyes, and how much of the way the head goes with them: 0 only the eyes, however far they get, a little a
/// sidelong look, 1 full face.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Gaze {
    pub at: At,
    pub turn: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Score {
    /// The word it plays, for reports.
    pub name: &'static str,
    pub len: f32,
    /// Far hand, near hand. `None` is home: back to how they sit.
    pub hands: [Vec<Cue<Option<Hold>>>; 2],
    /// Added to how they sit.
    pub body: Vec<Cue<Look>>,
    pub eyes: Vec<(f32, Option<Gaze>)>,
    pub things: Vec<(f32, Handling)>,
    /// No blinking and hardly any breath between these times.
    pub still: Option<(f32, f32)>,
    /// A shake in the hands, in centimetres.
    pub shake: f32,
    /// Something is in a hand, and from here on it is put away. A gesture that is cut short goes on from there.
    pub away: Option<f32>,
    /// Here it stands still until they speak, do something else or have had enough of it: a hand held out stays out.
    pub holds: Option<f32>,
    /// When a pencil writes in it, and for how long.
    pub ink: (f32, f32),
    /// Covers the mouth or fills it: nobody speaks like that.
    pub veiled: bool,
    /// Its eyes come before anybody else's, and the head is quick to follow.
    pub fixed: bool,
}

impl Score {
    pub fn new(len: f32) -> Score {
        Score { len, ..Default::default() }
    }
    /// It leaves the hands where they are: a look, a nod.
    pub fn empty_handed(&self) -> bool {
        self.hands.iter().all(|h| h.is_empty()) && self.things.is_empty()
    }
    pub fn hand(mut self, side: usize, at: f32, over: f32, to: Hold) -> Score {
        self.hands[side].push(Cue { at, over, to: Some(to), pace: Pace::Soft });
        self
    }
    pub fn hand_by(mut self, side: usize, at: f32, over: f32, to: Hold, pace: Pace) -> Score {
        self.hands[side].push(Cue { at, over, to: Some(to), pace });
        self
    }
    pub fn home(mut self, side: usize, at: f32, over: f32) -> Score {
        self.hands[side].push(Cue { at, over, to: None, pace: Pace::Soft });
        self
    }
    pub fn both(self, at: f32, over: f32, far: Hold, near: Hold) -> Score {
        self.hand(0, at, over, far).hand(1, at, over, near)
    }
    pub fn both_home(self, at: f32, over: f32) -> Score {
        self.home(0, at, over).home(1, at + 0.08, over)
    }
    pub fn body(mut self, at: f32, over: f32, to: Look) -> Score {
        self.body.push(Cue { at, over, to, pace: Pace::Soft });
        self
    }
    pub fn body_by(mut self, at: f32, over: f32, to: Look, pace: Pace) -> Score {
        self.body.push(Cue { at, over, to, pace });
        self
    }
    pub fn eyes(mut self, at: f32, to: At, turn: f32) -> Score {
        self.eyes.push((at, Some(Gaze { at: to, turn })));
        self
    }
    pub fn eyes_free(mut self, at: f32) -> Score {
        self.eyes.push((at, None));
        self
    }
    pub fn thing(mut self, at: f32, h: Handling) -> Score {
        self.things.push((at, h));
        self
    }
    pub fn holds(mut self, at: f32) -> Score {
        self.holds = Some(at);
        self
    }
    pub fn still(mut self, from: f32, to: f32) -> Score {
        self.still = Some((from, to));
        self
    }
    pub fn away(mut self, t: f32) -> Score {
        self.away = Some(t);
        self
    }
    pub fn veiled(mut self) -> Score {
        self.veiled = true;
        self
    }
    pub fn fixed(mut self) -> Score {
        self.fixed = true;
        self
    }
    /// Everything later, to make room for something before it.
    pub fn after(mut self, d: f32, first: Score) -> Score {
        for s in 0..2 {
            self.hands[s].iter_mut().for_each(|c| c.at += d);
        }
        self.body.iter_mut().for_each(|c| c.at += d);
        self.eyes.iter_mut().for_each(|c| c.0 += d);
        self.things.iter_mut().for_each(|c| c.0 += d);
        self.still = self.still.map(|(a, b)| (a + d, b + d));
        self.holds = self.holds.map(|t| t + d);
        self.away = self.away.map(|a| a + d);
        self.len += d;
        // What the first one would still have done after that does not happen.
        let mut first = first;
        (0..2).for_each(|s| first.hands[s].retain(|c| c.at < d));
        first.body.retain(|c| c.at < d);
        first.eyes.retain(|c| c.0 < d);
        first.things.retain(|c| c.0 < d);
        for s in 0..2 {
            first.hands[s].append(&mut self.hands[s]);
        }
        first.body.append(&mut self.body);
        first.eyes.append(&mut self.eyes);
        first.things.append(&mut self.things);
        (self.hands, self.body, self.eyes, self.things) = (first.hands, first.body, first.eyes, first.things);
        self.ink.0 += d;
        self
    }

    /// What the body adds at `t`.
    pub fn body_at(&self, t: f32) -> Look {
        let mut now = Look::ZERO;
        for c in &self.body {
            if t <= c.at {
                break;
            }
            now = now.mix(&c.to, curve(c.pace, (t - c.at) / c.over.max(1e-3)));
        }
        now
    }
    /// The cue a hand is following at `t`, and its number.
    pub fn hand_at(&self, side: usize, t: f32) -> Option<(usize, &Cue<Option<Hold>>)> {
        self.hands[side].iter().enumerate().take_while(|(_, c)| c.at <= t + 1e-3).last()
    }
    pub fn eyes_at(&self, t: f32) -> Option<Gaze> {
        self.eyes.iter().take_while(|e| e.0 <= t + 1e-3).last().and_then(|e| e.1)
    }
}
