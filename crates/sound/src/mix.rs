//! Puts everything that sounds at once into two ears, with the walls of the room.

use std::collections::VecDeque;

use crate::room::Air;
use crate::synth::RATE;
use crate::track::Track;

/// How long somebody takes to fall silent, or to go on: too short to notice, too long to click.
const FADE: f32 = 0.03;

/// Where something is, from your chair: -1 is left, 1 is right.
struct Playing {
    track: Track,
    at: usize,
    pan: f32,
    loud: f32,
    /// How much of it comes back from the walls.
    wet: f32,
    speech: bool,
    /// Fading out before it is over.
    leaving: bool,
    /// How far it is faded in, 0 to 1. A line that is held is at 0 and stays where it is.
    fade: f32,
}

impl Playing {
    fn next(&mut self) -> f32 {
        let down = self.leaving || self.track.needle.held();
        if down && self.fade <= 0.0 {
            return 0.0;
        }
        let was = self.fade;
        self.fade = (was + if down { -1.0 } else { 1.0 } / (FADE * RATE as f32)).clamp(0.0, 1.0);
        let x = self.track.get(self.at);
        self.at += 1;
        if self.fade <= 0.0 && !self.leaving {
            // What went by while it faded comes again, so that nothing is lost.
            self.at = self.at.saturating_sub((FADE * RATE as f32) as usize);
        }
        x * self.fade * self.loud
    }
    fn over(&self) -> bool {
        self.at >= self.track.len() || self.leaving && self.fade <= 0.0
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

pub struct Mixer {
    playing: Vec<Playing>,
    pub air: Air,
    walls: Walls,
    /// 0 to 1, as set by the player.
    pub volume: f32,
    smooth: f32,
}

impl Default for Mixer {
    fn default() -> Mixer {
        Mixer { playing: vec![], air: Air::default(), walls: Walls::new(), volume: 0.8, smooth: 0.0 }
    }
}

impl Mixer {
    pub fn new(volume: f32) -> Mixer {
        Mixer { volume, ..Default::default() }
    }
    /// A noise. It goes on until it is over, whoever talks.
    pub fn play(&mut self, sound: impl Into<Track>, pan: f32, loud: f32) {
        self.add(sound.into(), pan, loud, 0.3, false);
    }
    /// Somebody talks. Whoever was talking stops. The line can be held and asked how far it is by its needle.
    pub fn speak(&mut self, line: impl Into<Track>, pan: f32, loud: f32) {
        self.hush();
        self.add(line.into(), pan, loud, 0.22, true);
    }
    fn add(&mut self, track: Track, pan: f32, loud: f32, wet: f32, speech: bool) {
        self.playing.push(Playing { track, at: 0, pan, loud, wet, speech, leaving: false, fade: 1.0 });
    }
    pub fn hush(&mut self) {
        for p in self.playing.iter_mut().filter(|p| p.speech) {
            p.leaving = true;
        }
    }
    pub fn talking(&self) -> bool {
        self.playing.iter().any(|p| p.speech && !p.leaving)
    }
    /// How many things are sounding or waiting to.
    pub fn busy(&self) -> usize {
        self.playing.len()
    }
    /// Time goes by and nobody hears it: there is no loudspeaker.
    pub fn pass(&mut self, seconds: f32) {
        for p in &mut self.playing {
            if !p.track.needle.held() {
                p.at += (seconds * RATE as f32) as usize;
            }
            p.track.needle.unheard();
        }
        self.playing.retain(|p| !p.over() && !p.leaving);
    }
    /// Tell every line how far it has been heard. `late` is how long what was just mixed takes to reach the ear.
    pub fn report(&self, late: f32) {
        for p in &self.playing {
            p.track.needle.report(p.at as f32 / RATE as f32 - late);
        }
    }

    /// The next moment, for the left ear and the right.
    pub fn next(&mut self) -> (f32, f32) {
        let (mut l, mut r, mut wet) = (0.0, 0.0, 0.0);
        for p in &mut self.playing {
            let x = p.next();
            let a = (p.pan + 1.0) * std::f32::consts::FRAC_PI_4;
            l += x * a.cos();
            r += x * a.sin();
            wet += x * p.wet;
        }
        self.playing.retain(|p| !p.over());
        let (wl, wr) = self.walls.run(wet);
        let (al, ar) = self.air.next();
        self.smooth += (self.volume * self.volume - self.smooth) * 0.002;
        let top = |x: f32| {
            let y = x * self.smooth * 1.6;
            y / (1.0 + y * y * y * y).sqrt().sqrt()
        };
        (top(l + wl * 0.35 + al), top(r + wr * 0.35 + ar))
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
        assert!((at(&held, 59_000) - 10_000.0 / RATE as f32).abs() < 0.002, "it stands still");
        assert!(
            (at(&held, 70_000) - at(&held, 59_000) - 10_000.0 / RATE as f32).abs() < 0.06,
            "and goes on from there"
        );
        assert!(straight[RATE * 2].is_none(), "nobody hears what is over");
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
    fn silence_when_turned_all_the_way_down() {
        let mut m = Mixer { volume: 0.0, ..Default::default() };
        m.play(vec![0.9; 4000], 0.0, 1.0);
        assert!((0..4000).all(|_| m.next() == (0.0, 0.0)));
    }
}
