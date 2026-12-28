//! The room: what can be heard when nobody is talking, and the small noises
//! that hands and paper make.

use crate::synth::{Noise, RATE};

const R: f32 = RATE as f32;
use std::f32::consts::TAU;

/// One resonance, struck or fed with noise.
#[derive(Clone, Copy, Default)]
struct Ring {
    b: f32,
    c: f32,
    g: f32,
    y1: f32,
    y2: f32,
    x2: f32,
    x1: f32,
}

impl Ring {
    fn new(f: f32, width: f32) -> Ring {
        let r = (-std::f32::consts::PI * width / R).exp();
        Ring { b: 2.0 * r * (TAU * f / R).cos(), c: -r * r, g: (1.0 - r * r) * 0.5, ..Default::default() }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.g * (x - self.x2) + self.b * self.y1 + self.c * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Noises {
    /// The heavy key of the recorder going down.
    RecorderOn,
    /// The key coming up, and the reels running out.
    RecorderOff,
    /// A few words in pencil.
    Pencil,
    /// A sheet pushed across the table.
    Paper,
    /// A page of the notebook.
    Page,
    /// Somebody shifts their weight.
    Chair,
    /// A choice picked up.
    Tick,
    /// What did not fit.
    Low,
}

pub const NOISES: [Noises; 8] = [
    Noises::RecorderOn,
    Noises::RecorderOff,
    Noises::Pencil,
    Noises::Paper,
    Noises::Page,
    Noises::Chair,
    Noises::Tick,
    Noises::Low,
];

fn seconds(s: f32) -> usize {
    (s * R) as usize
}

/// Something hard hits something hard: a click and the box it is fixed to.
fn knock(out: &mut [f32], at: f32, strength: f32, tones: &[(f32, f32, f32)], n: &mut Noise) {
    let start = seconds(at);
    let mut rings: Vec<(Ring, f32)> = tones.iter().map(|(f, w, a)| (Ring::new(*f, *w), *a)).collect();
    for i in 0..(out.len() - start.min(out.len())).min(seconds(0.5)) {
        let t = i as f32 / R;
        let hit = n.next() * (-t * 900.0).exp() * 26.0 + if i == 0 { 30.0 } else { 0.0 };
        out[start + i] += rings.iter_mut().map(|(r, a)| r.run(hit) * *a).sum::<f32>() * strength;
    }
}

/// Dry rubbing: paper, cloth, graphite. `loud(t)` says how hard.
fn rub(out: &mut [f32], bands: &[(f32, f32, f32)], n: &mut Noise, grain: f32, loud: impl Fn(f32) -> f32) {
    let mut rings: Vec<(Ring, f32)> = bands.iter().map(|(f, w, a)| (Ring::new(*f, *w), *a)).collect();
    let mut g = 0.0f32;
    let mut hold = 0.0f32;
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / R;
        // Fibres catch and let go.
        hold -= 1.0;
        if hold <= 0.0 {
            hold = R / grain * (0.4 + 1.2 * n.next().abs());
            g = 0.35 + 0.65 * n.next().abs();
        }
        let x = n.next() * g * loud(t);
        *o += rings.iter_mut().map(|(r, a)| r.run(x) * *a).sum::<f32>();
    }
}

fn swell(t: f32, from: f32, to: f32) -> f32 {
    if t <= from || t >= to { 0.0 } else { ((t - from) / (to - from) * std::f32::consts::PI).sin() }
}

/// Make one of the small noises. `take` varies it a little.
pub fn noise(which: Noises, take: u32) -> Vec<f32> {
    let mut n = Noise::new(take.wrapping_mul(7919) ^ 0x9e37_79b9 ^ which as u32 * 65537);
    let vary = 1.0 + n.next() * 0.06;
    let level;
    let mut out;
    match which {
        Noises::RecorderOn => {
            out = vec![0.0; seconds(0.7)];
            let box_ =
                [(145.0 * vary, 30.0, 1.0), (310.0 * vary, 60.0, 0.7), (1250.0, 300.0, 0.5), (3300.0, 900.0, 0.5)];
            knock(&mut out, 0.0, 0.5, &box_, &mut n);
            knock(&mut out, 0.052 * vary, 1.0, &box_, &mut n);
            knock(&mut out, 0.081 * vary, 0.35, &[(2100.0, 300.0, 1.0), (5200.0, 900.0, 0.7)], &mut n);
            level = 0.42;
        }
        Noises::RecorderOff => {
            out = vec![0.0; seconds(0.6)];
            let box_ =
                [(165.0 * vary, 35.0, 1.0), (420.0 * vary, 80.0, 0.6), (1700.0, 400.0, 0.6), (3900.0, 900.0, 0.4)];
            knock(&mut out, 0.0, 1.0, &box_, &mut n);
            knock(&mut out, 0.038 * vary, 0.4, &box_, &mut n);
            level = 0.36;
        }
        Noises::Pencil => {
            out = vec![0.0; seconds(1.5)];
            // Seven to ten strokes, uneven, with a full stop.
            let mut strokes = vec![];
            let mut t = 0.03;
            for _ in 0..7 + (take % 4) {
                let len = 0.05 + 0.09 * n.next().abs();
                strokes.push((t, t + len, 0.5 + 0.5 * n.next().abs()));
                t += len + 0.02 + 0.07 * n.next().abs();
            }
            let end = t.min(1.3);
            rub(&mut out, &[(2600.0, 1500.0, 1.0), (5200.0, 2600.0, 0.6), (420.0, 240.0, 0.5)], &mut n, 900.0, |t| {
                strokes.iter().map(|(a, b, l)| swell(t, *a, *b) * l).sum()
            });
            knock(&mut out, end + 0.05, 0.12, &[(1400.0, 500.0, 1.0), (3100.0, 900.0, 0.5)], &mut n);
            level = 0.13;
        }
        Noises::Paper => {
            out = vec![0.0; seconds(0.75)];
            rub(&mut out, &[(1300.0, 1100.0, 1.0), (3800.0, 2600.0, 0.8)], &mut n, 420.0, |t| {
                swell(t, 0.0, 0.5 * vary) + 0.35 * swell(t, 0.46, 0.6)
            });
            level = 0.2;
        }
        Noises::Page => {
            out = vec![0.0; seconds(0.5)];
            rub(&mut out, &[(1900.0, 1500.0, 1.0), (5200.0, 3200.0, 0.9)], &mut n, 260.0, |t| {
                swell(t, 0.0, 0.2 * vary) * 0.6 + swell(t, 0.17, 0.4)
            });
            level = 0.16;
        }
        Noises::Chair => {
            out = vec![0.0; seconds(0.8)];
            // Wood under load: slow slips, each one a small knock.
            let mut t = 0.05;
            let f = 210.0 * vary;
            while t < 0.5 {
                let s = swell(t, 0.0, 0.55) * (0.4 + 0.6 * n.next().abs());
                knock(&mut out, t, s * 0.4, &[(f, 40.0, 1.0), (f * 2.7, 90.0, 0.6), (f * 5.1, 200.0, 0.3)], &mut n);
                t += 0.012 + 0.03 * n.next().abs();
            }
            level = 0.12;
        }
        Noises::Tick => {
            out = vec![0.0; seconds(0.06)];
            knock(&mut out, 0.0, 1.0, &[(1900.0 * vary, 500.0, 1.0), (4200.0, 1400.0, 0.4)], &mut n);
            level = 0.05;
        }
        Noises::Low => {
            out = vec![0.0; seconds(2.6)];
            for (i, o) in out.iter_mut().enumerate() {
                let t = i as f32 / R;
                let env = (t * 9.0).min(1.0) * (-t * 1.5).exp();
                let beat = (TAU * 55.0 * t).sin() + 0.7 * (TAU * 58.3 * t).sin() + 0.25 * (TAU * 110.4 * t).sin();
                *o = beat * env;
            }
            level = 0.3;
        }
    }
    let top = out.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
    let tail = seconds(0.01).min(out.len());
    let len = out.len();
    for (i, x) in out.iter_mut().enumerate() {
        let fade = ((len - i) as f32 / tail as f32).min(1.0);
        *x *= level / top * fade;
    }
    out
}

/// What is always there: the lamp, the clock, the pipes, the weather outside,
/// and the recorder's motor when its light is on.
pub struct Air {
    n: Noise,
    at: u64,
    hum: [f32; 4],
    wind: [Ring; 2],
    gust: f32,
    goal: f32,
    hiss: Ring,
    motor: f32,
    clock: [Ring; 3],
    pub tape: bool,
}

impl Default for Air {
    fn default() -> Air {
        Air {
            n: Noise::new(4242),
            at: 0,
            hum: [0.0; 4],
            wind: [Ring::new(240.0, 220.0), Ring::new(520.0, 300.0)],
            gust: 0.3,
            goal: 0.4,
            hiss: Ring::new(5200.0, 5000.0),
            motor: 0.0,
            clock: [Ring::new(2350.0, 140.0), Ring::new(3700.0, 260.0), Ring::new(880.0, 120.0)],
            tape: false,
        }
    }
}

impl Air {
    /// One sample of the room, left and right.
    pub fn next(&mut self) -> (f32, f32) {
        let t = self.at;
        self.at += 1;
        // The lamp, over the middle of the table.
        let mut lamp = 0.0;
        for (k, (f, a)) in [(100.0, 1.0), (200.0, 0.45), (300.0, 0.3), (600.0, 0.08)].into_iter().enumerate() {
            self.hum[k] = (self.hum[k] + f / R).fract();
            lamp += (self.hum[k] * TAU).sin() * a;
        }
        // Wind against a small window behind you, on the right.
        if t % 24_000 == 0 {
            self.goal = 0.15 + 0.7 * self.n.next().abs();
        }
        self.gust += (self.goal - self.gust) * 0.00002;
        let w = self.n.next();
        let wind = (self.wind[0].run(w) + 0.5 * self.wind[1].run(w)) * self.gust * self.gust;
        // A wall clock, a tick and a tock.
        let beat = t % RATE as u64;
        let tick = if beat < 60 { self.n.next() * if (t / RATE as u64) % 2 == 0 { 1.0 } else { 0.72 } } else { 0.0 };
        let c = self.clock[0].run(tick) + 0.6 * self.clock[1].run(tick) + 0.5 * self.clock[2].run(tick);
        // The motor winds up and runs down.
        let goal = self.tape as u8 as f32;
        self.motor += (goal - self.motor) * 0.00008;
        let turn = self.motor * (TAU * (t as f32 / R * 1.9).fract()).sin();
        let reel = self.hiss.run(self.n.next()) * self.motor * 0.02 * (1.0 + 0.15 * turn)
            + (self.hum[0] * TAU * 0.5).sin() * self.motor * 0.004;
        let mid = lamp * 0.0021 + reel;
        (mid + wind * 0.035 + c * 0.075, mid + wind * 0.075 + c * 0.03)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_noise_is_heard_and_ends_quietly() {
        for k in NOISES {
            for take in 0..4 {
                let x = noise(k, take);
                assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 0.5), "{k:?}");
                assert!(x.iter().any(|v| v.abs() > 0.04), "{k:?}");
                assert!(x[x.len() - 1].abs() < 0.01, "{k:?} ends with a click");
            }
        }
    }

    #[test]
    fn the_air_is_quiet_and_the_tape_can_be_heard_in_it() {
        let level = |tape: bool| {
            let mut a = Air { tape, ..Default::default() };
            let x: Vec<f32> = (0..RATE * 4).map(|_| a.next().0).collect();
            assert!(x.iter().all(|v| v.is_finite() && v.abs() < 0.2));
            let y = &x[RATE * 3..];
            (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32).sqrt()
        };
        let (off, on) = (level(false), level(true));
        assert!((0.0005..0.02).contains(&off), "{off}");
        assert!(on > off * 1.15, "{on} against {off}");
    }
}
