//! The room: what can be heard when nobody is talking, and the small noises
//! that hands and paper make.

use crate::speech::{Cry, utter};
use crate::synth::{Noise, RATE, Voice};
use crate::track::{Tag, Track};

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

/// Everything in the room that can be heard besides the voices.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Noises {
    /// The heavy key of the recorder going down.
    RecorderOn,
    /// The key coming up, and the reels running out.
    RecorderOff,
    /// A few words in pencil.
    Pencil,
    /// A pencil laid on the table.
    PencilDown,
    /// The point of a pencil breaks.
    Snap,
    /// A sheet pushed across the table.
    Paper,
    /// A page of the notebook.
    Page,
    /// The cover of a folder falls shut.
    Folder,
    /// A hand in a pocket, a cloth on a glass.
    Cloth,
    /// Somebody shifts their weight.
    Chair,
    /// The legs of a chair on the floor.
    Drag,
    /// A fingertip on the table.
    Tap,
    /// A knuckle.
    Knock,
    /// The side of a fist.
    Fist,
    /// A cup is put down.
    Cup,
    /// A cup is pushed over the table.
    CupSlide,
    /// A bowl is put down.
    Bowl,
    /// A bowl is pushed away.
    BowlSlide,
    /// A spoon is laid beside it.
    Spoon,
    /// A tin box is pushed over the table.
    Tin,
    /// Bread, on wood.
    Bread,
    /// Teeth in a crust.
    Bite,
    /// And after that.
    Chew,
    /// Somebody drinks something hot.
    Sip,
    /// Tea into a cup.
    Pour,
    /// The kettle lifted off the stove.
    KettleUp,
    /// And put back on it.
    KettleDown,
    /// A shoe drops.
    Shoe,
    /// Crumbs blown off a page.
    Blow,
    /// The tap in the corner. It runs until `TapOff`.
    TapOn,
    TapOff,
    /// What people make that is no word: she, then he.
    LaughHers,
    LaughHis,
    SobHers,
    SobHis,
    SighHers,
    SighHis,
    CoughHers,
    CoughHis,
    /// Something under the breath, for nobody.
    MutterHers,
    MutterHis,
    /// A choice picked up.
    Tick,
    /// What did not fit.
    Low,
    /// Several of these, each at its own time.
    Few(Few),
}

pub const NOISES: [Noises; 43] = {
    use Noises::*;
    [
        RecorderOn,
        RecorderOff,
        Pencil,
        PencilDown,
        Snap,
        Paper,
        Page,
        Folder,
        Cloth,
        Chair,
        Drag,
        Tap,
        Knock,
        Fist,
        Cup,
        CupSlide,
        Bowl,
        BowlSlide,
        Spoon,
        Tin,
        Bread,
        Bite,
        Chew,
        Sip,
        Pour,
        KettleUp,
        KettleDown,
        Shoe,
        Blow,
        TapOn,
        TapOff,
        LaughHers,
        LaughHis,
        SobHers,
        SobHis,
        SighHers,
        SighHis,
        CoughHers,
        CoughHis,
        MutterHers,
        MutterHis,
        Tick,
        Low,
    ]
};

/// Up to eight noises and when each of them comes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub struct Few {
    /// Which of `NOISES`, and hundredths of a second.
    list: [(u8, u16); 8],
    len: u8,
}

impl Noises {
    /// What hands do takes time, and most of it is silent. Every noise with its second.
    pub fn at(list: &[(Noises, f32)]) -> Noises {
        let mut few = Few::default();
        for (which, t) in list.iter().take(8) {
            if let Some(i) = NOISES.iter().position(|n| n == which) {
                few.list[few.len as usize] = (i as u8, (t.max(0.0) * 100.0) as u16);
                few.len += 1;
            }
        }
        Noises::Few(few)
    }
    /// The same, that much later.
    pub fn after(self, late: f32) -> Noises {
        let Noises::Few(mut few) = self else { return Noises::at(&[(self, late)]) };
        for x in &mut few.list[..few.len as usize] {
            x.1 = x.1.saturating_add((late.max(0.0) * 100.0) as u16);
        }
        Noises::Few(few)
    }
    /// When `which` comes, in seconds, if it is among them.
    pub fn when(self, which: Noises) -> Option<f32> {
        let Noises::Few(few) = self else { return (self == which).then_some(0.0) };
        few.list[..few.len as usize].iter().find(|x| NOISES[x.0 as usize] == which).map(|x| x.1 as f32 / 100.0)
    }
}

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

/// Water into water: every drop takes a bubble down with it, and the bubble rings. `full(t)` is how full the cup is,
/// 0 to 1: the less room there is, the higher it sings.
fn water(out: &mut [f32], n: &mut Noise, gap: f32, tone: f32, full: impl Fn(f32) -> f32, loud: impl Fn(f32) -> f32) {
    let long = out.len() as f32 / R;
    let mut t = 0.0;
    while t < long {
        let l = loud(t);
        if l > 0.001 {
            let f = tone * (0.55 + 0.9 * n.next().abs()) * (1.0 + 0.8 * full(t));
            let (dies, size) = (70.0 + 130.0 * n.next().abs(), l * (0.25 + 0.75 * n.next().abs()));
            let start = seconds(t);
            let mut phase = 0.0;
            for i in 0..seconds(0.045).min(out.len() - start.min(out.len())) {
                let s = i as f32 / R;
                // A bubble rises in pitch as it comes up.
                phase += f * (1.0 + 5.0 * s) / R;
                out[start + i] += (phase * TAU).sin() * size * (s * 900.0).min(1.0) * (-s * dies).exp();
            }
        }
        t += gap * (0.3 + 1.4 * n.next().abs());
    }
}

/// Make one of the small noises. `take` varies it a little.
pub fn noise(which: Noises, take: u32) -> Track {
    let Noises::Few(few) = which else { return noise(Noises::at(&[(which, 0.0)]), take) };
    let list = few.list[..few.len as usize].iter().map(|(i, t)| (NOISES[*i as usize], seconds(*t as f32 / 100.0)));
    if let Some((_, lead)) = list.clone().find(|x| x.0 == Noises::TapOn) {
        let mut t = Track::from(one(Noises::TapOn, take));
        (t.tag, t.round, t.lead) = (Tag::Runs, true, lead);
        return t;
    }
    let mut out = vec![];
    let mut tag = Tag::None;
    for ((which, t), k) in list.zip(0..) {
        let x = one(which, take.wrapping_mul(8) + k);
        if out.len() < t + x.len() {
            out.resize(t + x.len(), 0.0);
        }
        out[t..].iter_mut().zip(x).for_each(|(o, x)| *o += x);
        match which {
            Noises::TapOff => tag = Tag::Stops,
            Noises::RecorderOn => tag = Tag::Key(true, t),
            Noises::RecorderOff => tag = Tag::Key(false, t),
            _ => {}
        }
    }
    let mut t = Track::from(out);
    t.tag = tag;
    t
}

fn one(which: Noises, take: u32) -> Vec<f32> {
    let kind = NOISES.iter().position(|n| *n == which).unwrap_or(NOISES.len()) as u32;
    let mut n = Noise::new(take.wrapping_mul(7919) ^ 0x9e37_79b9 ^ (kind * 65537));
    let vary = 1.0 + n.next() * 0.06;
    // Earthenware and tin, wood and iron: what each of them rings with.
    let cup = [(2650.0 * vary, 38.0, 0.5), (4350.0 * vary, 70.0, 0.3), (820.0, 140.0, 0.4), (230.0, 60.0, 1.0)];
    let bowl = [(1480.0 * vary, 26.0, 0.5), (2870.0 * vary, 45.0, 0.35), (640.0, 120.0, 0.4), (170.0, 45.0, 1.0)];
    let wood = [(185.0 * vary, 55.0, 1.0), (430.0 * vary, 90.0, 0.55), (1150.0, 320.0, 0.25)];
    let iron = [(330.0 * vary, 22.0, 1.0), (870.0 * vary, 26.0, 0.7), (2130.0, 38.0, 0.45), (3520.0, 60.0, 0.3)];

    let mut out;
    let level = match which {
        Noises::RecorderOn => {
            out = vec![0.0; seconds(0.7)];
            let box_ =
                [(145.0 * vary, 30.0, 1.0), (310.0 * vary, 60.0, 0.7), (1250.0, 300.0, 0.5), (3300.0, 900.0, 0.5)];
            knock(&mut out, 0.0, 0.5, &box_, &mut n);
            knock(&mut out, 0.052 * vary, 1.0, &box_, &mut n);
            knock(&mut out, 0.081 * vary, 0.35, &[(2100.0, 300.0, 1.0), (5200.0, 900.0, 0.7)], &mut n);
            0.42
        }
        Noises::RecorderOff => {
            out = vec![0.0; seconds(0.6)];
            let box_ =
                [(165.0 * vary, 35.0, 1.0), (420.0 * vary, 80.0, 0.6), (1700.0, 400.0, 0.6), (3900.0, 900.0, 0.4)];
            knock(&mut out, 0.0, 1.0, &box_, &mut n);
            knock(&mut out, 0.038 * vary, 0.4, &box_, &mut n);
            0.36
        }
        Noises::Pencil => {
            out = vec![0.0; seconds(1.95)];
            // Three to five words of a few strokes each, uneven, with a full stop.
            let mut strokes = vec![];
            let mut t = 0.02;
            for _ in 0..3 + (take % 3) {
                for _ in 0..2 + (n.next().abs() * 2.99) as usize {
                    let len = 0.05 + 0.06 * n.next().abs();
                    strokes.push((t, t + len, 0.5 + 0.5 * n.next().abs()));
                    t += len + 0.01 + 0.03 * n.next().abs();
                }
                t += 0.1 + 0.08 * n.next().abs();
            }
            let end = t.min(1.75);
            rub(&mut out, &[(2600.0, 1500.0, 1.0), (5200.0, 2600.0, 0.6), (420.0, 240.0, 0.5)], &mut n, 900.0, |t| {
                strokes.iter().map(|(a, b, l)| swell(t, *a, *b) * l).sum()
            });
            knock(&mut out, end + 0.05, 0.12, &[(1400.0, 500.0, 1.0), (3100.0, 900.0, 0.5)], &mut n);
            0.13
        }
        Noises::Paper => {
            out = vec![0.0; seconds(0.75)];
            rub(&mut out, &[(1300.0, 1100.0, 1.0), (3800.0, 2600.0, 0.8)], &mut n, 420.0, |t| {
                swell(t, 0.0, 0.5 * vary) + 0.35 * swell(t, 0.46, 0.6)
            });
            0.2
        }
        Noises::Page => {
            out = vec![0.0; seconds(0.5)];
            rub(&mut out, &[(1900.0, 1500.0, 1.0), (5200.0, 3200.0, 0.9)], &mut n, 260.0, |t| {
                swell(t, 0.0, 0.2 * vary) * 0.6 + swell(t, 0.17, 0.4)
            });
            0.16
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
            0.12
        }
        Noises::PencilDown => {
            out = vec![0.0; seconds(0.4)];
            let stick = [(1720.0 * vary, 90.0, 1.0), (3400.0, 150.0, 0.6), (900.0, 120.0, 0.5)];
            for (t, l) in [(0.0, 1.0), (0.042, 0.5), (0.1, 0.16), (0.15, 0.1), (0.21, 0.07)] {
                knock(&mut out, t * vary, l, &stick, &mut n);
            }
            0.09
        }
        Noises::Snap => {
            out = vec![0.0; seconds(0.25)];
            knock(
                &mut out,
                0.0,
                1.0,
                &[(2700.0 * vary, 320.0, 1.0), (5300.0, 700.0, 0.8), (900.0, 200.0, 0.3)],
                &mut n,
            );
            // The bit of lead rolls away.
            knock(&mut out, 0.09, 0.12, &[(4200.0, 200.0, 1.0)], &mut n);
            knock(&mut out, 0.14, 0.07, &[(4400.0, 200.0, 1.0)], &mut n);
            0.13
        }
        Noises::Folder => {
            out = vec![0.0; seconds(0.5)];
            rub(&mut out, &[(900.0, 800.0, 1.0), (3000.0, 2200.0, 0.4)], &mut n, 300.0, |t| 0.5 * swell(t, 0.0, 0.2));
            knock(&mut out, 0.17, 0.5, &[(135.0 * vary, 60.0, 1.0), (480.0, 260.0, 0.5)], &mut n);
            rub(&mut out, &[(2200.0, 1800.0, 1.0)], &mut n, 700.0, |t| 0.4 * swell(t, 0.16, 0.26));
            0.13
        }
        Noises::Cloth => {
            out = vec![0.0; seconds(0.6)];
            rub(&mut out, &[(620.0, 600.0, 1.0), (2300.0, 1900.0, 0.4)], &mut n, 160.0, |t| {
                swell(t, 0.0, 0.3 * vary) + 0.6 * swell(t, 0.26, 0.58)
            });
            0.05
        }
        Noises::Drag => {
            out = vec![0.0; seconds(0.75)];
            // Two legs that catch and slip.
            let mut t = 0.02;
            while t < 0.42 {
                let s = swell(t, 0.0, 0.46) * (0.5 + 0.5 * n.next().abs());
                let f = 150.0 * vary * (1.0 + 0.25 * t);
                knock(&mut out, t, s * 0.4, &[(f, 30.0, 1.0), (f * 2.6, 70.0, 0.7), (f * 6.3, 240.0, 0.4)], &mut n);
                t += 0.007 + 0.006 * n.next().abs();
            }
            0.17
        }
        Noises::Tap => {
            out = vec![0.0; seconds(0.25)];
            knock(&mut out, 0.0, 1.0, &wood, &mut n);
            0.1
        }
        Noises::Knock => {
            out = vec![0.0; seconds(0.3)];
            knock(&mut out, 0.0, 1.0, &[wood[0], (520.0 * vary, 70.0, 0.9), (1500.0, 300.0, 0.4)], &mut n);
            0.2
        }
        Noises::Fist => {
            out = vec![0.0; seconds(0.7)];
            knock(&mut out, 0.0, 1.0, &[(78.0 * vary, 22.0, 1.0), (160.0, 40.0, 0.8), (345.0, 90.0, 0.5)], &mut n);
            // The cups jump.
            for (t, l) in [(0.03, 0.10), (0.085, 0.06), (0.12, 0.03)] {
                knock(&mut out, t * vary, l, &cup, &mut n);
            }
            // And the fist is let go, half a hand high.
            knock(&mut out, 0.28, 0.2, &wood, &mut n);
            0.45
        }
        Noises::Cup => {
            out = vec![0.0; seconds(0.45)];
            knock(&mut out, 0.0, 1.0, &cup, &mut n);
            knock(&mut out, 0.036 * vary, 0.4, &cup, &mut n);
            0.15
        }
        Noises::CupSlide => {
            out = vec![0.0; seconds(0.85)];
            knock(&mut out, 0.0, 0.14, &cup, &mut n);
            rub(&mut out, &[(480.0, 380.0, 1.0), (1750.0, 900.0, 0.5), (2650.0, 60.0, 0.25)], &mut n, 520.0, |t| {
                swell(t, 0.03, 0.56 * vary)
            });
            knock(&mut out, 0.55 * vary, 0.1, &cup, &mut n);
            0.1
        }
        Noises::Bowl => {
            out = vec![0.0; seconds(0.6)];
            knock(&mut out, 0.0, 1.0, &bowl, &mut n);
            knock(&mut out, 0.045 * vary, 0.45, &bowl, &mut n);
            // The spoon in it.
            knock(&mut out, 0.09, 0.07, &[(3150.0, 25.0, 1.0), (5900.0, 40.0, 0.6)], &mut n);
            0.18
        }
        Noises::BowlSlide => {
            out = vec![0.0; seconds(0.8)];
            rub(&mut out, &[(330.0, 260.0, 1.0), (1300.0, 800.0, 0.5), (1480.0, 50.0, 0.3)], &mut n, 420.0, |t| {
                swell(t, 0.0, 0.46 * vary)
            });
            knock(&mut out, 0.42, 0.06, &[(3150.0, 25.0, 1.0), (5900.0, 40.0, 0.6)], &mut n);
            0.12
        }
        Noises::Spoon => {
            out = vec![0.0; seconds(0.6)];
            let spoon =
                [(2950.0 * vary, 16.0, 1.0), (5450.0 * vary, 24.0, 0.7), (8200.0, 40.0, 0.4), (640.0, 160.0, 0.6)];
            for (t, l) in [(0.0, 1.0), (0.06, 0.45), (0.1, 0.2), (0.13, 0.1)] {
                knock(&mut out, t * vary, l, &spoon, &mut n);
            }
            0.08
        }
        Noises::Tin => {
            out = vec![0.0; seconds(0.8)];
            let tin = [(1180.0 * vary, 60.0, 1.0), (2480.0 * vary, 70.0, 0.8), (4100.0, 120.0, 0.5)];
            knock(&mut out, 0.0, 0.08, &tin, &mut n);
            rub(&mut out, &[(1180.0, 160.0, 0.6), (2500.0, 700.0, 1.0), (5200.0, 2200.0, 0.4)], &mut n, 700.0, |t| {
                swell(t, 0.02, 0.6 * vary)
            });
            knock(&mut out, 0.58, 0.05, &tin, &mut n);
            0.08
        }
        Noises::Bread => {
            out = vec![0.0; seconds(0.7)];
            rub(&mut out, &[(1400.0, 1200.0, 1.0), (4200.0, 2600.0, 0.5)], &mut n, 140.0, |t| {
                swell(t, 0.0, 0.6 * vary)
            });
            0.05
        }
        Noises::Bite | Noises::Chew => {
            let crust = which == Noises::Bite;
            out = vec![0.0; seconds(0.3)];
            for _ in 0..if crust { 16 } else { 6 } {
                let (t, f) = (0.17 * n.next().abs(), 1300.0 + 2400.0 * n.next().abs());
                let l = 0.2 + 0.8 * n.next().abs();
                knock(&mut out, t, l, &[(f, 500.0, 1.0), (330.0, 160.0, 0.5)], &mut n);
            }
            if crust { 0.075 } else { 0.045 }
        }
        Noises::Sip => {
            out = vec![0.0; seconds(1.0)];
            // Air drawn in over something hot, and then it is swallowed.
            rub(&mut out, &[(1700.0, 700.0, 1.0), (3100.0, 1200.0, 0.6)], &mut n, 90.0, |t| swell(t, 0.0, 0.34 * vary));
            water(&mut out, &mut n, 0.016, 900.0, |t| t, |t| 0.05 * swell(t, 0.04, 0.32));
            let gulp = [(270.0 * vary, 60.0, 1.0), (620.0, 120.0, 0.4)];
            knock(&mut out, 0.62, 0.09, &gulp, &mut n);
            knock(&mut out, 0.7, 0.06, &gulp, &mut n);
            0.05
        }
        Noises::Pour => {
            out = vec![0.0; seconds(2.1)];
            let on = |t: f32| (t * 6.0).min(1.0) * ((1.75 - t) * 5.0).clamp(0.0, 1.0);
            water(&mut out, &mut n, 0.0042, 620.0, |t| t / 1.8, on);
            rub(&mut out, &[(3600.0, 2600.0, 1.0)], &mut n, 3000.0, |t| on(t) * 0.5);
            // The last drops.
            water(&mut out, &mut n, 0.13, 1100.0, |_| 1.0, |t| if t > 1.75 { 0.5 } else { 0.0 });
            0.1
        }
        Noises::KettleUp => {
            out = vec![0.0; seconds(1.1)];
            knock(&mut out, 0.0, 0.3, &[(1240.0 * vary, 45.0, 1.0), (2720.0, 60.0, 0.6), (510.0, 50.0, 0.5)], &mut n);
            knock(&mut out, 0.09, 0.5, &iron, &mut n);
            // What is in it goes from side to side.
            water(
                &mut out,
                &mut n,
                0.009,
                380.0,
                |_| 0.0,
                |t| 0.14 * (swell(t, 0.25, 0.55) + 0.7 * swell(t, 0.55, 0.85)),
            );
            0.13
        }
        Noises::KettleDown => {
            out = vec![0.0; seconds(1.1)];
            knock(&mut out, 0.0, 1.0, &iron, &mut n);
            knock(&mut out, 0.055 * vary, 0.4, &iron, &mut n);
            water(&mut out, &mut n, 0.009, 360.0, |_| 0.0, |t| 0.12 * swell(t, 0.05, 0.4));
            knock(&mut out, 0.32, 0.12, &[(1240.0, 45.0, 1.0), (2720.0, 60.0, 0.6)], &mut n);
            0.2
        }
        Noises::Shoe => {
            out = vec![0.0; seconds(0.7)];
            rub(&mut out, &[(850.0, 700.0, 1.0), (2300.0, 1500.0, 0.3)], &mut n, 220.0, |t| 0.25 * swell(t, 0.0, 0.26));
            let sole = [(98.0 * vary, 38.0, 1.0), (235.0, 70.0, 0.7), (680.0, 220.0, 0.25)];
            knock(&mut out, 0.3, 1.0, &sole, &mut n);
            knock(&mut out, 0.36 * vary, 0.35, &sole, &mut n);
            0.2
        }
        Noises::Blow => {
            out = vec![0.0; seconds(0.6)];
            rub(&mut out, &[(780.0, 700.0, 1.0), (2100.0, 1700.0, 0.5)], &mut n, 4000.0, |t| {
                (t * 14.0).min(1.0) * (1.0 - t / 0.5).max(0.0)
            });
            0.06
        }
        Noises::TapOn => {
            // It goes round and round, so its end has to go over into its beginning.
            let (long, lap) = (seconds(7.3), seconds(0.5));
            let mut x = vec![0.0; long + lap];
            water(&mut x, &mut n, 0.0034, 540.0, |_| 0.2, |_| 0.5);
            rub(&mut x, &[(1500.0, 1300.0, 1.0), (4300.0, 3200.0, 0.7), (360.0, 160.0, 0.5)], &mut n, 5000.0, |_| 0.9);
            out = x[..long].to_vec();
            for i in 0..lap {
                let t = i as f32 / lap as f32;
                out[i] = x[i] * t.sqrt() + x[long + i] * (1.0 - t).sqrt();
            }
            let top = out.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
            out.iter_mut().for_each(|x| *x *= 0.075 / top);
            return out;
        }
        Noises::TapOff => {
            out = vec![0.0; seconds(3.4)];
            // The washer squeaks, a pipe in the wall answers, and it drips.
            let mut phase = 0.0;
            for i in 0..seconds(0.2) {
                let t = i as f32 / seconds(0.2) as f32;
                phase += (760.0 + 420.0 * t * vary) / R;
                out[i] += ((phase * TAU).sin() + 0.4 * (phase * 2.0 * TAU).sin()) * swell(t, 0.0, 1.0) * 0.12;
            }
            let pipe = [(112.0 * vary, 14.0, 1.0), (338.0, 30.0, 0.7), (790.0, 50.0, 0.4)];
            knock(&mut out, 0.24, 0.9, &pipe, &mut n);
            knock(&mut out, 0.36 * vary, 0.4, &pipe, &mut n);
            for t in [0.75, 1.35 * vary, 2.4, 3.1] {
                water(&mut out[seconds(t)..], &mut n, 9.0, 1250.0, |_| 0.4, |_| 0.35);
            }
            0.13
        }
        Noises::LaughHers
        | Noises::LaughHis
        | Noises::SobHers
        | Noises::SobHis
        | Noises::SighHers
        | Noises::SighHis
        | Noises::CoughHers
        | Noises::CoughHis
        | Noises::MutterHers
        | Noises::MutterHis => {
            use Noises::*;
            let hers = matches!(which, LaughHers | SobHers | SighHers | CoughHers | MutterHers);
            let voice = if hers { Voice::INSPECTOR } else { Voice::PRISONER };
            // Each at its place between a word said aloud, at -18, and the silence of the room.
            let (cry, loudest) = match which {
                LaughHers | LaughHis => (Cry::Laugh, -17.0),
                SobHers | SobHis => (Cry::Sob, -26.0),
                SighHers | SighHis => (Cry::Sigh, -32.0),
                CoughHers | CoughHis => (Cry::Cough, -25.0),
                _ => (Cry::Mutter, -29.0),
            };
            let mut out = utter(cry, &voice, take);
            let mean = |x: &[f32]| x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32;
            let top = out.chunks(seconds(0.1)).map(mean).fold(1e-12, f32::max);
            let turn = 10f32.powf(loudest / 20.0) / top.sqrt();
            out.iter_mut().for_each(|x| *x *= turn);
            return out;
        }
        Noises::Few(_) => return vec![],
        Noises::Tick => {
            out = vec![0.0; seconds(0.06)];
            knock(&mut out, 0.0, 1.0, &[(1900.0 * vary, 500.0, 1.0), (4200.0, 1400.0, 0.4)], &mut n);
            0.05
        }
        Noises::Low => {
            out = vec![0.0; seconds(2.6)];
            for (i, o) in out.iter_mut().enumerate() {
                let t = i as f32 / R;
                let env = (t * 9.0).min(1.0) * (-t * 1.5).exp();
                let beat = (TAU * 55.0 * t).sin() + 0.7 * (TAU * 58.3 * t).sin() + 0.25 * (TAU * 110.4 * t).sin();
                *o = beat * env;
            }
            0.3
        }
    };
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
    /// While a hand is on its way to the key it is still as it was.
    pub(crate) key: Option<bool>,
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
            key: None,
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
        if t.is_multiple_of(24_000) {
            self.goal = 0.15 + 0.7 * self.n.next().abs();
        }
        self.gust += (self.goal - self.gust) * 0.00002;
        let w = self.n.next();
        let wind = (self.wind[0].run(w) + 0.5 * self.wind[1].run(w)) * self.gust * self.gust;
        // A wall clock, a tick and a tock.
        let beat = t % RATE as u64;
        let tick =
            if beat < 60 { self.n.next() * if (t / RATE as u64).is_multiple_of(2) { 1.0 } else { 0.72 } } else { 0.0 };
        let c = self.clock[0].run(tick) + 0.6 * self.clock[1].run(tick) + 0.5 * self.clock[2].run(tick);
        // The motor winds up and runs down.
        let goal = self.key.unwrap_or(self.tape) as u8 as f32;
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
                let x: Vec<f32> = noise(k, take).iter().collect();
                assert!(x.iter().all(|v| v.is_finite() && v.abs() < 0.95), "{k:?}");
                assert!(x.iter().any(|v| v.abs() > 0.015), "{k:?}");
                if k != Noises::TapOn {
                    assert!(x[x.len() - 1].abs() < 0.01, "{k:?} ends with a click");
                }
            }
        }
    }

    #[test]
    fn what_hands_do_is_heard_when_they_do_it() {
        let x = noise(Noises::at(&[(Noises::Tap, 0.5), (Noises::Tap, 1.0)]).after(0.25), 1);
        let loud = |a: f32, b: f32| (seconds(a)..seconds(b)).map(|i| x.get(i).abs()).fold(0.0, f32::max);
        assert!(loud(0.0, 0.74) == 0.0 && loud(0.75, 0.8) > 0.05 && loud(1.15, 1.24) < 0.01 && loud(1.25, 1.3) > 0.05);
    }

    #[test]
    fn a_tap_runs_until_it_is_turned_off() {
        let mut m = crate::Mixer::new(0.8);
        m.play(noise(Noises::TapOff, 0), 0.0, 1.0);
        assert_eq!(m.busy(), 0, "nothing to turn off");
        m.play(noise(Noises::TapOn, 0), 0.0, 1.0);
        m.play(noise(Noises::TapOn, 1), 0.0, 1.0);
        assert_eq!(m.busy(), 1, "there is only one tap");
        m.pass(100.0);
        assert_eq!(m.busy(), 1);
        m.play(noise(Noises::TapOff, 0), 0.0, 1.0);
        let last: Vec<f32> = (0..RATE * 4).map(|_| m.next().0).collect();
        assert_eq!(m.busy(), 0);
        assert!(last.windows(2).all(|w| (w[1] - w[0]).abs() < 0.2));
        // The motor waits for the hand.
        let mut m = crate::Mixer::new(1.0);
        let level = |m: &mut crate::Mixer| (0..RATE / 4).map(|_| m.next().0.abs()).sum::<f32>();
        let quiet = level(&mut m);
        m.play(noise(Noises::RecorderOn.after(1.5), 0), 0.0, 1.0);
        m.air.tape = true;
        level(&mut m);
        level(&mut m);
        assert!(level(&mut m) < quiet * 1.3);
        for _ in 0..RATE * 3 {
            m.next();
        }
        assert!(level(&mut m) > quiet * 1.3);
        // Round the corner there is no click.
        let t = noise(Noises::TapOn, 3);
        let step = |i: usize| (t.get(i + 1) - t.get(i)).abs();
        let most = (0..t.len() - 2).map(step).fold(0.0, f32::max);
        assert!(step(t.len() - 1) <= most);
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
