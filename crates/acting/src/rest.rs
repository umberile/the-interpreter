//! How somebody is when nothing is asked of them. What the simulation says they feel becomes a way to sit and
//! a face, and it takes its time: nobody changes from one second to the next because a number did.

use crate::look::{Look, Mood, mood};
use interp_sim::{Feel, Mind, Who};

/// What is in somebody's heart at a moment of the night, as shares of the six moods.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heart {
    /// Fear, doubt, anger, grief, relief: 0 is none of it, and together they never fill a face.
    pub share: [f32; 5],
    pub tired: f32,
    /// 0 calm, 1 terrified: breath and blinking.
    pub alarm: f32,
}
const KINDS: [Mood; 5] = [Mood::Fear, Mood::Doubt, Mood::Anger, Mood::Grief, Mood::Relief];
/// The strongest a lasting mood gets. The rest of the way is for moments.
const FULL: f32 = 0.72;

/// What somebody feels after the first `moments` moments of the night.
pub fn heart(mind: &Mind, who: Who, moments: u32) -> Heart {
    let f = |k: Feel| {
        let n: i32 = mind.feelings.iter().filter(|x| x.feel == k && x.moment < moments).map(|x| x.by).sum();
        n.clamp(-9, 9) as f32 / 9.0
    };
    // What they hold against you, and have not let go of.
    let open: i32 =
        mind.clashes.iter().filter(|c| c.found < moments && !c.settled).map(|c| c.blame_on(Who::Interpreter)).sum();
    let open = (open.max(0) as f32 / 8.0).min(1.0);
    let ease = f(Feel::Trust).max(0.0) * 0.5 + f(Feel::Hope).max(0.0) * 0.5;
    let his = who == Who::Prisoner;
    // Where the night begins for them.
    let (fear, tired) = if his { (0.30, 0.1) } else { (0.0, 0.32) };
    let fear = fear + f(Feel::Fear) * 0.75 - ease * 0.35;
    let anger = f(Feel::Anger) * 0.85 - f(Feel::Respect).max(0.0) * 0.15;
    let grief = f(Feel::Grief) * 0.85;
    let relief = ease * 0.8 - f(Feel::Fear).max(0.0) * 0.2 - f(Feel::Anger).max(0.0) * 0.2;
    let doubt = open * 0.55 - f(Feel::Trust) * 0.25;
    let mut share = [fear, doubt, anger, grief, relief].map(|x: f32| x.clamp(0.0, FULL));
    let sum: f32 = share.iter().sum();
    if sum > FULL {
        share = share.map(|x| x * FULL / sum);
    }
    let alarm = (0.12 + share[0] * 1.1 + share[2] * 0.4).clamp(0.0, 1.0);
    Heart { share, tired: (tired + f(Feel::Tired) * 0.7).clamp(0.0, 1.0), alarm }
}

impl Heart {
    /// How they hold themselves with that.
    pub fn look(&self, who: Who) -> Look {
        let calm = mood(who, Mood::Patience);
        let mut l = calm;
        for (k, m) in KINDS.iter().enumerate() {
            l = l.plus(&mood(who, *m).less(&calm), self.share[k]);
        }
        l.plus(&tired(who), self.tired)
    }
    /// The mood there is most of, if there is enough of it to change how somebody sits.
    pub fn top(&self) -> Mood {
        let k = (0..5).max_by(|a, b| self.share[*a].total_cmp(&self.share[*b])).unwrap();
        if self.share[k] > 0.24 { KINDS[k] } else { Mood::Patience }
    }
    /// How likely each way of sitting is (see `sit`).
    pub fn sits(&self, who: Who) -> [f32; 7] {
        let [fear, doubt, anger, grief, relief] = self.share;
        let calm = (0.7 - self.share.iter().sum::<f32>()).max(0.0);
        if who == Who::Prisoner {
            [
                0.6 * calm + 0.35 * relief + 0.2 * doubt,
                0.5 * calm + 0.4 * doubt,
                1.0 * fear + 0.3 * doubt,
                0.9 * fear,
                1.6 * anger,
                1.5 * grief + 0.15 * fear,
                1.3 * relief,
            ]
        } else {
            [
                0.35 * calm + 0.3 * doubt,
                0.9 * calm + 0.7 * doubt,
                0.6 * calm + 0.8 * doubt,
                0.75 * self.tired + 0.4 * grief,
                1.4 * anger,
                1.2 * grief + 0.8 * fear + 0.2 * self.tired,
                0.9 * relief,
            ]
        }
    }
}

/// Late: the weight on the arms, the lids on the eyes.
fn tired(who: Who) -> Look {
    let k = if who == Who::Inspector { 1.0 } else { 0.7 };
    Look::ZERO.plus(
        &Look {
            pitch: 4.0,
            neck: [9.0, 1.0],
            lean: [7.0, 0.5],
            lid: [-0.26, -0.28],
            lower: [-0.06; 2],
            corner: [-0.22; 2],
            brow_out: [-0.15; 2],
            shoulder: [-1.8, -1.2],
            breath: -0.25,
            ..Look::ZERO
        },
        k,
    )
}

/// A mood that arrives slowly.
#[derive(Clone, Debug)]
pub struct Rest {
    slow: Look,
    /// What is drawn: it follows in small steps, so that the picture can hold still.
    pub look: Look,
    pub heart: Heart,
    alarm: f32,
}

/// Prints between two of those steps.
const HOLD: i64 = 9;

impl Rest {
    pub fn new(who: Who, heart: Heart) -> Rest {
        let look = heart.look(who);
        Rest { slow: look, look, heart, alarm: heart.alarm }
    }
    pub fn step(&mut self, who: Who, print: i64, heart: Heart) {
        self.heart = heart;
        // Half of the way in about four seconds.
        self.slow = self.slow.mix(&heart.look(who), 0.015);
        self.alarm += (heart.alarm - self.alarm) * 0.04;
        if print % HOLD == 0 {
            self.look = self.slow;
        }
    }
    pub fn alarm(&self) -> f32 {
        self.alarm
    }
}
