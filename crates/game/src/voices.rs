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
pub const KEY: f32 = 8.0 / 12.0;

/// A line while it is being said.
pub struct Saying {
    pub seconds: f32,
    /// From when on you whisper, if you add something under your breath.
    #[allow(dead_code, reason = "the page is changed after this")]
    pub breath: Option<f32>,
    /// When each word starts.
    pub words: Vec<f32>,
    /// The mouth it takes, `MOUTHS` times a second, for the face.
    pub mouth: Vec<Mouth>,
    #[allow(dead_code, reason = "the page is changed after this")]
    needle: Needle,
}

#[allow(dead_code, reason = "the page is changed after this")]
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
    if has(&["the tap stops", "water stops"]) {
        // The tap itself is turned off elsewhere.
        return has(&["kettle on"]).then(|| KettleDown.after(1.5));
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
    // Then what is seen.
    let list: &[(Noises, f32)] = match does {
        "note" if his => &[],
        "note" => &[(Pencil, 0.42)],
        "reread" if his => &[],
        "reread" => &[(Page, 0.45), (Page, 3.2)],
        "folder" if his => &[],
        "folder" => &[(Page, 0.48), (Folder, 2.88)],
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
        // An old house: the pipes answer the tap.
        "kettle" if has(&["pipes knock"]) => {
            &[(KettleUp, 1.28), (KettleDown, 2.32), (Fist, 3.1), (Fist, 3.32), (Fist, 3.9)]
        }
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

/// Somebody who has just seen through you looks at you before doing anything else. By how much that makes `who` late
/// in moment `i`, in seconds.
fn stare(night: &Night, who: Who, i: usize) -> f32 {
    let Some(j) = i.checked_sub(1) else { return 0.0 };
    let told: u32 = match &night.moments[j].what {
        Event::Told { pieces, .. } => pieces.iter().map(|p| p.beats).sum(),
        Event::Voice { words, .. } => words.beats,
        _ => return 0.0,
    };
    let said: u32 = match &night.moments[j].what {
        Event::Told { of, .. } => match night.moments.get(*of as usize).map(|m| &m.what) {
            Some(Event::Said { pieces, .. }) => pieces.iter().map(|p| p.beats).sum(),
            _ => 0,
        },
        _ => 0,
    };
    let about_you = |c: &Clash| c.found as usize == j && c.blame_on(Who::Interpreter) > 0;
    let odd = said > 0 && (too_short(said, told) > 0 || too_long(said, told) > 0);
    if !odd && !night.mind(who).clashes.iter().any(about_you) {
        return 0.0;
    }
    // It begins when most of the line is out, and takes fourteen prints.
    (14.0 / 12.0 - 0.12 - 0.15 * (told as f32 * 0.25).min(4.0)).max(0.0)
}

/// Is the tap in the corner running in moment `i`? If so, since when: from the moment she goes to it until something
/// says it stops, or she is back at the table with something to say.
fn water(night: &Night, i: usize) -> Option<usize> {
    for j in (0..=i.min(night.moments.len().checked_sub(1)?)).rev() {
        match &night.moments[j].what {
            Event::Said { by: Who::Inspector, .. } => return None,
            Event::Did { text, .. } if text.contains("tap stops") || text.contains("water stops") => return None,
            Event::Did { beat, who: Who::Inspector, .. } => {
                return (night.script().beats[*beat].does == "kettle").then_some(j);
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
            let which = Noises::TapOn.after(if j == i { 2.9 } else { 0.0 });
            cues.push(Cue::Noise { which, take, pan: behind });
        }
        (None, Some(None)) => {}
        _ => cues.push(Cue::Noise { which: Noises::TapOff, take, pan: behind }),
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
            // If she has just been seen to do it, the key is down.
            let does_it =
                |m: &Moment| matches!(&m.what, Event::Did { beat, .. } if night.script().beats[*beat].does == "tape");
            let done = night.moments[i.saturating_sub(2)..i].iter().any(does_it);
            let late = if done { 0.0 } else { KEY + stare(night, Who::Inspector, i) };
            cues.push(Cue::Noise { which: which.after(late), take, pan: 0.05 });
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
            if let Some(n) = hands(does, *who, text) {
                cues.push(Cue::Noise { which: n.after(stare(night, *who, i)), take, pan: seat(*who) * 0.8 });
            }
            None
        }
        Event::Silence { .. } => None,
    }
}

/// The player leaves the table: whoever talks stops, the recorder too, and nobody lets the water run.
#[allow(dead_code, reason = "the page is changed after this")]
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
                        runs = (runs || which.has(Noises::TapOn)) && !which.has(Noises::TapOff);
                    }
                }
                assert_eq!(runs, water(&night, i).is_some(), "moment {i}");
                let hers = matches!(&night.moments[i].what, Event::Said { by: Who::Inspector, .. });
                assert!(!(runs && hers), "she is at the table and the tap runs");
            }
        }
    }

    #[test]
    fn every_gesture_has_its_own_noise() {
        use Noises::*;
        let heard = |does: &str, who, text: &str, n: Noises| {
            let h = hands(does, who, text).unwrap_or_else(|| panic!("{does} cannot be heard"));
            assert!(h.has(n), "{does}: {h:?} without {n:?}");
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
}
