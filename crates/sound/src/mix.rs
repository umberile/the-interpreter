//! Puts everything that sounds at once into two ears, with the walls of the room.

use std::collections::VecDeque;

use crate::room::Air;
use crate::synth::RATE;

/// Where something is, from your chair: -1 is left, 1 is right.
struct Playing {
    samples: Vec<f32>,
    at: usize,
    pan: f32,
    loud: f32,
    /// How much of it comes back from the walls.
    wet: f32,
    speech: bool,
    /// Fading out before it is over.
    leaving: Option<f32>,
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
    pub fn play(&mut self, samples: Vec<f32>, pan: f32, loud: f32) {
        self.playing.push(Playing { samples, at: 0, pan, loud, wet: 0.3, speech: false, leaving: None });
    }
    /// Somebody talks. Whoever was talking stops.
    pub fn speak(&mut self, samples: Vec<f32>, pan: f32, loud: f32) {
        self.hush();
        self.playing.push(Playing { samples, at: 0, pan, loud, wet: 0.22, speech: true, leaving: None });
    }
    pub fn hush(&mut self) {
        for p in self.playing.iter_mut().filter(|p| p.speech && p.leaving.is_none()) {
            p.leaving = Some(1.0);
        }
    }
    pub fn talking(&self) -> bool {
        self.playing.iter().any(|p| p.speech && p.leaving.is_none())
    }

    /// The next moment, for the left ear and the right.
    pub fn next(&mut self) -> (f32, f32) {
        let (mut l, mut r, mut wet) = (0.0, 0.0, 0.0);
        for p in &mut self.playing {
            let mut x = p.samples.get(p.at).copied().unwrap_or(0.0) * p.loud;
            p.at += 1;
            if let Some(g) = &mut p.leaving {
                *g -= 1.0 / (0.03 * RATE as f32);
                x *= g.max(0.0);
            }
            let a = (p.pan + 1.0) * std::f32::consts::FRAC_PI_4;
            l += x * a.cos();
            r += x * a.sin();
            wet += x * p.wet;
        }
        self.playing.retain(|p| p.at < p.samples.len() && p.leaving.is_none_or(|g| g > 0.0));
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
            m.play((0..RATE).map(|i| (i as f32 * 0.05 * (k + 1) as f32).sin()).collect(), 0.0, 1.0);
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
    fn silence_when_turned_all_the_way_down() {
        let mut m = Mixer { volume: 0.0, ..Default::default() };
        m.play(vec![0.9; 4000], 0.0, 1.0);
        assert!((0..4000).all(|_| m.next() == (0.0, 0.0)));
    }
}
