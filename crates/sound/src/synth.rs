//! A throat: a buzzing source, breath and hiss, sent through resonators that
//! move the way a mouth does.

pub const RATE: usize = 48_000;
/// How loud hiss is against the voice.
const HISS: f32 = 1.1;
/// The shape of the mouth is worked out this often, in samples.
const STEP: usize = 96;

/// Who is speaking.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    /// Ordinary pitch in Hz.
    pub pitch: f32,
    /// How far it moves: 1 is lively.
    pub range: f32,
    /// Size of the throat: more than 1 is a shorter one.
    pub size: f32,
    /// Air that comes along with the buzz.
    pub breath: f32,
    /// How much of that goes over the lips without the throat round it: what makes a voice sound near.
    pub near: f32,
    /// How uneven the buzz is.
    pub rough: f32,
    /// How soft the edge of the buzz is. More is duller.
    pub dull: f32,
    /// Speed. More is faster.
    pub pace: f32,
    /// How pressed the voice is: -1 loose, 1 tight.
    pub press: f32,
    /// How easily it sinks into a creak at the end of a breath.
    pub creak: f32,
    /// One loudness for the whole of the night, so that a raised voice is a louder one.
    pub gain: f32,
}

impl Voice {
    /// A woman in her late fifties, tired. Low for a woman, dry, sparing with her voice, some air.
    pub const INSPECTOR: Voice = Voice {
        pitch: 165.0,
        range: 0.85,
        size: 1.10,
        breath: 0.09,
        near: 0.04,
        rough: 0.018,
        dull: 0.35,
        pace: 0.96,
        press: -0.1,
        creak: 0.5,
        gain: 0.385,
    };
    /// A man in his forties who has smoked and shouted over an engine.
    pub const PRISONER: Voice = Voice {
        pitch: 112.0,
        range: 1.4,
        size: 0.98,
        breath: 0.09,
        near: 0.013,
        rough: 0.026,
        dull: 0.35,
        pace: 1.0,
        press: 0.2,
        creak: 0.3,
        gain: 0.375,
    };
    /// You. Close, quiet, neither high nor low.
    pub const INTERPRETER: Voice = Voice {
        pitch: 134.0,
        range: 0.75,
        size: 1.05,
        breath: 0.12,
        near: 0.014,
        rough: 0.018,
        dull: 0.4,
        pace: 1.05,
        press: -0.3,
        creak: 0.1,
        gain: 0.385,
    };
}

/// One moment of the mouth.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub f: [f32; 4],
    pub b: [f32; 3],
    pub voice: f32,
    pub breath: f32,
    pub hiss: f32,
    pub noise: [(f32, f32, f32); 2],
    pub nose: f32,
    /// In Hz.
    pub pitch: f32,
    /// -1 loose, 1 tight: how long the cords stay shut in every beat, and how hard they meet.
    pub press: f32,
    /// Every second beat late and weak, 0 to 1.
    pub creak: f32,
    /// More unevenness than the voice has by itself.
    pub rough: f32,
}

#[derive(Clone, Copy, Default)]
struct Resonator {
    a: f32,
    b: f32,
    c: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    /// Unity gain at zero, as a throat has.
    fn tune(&mut self, f: f32, bw: f32) {
        let t = 1.0 / RATE as f32;
        let r = (-std::f32::consts::PI * bw * t).exp();
        self.c = -r * r;
        self.b = 2.0 * r * (std::f32::consts::TAU * f.min(RATE as f32 * 0.45) * t).cos();
        self.a = 1.0 - self.b - self.c;
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Lets one band through and nothing else, twice over, for shaping hiss.
#[derive(Clone, Copy, Default)]
struct Band {
    g: f32,
    b: f32,
    c: f32,
    x: [[f32; 2]; 2],
    y: [[f32; 2]; 2],
}

impl Band {
    fn tune(&mut self, f: f32, bw: f32) {
        let t = 1.0 / RATE as f32;
        let r = (-std::f32::consts::PI * bw * 1.5 * t).exp();
        self.g = (1.0 - r * r) * 0.5;
        self.b = 2.0 * r * (std::f32::consts::TAU * f * t).cos();
        self.c = -r * r;
    }
    fn run(&mut self, mut v: f32) -> f32 {
        for k in 0..2 {
            let y = self.g * (v - self.x[k][1]) + self.b * self.y[k][0] + self.c * self.y[k][1];
            self.x[k] = [v, self.x[k][0]];
            self.y[k] = [y, self.y[k][0]];
            v = y;
        }
        v
    }
}

/// A dip, for the closed mouth behind a nasal.
#[derive(Clone, Copy, Default)]
struct Notch {
    a: f32,
    b: f32,
    c: f32,
    x1: f32,
    x2: f32,
}

impl Notch {
    fn tune(&mut self, f: f32, bw: f32) {
        let mut r = Resonator::default();
        r.tune(f, bw);
        self.a = 1.0 / r.a;
        self.b = -r.b / r.a;
        self.c = -r.c / r.a;
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.x1 + self.c * self.x2;
        self.x2 = self.x1;
        self.x1 = x;
        y
    }
}

pub struct Noise(u32);
impl Noise {
    pub fn new(seed: u32) -> Noise {
        Noise(seed | 1)
    }
    /// Between -1 and 1.
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// The throat at work: it keeps ringing from one moment to the next.
pub struct Throat {
    v: Voice,
    /// The lowest resonance changes in every beat: with the cords open the air below them soaks it up.
    low: Resonator,
    low_shut: Resonator,
    low_open: Resonator,
    rest: [Resonator; 8],
    nose: Resonator,
    shut: Notch,
    teeth: [Band; 2],
    noise: Noise,
    phase: f32,
    jitter: f32,
    shimmer: f32,
    tilt: [f32; 2],
    hum: f32,
    drift: f32,
    odd: bool,
    /// The buzz, one sample late, so that the edge can be rounded on both sides of it.
    held: f32,
    t: f32,
}

impl Throat {
    pub fn new(v: &Voice, seed: u32) -> Throat {
        let mut rest = [Resonator::default(); 8];
        // The ones nobody moves on purpose. Without them everything sounds as if through a wall.
        for (k, f) in [4500.0, 5450.0, 6400.0, 7400.0, 8400.0].into_iter().enumerate() {
            rest[3 + k].tune(f * v.size, 300.0 + 100.0 * k as f32);
        }
        let mut nose = Resonator::default();
        nose.tune(270.0, 100.0);
        Throat {
            v: *v,
            low: Resonator::default(),
            low_shut: Resonator::default(),
            low_open: Resonator::default(),
            rest,
            nose,
            shut: Notch::default(),
            teeth: [Band::default(); 2],
            noise: Noise::new(seed.wrapping_mul(2_654_435_761)),
            phase: 0.0,
            jitter: 1.0,
            shimmer: 1.0,
            tilt: [0.0; 2],
            hum: 0.0,
            drift: 0.0,
            odd: false,
            held: 0.0,
            t: (seed % 997) as f32 * 0.013,
        }
    }

    /// From one shape to the next: `STEP` samples more.
    pub fn say(&mut self, p: &Shape, q: &Shape, out: &mut Vec<f32>) {
        const TAU: f32 = std::f32::consts::TAU;
        let v = self.v;
        let first = v.size.powf(0.8);
        let loose = 0.5 - 0.5 * p.press;
        let b0 = p.b[0] + 120.0 * p.breath;
        self.low_shut.tune(p.f[0] * first, b0);
        self.low_open.tune(p.f[0] * first, b0 + 50.0 + 110.0 * loose);
        for k in 1..4 {
            let b = if k < 3 { p.b[k] } else { 260.0 };
            self.rest[k - 1].tune(p.f[k] * v.size, b);
        }
        self.shut.tune(270.0 + 480.0 * p.nose, 100.0 + 60.0 * p.nose);
        for k in 0..2 {
            self.teeth[k].tune(p.noise[k].0, p.noise[k].1);
        }
        // How much of every beat the cords are apart, and how softly they meet.
        let open = (0.62 - 0.17 * p.press).clamp(0.38, 0.86);
        let soft = 1.0 - (v.dull - 0.3 * p.press).clamp(0.0, 1.05) * 0.86;
        let rough = v.rough * (1.0 + p.rough) + 0.03 * p.creak;
        // Nobody holds a note: muscles tremble a little, all the time.
        self.t += STEP as f32 / RATE as f32;
        let t = self.t;
        let flutter = 0.0024 * ((t * 12.7 * TAU).sin() + (t * 7.1 * TAU).sin() + (t * 4.7 * TAU).sin());
        for i in 0..STEP {
            let t = i as f32 / STEP as f32;
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let (voice, breath, hiss) = (mix(p.voice, q.voice), mix(p.breath, q.breath), mix(p.hiss, q.hiss));
            if i % 48 == 0 {
                self.drift += (self.noise.next() * 0.008 - self.drift) * 0.02;
            }
            let step = mix(p.pitch, q.pitch).max(20.0) * (1.0 + self.drift + flutter) * self.jitter / RATE as f32;
            let was = self.phase;
            self.phase += step;
            // The cords open slowly and shut fast. Where they shut there is an edge, and an edge
            // that falls between two samples has to be shared between them, or it rings.
            let (mut ahead, mut here) = (0.0, 0.0);
            if was < open && self.phase >= open {
                let d = ((self.phase - open) / step).clamp(0.0, 1.0);
                ahead = 1.6 * d * d * 0.5;
                here = -1.6 * (1.0 - d) * (1.0 - d) * 0.5;
            }
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.odd = !self.odd;
                let late = if self.odd { p.creak } else { 0.0 };
                let mut dice = |x: f32| (self.noise.next() + self.noise.next()) * 0.7 * x;
                self.jitter = (1.0 + dice(rough)) * (1.0 - 0.3 * late);
                self.shimmer = (1.0 + dice((rough * 4.0).min(0.5))) * (1.0 - 0.45 * late);
            }
            let x = self.phase / open;
            let buzz = if x < 1.0 { (2.0 * x - 3.0 * x * x) * 1.6 } else { 0.0 };
            let edge = self.held + ahead;
            self.held = buzz + here;
            self.tilt[0] += (edge - self.tilt[0]) * soft;
            self.tilt[1] += (self.tilt[0] - self.tilt[1]) * (0.35 + 0.65 * soft);
            let n = self.noise.next();
            // Breath comes in puffs when the voice is on.
            let puff = match (voice > 0.05, x < 1.0) {
                (false, _) => 1.0,
                (_, true) => 0.45 + 4.0 * x * (1.0 - x),
                _ => 0.3,
            };
            let mut y = self.tilt[1] * voice * self.shimmer + n * (breath + v.breath * voice) * puff * 0.42;
            let nosed = self.shut.run(self.nose.run(y));
            y += (nosed - y) * (p.nose * 12.0).min(1.0);
            let now = if x < 1.0 { &self.low_open } else { &self.low_shut };
            (self.low.a, self.low.b, self.low.c) = (now.a, now.b, now.c);
            y = self.low.run(y);
            for r in &mut self.rest {
                y = r.run(y);
            }
            let mut s = 0.0;
            for k in 0..2 {
                s += self.teeth[k].run(n) * p.noise[k].2;
            }
            // Hiss is chopped a little by the voice underneath it.
            let chop = if voice > 0.05 { 0.6 + 0.4 * (self.phase * TAU).sin() } else { 1.0 };
            // Some of the air goes straight over the lips, brighter than anything the throat lets through.
            let y = y * 0.5 + s * hiss * chop * HISS + n * voice * puff * v.near;
            // Take away the rumble.
            self.hum += (y - self.hum) * 0.004;
            out.push(y - self.hum);
        }
    }
}

pub const fn step() -> usize {
    STEP
}
