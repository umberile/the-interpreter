//! Something to be heard, on its way from whoever makes it to the loudspeaker, and how far it has come.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use crate::synth::RATE;

/// Where on a line the loudspeaker is. Whoever has a copy can stop it there and let it go on.
#[derive(Clone, Default)]
pub struct Needle(Arc<Place>);

#[derive(Default)]
struct Place {
    held: AtomicBool,
    /// Seconds, as bits. Not a number while nobody hears it.
    at: AtomicU32,
    /// When that was so, in microseconds since the program began to count.
    when: AtomicU64,
    known: AtomicBool,
}

fn clock() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as u64
}

impl Needle {
    /// Stop in the middle of a word, or go on from there. Saying the same twice does no harm.
    pub fn hold(&self, on: bool) {
        self.0.held.store(on, Relaxed);
    }
    pub fn held(&self) -> bool {
        self.0.held.load(Relaxed)
    }
    /// How far it has been heard, in seconds. Nothing if there is no loudspeaker.
    pub fn at(&self) -> Option<f32> {
        if !self.0.known.load(Relaxed) {
            return None;
        }
        let at = f32::from_bits(self.0.at.load(Relaxed));
        // The loudspeaker takes a mouthful at a time. In between it goes on by the clock.
        let since = clock().saturating_sub(self.0.when.load(Relaxed)) as f32 * 1e-6;
        Some((at + if self.held() { 0.0 } else { since.min(0.05) }).max(0.0))
    }
    pub(crate) fn report(&self, seconds: f32) {
        self.0.at.store(seconds.to_bits(), Relaxed);
        self.0.when.store(clock(), Relaxed);
        self.0.known.store(true, Relaxed);
    }
    pub(crate) fn unheard(&self) {
        self.0.known.store(false, Relaxed);
    }
}

/// A piece of sound, one ear wide. It may still be in the making: then its length is known and the start is ready
/// first, long before anybody has heard it out.
pub struct Track {
    parts: Arc<Parts>,
    len: usize,
    /// If only some of it is to be heard.
    spans: Vec<Span>,
    /// It has no end: after the last sample comes the first.
    pub(crate) round: bool,
    /// Silence before it, in samples.
    pub(crate) lead: usize,
    /// What it is, for sounds that one can turn on and off.
    pub(crate) tag: Tag,
    pub needle: Needle,
}

/// A part of a sound: where it lies in what is heard, where it comes from, and how long it takes to go under.
#[derive(Clone, Copy)]
struct Span {
    at: usize,
    from: usize,
    len: usize,
    under: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum Tag {
    #[default]
    None,
    /// Goes on until it is stopped, and there is only ever one of it.
    Runs,
    /// Stops what runs. If nothing does, nobody hears it.
    Stops,
    /// The recorder's key, up or down, and at which sample: the motor waits for it.
    Key(bool, usize),
}

type Parts = Vec<OnceLock<Vec<f32>>>;
/// Samples made and handed over at once: a fifth of a second.
const PART: usize = RATE / 5;

/// Whoever makes a sound writes it down with this, from the start to the end.
pub struct Pen {
    parts: Arc<Parts>,
    len: usize,
    some: Vec<f32>,
    done: usize,
}

impl Pen {
    pub fn write(&mut self, x: impl IntoIterator<Item = f32>) {
        for x in x {
            if self.done * PART + self.some.len() < self.len {
                self.some.push(x);
                if self.some.len() == PART {
                    self.hand_over();
                }
            }
        }
    }
    /// Nobody will hear it any more: no need to go on.
    pub fn given_up(&self) -> bool {
        Arc::strong_count(&self.parts) == 1
    }
    fn hand_over(&mut self) {
        let _ = self.parts[self.done].set(std::mem::replace(&mut self.some, Vec::with_capacity(PART)));
        self.done += 1;
    }
}

impl Drop for Pen {
    fn drop(&mut self) {
        // Whatever is missing is silence, so that nobody waits for it for ever.
        while self.done < self.parts.len() {
            self.hand_over();
        }
    }
}

impl From<Vec<f32>> for Track {
    fn from(samples: Vec<f32>) -> Track {
        let (track, mut pen) = Track::empty(samples.len());
        pen.write(samples);
        drop(pen);
        track
    }
}

impl Track {
    fn empty(len: usize) -> (Track, Pen) {
        let parts: Arc<Parts> = Arc::new((0..len.div_ceil(PART)).map(|_| OnceLock::new()).collect());
        let pen = Pen { parts: parts.clone(), len, some: Vec::with_capacity(PART), done: 0 };
        (Track { parts, len, spans: vec![], round: false, lead: 0, tag: Tag::None, needle: Needle::default() }, pen)
    }
    /// Only some of it, one after another and without a click between them: from when, to when, and how many seconds
    /// it takes to go under at the end. Nothing has to be made for that yet.
    pub fn excerpt(&self, kept: &[(f32, f32, f32)]) -> Track {
        let sample = |t: f32| ((t.max(0.0) * RATE as f32) as usize).min(self.len);
        let mut spans = vec![];
        let mut at = 0;
        for (from, to, under) in kept {
            let (from, to) = (sample(*from), sample(*to));
            let len = to.saturating_sub(from);
            spans.push(Span { at, from, len, under: under * RATE as f32 });
            at += len;
        }
        let (parts, needle) = (self.parts.clone(), self.needle.clone());
        Track { parts, len: at, spans, round: false, lead: 0, tag: Tag::None, needle }
    }
    /// Where a sample of what is heard comes from, and how loud it is there.
    fn source(&self, i: usize) -> (usize, f32) {
        let Some(s) = self.spans.iter().rfind(|s| s.at <= i) else { return (i, 1.0) };
        let (i, soft) = (i - s.at, 0.012 * RATE as f32);
        let k = (i as f32 / soft).min((s.len - i) as f32 / s.under.max(soft)).clamp(0.0, 1.0);
        (s.from + i, k * k * (3.0 - 2.0 * k))
    }
    /// A sound that is made on the side while the game goes on. `len` is in samples.
    pub fn later(len: usize, make: impl FnOnce(&mut Pen) + Send + 'static) -> Track {
        let (track, mut pen) = Track::empty(len);
        let work = std::thread::Builder::new().name("voice".into());
        // Without a thread to spare it stays silent rather than stopping the game.
        work.spawn(move || make(&mut pen)).ok();
        track
    }
    /// In samples.
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn seconds(&self) -> f32 {
        self.len as f32 / RATE as f32
    }
    /// Is this place made yet?
    pub fn ready(&self, i: usize) -> bool {
        let Some(i) = i.checked_sub(self.lead) else { return true };
        i >= self.len || self.parts[self.source(i).0 / PART].get().is_some()
    }
    /// The sound at this place. Waits for it if it is not made yet.
    pub fn get(&self, i: usize) -> f32 {
        let Some(i) = i.checked_sub(self.lead) else { return 0.0 };
        if self.len == 0 || i >= self.len && !self.round {
            return 0.0;
        }
        let (i, loud) = self.source(i % self.len);
        self.parts[i / PART].wait().get(i % PART).copied().unwrap_or(0.0) * loud
    }
    /// Has everything been heard once somebody is at this place?
    pub(crate) fn over(&self, i: usize) -> bool {
        i >= self.lead + self.len && !self.round
    }
    pub fn iter(&self) -> impl Iterator<Item = f32> + '_ {
        (0..self.len).map(|i| self.get(i))
    }
}

impl Drop for Track {
    fn drop(&mut self) {
        // It is over, or was never played: whoever still asks has to go by a clock of their own.
        self.needle.unheard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_in_the_making_is_the_same_sound() {
        let x: Vec<f32> = (0..RATE + 17).map(|i| i as f32).collect();
        let made = Track::from(x.clone());
        let y = x.clone();
        let later = Track::later(x.len(), move |pen| y.chunks(100).for_each(|c| pen.write(c.iter().copied())));
        assert!(later.iter().eq(x.iter().copied()) && made.iter().eq(x));
        // Whoever makes it stops half way: the rest is silence, and nobody hangs.
        let short = Track::later(RATE, |pen| pen.write([1.0; 100]));
        assert_eq!((short.get(99), short.get(100), short.get(RATE - 1)), (1.0, 0.0, 0.0));
    }

    #[test]
    fn some_of_a_sound_has_no_click_in_it() {
        let t = Track::from(vec![1.0; RATE]);
        let some = t.excerpt(&[(0.0, 0.25, 0.1), (0.5, 1.0, 0.0)]);
        assert_eq!(some.len(), RATE / 4 + RATE / 2);
        let x: Vec<f32> = some.iter().collect();
        assert!(x[0] < 0.01 && x[RATE / 8] == 1.0 && x[x.len() - 1] < 0.01);
        assert!(x.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
        assert!(x[RATE / 4 - 10] < 0.01, "it goes under before the next part");
    }
}
