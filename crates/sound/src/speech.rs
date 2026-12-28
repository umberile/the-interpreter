//! From a written line to somebody saying it.

use crate::phone::{Phone, Sort, phone};
use crate::synth::*;
use crate::tongue::{Tongue, Word};

/// How it is said. Matches the tones and signs in the content.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Manner {
    #[default]
    Plain,
    Gentle,
    Cold,
    Hard,
    Pleading,
    Bitter,
    Warm,
    Afraid,
    Mocking,
    Formal,
    Weeping,
    Laughing,
}

struct Way {
    pace: f32,
    pitch: f32,
    range: f32,
    loud: f32,
    breath: f32,
    /// A shake in the voice.
    shake: f32,
    dull: f32,
}

impl Manner {
    fn way(self) -> Way {
        let w = |pace, pitch, range, loud, breath, shake, dull| Way { pace, pitch, range, loud, breath, shake, dull };
        match self {
            Manner::Plain => w(1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0),
            Manner::Gentle => w(0.92, -0.4, 0.9, 0.8, 0.05, 0.0, 0.14),
            Manner::Cold => w(0.95, -1.0, 0.55, 0.92, 0.0, 0.0, 0.0),
            Manner::Hard => w(1.04, 0.8, 1.15, 1.25, 0.0, 0.0, -0.14),
            Manner::Pleading => w(1.05, 2.0, 1.35, 0.95, 0.05, 0.25, 0.04),
            Manner::Bitter => w(0.94, -0.6, 1.1, 1.0, 0.02, 0.0, -0.05),
            Manner::Warm => w(0.95, 0.3, 1.25, 0.95, 0.03, 0.0, 0.08),
            Manner::Afraid => w(1.14, 2.4, 0.85, 0.78, 0.1, 0.4, 0.08),
            Manner::Mocking => w(0.96, 0.8, 1.7, 1.05, 0.0, 0.0, -0.05),
            Manner::Formal => w(0.93, -0.3, 0.75, 1.0, 0.0, 0.0, 0.0),
            Manner::Weeping => w(0.84, 1.8, 1.2, 0.85, 0.14, 1.0, 0.1),
            Manner::Laughing => w(1.06, 2.2, 1.6, 1.1, 0.08, 0.0, -0.05),
        }
    }
}

/// Where the mouth is at one moment, for the face.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouth {
    pub open: f32,
    pub round: f32,
}

/// Somebody saying something.
pub struct Utterance {
    pub samples: Vec<f32>,
    /// The mouth, `MOUTHS` times a second.
    pub mouth: Vec<Mouth>,
    /// When each word of the line begins, in seconds.
    pub words: Vec<f32>,
}

impl Utterance {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / RATE as f32
    }
}

pub const MOUTHS: usize = 60;

struct Slot {
    phone: &'static Phone,
    ms: f32,
    strong: bool,
    /// Where in the melody: semitones from the speaker's own pitch.
    tune: f32,
    word: Option<usize>,
    /// Louder or softer than the rest.
    loud: f32,
}

/// `is_name` says which words are names of people or places.
pub fn say(line: &str, tongue: Tongue, voice: &Voice, manner: Manner, is_name: impl Fn(&str) -> bool) -> Utterance {
    let way = manner.way();
    let mut slots: Vec<Slot> = vec![pause(40.0)];
    let mut starts = 0;
    let phrases = split_phrases(line);
    let many = phrases.len();
    for (pi, phrase) in phrases.iter().enumerate() {
        let words: Vec<(usize, Word)> = phrase
            .words
            .iter()
            .map(|w| {
                let i = starts;
                starts += 1;
                (i, if is_name(w) { tongue.name(w) } else { tongue.word(w) })
            })
            .collect();
        let total: usize = words.iter().map(|w| w.1.syllables.len()).sum();
        let mut at = 0;
        let last_strong = words
            .iter()
            .flat_map(|w| w.1.syllables.iter())
            .enumerate()
            .filter(|(_, s)| s.strong)
            .map(|(i, _)| i)
            .last()
            .unwrap_or(0);
        for (wi, w) in &words {
            for (si, syl) in w.syllables.iter().enumerate() {
                let through = at as f32 / total.max(1) as f32;
                let tune = melody(tongue, phrase.ending, through, syl.strong, at == last_strong, pi, many);
                let first = si == 0;
                for (k, key) in syl.sounds.iter().enumerate() {
                    let p = phone(key);
                    let mut ms = p.ms;
                    match (tongue, p.sort) {
                        (Tongue::Haskan, Sort::Vowel) => ms *= if syl.strong { 0.92 } else { 0.66 },
                        (Tongue::Veluan, Sort::Vowel) => ms *= if syl.long { 1.65 } else { 0.98 },
                        (Tongue::Veluan, _) => ms *= 0.92,
                        (Tongue::Haskan, Sort::Stop) if k > syl.heart => ms *= 1.12,
                        _ => {}
                    }
                    if w.name {
                        // Names are said with care. They are the thing everybody hears.
                        ms *= 1.14;
                    }
                    if at + 1 == total && k >= syl.heart {
                        ms *= if tongue == Tongue::Veluan { 1.4 } else { 1.18 };
                    }
                    slots.push(Slot {
                        phone: p,
                        ms: ms / (voice.pace * way.pace),
                        strong: syl.strong,
                        tune,
                        word: (first && k == 0).then_some(*wi),
                        loud: if w.name {
                            1.15
                        } else if syl.strong {
                            1.0
                        } else {
                            0.8
                        },
                    });
                }
                at += 1;
            }
            if tongue == Tongue::Haskan && w.syllables.len() > 1 {
                slots.push(pause(12.0));
            }
        }
        slots.push(pause(match phrase.ending {
            End::Comma => 170.0,
            _ => 330.0,
        }));
        if manner == Manner::Weeping && pi + 1 < many {
            slots.push(Slot { ms: 260.0, loud: 0.5, ..pause(0.0) });
            // A breath caught on the way in.
            slots.push(Slot { phone: phone("h"), ms: 210.0, strong: false, tune: 0.0, word: None, loud: 0.75 });
            slots.push(pause(90.0));
        }
    }
    slots.push(pause(120.0));
    build(&slots, voice, &way, manner, starts, line)
}

fn pause(ms: f32) -> Slot {
    Slot { phone: phone("_"), ms, strong: false, tune: 0.0, word: None, loud: 1.0 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    Full,
    Comma,
    Question,
    Shout,
}

struct Phrase<'a> {
    words: Vec<&'a str>,
    ending: End,
}

fn split_phrases(line: &str) -> Vec<Phrase<'_>> {
    let mut out = vec![];
    let mut words = vec![];
    for w in line.split_whitespace() {
        let clean = w.trim_matches(|c: char| !c.is_alphanumeric());
        if !clean.is_empty() {
            words.push(clean);
        }
        let tail = w.trim_end_matches(|c: char| matches!(c, '"' | '\'' | '\u{2019}' | '\u{201d}' | ')'));
        let ending = match tail.chars().last() {
            Some('.' | '\u{2026}' | ':') => Some(End::Full),
            Some('?') => Some(End::Question),
            Some('!') => Some(End::Shout),
            Some(',' | ';') => Some(End::Comma),
            _ => None,
        };
        if let Some(ending) = ending {
            if !words.is_empty() {
                out.push(Phrase { words: std::mem::take(&mut words), ending });
            }
        }
    }
    if !words.is_empty() {
        out.push(Phrase { words, ending: End::Full });
    }
    out
}

/// Semitones above or below the speaker's own pitch, before their range is applied.
fn melody(t: Tongue, end: End, through: f32, strong: bool, last: bool, phrase: usize, many: usize) -> f32 {
    // Everything sinks a little as the breath runs out.
    let sink = 0.5 - through * 1.1 - if many > 1 { phrase as f32 / many as f32 * 0.5 } else { 0.0 };
    match t {
        // Haskan is level, with a knock on the first syllable and a drop at the end.
        Tongue::Haskan => {
            let knock = if strong { 0.55 } else { -0.1 };
            let close = match end {
                End::Question => through * through * 1.7,
                End::Comma => through * 0.5,
                _ => -through * through * 0.9,
            };
            sink * 0.7 + knock + close
        }
        // Veluan swings: up into the strong syllable, and over the top at the end.
        Tongue::Veluan => {
            let swing = if strong { 0.95 } else { -0.35 };
            let close = match (end, last) {
                (End::Question, _) => 0.3 + (1.0 - through) * 0.6 - if through > 0.8 { 0.5 } else { 0.0 },
                (End::Comma, true) => 0.8,
                (_, true) => 0.5,
                _ if through > 0.85 => -1.1,
                _ => 0.0,
            };
            sink + swing + close
        }
    }
}

fn build(slots: &[Slot], v: &Voice, way: &Way, manner: Manner, words: usize, line: &str) -> Utterance {
    let step_ms = step() as f32 * 1000.0 / RATE as f32;
    let seed = line.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    // The targets, one after another, without any movement between them.
    let mut raw: Vec<Shape> = vec![];
    let mut mouth: Vec<Mouth> = vec![];
    let mut starts = vec![0.0; words];
    let mut fallback = phone("@");
    for (i, s) in slots.iter().enumerate() {
        let n = (s.ms / step_ms).round().max(1.0) as usize;
        if let Some(w) = s.word {
            starts[w] = raw.len() as f32 * step_ms / 1000.0;
        }
        let p = s.phone;
        let next = slots.get(i + 1).map(|n| n.phone).filter(|n| matches!(n.sort, Sort::Vowel | Sort::Glide));
        if p.sort == Sort::Vowel {
            fallback = p;
        }
        for k in 0..n {
            let t = k as f32 / n as f32;
            let mut sh = Shape {
                f: p.f,
                b: p.b,
                voice: p.voice * s.loud,
                breath: p.breath * s.loud,
                hiss: p.hiss * s.loud,
                noise: p.noise,
                nose: p.nose,
                pitch: s.tune,
            };
            match p.sort {
                Sort::Stop => {
                    // Shut, then a burst, then a puff of air before the voice comes back.
                    let quiet = p.voice == 0.0;
                    let ms = k as f32 * step_ms;
                    let burst = s.ms - if quiet { 36.0 } else { 14.0 };
                    if ms < burst {
                        sh.hiss = 0.0;
                        sh.voice = if quiet { 0.0 } else { p.voice * 0.55 };
                        if !quiet {
                            sh.f = [200.0, p.f[1], p.f[2], p.f[3]];
                        }
                    } else if ms < burst + 11.0 {
                        sh.voice = 0.0;
                    } else {
                        sh.hiss *= 0.22;
                        sh.breath = if quiet { 0.42 * s.loud } else { 0.1 };
                        sh.voice = 0.0;
                        if let Some(x) = next {
                            sh.f = x.f;
                        }
                    }
                    // The tongue is already on its way to the next vowel.
                    if let (Some(x), "k" | "g") = (next, p.key) {
                        sh.f[1] = 0.45 * sh.f[1] + 0.55 * (x.f[1] * 1.1).clamp(900.0, 2350.0);
                        sh.noise[0].0 = sh.f[1].clamp(1000.0, 2700.0);
                    }
                }
                Sort::Fricative if p.key == "h" => {
                    if let Some(x) = next {
                        sh.f = x.f;
                    }
                }
                Sort::Pause => sh.f = fallback.f,
                Sort::Fricative => {
                    // Swell and fade, so that it does not start like a switch.
                    sh.hiss *= (t * 5.0).min((1.0 - t) * 4.0).min(1.0) * 0.4 + 0.6;
                }
                _ => {}
            }
            raw.push(sh);
            mouth.push(Mouth { open: p.open * if s.strong { 1.0 } else { 0.8 }, round: p.round });
        }
    }

    // Now let it move. Tongues are slower than breath, breath is slower than lips.
    let ms = |x: f32| (x / step_ms).round().max(1.0) as usize;
    let mut shapes = raw.clone();
    for k in 0..4 {
        smooth(&raw, &mut shapes, ms(34.0), |s| s.f[k], |s, v| s.f[k] = v);
    }
    for k in 0..3 {
        smooth(&raw, &mut shapes, ms(24.0), |s| s.b[k], |s, v| s.b[k] = v);
    }
    smooth(&raw, &mut shapes, ms(9.0), |s| s.voice, |s, v| s.voice = v);
    smooth(&raw, &mut shapes, ms(9.0), |s| s.breath, |s, v| s.breath = v);
    smooth(&raw, &mut shapes, ms(3.0), |s| s.hiss, |s, v| s.hiss = v);
    smooth(&raw, &mut shapes, ms(20.0), |s| s.nose, |s, v| s.nose = v);
    smooth(&raw, &mut shapes, ms(70.0), |s| s.pitch, |s, v| s.pitch = v);

    let mut shake = Noise::new(seed ^ 0x5bd1);
    let mut wander = 0.0f32;
    let total = shapes.len() as f32;
    for (i, s) in shapes.iter_mut().enumerate() {
        let t = i as f32 * step_ms / 1000.0;
        wander += (shake.next() - wander) * 0.05;
        let tremble = way.shake * ((t * 5.6 * std::f32::consts::TAU).sin() * 0.45 + wander * 2.2);
        let mut semis = s.pitch * v.range * way.range + way.pitch + tremble;
        let mut loud = way.loud * (1.0 + tremble * 0.12);
        if manner == Manner::Laughing {
            // Laughter breaks the voice into beats.
            let beat = (t * 5.2 * std::f32::consts::TAU).sin();
            let share = (1.0 - (t - 0.35).abs() * 1.6).max(0.0);
            loud *= 1.0 - share * 0.75 * (0.5 - 0.5 * beat);
            semis += share * 3.0;
        }
        // The last of the breath.
        let left = (total - i as f32) * step_ms / 1000.0;
        loud *= (0.72 + left * 0.35).min(1.0);
        s.pitch = v.pitch * 2f32.powf(semis / 12.0);
        s.voice *= loud;
        s.breath = (s.breath + way.breath * s.voice) * loud;
        s.hiss *= loud.max(0.7);
    }
    let own = Voice { dull: (v.dull + way.dull).clamp(0.0, 0.9), ..*v };
    let mut samples = render(&shapes, &own, seed);

    // Even level from line to line.
    let mut blocks: Vec<f32> =
        samples.chunks(RATE / 50).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    blocks.sort_by(f32::total_cmp);
    let loudest = blocks[blocks.len() * 9 / 10].max(1e-5);
    let gain = 0.16 * way.loud.sqrt() / loudest;
    for x in &mut samples {
        // Soft at the top, so that a burst never clips.
        let y = *x * gain;
        *x = y / (1.0 + (y * 0.9).abs().powi(3)).cbrt();
    }

    let per = 1000.0 / MOUTHS as f32 / step_ms;
    let mut open = vec![];
    let mut at = Mouth::default();
    for i in 0..(mouth.len() as f32 / per) as usize {
        let goal = mouth[((i as f32 + 0.5) * per) as usize % mouth.len()];
        at.open += (goal.open - at.open) * 0.5;
        at.round += (goal.round - at.round) * 0.4;
        open.push(at);
    }
    Utterance { samples, mouth: open, words: starts }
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

    fn names(w: &str) -> bool {
        ["Marrel", "Tevin", "Osk"].contains(&w)
    }

    #[test]
    fn it_is_sound_and_not_noise() {
        for (t, v) in [(Tongue::Haskan, Voice::INSPECTOR), (Tongue::Veluan, Voice::PRISONER)] {
            for m in [Manner::Plain, Manner::Weeping, Manner::Laughing, Manner::Afraid, Manner::Hard] {
                let u = say("Where were you when the bell went? I was in Marrel.", t, &v, m, names);
                assert!(u.samples.iter().all(|x| x.is_finite() && x.abs() < 1.0), "{t:?} {m:?}");
                let loud = (u.samples.iter().map(|x| x * x).sum::<f32>() / u.samples.len() as f32).sqrt();
                assert!((0.03..0.3).contains(&loud), "{t:?} {m:?}: {loud}");
                assert_eq!(u.words.len(), 11);
                assert!(u.words.windows(2).all(|w| w[0] < w[1]));
                assert!(u.mouth.iter().any(|m| m.open > 0.5) && u.mouth.iter().any(|m| m.open < 0.2));
            }
        }
    }

    /// How loud each sound is between two vowels, against the vowel, in decibels,
    /// and where most of it lies. `cargo test -p interp_sound levels -- --nocapture`
    fn level(key: &'static str, v: &Voice) -> (f32, f32) {
        let slot = |k: &str, ms: f32| Slot { phone: phone(k), ms, strong: true, tune: 0.0, word: None, loud: 1.0 };
        let p = phone(key);
        let ms = if p.sort == Sort::Tap { 30.0 } else { 160.0 };
        let u =
            build(&[slot("a", 200.0), slot(key, ms), slot("a", 300.0)], v, &Manner::Plain.way(), Manner::Plain, 0, "x");
        let at = |from: f32, to: f32| {
            let x = &u.samples[(from * RATE as f32 / 1000.0) as usize..(to * RATE as f32 / 1000.0) as usize];
            let e = (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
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
        let f = |s: &str| say(s, Tongue::Veluan, &Voice::PRISONER, Manner::Plain, names);
        assert!(f("I was at the landing all night, mending a net.").seconds() > 1.6 * f("I was there.").seconds());
        assert_eq!(f("I was there.").samples, f("I was there.").samples);
    }
}
