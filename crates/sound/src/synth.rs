//! A throat: a buzzing source, breath and hiss, sent through resonators that
//! move the way a mouth does.

pub const RATE: usize = 48_000;
/// How loud hiss is against the voice.
const HISS: f32 = 1.5;
/// The shape of the mouth is worked out this often, in samples.
const STEP: usize = 96;

/// Who is speaking.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    /// Ordinary pitch in Hz.
    pub pitch: f32,
    /// How far it moves, in semitones.
    pub range: f32,
    /// Size of the throat: more than 1 is a shorter one.
    pub size: f32,
    pub breath: f32,
    /// How uneven the buzz is.
    pub rough: f32,
    /// How soft the edge of the buzz is. More is duller.
    pub dull: f32,
    /// Speed. More is faster.
    pub pace: f32,
}

impl Voice {
    /// A woman in her late fifties, tired. Low for a woman, little movement, some air.
    pub const INSPECTOR: Voice =
        Voice { pitch: 172.0, range: 2.6, size: 1.13, breath: 0.075, rough: 0.012, dull: 0.42, pace: 1.06 };
    /// A man in his forties who has smoked and shouted over an engine.
    pub const PRISONER: Voice =
        Voice { pitch: 112.0, range: 4.4, size: 0.98, breath: 0.05, rough: 0.024, dull: 0.3, pace: 1.0 };
    /// You. Close, quiet, neither high nor low.
    pub const INTERPRETER: Voice =
        Voice { pitch: 143.0, range: 2.2, size: 1.05, breath: 0.16, rough: 0.01, dull: 0.6, pace: 1.1 };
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
    pub pitch: f32,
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

/// Turn a moving mouth into sound. `shapes` has one entry every `STEP` samples.
pub fn render(shapes: &[Shape], v: &Voice, seed: u32) -> Vec<f32> {
    let mut out = Vec::with_capacity(shapes.len() * STEP);
    let mut throat = [Resonator::default(); 9];
    let (mut nose, mut shut) = (Resonator::default(), Notch::default());
    let mut teeth = [Band::default(); 2];
    let mut noise = Noise::new(seed.wrapping_mul(2_654_435_761));
    let (mut phase, mut jitter, mut shimmer) = (0.0f32, 1.0f32, 1.0f32);
    let mut tilt = 0.0f32;
    let mut last = 0.0f32;
    let (mut hum, mut drift) = (0.0f32, 0.0f32);
    for w in 0..shapes.len() {
        let (p, q) = (shapes[w], shapes[(w + 1).min(shapes.len() - 1)]);
        for k in 0..4 {
            let f = p.f[k] * v.size.powf(if k == 0 { 0.8 } else { 1.0 });
            let b = if k < 3 { p.b[k] } else { 260.0 };
            // An open glottis soaks up the lowest resonance.
            let b = if k == 0 { b + 160.0 * p.breath } else { b };
            throat[k].tune(f, b);
        }
        // The ones nobody moves on purpose. Without them everything sounds as if through a wall.
        for (k, f) in [4600.0, 5600.0, 6600.0, 7700.0, 8800.0].into_iter().enumerate() {
            throat[4 + k].tune(f * v.size, 420.0 + 160.0 * k as f32);
        }
        nose.tune(270.0, 100.0);
        shut.tune(270.0 + 480.0 * p.nose, 100.0 + 60.0 * p.nose);
        for k in 0..2 {
            teeth[k].tune(p.noise[k].0, p.noise[k].1);
        }
        for i in 0..STEP {
            let t = i as f32 / STEP as f32;
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let (voice, breath, hiss) = (mix(p.voice, q.voice), mix(p.breath, q.breath), mix(p.hiss, q.hiss));
            // A slow wander on top of the melody: nobody holds a note when they talk.
            if i % 48 == 0 {
                drift += (noise.next() * 0.006 - drift) * 0.02;
            }
            let pitch = mix(p.pitch, q.pitch) * (1.0 + drift) * jitter;
            phase += pitch / RATE as f32;
            if phase >= 1.0 {
                phase -= 1.0;
                jitter = 1.0 + noise.next() * v.rough;
                shimmer = 1.0 + noise.next() * v.rough * 5.0;
            }
            // The glottis opens slowly and shuts fast.
            const OPEN: f32 = 0.62;
            let buzz = if phase < OPEN {
                let x = phase / OPEN;
                (2.0 * x - 3.0 * x * x) * 1.6
            } else {
                0.0
            };
            let dull = v.dull;
            tilt += (buzz - tilt) * (1.0 - dull * 0.86);
            let n = noise.next();
            // Breath comes in puffs when the voice is on.
            let puff = if voice > 0.05 { if phase < OPEN { 1.3 } else { 0.35 } } else { 1.0 };
            let source = tilt * voice * shimmer + n * (breath + v.breath * voice) * puff * 0.42;
            let mut x = source;
            if p.nose > 0.01 {
                x = shut.run(nose.run(x));
            } else {
                shut.run(nose.run(x));
            }
            for r in &mut throat {
                x = r.run(x);
            }
            let mut s = 0.0;
            for k in 0..2 {
                s += teeth[k].run(n) * p.noise[k].2;
            }
            // Hiss is chopped a little by the voice underneath it.
            let chop = if voice > 0.05 { 0.6 + 0.4 * (phase * std::f32::consts::TAU).sin() } else { 1.0 };
            let y = x * 0.5 + s * hiss * chop * HISS;
            // Take away the rumble.
            hum += (y - hum) * 0.004;
            let y = y - hum;
            last = y;
            out.push(y);
        }
    }
    let _ = last;
    out
}

pub const fn step() -> usize {
    STEP
}
