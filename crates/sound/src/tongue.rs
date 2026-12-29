//! Haskan and Veluan. Every English word on the screen has one word in each,
//! always the same, so that somebody who listens can begin to recognise them.
//! Names of people and places are the same in both, sound for sound and with the same strong syllable:
//! they are what a listener has to catch. Only the melody around them is each speaker's own.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tongue {
    /// The inspector's: short, full of hard and hissing sounds, closed. The first syllable is the strong one.
    Haskan,
    /// The prisoner's: open, liquid, long vowels. The last but one is the strong one.
    Veluan,
}

/// One syllable, as sounds, ready to be said.
#[derive(Clone, Debug, PartialEq)]
pub struct Syllable {
    pub sounds: Vec<&'static str>,
    /// Which of them is the vowel.
    pub heart: usize,
    pub strong: bool,
    /// Stretched vowel.
    pub long: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub syllables: Vec<Syllable>,
    pub name: bool,
}

struct Mix(u64);
impl Mix {
    fn of(s: &str, salt: u64) -> Mix {
        let h = s.bytes().fold(0xcbf2_9ce4_8422_2325 ^ salt, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
        Mix(h ^ (h >> 29))
    }
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
        ((self.0 >> 33) % n as u64) as usize
    }
    fn of_list(&mut self, v: &[&'static str]) -> &'static str {
        v[self.below(v.len())]
    }
}

/// So that "boat" and "boats", "ask" and "asked" share most of their sound.
fn stem(w: &str) -> &str {
    for end in ["ing", "ed", "es", "s"] {
        if let Some(r) = w.strip_suffix(end)
            && r.len() >= 3
            && !r.ends_with('s')
        {
            return r;
        }
    }
    w
}

/// Little words. They are over quickly and never stressed.
const SMALL: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "at", "and", "or", "but", "is", "was", "it", "he", "she", "i", "you",
    "we", "they", "him", "her", "me", "my", "his", "that", "this", "for", "with", "by", "as", "be", "are", "were",
    "had", "has", "have", "do", "did", "not", "no", "so", "if", "from", "your", "there", "then", "than", "what", "who",
    "them", "us", "our", "its", "will", "would", "can", "could",
];

/// Roughly how many syllables an English word has.
fn beats(w: &str) -> usize {
    let vowel = |c: char| "aeiouy".contains(c);
    let c: Vec<char> = w.chars().collect();
    let mut n = 0;
    for i in 0..c.len() {
        if vowel(c[i]) && (i == 0 || !vowel(c[i - 1])) {
            n += 1;
        }
    }
    if n > 1 && w.ends_with('e') && !w.ends_with("le") {
        n -= 1;
    }
    n.max(1)
}

impl Tongue {
    /// The word for an English word.
    pub fn word(self, english: &str) -> Word {
        let w: String = english.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        if w.is_empty() {
            return Word { syllables: vec![], name: false };
        }
        let small = SMALL.contains(&w.as_str());
        let root = stem(&w);
        let mut m = Mix::of(root, if self == Tongue::Haskan { 11 } else { 77 });
        let mut n = if small { 1 } else { beats(&w).min(4) };
        if self == Tongue::Veluan && !small && n == 1 {
            // Veluan has hardly any short words.
            n = 1 + m.below(4).min(1);
        }
        let mut syllables: Vec<Syllable> = (0..n).map(|i| self.syllable(&mut m, small, i, n)).collect();
        if w != root && !small {
            // An ending, the same one for the same grammar.
            if let Some(last) = syllables.last_mut() {
                match self {
                    Tongue::Haskan => last.sounds.push(if w.ends_with("ed") { "t" } else { "s" }),
                    Tongue::Veluan => {
                        last.sounds.truncate(last.heart + 1);
                        last.sounds.push(if w.ends_with("ed") { "n" } else { "l" });
                    }
                }
            }
        }
        self.stress(&mut syllables, small);
        Word { syllables, name: false }
    }

    fn syllable(self, m: &mut Mix, small: bool, i: usize, n: usize) -> Syllable {
        let mut s: Vec<&'static str> = vec![];
        match self {
            Tongue::Haskan => {
                let onsets: &[&[&'static str]] = &[
                    &["t"],
                    &["k"],
                    &["p"],
                    &["s"],
                    &["h"],
                    &["S"],
                    &["f"],
                    &["r"],
                    &["n"],
                    &["m"],
                    &["x"],
                    &["s", "t"],
                    &["k", "r"],
                    &["t", "r"],
                    &["s", "k"],
                    &["k"],
                    &["l"],
                    &["n"],
                    &["r"],
                    &["m"],
                    &["d"],
                ];
                let codas: &[&[&'static str]] = &[
                    &["n"],
                    &["t"],
                    &["l"],
                    &["s"],
                    &["r"],
                    &["k"],
                    &["n"],
                    &["r", "k"],
                    &["m"],
                    &["s", "t"],
                    &["x"],
                    &["n", "t"],
                    &["l", "t"],
                    &["S"],
                    &["m"],
                    &["r", "n"],
                    &["l"],
                    &["p"],
                ];
                s.extend(if small { onsets[m.below(11)] } else { onsets[m.below(onsets.len())] });
                let heart = s.len();
                s.push(if small || i > 0 {
                    m.of_list(&["@", "@", "i", "a", "e", "@"])
                } else {
                    m.of_list(&["a", "e", "i", "o", "u", "y", "a", "e"])
                });
                // Nearly every syllable is shut.
                if m.below(10) < if small { 5 } else { 9 } {
                    s.extend(if small { codas[m.below(5)] } else { codas[m.below(codas.len())] });
                }
                Syllable { sounds: s, heart, strong: false, long: false }
            }
            Tongue::Veluan => {
                let onsets: &[&'static str] = &[
                    "l", "v", "m", "r", "n", "z", "d", "j", "s", "b", "l", "v", "g", "m", "", "t", "p", "k", "w", "n",
                ];
                let o = m.of_list(onsets);
                if !(o.is_empty() && i > 0) && !o.is_empty() {
                    s.push(o);
                }
                let heart = s.len();
                s.push(m.of_list(&["a", "e", "i", "o", "u", "a", "o"]));
                if !small && m.below(5) == 0 {
                    let after = m.of_list(&["i", "a", "e"]);
                    if after != s[heart] {
                        s.push(after);
                    }
                }
                if i + 1 == n && m.below(6) == 0 {
                    s.push(m.of_list(&["n", "l", "r"]));
                }
                Syllable { sounds: s, heart, strong: false, long: false }
            }
        }
    }

    fn stress(self, syllables: &mut [Syllable], small: bool) {
        if small || syllables.is_empty() {
            return;
        }
        let n = syllables.len();
        let i = match self {
            Tongue::Haskan => 0,
            Tongue::Veluan => n.saturating_sub(2),
        };
        syllables[i].strong = true;
        syllables[i].long = self == Tongue::Veluan;
    }

    /// A name, read as it is spelt, by either of them.
    pub fn name(self, spelt: &str) -> Word {
        let c: Vec<char> = spelt.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
        let mut sounds: Vec<&'static str> = vec![];
        let mut i = 0;
        while i < c.len() {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            let (s, used) = match two.as_str() {
                "sh" => ("S", 2),
                "kh" | "ch" => ("x", 2),
                "th" => ("t", 2),
                "ph" => ("f", 2),
                "ck" => ("k", 2),
                _ => (
                    match c[i] {
                        'a' | '\u{e1}' | '\u{e0}' => "a",
                        'e' | '\u{e9}' | '\u{e8}' => "e",
                        'i' | '\u{ed}' => "i",
                        'o' | '\u{f3}' => "o",
                        'u' | '\u{fa}' => "u",
                        'y' => {
                            if i + 1 < c.len() && "aeou".contains(c[i + 1]) {
                                "j"
                            } else {
                                "i"
                            }
                        }
                        'b' => "b",
                        'c' | 'k' | 'q' => "k",
                        'd' => "d",
                        'f' => "f",
                        'g' => "g",
                        'h' => "h",
                        'j' => "j",
                        'l' => "l",
                        'm' => "m",
                        'n' => "n",
                        'p' => "p",
                        'r' => "r",
                        's' => "s",
                        't' => "t",
                        'v' => "v",
                        'w' => "w",
                        'x' => "x",
                        'z' => "z",
                        _ => "",
                    },
                    1,
                ),
            };
            if !s.is_empty() && sounds.last() != Some(&s) {
                sounds.push(s);
            }
            i += used;
        }
        let vowel = |s: &str| "aeiou@y".contains(s);
        // Cut before the last consonant that comes before each vowel.
        let hearts: Vec<usize> = (0..sounds.len()).filter(|i| vowel(sounds[*i])).collect();
        let mut syllables = vec![];
        let mut start = 0;
        for (k, h) in hearts.iter().enumerate() {
            let end = match hearts.get(k + 1) {
                Some(next) if *next > h + 1 => next - 1,
                Some(next) => *next,
                None => sounds.len(),
            };
            syllables.push(Syllable {
                sounds: sounds[start..end].to_vec(),
                heart: h - start,
                strong: false,
                long: false,
            });
            start = end;
        }
        if syllables.is_empty() && !sounds.is_empty() {
            sounds.push("@");
            let heart = sounds.len() - 1;
            syllables.push(Syllable { sounds, heart, strong: false, long: false });
        }
        // The same one in both mouths.
        let strong = syllables.len().saturating_sub(2);
        if let Some(s) = syllables.get_mut(strong) {
            s.strong = true;
            s.long = self == Tongue::Veluan;
        }
        Word { syllables, name: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_always_the_same_word() {
        for t in [Tongue::Haskan, Tongue::Veluan] {
            assert_eq!(t.word("boat"), t.word("Boat"));
            assert_eq!(t.word("boat").syllables[0].sounds[0], t.word("boats").syllables[0].sounds[0]);
        }
        assert_ne!(Tongue::Haskan.word("boat"), Tongue::Veluan.word("boat"));
    }

    #[test]
    fn a_name_is_the_same_in_both_mouths() {
        for n in ["Marrel", "Tevin", "Osk", "Zevikho", "Velastrana"] {
            let shape = |t: Tongue| t.name(n).syllables.into_iter().map(|s| (s.sounds, s.strong)).collect::<Vec<_>>();
            assert_eq!(shape(Tongue::Haskan), shape(Tongue::Veluan), "{n}");
            assert_eq!(shape(Tongue::Haskan).iter().filter(|s| s.1).count(), 1, "{n}");
        }
        assert_eq!(Tongue::Haskan.name("Tevin").syllables.len(), 2);
    }

    #[test]
    fn the_two_do_not_sound_alike() {
        let words = "river border night bread water paper boat money winter brother house road letter soldier fish";
        let count = |t: Tongue| {
            let (mut shut, mut hard, mut all, mut sounds) = (0, 0, 0, 0);
            for w in words.split(' ') {
                for s in t.word(w).syllables {
                    all += 1;
                    shut += (s.sounds.len() > s.heart + 1 && !"aeiou".contains(s.sounds[s.heart + 1])) as i32;
                    sounds += s.sounds.len() as i32;
                    hard += s.sounds.iter().filter(|x| "ptksSfxh".contains(**x)).count() as i32;
                }
            }
            (shut * 100 / all, hard * 100 / sounds)
        };
        let (h, v) = (count(Tongue::Haskan), count(Tongue::Veluan));
        assert!(h.0 > 75 && v.0 < 25, "closed syllables: {h:?} {v:?}");
        assert!(h.1 > 30 && v.1 < 16, "voiceless sounds: {h:?} {v:?}");
    }
}
