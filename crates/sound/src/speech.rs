//! From a written line to somebody saying it.

use crate::manner::{How, Way};
use crate::phone::{Sort, phone};
use crate::synth::*;
use crate::tongue::Tongue;
use crate::tune::{Score, pitch_at, score, vowels_around, wordless};

/// Where the mouth is at one moment, for the face.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouth {
    pub open: f32,
    pub round: f32,
}

/// One sound of a line and its place in it, for whoever wants to measure.
#[derive(Clone, Copy, Debug)]
pub struct Sound {
    pub key: &'static str,
    /// In seconds.
    pub at: f32,
    pub seconds: f32,
    pub strong: bool,
}

/// A line that is ready to be said: everything is known about it, but nobody has said it yet. Making this takes no
/// time. Making the sound does.
pub struct Plan {
    shapes: Vec<Shape>,
    voice: Voice,
    seed: u32,
    gain: f32,
    /// The mouth, `MOUTHS` times a second.
    pub mouth: Vec<Mouth>,
    /// When each word of the line begins, in seconds.
    pub words: Vec<f32>,
    pub sounds: Vec<Sound>,
}

/// Somebody saying something.
pub struct Utterance {
    pub samples: Vec<f32>,
    pub mouth: Vec<Mouth>,
    pub words: Vec<f32>,
    pub sounds: Vec<Sound>,
}

impl Utterance {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / RATE as f32
    }
}

pub const MOUTHS: usize = 60;

/// `is_name` says which words are names of people or places.
pub fn say(
    line: &str,
    tongue: Tongue,
    voice: &Voice,
    how: impl Into<How>,
    is_name: impl Fn(&str) -> bool,
) -> Utterance {
    let p = plan(line, tongue, voice, how, is_name);
    let mut samples = Vec::with_capacity(p.len());
    p.say(|x| {
        samples.extend_from_slice(x);
        true
    });
    Utterance { samples, mouth: p.mouth, words: p.words, sounds: p.sounds }
}

/// The same line said by the same voice in the same way is always the same.
pub fn plan(line: &str, tongue: Tongue, voice: &Voice, how: impl Into<How>, is_name: impl Fn(&str) -> bool) -> Plan {
    let how = how.into();
    let mut way = how.way();
    let seed = line.bytes().fold(7 + voice.pitch as u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let score = score(line, tongue, voice, how.manner, &way, seed, is_name);
    // Full vowels carry further than short ones. Nobody should have to be turned up for the language they speak.
    way.loud += if tongue == Tongue::Haskan { 1.0 } else { -1.0 };
    build(score, voice, &way, &how, seed)
}

/// What people make that is no word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cry {
    Laugh,
    Sob,
    Sigh,
    Cough,
    Mutter,
}

pub(crate) fn utter(cry: Cry, voice: &Voice, take: u32) -> Vec<f32> {
    use crate::manner::Manner;
    let how = match cry {
        Cry::Laugh => How::from(Manner::Laughing),
        Cry::Sob => How::from(Manner::Weeping),
        Cry::Mutter => How { whisper: true, ..How::default() },
        _ => How::default(),
    };
    let seed = take.wrapping_mul(7919) ^ voice.pitch as u32;
    let p = if cry == Cry::Mutter {
        // Whatever it is, nobody is meant to hear it.
        let line = ["Not that one, and not him.", "Nine, and three, and one more.", "Well, well."][take as usize % 3];
        let tongue = if voice.pitch > 150.0 { Tongue::Haskan } else { Tongue::Veluan };
        plan(line, tongue, voice, how, |_| false)
    } else {
        build(wordless(cry, seed), voice, &how.way(), &how, seed)
    };
    let mut out = Vec::with_capacity(p.len());
    p.say(|x| {
        out.extend_from_slice(x);
        true
    });
    out
}

impl Plan {
    /// In samples.
    pub fn len(&self) -> usize {
        self.shapes.len() * step()
    }
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }
    pub fn seconds(&self) -> f32 {
        self.len() as f32 / RATE as f32
    }
    /// Make the sound, a mouthful at a time, for as long as `out` wants more of it.
    pub fn say(&self, mut out: impl FnMut(&[f32]) -> bool) {
        let mut throat = Throat::new(&self.voice, self.seed);
        let mut some = Vec::with_capacity(64 * step());
        for (i, p) in self.shapes.iter().enumerate() {
            throat.say(p, self.shapes.get(i + 1).unwrap_or(p), &mut some);
            if some.len() >= 64 * step() || i + 1 == self.shapes.len() {
                for x in &mut some {
                    // Soft at the top, so that a burst never clips.
                    let y = *x * self.gain;
                    *x = y / (1.0 + (y * 1.05).abs().powi(4)).sqrt().sqrt();
                }
                if !out(&some) {
                    return;
                }
                some.clear();
            }
        }
    }
}

/// Where a consonant pulls the second resonance, and how much it gives in to the vowel beside it.
fn pull(key: &str) -> Option<(f32, f32)> {
    Some(match key {
        "p" | "b" | "m" | "f" | "v" => (900.0, 0.72),
        "t" | "d" | "s" | "z" | "n" => (1760.0, 0.38),
        "S" => (1950.0, 0.28),
        "k" | "g" => (1650.0, 0.92),
        "x" => (1450.0, 0.80),
        "l" => (1180.0, 0.32),
        "r" => (1380.0, 0.45),
        _ => return None,
    })
}

fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

fn build(score: Score, v: &Voice, way: &Way, how: &How, seed: u32) -> Plan {
    let step_ms = step() as f32 * 1000.0 / RATE as f32;
    let slots = &score.slots;
    let mut dice = Noise::new(seed ^ 0x9e37);
    // The targets, one after another, without any movement between them.
    let mut raw: Vec<Shape> = vec![];
    let mut mouth: Vec<Mouth> = vec![];
    let mut words = vec![0.0; score.words];
    let mut sounds = vec![];
    // Small changes of pitch that nobody intends: hard sounds push it up, soft ones hold it down.
    let mut push: Vec<f32> = vec![];
    let neutral = phone("@");
    let mut before = neutral;
    // Times are kept to the last bit, so that nothing drifts over a long line.
    let mut clock = 0.0f32;
    for (i, s) in slots.iter().enumerate() {
        let begin = raw.len();
        clock += s.ms;
        let n = ((clock / step_ms).round() as usize).saturating_sub(begin).max(1);
        if let Some(w) = s.word {
            words[w] = begin as f32 * step_ms / 1000.0;
        }
        let p = s.phone;
        sounds.push(Sound {
            key: if s.air > 0.0 { "^" } else { p.key },
            at: begin as f32 * step_ms / 1000.0,
            seconds: n as f32 * step_ms / 1000.0,
            strong: s.strong,
        });
        let (left, right) = vowels_around(slots, i);
        let (left, right) = (left.or(right).unwrap_or(neutral), right.or(left).unwrap_or(neutral));
        let mut f = p.f;
        if p.sort == Sort::Vowel {
            // Nobody hits the same vowel twice, and a hurried one is only half made.
            let weak = if s.strong { 0.0 } else { 0.22 };
            for k in 0..4 {
                f[k] += (neutral.f[k] - f[k]) * weak;
                f[k] *= 1.0 + 0.035 * dice.next() * if k < 2 { 1.0 } else { 0.4 };
            }
            f[0] *= 1.0 + 0.012 * way.loud.max(0.0);
        }
        // The tongue is never still. A vowel leaves for the next sound as soon as it has been reached.
        let sway = [0.05 * dice.next() + 0.03, 0.05 * dice.next()];
        let level = db(s.loud);
        let nasal_next = slots.get(i + 1).is_some_and(|x| x.phone.sort == Sort::Nasal);
        let round = (left.round.max(right.round) * 0.6 + right.round * 0.4).min(1.0);
        for k in 0..n {
            let t = (k as f32 + 0.5) / n as f32;
            let ms = k as f32 * step_ms;
            let mut sh = Shape {
                f,
                b: p.b,
                voice: p.voice * level,
                breath: p.breath * level,
                hiss: p.hiss * level,
                noise: p.noise,
                nose: p.nose,
                ..Shape::default()
            };
            let mut up = 0.0;
            if let Some((at, give)) = pull(p.key) {
                let f2 = left.f[1] + (right.f[1] - left.f[1]) * t;
                sh.f[1] = at + give * (f2 - at);
                sh.f[2] = f[2] + 0.25 * (left.f[2] + (right.f[2] - left.f[2]) * t - f[2]);
            }
            if p.hiss > 0.0 {
                // Rounded lips make the channel longer, and the hiss lower.
                for x in &mut sh.noise {
                    x.0 *= 1.0 - 0.13 * round;
                }
            }
            match p.sort {
                Sort::Stop => {
                    // Shut, then a burst, then air until the voice comes back.
                    let quiet = p.voice == 0.0;
                    let burst = if quiet { 11.0 } else { 7.0 };
                    let open = s.puff.map_or(s.ms, |a| (s.ms - a - burst).max(s.ms * 0.35));
                    if quiet {
                        up = 0.5;
                    } else {
                        up = -0.9;
                    }
                    if ms < open {
                        sh.hiss = 0.0;
                        sh.breath = 0.0;
                        // A soft one hums on for a while behind the shut lips.
                        sh.voice = if quiet { 0.0 } else { p.voice * level * 0.6 * (1.0 - 0.5 * ms / open) };
                        sh.f[0] = if quiet { 280.0 } else { 200.0 };
                    } else if ms < open + burst {
                        sh.voice = 0.0;
                        sh.f[0] = 330.0;
                    } else {
                        sh.hiss *= 0.20;
                        sh.voice = 0.0;
                        sh.breath = if quiet { 0.34 * level } else { 0.08 };
                        sh.f = right.f;
                        sh.f[1] = 0.5 * (sh.f[1] + right.f[1]);
                    }
                    if matches!(p.key, "k" | "g") {
                        sh.noise[0].0 = (sh.f[1] * 1.04).clamp(950.0, 2700.0);
                    }
                }
                Sort::Fricative if p.key == "h" => {
                    // The next vowel, before there is a voice in it. Between two vowels the voice never quite goes.
                    let x = if i > 0 && slots[i - 1].phone.sort == Sort::Vowel { left } else { right };
                    for q in 0..4 {
                        sh.f[q] = x.f[q] + (right.f[q] - x.f[q]) * t;
                    }
                    sh.f[0] *= 1.08;
                    if slots.get(i.wrapping_sub(1)).is_some_and(|x| x.phone.voice > 0.3) && !s.wild {
                        sh.voice = 0.22 * level;
                    }
                }
                Sort::Fricative => {
                    // It swells and fades: the teeth close on it and open again, they do not switch it.
                    sh.hiss *= (t * std::f32::consts::PI).sin().max(0.0).powf(0.8);
                    up = if p.voice > 0.0 { -0.7 } else { 0.4 };
                }
                Sort::Pause if s.air > 0.0 => {
                    // Air going in: the mouth stands open, and it gets louder towards the end and stops short.
                    sh.f = [640.0, 1500.0 + 250.0 * t, 2600.0, 3600.0];
                    sh.b = [260.0, 200.0, 260.0];
                    sh.breath = 0.10 * s.air * (t * 1.4).min(1.0).powf(1.3) * ((1.0 - t) * 7.0).min(1.0);
                }
                Sort::Pause => {
                    // The mouth closes on the last vowel and is ready for the next one before it comes.
                    let x = if t < 0.5 { before } else { right };
                    sh.f = x.f;
                }
                Sort::Vowel => {
                    sh.f[0] *= 1.0 + sway[0] * (1.0 - 2.0 * t) - 0.05 * (2.0 * t - 1.0).powi(2);
                    sh.f[1] *= 1.0 + sway[1] * (2.0 * t - 1.0);
                    if nasal_next && t > 0.45 {
                        sh.nose = 0.35 * (t - 0.45) / 0.55;
                    }
                    if s.breaks {
                        // It gives way in the middle, and comes back too high.
                        let c = (ms - s.ms * 0.42) / 46.0;
                        if (0.0..1.0).contains(&c) {
                            sh.voice *= 0.06;
                            sh.breath += 0.14;
                            sh.creak = 1.0;
                        } else if c >= 1.0 {
                            up = 4.2 * (1.0 - (c - 1.0) * 0.5).max(0.0);
                            sh.voice *= 0.8;
                        }
                    }
                }
                Sort::Nasal => sh.nose = 1.0,
                _ => {}
            }
            sh.press = if s.strong { 0.08 } else { -0.12 };
            raw.push(sh);
            push.push(up);
            let wide = if s.air > 0.0 {
                0.22
            } else if s.wild {
                p.open.max(0.55)
            } else {
                p.open * if s.strong { 1.0 } else { 0.8 }
            };
            mouth.push(Mouth { open: wide, round: p.round });
        }
        if p.sort == Sort::Vowel {
            before = p;
        }
    }

    // Now let it move. Tongues are slower than breath, breath is slower than lips.
    let ms = |x: f32| (x / step_ms).round().max(1.0) as usize;
    let mut shapes = raw.clone();
    for k in 0..4 {
        smooth(&raw, &mut shapes, ms(40.0), |s| s.f[k], |s, v| s.f[k] = v);
    }
    for k in 0..3 {
        smooth(&raw, &mut shapes, ms(20.0), |s| s.b[k], |s, v| s.b[k] = v);
    }
    smooth(&raw, &mut shapes, ms(14.0), |s| s.voice, |s, v| s.voice = v);
    smooth(&raw, &mut shapes, ms(11.0), |s| s.breath, |s, v| s.breath = v);
    smooth(&raw, &mut shapes, ms(4.0), |s| s.hiss, |s, v| s.hiss = v);
    smooth(&raw, &mut shapes, ms(20.0), |s| s.nose, |s, v| s.nose = v);
    smooth(&raw, &mut shapes, ms(40.0), |s| s.press, |s, v| s.press = v);
    smooth(&raw, &mut shapes, ms(8.0), |s| s.creak, |s, v| s.creak = v);

    // The melody, and what the consonants do to it.
    let mut near = 0;
    let line: Vec<Shape> = (0..raw.len())
        .map(|i| Shape { pitch: pitch_at(&score.tune, i as f32 * step_ms, &mut near), ..Shape::default() })
        .collect();
    smooth(&line, &mut shapes, ms(26.0), |s| s.pitch, |s, v| s.pitch = v);
    let line: Vec<Shape> = push.iter().map(|p| Shape { pitch: *p, ..Shape::default() }).collect();
    let mut small = line.clone();
    smooth(&line, &mut small, ms(22.0), |s| s.pitch, |s, v| s.pitch = v);

    // Where the voice runs out.
    let mut tail = vec![(0.0f32, 0.0f32); shapes.len()];
    for (from, to, creak) in &score.ends {
        let (a, z) = ((from / step_ms) as usize, ((to / step_ms) as usize).min(shapes.len()));
        for (i, t) in tail.iter_mut().enumerate().take(z).skip(a) {
            let left = (z - i) as f32 * step_ms;
            t.0 = (1.0 - left / 90.0).max(0.0);
            t.1 = creak * (1.0 - left / 230.0).clamp(0.0, 1.0).sqrt();
        }
    }

    let mut shake = Noise::new(seed ^ 0x5bd1);
    let mut wander = 0.0f32;
    let whole = db(way.loud);
    let wobble = 5.4 + 0.9 * dice.next();
    for (i, s) in shapes.iter_mut().enumerate() {
        let t = i as f32 * step_ms / 1000.0;
        wander += (shake.next() - wander) * 0.04;
        let tremble = way.shake * ((t * wobble * std::f32::consts::TAU).sin() * 0.42 + wander * 2.4);
        let (fade, creak) = tail[i];
        let semis = s.pitch + small[i].pitch + tremble;
        s.pitch = v.pitch * 2f32.powf(semis / 12.0);
        let loud = whole * db(tremble * 1.8) * (1.0 - 0.75 * fade * fade);
        let voice = s.voice * loud;
        s.press = (s.press + v.press + way.press - 0.5 * fade).clamp(-1.0, 1.0);
        s.creak = (s.creak + creak).min(1.0);
        s.rough = way.rough;
        s.breath = s.breath * whole + (way.air + 0.10 * fade) * s.voice * whole;
        s.hiss *= db(way.loud * 0.6);
        s.voice = voice;
        if way.smile > 0.0 {
            for k in 0..3 {
                s.f[k] *= 1.0 + way.smile;
            }
        }
        if how.whisper {
            // The cords stand apart: only air goes through the same mouth, and it rings a little higher.
            s.breath = (s.breath * 0.6 + s.voice * 0.62).min(1.2);
            s.voice = 0.0;
            s.creak = 0.0;
            s.f[0] = s.f[0] * 1.12 + 60.0;
            for b in &mut s.b {
                *b *= 1.25;
            }
        }
    }

    let per = 1000.0 / MOUTHS as f32 / step_ms;
    let mut open = vec![];
    let mut at = Mouth::default();
    for i in 0..(mouth.len() as f32 / per) as usize {
        let goal = mouth[(((i as f32 + 0.5) * per) as usize).min(mouth.len() - 1)];
        at.open += (goal.open - at.open) * 0.5;
        at.round += (goal.round - at.round) * 0.4;
        open.push(at);
    }
    Plan { shapes, voice: *v, seed, gain: v.gain, mouth: open, words, sounds }
}

/// Slide a soft window over one part of the shape.
fn smooth(from: &[Shape], to: &mut [Shape], half: usize, get: impl Fn(&Shape) -> f32, set: impl Fn(&mut Shape, f32)) {
    let weights: Vec<f32> = (0..=2 * half)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 1.0) / (2.0 * half as f32 + 2.0)).cos())
        .collect();
    let sum: f32 = weights.iter().sum();
    for i in 0..from.len() {
        let mut v = 0.0;
        for (k, w) in weights.iter().enumerate() {
            let j = (i + k).saturating_sub(half).min(from.len() - 1);
            v += get(&from[j]) * w;
        }
        set(&mut to[i], v / sum);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manner::{Manner, Mood};
    use crate::tune::Slot;

    const LINE: &str = "Where were you when the bell went? I was in Marrel, mending a net.";

    fn names(w: &str) -> bool {
        ["Marrel", "Tevin", "Osk"].contains(&w)
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|x| x * x).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    /// Decibels of what is loud in it, so that pauses do not count.
    fn loudness(x: &[f32]) -> f32 {
        let mut b: Vec<f32> = x.chunks(RATE / 50).map(rms).collect();
        b.sort_by(f32::total_cmp);
        20.0 * rms(&b[b.len() / 2..]).max(1e-6).log10()
    }

    /// The middle of the pitch while there is a voice, in semitones above 100 Hz.
    fn height(p: &Plan) -> f32 {
        let mut x: Vec<f32> = p.shapes.iter().filter(|s| s.voice > 0.3).map(|s| s.pitch).collect();
        x.sort_by(f32::total_cmp);
        12.0 * (x[x.len() / 2] / 100.0).log2()
    }

    const BOTH: [(Tongue, Voice); 2] = [(Tongue::Haskan, Voice::INSPECTOR), (Tongue::Veluan, Voice::PRISONER)];

    #[test]
    fn it_is_sound_and_not_noise() {
        for (t, v) in BOTH {
            for m in Manner::ALL {
                let u = say(LINE, t, &v, m, names);
                assert!(u.samples.iter().all(|x| x.is_finite() && x.abs() < 1.0), "{t:?} {m:?}");
                let loud = loudness(&u.samples);
                assert!((-32.0..-9.0).contains(&loud), "{t:?} {m:?}: {loud}");
                assert_eq!(u.words.len(), 14);
                assert!(u.words.windows(2).all(|w| w[0] < w[1]));
                assert!(u.words[13] < u.seconds());
                assert!(u.mouth.iter().any(|m| m.open > 0.5) && u.mouth.iter().any(|m| m.open < 0.2));
                assert!((u.mouth.len() as f32 / MOUTHS as f32 - u.seconds()).abs() < 0.05, "a mouth for every moment");
                // It comes out of silence and goes back into it.
                assert!(rms(&u.samples[..200]) < 0.004 && rms(&u.samples[u.samples.len() - 200..]) < 0.004, "{m:?}");
            }
        }
    }

    #[test]
    fn a_feeling_can_be_told_from_a_plain_voice() {
        // Semitones, decibels and speed against the same line said plainly.
        let line = "I was in Marrel, mending a net, and the lamp was out.";
        for (t, v) in BOTH {
            let measure = |how: How| {
                let (p, u) = (plan(line, t, &v, how, names), say(line, t, &v, how, names));
                let spoken: f32 = p.sounds.iter().filter(|s| !"_^".contains(s.key)).map(|s| s.seconds).sum();
                (height(&p), loudness(&u.samples), spoken)
            };
            let plain = measure(Manner::Plain.into());
            let against = |how: How| {
                let x = measure(how);
                (x.0 - plain.0, x.1 - plain.1, plain.2 / x.2)
            };
            let hard = against(Manner::Hard.into());
            assert!(hard.0 > 2.5 && hard.1 > 3.5, "anger is higher and louder: {hard:?}");
            let afraid = against(Manner::Afraid.into());
            assert!(afraid.0 > 2.5 && afraid.1 < -1.5 && afraid.2 > 1.08, "fear is high, thin and quick: {afraid:?}");
            let gentle = against(Manner::Gentle.into());
            assert!(gentle.1 < -3.0 && gentle.2 < 0.96, "gentle is soft and slow: {gentle:?}");
            let cold = against(Manner::Cold.into());
            assert!(cold.0 < -1.2 && cold.2 < 1.0, "cold is low: {cold:?}");
            let mood = against(How { mood: Mood { anger: 1.0, ..Mood::default() }, ..How::default() });
            assert!(mood.0 > 1.0 && mood.1 > 1.5, "somebody angry sounds it whatever the line: {mood:?}");
            // Whoever repeats it takes half of it.
            let told = against(How { manner: Manner::Hard, share: 0.5, ..How::default() });
            assert!(told.0 < hard.0 * 0.7 && told.1 < hard.1 * 0.75, "{told:?} {hard:?}");
        }
    }

    #[test]
    fn a_question_is_highest_where_it_asks() {
        for (t, v) in BOTH {
            for line in
                ["Who brought the rest?", "Have you a child, yes or no?", "Were you alone in the boat that night?"]
            {
                for m in [Manner::Plain, Manner::Cold, Manner::Hard, Manner::Gentle] {
                    let p = plan(line, t, &v, m, names);
                    let at = |s: &Sound| {
                        let i = ((s.at + s.seconds * 0.7) * RATE as f32) as usize / step();
                        12.0 * p.shapes[i].pitch.log2()
                    };
                    let vowel = |s: &&Sound| phone(s.key).sort == Sort::Vowel;
                    let all: Vec<f32> = p.sounds.iter().filter(vowel).map(at).collect();
                    let asked = p.sounds.iter().filter(vowel).rfind(|s| s.strong).map(at).unwrap();
                    let mean = all.iter().sum::<f32>() / all.len() as f32;
                    assert!(asked - mean > 1.5, "{t:?} {m:?} {line}: {asked} over {mean}");
                    assert!(all[all.len() - 1] > mean - 0.5, "{t:?} {m:?} {line} does not fall away");
                }
            }
        }
    }

    #[test]
    fn a_whisper_has_no_voice_in_it() {
        for t in [Tongue::Haskan, Tongue::Veluan] {
            let v = Voice::INTERPRETER;
            let p = plan(LINE, t, &v, How { whisper: true, ..How::default() }, names);
            assert!(p.shapes.iter().all(|s| s.voice == 0.0));
            let mut x = vec![];
            p.say(|s| {
                x.extend_from_slice(s);
                true
            });
            let quieter = loudness(&say(LINE, t, &v, Manner::Plain, names).samples) - loudness(&x);
            assert!((7.0..17.0).contains(&quieter), "{t:?}: {quieter} dB under the voice");
        }
    }

    #[test]
    fn a_name_is_made_of_the_same_sounds_whoever_says_it() {
        let of = |t: Tongue, v: &Voice| {
            let u = say("Marrel.", t, v, Manner::Plain, names);
            u.sounds.iter().filter(|s| !"_^".contains(s.key)).map(|s| (s.key, s.strong)).collect::<Vec<_>>()
        };
        assert_eq!(of(Tongue::Haskan, &Voice::INSPECTOR), of(Tongue::Veluan, &Voice::PRISONER));
        assert_eq!(of(Tongue::Haskan, &Voice::INSPECTOR).len(), 5);
    }

    #[test]
    fn the_mouth_shuts_when_the_lips_do() {
        let u = say("Marrel, Marrel, Marrel.", Tongue::Veluan, &Voice::PRISONER, Manner::Plain, names);
        let open = |s: &Sound| u.mouth[((s.at + s.seconds * 0.8) * MOUTHS as f32) as usize].open;
        let of = |key: &str| {
            u.sounds.iter().filter(|s| s.key == key).map(open).fold((1.0f32, 0.0f32), |a, x| (a.0.min(x), a.1.max(x)))
        };
        assert!(of("m").1 < 0.3 && of("a").0 > 0.6, "{:?} {:?}", of("m"), of("a"));
    }

    /// How loud each sound is between two vowels, against the vowel, in decibels,
    /// and where most of it lies. `cargo test -p interp_sound levels -- --nocapture`
    fn level(key: &'static str, v: &Voice) -> (f32, f32) {
        let slot = |k: &str, ms: f32| Slot { strong: true, puff: Some(24.0), ..Slot::of(k, ms) };
        let p = phone(key);
        let ms = if p.sort == Sort::Tap { 30.0 } else { 160.0 };
        let slots = vec![slot("a", 200.0), slot(key, ms), slot("a", 300.0)];
        let how = How::default();
        let mut samples = vec![];
        build(Score { slots, ..Score::default() }, v, &how.way(), &how, 0).say(|x| {
            samples.extend_from_slice(x);
            true
        });
        let at = |from: f32, to: f32| {
            let x = &samples[(from * RATE as f32 / 1000.0) as usize..(to * RATE as f32 / 1000.0) as usize];
            let e = rms(x);
            // The centre of its spectrum, from how fast it changes.
            let d = (x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / x.len() as f32).sqrt();
            (e, (d / e.max(1e-9) * 0.5).min(1.0).asin() * RATE as f32 / std::f32::consts::PI)
        };
        let vowel = at(80.0, 180.0).0;
        let (e, c) = match p.sort {
            Sort::Stop => at(200.0 + ms - 36.0, 200.0 + ms),
            Sort::Tap => at(205.0, 225.0),
            _ => at(240.0, 330.0),
        };
        (20.0 * (e / vowel).log10(), c)
    }

    #[test]
    fn levels_are_those_of_speech() {
        // Rough ranges for real speech, against an open vowel.
        let wanted: &[(&str, f32, f32)] = &[
            ("e", -6.0, 3.0),
            ("i", -10.0, 1.0),
            ("o", -6.0, 3.0),
            ("u", -10.0, 1.0),
            ("l", -12.0, -2.0),
            ("m", -16.0, -4.0),
            ("n", -16.0, -4.0),
            ("s", -18.0, -6.0),
            ("S", -15.0, -4.0),
            ("f", -30.0, -15.0),
            ("x", -20.0, -8.0),
            ("v", -20.0, -6.0),
            ("z", -18.0, -6.0),
            ("h", -26.0, -10.0),
            ("p", -26.0, -8.0),
            ("t", -22.0, -6.0),
            ("k", -22.0, -6.0),
            ("r", -14.0, -2.0),
        ];
        let mut wrong = vec![];
        for (who, v) in [("inspector", Voice::INSPECTOR), ("prisoner", Voice::PRISONER)] {
            for (k, lo, hi) in wanted {
                let (db, c) = level(k, &v);
                println!("{who} {k}: {db:6.1} dB, centred on {c:5.0} Hz");
                if db < *lo || db > *hi {
                    wrong.push(format!("{who} {k} is {db:.1} dB, not {lo} to {hi}"));
                }
            }
        }
        assert!(level("s", &Voice::INSPECTOR).1 > 4500.0, "s is high");
        assert!(level("S", &Voice::INSPECTOR).1 < level("s", &Voice::INSPECTOR).1 - 1000.0, "sh is lower than s");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn long_lines_take_longer_and_the_same_line_is_the_same() {
        let f = |s: &str, m| say(s, Tongue::Veluan, &Voice::PRISONER, m, names);
        let long = f("I was at the landing all night, mending a net.", Manner::Plain).seconds();
        assert!(long > 1.6 * f("I was there.", Manner::Plain).seconds());
        for m in Manner::ALL {
            assert_eq!(f("I was there.", m).samples, f("I was there.", m).samples);
        }
    }
}
