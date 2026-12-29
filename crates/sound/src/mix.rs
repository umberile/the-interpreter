//! Puts everything that sounds at once into two ears, with the walls of the room.

use std::collections::VecDeque;

use crate::room::Air;
use crate::synth::RATE;
use crate::track::{Tag, Track};

/// How long somebody takes to fall silent, or to go on: too short to notice, too long to click.
const FADE: f32 = 0.03;

/// How much louder the plainest voice is than it was made, with the volume at 80.
const LEVEL: f32 = 1.024;
/// Decibels from one end of the volume to the other: 3 for every step of ten.
const SPAN: f32 = 30.0;
/// How far ahead the loudest moments are seen coming.
const AHEAD: usize = RATE / 200;

/// Water does not run for longer than this without a word about it, in samples: somebody may think for long, but
/// nobody has to hear it for ever if it is forgotten.
const RUNS: usize = 1200 * RATE;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Noise,
    /// Only one person talks at a time.
    Speech,
    /// Something to hear while the volume is set.
    Sample,
}

/// How loud a setting of the volume is. An ear counts in doublings, so every step is the same number of decibels,
/// and only nothing is nothing.
pub fn gain(volume: f32) -> f32 {
    if volume < 0.005 { 0.0 } else { LEVEL * 10f32.powf((volume.min(1.0) - 0.8) * SPAN / 20.0) }
}

/// Where something is, from your chair: -1 is left, 1 is right.
struct Playing {
    track: Track,
    at: usize,
    pan: f32,
    loud: f32,
    /// How much of it comes back from the walls.
    wet: f32,
    kind: Kind,
    /// Fading out before it is over.
    leaving: bool,
    /// How far it is faded in, 0 to 1. A line that is held is at 0 and stays where it is.
    fade: f32,
    /// For what has no end: how many samples it goes on when nobody asks for it again.
    left: usize,
}

impl Playing {
    fn next(&mut self, patient: bool) -> f32 {
        if !patient && !self.track.ready(self.at) {
            // It is not made yet. It has not begun, or it takes up again where it is.
            self.fade = 0.0;
            return 0.0;
        }
        let down = self.leaving || self.track.needle.held();
        if down && self.fade <= 0.0 {
            return 0.0;
        }
        if self.track.tag == Tag::Runs && self.at >= self.track.lead {
            self.left -= 1;
            self.leaving |= self.left == 0;
        }
        let was = self.fade;
        // Water needs a moment, a voice does not.
        let long = if self.track.tag == Tag::Runs { 12.0 * FADE } else { FADE };
        self.fade = (was + if down { -1.0 } else { 1.0 } / (long * RATE as f32)).clamp(0.0, 1.0);
        let x = self.track.get(self.at);
        self.at += 1;
        if self.fade <= 0.0 && !self.leaving {
            // What went by while it faded comes again, so that nothing is lost.
            self.at = self.at.saturating_sub((FADE * RATE as f32) as usize);
        }
        x * self.fade * self.loud
    }
    fn over(&self) -> bool {
        self.track.over(self.at) || self.leaving && self.fade <= 0.0
    }
}

/// Tiled walls, a low ceiling, not much in it.
struct Walls {
    lines: [(VecDeque<f32>, f32, f32); 6],
}

impl Walls {
    fn new() -> Walls {
        let ms = [11.3, 17.9, 23.7, 29.1, 37.3, 43.7];
        Walls {
            lines: ms.map(|m| (VecDeque::from(vec![0.0; (m * RATE as f32 / 1000.0) as usize]), 0.0, 0.72 - m * 0.004)),
        }
    }
    fn run(&mut self, x: f32) -> (f32, f32) {
        let outs: Vec<f32> = self.lines.iter().map(|l| l.0[0]).collect();
        let sum: f32 = outs.iter().sum::<f32>() * (2.0 / 6.0);
        for (i, (line, dull, back)) in self.lines.iter_mut().enumerate() {
            line.pop_front();
            // Each wall sends back everything it did not hear itself, a little duller.
            let y = (outs[i] - sum) * *back;
            *dull += (y - *dull) * 0.42;
            line.push_back(x + *dull);
        }
        (outs[0] - outs[2] + outs[4], outs[1] - outs[3] + outs[5])
    }
}

/// Turns loud moments down before they come, so that a shout is loud and never cracks.
struct Guard {
    line: VecDeque<(f32, f32)>,
    /// How far everything is turned down now, and how far it has to be.
    now: f32,
    need: f32,
    wait: usize,
}

impl Guard {
    fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        const TOP: f32 = 0.92;
        let need = (TOP / l.abs().max(r.abs()).max(TOP)).min(1.0);
        if need <= self.need {
            (self.need, self.wait) = (need, AHEAD + RATE / 100);
        } else if self.wait > 0 {
            self.wait -= 1;
        } else {
            self.need += (1.0 - self.need) * 0.0002;
        }
        self.now += (self.need - self.now) * if self.need < self.now { 5.0 / AHEAD as f32 } else { 0.001 };
        self.line.push_back((l, r));
        let (l, r) = self.line.pop_front().unwrap_or_default();
        let end = |x: f32| (x * self.now).clamp(-0.999, 0.999);
        (end(l), end(r))
    }
}

pub struct Mixer {
    playing: Vec<Playing>,
    pub air: Air,
    walls: Walls,
    guard: Guard,
    /// Wait for sounds that are still being made. A film does.
    patient: bool,
    /// 0 to 1, as set by the player.
    pub volume: f32,
    smooth: f32,
    /// Nobody is there: nothing sounds and nothing goes by. How far it is awake, 0 to 1.
    resting: bool,
    awake: f32,
}

impl Default for Mixer {
    fn default() -> Mixer {
        Mixer {
            playing: vec![],
            air: Air::default(),
            walls: Walls::new(),
            guard: Guard { line: vec![(0.0, 0.0); AHEAD].into(), now: 1.0, need: 1.0, wait: 0 },
            patient: true,
            volume: 0.8,
            smooth: 0.0,
            resting: false,
            awake: 1.0,
        }
    }
}

impl Mixer {
    pub fn new(volume: f32) -> Mixer {
        Mixer { volume, ..Default::default() }
    }
    /// For a loudspeaker: it cannot wait for a sound that is still being made.
    pub fn live(volume: f32) -> Mixer {
        Mixer { volume, patient: false, ..Default::default() }
    }
    /// A noise. It goes on until it is over, whoever talks. What runs, like a tap, goes on until it is turned off.
    pub fn play(&mut self, sound: impl Into<Track>, pan: f32, loud: f32) {
        let track = sound.into();
        let runs = |p: &&mut Playing| p.track.tag == Tag::Runs && !p.leaving;
        match (track.tag, self.playing.iter_mut().find(runs)) {
            (Tag::Runs, Some(p)) => {
                p.left = RUNS;
                return;
            }
            (Tag::Stops, None) => return,
            (Tag::Stops, Some(p)) => p.leaving = true,
            _ => {}
        }
        self.add(track, pan, loud, 0.3, Kind::Noise);
    }
    /// Something to judge the volume by. It is heard even while a line is held, and only the last one is.
    pub fn sample(&mut self, sound: impl Into<Track>, pan: f32, loud: f32) {
        self.end(Kind::Sample);
        self.add(sound.into(), pan, loud, 0.22, Kind::Sample);
    }
    /// Somebody talks. Whoever was talking stops. The line can be held and asked how far it is by its needle.
    pub fn speak(&mut self, line: impl Into<Track>, pan: f32, loud: f32) {
        self.hush();
        self.add(line.into(), pan, loud, 0.22, Kind::Speech);
    }
    fn add(&mut self, track: Track, pan: f32, loud: f32, wet: f32, kind: Kind) {
        let fade = if track.tag == Tag::Runs { 0.0 } else { 1.0 };
        self.playing.push(Playing { track, at: 0, pan, loud, wet, kind, leaving: false, fade, left: RUNS });
    }
    pub fn hush(&mut self) {
        self.end(Kind::Speech);
    }
    fn end(&mut self, kind: Kind) {
        for p in self.playing.iter_mut().filter(|p| p.kind == kind) {
            p.leaving = true;
        }
    }
    pub fn talking(&self) -> bool {
        self.playing.iter().any(|p| p.kind == Kind::Speech && !p.leaving)
    }
    /// How many things are sounding or waiting to.
    pub fn busy(&self) -> usize {
        self.playing.len()
    }
    /// Everything stops where it is, and goes on from there when it is told so again.
    pub fn rest(&mut self, on: bool) {
        self.resting = on;
    }
    /// Time goes by and nobody hears it: there is no loudspeaker.
    pub fn pass(&mut self, seconds: f32) {
        if self.resting {
            return;
        }
        for p in &mut self.playing {
            if !p.track.needle.held() {
                p.at += (seconds * RATE as f32) as usize;
            }
            p.track.needle.unheard();
        }
        self.playing.retain(|p| !p.over() && !p.leaving);
        self.air.key = None;
    }
    /// Tell every line how far it has been heard. `late` is how long what was just mixed takes to reach the ear.
    pub fn report(&self, late: f32) {
        for p in &self.playing {
            p.track.needle.report(p.at.saturating_sub(AHEAD) as f32 / RATE as f32 - late);
        }
    }

    /// The next moment, for the left ear and the right.
    pub fn next(&mut self) -> (f32, f32) {
        // Twice as long as a line that is held needs, so that it has gone back to where it was before all stops.
        let step = 0.5 / (FADE * RATE as f32);
        self.awake = (self.awake + if self.resting { -step } else { step }).clamp(0.0, 1.0);
        if self.resting && self.awake <= 0.0 {
            return (0.0, 0.0);
        }
        let (mut l, mut r, mut wet) = (0.0, 0.0, 0.0);
        for p in &mut self.playing {
            let x = p.next(self.patient);
            let a = (p.pan + 1.0) * std::f32::consts::FRAC_PI_4;
            l += x * a.cos();
            r += x * a.sin();
            wet += x * p.wet;
        }
        self.playing.retain(|p| !p.over());
        // The motor starts and stops when the key does, and the hand needs a moment to get there.
        self.air.key = self.playing.iter().find_map(|p| match p.track.tag {
            Tag::Key(on, at) if p.at < at => Some(!on),
            _ => None,
        });
        let (wl, wr) = self.walls.run(wet);
        let (al, ar) = self.air.next();
        let goal = gain(self.volume);
        self.smooth += (goal - self.smooth) * 0.002;
        if goal == 0.0 && self.smooth < 1e-5 {
            self.smooth = 0.0;
        }
        let loud = self.smooth * self.awake;
        self.guard.run((l + wl * 0.35 + al) * loud, (r + wr * 0.35 + ar) * loud)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_never_clips_or_blows_up() {
        let mut m = Mixer { volume: 1.0, ..Default::default() };
        for k in 0..12 {
            m.play((0..RATE).map(|i| (i as f32 * 0.05 * (k + 1) as f32).sin()).collect::<Vec<_>>(), 0.0, 1.0);
        }
        let x: Vec<(f32, f32)> = (0..RATE * 3).map(|_| m.next()).collect();
        assert!(x.iter().all(|(l, r)| l.abs() < 1.0 && r.abs() < 1.0));
        let end: f32 = x[RATE * 5 / 2..].iter().map(|x| x.0.abs()).fold(0.0, f32::max);
        assert!(end < 0.1, "the walls go quiet again: {end}");
    }

    #[test]
    fn left_is_left_and_nobody_talks_over_anybody() {
        let mut m = Mixer { volume: 1.0, ..Default::default() };
        m.speak(vec![0.5; RATE], -0.8, 1.0);
        let x: Vec<(f32, f32)> = (0..2000).map(|_| m.next()).collect();
        assert!(x[1999].0 > 2.0 * x[1999].1);
        m.speak(vec![0.5; RATE], 0.8, 1.0);
        for _ in 0..RATE / 20 {
            m.next();
        }
        assert_eq!(m.playing.len(), 1);
        assert!(m.talking());
    }

    #[test]
    fn a_line_that_is_held_goes_on_where_it_was() {
        // A line that counts its own samples.
        let line: Vec<f32> = (0..RATE).map(|i| i as f32 / RATE as f32 * 0.5).collect();
        let play = |stops: &[(usize, bool)]| {
            let mut m = Mixer { volume: 1.0, ..Default::default() };
            let t = Track::from(line.clone());
            let needle = t.needle.clone();
            m.speak(t, 0.0, 1.0);
            let mut heard = vec![];
            for i in 0..RATE * 3 {
                if let Some((_, on)) = stops.iter().find(|s| s.0 == i) {
                    needle.hold(*on);
                }
                m.next();
                m.report(0.0);
                heard.push(needle.at());
            }
            assert_eq!(m.busy(), 0, "it is over in the end");
            heard
        };
        let straight = play(&[]);
        let held = play(&[(10_000, true), (60_000, false)]);
        let at = |v: &[Option<f32>], i: usize| v[i].unwrap();
        assert!((at(&straight, 20_000) - 20_000.0 / RATE as f32).abs() < 0.06);
        assert!((at(&held, 59_000) - (10_000 - AHEAD) as f32 / RATE as f32).abs() < 0.002, "it stands still");
        assert!(
            (at(&held, 70_000) - at(&held, 59_000) - 10_000.0 / RATE as f32).abs() < 0.06,
            "and goes on from there"
        );
        assert!(straight[RATE * 2].is_none(), "nobody hears what is over");
    }

    #[test]
    fn a_room_that_rests_goes_on_where_it_was() {
        // Somebody talks, a noise that lasts, and the hum of the room, with and without a break of half a minute.
        let play = |away: usize| {
            let mut m = Mixer::new(1.0);
            m.air.tape = true;
            let line = Track::from((0..RATE).map(|i| (i as f32 * 0.05).sin() * 0.3).collect::<Vec<_>>());
            let needle = line.needle.clone();
            m.speak(line, 0.5, 1.0);
            m.play(vec![0.1; RATE * 2], -0.5, 1.0);
            (0..RATE / 2).for_each(|_| _ = m.next());
            if away > 0 {
                m.rest(true);
                needle.hold(true);
                let x: Vec<(f32, f32)> = (0..away).map(|_| m.next()).collect();
                m.pass(30.0);
                assert!(x[RATE / 10..].iter().all(|x| *x == (0.0, 0.0)), "it is quiet");
                let jump = x.windows(2).map(|w| (w[0].0 - w[1].0).abs()).fold(0.0, f32::max);
                assert!(jump < 0.03, "without a click: {jump}");
                m.report(0.0);
                m.rest(false);
                needle.hold(false);
            }
            let at = needle.at().unwrap_or(0.0);
            let left = (0usize..).find(|_| (m.next(), m.busy()).1 == 0).unwrap();
            (at, left)
        };
        let (straight, away) = (play(0), play(RATE * 30));
        assert!((away.0 - 0.5).abs() < 0.05, "the line stands at {}", away.0);
        assert!(straight.1.abs_diff(away.1) < RATE / 10, "nothing was lost: {} and {}", straight.1, away.1);
    }

    #[test]
    fn nothing_piles_up_when_nobody_hears_it() {
        let mut m = Mixer::new(0.8);
        for _ in 0..200 {
            m.speak(vec![0.1; RATE * 4], 0.5, 1.0);
            m.play(vec![0.1; RATE], 0.0, 1.0);
            m.pass(4.0);
            assert!(m.busy() <= 2, "{}", m.busy());
        }
    }

    #[test]
    fn every_step_of_the_volume_is_as_big_as_the_next() {
        let level = |v: f32| {
            let mut m = Mixer::new(v);
            let tone = |i: usize| (i as f32 * 0.05).sin() * 0.2;
            m.play((0..RATE).map(tone).collect::<Vec<_>>(), 0.0, 1.0);
            let x: Vec<f32> = (0..RATE).map(|_| m.next().0).skip(RATE / 2).collect();
            10.0 * (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).log10()
        };
        let steps: Vec<f32> = (1..=10).map(|k| level(k as f32 / 10.0)).collect();
        for w in steps.windows(2) {
            assert!((2.7..3.3).contains(&(w[1] - w[0])), "{steps:?}");
        }
    }

    #[test]
    fn a_shout_is_turned_down_before_it_cracks() {
        let mut m = Mixer::new(1.0);
        let burst = |i: usize| (i as f32 * 0.08).sin() * if i > 9_000 && i < 14_000 { 1.4 } else { 0.1 };
        m.play((0..RATE).map(burst).collect::<Vec<_>>(), -1.0, 1.0);
        let x: Vec<f32> = (0..RATE).map(|_| m.next().0).collect();
        assert!(x.iter().all(|x| x.abs() < 0.97), "{}", x.iter().fold(0.0f32, |a, x| a.max(x.abs())));
        assert!(x[9_500..13_000].iter().any(|x| x.abs() > 0.8), "it is still loud");
    }

    #[test]
    fn silence_when_turned_all_the_way_down() {
        let mut m = Mixer { volume: 0.0, ..Default::default() };
        m.play(vec![0.9; 4000], 0.0, 1.0);
        assert!((0..4000).all(|_| m.next() == (0.0, 0.0)));
    }
}
