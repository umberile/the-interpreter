//! The written content, built into the game.

use interp_sim::*;
use std::sync::Arc;

pub const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/content.rs"));

pub fn load() -> Arc<Script> {
    read(FILES)
}

pub fn read(files: &[(&str, &str)]) -> Arc<Script> {
    let set: Vec<(&str, String)> = files.iter().map(|(n, t)| (*n, typeset(t))).collect();
    let (s, problems) = parse(&set.iter().map(|(n, t)| (*n, t.as_str())).collect::<Vec<_>>());
    for p in &problems {
        eprintln!("{p}");
    }
    Arc::new(s)
}

/// Written with the marks of a keyboard, printed with those of a printer. In a line that names
/// something, the quotation marks belong to the format and stay.
fn typeset(text: &str) -> String {
    const NAMES: [&str; 16] = [
        "person", "place", "thing", "time", "atom", "relation", "rule", "truth", "night", "want", "paper", "picture",
        "memory", "line", "beat", "ending",
    ];
    let mut out = String::with_capacity(text.len() + text.len() / 40);
    for line in text.lines() {
        let names = NAMES.contains(&line.split_whitespace().next().unwrap_or(""));
        let mut before = ' ';
        for c in line.chars() {
            let opens = before.is_whitespace() || matches!(before, '(' | '[' | '\u{2013}' | '\u{2014}' | '\u{201c}');
            let set = match c {
                '\'' if opens => '\u{2018}',
                '\'' => '\u{2019}',
                '"' if names => c,
                '"' if opens => '\u{201c}',
                '"' => '\u{201d}',
                c => c,
            };
            out.push(set);
            before = c;
            if set == '\u{201c}' {
                before = set;
            }
        }
        out.push('\n');
    }
    out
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

    #[test]
    fn quotation_marks_are_those_of_a_printer() {
        let t = typeset("person tam \"Tam's\"\n  - He said \"it's 'mine'\". (\"No.\")\n  text \"Tom's\"");
        let set = "person tam \"Tam\u{2019}s\"\n  - He said \u{201c}it\u{2019}s \u{2018}mine\u{2019}\u{201d}. \
                   (\u{201c}No.\u{201d})\n  text \u{201c}Tom\u{2019}s\u{201d}\n";
        assert_eq!(t, set);
        // They change how it looks and nothing else.
        let (typed, _) = parse(FILES);
        let set = load();
        assert_eq!(typed.lines.len(), set.lines.len());
        for (a, b) in typed.lines.iter().zip(&set.lines) {
            for (a, b) in a.pieces.iter().zip(&b.pieces) {
                let (Some(a), Some(b)) = (&a.text, &b.text) else { continue };
                assert_eq!(syllables(&a.words), syllables(&b.words), "{}", a.words);
                assert_eq!(typed.world.names_in(&a.words), set.world.names_in(&b.words), "{}", a.words);
            }
        }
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
