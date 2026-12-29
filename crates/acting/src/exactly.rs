//! What the page says somebody does, and not only the word for it. A word like `freeze` is one of thirty-odd; the
//! sentence beside it says that a pencil stops above the page. Where the sentence names something that can be seen, it
//! is found here by a few of its words and has a score of its own. Any other sentence gets the plain word, so nothing
//! breaks when the writing changes: it only gets plainer.

use crate::gestures::*;
use crate::hold::*;
use crate::laid;
use crate::look::Look;
use crate::room;
use crate::score::{At, Pace, Score};
use crate::shape::*;
use crate::things::{Handling::*, Kind};
use glam::{Vec3, vec3};
use interp_sim::Who;
use interp_stage::Thing;

const Z: Look = Look::ZERO;
const FAR: usize = 0;
const NEAR: usize = 1;
const HE: Who = Who::Prisoner;
const SHE: Who = Who::Inspector;

/// Whose sentence, under which word, some words of it, and what they do then.
pub const LIST: &[(Who, &str, &str, &str)] = &[
    // ---- eyes
    (SHE, "glance", "looks at the clock, then at you", "clock_you_clock"),
    (SHE, "glance", "then at the clock, and then at you", "you_clock_you"),
    (SHE, "glance", "looks at the clock", "clock"),
    (SHE, "glance", "at your cuffs", "your_cuffs"),
    (SHE, "glance", "winds her watch", "winds_watch"),
    (SHE, "glance", "looks at the chair he is in", "chair_you"),
    (SHE, "glance", "looks at the chair and not at you", "chair"),
    (SHE, "glance", "the pass on your coat", "pass_page"),
    (SHE, "glance", "she says to him", "thanks"),
    (SHE, "glance", "gives it some thought", "considers"),
    (SHE, "note", "She considers it", "considers"),
    (HE, "glance", "your pass for longer", "pass_long"),
    (HE, "glance", "looks at your coat, very quickly", "pass"),
    (HE, "glance", "looks at your coat, and very nearly laughs", "pass_smile"),
    (HE, "glance", "gives the envelope", "envelope"),
    (HE, "glance", "looks from her to you", "her_you"),
    (HE, "look_across", "round the room", "room_round"),
    (HE, "look_across", "at the door", "door"),
    (HE, "look_across", "looks to you", "her_you"),
    (HE, "look_across", "the chair by the wall", "bed"),
    (HE, "look_across", "opens his mouth", "mouth_shut"),
    (SHE, "look_across", "looks him over", "looks_over"),
    (SHE, "look_across", "his cuffs", "cuffs"),
    (SHE, "look_across", "his collar", "collar"),
    (SHE, "look_across", "waits politely", "waits"),
    (SHE, "look_across", "over her cup", "over_cup"),
    (SHE, "look_across", "over the top of the page", "over_glasses"),
    (SHE, "look_across", "looks up", "looks_up"),
    (SHE, "look_across", "keeps the pencil still", "hovers_him"),
    (SHE, "look_down", "at her hands", "hands"),
    (SHE, "look_down", "under the table", "under_table"),
    (SHE, "look_down", "draws a small box", "box"),
    (SHE, "look_down", "reads it through", "finger_line"),
    (SHE, "look_down", "turns her pencil round", "regards"),
    (SHE, "look_down", "blows the crumbs", "blows"),
    (HE, "look_down", "tells the bowl", "tells_bowl"),
    (HE, "look_down", "to the door", "bowl_door"),
    (HE, "look_down", "into the bowl", "bowl"),
    (HE, "look_down", "into the empty bowl", "bowl"),
    (HE, "look_down", "second bowl is empty", "bowl"),
    (HE, "look_down", "in his pocket", "pocket"),
    (HE, "look_down", "at the shoes", "look_paper"),
    (HE, "look_down", "with a thumb", "grain"),
    (HE, "look_down", "turns his spoon", "spoon_over"),
    (SHE, "look_paper", "at the slip, and then at him", "paper_other"),
    (HE, "look_paper", "at the letter, and then at you", "paper_you"),
    (HE, "look_window", "in the lamp", "at_lamp"),
    (SHE, "look_paper", "squares the receipt", "squares"),
    (SHE, "look_paper", "turns the letter over", "peeks"),
    (SHE, "look_paper", "two sheets side by side", "two_sheets"),
    (HE, "look_paper", "at her pencil, and then at you", "pencil_you"),
    (HE, "look_paper", "at the pencil", "pencil"),
    (HE, "look_paper", "at her pencil", "pencil"),
    (HE, "look_paper", "pulls the page", "slide"),
    (SHE, "look_tape", "one shoe come off", "shoes_off"),
    (SHE, "look_tape", "turns the recorder", "turns_tape"),
    (SHE, "watch_mouth", "from your mouth to his", "mouths"),
    (SHE, "watch_mouth", "looks up and waits", "awaits"),
    (SHE, "watch_mouth", "waits", "awaits"),
    (HE, "watch_mouth", "given up looking at her", "her_you"),
    (HE, "watch_mouth", "watches her mouth", "her_mouth"),
    (SHE, "stare", "at his hands", "hands_you"),
    (HE, "stare", "says it to the bowl", "tells_bowl"),
    // ---- the body
    (HE, "sit_up", "for the arms of the chair", "feels_arms"),
    (HE, "sit_up", "having his picture taken", "portrait"),
    (HE, "sit_up", "looks from her to you", "sits_her_you"),
    (SHE, "sit_up", "Her pencil stops", "hovers_him"),
    (SHE, "lean_in", "pulls her chair in", "chair_in"),
    (SHE, "lean_in", "tilts her head", "tilts"),
    (HE, "lean_in", "towards the recorder", "to_tape"),
    (HE, "lean_in", "behind his ear", "ear"),
    (HE, "lean_in", "leans over", "leans_over"),
    (HE, "shift", "gets up by an inch", "inch_up"),
    (HE, "shift", "moves back in his chair", "backs"),
    (HE, "nod", "nods once", "nods_once"),
    (HE, "nod", "nods, once", "nods_once"),
    (HE, "nod", "at a counter", "nods_once"),
    (SHE, "nod", "twice, and looks at you", "nods_both"),
    (SHE, "nod", "waits a moment", "waits_nods"),
    (SHE, "smile", "coughs", "coughs"),
    (HE, "eat", "keeps his eyes on you", "eats_at_you"),
    (HE, "eat", "chews very quietly", "chews"),
    (HE, "eat", "finds a crumb", "one_crumb"),
    (HE, "whisper", "", "mutters"),
    (SHE, "whisper", "", "mutters"),
    (HE, "shrug", "to himself", "mutters_shrugs"),
    (HE, "shrug", "under the table", "under_table"),
    (HE, "push_away", "Somebody brings", "bowl_you"),
    // ---- hands
    (HE, "open_hands", "all the fingers spread", "five_up"),
    (HE, "open_hands", "out for the pencil", "reaches"),
    (HE, "open_hands", "puts out his hand to you", "to_you"),
    (HE, "open_hands", "in his empty hand", "weighs"),
    (SHE, "count", "spreads the fingers", "own_five"),
    (SHE, "count", "on the edge of the page", "sums"),
    (SHE, "count", "draws a line", "sums"),
    (HE, "count", "holds up ten fingers", "ten_two"),
    (HE, "count", "rubs his thumb", "inky"),
    (HE, "count", "under the edge of the table", "three_below"),
    (HE, "count", "walk along the edge", "walks"),
    (HE, "count", "winding movement", "winds"),
    (HE, "tap", "knocks on the table", "knocks"),
    (SHE, "touch_chin", "back of her wrist", "wrist"),
    (SHE, "warm_hands", "on her cup", "holds_cup"),
    (SHE, "drink", "put her cup down", "cup_down"),
    (HE, "slide", "breaks his piece", "breaks_bread"),
    (HE, "slide", "turns the bowl", "turns_bowl"),
    (HE, "slide", "lays his spoon", "spoon"),
    (HE, "slide", "two crumbs", "crumbs"),
    (HE, "slide", "a crust in front of you", "crust"),
    (SHE, "slide", "turns the plate", "plate"),
    (SHE, "slide", "moves the lamp", "lamp"),
    (SHE, "slide", "turns the page sideways", "squares_page"),
    (SHE, "slide", "writes one word", "hides_word"),
    // ---- her pencil
    (SHE, "freeze", "bread halfway", "bread_back"),
    (SHE, "freeze", "looks at the pencil", "regards"),
    (SHE, "freeze", "holds up the pencil", "regards"),
    (SHE, "freeze", "the point of her pencil breaks", "breaks"),
    (SHE, "freeze", "whether there's any more", "waits"),
    (SHE, "freeze", "listens to the stove", "listens"),
    (SHE, "freeze", "waits for it", "waits"),
    (SHE, "freeze", "her pencil", "hovers"),
    (SHE, "tap", "to her pencil", "regards"),
    (SHE, "tap", "has been tapping", "taps_stops"),
    (SHE, "tap", "to a clean page", "clean_page"),
    (SHE, "tap", "turns her cup", "turns_cup"),
    (SHE, "tap", "taps the page", "taps_page"),
    (SHE, "tape", "studies the wall", "tape_wall"),
    (SHE, "nod", "strikes out", "crosses"),
    (SHE, "note", "crosses something out", "crosses"),
    (SHE, "note", "rules a line under that", "rules"),
    (SHE, "note", "rules a line", "writes_rules"),
    (SHE, "note", "a small line in the margin", "margin"),
    (SHE, "note", "one line for him and one for you", "two_lines"),
    (SHE, "note", "question mark", "marks"),
    (SHE, "note", "capitals", "prints"),
    (SHE, "note", "writes it at the top", "prints"),
    (SHE, "note", "in brackets", "marks"),
    (SHE, "note", "and the time", "notes_time"),
    (SHE, "note", "prints a short name", "prints"),
    (SHE, "note", "numbers it", "numbers"),
    (SHE, "note", "makes it a", "mends"),
    (SHE, "note", "puts it right", "mends"),
    (SHE, "note", "presses harder", "presses"),
    (SHE, "note", "takes longer", "writes_long"),
    (SHE, "note", "what time it is", "notes_time"),
    (SHE, "note", "the time next to it", "notes_time"),
    (SHE, "note", "writes down the time", "notes_time"),
    (SHE, "note", "says nothing to that", "waits_writes"),
    (SHE, "note", "starts to answer you", "starts_writes"),
    (SHE, "note", "looks at your coat", "writes_coat"),
    (SHE, "note", "seems to please her", "writes_smiles"),
    (SHE, "smile", "she writes", "writes_smiles"),
    (SHE, "sigh", "she writes", "writes_sighs"),
    (SHE, "folder", "She finds the sheet", "finds"),
    (SHE, "folder", "writes", "files"),
    (SHE, "pencil_down", "top of a clean sheet", "clean_sheet"),
    (SHE, "reread", "finger under it", "finger_line"),
    (SHE, "reread", "counts down the side", "counts_down"),
    (SHE, "reread", "underlines", "underlines"),
];
/// What the same sentence says about the other one: after how many seconds, and what.
const ALSO: &[(Who, &str, f32, &str)] = &[
    (HE, "She is writing, and misses it", 0.0, "jots"),
    (HE, "She writes down that he nodded", 1.1, "jots"),
    (HE, "she turns round to see", 1.3, "turns_round"),
    (SHE, "and he looks at her", 0.3, "look_across"),
];

fn has(text: &str, part: &str) -> bool {
    text.to_lowercase().contains(&part.to_lowercase())
}
/// The word to play for a sentence of the page.
pub fn exactly(who: Who, does: &str, text: &str) -> Option<&'static str> {
    LIST.iter().find(|l| l.0 == who && l.1 == does && has(text, l.2)).map(|l| l.3)
}
pub fn also(who: Who, text: &str) -> Option<(f32, &'static str)> {
    ALSO.iter().find(|l| l.0 == who && has(text, l.1)).map(|l| (l.2, l.3))
}
/// Every inner word somebody may be asked for.
pub fn words(who: Who) -> Vec<&'static str> {
    let mut v: Vec<_> = LIST.iter().filter(|l| l.0 == who).map(|l| l.3).collect();
    v.extend(ALSO.iter().filter(|l| l.0 != who).map(|l| l.3));
    (v.sort(), v.dedup());
    v.retain(|w| !interp_sim::GESTURES.contains(w));
    v
}
/// The name by which a score is known.
pub fn name(word: &str) -> Option<&'static str> {
    LIST.iter().map(|l| l.3).chain(ALSO.iter().map(|l| l.3)).find(|w| *w == word)
}

// ---------------------------------------------------------------------- pieces

fn room_hold(by: By, at: [f32; 3], f: [f32; 3], b: [f32; 3], p: interp_stage::hand::HandPose) -> Hold {
    hold(On::Room, by, at, f, b, p)
}
/// The pass on your coat.
const COAT: At = At::Spot(vec3(0.0, 19.0, 165.0));
/// The bowl he has had his soup from.
fn bowl(s: &Scene) -> Vec3 {
    left(s.who, laid::BOWL)
}
/// Only eyes, one place after another, and the body that goes with them.
fn sees(len: f32, places: &[(f32, At, f32)], look: Look) -> Score {
    let mut c = Score::new(len);
    for (t, at, turn) in places {
        c = c.eyes(*t, *at, *turn);
    }
    c.eyes_free(len - 0.4).body(0.05, 0.4, look).body(len - 0.5, 0.5, Z)
}
/// Lips that try something without a sound: how open, from when, how often.
fn lips(mut c: Score, from: f32, words: usize, look: Look) -> Score {
    let jaw = [0.20, 0.10, 0.24, 0.14, 0.18];
    let wide = [0.2, -0.5, 0.3, -0.3, 0.1];
    for k in 0..words {
        let t = from + 0.3 * k as f32;
        c = c.body(t, 0.12, Look { jaw: jaw[k % 5], wide: wide[k % 5], ..look }).body(
            t + 0.15,
            0.12,
            Look { jaw: 0.02, press: 0.2, ..look },
        );
    }
    c
}
/// What a pencil does on a page.
#[derive(Clone, Copy)]
enum Ink {
    /// A word of so many strokes.
    Word(usize),
    /// So many capitals.
    Capitals(usize),
    /// A line as long as this, 1 being the whole width.
    Rule(f32),
    /// Back over the last word, slowly.
    Cross,
    /// Small, in the margin, and once more over it.
    Margin,
    /// A sheet nobody has written on.
    Clean,
    /// The pencil waits above the page.
    Wait(f32),
}
/// She writes. With when the last stroke is done. The pencil is in her hand.
fn writes(s: &Scene, ink: &[Ink], look: Look) -> (Score, f32) {
    let mut line = s.lines;
    let at = |l: f32, up: f32| {
        let q = left(s.who, room::pad_at(l)) + vec3(0.0, up, 0.0);
        on(On::Room, By::Pencil, q, WRITE[0], WRITE[1], PENCIL)
    };
    let down = Look {
        pitch: 13.0,
        roll: -3.0,
        neck: [6.0, 0.0],
        lean: [3.0, 0.0],
        lid: [-0.16; 2],
        frown: 0.18,
        press: 0.35,
        shoulder: [1.0, 0.0],
        ..Z
    };
    let mut c = Score::new(0.0).eyes(0.0, At::Paper, 0.55).body(0.0, 0.42, down.plus(&look, 1.0));
    c = c.hand(FAR, 0.05, 0.33, at(line, 0.6));
    let (mut t, mut from) = (0.42, 0.42);
    let mut slides = vec![];
    for (n, k) in ink.iter().enumerate() {
        match *k {
            Ink::Word(strokes) => {
                for k in 0..strokes {
                    line += 0.045;
                    c = c.hand_by(FAR, t, 0.08, at(line, if k % 2 == 0 { 0.0 } else { 0.35 }), Pace::Even);
                    t += 0.085;
                }
                line += 0.02;
                c = c.hand_by(FAR, t, 0.12, at(line, 1.1), Pace::Soft);
                t += 0.17;
            }
            Ink::Capitals(letters) => {
                for _ in 0..letters {
                    line += 0.035;
                    c = c.hand_by(FAR, t, 0.1, at(line, 1.9), Pace::Soft);
                    c = c.hand_by(FAR, t + 0.11, 0.14, at(line + 0.02, 0.0), Pace::Fall);
                    line += 0.035;
                    t += 0.31;
                }
            }
            Ink::Rule(wide) => {
                line = line.floor() + 1.0;
                c = c.hand(FAR, t, 0.28, at(line, 0.5)).hand_by(FAR, t + 0.29, 0.09, at(line, 0.0), Pace::Fall);
                line += 0.88 * wide;
                c = c.hand_by(FAR, t + 0.4, 0.25 + 0.4 * wide, at(line, 0.0), Pace::Even);
                t += 0.72 + 0.4 * wide;
            }
            Ink::Cross => {
                let a = (line - 0.42).max(line.floor());
                c = c.hand(FAR, t, 0.25, at(a, 0.4));
                t += 0.28;
                for k in 0..3 {
                    let (x, y) = if k % 2 == 0 { (a + 0.42, 0.0) } else { (a, 0.0) };
                    c = c.hand_by(FAR, t, 0.33, at(x, y), Pace::Even);
                    t += 0.36;
                }
            }
            Ink::Margin => {
                let a = line.floor();
                c = c.hand(FAR, t, 0.25, at(a, 0.8));
                t += 0.27;
                for _ in 0..2 {
                    c = c.hand_by(FAR, t, 0.12, at(a, 0.0), Pace::Fall);
                    c = c.hand_by(FAR, t + 0.14, 0.3, at(a + 0.17, 0.0), Pace::Even);
                    c = c.hand_by(FAR, t + 0.46, 0.2, at(a, 1.0), Pace::Soft);
                    t += 0.68;
                }
            }
            Ink::Clean => {
                // The other hand turns the sheet over while the pencil waits.
                line = (line / room::PAD_LINES as f32).floor() * room::PAD_LINES as f32 + room::PAD_LINES as f32;
                let q = room::pad();
                let corner = |x: f32, y: f32| left(s.who, q.transform_point3(vec3(x, y, 4.8)));
                let h =
                    |p: Vec3, up: f32| on(On::Room, By::Pinch, p, [0.90, 0.10 + up, -0.25], [-0.05, 0.90, 0.35], PINCH);
                c = c
                    .hand(FAR, t, 0.4, at(line, 3.5).moved([1.0, 1.0, -4.0]))
                    .hand(NEAR, t - 0.37, 0.4, h(corner(7.4, 0.3), 0.0))
                    .hand_by(NEAR, t + 0.05, 0.3, h(corner(2.0, 7.5), 0.5), Pace::Soft)
                    .hand_by(NEAR, t + 0.35, 0.32, h(corner(-6.0, 3.0), 0.0), Pace::Fall)
                    .home(NEAR, t + 0.75, 0.45);
                slides.push((t + 0.05, Turn(Kind::Page, 1.0, 0.6)));
                t += 0.85;
                slides.push((t, Turn(Kind::Page, 0.0, 0.0)));
                c = c.hand(FAR, t, 0.25, at(line, 0.6));
                t += 0.27;
                from = t;
            }
            Ink::Wait(long) => {
                c = c.hand(FAR, t, 0.2, at(line, 2.2));
                t += long;
                c = c.hand(FAR, t - 0.25, 0.22, at(line, 0.5));
                if n == 0 {
                    from = t;
                }
            }
        }
    }
    c = c.hand_by(FAR, t, 0.08, at(line, 0.0), Pace::Fall);
    c.things.extend(slides);
    c.things.push((0.0, Turn(Kind::Pencil, line, 0.0)));
    c.things.sort_by(|a, b| a.0.total_cmp(&b.0));
    c.ink = (from, (t - from).max(0.1));
    c.len = t + 0.2;
    (c, t + 0.2)
}
/// The pencil stays where it is while the eyes come up.
fn looks_up(s: &Scene, c: Score, t: f32, look: Look) -> Score {
    let mut c = c.eyes_free(t).body(t, 0.45, Look { pitch: 3.0, ..look });
    // Up from wherever the last stroke was.
    if let Some(h) = c.hands[FAR].last().and_then(|h| h.to) {
        c = c.hand(FAR, t + 0.1, 0.35, h.moved([0.0, 3.0, 0.0]));
    }
    let mut c = c.body(t + 1.0, 0.5, Z).home(FAR, t + 0.9, 0.5);
    c.len = t + 1.5;
    with_pencil(s, c)
}
fn with_pencil(s: &Scene, c: Score) -> Score {
    if s.pencil { c } else { c.after(0.75, take_pencil(s)) }
}
/// One after the other. The first one's last cue has to be over by then.
fn then(first: Score, t: f32, next: Score) -> Score {
    let ink = first.ink;
    let mut c = next.after(t, first);
    if ink.1 > 0.0 {
        c.ink = ink;
    }
    c
}
/// Something as it is for this one, or the plain word.
fn plain(word: &str, s: &Scene) -> Score {
    gesture(word, s).unwrap_or_default()
}

/// The score of an inner word.
pub fn score(word: &str, s: &Scene) -> Option<Score> {
    make(word, s).map(Score::sorted)
}
fn make(word: &str, s: &Scene) -> Option<Score> {
    let f = face(s.who);
    use Ink::*;
    let clock = At::Spot(left(s.who, room::CLOCK));
    let his_hands = At::Spot(left(s.who, vec3(-27.0, 5.0, 12.0)));
    let her_pencil = At::Spot(left(s.who, vec3(21.0, 5.0, 8.0)));
    let page = |l: f32, up: f32| {
        let q = left(s.who, room::pad_at(l)) + vec3(0.0, up, 0.0);
        on(On::Room, By::Pencil, q, WRITE[0], WRITE[1], PENCIL)
    };
    let bright = Look { brow_out: [0.5; 2], lid: [0.12; 2], ..Z };
    Some(match word {
        // ------------------------------------------------------------------ eyes
        // The clock hangs behind her. She has to turn for it, and that is what is seen.
        "clock" => sees(
            2.5,
            &[(0.0, clock, 0.9), (1.55, At::You, 0.6)],
            Look { twist: -26.0, pitch: -7.0, neck: [-3.0, 3.0], shoulder: [1.0, 2.0], ..bright },
        )
        .body(1.4, 0.45, Look { press: 0.4, ..Z }),
        "clock_you_clock" => {
            let round = Look { twist: -26.0, pitch: -7.0, neck: [-3.0, 3.0], ..bright };
            sees(3.5, &[(0.0, clock, 0.9), (1.05, At::You, 0.8), (1.95, clock, 0.9)], round)
                .body(1.0, 0.4, Look { press: 0.4, ..Z })
                .body(1.9, 0.4, round)
        }
        "you_clock_you" => {
            let round = Look { twist: -26.0, pitch: -7.0, neck: [-3.0, 3.0], ..bright };
            sees(3.3, &[(0.0, At::You, 0.8), (0.75, clock, 0.9), (1.8, At::You, 0.9)], bright)
                .body(0.7, 0.4, round)
                .body(1.75, 0.4, Look { press: 0.4, frown: 0.2, ..Z })
        }
        "shoes_off" => {
            let clock_look = Look { twist: -26.0, pitch: -7.0, neck: [-3.0, 3.0], ..bright };
            let dip = |k: f32| Look {
                lean: [4.0, 5.0 * k],
                shoulder: [2.0 - 3.0 * k, 2.0 + 3.0 * k],
                pitch: 6.0,
                neck: [3.0, -3.0 * k],
                press: 0.4,
                ..Z
            };
            Score::new(3.1)
                .eyes(0.0, clock, 0.9)
                .eyes_free(1.0)
                .body(0.0, 0.35, clock_look)
                .body(0.62, 0.2, dip(1.0).plus(&clock_look, 0.5))
                .body(1.0, 0.3, Look { lean: [2.0, 0.0], ..Z })
                .body(1.75, 0.2, dip(-1.0))
                .body(2.0, 0.3, Look { breath: -0.6, lid: [-0.35; 2], corner: [0.2; 2], shoulder: [-2.0; 2], ..Z })
                .body(2.6, 0.5, Z)
        }
        "chair_you" => sees(
            2.2,
            &[(0.0, At::Spot(left(s.who, vec3(-36.0, -10.0, 10.0))), 0.7), (1.0, At::You, 0.7)],
            Look { pitch: 4.0, brow_out: [0.3, 0.7], ..Z },
        )
        .body(1.0, 0.35, Look { roll: 5.0, press: 0.5, corner: [0.1; 2], brow_out: [0.4; 2], ..Z }),
        "chair" => sees(
            2.2,
            &[(0.0, At::Spot(left(s.who, vec3(-36.0, -10.0, 10.0))), 0.75)],
            Look { pitch: 5.0, neck: [4.0, 0.0], brow_out: [0.3, 0.7], ..Z },
        ),
        "pass_page" => sees(
            2.6,
            &[(0.0, COAT, 0.9), (1.25, At::Paper, 0.6)],
            Look { pitch: 3.0, neck: [4.0, 0.0], lid: [-0.15; 2], press: 0.4, ..Z },
        ),
        "thanks" => sees(2.6, &[(0.0, At::Other, 0.95), (1.1, At::Paper, 0.5)], Look { corner: [0.25; 2], ..bright })
            .body(0.35, 0.2, Look { pitch: 10.0, neck: [4.0, 0.0], ..Z })
            .body(0.6, 0.3, Look { pitch: 0.0, corner: [0.25; 2], ..Z })
            .body(1.2, 0.35, Look { pitch: 5.0, frown: 0.35, press: 0.4, ..Z }),
        // Up to the lamp with it, and down to you with the answer.
        "considers" => sees(
            2.9,
            &[(0.0, At::Spot(vec3(4.0, 62.0, 40.0)), 0.5), (1.5, At::You, 0.8)],
            Look { roll: 9.0, neck: [-2.0, 3.0], lean: [-4.0, 1.0], pout: 0.6, press: 0.3, brow_out: [0.2, 0.7], ..Z },
        )
        .body(1.5, 0.35, Look { roll: 2.0, lean: [-2.0, 0.0], ..Z }),
        "pass_long" => sees(
            3.0,
            &[(0.0, COAT, 0.95)],
            Look { neck: [5.0, 0.0], lean: [3.0, 0.0], lid: [-0.22; 2], lower: [-0.15; 2], frown: 0.35, ..Z },
        ),
        "pass" => sees(1.0, &[(0.0, COAT, 0.2)], Look { lid: [0.25; 2], brow_in: [0.4; 2], ..Z }),
        "pass_smile" => sees(
            2.4,
            &[(0.0, COAT, 0.7)],
            Look { lid: [-0.1; 2], corner: [0.75, 0.9], cheek: 0.6, press: 0.7, brow_out: [0.5; 2], ..Z },
        )
        .body(0.7, 0.12, Look { corner: [0.9; 2], cheek: 0.7, press: 0.9, shoulder: [3.5; 2], pitch: 5.0, ..Z })
        .body(0.9, 0.3, Look { corner: [0.6; 2], cheek: 0.5, press: 0.8, ..Z }),
        "envelope" => sees(
            1.3,
            &[(0.0, At::Paper, 0.35), (0.42, At::Nowhere, 0.5)],
            Look { lid: [0.3; 2], brow_in: [0.4; 2], press: 0.5, ..Z },
        ),
        "your_cuffs" => sees(
            2.4,
            &[(0.0, At::Spot(left(s.who, vec3(8.0, 2.0, 140.0))), 0.9), (1.3, At::You, 0.9)],
            Look { neck: [4.0, 0.0], pitch: 5.0, brow_out: [0.2, 0.7], press: 0.5, ..Z },
        )
        .body(1.3, 0.35, Look { press: 0.5, lid: [-0.1; 2], ..Z }),
        // Nothing to see where the stove is. The ear goes there and the eyes stay behind.
        "listens" => sees(
            3.6,
            &[(0.0, At::Nowhere, 0.55)],
            Look { roll: -13.0, twist: -14.0, neck: [-4.0, 3.0], lid: [-0.35; 2], brow_out: [0.6; 2], press: 0.4, ..Z },
        )
        .still(0.6, 3.0),
        "paper_other" => sees(
            3.0,
            &[(0.0, At::Paper, 0.75), (1.3, At::Other, 0.95)],
            Look { neck: [6.0, 0.0], lean: [5.0, 1.0], pitch: 5.0, lid: [-0.1; 2], frown: 0.35, ..Z },
        )
        .body(1.3, 0.35, Look { neck: [2.0, 0.0], brow_out: [0.2, 0.9], press: 0.6, twist: 8.0, ..Z }),
        "paper_you" => sees(
            3.0,
            &[(0.0, At::Paper, 0.75), (1.3, At::You, 0.95)],
            Look { neck: [7.0, 0.0], lean: [7.0, 1.0], pitch: 6.0, lid: [-0.1; 2], frown: 0.35, ..Z },
        )
        .body(1.3, 0.35, Look { neck: [1.0, 0.0], brow_out: [0.8; 2], brow_in: [0.5; 2], lid: [0.15; 2], ..Z }),
        "bowl_door" => sees(
            3.6,
            &[(0.0, At::Spot(bowl(s)), 0.9), (1.3, At::Spot(vec3(-130.0, 14.0, 34.0)), 1.0)],
            Look { pitch: 7.0, neck: [10.0, 0.0], lean: [8.0, 1.0], brow_out: [0.4; 2], ..Z },
        )
        .body(
            1.25,
            0.5,
            Look { twist: -30.0, neck: [-2.0, -4.0], lean: [-3.0, -3.0], frown: 0.3, press: 0.4, ..Z },
        ),
        "at_lamp" => sees(
            3.2,
            &[(0.0, At::Spot(left(s.who, room::LAMP)), 0.9)],
            Look { pitch: -9.0, neck: [-3.0, 0.0], twist: 6.0, brow_out: [0.7; 2], lid: [-0.05; 2], pout: 0.35, ..Z },
        ),
        "her_you" => sees(
            2.6,
            &[(0.0, At::Other, 0.95), (0.85, At::You, 0.95)],
            Look { neck: [3.0, 0.0], brow_out: [0.6; 2], brow_in: [0.4; 2], lid: [0.15; 2], ..Z },
        ),
        "room_round" => {
            let at = |x: f32, y: f32, z: f32| At::Spot(vec3(x, y, z));
            sees(
                3.6,
                &[
                    (0.0, at(-40.0, 60.0, 90.0), 0.85),
                    (0.95, at(5.0, 75.0, -40.0), 0.9),
                    (1.9, at(80.0, 30.0, -60.0), 0.9),
                ],
                Look { neck: [-3.0, 0.0], lean: [-3.0, 0.0], ..bright },
            )
        }
        // The door is behind him. He turns as far as he can on a chair, and by your side, or there is no face left.
        "door" => sees(
            2.9,
            &[(0.0, At::Spot(vec3(-130.0, 14.0, 34.0)), 1.0)],
            Look { twist: -30.0, neck: [-2.0, -4.0], lean: [-3.0, -3.0], frown: 0.5, lid: [-0.12; 2], press: 0.4, ..Z },
        ),
        "bed" => sees(
            2.9,
            &[(0.0, At::Spot(vec3(-40.0, 0.0, -100.0)), 0.9), (1.6, At::Nowhere, 0.5)],
            Look { twist: 18.0, neck: [0.0, 5.0], roll: 10.0, brow_out: [0.5; 2], pout: 0.4, ..Z },
        ),
        "mouth_shut" => {
            let l = Look { neck: [3.0, 0.0], brow_out: [0.8; 2], brow_in: [0.6; 2], lid: [0.3; 2], ..Z };
            sees(2.6, &[(0.0, At::Past, 0.7)], l).body(0.1, 0.3, Look { jaw: 0.42, breath: 0.8, ..l }).body(
                1.05,
                0.15,
                Look { jaw: 0.0, press: 0.9, corner: [-0.4; 2], lean: [-3.0, 0.0], ..l },
            )
        }
        "looks_over" => sees(
            3.4,
            &[(0.0, At::Other, 0.95), (0.8, his_hands, 0.7), (1.7, At::Other, 0.95)],
            Look { lean: [-7.0, 0.0], neck: [-4.0, 0.0], twist: 10.0, pitch: -5.0, lid: [-0.25; 2], press: 0.4, ..Z },
        ),
        "cuffs" => sees(
            2.6,
            &[(0.0, his_hands, 0.85)],
            Look { lean: [7.0, 0.0], neck: [6.0, 0.0], twist: 8.0, lid: [-0.1; 2], frown: 0.35, ..Z },
        ),
        "collar" => sees(
            2.6,
            &[(0.0, At::Spot(left(s.who, vec3(-30.0, 18.0, 4.0))), 0.95)],
            Look { neck: [4.0, 0.0], twist: 9.0, roll: 8.0, brow_out: [0.2, 0.8], press: 0.5, ..Z },
        ),
        "waits" => sees(
            3.2,
            &[(0.0, At::Other, 0.9)],
            Look { neck: [-3.0, 0.0], lean: [-3.0, 0.0], roll: 6.0, brow_out: [0.8; 2], press: 0.5, ..Z },
        )
        .still(0.5, 2.6),
        "awaits" => {
            // The pencil off the page, the face up and turned to you, brows as well: whatever you like, whenever you like.
            let l = Look {
                neck: [-4.0, 0.0],
                pitch: -4.0,
                roll: 7.0,
                lean: [5.0, 0.0],
                brow_out: [0.9; 2],
                brow_in: [0.5; 2],
                lid: [0.15; 2],
                press: 0.3,
                ..Z
            };
            let c = sees(3.6, &[(0.0, At::Paper, 0.5), (0.35, At::You, 0.98)], l).still(0.9, 2.8);
            if s.pencil { c.hand(FAR, 0.3, 0.35, page(s.lines, 4.2)).holds(3.0).home(FAR, 3.05, 0.45) } else { c }
        }
        "over_glasses" => sees(
            3.0,
            &[(0.0, At::Paper, 0.5), (0.5, At::Other, 0.75)],
            Look { pitch: 15.0, neck: [6.0, 0.0], lean: [3.0, 0.0], lid: [0.35; 2], brow_out: [0.9; 2], ..Z },
        ),
        "looks_up" => sees(3.0, &[(0.0, At::Paper, 0.6), (0.5, At::Other, 0.95)], Look { pitch: 8.0, ..Z }).body_by(
            0.5,
            0.3,
            Look { pitch: -3.0, neck: [-6.0, 0.0], twist: 9.0, ..bright },
            Pace::Quick,
        ),
        "mouths" => sees(
            2.9,
            &[(0.0, At::Mouth, 0.9), (0.85, At::Other, 0.95), (1.75, At::Mouth, 0.9)],
            Look { neck: [6.0, 0.0], lean: [4.0, 0.0], lid: [-0.3; 2], lower: [-0.2; 2], frown: 0.45, ..Z },
        ),
        "her_mouth" => sees(
            3.4,
            &[(0.0, At::Other, 0.9)],
            Look { neck: [9.0, 0.0], lean: [7.0, 0.0], roll: 7.0, lid: [-0.3; 2], lower: [-0.25; 2], frown: 0.55, ..Z },
        ),
        "hands_you" => {
            let l = Look { neck: [3.0, 0.0], pitch: 4.0, brow_out: [0.7; 2], ..Z };
            then(sees(9.0, &[(0.0, At::Tape, 0.7)], l), 1.1, plain("stare", s))
        }
        "pencil" => sees(
            2.7,
            &[(0.0, her_pencil, 0.85)],
            Look { neck: [7.0, 0.0], lean: [5.0, 0.0], twist: 8.0, lid: [-0.2; 2], frown: 0.4, press: 0.4, ..Z },
        ),
        "pencil_you" => sees(
            2.7,
            &[(0.0, her_pencil, 0.85), (1.15, At::You, 0.9)],
            Look { neck: [4.0, 0.0], lean: [2.0, 0.0], brow_out: [0.5; 2], brow_in: [0.3; 2], ..Z },
        ),
        "bowl" => sees(
            3.0,
            &[(0.0, At::Spot(bowl(s)), 0.9)],
            Look { pitch: 7.0, neck: [12.0, 0.0], lean: [10.0, 1.0], brow_out: [0.4; 2], pout: 0.3, ..Z },
        ),
        "bowl_you" => sees(
            2.9,
            &[(0.0, At::Spot(bowl(s)), 0.9), (1.3, At::You, 0.9)],
            Look { pitch: 6.0, neck: [6.0, 0.0], lean: [4.0, 1.0], brow_out: [0.7; 2], lid: [0.15; 2], ..Z },
        )
        .body(1.3, 0.35, Look { brow_out: [0.7; 2], brow_in: [0.5; 2], lean: [-2.0, 0.0], ..Z }),
        "tells_bowl" => {
            let l = Look { pitch: 7.0, neck: [11.0, 0.0], lean: [9.0, 1.0], shoulder: [2.0; 2], ..Z };
            lips(sees(4.2, &[(0.0, At::Spot(bowl(s)), 0.9)], l), 0.6, 9, l).body(3.6, 0.55, Z)
        }
        "under_table" => Score::new(3.2)
            .eyes(0.0, At::Spot(vec3(-20.0, -34.0, 12.0)), 0.9)
            .body(
                0.0,
                0.55,
                Look { pitch: 14.0, roll: 15.0, neck: [12.0, -7.0], lean: [13.0, -8.0], shoulder: [2.0, -4.0], ..Z },
            )
            .hand(NEAR, 0.0, 0.45, lay(s, NEAR, -44.0, 13.0, 4.0, FLAT))
            .home(NEAR, 1.9, 0.5)
            .eyes(1.75, At::Other, 0.8)
            .body(1.75, 0.6, Look { corner: [0.6, 0.8], cheek: 0.5, brow_out: [0.6; 2], roll: 4.0, ..Z })
            .eyes_free(2.7)
            .body(2.7, 0.5, Z),
        "blows" => {
            let l = Look { pitch: 13.0, neck: [12.0, 0.0], lean: [10.0, 0.0], shoulder: [2.0; 2], ..Z };
            let out = |y: f32| Look { yaw: y, wide: -1.0, pout: 0.9, jaw: 0.13, cheek: 0.35, breath: -0.4, ..l };
            Score::new(3.6)
                .eyes(0.0, At::Paper, 0.6)
                .body(0.0, 0.45, Look { breath: 0.9, ..l })
                .body(0.62, 0.15, out(-9.0))
                .body(0.8, 0.55, out(9.0))
                .body(1.5, 0.3, Look { breath: 0.8, ..l })
                .body(1.9, 0.15, out(6.0))
                .body(2.1, 0.5, out(-6.0))
                .eyes_free(2.9)
                .body(2.85, 0.6, Z)
        }
        // ------------------------------------------------------------------ body
        "feels_arms" => {
            // Up straight, and both hands down beside him, back and forth over nothing.
            let at = |side: usize, z: f32| {
                let k = if side == FAR { 1.0 } else { -1.0 };
                hold(On::Seat, By::Wrist, [19.5 * k, 3.5, z], [0.10 * k, -0.72, 0.68], [0.30 * k, 0.66, 0.68], FLAT)
            };
            let up = Look { neck: [-9.0, 0.0], lean: [-7.0, 0.0], shoulder: [2.0; 2], ..bright };
            let mut c = Score::new(3.9)
                .body_by(0.0, 0.4, up, Pace::Quick)
                .both(0.15, 0.5, at(FAR, 9.0), at(NEAR, 9.0))
                .eyes(0.45, At::Spot(vec3(-34.0, -8.0, 34.0)), 0.5);
            for k in 0..3 {
                let (t, z) = (0.75 + 0.42 * k as f32, if k % 2 == 0 { 2.5 } else { 11.0 });
                c = c.both(t, 0.36, at(FAR, z), at(NEAR, z)).body(
                    t,
                    0.36,
                    Look {
                        shoulder: [1.0, -2.0],
                        lean: [-5.0, if k % 2 == 0 { -3.0 } else { -1.0 }],
                        pitch: 4.0,
                        frown: 0.3,
                        brow_in: [0.4; 2],
                        neck: [-6.0, 0.0],
                        ..Z
                    },
                );
            }
            c.eyes(2.1, At::You, 0.5)
                .body(2.1, 0.35, Look { neck: [-6.0, 0.0], lean: [-5.0, 0.0], brow_in: [0.6; 2], press: 0.5, ..Z })
                .both_home(2.55, 0.6)
                .eyes_free(3.2)
                .body(3.1, 0.6, Z)
        }
        "portrait" => {
            let l = Look {
                neck: [-10.0, 0.0],
                lean: [-8.0, 0.0],
                pitch: -3.0,
                shoulder: [2.0; 2],
                breath: 0.8,
                press: 0.4,
                brow_out: [0.5; 2],
                lid: [0.2; 2],
                ..Z
            };
            Score::new(3.6)
                .eyes(0.0, At::You, 1.0)
                .body_by(0.0, 0.4, l, Pace::Quick)
                .hand(NEAR, 0.1, 0.4, lay(s, NEAR, -40.0, 14.0, 4.0, FLAT))
                .still(0.6, 2.7)
                .home(NEAR, 2.85, 0.5)
                .eyes_free(3.0)
                .body(2.8, 0.7, Z)
        }
        "sits_her_you" => {
            plain("sit_up", s).eyes(0.0, At::Other, 0.95).eyes(1.0, At::You, 0.95).eyes_free(2.6).lasting(2.8)
        }
        "chair_in" => {
            let pull = |x: f32, up: f32| Look { lean: [x, 0.0], shoulder: [up; 2], pitch: 3.0, press: 0.6, ..Z };
            Score::new(2.6)
                .hand(FAR, 0.0, 0.2, lay(s, FAR, -29.0, 0.0, 4.0, FLAT))
                .hand(NEAR, 0.0, 0.2, lay(s, NEAR, -45.0, 12.0, 4.0, FLAT))
                .body(0.0, 0.14, pull(11.0, 5.0))
                .body(0.2, 0.3, pull(2.0, 1.0))
                .body(0.68, 0.17, pull(13.0, 6.0))
                .body(0.9, 0.35, pull(3.0, 0.0))
                .body(1.4, 0.4, Look { lean: [2.0, 0.0], breath: -0.4, ..Z })
                .both_home(1.4, 0.5)
                .body(2.0, 0.5, Z)
                .pencilled(s)
        }
        "tilts" => sees(
            3.2,
            &[(0.0, At::You, 0.95)],
            Look { roll: 17.0, neck: [4.0, 6.0], lean: [4.0, 3.0], frown: 0.4, lid: [-0.15; 2], press: 0.3, ..Z },
        ),
        "to_tape" => {
            let l = Look { lean: [14.0, 5.0], neck: [5.0, 3.0], twist: 6.0, pitch: -9.0, brow_out: [0.7; 2], ..Z };
            let say = |c: Score, t: f32| {
                c.body(t, 0.12, Look { jaw: 0.42, ..l })
                    .body(t + 0.17, 0.1, Look { jaw: 0.08, wide: -0.6, ..l })
                    .body(t + 0.3, 0.12, Look { jaw: 0.30, wide: 0.4, ..l })
                    .body(t + 0.48, 0.12, l)
            };
            let c = Score::new(3.6).eyes(0.0, At::Tape, 0.55).body(0.0, 0.5, l);
            say(say(c, 0.75), 1.55).eyes(2.3, At::You, 0.6).eyes_free(3.0).body(2.6, 0.7, Z)
        }
        "leans_over" => {
            // Up and over, as far as the board lets him.
            let l = Look { lean: [17.0, 2.0], neck: [12.0, 0.0], twist: 14.0, shoulder: [5.0, 6.0], pitch: 3.0, ..Z };
            Score::new(3.7)
                .eyes(0.0, At::Spot(vec3(22.0, 0.0, 10.0)), 0.9)
                .body(0.0, 0.6, l)
                .hand(NEAR, 0.0, 0.5, lay(s, NEAR, -30.0, 16.0, 4.0, FLAT))
                .body(1.3, 0.4, Look { roll: 8.0, frown: 0.4, lid: [-0.15; 2], ..l })
                .eyes(2.2, At::You, 0.6)
                .home(NEAR, 2.7, 0.5)
                .eyes_free(3.0)
                .body(2.7, 0.75, Z)
        }
        "ear" => {
            let at = |d: f32| {
                on(On::Head, By::Palm, vec3(-8.6, -2.6, -2.2 + d), [0.18, 0.92, -0.34], [-0.62, 0.10, -0.78], CUP)
            };
            let l = Look { lean: [8.0, 0.0], neck: [6.0, 0.0], roll: -8.0, yaw: 8.0, ..bright };
            Score::new(4.0)
                .eyes(0.0, At::You, 0.35)
                .hand(NEAR, 0.0, 0.5, at(0.0))
                .body(0.1, 0.5, Look { frown: 0.3, ..l })
                .hand(NEAR, 1.1, 0.25, at(1.0))
                .eyes_free(2.8)
                .holds(3.0)
                .home(NEAR, 3.1, 0.5)
                .body(3.1, 0.7, Z)
        }
        "inch_up" => {
            let up = Look { lean: [13.0, 0.0], neck: [-7.0, 0.0], shoulder: [6.0, 6.0], press: 0.4, ..bright };
            Score::new(2.5)
                .both(0.0, 0.3, lay(s, FAR, -28.0, 0.0, 4.0, FLAT), lay(s, NEAR, -44.0, 13.0, 4.0, FLAT))
                .body(0.15, 0.4, up)
                .eyes(0.2, At::Other, 0.7)
                .body(1.0, 0.45, Look { lean: [-4.0, 0.0], shoulder: [-2.0; 2], breath: -0.6, pitch: 4.0, ..Z })
                .both_home(1.45, 0.5)
                .eyes_free(1.7)
                .body(1.8, 0.6, Z)
        }
        "backs" => {
            let l = Look { lean: [-15.0, 0.0], neck: [-5.0, 0.0], shoulder: [3.0; 2], pitch: 2.0, lid: [0.2; 2], ..Z };
            Score::new(3.2)
                .eyes(0.0, At::Other, 0.8)
                .body(0.0, 0.3, Look { lean: [-7.0, 2.0], shoulder: [4.0, 2.0], ..Z })
                .both(0.05, 0.6, lay(s, FAR, -32.0, 1.0, 4.0, RELAX), lay(s, NEAR, -48.0, 10.0, 4.0, RELAX))
                .body(0.45, 0.4, l)
                .both_home(2.4, 0.6)
                .eyes_free(2.5)
                .body(2.4, 0.7, Z)
        }
        "nods_once" => Score::new(1.8)
            .eyes(0.0, At::Hands, 0.5)
            .body(0.0, 0.2, Look { pitch: -5.0, neck: [-2.0, 0.0], press: 0.3, ..Z })
            .body(0.24, 0.22, Look { pitch: 20.0, neck: [8.0, 0.0], lid: [-0.4; 2], press: 0.5, ..Z })
            .body(0.75, 0.35, Look { pitch: 1.0, press: 0.4, ..Z })
            .eyes_free(1.1)
            .body(1.4, 0.4, Z),
        // Down to him, up to you, and the same again: it is you it is for.
        "nods_both" => {
            let dip = Look { pitch: 15.0, neck: [6.0, 0.0], lid: [-0.35; 2], press: 0.4, ..Z };
            let up = Look { pitch: -2.0, brow_out: [0.3, 0.7], press: 0.4, ..Z };
            Score::new(3.0)
                .eyes(0.0, At::Other, 0.9)
                .body(0.1, 0.2, dip)
                .body(0.45, 0.25, up)
                .eyes(0.6, At::You, 0.8)
                .eyes(1.15, At::Other, 0.9)
                .body(1.3, 0.2, dip)
                .body(1.65, 0.25, up)
                .eyes(1.8, At::You, 0.8)
                .eyes_free(2.6)
                .body(2.5, 0.45, Z)
        }
        "waits_nods" => {
            let l = Look { press: 0.4, lid: [-0.1; 2], ..Z };
            then(sees(9.0, &[(0.0, At::You, 0.9)], l), 1.2, plain("nod", s)).eyes_free(2.6)
        }
        "turns_round" => sees(
            2.6,
            &[(0.0, At::Spot(left(s.who, vec3(80.0, 45.0, -30.0))), 0.95)],
            Look { twist: -48.0, neck: [-2.0, 0.0], lean: [0.0, 2.0], brow_in: [0.4; 2], ..bright },
        ),
        "coughs" => {
            let fist = |d: f32| {
                on(
                    On::Head,
                    By::Knuckles,
                    f.mouth + vec3(-1.6, -1.6 - d, 4.6 + d),
                    [0.62, 0.62, -0.48],
                    [-0.45, 0.28, 0.85],
                    FIST,
                )
            };
            let hack = |k: f32| Look {
                pitch: 9.0 * k,
                neck: [6.0 * k, 0.0],
                shoulder: [5.0 * k; 2],
                lid: [-0.9 * k; 2],
                frown: 0.4,
                ..Z
            };
            Score::new(2.7)
                .veiled()
                .body(0.0, 0.25, Look { corner: [0.9; 2], cheek: 0.7, brow_out: [0.5; 2], press: 0.4, ..Z })
                .hand(NEAR, 0.08, 0.4, fist(0.0))
                .body_by(0.48, 0.1, hack(1.0), Pace::Quick)
                .body(0.62, 0.17, hack(0.3))
                .body_by(0.85, 0.1, hack(0.9), Pace::Quick)
                .body(1.0, 0.35, hack(0.2))
                .home(NEAR, 1.5, 0.5)
                .body(1.6, 0.4, Look { press: 0.6, corner: [0.2; 2], ..Z })
                .body(2.2, 0.45, Z)
        }
        "chews" => {
            let l = |jaw: f32, wide: f32| Look {
                jaw,
                wide,
                press: 0.8,
                cheek: 0.7,
                pitch: 5.0,
                neck: [3.0, 0.0],
                lid: [-0.1; 2],
                ..Z
            };
            // Two fingers push the last of it in and stay there, and that is how one sees from across the room that this
            // is somebody who eats and not somebody who listens.
            let bite = |d: f32| {
                on(
                    On::Head,
                    By::Pinch,
                    f.mouth + vec3(-d, -0.6 - d * 1.6, 2.4 + d * 3.0),
                    [0.42, 0.82, -0.32],
                    [-0.72, 0.22, 0.62],
                    PINCH,
                )
            };
            let mut c = Score::new(4.2)
                .veiled()
                .eyes(0.0, At::You, 0.6)
                .eyes(1.6, At::Hands, 0.6)
                .hand(NEAR, 0.0, 0.42, bite(0.4))
                .hand(NEAR, 0.75, 0.25, bite(1.6))
                .hand(NEAR, 1.7, 0.3, bite(0.6))
                .home(NEAR, 2.6, 0.55)
                .body(0.0, 0.17, Look { press: 1.0, lid: [0.2; 2], ..Z });
            for k in 0..7 {
                let t = 0.45 + 0.45 * k as f32;
                c = c.body(t, 0.2, l(0.10, -0.25)).body(t + 0.22, 0.2, l(0.0, 0.2));
            }
            c.eyes_free(3.6).body(3.7, 0.45, Z)
        }
        "one_crumb" => {
            let table = |x: f32, y: f32| {
                room_hold(By::Pinch, [x, 0.7 + y, 21.0], [0.86, -0.42, 0.10], [-0.25, 0.90, 0.30], PINCH)
            };
            let bite = |d: f32| {
                on(
                    On::Head,
                    By::Pinch,
                    f.mouth + vec3(-d, -0.6 - d * 1.6, 2.4 + d * 3.0),
                    [0.42, 0.82, -0.32],
                    [-0.72, 0.22, 0.62],
                    PINCH,
                )
            };
            let l = |jaw: f32, wide: f32| Look { jaw, wide, press: 0.6, cheek: 0.2, ..Z };
            let mut c = Score::new(5.4)
                .veiled()
                .eyes(0.0, At::Hands, 0.8)
                .body(0.0, 0.45, Look { pitch: 10.0, neck: [8.0, 0.0], lean: [6.0, 0.0], frown: 0.3, ..Z })
                .hand(NEAR, 0.0, 0.42, table(-25.0, 2.0))
                .hand_by(NEAR, 0.6, 0.2, table(-24.0, 0.0), Pace::Fall)
                .hand(NEAR, 1.2, 0.5, bite(1.4))
                .body(1.2, 0.45, Look { pitch: 2.0, neck: [4.0, 0.0], lean: [2.0, 0.0], jaw: 0.35, ..Z })
                .hand(NEAR, 1.8, 0.2, bite(0.0))
                .eyes(1.9, At::Nowhere, 0.6)
                .home(NEAR, 2.3, 0.55);
            for k in 0..5 {
                let t = 2.2 + 0.5 * k as f32;
                c = c.body(t, 0.2, l(0.10, -0.25)).body(t + 0.24, 0.2, l(0.0, 0.2));
            }
            c.eyes_free(4.7).body(4.8, 0.45, Z)
        }
        "crust" => {
            // Held out to you on his hand, until he has seen what you do about it.
            let side = NEAR;
            let below = below(s, side).with(GRIP);
            let at = |x: f32, y: f32, z: f32| {
                room_hold(By::Pinch, [x, 13.0 + y, z], [0.84, 0.24, 0.46], [0.18, -0.88, -0.38], OFFER)
            };
            Score::new(6.0)
                .away(3.4)
                .eyes(0.0, At::Hands, 0.5)
                .hand(side, 0.0, 0.33, edge(s, side))
                .hand(side, 0.34, 0.2, below)
                .thing(0.55, Bring(Kind::Bread, [0.0, -30.0, 0.0]))
                .thing(0.56, Take(Kind::Bread, side))
                .hand(side, 0.6, 0.2, edge(s, side).with(GRIP))
                .hand(side, 0.82, 0.35, at(-26.0, 6.0, 20.0))
                .hand(side, 1.2, 0.35, at(-17.0, 1.0, 24.0))
                .body(0.8, 0.5, Look { lean: [7.0, 3.0], neck: [3.0, 1.0], shoulder: [0.0, 3.0], ..bright })
                .eyes(1.4, At::You, 0.95)
                .eyes_free(3.2)
                .holds(3.3)
                .hand(side, 3.4, 0.45, edge(s, side).with(GRIP))
                .hand(side, 3.87, 0.2, below)
                .thing(4.1, Gone(Kind::Bread))
                .hand(side, 4.15, 0.2, edge(s, side))
                .home(side, 4.37, 0.5)
                .body(3.5, 0.7, Z)
        }
        "eats_at_you" => {
            let mut c = plain("eat", s);
            c.eyes = vec![(0.0, Some(crate::score::Gaze { at: At::You, turn: 0.85 })), (5.2, None)];
            c
        }
        "mutters" => {
            let at = s.pick(At::Nowhere, At::Paper);
            let l = Look { pitch: 2.0, frown: 0.35, roll: -5.0, neck: [2.0, 0.0], lid: [-0.12; 2], ..Z };
            lips(sees(3.4, &[(0.0, at, 0.6)], l), 0.5, 7, l).body(2.85, 0.5, Z)
        }
        "mutters_shrugs" => {
            let l = Look { pitch: 1.0, frown: 0.4, roll: -5.0, ..Z };
            then(lips(sees(9.0, &[(0.0, At::Nowhere, 0.6)], l), 0.35, 3, l), 1.45, plain("shrug", s)).eyes_free(2.6)
        }
        // ------------------------------------------------------------------ hands
        "five_up" => {
            // The hand between him and her, in the light and clear of his head: beside the ear it would mean that he
            // cannot hear. From your chair one sees the back of it, every finger for itself.
            let at = |y: f32| {
                room_hold(By::Wrist, [-13.5, 14.0 + y, 11.0], [0.06, 0.99, 0.05], [-0.35, 0.05, 0.93], count(5))
            };
            Score::new(3.3)
                .eyes(0.0, At::Other, 0.9)
                .hand(FAR, 0.0, 0.42, at(0.0))
                .body(0.0, 0.4, Look { neck: [-2.0, 0.0], shoulder: [3.0, 0.0], brow_in: [0.4; 2], ..bright })
                .hand(FAR, 1.0, 0.2, at(1.4))
                .hand(FAR, 1.35, 0.3, at(0.0))
                .home(FAR, 2.6, 0.5)
                .eyes_free(2.5)
                .body(2.6, 0.6, Z)
        }
        "own_five" => {
            let at = |y: f32| {
                room_hold(By::Wrist, [-38.0, 15.0 + y, 24.0], [0.12, 0.98, -0.08], [-0.15, 0.1, 0.98], count(5))
            };
            Score::new(3.3)
                .eyes(0.0, At::Hands, 0.9)
                .hand(NEAR, 0.0, 0.42, at(0.0).with(FIST))
                .body(0.0, 0.4, Look { neck: [-2.0, 0.0], shoulder: [0.0, 3.0], brow_in: [0.4; 2], ..bright })
                .hand(NEAR, 0.5, 0.25, at(0.6))
                .hand(NEAR, 1.35, 0.3, at(0.0))
                .home(NEAR, 2.6, 0.5)
                .eyes_free(2.5)
                .body(2.6, 0.6, Z)
        }
        "ten_two" => {
            // Both hands, and then one with two. The second time he is slower and nobody has looked the first time.
            let near =
                |n: usize| room_hold(By::Wrist, [-37.0, 21.0, 21.0], [0.12, 0.98, -0.08], [-0.50, 0.1, 0.86], count(n));
            let far = room_hold(By::Wrist, [-20.0, 18.0, 11.0], [0.10, 0.98, 0.05], [-0.35, 0.05, 0.93], count(5));
            Score::new(3.8)
                .eyes(0.0, At::Other, 0.95)
                .hand(NEAR, 0.0, 0.42, near(5))
                .hand(FAR, 0.08, 0.45, far)
                .body(0.0, 0.4, Look { neck: [-2.0, 0.0], shoulder: [3.0, 3.0], brow_in: [0.4; 2], ..bright })
                .home(FAR, 1.35, 0.5)
                .hand(NEAR, 1.4, 0.2, near(2).moved([0.0, -2.5, 0.0]))
                .hand(NEAR, 1.65, 0.2, near(2))
                .home(NEAR, 2.9, 0.5)
                .body(2.6, 0.4, Look { shoulder: [-2.0; 2], press: 0.6, ..Z })
                .eyes_free(3.0)
                .body(3.2, 0.5, Z)
        }
        "winds_watch" => {
            let p = vec3(-24.0, 15.0, 9.0);
            let pose = if s.pencil { PENCIL } else { RELAX };
            let far = room_hold(By::Wrist, p.to_array(), [0.72, 0.10, 0.69], [-0.10, 0.99, -0.04], pose);
            let near = |roll: f32| {
                on(On::Room, By::Pinch, p + vec3(-1.5, 2.6, 2.4), [0.72, 0.12, -0.68], [-0.25, 0.95, -0.10], PINCH)
                    .tipped(0.0, 0.0, roll)
            };
            let mut c = Score::new(4.6)
                .eyes(0.0, At::Spot(p), 0.8)
                .body(
                    0.0,
                    0.45,
                    Look { pitch: 12.0, neck: [6.0, 0.0], lean: [2.0, 0.0], lid: [-0.12; 2], press: 0.4, ..Z },
                )
                .hand(FAR, 0.0, 0.45, far)
                .hand(NEAR, 0.1, 0.5, near(-12.0));
            for k in 0..4 {
                c = c.hand(NEAR, 0.7 + 0.4 * k as f32, 0.16, near(14.0)).hand(
                    NEAR,
                    0.9 + 0.4 * k as f32,
                    0.16,
                    near(-12.0),
                );
            }
            // Was that all?
            c.eyes(2.3, At::Nowhere, 0.6)
                .body(2.3, 0.35, Look { roll: 11.0, neck: [2.0, 0.0], brow_out: [0.8; 2], press: 0.4, ..Z })
                .both_home(3.3, 0.5)
                .eyes_free(3.6)
                .body(3.7, 0.6, Z)
        }
        "reaches" => {
            let at =
                |x: f32, y: f32| room_hold(By::Wrist, [x, y, 14.0], [0.93, 0.20, 0.22], [0.16, -0.86, -0.48], OFFER);
            Score::new(4.2)
                .eyes(0.0, her_pencil, 0.8)
                .hand(NEAR, 0.0, 0.5, at(-13.0, 13.0))
                .body(0.0, 0.5, Look { lean: [8.0, 0.0], neck: [3.0, 0.0], twist: 9.0, shoulder: [0.0, 3.0], ..bright })
                .hand(NEAR, 1.3, 0.17, at(-11.5, 14.0))
                .hand(NEAR, 1.5, 0.2, at(-13.0, 13.0))
                .eyes(1.6, At::Other, 0.8)
                .hand(NEAR, 2.1, 0.17, at(-11.5, 14.0))
                .hand(NEAR, 2.3, 0.2, at(-13.0, 13.0))
                .home(NEAR, 3.4, 0.55)
                .eyes_free(3.2)
                .holds(3.3)
                .body(3.4, 0.7, Z)
        }
        "to_you" => {
            // The hand on the wall's side: the lamp is on that one.
            let out = room_hold(By::Wrist, [-17.0, 12.0, 17.0], [0.70, 0.12, 0.70], [0.10, -0.90, -0.42], OFFER);
            let crumb =
                |y: f32| room_hold(By::Pinch, [-15.0, y, 18.0], [0.84, -0.38, 0.38], [-0.25, 0.92, 0.10], PINCH);
            Score::new(3.9)
                .eyes(0.0, At::You, 0.95)
                .hand(FAR, 0.0, 0.45, out)
                .body(0.0, 0.4, Look { twist: -8.0, lean: [2.0, -4.0], ..bright })
                // Then he remembers where he is.
                .eyes(1.0, At::Other, 0.6)
                .body_by(
                    1.0,
                    0.25,
                    Look { lean: [-2.0, 0.0], shoulder: [2.0; 2], lid: [0.3; 2], press: 0.5, ..Z },
                    Pace::Quick,
                )
                .hand(FAR, 1.35, 0.4, crumb(1.2))
                .eyes(1.4, At::Hands, 0.7)
                .hand_by(FAR, 1.8, 0.12, crumb(0.3), Pace::Fall)
                .hand(FAR, 2.1, 0.35, crumb(6.0))
                .body(1.4, 0.4, Look { pitch: 6.0, press: 0.4, ..Z })
                .home(FAR, 2.9, 0.5)
                .eyes_free(3.0)
                .body(3.0, 0.6, Z)
        }
        "weighs" => {
            let at =
                |y: f32| room_hold(By::Wrist, [-32.0, 15.5 + y, 23.0], [0.90, 0.12, 0.40], [0.08, -0.93, -0.32], OFFER);
            let mut c = Score::new(4.0).eyes(0.0, At::Hands, 0.8).hand(NEAR, 0.0, 0.45, at(0.0)).body(
                0.0,
                0.45,
                Look { roll: 7.0, pout: 0.4, brow_out: [0.2, 0.6], ..Z },
            );
            for k in 0..3 {
                let t = 0.6 + 0.7 * k as f32;
                c = c.hand(NEAR, t, 0.3, at(-3.0)).hand(NEAR, t + 0.33, 0.3, at(1.0));
            }
            c.eyes(2.5, At::You, 0.6).home(NEAR, 3.1, 0.5).eyes_free(3.3).body(3.2, 0.6, Z)
        }
        "inky" => {
            let at =
                |d: f32, p| room_hold(By::Wrist, [-37.0 + d, 13.0, 24.0], [0.42, 0.90, 0.10], [-0.52, 0.20, 0.83], p);
            let mut c = Score::new(3.6).eyes(0.0, At::Hands, 0.7).hand(NEAR, 0.0, 0.42, at(0.0, PINCH)).body(
                0.0,
                0.4,
                Look { neck: [-1.0, 0.0], brow_in: [0.3; 2], press: 0.3, ..bright },
            );
            for k in 0..6 {
                let t = 0.5 + 0.28 * k as f32;
                c = c.hand(NEAR, t, 0.25, if k % 2 == 0 { at(0.6, CHIN) } else { at(0.0, PINCH) });
            }
            c.eyes(1.4, At::You, 0.8).home(NEAR, 2.7, 0.5).eyes_free(2.9).body(2.8, 0.6, Z)
        }
        "three_below" => {
            // Low, on your side of the glass, and the other arm between it and her.
            let at = |up: f32| {
                room_hold(By::Wrist, [-42.0, 4.0 + up, 29.0], [0.22, 0.97, 0.05], [-0.08, 0.02, 1.0], count(3))
            };
            Score::new(3.4)
                .eyes(0.0, At::Other, 0.6)
                .hand(NEAR, 0.0, 0.42, at(0.0).with(FIST))
                .hand(NEAR, 0.45, 0.17, at(0.5))
                .eyes(0.45, At::You, 0.55)
                .body(
                    0.0,
                    0.4,
                    Look {
                        lean: [2.0, -3.0],
                        shoulder: [2.0, -2.0],
                        press: 0.5,
                        lid: [0.1; 2],
                        brow_out: [0.5; 2],
                        ..Z
                    },
                )
                .eyes(1.9, At::Other, 0.3)
                .home(NEAR, 2.4, 0.45)
                .eyes_free(2.7)
                .body(2.5, 0.6, Z)
        }
        "walks" => {
            // Forefinger and middle finger are the legs.
            let mut legs = count(2);
            legs.f[0] = [0.35, 0.10, 0.05, -0.05];
            legs.f[1] = [-0.05, 0.12, 0.05, 0.02];
            let mut other = legs;
            (other.f[0], other.f[1]) = ([-0.05, 0.12, 0.05, -0.05], [0.35, 0.10, 0.05, 0.02]);
            let at = |x: f32, up: f32, p| {
                room_hold(By::Tips, [x, 0.7 + up, 21.0], [0.42, -0.90, -0.05], [0.72, 0.36, 0.58], p)
            };
            let mut c = Score::new(5.0).eyes(0.0, At::Hands, 0.75).hand(NEAR, 0.0, 0.42, at(-33.0, 0.0, legs)).body(
                0.0,
                0.4,
                Look { pitch: 4.0, neck: [3.0, 0.0], ..bright },
            );
            for k in 0..9 {
                let (t, x) = (0.55 + 0.27 * k as f32, -33.0 + 3.4 * (k + 1) as f32);
                let p = if k % 2 == 0 { other } else { legs };
                c = c.hand(NEAR, t, 0.13, at(x - 1.7, 1.1, p)).hand_by(NEAR, t + 0.13, 0.11, at(x, 0.0, p), Pace::Fall);
            }
            c.body(1.6, 1.0, Look { lean: [6.0, 0.0], pitch: 5.0, neck: [4.0, 0.0], twist: 5.0, ..bright })
                .eyes(3.2, At::You, 0.7)
                .home(NEAR, 4.0, 0.55)
                .eyes_free(4.1)
                .body(4.1, 0.7, Z)
        }
        "winds" => {
            let at = |a: f32| {
                let (y, z) = (a.sin() * 3.2, a.cos() * 3.2);
                room_hold(By::Wrist, [-34.0 + z * 0.5, 17.0 + y, 22.0], [0.86, 0.36, 0.34], [-0.38, 0.74, 0.55], POINT)
            };
            let mut c = Score::new(3.6).eyes(0.0, At::You, 0.95).hand(NEAR, 0.0, 0.4, at(0.0)).body(
                0.0,
                0.4,
                Look { roll: 5.0, lean: [2.0, 0.0], brow_in: [0.3; 2], ..bright },
            );
            for k in 1..=12 {
                let t = 0.45 + 0.165 * k as f32;
                c = c.hand_by(NEAR, t, 0.165, at(-(k as f32) * std::f32::consts::FRAC_PI_3), Pace::Even);
            }
            c.home(NEAR, 2.75, 0.5).eyes_free(3.0).body(2.9, 0.6, Z)
        }
        "knocks" => {
            let at = |y: f32| {
                room_hold(By::Knuckles, [-15.0, 1.2 + y, 27.0], [0.86, -0.42, 0.28], [-0.10, 0.62, 0.78], FIST)
            };
            Score::new(2.6)
                .eyes(0.0, At::You, 0.9)
                .hand(NEAR, 0.0, 0.36, at(6.0))
                .body(0.0, 0.4, Look { lean: [5.0, -4.0], twist: -5.0, neck: [3.0, 0.0], ..bright })
                .hand_by(NEAR, 0.42, 0.085, at(0.0), Pace::Fall)
                .hand(NEAR, 0.6, 0.2, at(6.0))
                .hand_by(NEAR, 0.92, 0.085, at(0.0), Pace::Fall)
                .hand(NEAR, 1.12, 0.25, at(4.0))
                .home(NEAR, 1.6, 0.5)
                .eyes_free(1.9)
                .body(1.8, 0.6, Z)
        }
        "pocket" => {
            // Pats the coat, goes in, comes out with nothing.
            let pat = |y: f32, d: f32| {
                hold(On::Chest, By::Palm, [-6.5, 9.0 + y, 15.0 + d], [0.72, 0.42, -0.45], [-0.42, 0.12, 0.90], FLAT)
            };
            let empty = room_hold(By::Wrist, [-36.0, 10.0, 21.0], [0.90, 0.12, 0.36], [0.06, -0.93, -0.30], OFFER);
            Score::new(4.2)
                .eyes(0.0, At::Hands, 0.6)
                .body(0.0, 0.4, Look { pitch: 6.0, neck: [4.0, 0.0], lean: [-2.0, 0.0], ..Z })
                .hand(NEAR, 0.0, 0.4, pat(4.0, 0.0))
                .hand(NEAR, 0.45, 0.13, pat(4.0, 2.5))
                .hand_by(NEAR, 0.6, 0.1, pat(4.0, 0.0), Pace::Fall)
                .hand(NEAR, 0.8, 0.25, pat(-3.0, 1.5))
                .hand_by(NEAR, 1.07, 0.1, pat(-3.0, 0.0), Pace::Fall)
                .hand(NEAR, 1.4, 0.13, pat(-3.0, 2.5))
                .hand_by(NEAR, 1.55, 0.1, pat(-3.0, 0.0), Pace::Fall)
                .hand(NEAR, 1.95, 0.4, empty)
                .eyes(2.3, At::Other, 0.8)
                .body(2.2, 0.35, Look { brow_in: [0.7; 2], brow_out: [0.4; 2], press: 0.5, ..Z })
                .home(NEAR, 3.2, 0.5)
                .eyes_free(3.4)
                .body(3.4, 0.6, Z)
        }
        "grain" => {
            let at = |x: f32, y: f32| {
                room_hold(By::Thumb, [x, 0.5 + y, 20.0], [0.62, -0.05, 0.40], [-0.25, 0.85, 0.42], RELAX)
            };
            Score::new(4.4)
                .eyes(0.0, At::Hands, 0.8)
                .body(0.0, 0.5, Look { pitch: 9.0, neck: [6.0, 0.0], lean: [3.0, 0.0], roll: 5.0, ..Z })
                .hand(NEAR, 0.0, 0.4, at(-33.0, 0.0))
                .hand_by(NEAR, 0.5, 1.3, at(-20.0, 0.0), Pace::Soft)
                .hand(NEAR, 1.95, 0.35, at(-31.0, 1.6))
                .hand_by(NEAR, 2.35, 1.0, at(-22.0, 0.0), Pace::Soft)
                .home(NEAR, 3.5, 0.45)
                .eyes_free(3.5)
                .body(3.6, 0.6, Z)
        }
        "crumbs" => {
            let at = |x: f32, y: f32| {
                room_hold(By::Index, [x, 0.4 + y, 21.0], [0.86, -0.42, 0.10], [-0.25, 0.90, 0.30], POINT)
            };
            Score::new(4.2)
                .eyes(0.0, At::Hands, 0.8)
                .body(0.0, 0.45, Look { pitch: 10.0, neck: [8.0, 0.0], lean: [6.0, 0.0], frown: 0.3, ..Z })
                .hand(NEAR, 0.0, 0.4, at(-23.0, 0.0))
                .hand_by(NEAR, 0.5, 0.45, at(-31.0, 0.0), Pace::Soft)
                .hand(NEAR, 1.05, 0.3, at(-22.0, 1.4))
                .hand_by(NEAR, 1.4, 0.45, at(-14.0, 0.0), Pace::Soft)
                .home(NEAR, 2.0, 0.5)
                .eyes(2.0, At::Spot(vec3(-31.0, 0.0, 21.0)), 0.7)
                .eyes(2.7, At::Spot(vec3(-14.0, 0.0, 21.0)), 0.7)
                .body(2.6, 0.35, Look { pitch: 9.0, neck: [8.0, 0.0], lean: [6.0, 0.0], roll: 8.0, frown: 0.3, ..Z })
                .eyes_free(3.5)
                .body(3.5, 0.6, Z)
        }
        "spoon" | "spoon_over" | "turns_bowl" => {
            let over = word == "spoon_over";
            let b = bowl(s);
            // The far hand has the shorter way to it and leaves it to be seen.
            let at = |d: [f32; 3], turn: f32| {
                on(On::Room, By::Pinch, b + Vec3::from(d), [0.84, -0.40, -0.36], [-0.05 + turn, 0.90, -0.42], PINCH)
            };
            let rim = |a: f32| {
                let q = b + vec3(-6.6 * a.cos(), 4.4, 6.6 * a.sin());
                on(On::Room, By::Pinch, q, [0.76, -0.50, -0.42], [-0.16, 0.84, -0.50], PINCH)
            };
            let c = Score::new(3.8).eyes(0.0, At::Spot(b), 0.75).body(
                0.0,
                0.45,
                Look { pitch: 7.0, neck: [6.0, 0.0], lean: [6.0, 1.0], ..Z },
            );
            let c = if word == "turns_bowl" {
                c.hand(FAR, 0.0, 0.25, at([-5.0, 7.0, 6.0], 0.0)).hand(FAR, 0.25, 0.33, rim(0.35)).hand_by(
                    FAR,
                    0.65,
                    0.7,
                    rim(1.15),
                    Pace::Soft,
                )
            } else if over {
                c.hand(FAR, 0.0, 0.5, at([-7.0, 3.0, 5.0], 0.0))
                    .hand(FAR, 0.6, 0.4, at([-8.0, 10.0, 8.0], 0.0))
                    .hand(FAR, 1.1, 0.35, at([-8.0, 10.0, 8.0], 0.8))
                    .hand(FAR, 2.4, 0.3, at([-7.0, 3.0, 5.0], 0.0))
            } else {
                c.hand(FAR, 0.0, 0.5, at([-6.0, 4.0, 3.0], 0.0))
                    .hand(FAR, 0.6, 0.35, at([-7.0, 6.0, 7.0], 0.0))
                    .hand(FAR, 1.0, 0.3, at([-7.0, 1.4, 8.5], 0.0))
                    .hand(FAR, 1.45, 0.2, at([-7.0, 1.2, 7.8], 0.0))
            };
            c.eyes(1.9, At::You, 0.8).home(FAR, 2.75, 0.5).eyes_free(3.0).body(2.9, 0.6, Z)
        }
        "breaks_bread" => {
            let side = NEAR;
            let below = below(s, side).with(GRIP);
            let hold_it = |x: f32| room_hold(By::Pinch, [x, 9.0, 17.0], [0.70, 0.10, 0.62], [-0.45, 0.72, 0.45], GRIP);
            let pull = |x: f32| room_hold(By::Pinch, [x, 9.5, 14.0], [-0.42, -0.10, 0.88], [0.25, 0.92, 0.22], PINCH);
            let push = |x: f32| room_hold(By::Tips, [x, 0.8, 9.0], [0.88, -0.36, 0.24], [-0.12, 0.92, 0.28], FLAT);
            Score::new(6.0)
                .away(3.9)
                .hand(side, 0.0, 0.33, edge(s, side))
                .hand(side, 0.34, 0.2, below)
                .thing(0.55, Bring(Kind::Bread, [0.0, -30.0, 0.0]))
                .thing(0.56, Take(Kind::Bread, side))
                .hand(side, 0.6, 0.2, edge(s, side).with(GRIP))
                .eyes(0.3, At::Hands, 0.7)
                .body(0.3, 0.5, Look { pitch: 7.0, neck: [5.0, 0.0], lean: [3.0, 0.0], press: 0.5, ..Z })
                .hand(side, 0.82, 0.4, hold_it(-29.0))
                .hand(FAR, 0.75, 0.45, pull(-24.0))
                .hand_by(FAR, 1.35, 0.2, pull(-16.5), Pace::Quick)
                .hand(FAR, 1.75, 0.3, pull(-23.5))
                .hand_by(FAR, 2.15, 0.2, pull(-16.0), Pace::Quick)
                .hand(FAR, 2.5, 0.3, push(-15.0))
                .eyes(2.6, At::Other, 0.7)
                .hand_by(FAR, 2.85, 0.5, push(-5.0), Pace::Late)
                .body(2.8, 0.5, Look { lean: [8.0, 0.0], neck: [3.0, 0.0], twist: 7.0, ..Z })
                .home(FAR, 3.7, 0.5)
                .hand(side, 3.95, 0.4, edge(s, side).with(GRIP))
                .hand(side, 4.37, 0.2, below)
                .thing(4.6, Gone(Kind::Bread))
                .hand(side, 4.65, 0.2, edge(s, side))
                .home(side, 4.87, 0.5)
                .eyes_free(3.8)
                .body(4.0, 0.7, Z)
        }
        // ------------------------------------------------------------------ hers
        "hands" => {
            let palm =
                |y: f32| room_hold(By::Wrist, [-41.0, 9.0 + y, 20.0], [0.90, 0.16, 0.36], [0.05, -0.93, -0.30], OFFER);
            let back = room_hold(By::Wrist, [-41.0, 9.0, 20.0], [0.93, 0.14, 0.30], [-0.10, 0.92, 0.36], OPEN);
            Score::new(3.7)
                .eyes(0.0, At::Hands, 0.8)
                .body(0.0, 0.45, Look { pitch: 5.0, neck: [4.0, 0.0], brow_out: [0.6; 2], brow_in: [0.4; 2], ..Z })
                .hand(NEAR, 0.0, 0.4, back)
                .hand(NEAR, 1.0, 0.45, palm(0.0))
                .hand(NEAR, 2.1, 0.2, palm(0.8))
                .home(NEAR, 2.7, 0.55)
                .eyes_free(2.8)
                .body(2.9, 0.6, Z)
        }
        "wrist" => {
            let at = |x: f32| {
                on(
                    On::Head,
                    By::Wrist,
                    f.chin + vec3(-1.5 + x, -2.6, 4.4),
                    [0.86, 0.10, 0.40],
                    [0.10, 0.86, -0.48],
                    RELAX,
                )
            };
            let l = Look { pitch: -4.0, press: 0.6, pout: 0.2, lid: [-0.2; 2], neck: [3.0, 0.0], ..Z };
            let mut c = Score::new(3.3).veiled().hand(NEAR, 0.0, 0.5, at(0.0)).body(0.05, 0.4, l);
            for k in 0..5 {
                let t = 0.6 + 0.3 * k as f32;
                c = c.hand(NEAR, t, 0.27, at(if k % 2 == 0 { 2.2 } else { -1.6 }));
            }
            c.home(NEAR, 2.3, 0.5).body(2.4, 0.6, Z)
        }
        "turns_cup" => {
            let (r, h) = room::cup_size(s.who);
            let c = left(s.who, room::cup(s.who)) + vec3(0.0, h * 0.6, 0.0);
            let at = |a: f32| {
                on(On::Room, By::Round(r), c, [0.88 - 0.10 * a, -0.05, 0.10 + 0.22 * a], [0.08 * a, 0.15, -0.95], CUP)
            };
            free_hand(
                s,
                FAR,
                Score::new(3.4)
                    .eyes(0.0, At::Spot(c), 0.7)
                    .body(0.0, 0.45, Look { lean: [5.0, 0.0], pitch: 6.0, neck: [4.0, 0.0], press: 0.4, ..Z })
                    .hand(FAR, 0.0, 0.45, at(0.0))
                    .hand(FAR, 0.55, 0.3, at(0.5))
                    .hand(FAR, 0.95, 0.25, at(-0.4))
                    .hand(FAR, 1.25, 0.35, at(0.6))
                    .eyes(1.6, At::You, 0.8)
                    .home(FAR, 2.3, 0.5)
                    .eyes_free(2.6)
                    .body(2.5, 0.6, Z),
            )
        }
        "over_cup" => {
            // It gets as far as her chin and stays there.
            let (r, _) = room::cup_size(s.who);
            let cup = left(s.who, room::cup(s.who)) + vec3(0.0, 3.6, 0.0);
            let grip = on(On::Room, By::Round(r), cup, [0.85, -0.05, -0.05], [-0.10, 0.15, -0.95], CUP);
            let chin = |d: f32| {
                on(
                    On::Head,
                    By::Round(r),
                    f.mouth + vec3(0.0, -4.4 + d * -3.0, 6.0 + d * 4.0),
                    [-0.80, 0.12, -0.45],
                    [0.55, 0.12, 0.8],
                    CUP,
                )
            };
            free_hand(
                s,
                FAR,
                Score::new(5.4)
                    .away(3.4)
                    .eyes(0.0, At::Other, 0.95)
                    .hand(FAR, 0.0, 0.42, grip)
                    .thing(0.5, Take(Kind::CupHers, FAR))
                    .hand(FAR, 0.55, 0.45, chin(1.0))
                    .hand(FAR, 1.0, 0.3, chin(0.0))
                    .body(0.6, 0.5, Look { neck: [3.0, 0.0], pitch: 6.0, lid: [0.1; 2], brow_out: [0.7, 0.4], ..Z })
                    .still(1.4, 2.9)
                    .hand(FAR, 3.0, 0.3, chin(1.2))
                    .hand(FAR, 3.4, 0.5, grip.moved([0.0, 0.4, 0.0]))
                    .hand_by(FAR, 3.92, 0.1, grip, Pace::Fall)
                    .thing(4.05, Leave(Kind::CupHers))
                    .eyes_free(3.6)
                    .body(3.4, 0.6, Z)
                    .home(FAR, 4.2, 0.5),
            )
        }
        "plate" => {
            // Half way round and no further: nothing of it leaves its place.
            let q = left(s.who, laid::place(Thing::Bread).w_axis.truncate()) + vec3(-6.5, 1.6, 2.0);
            let at =
                |z: f32| on(On::Room, By::Tips, q + vec3(0.0, 0.0, z), [0.90, -0.40, 0.10], [-0.2, 0.92, 0.25], FLAT);
            Score::new(3.2)
                .eyes(0.0, At::Spot(q), 0.7)
                .body(0.0, 0.5, Look { lean: [10.0, 0.0], twist: 8.0, neck: [4.0, 0.0], pitch: 5.0, ..Z })
                .hand(NEAR, 0.0, 0.5, at(0.0))
                .hand(NEAR, 0.55, 0.45, at(6.0))
                .hand(NEAR, 1.05, 0.25, at(1.0).moved([0.0, 1.5, 0.0]))
                .hand(NEAR, 1.35, 0.4, at(6.0))
                .eyes(1.7, At::Other, 0.8)
                .home(NEAR, 1.95, 0.55)
                .eyes_free(2.5)
                .body(2.3, 0.6, Z)
        }
        "holds_cup" => {
            let (r, h) = room::cup_size(s.who);
            let c = left(s.who, room::cup(s.who)) + vec3(0.0, h * 0.5, 0.0);
            let far = on(On::Room, By::Round(r), c, [0.88, -0.05, 0.10], [0.0, 0.15, -0.95], CUP);
            let near = on(On::Room, By::Round(r), c, [0.90, -0.05, -0.30], [0.28, 0.20, 0.93], CUP);
            free_hand(
                s,
                FAR,
                Score::new(4.6)
                    .eyes(0.0, At::Spot(c), 0.5)
                    .hand(FAR, 0.0, 0.5, far)
                    .hand(NEAR, 0.15, 0.5, near)
                    .body(
                        0.0,
                        0.6,
                        Look {
                            lean: [7.0, 1.0],
                            neck: [4.0, 0.0],
                            shoulder: [4.0; 2],
                            lid: [-0.3; 2],
                            corner: [0.2; 2],
                            ..Z
                        },
                    )
                    .eyes(1.6, At::You, 0.6)
                    .eyes_free(3.2)
                    .holds(3.4)
                    .both_home(3.5, 0.5)
                    .body(3.6, 0.8, Z),
            )
        }
        "cup_down" => {
            let (r, h) = room::cup_size(s.who);
            let at = |d: [f32; 3]| {
                let c = left(s.who, room::cup(s.who)) + vec3(0.0, h * 0.5, 0.0) + Vec3::from(d);
                on(On::Room, By::Round(r), c, [0.88, -0.05, 0.10], [0.0, 0.15, -0.95], CUP)
            };
            free_hand(
                s,
                FAR,
                Score::new(3.4)
                    .away(1.9)
                    .hand(FAR, 0.0, 0.42, at([0.0; 3]))
                    .thing(0.5, Take(Kind::CupHers, FAR))
                    .hand(FAR, 0.55, 0.35, at([-2.0, 7.0, 2.0]))
                    .eyes(0.0, At::Spot(at([0.0; 3]).at), 0.5)
                    .body(0.0, 0.4, Look { lean: [3.0, 0.0], pitch: 4.0, ..Z })
                    .hand(FAR, 0.95, 0.3, at([0.0, 1.5, 0.0]))
                    .hand_by(FAR, 1.27, 0.09, at([0.0; 3]), Pace::Fall)
                    .eyes(1.3, At::You, 0.7)
                    .body(1.3, 0.35, Look { press: 0.4, brow_out: [0.5; 2], ..Z })
                    .thing(1.95, Leave(Kind::CupHers))
                    .home(FAR, 2.3, 0.5)
                    .eyes_free(2.4)
                    .body(2.7, 0.6, Z),
            )
        }
        "lamp" => {
            // With the hand on the wall's side, pencil and all: the other one would cross her own face, and then she
            // shields her eyes and moves nothing. She sits back for it, out of the way of her own arm.
            let rim = left(s.who, room::LAMP) + vec3(-room::LAMP_RADIUS + 0.4, -3.4, -3.5);
            let at =
                |z: f32| on(On::Room, By::Tips, rim + vec3(0.0, 0.0, z), [0.72, 0.68, 0.12], [-0.55, 0.52, 0.65], FLAT);
            Score::new(2.9)
                .eyes(0.0, At::Spot(rim), 0.6)
                .hand(FAR, 0.0, 0.55, at(0.0))
                .body(
                    0.0,
                    0.5,
                    Look { lean: [-5.0, 4.0], neck: [-4.0, 5.0], shoulder: [5.0, 0.0], pitch: -5.0, ..bright },
                )
                .hand(FAR, 0.65, 0.35, at(3.0))
                .eyes(1.1, At::You, 0.8)
                .home(FAR, 1.6, 0.6)
                .eyes_free(2.0)
                .body(1.8, 0.7, Z)
        }
        "squares" | "squares_page" | "peeks" => {
            // Both hands at the edges of it.
            let m = if word == "squares" { laid::place(Thing::Receipt) } else { room::pad() };
            let c = left(s.who, m.w_axis.truncate()) + vec3(0.0, 0.7, 0.0);
            let far = |d: f32| {
                on(On::Room, By::Tips, c + vec3(1.0, 0.0, -6.6 + d), [0.62, -0.35, 0.62], [-0.05, 0.92, -0.10], FLAT)
            };
            let near = |d: f32| {
                on(On::Room, By::Tips, c + vec3(-2.0, 0.0, 7.0 - d), [0.92, -0.35, -0.05], [-0.2, 0.92, 0.25], FLAT)
            };
            let down = Look { pitch: 11.0, neck: [6.0, 0.0], lean: [4.0, 0.0], press: 0.5, lid: [-0.12; 2], ..Z };
            let c = Score::new(3.3).eyes(0.0, At::Spot(c), 0.7).body(0.0, 0.45, down);
            let c = match word {
                // A corner up between two fingers, and the head goes down to it.
                "peeks" => {
                    let q = left(s.who, laid::place(Thing::Letter).w_axis.truncate());
                    let at = |y: f32| {
                        on(On::Room, By::Pinch, q + vec3(-5.0, 0.5 + y, 5.0), [0.86, 0.1, -0.3], [0.0, 0.9, 0.4], PINCH)
                    };
                    c.eyes(0.0, At::Spot(q), 0.8)
                        .hand(NEAR, 0.0, 0.42, at(0.0))
                        .hand(NEAR, 0.5, 0.4, at(5.0))
                        .body(0.5, 0.45, Look { roll: 14.0, neck: [9.0, 4.0], lean: [8.0, 2.0], ..down })
                        .hand(NEAR, 1.9, 0.3, at(0.0))
                }
                "squares_page" => c
                    .hand(NEAR, 0.0, 0.42, near(0.0))
                    .hand(NEAR, 0.5, 0.6, near(0.0).moved([5.0, 0.0, 1.5]))
                    .hand(NEAR, 1.25, 0.3, near(0.0).moved([5.0, 0.0, 4.5]))
                    .hand(NEAR, 1.6, 0.25, near(0.0).moved([5.0, 0.0, 2.5]))
                    .home(NEAR, 2.3, 0.5),
                _ => c
                    .both(0.0, 0.42, far(0.0), near(0.0))
                    .both(0.55, 0.1, far(1.2), near(1.2))
                    .both(0.75, 0.2, far(0.0), near(0.0))
                    .both(1.05, 0.1, far(1.2), near(1.2))
                    .both(1.25, 0.2, far(0.4), near(0.4))
                    .both(1.6, 0.12, far(1.2), near(1.2)),
            };
            let c = c.eyes_free(2.5).body(2.6, 0.6, Z);
            if word == "squares" { c.both_home(2.4, 0.5).pencilled(s) } else { c.home(NEAR, 2.4, 0.5) }
        }
        "two_sheets" => {
            let c = left(s.who, room::pad().w_axis.truncate()) + vec3(0.0, 0.9, 0.0);
            let at = |x: f32, z: f32| {
                on(On::Room, By::Tips, c + vec3(x, 0.0, z), [0.92, -0.35, -0.05], [-0.2, 0.92, 0.25], FLAT)
            };
            let l = |y: f32| Look {
                pitch: 12.0,
                neck: [8.0, 0.0],
                lean: [5.0, 0.0],
                yaw: y,
                roll: y * 0.6,
                frown: 0.45,
                lid: [-0.12; 2],
                ..Z
            };
            let mut s1 = Score::new(4.2).eyes(0.0, At::Paper, 0.5).hand(NEAR, 0.0, 0.42, at(1.0, 5.0)).hand(
                NEAR,
                0.5,
                0.45,
                at(-1.0, 9.5),
            );
            for k in 0..4 {
                s1 = s1.body(0.6 + 0.65 * k as f32, 0.25, l(if k % 2 == 0 { -10.0 } else { 9.0 }));
            }
            s1.home(NEAR, 3.2, 0.5).eyes_free(3.3).body(3.4, 0.7, Z)
        }
        "turns_tape" => {
            let k = left(s.who, room::tape_knob());
            let at = |d: [f32; 3]| {
                on(
                    On::Room,
                    By::Tips,
                    k + vec3(-3.4, 1.4, 1.8) + Vec3::from(d),
                    [0.55, -0.12, -0.80],
                    [-0.35, 0.88, -0.30],
                    FLAT,
                )
            };
            free_hand(
                s,
                FAR,
                Score::new(2.9)
                    .eyes(0.0, At::Tape, 0.6)
                    .body(0.05, 0.5, Look { lean: [8.0, 2.0], twist: 10.0, neck: [3.0, 0.0], pitch: 4.0, ..Z })
                    .hand(FAR, 0.05, 0.55, at([0.0; 3]))
                    .hand(FAR, 0.7, 0.5, at([1.6, 0.0, 1.4]))
                    .eyes(1.2, At::Other, 0.9)
                    .home(FAR, 1.7, 0.55)
                    .eyes_free(2.2)
                    .body(1.9, 0.7, Z),
            )
        }
        "tape_wall" => plain("tape", s)
            .lasting(5.4)
            .eyes(if s.pencil { 1.9 } else { 1.48 }, At::Spot(vec3(30.0, 62.0, 60.0)), 0.85)
            .body(2.2, 0.6, Look { pitch: -3.0, neck: [-4.0, 0.0], press: 0.4, brow_out: [0.4; 2], ..Z })
            .eyes_free(4.7)
            .body(4.7, 0.6, Z),
        "taps_page" => {
            let at = |up: f32| {
                let q = left(s.who, room::pad().transform_point3(vec3(-1.0, 0.3 + up, 2.0)));
                on(On::Room, By::Index, q, [0.85, -0.38, -0.25], [-0.2, 0.9, 0.2], POINT)
            };
            let mut c = Score::new(3.0)
                .eyes(0.0, At::Paper, 0.6)
                .body(0.0, 0.4, Look { pitch: 8.0, neck: [5.0, 0.0], lean: [4.0, 0.0], frown: 0.3, ..Z })
                .hand(NEAR, 0.0, 0.38, at(3.6));
            for k in 0..3 {
                let t = 0.42 + 0.5 * k as f32;
                c = c.hand_by(NEAR, t, 0.085, at(0.0), Pace::Fall);
                if k < 2 {
                    c = c.hand(NEAR, t + 0.17, 0.17, at(3.2));
                }
            }
            // The finger stays on it, and she looks at you.
            c.eyes(1.0, At::You, 0.85)
                .body(1.0, 0.35, Look { neck: [4.0, 0.0], lean: [4.0, 0.0], brow_out: [0.2, 0.8], press: 0.3, ..Z })
                .home(NEAR, 2.2, 0.5)
                .eyes_free(2.3)
                .body(2.4, 0.6, Z)
        }
        // ------------------------------------------------------------------ her pencil
        "hovers" | "hovers_him" => {
            let h = page(s.lines, 2.6);
            let you = word == "hovers";
            let c = Score::new(3.4)
                .eyes(0.0, At::Paper, 0.6)
                .hand(FAR, 0.0, 0.3, h)
                .body(0.0, 0.35, Look { pitch: 8.0, neck: [4.0, 0.0], lean: [2.0, 0.0], ..Z })
                .eyes(0.6, if you { At::You } else { At::Other }, 0.8)
                .body(0.6, 0.3, Look { pitch: 4.0, neck: [3.0, 0.0], lean: [2.0, 0.0], press: 0.3, ..bright })
                .still(0.9, 2.55)
                .eyes_free(2.6)
                .holds(2.7)
                .home(FAR, 2.75, 0.5)
                .body(2.8, 0.55, Z);
            with_pencil(s, c)
        }
        "regards" | "breaks" => {
            let up = |y: f32| {
                hold(On::Chest, By::Pinch, [3.0, 15.0 + y, 22.0], [-0.42, 0.62, 0.62], [0.78, 0.35, 0.10], PENCIL)
            };
            let l = Look { neck: [-3.0, 0.0], pitch: -2.0, brow_out: [0.7; 2], brow_in: [0.4; 2], ..Z };
            let c = Score::new(3.4);
            let (c, t) = if word == "breaks" {
                let c = c
                    .hand(FAR, 0.0, 0.1, page(s.lines, 0.0))
                    .hand_by(FAR, 0.12, 0.08, page(s.lines + 0.06, 0.0).moved([1.2, 0.9, 0.0]), Pace::Quick)
                    .eyes(0.0, At::Paper, 0.6)
                    .body_by(
                        0.1,
                        0.12,
                        Look { lid: [0.5; 2], brow_out: [0.6; 2], neck: [-3.0, 0.0], ..Z },
                        Pace::Quick,
                    );
                (c, 0.6)
            } else {
                (c, 0.0)
            };
            let c = c
                .hand(FAR, t, 0.45, up(0.0))
                .eyes(t, At::Hands, 0.8)
                .body(t + 0.05, 0.4, l)
                .hand(FAR, t + 1.2, 0.35, up(1.0).tipped(0.0, 0.0, 22.0))
                .home(FAR, t + 2.3, 0.55)
                .eyes_free(t + 2.4)
                .body(t + 2.4, 0.6, Z)
                .lasting(t + 3.0);
            with_pencil(s, c)
        }
        "taps_stops" => {
            let mut c = Score::new(3.2).eyes(0.0, At::Paper, 0.5).hand(FAR, 0.0, 0.17, page(s.lines, 1.8));
            for k in 0..3 {
                let t = 0.2 + 0.24 * k as f32;
                c = c.hand_by(FAR, t, 0.08, page(s.lines, 0.0), Pace::Fall).hand(
                    FAR,
                    t + 0.1,
                    0.12,
                    page(s.lines, 1.8),
                );
            }
            let c = c
                .hand(FAR, 0.95, 0.12, page(s.lines, 3.0))
                .eyes(0.95, At::You, 0.8)
                .body(0.95, 0.25, Look { neck: [-2.0, 0.0], ..bright })
                .still(1.1, 2.4)
                .home(FAR, 2.55, 0.5)
                .eyes_free(2.6)
                .body(2.6, 0.55, Z);
            with_pencil(s, c)
        }
        "bread_back" => {
            let side = NEAR;
            let below = below(s, side).with(GRIP);
            let near = |d: f32| {
                on(
                    On::Head,
                    By::Pinch,
                    f.mouth + vec3(-d, -0.6 - d * 1.6, 2.4 + d * 3.0),
                    [0.42, 0.82, -0.32],
                    [-0.72, 0.22, 0.62],
                    GRIP,
                )
            };
            Score::new(4.4)
                .away(2.75)
                .veiled()
                .hand(side, 0.0, 0.33, edge(s, side))
                .hand(side, 0.34, 0.2, below)
                .thing(0.55, Bring(Kind::Bread, [0.0, -30.0, 0.0]))
                .thing(0.56, Take(Kind::Bread, side))
                .hand(side, 0.6, 0.2, edge(s, side).with(GRIP))
                .hand(side, 0.82, 0.45, near(1.6))
                .body(0.85, 0.4, Look { pitch: 2.0, neck: [6.0, 0.0], lean: [4.0, 0.0], jaw: 0.4, ..Z })
                // That is as far as it gets.
                .still(1.3, 2.3)
                .eyes(1.25, At::You, 0.6)
                .body(
                    1.25,
                    0.2,
                    Look { neck: [5.0, 0.0], lean: [3.0, 0.0], jaw: 0.22, lid: [0.3; 2], brow_out: [0.7; 2], ..Z },
                )
                .body(2.1, 0.3, Look { press: 0.7, lean: [1.0, 0.0], ..Z })
                .hand(side, 2.35, 0.45, edge(s, side).with(GRIP))
                .hand(side, 2.85, 0.2, below)
                .thing(3.08, Gone(Kind::Bread))
                .hand(side, 3.13, 0.2, edge(s, side))
                .home(side, 3.35, 0.5)
                .eyes_free(2.6)
                .body(3.0, 0.7, Z)
        }
        "jots" => {
            let (c, t) = writes(s, &[Word(4), Word(3)], Z);
            looks_up(s, c, t, Z)
        }
        "crosses" => {
            let (c, t) = writes(s, &[Cross], Look { press: 0.4, ..Z });
            looks_up(s, c.eyes(1.0, At::You, 0.4), t, Look { press: 0.4, ..bright })
        }
        "rules" => {
            let (c, t) = writes(s, &[Rule(1.0)], Z);
            looks_up(s, c, t, Z)
        }
        "writes_rules" => {
            let (c, t) = writes(s, &[Word(5), Word(3), Rule(0.8)], Z);
            looks_up(s, c, t, Z)
        }
        "margin" => {
            let (c, t) = writes(s, &[Margin], Look { roll: -4.0, ..Z });
            looks_up(s, c, t, Look { press: 0.4, ..Z })
        }
        "box" => {
            let (c, t) = writes(s, &[Margin, Word(7), Word(7)], Look { roll: 6.0, neck: [2.0, 0.0], ..Z });
            looks_up(s, c, t, Z)
        }
        "two_lines" => {
            let (c, t) = writes(s, &[Rule(0.95), Rule(0.45)], Z);
            looks_up(s, c, t, bright)
        }
        "marks" => {
            let (c, t) = writes(s, &[Word(3), Wait(0.6), Word(3)], Look { brow_out: [0.2, 0.8], roll: 4.0, ..Z });
            looks_up(s, c, t, Look { brow_out: [0.2, 0.8], ..Z })
        }
        "prints" => {
            let (c, t) = writes(s, &[Capitals(5)], Look { lean: [2.0, 0.0], ..Z });
            looks_up(s, c, t, Z)
        }
        "numbers" => {
            let (c, t) = writes(s, &[Margin], Z);
            looks_up(s, c, t, Z)
        }
        "mends" => {
            let (c, t) = writes(s, &[Cross, Word(3)], Look { neck: [3.0, 0.0], lid: [-0.08; 2], ..Z });
            looks_up(s, c, t, Z)
        }
        "presses" => {
            let hard = Look { lean: [4.0, 0.0], shoulder: [4.0, 2.0], frown: 0.8, press: 0.6, brow_in: [-0.6; 2], ..Z };
            let (c, t) = writes(s, &[Capitals(3), Capitals(3)], hard);
            looks_up(s, c, t, Look { frown: 0.6, press: 0.8, ..Z })
        }
        "writes_long" => {
            let (c, t) = writes(s, &[Word(4), Word(3), Word(5), Word(4), Word(5), Word(3), Word(4)], Z);
            looks_up(s, c, t, Z)
        }
        "notes_time" => {
            let round = Look { twist: -26.0, pitch: -7.0, neck: [-3.0, 3.0], ..bright };
            let (c, t) = writes(s, &[Word(3), Word(2)], Z);
            let c = looks_up(&Scene { pencil: true, ..*s }, c, t, Z);
            with_pencil(s, c.after(1.0, sees(9.0, &[(0.0, clock, 0.9)], round)))
        }
        "waits_writes" => {
            let l = Look { press: 0.6, lid: [-0.1; 2], ..Z };
            let c = plain("note", &Scene { pencil: true, ..*s });
            with_pencil(s, c.after(1.1, sees(9.0, &[(0.0, At::You, 0.9)], l)))
        }
        "starts_writes" => {
            let l = Look { neck: [2.0, 0.0], ..bright };
            let first = sees(9.0, &[(0.0, At::You, 0.9)], l)
                .body(0.1, 0.25, Look { jaw: 0.32, breath: 0.8, ..l })
                .body(0.75, 0.17, Look { press: 0.7, ..Z });
            let (c, t) = writes(s, &[Word(4), Word(3)], Z);
            let c = looks_up(&Scene { pencil: true, ..*s }, c, t, Z);
            with_pencil(s, c.after(1.0, first))
        }
        "writes_coat" => {
            let (c, t) = writes(s, &[Word(4), Word(3)], Z);
            looks_up(s, c.eyes(t, COAT, 0.8), t + 0.01, Look { lid: [-0.12; 2], ..Z }).eyes_later(COAT, 1.1)
        }
        "writes_smiles" => {
            let (c, t) = writes(s, &[Word(5), Word(4)], Z);
            let smile = Look {
                corner: [1.0, 1.1],
                cheek: 0.8,
                wide: 0.6,
                roll: 6.0,
                brow_out: [0.5; 2],
                lower: [-0.3; 2],
                ..Z
            };
            looks_up(s, c, t, smile)
        }
        "writes_sighs" => {
            let (c, t) = writes(s, &[Word(3), Word(4)], Look { breath: 0.8, ..Z });
            let out = Look { breath: -0.8, shoulder: [-3.0; 2], neck: [5.0, 0.0], lid: [-0.45; 2], jaw: 0.1, ..Z };
            looks_up(s, c, t, out)
        }
        "hides_word" => {
            let (c, t) = writes(s, &[Word(5)], Z);
            let q = left(s.who, room::pad().w_axis.truncate());
            // The edge of a hand between you and the page.
            let wall =
                on(On::Room, By::Wrist, q + vec3(-9.0, 4.6, 11.0), [0.90, 0.25, -0.30], [0.05, 0.40, 0.92], PALM);
            let c = c.hand(NEAR, t - 0.1, 0.4, wall).home(NEAR, t + 1.6, 0.5);
            looks_up(s, c, t, Look { press: 0.5, ..bright }).eyes_later(At::You, 1.5).lasting(t + 2.2)
        }
        "sums" => {
            let (c, t) = writes(s, &[Word(2), Wait(0.5), Word(3), Wait(0.5), Word(2)], Look { frown: 0.3, ..Z });
            looks_up(s, c, t, Look { twist: 8.0, ..bright }).eyes_later(At::Other, 1.6).lasting(t + 2.1)
        }
        "files" | "finds" => {
            // Into the folder with it, or out of the folder and more on it.
            let held = Scene { pencil: true, ..*s };
            if word == "files" {
                let (c, t) = writes(&held, &[Word(4), Word(3)], Z);
                with_pencil(s, then(c, t, plain("folder", &held)))
            } else {
                let look = plain("folder", s);
                let t = look.len - 0.35;
                then(look, t, plain("jots", &Scene { pencil: false, ..*s }))
            }
        }
        "clean_page" => {
            let (c, t) = writes(s, &[Clean, Word(3)], Z);
            looks_up(s, c, t, Z)
        }
        "clean_sheet" => {
            // She waits it out, and then she writes it at the top.
            let wait = Look { press: 0.6, lean: [-2.0, 0.0], lid: [-0.12; 2], brow_out: [0.5; 2], ..Z };
            let (c, t) = writes(s, &[Clean, Capitals(4)], Z);
            let c = looks_up(&Scene { pencil: true, ..*s }, c, t, Z);
            with_pencil(s, c.after(1.3, sees(9.0, &[(0.0, At::You, 0.95)], wait)))
        }
        "finger_line" | "counts_down" => {
            let q = room::pad();
            let at = |x: f32, z: f32, y: f32| {
                let p = left(s.who, q.transform_point3(vec3(x, 0.3 + y, z)));
                on(On::Room, By::Index, p, [0.85, -0.35, -0.30], [-0.2, 0.9, 0.2], POINT)
            };
            let down = |p: f32| Look {
                pitch: 12.0 + p,
                neck: [8.0, 0.0],
                lean: [6.0, 1.0],
                lid: [-0.12; 2],
                frown: 0.45,
                ..Z
            };
            let c = Score::new(4.0).eyes(0.0, At::Paper, 0.6).body(0.0, 0.45, down(0.0));
            let c = if word == "finger_line" {
                c.hand(NEAR, 0.0, 0.42, at(1.0, 4.2, 0.0))
                    .hand_by(NEAR, 0.5, 0.9, at(1.0, -2.0, 0.0), Pace::Even)
                    .hand(NEAR, 1.5, 0.25, at(1.0, 3.8, 0.8))
                    .hand_by(NEAR, 1.8, 0.8, at(1.0, -2.0, 0.0), Pace::Even)
                    .body(1.5, 0.3, down(3.0))
            } else {
                let mut c = c.hand(NEAR, 0.0, 0.4, at(-6.0, 4.6, 0.6));
                let mut t = 0.45;
                for k in [0, 1, 2, 3, -1, 0, 1, 2, 3, 4] {
                    if k < 0 {
                        // Not possible. Once more from the top.
                        c = c.body(t, 0.2, Look { brow_out: [0.2, 0.9], pitch: 6.0, ..down(0.0) });
                        c = c.hand(NEAR, t + 0.35, 0.3, at(-6.0, 4.6, 1.5)).body(t + 0.4, 0.3, down(2.0));
                        t += 0.7;
                        continue;
                    }
                    let x = -6.0 + 2.1 * k as f32;
                    c = c.hand_by(NEAR, t, 0.17, at(x, 4.6, 0.0), Pace::Quick);
                    t += 0.24;
                }
                c
            };
            c.home(NEAR, 3.2, 0.5).eyes_free(3.2).body(3.3, 0.6, Z)
        }
        "underlines" => {
            let back = plain("reread", s);
            let (c, t) = writes(s, &[Cross], Look { press: 0.4, ..Z });
            let at = back.len - 0.3;
            looks_up(s, c, t, Z).after(at, back)
        }
        _ => return None,
    })
}

impl Score {
    /// In the order in which it happens.
    fn sorted(mut self) -> Score {
        self.hands.iter_mut().for_each(|h| h.sort_by(|a, b| a.at.total_cmp(&b.at)));
        self.body.sort_by(|a, b| a.at.total_cmp(&b.at));
        self.eyes.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.things.sort_by(|a, b| a.0.total_cmp(&b.0));
        self
    }
    /// Eyes that stay with something for a while after the last stroke.
    fn eyes_later(mut self, at: At, long: f32) -> Score {
        if let Some(e) = self.eyes.iter_mut().rfind(|e| e.1.is_none()) {
            let t = e.0;
            e.1 = Some(crate::score::Gaze { at, turn: 0.85 });
            self.eyes.push((t + long, None));
        }
        self
    }
}
