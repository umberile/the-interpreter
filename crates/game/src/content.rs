//! The written content, built into the game.

use interp_sim::*;
use std::sync::Arc;

pub const FILES: &[(&str, &str)] = &[("practice.txt", include_str!("../../sim/tests/fixtures/practice.txt"))];

pub fn load() -> Arc<Script> {
    let (s, problems) = parse(FILES);
    for p in &problems {
        eprintln!("{p}");
    }
    Arc::new(s)
}

/// Changes whenever the writing does, so that an old save is not replayed on new lines.
pub fn fingerprint() -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (_, t) in FILES {
        for b in t.bytes().filter(|b| *b != b'\r') {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}
