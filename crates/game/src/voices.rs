//! What a moment sounds like: who says it, how, and when each word comes.

use interp_sim::*;
use interp_sound::{MOUTHS, Manner, Mouth, Noises, RATE, Tongue, Voice, say};

/// Something for the ears, sent out by the screen that is showing.
pub enum Cue {
    Speak {
        samples: Vec<f32>,
        pan: f32,
        loud: f32,
    },
    Noise {
        which: Noises,
        take: u32,
        pan: f32,
    },
    Tape(bool),
    /// Whoever is talking stops: the player clicked.
    Hush,
}

/// A line while it is being said.
pub struct Saying {
    pub seconds: f32,
    /// When each word starts.
    pub words: Vec<f32>,
    /// The mouth it takes, `MOUTHS` times a second, for the face.
    pub mouth: Vec<Mouth>,
}

/// Where they sit, from your chair at the end of the table.
fn seat(who: Who) -> f32 {
    match who {
        Who::Prisoner => -0.55,
        Who::Inspector => 0.55,
        _ => 0.0,
    }
}

fn manner(tone: Tone, shows: &[Show]) -> Manner {
    for s in shows {
        match s {
            Show::Weeping => return Manner::Weeping,
            Show::Laughing => return Manner::Laughing,
            Show::Trembling => return Manner::Afraid,
            Show::Anger => return Manner::Hard,
            _ => {}
        }
    }
    match tone {
        Tone::Plain => Manner::Plain,
        Tone::Gentle => Manner::Gentle,
        Tone::Cold => Manner::Cold,
        Tone::Hard => Manner::Hard,
        Tone::Pleading => Manner::Pleading,
        Tone::Bitter => Manner::Bitter,
        Tone::Warm => Manner::Warm,
        Tone::Afraid => Manner::Afraid,
        Tone::Mocking => Manner::Mocking,
        Tone::Formal => Manner::Formal,
    }
}

/// The words a voice would say: the same count as `Saying::words`.
pub fn spoken(words: &str) -> usize {
    words.split_whitespace().filter(|w| w.contains(char::is_alphanumeric)).count()
}

/// Say pieces one after another, each in its own manner.
fn speak(night: &Night, by: Who, tongue: Tongue, pieces: &[&Live], loud: f32, cues: &mut Vec<Cue>) -> Option<Saying> {
    let world = &night.script().world;
    let voice = match by {
        Who::Prisoner => Voice::PRISONER,
        Who::Inspector => Voice::INSPECTOR,
        _ => Voice::INTERPRETER,
    };
    let mut samples: Vec<f32> = vec![];
    let mut words = vec![];
    let mut mouth = vec![];
    for p in pieces.iter().filter(|p| spoken(&p.words) > 0) {
        // A name of several words is a name in each of them.
        let names: Vec<&str> = world
            .names_in(&p.words)
            .iter()
            .flat_map(|a| world.info(*a).names.iter())
            .flat_map(|n| n.split_whitespace())
            .filter(|n| n.starts_with(char::is_uppercase))
            .collect();
        let u = say(&p.words, tongue, &voice, manner(p.tone, &p.shows), |w| {
            let owner = w.strip_suffix("'s").or_else(|| w.strip_suffix("\u{2019}s"));
            names.contains(&w) || owner.is_some_and(|w| names.contains(&w))
        });
        let at = samples.len() as f32 / RATE as f32;
        words.extend(u.words.iter().map(|t| t + at));
        // Every piece begins on time, however the one before was rounded.
        mouth.resize((at * MOUTHS as f32).round() as usize, Mouth::default());
        mouth.extend(u.mouth);
        samples.extend(u.samples);
    }
    if samples.is_empty() {
        return None;
    }
    let seconds = samples.len() as f32 / RATE as f32;
    cues.push(Cue::Speak { samples, pan: seat(by), loud });
    Some(Saying { seconds, words, mouth })
}

/// What is heard when moment `i` begins.
pub fn begin(night: &Night, i: usize, cues: &mut Vec<Cue>) -> Option<Saying> {
    let own = |who: Who| if who == Who::Prisoner { Tongue::Veluan } else { Tongue::Haskan };
    let take = i as u32;
    match &night.moments[i].what {
        Event::Said { by, to, pieces, .. } => {
            let all: Vec<&Live> = pieces.iter().collect();
            // Said to you alone, and so more quietly.
            let loud = if *to == Who::Interpreter { 0.72 } else { 1.0 };
            speak(night, *by, own(*by), &all, loud, cues)
        }
        Event::Told { to, pieces, quiet, .. } => {
            let all: Vec<&Live> = pieces.iter().collect();
            let mut said = speak(night, Who::Interpreter, own(*to), &all, 0.62, cues);
            if let Some(q) = quiet {
                // Under your breath, after the rest, in the other language.
                let mut more = vec![];
                let low = speak(night, Who::Interpreter, own(to.other()), &[q], 1.0, &mut more);
                if let (Some(low), Some(Cue::Speak { samples, .. })) = (low, more.pop()) {
                    let whisper = samples.iter().map(|x| x * 0.45);
                    match (&mut said, cues.last_mut()) {
                        (Some(s), Some(Cue::Speak { samples, .. })) => {
                            s.mouth.resize((s.seconds * MOUTHS as f32).round() as usize, Mouth::default());
                            s.mouth.extend(low.mouth);
                            s.seconds += low.seconds;
                            samples.extend(whisper);
                        }
                        _ => {
                            cues.push(Cue::Speak { samples: whisper.collect(), pan: 0.0, loud: 0.62 });
                            said = Some(Saying { seconds: low.seconds, words: vec![], mouth: low.mouth });
                        }
                    }
                }
            }
            said
        }
        Event::Voice { to, words, .. } => speak(night, Who::Interpreter, own(*to), &[words], 0.62, cues),
        Event::Tape(on) => {
            let which = if *on { Noises::RecorderOn } else { Noises::RecorderOff };
            cues.push(Cue::Noise { which, take, pan: 0.05 });
            cues.push(Cue::Tape(*on));
            None
        }
        Event::Shown { .. } => {
            cues.push(Cue::Noise { which: Noises::Paper, take, pan: 0.2 });
            None
        }
        Event::Did { who, .. } => {
            cues.push(Cue::Noise { which: Noises::Chair, take, pan: seat(*who) });
            None
        }
        Event::Silence { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use interp_sim::players::{Player, play};
    use std::sync::Arc;

    #[test]
    fn a_whole_night_can_be_heard() {
        let script: Arc<Script> = crate::content::load();
        let night = play(&script, Player::Random, 3);
        assert!(night.moments.len() > 5);
        for i in 0..night.moments.len() {
            let mut cues = vec![];
            let said = begin(&night, i, &mut cues);
            if let Event::Said { pieces, .. } = &night.moments[i].what {
                let said = said.unwrap();
                let words: usize = pieces.iter().map(|p| spoken(&p.words)).sum();
                assert_eq!(said.words.len(), words, "every word is said once: {:?}", night.moments[i].what);
                assert!(said.seconds > words as f32 * 0.08);
            }
            for c in cues {
                if let Cue::Speak { samples, .. } = c {
                    assert!(samples.iter().all(|x| x.is_finite() && x.abs() < 1.0));
                }
            }
        }
    }
}
