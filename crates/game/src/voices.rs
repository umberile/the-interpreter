//! What a moment sounds like: who says it, how, and when each word comes.

use interp_sim::*;
use interp_sound::{How, MOUTHS, Manner, Mood, Mouth, Needle, Noises, Plan, RATE, Tongue, Track, Voice, plan};

/// Something for the ears, sent out by the screen that is showing.
pub enum Cue {
    Speak {
        samples: Track,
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

/// How long after `Event::Tape` begins her hand is at the recorder's key, in seconds. The click and the motor wait
/// for it by themselves.
const KEY: f32 = 8.0 / 12.0;

/// How long it takes her to the tap in the corner, from when she turns her back, in seconds.
const TAP: f32 = 2.9;

/// No line of yours is heard for much longer than this: what is passed on word for word only begins.
const LONG: f32 = 5.0;

/// A line while it is being said.
pub struct Saying {
    pub seconds: f32,
    /// From when on you whisper, if you add something under your breath.
    pub breath: Option<f32>,
    /// When each word starts.
    pub words: Vec<f32>,
    /// The mouth it takes, `MOUTHS` times a second, for the face.
    pub mouth: Vec<Mouth>,
    needle: Needle,
}

impl Saying {
    /// Stop in the middle of a word because a page is open, or go on from there. It may be said on every frame.
    pub fn hold(&self, on: bool) {
        self.needle.hold(on);
    }
    /// How far the line has really been heard, in seconds: the time that words and mouths should go by.
    /// Nothing without a loudspeaker and when the last word is over. Then time goes on by itself.
    pub fn heard(&self) -> Option<f32> {
        self.needle.at()
    }
}

/// Where they sit, from your chair at the end of the table.
fn seat(who: Who) -> f32 {
    match who {
        Who::Prisoner => -0.55,
        Who::Inspector => 0.55,
        _ => 0.0,
    }
}

fn manner(tone: Tone) -> Manner {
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

/// How somebody says what is theirs: as the writing has it, coloured by what the night has done to them.
fn own(piece: &Live, mood: Mood) -> How {
    let shown = piece.shows.iter().find_map(|s| match s {
        Show::Weeping => Some(Manner::Weeping),
        Show::Laughing => Some(Manner::Laughing),
        Show::Trembling => Some(Manner::Afraid),
        Show::Anger => Some(Manner::Hard),
        _ => None,
    });
    How { manner: shown.unwrap_or(manner(piece.tone)), mood, ..How::default() }
}

/// How you say it. You do not weep when he does. You keep to what you chose, at half its strength, and a softer or a
/// sharper way of putting something can be heard to be one.
fn repeated(piece: &Live, pick: Option<Pick>) -> How {
    let manner = match (manner(piece.tone), pick) {
        (Manner::Plain, Some(Pick::Soft)) => Manner::Gentle,
        (Manner::Plain, Some(Pick::Sharp)) => Manner::Hard,
        (m, _) => m,
    };
    How { manner, share: 0.5, ..How::default() }
}

/// What the night has made of somebody when moment `i` begins.
fn mood(night: &Night, who: Who, i: usize) -> Mood {
    if who == Who::Interpreter {
        return Mood::default();
    }
    let mind = night.mind(who);
    let felt = |k: Feel| {
        let n: i32 = mind.feelings.iter().filter(|x| x.feel == k && x.moment < i as u32).map(|x| x.by).sum();
        // Half of all there is can be heard already as clearly as the face shows it.
        (n as f32 / 6.0).clamp(-1.0, 1.0)
    };
    let up = |k: Feel| felt(k).max(0.0);
    let ease = up(Feel::Trust) * 0.5 + up(Feel::Hope) * 0.5;
    // Where the night begins for them: he is afraid, she is tired. Both get more tired as it goes on.
    let (fear, tired) = if who == Who::Prisoner { (0.25, 0.1) } else { (0.0, 0.25) };
    let begun = night.moments.first().map_or(0, |m| m.clock);
    let hours = night.moments.get(i).map_or(0, |m| m.clock - begun) as f32 / 60.0;
    let angry = match night.moments.get(i).map(|m| &m.what) {
        // She has caught somebody at something.
        Some(Event::Said { by, line, .. }) if *by == who && night.script().lines[*line].accuses => 0.45,
        _ => 0.0,
    };
    Mood {
        anger: (felt(Feel::Anger) + angry - up(Feel::Respect) * 0.2).clamp(0.0, 1.0),
        fear: (fear + felt(Feel::Fear) * 0.8 - ease * 0.4).clamp(0.0, 1.0),
        grief: felt(Feel::Grief).clamp(0.0, 1.0),
        tired: (tired + felt(Feel::Tired) * 0.6 + hours * 0.03).clamp(0.0, 1.0),
        warm: (ease - up(Feel::Anger) * 0.5).clamp(0.0, 1.0),
    }
}

/// The words a voice would say: the same count as `Saying::words`.
pub fn spoken(words: &str) -> usize {
    words.split_whitespace().filter(|w| w.contains(char::is_alphanumeric)).count()
}

/// Some words on their way out of somebody's mouth.
struct Part<'a> {
    piece: &'a Live,
    tongue: Tongue,
    how: How,
}

/// Say pieces one after another, each in its own manner. What it takes is known at once; the sound is made on the
/// side, faster than anybody can listen.
fn speak(night: &Night, by: Who, parts: &[Part], loud: f32, cues: &mut Vec<Cue>) -> Option<Saying> {
    let world = &night.script().world;
    let voice = match by {
        Who::Prisoner => Voice::PRISONER,
        Who::Inspector => Voice::INSPECTOR,
        _ => Voice::INTERPRETER,
    };
    let mut plans: Vec<(usize, Plan)> = vec![];
    let mut len = 0;
    let mut words = vec![];
    let mut mouth = vec![];
    let mut breath = None;
    for Part { piece, tongue, how } in parts.iter().filter(|p| spoken(&p.piece.words) > 0) {
        // A name of several words is a name in each of them.
        let names: Vec<&str> = world
            .names_in(&piece.words)
            .iter()
            .flat_map(|a| world.info(*a).names.iter())
            .flat_map(|n| n.split_whitespace())
            .filter(|n| n.starts_with(char::is_uppercase))
            .collect();
        let p = plan(&piece.words, *tongue, &voice, *how, |w| {
            let owner = w.strip_suffix("'s").or_else(|| w.strip_suffix("\u{2019}s"));
            names.contains(&w) || owner.is_some_and(|w| names.contains(&w))
        });
        if len > 0 {
            // Between two sentences, and longer before what is only for one of them.
            let more = (piece.words.len() * 7 % 10) as f32 * 0.02;
            len += ((if how.whisper { 0.45 } else { 0.22 } + more) * RATE as f32) as usize;
        }
        let at = len as f32 / RATE as f32;
        if how.whisper {
            breath = Some(at);
        } else {
            // What is said under the breath is not on the page with the rest.
            words.extend(p.words.iter().map(|t| t + at));
        }
        // Every piece begins on time, however the one before was rounded.
        mouth.resize((at * MOUTHS as f32).round() as usize, Mouth::default());
        mouth.extend(p.mouth.iter().copied());
        let begin = len;
        len += p.len();
        plans.push((begin, p));
    }
    if plans.is_empty() {
        return None;
    }
    let track = Track::later(len, move |pen| {
        let mut at = 0;
        for (begin, p) in plans {
            pen.write(std::iter::repeat_n(0.0, begin - at));
            at = begin + p.len();
            p.say(|x| {
                pen.write(x.iter().copied());
                !pen.given_up()
            });
        }
    });
    let seconds = track.seconds();
    let needle = track.needle.clone();
    cues.push(Cue::Speak { samples: track, pan: seat(by), loud });
    Some(Saying { seconds, breath, words, mouth, needle })
}

/// What hands and feet are heard doing, each at the moment it is seen: the times are those of the gestures in
/// `interp_acting`. A look, a nod and an open hand make no noise.
fn hands(does: &str, who: Who, text: &str) -> Option<Noises> {
    use Noises::*;
    let his = who == Who::Prisoner;
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    let pick = |a: Noises, b: Noises| if his { a } else { b };
    // First what the words on the page say can be heard.
    if has(&["one shoe"]) {
        return Some(Noises::at(&[(Shoe, 0.7), (Shoe, 1.9)]));
    }
    if has(&["pulls her chair", "pulls his chair", "chair in"]) {
        return Some(Noises::at(&[(Drag, 0.15), (Drag, 0.85)]));
    }
    if has(&["pencil breaks"]) {
        return Some(Snap.after(0.1));
    }
    if has(&["blows the crumbs"]) {
        return Some(Blow.after(0.7));
    }
    if has(&["coughs"]) {
        return Some(pick(CoughHis, CoughHers).after(0.5));
    }
    if has(&["second bowl, full", "brings a second bowl"]) {
        return Some(Noises::at(&[(Bowl, 0.05), (BowlSlide, 0.45)]));
    }
    if has(&["under his breath", "under her breath"]) {
        return Some(pick(MutterHis, MutterHers).after(0.5));
    }
    // Then what is seen. Where the sentence says more than its word, the figure does more too.
    if let Some(word) = interp_acting::exactly::exactly(who, does, text).filter(|w| *w != does)
        && let Some(n) = exact(who, word)
    {
        return n;
    }
    let list: &[(Noises, f32)] = match does {
        "note" if his => &[],
        "note" => &[(Pencil, 0.42)],
        "reread" if his => &[],
        "reread" => &[(Page, 0.45), (Page, 3.2)],
        "folder" if his => &[],
        "folder" => &[(Page, 0.9), (Folder, 3.07)],
        "slide" => {
            // What the sentence names first is what is moved.
            let thing = text.split(|c: char| !c.is_alphanumeric()).find_map(|w| match w {
                "cup" | "glass" | "water" => Some(CupSlide),
                "bowl" | "soup" => Some(BowlSlide),
                "tin" | "lid" => Some(Tin),
                "spoon" => Some(Spoon),
                "shoes" => Some(Shoe),
                "bread" | "piece" | "crumbs" => Some(Bread),
                _ => None,
            });
            match thing {
                Some(CupSlide) => &[(CupSlide, 0.58)],
                Some(n) => return Some(n.after(if his { 1.17 } else { 0.97 })),
                None if his => &[(Cloth, 0.3), (Paper, 1.17), (Tap, 2.66)],
                None => &[(Paper, 0.97), (Tap, 2.46)],
            }
        }
        "fold" if his => &[(Cloth, 0.3), (Paper, 1.3), (Paper, 1.95), (Paper, 2.35), (Paper, 2.85)],
        "fold" => &[(Paper, 0.95), (Paper, 1.57), (Paper, 1.98), (Paper, 2.45)],
        "pencil_down" if his => &[(Tap, 0.3)],
        "pencil_down" => &[(PencilDown, 0.26)],
        "tap" if has(&["knock"]) => &[(Knock, 0.5), (Knock, 1.0), (Knock, 1.5)],
        "tap" => &[(Tap, 0.5), (Tap, 1.0), (Tap, 1.5)],
        "hide_hands" => &[(Cloth, 0.65)],
        "rub_knee" => &[(Cloth, 0.8), (Cloth, 1.35), (Cloth, 1.9), (Cloth, 2.45)],
        "lean_in" | "lean_back" => &[(Chair, 0.12)],
        "sit_up" => &[(Chair, 0.08)],
        "shift" => &[(Chair, 0.05), (Chair, 0.7)],
        "push_away" => &[(BowlSlide, 0.42)],
        "drink" => &[(CupSlide, 0.38), (Sip, 1.28), (Cup, 2.97)],
        "eat" => &[(Cloth, 0.3), (Bite, 1.55), (Chew, 2.1), (Chew, 2.46), (Chew, 2.82), (Chew, 3.18), (Chew, 3.54)],
        "kettle" if his => &[],
        "kettle" => &[(KettleUp, 1.28), (KettleDown, 2.32)],
        "pour" if his => &[(KettleUp, 0.45), (Pour, 1.95), (KettleDown, 4.85)],
        "pour" => &[(KettleUp, 1.15), (Pour, 3.3), (KettleDown, 6.45)],
        "glasses" if his => &[],
        "glasses" => &[(PencilDown, 0.45), (Cloth, 1.4), (Cloth, 2.1), (PencilDown, 4.85)],
        "anger" => &[(Cloth, 0.1), (Fist, 0.74)],
        "laugh" => return Some(pick(LaughHis, LaughHers).after(0.1)),
        "weep" => return Some(pick(SobHis, SobHers).after(0.65)),
        "sigh" => return Some(pick(SighHis, SighHers)),
        "whisper" => return Some(pick(MutterHis, MutterHers).after(0.7)),
        _ => &[],
    };
    (!list.is_empty()).then(|| Noises::at(list))
}

/// The same for what the figure does by the sentence and not only by its word. When a pencil writes in it, when a
/// page and the folder are turned and a cup is set down, the acting knows. Nothing means that the word will do.
fn exact(who: Who, word: &str) -> Option<Option<Noises>> {
    use Noises::*;
    use interp_acting::{gestures, things::Handling, things::Kind};
    let scene = gestures::Scene { who, pencil: true, lines: 3.0, push: Default::default(), number: None, take: 1 };
    let score = gestures::gesture(word, &scene)?;
    let mut list = vec![];
    if score.ink.1 > 0.0 {
        list.push((Pencil, score.ink.0));
    }
    for (t, what) in &score.things {
        match what {
            Handling::Turn(Kind::Page, _, over) if *over > 0.0 => list.push((Page, *t)),
            Handling::Turn(Kind::Folder, open, _) => list.push((if *open > 0.0 { Page } else { Folder }, *t)),
            Handling::Leave(Kind::CupHers) => list.push((Cup, *t)),
            _ => {}
        }
    }
    let more: &[(Noises, f32)] = match word {
        "taps_stops" => &[(Tap, 0.28), (Tap, 0.52), (Tap, 0.76)],
        "knocks" => &[(Knock, 0.5), (Knock, 1.0)],
        "turns_cup" => &[(CupSlide, 0.55), (CupSlide, 1.25)],
        "plate" => &[(BowlSlide, 0.55), (BowlSlide, 1.35)],
        "squares" | "squares_page" | "peeks" => &[(Paper, 0.5)],
        "writes_sighs" => &[(SighHers, 1.6)],
        "chews" => &[(Chew, 0.5), (Chew, 0.9), (Chew, 1.35), (Chew, 1.8)],
        "crust" => &[(Cloth, 0.3)],
        // Seen, and not heard.
        "regards" | "considers" | "lamp" | "counts_down" | "finger_line" => return Some(None),
        _ => &[],
    };
    list.extend_from_slice(more);
    list.sort_by(|a, b| a.1.total_cmp(&b.1));
    (!list.is_empty()).then(|| Some(Noises::at(&list)))
}

/// Somebody who has just seen through you looks at you before doing anything else. By how much that makes `who` late
/// in moment `i`, in seconds. The acting decides it, by the same rules; only how long your line was is guessed here.
fn stare(night: &Night, who: Who, i: usize) -> f32 {
    use ClashKind::*;
    let Some(j) = i.checked_sub(1) else { return 0.0 };
    let beats = |of: &[Live]| of.iter().map(|p| p.beats).sum::<u32>();
    let (to, told, said) = match &night.moments[j].what {
        Event::Told { to, of, pieces, .. } => match night.moments.get(*of as usize).map(|m| &m.what) {
            Some(Event::Said { pieces: theirs, .. }) => (*to, beats(pieces), beats(theirs)),
            _ => (*to, beats(pieces), 0),
        },
        Event::Voice { to, words, .. } => (*to, words.beats, 0),
        _ => return 0.0,
    };
    let odd = said > 0 && (too_short(said, told) > 0 || too_long(said, told) > 0);
    let doubts = |who: Who| {
        let about_you = |c: &Clash| {
            let kinds =
                [Name, Added, Short, Long, Look, Astray, Misquote, Denial, MineName, MineLength, Sidetalk, Excuse];
            c.found as usize == j && kinds.contains(&c.kind)
        };
        odd || night.mind(who).clashes.iter().any(about_you)
    };
    // If you said nothing at all, that look is over before anything else begins.
    if told == 0 || !doubts(who) {
        return 0.0;
    }
    // It begins when most of the line is out and takes seventeen prints, with the one in which it is noticed. The one you did not speak to is five behind.
    let second = if who != to && doubts(to) { 5.0 } else { 0.0 };
    ((17.0 + second) / 12.0 - 0.12 - 0.15 * (told as f32 * 0.3).min(LONG)).max(0.0)
}

/// How long after the moment in which the recorder is switched begins its key goes down, for whoever hears it click
/// and whoever sees its light. If she has just been seen to do it, it is down.
pub fn key_down(night: &Night, i: usize) -> f32 {
    let does_it = |m: &Moment| matches!(&m.what, Event::Did { beat, .. } if night.script().beats[*beat].does == "tape");
    let done = night.moments[i.saturating_sub(2)..i].iter().any(does_it);
    if done { 0.0 } else { KEY + stare(night, Who::Inspector, i) }
}

/// Whether whoever does this turns their back to the table with it, or comes round again.
fn turns(night: &Night, beat: usize) -> Option<bool> {
    let beats = &night.script().beats;
    let b = beats[beat].of.map_or(&beats[beat], |first| &beats[first]);
    b.then.iter().rev().find_map(|e| if let Effect::Turn { away } = e { Some(*away) } else { None })
}

/// Is the tap in the corner running in moment `i`? If so, since when: she stands there with the kettle from the moment
/// she turns her back until the night says that she comes round, or she has something to say.
fn water(night: &Night, i: usize) -> Option<usize> {
    for j in (0..=i.min(night.moments.len().checked_sub(1)?)).rev() {
        match &night.moments[j].what {
            Event::Said { by: Who::Inspector, .. } => return None,
            Event::Did { beat, who: Who::Inspector, .. } => {
                if let Some(away) = turns(night, *beat) {
                    return away.then_some(j);
                }
            }
            _ => {}
        }
    }
    None
}

/// What is heard when moment `i` begins.
pub fn begin(night: &Night, i: usize, cues: &mut Vec<Cue>) -> Option<Saying> {
    let tongue = |who: Who| if who == Who::Prisoner { Tongue::Veluan } else { Tongue::Haskan };
    let take = i as u32;
    let behind = seat(Who::Inspector) * 0.7;
    match (water(night, i), i.checked_sub(1).map(|j| water(night, j))) {
        (Some(j), _) => {
            // She lifts the kettle first. Asked for again, it just goes on.
            let which = Noises::TapOn.after(if j == i { TAP } else { 0.0 });
            cues.push(Cue::Noise { which, take, pan: behind });
        }
        (None, Some(None)) => {}
        (None, before) => {
            cues.push(Cue::Noise { which: Noises::TapOff, take, pan: behind });
            if before.is_some() {
                // And the kettle back on the stove, in a hurry if she has something to say.
                let hurry = matches!(night.moments[i].what, Event::Said { by: Who::Inspector, .. });
                let which = Noises::KettleDown.after(if hurry { 0.47 } else { 1.5 });
                cues.push(Cue::Noise { which, take, pan: behind });
            }
        }
    }
    match &night.moments[i].what {
        Event::Said { by, to, pieces, .. } => {
            let mood = mood(night, *by, i);
            let part = |piece| Part { piece, tongue: tongue(*by), how: own(piece, mood) };
            // Said to you alone, and so more quietly.
            let loud = if *to == Who::Interpreter { 0.72 } else { 1.0 };
            // Something to eat is put on the table while it is spoken of.
            let offers = |e: &Event| match e {
                Event::Said { by: Who::Inspector, pieces, .. } => {
                    pieces.iter().any(|p| p.words.contains("There\u{2019}s bread") || p.words.contains("some bread"))
                }
                _ => false,
            };
            if offers(&night.moments[i].what) && !night.moments[..i].iter().any(|m| offers(&m.what)) {
                cues.push(Cue::Noise { which: Noises::Bread.after(0.97), take, pan: seat(*by) * 0.5 });
            }
            speak(night, *by, &pieces.iter().map(part).collect::<Vec<_>>(), loud, cues)
        }
        Event::Told { to, picks, pieces, quiet, .. } => {
            // What was left out is in the picks and not in the pieces.
            let mut picks = picks.iter().filter(|p| **p != Pick::Omit);
            let part = |piece| Part { piece, tongue: tongue(*to), how: repeated(piece, picks.next().copied()) };
            let mut parts: Vec<Part> = pieces.iter().map(part).collect();
            // Under your breath, after the rest, in the other language.
            let whisper = How { whisper: true, ..How::default() };
            parts.extend(quiet.iter().map(|piece| Part { piece, tongue: tongue(to.other()), how: whisper }));
            speak(night, Who::Interpreter, &parts, 0.62, cues)
        }
        Event::Voice { to, words, .. } => {
            let part = Part { piece: words, tongue: tongue(*to), how: repeated(words, None) };
            speak(night, Who::Interpreter, &[part], 0.62, cues)
        }
        Event::Tape(on) => {
            let which = if *on { Noises::RecorderOn } else { Noises::RecorderOff };
            cues.push(Cue::Noise { which: which.after(key_down(night, i)), take, pan: 0.05 });
            cues.push(Cue::Tape(*on));
            None
        }
        Event::Shown { by, item } => {
            // A note about a tin is a sheet of paper.
            let title = night.script().items[*item].title.as_str();
            let sheet = ["note", "page", "receipt", "slip", "letter"].iter().any(|w| title.contains(w));
            if let Some(n) = hands("slide", *by, if sheet { "" } else { title }) {
                cues.push(Cue::Noise { which: n.after(stare(night, *by, i)), take, pan: seat(*by) * 0.5 });
            }
            None
        }
        Event::Did { who, beat, text } => {
            let does = night.script().beats[*beat].does.as_str();
            // What is pushed over the table comes only now.
            let next = night.moments.get(i + 1).map(|m| &m.what);
            if does == "slide" && matches!(next, Some(Event::Shown { by, .. }) if by == who) {
                return None;
            }
            if let Some(away) = turns(night, *beat) {
                // Round on the chair, by way of your side.
                let mut list = vec![(Noises::Chair, 0.2)];
                if away && *who == Who::Inspector {
                    list.push((Noises::KettleUp, 1.28));
                    // An old house: the pipes answer the tap.
                    if text.contains("pipes knock") {
                        list.extend([0.2, 0.42, 1.0].map(|t| (Noises::Fist, TAP + t)));
                    }
                } else if *who == Who::Inspector {
                    list[0].1 = 2.6;
                }
                cues.push(Cue::Noise { which: Noises::at(&list), take, pan: seat(*who) * 0.8 });
                return None;
            }
            if let Some(n) = hands(does, *who, text) {
                cues.push(Cue::Noise { which: n.after(stare(night, *who, i)), take, pan: seat(*who) * 0.8 });
            }
            None
        }
        Event::Silence { .. } => None,
    }
}

/// The player leaves the table: whoever talks stops, the recorder too, and nobody lets the water run.
pub fn leave(cues: &mut Vec<Cue>) {
    cues.push(Cue::Hush);
    cues.push(Cue::Tape(false));
    cues.push(Cue::Noise { which: Noises::TapOff, take: 0, pan: 0.4 });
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

    fn nights() -> Vec<Night> {
        let script = crate::content::load();
        [(Player::Careful, 1), (Player::Reckless, 2), (Player::Random, 9)]
            .map(|(p, seed)| play(&script, p, seed))
            .into()
    }

    #[test]
    fn whoever_repeats_it_stays_calm() {
        let night = play(&crate::content::load(), Player::Honest, 1);
        let said = night.moments.iter().find_map(|m| match &m.what {
            Event::Said { pieces, .. } => pieces.first(),
            _ => None,
        });
        let mut piece = said.expect("somebody says something").clone();
        (piece.tone, piece.shows) = (Tone::Plain, vec![Show::Weeping]);
        assert_eq!(own(&piece, Mood::default()).manner, Manner::Weeping);
        assert_eq!(repeated(&piece, Some(Pick::AsIs)).manner, Manner::Plain, "you do not weep when he does");
        assert_eq!(repeated(&piece, Some(Pick::Soft)).manner, Manner::Gentle, "softer is heard to be softer");
        assert_eq!(repeated(&piece, Some(Pick::Sharp)).manner, Manner::Hard, "sharper is heard to be sharper");
        piece.tone = Tone::Hard;
        assert_eq!(own(&piece, Mood::default()).manner, Manner::Weeping);
        let (his, yours) = (own(&Live { shows: vec![], ..piece.clone() }, Mood::default()), repeated(&piece, None));
        assert!(yours.manner == his.manner && yours.share < his.share * 0.6, "the same, but not as much");
    }

    /// Whoever looks for the line looks at the last cue. What it takes is known without making a sound of it.
    #[test]
    fn a_line_comes_last_and_at_once() {
        let mut took = vec![];
        for night in nights() {
            for i in 0..night.moments.len() {
                let mut cues = vec![];
                let clock = std::time::Instant::now();
                let said = begin(&night, i, &mut cues);
                took.push(clock.elapsed().as_secs_f32());
                let lines = cues.iter().filter(|c| matches!(c, Cue::Speak { .. })).count();
                assert_eq!(lines, said.is_some() as usize);
                let Some(said) = said else { continue };
                let Some(Cue::Speak { samples, .. }) = cues.last() else { panic!("the line does not come last") };
                assert_eq!(samples.seconds(), said.seconds);
                assert!(
                    (said.mouth.len() as f32 / MOUTHS as f32 - said.seconds).abs() < 0.1,
                    "the mouth fits the line"
                );
                assert!(said.words.is_sorted() && said.words.last().is_none_or(|w| *w < said.seconds));
                assert!(said.breath.is_none_or(|b| said.words.iter().all(|w| *w < b)), "under the breath comes last");
            }
        }
        // The middle one, or it would be about who else is busy on this machine.
        took.sort_by(f32::total_cmp);
        assert!(took[took.len() / 2] < 0.03, "the picture would stop for {} s", took[took.len() / 2]);
    }

    #[test]
    fn nobody_talks_over_a_running_tap() {
        for night in nights() {
            let mut runs = false;
            for i in 0..night.moments.len() {
                let mut cues = vec![];
                begin(&night, i, &mut cues);
                for c in &cues {
                    if let Cue::Noise { which, .. } = c {
                        runs = (runs || which.when(Noises::TapOn).is_some()) && !which.when(Noises::TapOff).is_some();
                    }
                }
                assert_eq!(runs, water(&night, i).is_some(), "moment {i}");
                let hers = matches!(&night.moments[i].what, Event::Said { by: Who::Inspector, .. });
                assert!(!(runs && hers), "she is at the table and the tap runs");
            }
        }
    }

    /// Two crates know how long she needs to the tap. They have to agree.
    #[test]
    fn the_tap_is_heard_when_it_is_seen() {
        use interp_acting::{Acting, Now};
        let mut tried = 0;
        for night in nights() {
            for i in 1..night.moments.len() {
                let (was, is) = (water(&night, i - 1), water(&night, i));
                if was.is_some() == is.is_some() {
                    continue;
                }
                let mut cues = vec![];
                begin(&night, i, &mut cues);
                let heard = |n: Noises| {
                    let when = |c: &Cue| if let Cue::Noise { which, .. } = c { which.when(n) } else { None };
                    cues.iter().find_map(when).unwrap_or_else(|| panic!("{n:?} is not heard"))
                };
                let mut acting = Acting::new(1);
                let mut seen = |moment: usize, since: f32| {
                    acting.view(&Now { night: &night, moment, since, speech: None });
                    (acting.water(), acting.on_stove())
                };
                for n in 0..48 {
                    seen(i - 1, n as f32 / 12.0);
                }
                let (mut tap, mut iron) = (None, None);
                for n in 0..60 {
                    let t = n as f32 / 12.0;
                    let (runs, stands) = seen(i, t);
                    if runs == is.is_some() {
                        tap.get_or_insert(t);
                    }
                    if stands == is.is_none() {
                        iron.get_or_insert(t);
                    }
                }
                let (on, up) = match is {
                    Some(_) => (heard(Noises::TapOn), heard(Noises::KettleUp)),
                    None => (heard(Noises::TapOff), heard(Noises::KettleDown)),
                };
                assert!((tap.expect("nothing is done to the tap") - on).abs() < 0.2, "{tap:?} {on}");
                assert!((iron.expect("nothing is done to the kettle") - up).abs() < 0.2, "{iron:?} {up}");
                tried += 1;
            }
        }
        assert!(tried > 1, "nobody goes to the tap in these nights");
    }

    /// The same for the recorder: the click, and her finger on the key.
    #[test]
    fn the_key_is_heard_when_it_is_seen() {
        use interp_acting::{Acting, Now, Speech};
        let mut tried = 0;
        for night in nights() {
            for i in 1..night.moments.len() {
                let Event::Tape(on) = night.moments[i].what else { continue };
                let mut cues = vec![];
                begin(&night, i, &mut cues);
                let click = if on { Noises::RecorderOn } else { Noises::RecorderOff };
                let when = |c: &Cue| if let Cue::Noise { which, .. } = c { which.when(click) } else { None };
                let heard = cues.iter().find_map(when).expect("the key is not heard");
                let mut acting = Acting::new(1);
                for m in i.saturating_sub(2)..i {
                    let said = begin(&night, m, &mut vec![]);
                    let speech = said.as_ref().map(|s| Speech { mouth: &s.mouth, words: &s.words, seconds: s.seconds });
                    for n in 0..(speech.map_or(2.0, |s| s.seconds) * 12.0) as usize {
                        acting.view(&Now { night: &night, moment: m, since: n as f32 / 12.0, speech });
                    }
                }
                let seen = (0..60).map(|n| n as f32 / 24.0).find(|t| {
                    acting.view(&Now { night: &night, moment: i, since: *t, speech: None });
                    acting.last().is_some_and(|f| f.tape == on)
                });
                let seen = seen.expect("nobody presses the key");
                assert!((seen - heard).abs() < 0.13, "moment {i}: seen after {seen} s, heard after {heard} s");
                tried += 1;
            }
        }
        assert!(tried > 2);
    }

    #[test]
    fn every_gesture_has_its_own_noise() {
        use Noises::*;
        let heard = |does: &str, who, text: &str, n: Noises| {
            let h = hands(does, who, text).unwrap_or_else(|| panic!("{does} cannot be heard"));
            assert!(h.when(n).is_some(), "{does}: {h:?} without {n:?}");
        };
        heard("note", Who::Inspector, "", Pencil);
        heard("drink", Who::Prisoner, "", Sip);
        heard("eat", Who::Prisoner, "", Bite);
        heard("reread", Who::Inspector, "", Page);
        heard("anger", Who::Prisoner, "", Fist);
        heard("pour", Who::Inspector, "", Pour);
        heard("slide", Who::Inspector, "She pushes the cup across.", CupSlide);
        heard("slide", Who::Prisoner, "He pushes the bowl back.", BowlSlide);
        heard("lean_back", Who::Prisoner, "", Chair);
        heard("weep", Who::Prisoner, "", SobHis);
        for quiet in ["nod", "glance", "stare", "look_down", "smile", "open_hands", "freeze"] {
            assert_eq!(hands(quiet, Who::Prisoner, ""), None, "{quiet} makes no noise");
        }
    }

    /// Two crates know when a pencil writes and a page is turned: the figure is asked, and the sound has to agree.
    #[test]
    fn a_pencil_is_heard_when_it_writes() {
        use interp_acting::{exactly, gestures, things::Handling, things::Kind};
        let script = crate::content::load();
        let mut tried = 0;
        for b in script.beats.iter().filter(|b| b.who == Who::Inspector && b.then.is_empty()) {
            for text in &b.texts {
                let word = exactly::exactly(b.who, &b.does, text).unwrap_or(&b.does);
                let (pencil, push) = (true, Default::default());
                let scene = gestures::Scene { who: b.who, pencil, lines: 3.0, push, number: None, take: 1 };
                let Some(score) = gestures::gesture(word, &scene) else { continue };
                let heard = |n: Noises| hands(&b.does, b.who, text).and_then(|h| h.when(n));
                let writes = (score.ink.1 > 0.0).then_some(score.ink.0);
                let turns = score.things.iter().find_map(|(t, h)| match h {
                    Handling::Turn(Kind::Page | Kind::Folder, x, _) if *x > 0.0 => Some(*t),
                    _ => None,
                });
                for (seen, n) in [(writes, Noises::Pencil), (turns, Noises::Page)] {
                    let near = match (seen, heard(n)) {
                        (Some(a), Some(b)) => (a - b).abs() < 0.1,
                        (a, b) => a.is_none() && b.is_none(),
                    };
                    assert!(near, "{text:?} ({word}): {n:?} is seen at {seen:?} and heard at {:?}", heard(n));
                    tried += seen.is_some() as usize;
                }
            }
        }
        assert!(tried > 40, "only {tried}");
    }
}
