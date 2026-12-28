//! The written content, built into the game.

use interp_sim::*;
use std::sync::Arc;

pub const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/content.rs"));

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_writing_has_no_faults() {
        let (s, problems) = parse(FILES);
        let mut all: Vec<String> = problems.iter().map(|p| p.to_string()).collect();
        all.extend(check::check(&s).faults.iter().map(|p| p.to_string()));
        assert!(all.is_empty(), "{}", all.join("\n"));
    }

    /// Thousands of nights by every kind of player: they all end, and every
    /// accusation can show what caused it.
    #[test]
    fn every_kind_of_player_can_finish() {
        let s = load();
        std::thread::scope(|t| {
            for p in players::PLAYERS {
                let s = &s;
                t.spawn(move || {
                    let n = match p {
                        players::Player::Honest => 1,
                        players::Player::Careful => 100,
                        _ => 1000,
                    };
                    let t = players::play_many(s, p, n);
                    assert!(t.faults.is_empty(), "{p:?}: {:?}", t.faults);
                });
            }
        });
    }
}
