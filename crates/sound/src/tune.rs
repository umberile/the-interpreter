//! When every sound comes, how long it lasts, how loud it is and how high: a line before there is any voice in it.

use crate::manner::{Manner, Way};
use crate::phone::{Phone, Sort, phone};
use crate::speech::Cry;
use crate::synth::{Noise, Voice};
use crate::tongue::{Tongue, Word};

/// One sound with its place in the line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slot {
    pub phone: &'static Phone,
    pub ms: f32,
    /// Decibels against the rest.
    pub loud: f32,
    pub strong: bool,
    /// The word of the line that begins here.
    pub word: Option<usize>,
    /// For stops: how long the air rushes after the lips or the tongue let go. Nothing if they do not.
    pub puff: Option<f32>,
    /// Breath through an open throat, for pauses: 0 is silence.
    pub air: f32,
    /// A cry or a laugh or a caught breath, and not a word.
    pub wild: bool,
    /// The voice catches in the middle of this vowel.
    pub breaks: bool,
}

impl Slot {
    pub fn of(key: &str, ms: f32) -> Slot {
        Slot {
            phone: phone(key),
            ms,
            loud: 0.0,
            strong: false,
            word: None,
            puff: None,
            air: 0.0,
            wild: false,
            breaks: false,
        }
    }
    fn is(&self, sort: Sort) -> bool {
        self.phone.sort == sort
    }
}

/// A line, planned.
#[derive(Default)]
pub(crate) struct Score {
    pub slots: Vec<Slot>,
    /// The melody: milliseconds, and semitones from the speaker's own pitch.
    pub tune: Vec<(f32, f32)>,
    /// Where phrases run out of breath: from, to, and how much of it is a creak.
    pub ends: Vec<(f32, f32, f32)>,
    pub words: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum End {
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

/// A syllable and what the sentence makes of it.
struct Beat {
    sounds: Vec<&'static str>,
    heart: usize,
    word: Option<usize>,
    strong: bool,
    long: bool,
    small: bool,
    name: bool,
    /// How much weight it has, 0 to 1.3. Only strong syllables have any.
    weight: f32,
    /// The slots it became: the first, the vowel, and the one after the last.
    at: [usize; 3],
}

/// Numbers that look thrown and are the same every time.
struct Dice(Noise);
impl Dice {
    /// About -1 to 1, mostly near the middle.
    fn soft(&mut self) -> f32 {
        (self.0.next() + self.0.next()) * 0.7
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.0.next() * 0.5 + 0.5)
    }
}

pub(crate) fn score(
    line: &str,
    tongue: Tongue,
    v: &Voice,
    manner: Manner,
    way: &Way,
    seed: u32,
    is_name: impl Fn(&str) -> bool,
) -> Score {
    let mut dice = Dice(Noise::new(seed.wrapping_mul(747_796_405) ^ 0x5bd1));
    let mut s = Score { slots: vec![Slot::of("_", 30.0)], ..Score::default() };
    let phrases = split_phrases(line);
    let many = phrases.len();
    let mut lines: Vec<(Vec<Beat>, End)> = vec![];
    for p in &phrases {
        let words: Vec<Word> =
            p.words.iter().map(|w| if is_name(w) { tongue.name(w) } else { tongue.word(w) }).collect();
        lines.push((beats(words, &mut s.words, &mut dice), p.ending));
    }
    let long = |l: Option<&(Vec<Beat>, End)>| l.map_or(0, |l| l.0.len());

    match manner {
        Manner::Laughing => laugh(&mut s, 3 + (dice.between(0.0, 2.9) as usize), 1.0, &mut dice),
        Manner::Weeping => sob(&mut s, 3, &mut dice),
        // Somebody with a lot to say takes a breath first.
        _ if long(lines.first()) > 9 => breath(&mut s, dice.between(210.0, 300.0), 0.8, 30.0),
        _ => {}
    }

    // How fast somebody talks drifts from one moment to the next.
    let mut drift = 0.0f32;
    for i in 0..lines.len() {
        let next = long(lines.get(i + 1));
        let (l, end) = &mut lines[i];
        let from = s.length();
        lay(&mut s, l, tongue, v, way, manner, &mut drift, &mut dice);
        let to = s.length();
        melody(&mut s, l, tongue, v, way, *end, (i, many), (from, to), &mut dice);
        let last = i + 1 == many;
        let creak = match end {
            End::Full | End::Shout => (v.creak * dice.between(0.4, 1.4) + 0.6 * way.creak).clamp(0.0, 1.0),
            _ => 0.0,
        };
        s.ends.push((from, to, creak));
        if last {
            break;
        }
        // Then a silence: as long as what comes next is hard to say.
        let think = next.min(16) as f32 * 14.0;
        let ms = match end {
            End::Comma => dice.between(110.0, 230.0) + think * 0.5,
            _ => dice.between(280.0, 470.0) + think,
        } * way.rest
            * (1.0 + 0.12 * dice.soft());
        match manner {
            Manner::Weeping => {
                s.slots.push(Slot::of("_", ms * 0.4));
                sob(&mut s, 1 + (dice.between(0.0, 1.9) as usize), &mut dice);
            }
            // A breath in, that ends just before the next word.
            _ if ms > 430.0 && next > 4 => {
                let gap = dice.between(35.0, 70.0);
                let air = (ms * dice.between(0.45, 0.62)).min(520.0);
                s.slots.push(Slot::of("_", ms - gap - air));
                breath(&mut s, air, 1.0, gap);
            }
            _ => s.slots.push(Slot::of("_", ms)),
        }
    }
    if manner == Manner::Laughing {
        s.slots.push(Slot::of("_", dice.between(60.0, 120.0)));
        laugh(&mut s, 2, 0.6, &mut dice);
    }
    s.slots.push(Slot::of("_", 160.0));
    s
}

impl Score {
    pub fn length(&self) -> f32 {
        self.slots.iter().map(|s| s.ms).sum()
    }
}

/// Air in, through an open mouth.
fn breath(s: &mut Score, ms: f32, air: f32, gap: f32) {
    s.slots.push(Slot { air, wild: true, ..Slot::of("_", ms) });
    s.slots.push(Slot::of("_", gap));
}

/// Real laughter: the breath is knocked out in beats, with a scrap of voice in each, every one lower than the last.
fn laugh(s: &mut Score, beats: usize, size: f32, dice: &mut Dice) {
    for k in 0..beats {
        let down = k as f32 / beats as f32;
        let ms = 1.0 + 0.10 * dice.soft() + 0.12 * down;
        s.slots.push(Slot { wild: true, loud: 2.0 - 5.0 * down, ..Slot::of("h", 78.0 * ms) });
        let at = s.length();
        let top = (6.5 - 5.0 * down) * size + dice.soft() * 0.6;
        s.tune.extend([(at, top - 1.0), (at + 26.0, top), (at + 84.0 * ms, top - 2.5)]);
        let key = if k % 2 == 0 { "a" } else { "@" };
        s.slots.push(Slot {
            wild: true,
            loud: (1.5 - 6.0 * down) * size - 4.0 * (1.0 - size),
            ..Slot::of(key, 80.0 * ms)
        });
    }
    breath(s, dice.between(200.0, 270.0), 1.2 * size, 40.0);
}

/// The breath caught in the chest before anything can be said.
fn sob(s: &mut Score, catches: usize, dice: &mut Dice) {
    for k in 0..catches {
        let last = k + 1 == catches;
        let ms = if last { dice.between(200.0, 260.0) } else { dice.between(70.0, 100.0) };
        s.slots.push(Slot { air: 1.1 + 0.5 * k as f32, wild: true, ..Slot::of("_", ms) });
        s.slots.push(Slot::of("_", if last { dice.between(70.0, 130.0) } else { dice.between(28.0, 45.0) }));
    }
}

/// Something that comes out of somebody without a word in it.
pub(crate) fn wordless(cry: Cry, seed: u32) -> Score {
    let mut dice = Dice(Noise::new(seed.wrapping_mul(747_796_405) ^ 0x77));
    let mut s = Score { slots: vec![Slot::of("_", 20.0)], ..Score::default() };
    match cry {
        Cry::Laugh => laugh(&mut s, 5, 0.9, &mut dice),
        Cry::Sob => {
            // Four catches of the breath, and then it is wiped away.
            for (k, wait) in [330.0, 330.0, 600.0, 900.0].into_iter().enumerate() {
                s.slots.push(Slot { air: 1.6, wild: true, ..Slot::of("_", 92.0) });
                if k % 2 == 1 {
                    let at = s.length();
                    s.tune.extend([(at, 5.0), (at + 60.0, 4.0), (at + 130.0, 1.5)]);
                    s.slots.push(Slot { wild: true, loud: -13.0, ..Slot::of("@", 120.0) });
                    s.slots.push(Slot::of("_", wait - 120.0));
                } else {
                    s.slots.push(Slot::of("_", wait));
                }
            }
            s.slots.push(Slot { air: 1.8, wild: true, ..Slot::of("_", 330.0) });
        }
        Cry::Sigh => {
            s.slots.push(Slot { air: 0.9, wild: true, ..Slot::of("_", 760.0) });
            s.slots.push(Slot::of("_", 80.0));
            // Out again, with next to no voice in it.
            for (k, ms) in [150.0, 260.0, 300.0].into_iter().enumerate() {
                s.slots.push(Slot {
                    wild: true,
                    loud: -5.0 - 5.0 * k as f32,
                    ..Slot::of("h", ms * (1.0 + 0.1 * dice.soft()))
                });
            }
        }
        Cry::Cough => {
            for k in 0..2 {
                let at = s.length();
                s.tune.extend([(at, 1.0), (at + 90.0, -2.0)]);
                s.slots.push(Slot { wild: true, loud: 5.0, puff: Some(20.0), ..Slot::of("k", 45.0) });
                s.slots.push(Slot { wild: true, loud: 5.0 - 3.0 * k as f32, ..Slot::of("h", 95.0) });
                s.slots.push(Slot { wild: true, loud: -14.0, ..Slot::of("@", 50.0) });
                s.slots.push(Slot::of("_", 120.0));
            }
        }
        Cry::Mutter => {}
    }
    s.slots.push(Slot::of("_", 80.0));
    s
}

fn beats(words: Vec<Word>, count: &mut usize, dice: &mut Dice) -> Vec<Beat> {
    let mut l: Vec<Beat> = vec![];
    for w in words {
        let small = w.syllables.iter().all(|s| !s.strong);
        for (k, s) in w.syllables.into_iter().enumerate() {
            let mut sounds = s.sounds;
            let mut heart = s.heart;
            // The same sound at the end of one word and the start of the next is said once.
            if let Some(b) = l.last_mut() {
                if b.sounds.last() == sounds.first() && b.sounds.len() > b.heart + 1 && heart > 0 {
                    b.sounds.pop();
                }
            }
            if sounds.is_empty() {
                sounds.push("@");
                heart = 0;
            }
            l.push(Beat {
                sounds,
                heart,
                word: (k == 0).then_some(*count),
                strong: s.strong,
                long: s.long,
                small,
                name: w.name,
                weight: 0.0,
                at: [0; 3],
            });
        }
        *count += 1;
    }
    // Which strong syllables the sentence leans on: names always, the last one always, and never two in a row.
    let strong: Vec<usize> = (0..l.len()).filter(|i| l[*i].strong).collect();
    let mut before: Option<usize> = None;
    for (n, &i) in strong.iter().enumerate() {
        let last = n + 1 == strong.len();
        let mut w = if n == 0 { dice.between(0.7, 1.1) } else { dice.between(0.15, 1.0) };
        if last {
            w = 1.0;
        }
        if l[i].name {
            w = 1.25;
        }
        if let Some(b) = before {
            if i - b < 2 && !last {
                w = w.min(if l[i].name { 1.0 } else { 0.3 });
            }
        }
        if w > 0.5 {
            before = Some(i);
        }
        l[i].weight = w;
    }
    l
}

fn voiceless(key: &str) -> bool {
    matches!(key, "p" | "t" | "k" | "s" | "S" | "f" | "x" | "h")
}

/// Give every sound its length and its strength.
#[expect(clippy::too_many_arguments, reason = "everything a sentence has to do with")]
fn lay(
    s: &mut Score,
    l: &mut [Beat],
    tongue: Tongue,
    v: &Voice,
    way: &Way,
    manner: Manner,
    drift: &mut f32,
    dice: &mut Dice,
) {
    let n = l.len();
    let all: Vec<&'static str> = l.iter().flat_map(|b| b.sounds.iter().copied()).collect();
    let mut k = 0usize;
    for i in 0..n {
        *drift = *drift * 0.8 + 0.035 * dice.soft();
        let left = n - 1 - i;
        let b = &l[i];
        let first = s.slots.len();
        let mut heart = first;
        let after = b.sounds.len() - b.heart - 1;
        let cluster = b.heart > 1;
        for (j, key) in b.sounds.iter().enumerate() {
            let p = phone(key);
            let (prev, next) = (k.checked_sub(1).map(|k| all[k]), all.get(k + 1).copied());
            let mut ms = p.ms;
            let mut loud = 0.0;
            let mut puff = None;
            match p.sort {
                Sort::Vowel => {
                    let weak = !b.strong;
                    ms *= match (tongue, weak) {
                        (Tongue::Haskan, false) => 1.14,
                        (Tongue::Haskan, true) => 0.92,
                        (Tongue::Veluan, false) => 1.22 + if b.long { 0.2 } else { 0.0 },
                        (Tongue::Veluan, true) => 0.92,
                    };
                    ms *= 1.0 + 0.14 * b.weight + way.drawl * b.weight;
                    // Shorter before a hard sound, longer before a soft one: every tongue does that.
                    match next {
                        Some(x) if after > 0 && voiceless(x) => ms *= 0.88,
                        Some(x) if after > 0 && !voiceless(x) => ms *= 1.06,
                        _ => {}
                    }
                    loud = if weak { -2.6 } else { 0.2 + 1.8 * b.weight };
                    if b.small {
                        loud -= 0.8;
                        ms *= 0.92;
                    }
                }
                Sort::Stop => {
                    let quiet = p.voice == 0.0;
                    if j > b.heart {
                        // At the end of a syllable the mouth often shuts and does not open again.
                        ms *= 0.82;
                        let shut = matches!(next, Some(x) if phone(x).sort == Sort::Stop);
                        puff = if shut { None } else { Some(if left == 0 { 34.0 } else { 14.0 }) };
                        loud = -4.0;
                    } else {
                        let air = match (tongue, quiet) {
                            (_, false) => 6.0,
                            (_, true) if prev == Some("s") && j > 0 => 10.0,
                            (Tongue::Haskan, _) => 27.0 + 16.0 * b.weight,
                            (Tongue::Veluan, _) => 14.0,
                        };
                        puff = Some(air * (1.0 + 0.2 * dice.soft()));
                        ms *= if tongue == Tongue::Veluan { 0.88 } else { 0.95 };
                    }
                }
                Sort::Fricative | Sort::Nasal | Sort::Glide => {
                    ms *= if j > b.heart { 0.9 } else { 0.95 };
                    if !b.strong {
                        ms *= 0.88;
                    }
                }
                _ => {}
            }
            if p.sort != Sort::Vowel {
                if cluster && j < b.heart || after > 1 && j > b.heart {
                    ms *= 0.78;
                }
                loud += if b.strong { 0.0 } else { -2.0 };
                loud += way.bite * if b.strong { 1.0 } else { 0.5 };
                if b.strong && j < b.heart {
                    ms *= 1.0 + 0.02 * way.bite.max(0.0);
                }
            }
            if b.name {
                // Names are said with care. They are the thing everybody hears.
                ms *= 1.12;
                loud += 0.8;
            }
            // The end of a phrase takes its time.
            if left == 0 && j >= b.heart {
                ms *= if p.sort == Sort::Vowel { 1.5 } else { 1.3 };
            } else if left == 1 && j >= b.heart {
                ms *= 1.1;
            }
            // The breath runs out.
            loud -= 3.2 * i as f32 / n.max(2) as f32 + if left == 0 { 1.5 } else { 0.0 };
            loud += 0.9 * dice.soft();
            if tongue == Tongue::Haskan && p.sort != Sort::Vowel {
                ms *= 0.93;
            }
            ms *= (1.0 + 0.11 * dice.soft() + *drift) / (v.pace * way.pace);
            if p.sort == Sort::Vowel {
                ms = ms.max(48.0);
                heart = s.slots.len();
            }
            if j == 0 && prev.is_none() && p.sort == Sort::Stop {
                // Nobody hears the start of the first silence.
                ms *= 0.8;
            }
            let breaks =
                manner == Manner::Weeping && p.sort == Sort::Vowel && ms > 95.0 && dice.between(0.0, 1.0) < 0.55;
            if breaks {
                ms = ms.max(170.0);
            }
            s.slots.push(Slot {
                phone: p,
                ms,
                loud,
                strong: b.strong,
                word: b.word.filter(|_| j == 0),
                puff,
                air: 0.0,
                wild: false,
                breaks,
            });
            k += 1;
        }
        l[i].at = [first, heart, s.slots.len()];
    }
}

/// Semitones above or below the speaker's own pitch. The voice comes down the whole sentence through, climbs into
/// the syllables that matter, and ends where the sentence means it to end.
#[expect(clippy::too_many_arguments, reason = "everything a sentence has to do with")]
fn melody(
    s: &mut Score,
    l: &[Beat],
    tongue: Tongue,
    v: &Voice,
    way: &Way,
    end: End,
    (phrase, many): (usize, usize),
    (from, to): (f32, f32),
    dice: &mut Dice,
) {
    if l.is_empty() {
        return;
    }
    let mut starts = vec![0.0f32];
    for x in &s.slots {
        starts.push(starts[starts.len() - 1] + x.ms);
    }
    let sung = tongue == Tongue::Veluan;
    let range = v.range * way.range;
    // Each phrase of a line starts a little lower than the one before.
    let step = if many > 1 { (phrase as f32 * 0.5).min(1.5) } else { 0.0 };
    let asks = end == End::Question;
    let (top, low) = match end {
        End::Question => (0.6, 0.2),
        End::Comma => (1.5, -0.6),
        _ => (1.9, -1.7 * way.sink),
    };
    let base = |t: f32| top - step + (low - top) * ((t - from) / (to - from).max(1.0)).clamp(0.0, 1.0);
    let heart = l.iter().rposition(|b| b.weight > 0.0).unwrap_or(l.len() - 1);
    let mut out: Vec<(f32, f32)> = vec![(from, base(from) - 0.8)];
    // How far a rise goes must not depend on how lively somebody is: it is what makes it a question.
    let rise = |x: f32| x * way.range.clamp(0.8, 1.25) * v.range.max(0.95) / range.max(0.1);
    for (i, b) in l.iter().enumerate() {
        let (on, a, z) = (starts[b.at[0]], starts[b.at[1]], starts[b.at[1] + 1]);
        let d = z - a;
        let left = l.len() - 1 - i;
        if i > heart {
            // After the last thing that matters.
            let through = (i - heart) as f32 / (l.len() - 1 - heart) as f32;
            match end {
                End::Question if sung => out.push((a + d * 0.6, base(a) + rise(5.4 - 2.6 * through))),
                End::Question => out.push((a + d * 0.6, base(a) + rise(4.4 + 0.8 * through))),
                End::Comma if left == 0 => {
                    let up = if sung { 3.0 } else { 1.6 };
                    out.extend([(a + d * 0.1, base(a) - 0.6), (z, base(z) + up)]);
                }
                End::Comma => out.push((a + d * 0.5, base(a) - 0.4)),
                _ if left == 0 => {
                    let deep = -2.6 * way.sink;
                    out.extend([(a + d * 0.2, base(a) + deep * 0.6), (z, base(z) + deep)]);
                }
                _ => out.push((a + d * 0.5, base(a) - 1.3 * through)),
            }
            continue;
        }
        if i == heart && asks {
            // The question itself: the highest place in the sentence, and it stays up there.
            let h = rise(if sung { 5.6 } else { 4.6 });
            out.extend([(on, base(on) - 0.6), (a + d * 0.1, base(a) + h * 0.35)]);
            out.extend([(a + d * 0.6, base(a) + h), (z, base(z) + h + if left == 0 { 0.6 } else { 0.0 })]);
            continue;
        }
        if b.weight <= 0.0 {
            out.push((a + d * 0.5, base(a) - 0.5 + 0.7 * dice.soft()));
            continue;
        }
        let mut h = b.weight * (1.0 + 0.2 * dice.soft()) * if asks { 0.6 } else { 1.0 };
        if end == End::Shout {
            h *= 1.4;
        }
        let ends = i == heart && end != End::Comma && left == 0;
        if sung {
            // Veluan swings up into the strong syllable, late, and over the next one.
            h *= 3.9;
            out.extend([(on, base(on) - 0.9), (a + d * 0.12, base(a) + 0.15 * h)]);
            if ends {
                out.extend([(a + d * 0.45, base(a) + h), (z, base(z) - 2.4 * way.sink)]);
            } else {
                out.push((a + d * 0.85, base(a) + h));
            }
        } else {
            // Haskan knocks: up at once, and down again before the syllable is over.
            h *= 3.3;
            out.extend([(on, base(on) - 0.2), (a + d * 0.22, base(a) + h)]);
            if ends {
                out.push((z, base(z) - 2.6 * way.sink));
            } else {
                out.push((z, base(z) + 0.35 * h));
            }
        }
        if i == heart && end == End::Comma && left == 0 {
            // Not finished yet.
            out.pop();
            out.push((a + d * 0.65, base(a) + 0.35 * h));
            out.push((z, base(z) + if sung { 0.9 * h } else { 0.6 * h }));
        }
    }
    out.push((to + 40.0, out[out.len() - 1].1));
    s.tune.extend(out.into_iter().map(|(t, x)| (t, x * range + way.pitch)));
}

/// The melody at one moment.
pub(crate) fn pitch_at(tune: &[(f32, f32)], ms: f32, near: &mut usize) -> f32 {
    if tune.is_empty() {
        return 0.0;
    }
    while *near + 1 < tune.len() && tune[*near + 1].0 <= ms {
        *near += 1;
    }
    let (a, b) = (tune[*near], tune[(*near + 1).min(tune.len() - 1)]);
    let t = ((ms - a.0) / (b.0 - a.0).max(1.0)).clamp(0.0, 1.0);
    a.1 + (b.1 - a.1) * (0.5 - 0.5 * (t * std::f32::consts::PI).cos())
}

/// The sounds on either side of a sound that say where the tongue comes from and where it goes.
pub(crate) fn vowels_around(slots: &[Slot], i: usize) -> (Option<&'static Phone>, Option<&'static Phone>) {
    let near = |s: &&Slot| s.is(Sort::Vowel) || s.phone.key == "j" || s.phone.key == "w";
    let stop = |s: &&Slot| !s.is(Sort::Pause);
    (
        slots[..i].iter().rev().take_while(stop).take(3).find(near).map(|s| s.phone),
        slots[i + 1..].iter().take_while(stop).take(3).find(near).map(|s| s.phone),
    )
}
