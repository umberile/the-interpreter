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

/// A piece of sound, one ear wide.
pub struct Track {
    samples: Vec<f32>,
    pub needle: Needle,
}

impl From<Vec<f32>> for Track {
    fn from(samples: Vec<f32>) -> Track {
        Track { samples, needle: Needle::default() }
    }
}

impl Track {
    /// In samples.
    pub fn len(&self) -> usize {
        self.samples.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn seconds(&self) -> f32 {
        self.len() as f32 / RATE as f32
    }
    pub fn get(&self, i: usize) -> f32 {
        self.samples.get(i).copied().unwrap_or(0.0)
    }
    pub fn iter(&self) -> impl Iterator<Item = f32> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }
}

impl Drop for Track {
    fn drop(&mut self) {
        // It is over, or was never played: whoever still asks has to go by a clock of their own.
        self.needle.unheard();
    }
}
