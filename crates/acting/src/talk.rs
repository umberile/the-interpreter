//! Speaking. The mouth comes from the voice; brows, head and hands come down on the words that matter. Each
//! tone has its own way, and the two languages have theirs: Haskan is spoken with the face and little else,
//! Veluan with both hands.

use crate::dice::Dice;
use crate::hold::*;
use crate::look::Look;
use crate::score::{At, Gaze, Pace, Score};
use crate::shape::*;
use crate::sit::Sit;
use interp_sim::{Live, Show, Tone, Who};
use interp_sound::{MOUTHS, Mouth};

const Z: Look = Look::ZERO;

/// A voice that is being heard while a moment is shown. Without sound, only the seconds matter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Speech<'a> {
    pub seconds: f32,
    /// `interp_sound::MOUTHS` a second. May be empty.
    pub mouth: &'a [Mouth],
    /// When each word begins, for all pieces together. May be empty.
    pub words: &'a [f32],
}

fn sounds(w: &str) -> bool {
    w.contains(char::is_alphanumeric)
}

#[derive(Clone, Copy, Debug)]
pub struct Stress {
    pub at: f32,
    /// 0 to 1.
    pub weight: f32,
    pub piece: usize,
}
/// A line laid out in time.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Beginning and end of each piece.
    pub pieces: Vec<(f32, f32)>,
    /// When each word begins.
    pub words: Vec<f32>,
    pub stress: Vec<Stress>,
    pub seconds: f32,
}

/// The longest anybody speaks without a stress, in seconds.
const GAP: f32 = 1.35;

/// How long a line takes when nobody hears it.
pub fn silent(pieces: &[&Live]) -> f32 {
    0.35 + pieces.iter().map(|p| p.beats as f32 * 0.075 + 0.18).sum::<f32>()
}

pub fn plan(pieces: &[&Live], speech: Option<&Speech>, is_name: impl Fn(&str) -> bool) -> Plan {
    let seconds = speech.map(|s| s.seconds).filter(|s| *s > 0.0).unwrap_or_else(|| silent(pieces));
    let split: Vec<Vec<&str>> =
        pieces.iter().map(|p| p.words.split_whitespace().filter(|w| sounds(w)).collect()).collect();
    let count: usize = split.iter().map(|p| p.len()).sum();
    let given = speech.map(|s| s.words).filter(|w| w.len() >= count && count > 0);
    // Letters are time, and so is the breath between two pieces.
    let size = |w: &str| 2.0 + w.len() as f32;
    let all: f32 = split.iter().map(|p| 3.0 + p.iter().map(|w| size(w)).sum::<f32>()).sum();
    let (mut t, mut n) = (0.1, 0);
    let mut o = Plan { seconds, ..Default::default() };
    for (k, words) in split.iter().enumerate() {
        let begin = given.and_then(|g| g.get(n).copied()).unwrap_or(t);
        for (i, w) in words.iter().enumerate() {
            let at = given.map(|g| g[n]).unwrap_or(t);
            t += size(w) / all.max(1.0) * (seconds - 0.1);
            n += 1;
            let letters = w.chars().filter(|c| c.is_alphabetic()).count();
            let mut weight = (letters as f32 / 9.0).min(0.8);
            if is_name(w.trim_matches(|c: char| !c.is_alphanumeric())) {
                weight = 1.0;
            } else if i + 1 == words.len() {
                weight += 0.25;
            }
            if letters < 4 && i + 1 != words.len() && weight < 1.0 {
                weight = 0.0;
            }
            o.words.push(at);
            if weight > 0.3 {
                // Two close together: the stronger one.
                match o.stress.last_mut() {
                    Some(l) if at - l.at < 0.45 => {
                        if weight > l.weight {
                            *l = Stress { at, weight, piece: k };
                        }
                    }
                    _ => o.stress.push(Stress { at, weight, piece: k }),
                }
            }
        }
        // Nobody says more than a second and a half without coming down on something.
        let from = n - words.len();
        let mut k0 = begin;
        let own: Vec<f32> = o.stress.iter().filter(|s| s.piece == k).map(|s| s.at).collect();
        let stop = o.words[from..n].last().map(|w| w + 0.3).unwrap_or(begin);
        for next in own.into_iter().chain([stop]) {
            while next - k0 > GAP {
                let aim = k0 + ((next - k0) * 0.5).min(GAP * 0.85);
                let near = |a: &&f32, b: &&f32| (*a - aim).abs().total_cmp(&(*b - aim).abs());
                let Some(w) = o.words[from..n].iter().min_by(near).copied() else { break };
                if w - k0 < 0.4 || next - w < 0.4 {
                    break;
                }
                o.stress.push(Stress { at: w, weight: 0.35, piece: k });
                k0 = w;
            }
            k0 = next;
        }
        o.stress.sort_by(|a, b| a.at.total_cmp(&b.at));
        t += 3.0 / all.max(1.0) * (seconds - 0.1);
        let end = given.map(|g| g.get(n).copied().unwrap_or(seconds)).unwrap_or(t);
        o.pieces.push((begin, end.min(seconds)));
    }
    o
}

/// The mouth of one print: of all that happens in it, what an eye would keep. Lips that close are kept before
/// anything else, or nobody ever says an m.
pub fn mouth(s: Option<&Speech>, p: &Plan, t: f32, dt: f32, was: f32) -> Option<Mouth> {
    if t >= p.seconds || t + dt < 0.0 {
        return None;
    }
    if let Some(s) = s.filter(|s| !s.mouth.is_empty()) {
        let at = |t: f32| ((t.max(0.0) * MOUTHS as f32) as usize).min(s.mouth.len());
        let w = &s.mouth[at(t)..at(t + dt).max(at(t) + 1).min(s.mouth.len())];
        let least = w.iter().min_by(|a, b| a.open.total_cmp(&b.open))?;
        let most = w.iter().max_by(|a, b| a.open.total_cmp(&b.open))?;
        let shut = least.open < 0.08 && was >= 0.08;
        // Otherwise whichever is more of a change: a mouth that stays as it is does not speak.
        return Some(if shut || (was - least.open).abs() > (was - most.open).abs() { *least } else { *most });
    }
    // Nobody hears it: open and shut with the syllables of the words.
    let i = p.words.iter().rposition(|w| *w <= t + dt * 0.5)?;
    let next = p.words.get(i + 1).copied().unwrap_or(p.seconds);
    let k = ((t + dt * 0.5 - p.words[i]) * 12.0).floor();
    let h = ((i as u32).wrapping_mul(0x9E37_79B1) ^ (k as u32).wrapping_mul(0x85EB_CA77)) >> 7;
    let r = (h & 255) as f32 / 255.0;
    if next - t < dt * 1.2 && r < 0.7 {
        return Some(Mouth { open: 0.0, round: 0.0 });
    }
    let open = if k as i32 % 2 == 0 { 0.45 + 0.5 * r } else { 0.12 + 0.25 * r };
    Some(Mouth { open, round: if h & 0x300 == 0 { 0.8 } else { 0.15 } })
}

/// The face and the body of a tone, for as long as it lasts. A brow is not enough at the size of a stamp: every tone
/// has its own way to hold the head, its own distance to the table and its own shoulders, and the face goes with that.
/// Nobody mugs. They are tired, and it is late.
pub fn manner(who: Who, tone: Tone) -> Look {
    // Who speaks comes forward a little, out of the way they sit.
    let out = Look { lean: [2.5, 0.0], neck: [2.0, 0.0], pitch: -4.0, ..Z };
    let his = who == Who::Prisoner;
    let l = match tone {
        Tone::Plain => Look { brow_out: [0.08; 2], ..Z },
        // Low and near, the head to one side, as one talks to somebody in a bed.
        Tone::Gentle => Look {
            lean: [6.0, -1.0],
            neck: [5.0, 2.0],
            roll: 9.0,
            pitch: 5.0,
            corner: [0.42; 2],
            cheek: 0.2,
            brow_in: [0.55; 2],
            brow_out: [0.12; 2],
            lid: [-0.16; 2],
            lower: [-0.05; 2],
            shoulder: [-2.5; 2],
            ..Z
        },
        // Back in the chair, the chin up, and past the nose down at whoever it is. Nothing moves that need not.
        Tone::Cold => Look {
            lean: [-7.0, 0.0],
            neck: [-7.0, 0.0],
            pitch: -8.0,
            roll: -2.0,
            twist: -5.0,
            lid: [-0.48; 2],
            press: 0.8,
            brow_in: [-0.55; 2],
            brow_out: [-0.15; 2],
            corner: [-0.12; 2],
            shoulder: [-1.0; 2],
            ..Z
        },
        // Over the table, the head between the shoulders, eyes from under the brows.
        Tone::Hard => Look {
            lean: [9.0, 0.0],
            neck: [9.0, 0.0],
            pitch: 5.0,
            twist: 4.0,
            frown: 1.0,
            brow_in: [-1.15; 2],
            brow_out: [0.35; 2],
            lid: [0.05; 2],
            lower: [-0.18; 2],
            upper_lip: 0.35,
            flare: 0.8,
            corner: [-0.35; 2],
            wide: 0.2,
            shoulder: [3.5; 2],
            ..Z
        },
        // As far over as it goes, from below.
        Tone::Pleading => Look {
            lean: [11.0, 1.0],
            neck: [10.0, 1.0],
            pitch: -7.0,
            roll: 6.0,
            brow_in: [1.4; 2],
            brow_out: [-0.2; 2],
            frown: 0.5,
            lid: [0.25; 2],
            corner: [-0.5; 2],
            shoulder: [4.5; 2],
            ..Z
        },
        // Turned off, and down. One corner of the mouth knows better.
        Tone::Bitter => Look {
            lean: [-3.0, -2.0],
            twist: -9.0,
            yaw: -10.0,
            roll: -8.0,
            pitch: 4.0,
            neck: [2.0, 0.0],
            corner: if his { [0.15, -1.0] } else { [0.45, -0.85] },
            lid: [-0.28; 2],
            upper_lip: 0.45,
            frown: 0.25,
            brow_in: [0.35, -0.35],
            brow_out: [0.0, -0.3],
            shoulder: [-1.5, 2.0],
            ..Z
        },
        // Open: the shoulders down, the head up, the cheeks in it.
        Tone::Warm => Look {
            lean: [2.0, 1.0],
            neck: [-3.0, 0.0],
            pitch: -5.0,
            roll: 3.5,
            twist: 4.0,
            corner: [1.0; 2],
            cheek: 0.62,
            wide: 0.25,
            brow_out: [0.6; 2],
            brow_in: [0.3; 2],
            lower: [-0.16; 2],
            shoulder: [-3.0; 2],
            ..Z
        },
        // Into the coat and away from the table.
        Tone::Afraid => Look {
            lean: [-6.0, -1.0],
            neck: [-4.0, -2.0],
            pitch: 3.0,
            roll: -3.0,
            shoulder: [8.5, 9.5],
            brow_in: [1.2; 2],
            brow_out: [0.45; 2],
            frown: 0.45,
            lid: [0.75; 2],
            lower: [0.25; 2],
            corner: [-0.55; 2],
            wide: 0.35,
            ..Z
        },
        // Leant back with the head over and one brow up: is that so.
        Tone::Mocking => Look {
            lean: [-5.0, 3.0],
            neck: [-2.0, 3.0],
            roll: 12.0,
            pitch: -6.0,
            yaw: -5.0,
            corner: if his { [1.15, 0.0] } else { [0.05, 1.3] },
            cheek: 0.35,
            brow_out: if his { [-0.2, 1.3] } else { [0.9, -0.2] },
            // Under her glasses a brow that goes up at its end is anger. Hers goes up in the middle: poor you.
            brow_in: if his { [-0.5, 0.4] } else { [1.4, 0.1] },
            lid: if his { [-0.34, -0.12] } else { [-0.35, -0.45] },
            frown: if his { 0.0 } else { -0.4 },
            shoulder: [-1.0, 1.5],
            ..Z
        },
        // Straight up, the head level, the shoulders square, and the eyes open and on nobody. It is not they who say it.
        Tone::Formal => Look {
            lean: [-6.5, 0.0],
            neck: [-10.0, 0.0],
            pitch: 3.0,
            shoulder: [4.0; 2],
            press: 0.4,
            brow_out: [0.9; 2],
            brow_in: [if his { 0.2 } else { 0.4 }; 2],
            frown: -0.3,
            lid: [0.2; 2],
            corner: [-0.18; 2],
            ..Z
        },
    };
    // She lets less of it out.
    out.plus(&l, if who == Who::Inspector { 0.85 } else { 1.0 })
}
/// How far the head goes with the words that matter: a cold voice keeps it still, a hard one drives it in.
fn drive(tone: Tone) -> f32 {
    match tone {
        Tone::Cold => 0.25,
        Tone::Formal => 0.35,
        Tone::Gentle | Tone::Bitter => 0.55,
        Tone::Afraid | Tone::Mocking => 0.7,
        Tone::Hard => 1.25,
        _ => 1.0,
    }
}
/// Where somebody looks while they say it, if not at you: whom they mean, and how much of the face goes there.
pub fn facing(tone: Tone) -> Gaze {
    let (at, turn) = match tone {
        Tone::Hard => (At::Past, 0.75),
        Tone::Pleading => (At::Past, 0.6),
        Tone::Gentle => (At::Past, 0.5),
        Tone::Warm => (At::Past, 0.45),
        // The eyes go there. The head does not trouble itself.
        Tone::Cold | Tone::Mocking => (At::Past, 0.12),
        Tone::Formal => (At::Past, 0.4),
        _ => (At::Past, 0.3),
    };
    Gaze { at, turn }
}

fn showing(s: Show) -> Look {
    match s {
        Show::Weeping => Look {
            brow_in: [1.1; 2],
            brow_out: [-0.5; 2],
            frown: 0.6,
            lid: [-0.42; 2],
            lower: [-0.15; 2],
            corner: [-0.8; 2],
            pout: 0.4,
            cheek: 0.35,
            pitch: 5.0,
            neck: [5.0, 1.0],
            shoulder: [1.5; 2],
            ..Z
        },
        Show::Laughing => Look {
            corner: [0.85; 2],
            cheek: 0.7,
            lid: [-0.32; 2],
            lower: [-0.2; 2],
            brow_out: [0.35; 2],
            pitch: -4.0,
            ..Z
        },
        Show::Trembling => Look { shoulder: [3.0; 2], brow_in: [0.6; 2], lid: [0.2; 2], corner: [-0.3; 2], ..Z },
        Show::Anger => Look {
            frown: 0.9,
            brow_in: [-1.0; 2],
            upper_lip: 0.35,
            flare: 0.9,
            lean: [4.0, 0.0],
            neck: [5.0, 0.0],
            lower: [-0.15; 2],
            ..Z
        },
        _ => Z,
    }
}

/// What a hand does while it talks: up, and down on the stress.
#[derive(Clone, Copy)]
struct Beat {
    /// Raised, struck.
    up: Hold,
    down: Hold,
}

fn beat(side: usize, kind: usize, big: f32, apart: f32, d: &mut Dice) -> Beat {
    let k = if side == 0 { 1.0 } else { -1.0 };
    // In front of the coat and well over the table: a hand that hangs low over a glass is about to take it.
    let (x, y, z) = (d.within(4.5, 7.0) + apart, d.within(12.0, 14.0), d.within(17.5, 20.0));
    // Places as seen from the chest, directions as seen from your chair: x to the other one, z to you. A hand that
    // points at you is five knuckles in the dark. Across the picture it is a hand.
    let turn = |v: [f32; 3]| [0.695 * v[0] - 0.719 * v[2], v[1], 0.719 * v[0] + 0.695 * v[2]];
    let h = |x: f32, y: f32, z: f32, f: [f32; 3], b: [f32; 3], p| {
        hold(On::Chest, By::Wrist, [x * k, y, z], turn(f), turn(b), p)
    };
    let drop = 4.0 * big;
    match kind {
        // Palm up: here it is, take it.
        0 => Beat {
            up: h(x, y + drop, z, [0.85, 0.42, 0.10], [0.30, -0.80, -0.50], OFFER),
            down: h(x + 0.5, y, z + 1.5, [0.95, 0.12, 0.20], [0.10, -0.86, -0.48], OFFER),
        },
        // The edge of the hand: this, and this.
        1 => Beat {
            up: h(x, y + 1.0 + drop, z, [0.80, 0.52, 0.20], [-0.35, 0.45, 0.82], RELAX),
            down: h(x, y - 3.0, z + 1.0, [0.96, 0.05, 0.22], [-0.18, 0.40, 0.88], FLAT),
        },
        // Between two fingers: exactly so.
        2 => Beat {
            up: h(x, y + 1.5 + drop, z, [0.68, 0.70, 0.15], [-0.55, 0.45, 0.70], PINCH),
            down: h(x, y + 0.5, z + 1.0, [0.90, 0.30, 0.25], [-0.30, 0.72, 0.62], PINCH),
        },
        // Thrown away, over the table.
        3 => Beat {
            up: h(x - 1.0, y + drop, z - 1.0, [0.62, 0.60, 0.40], [-0.40, 0.60, 0.68], RELAX),
            down: h(x + 1.5, y + 1.0, z + 3.0, [0.88, 0.30, -0.15], [0.25, -0.75, -0.60], OPEN),
        },
        // Low and open, and hardly moving: there, there.
        5 => Beat {
            up: h(x + 1.0, y - 1.0, z + 1.5, [0.94, 0.20, 0.25], [0.15, -0.90, -0.40], OFFER),
            down: h(x + 2.0, y - 2.5, z + 3.0, [0.97, 0.06, 0.22], [0.02, -0.93, -0.36], OFFER),
        },
        // A fist, and the table hears of it.
        6 => Beat {
            up: h(x, y + 2.0 + drop, z - 1.0, [0.78, 0.60, 0.15], [-0.45, 0.60, 0.65], FIST),
            down: h(x + 1.0, y - 6.5, z + 1.5, [0.97, -0.10, 0.22], [-0.05, 0.75, 0.65], FIST),
        },
        // Turned up beside the shoulder, as if something had been laid on it that is worth nothing.
        7 => Beat {
            up: h(x + 5.5, y + 5.5 + drop * 0.5, z - 5.0, [0.70, 0.66, 0.28], [0.52, -0.66, -0.54], OPEN),
            down: h(x + 6.5, y + 4.5, z - 4.0, [0.84, 0.46, 0.28], [0.36, -0.82, -0.46], OPEN),
        },
        // Loose, the back of the hand up: and then, and then.
        _ => Beat {
            up: h(x, y + drop, z, [0.82, 0.48, 0.20], [-0.45, 0.80, 0.38], RELAX),
            down: h(x + 0.3, y - 0.5, z + 1.5, [0.96, -0.08, 0.25], [0.02, 0.94, 0.34], DRAPE),
        },
    }
}
/// At the collar, where the coat closes: what a hand does that has nothing to hold on to.
fn collar(side: usize) -> Hold {
    let k = if side == 0 { 1.0 } else { -1.0 };
    hold(On::Chest, By::Tips, [1.5 * k, 16.0, 14.0], [-0.72 * k, 0.60, -0.35], [0.25 * k, 0.45, 0.86], CLAW)
}

/// The small one, for those who keep their hands to themselves: the hand that is free lifts from where it lies, and
/// comes down on the stress. With a pencil in it, it is the pencil that says so.
fn tick(who: Who, sit: &Sit, side: usize, high: f32) -> Beat {
    let h = sit.hands[side];
    if sit.pencil && side == 0 {
        // From the way it writes, the point off the paper and towards whoever is meant.
        let at = |x: f32, y: f32, up: f32| h.moved([x, y, 0.0]).tipped(up, 0.0, 0.0);
        return Beat { up: at(1.5, 5.0 + high, 30.0), down: at(3.0, 4.6, 12.0) };
    }
    let out = if who == Who::Inspector { 1.5 } else { 1.0 };
    let up = h.moved([out, high + 0.8, 0.5]).tipped(20.0, 0.0, 0.0).with(RELAX);
    Beat { up, down: h.moved([out + 0.8, 1.3, 1.0]).tipped(3.0, 0.0, 0.0).with(FLAT) }
}

/// She speaks with the pencil off the paper, from the first word to the last. On the paper it listens. That is the one
/// thing that tells from across the room which of the two it is.
fn aloft(sit: &Sit) -> Hold {
    sit.hands[0].moved([2.0, 5.4, 0.0]).tipped(24.0, 0.0, 0.0)
}

/// How much of the hands there is in a tone, how far they go, and which of the kinds above.
fn hands_of(tone: Tone) -> (f32, f32, &'static [usize]) {
    match tone {
        Tone::Plain => (0.62, 0.8, &[4, 1, 0, 2]),
        Tone::Gentle => (0.85, 0.35, &[5]),
        Tone::Cold => (0.0, 0.4, &[4]),
        Tone::Hard => (0.95, 1.3, &[1, 6]),
        Tone::Pleading => (1.0, 0.8, &[0]),
        Tone::Bitter => (0.75, 1.1, &[3]),
        Tone::Warm => (0.9, 0.9, &[0]),
        Tone::Afraid => (0.0, 0.45, &[4]),
        Tone::Mocking => (0.95, 0.7, &[7]),
        Tone::Formal => (0.8, 0.3, &[2]),
    }
}
/// The hand goes up before a stress and comes down on it. After the last one for a while it goes home: nobody holds a
/// hand in the air and thinks. Until when it is needed. `wait` is another place to go to between two words.
#[allow(clippy::too_many_arguments)]
fn strikes(
    mut c: Score,
    side: usize,
    m: &Beat,
    hits: &[Stress],
    from: f32,
    end: f32,
    wait: Option<Hold>,
    d: &mut Dice,
) -> (Score, f32) {
    const REST: f32 = 1.05;
    let home = |c: Score, at: f32| match wait {
        Some(h) => c.hand(side, at, 0.45, h),
        None => c.home(side, at, 0.45),
    };
    let mut free = from;
    let mut row = 0;
    let mut high = false;
    for (i, h) in hits.iter().enumerate() {
        let strike = h.at - 0.07;
        // Three in a row is a drum.
        if strike < free + 0.25 || row >= 3 {
            row = 0;
            if high {
                c = home(c, free);
                (high, free) = (false, free + 0.4);
            }
            continue;
        }
        let by = [d.within(-1.0, 1.3), d.within(-0.5, 0.7), d.within(-0.7, 1.0)];
        if high {
            let half = |a: Hold, b: Hold| a.moved(((b.at - a.at) * 0.45).to_array());
            c = c.hand(side, (strike - 0.34).max(free), 0.3, half(m.down, m.up));
        } else {
            c = c.hand(side, (strike - 0.32).max(free), 0.3, m.up);
        }
        c = c.hand_by(side, strike, 0.13, m.down.moved(by), Pace::Quick);
        (row, high, free) = (row + 1, true, strike + 0.30);
        if hits.get(i + 1).is_none_or(|n| n.at - h.at > REST || n.at > end) {
            c = home(c, free + 0.12);
            (row, high, free) = (0, false, free + 0.5);
        }
    }
    if high {
        c = home(c, free);
        free += 0.4;
    }
    (c, free)
}

/// Everything but the mouth and the eyes, for a whole line. `close` is how much somebody keeps their hands to
/// themselves: 1 for a frightened one.
pub fn talk(who: Who, pieces: &[&Live], p: &Plan, sit: &Sit, close: f32, d: &mut Dice) -> Score {
    let his = who == Who::Prisoner;
    let mut c = Score::new(p.seconds + 0.9);
    // Air first: the shoulders know it before the mouth does.
    let first = manner(who, pieces.first().map(|p| p.tone).unwrap_or(Tone::Plain));
    c = c.body(
        0.0,
        0.17,
        first.plus(&Look { breath: 0.7, shoulder: [1.6; 2], pitch: -1.5, neck: [-1.0, 0.0], ..Z }, 1.0),
    );
    let mut free = 0.0;
    let wait = (!his && sit.pencil).then(|| aloft(sit));
    if let Some(h) = wait {
        c = c.hand(0, 0.0, 0.4, h);
        free = 0.35;
    }
    let mut flip = d.chance(0.5);
    let mut last = usize::MAX;
    for (k, live) in pieces.iter().enumerate() {
        let (a, b) = p.pieces[k];
        if b - a < 0.05 {
            continue;
        }
        let mut hold_it = manner(who, live.tone);
        for s in &live.shows {
            hold_it = hold_it.plus(&showing(*s), if his { 1.0 } else { 0.8 });
            c.shake = c.shake.max(match s {
                Show::Trembling => 0.6,
                Show::Weeping => 0.35,
                _ => 0.0,
            });
        }
        let asks = live.words.trim_end().ends_with('?');
        c = c.body(a.max(0.12), 0.3, hold_it);
        let hits: Vec<Stress> = p.stress.iter().filter(|s| s.piece == k).copied().collect();
        // --- the head
        let open = !matches!(live.tone, Tone::Hard | Tone::Cold | Tone::Bitter)
            && (!his || live.tone != Tone::Mocking)
            && !live.shows.contains(&Show::Anger);
        // Whoever nods nods. The stresses of the sentence would make a head of it that merely talks.
        let nods = live.shows.iter().any(|s| matches!(s, Show::Nodding | Show::Headshake));
        let heavy: &[Stress] = if nods { &[] } else { &hits };
        for (i, s) in heavy.iter().enumerate() {
            let w = (s.weight + 0.25) * if his { 1.1 } else { 0.95 } * drive(live.tone);
            flip = !flip;
            let side = if flip { 1.0 } else { -1.0 };
            let mut l = Look {
                pitch: 7.5 * w,
                neck: [3.0 * w, 0.0],
                roll: side * d.within(0.5, 2.6) * w,
                lean: [1.3 * w, 0.0],
                shoulder: [0.4 * w, 1.6 * w],
                ..Z
            };
            if open {
                let b = 0.55 * w;
                l.brow_out = [b; 2];
                l.brow_in = [b * 0.8; 2];
                l.lid = [0.10 * w; 2];
            } else {
                l.frown = 0.3 * w;
                l.brow_in = [-0.3 * w; 2];
                l.lower = [-0.08 * w; 2];
            }
            // Now and then it goes up instead of down.
            if d.chance(0.25) {
                l.pitch *= -0.7;
            }
            let after = hold_it.plus(&Look { roll: l.roll * 0.6, yaw: side * d.within(0.0, 2.2), ..Z }, 1.0);
            c = c.body_by((s.at - 0.07).max(0.1), 0.1, hold_it.plus(&l, 1.0), Pace::Quick);
            let next = heavy.get(i + 1).map(|n| n.at).unwrap_or(b);
            c = c.body(s.at + 0.1, (next - s.at - 0.15).clamp(0.12, 0.35), after);
        }
        if asks {
            // A question ends with the face open and stays that way until there is an answer.
            let l = Look { brow_out: [0.55; 2], brow_in: [0.35; 2], neck: [3.0, 0.0], pitch: -2.0, lid: [0.1; 2], ..Z };
            c = c.body((b - 0.25).max(a), 0.25, hold_it.plus(&l, if his { 1.0 } else { 0.75 }));
        }
        for s in &live.shows {
            let n = ((b - a) / 0.42).clamp(1.0, 4.0) as usize;
            for i in 0..n {
                let t = a + 0.1 + 0.42 * i as f32;
                let (down, up) = match s {
                    Show::Nodding => {
                        (Look { pitch: 11.0, neck: [3.0, 0.0], lid: [-0.15; 2], ..Z }, Look { pitch: -5.0, ..Z })
                    }
                    Show::Headshake => (Look { yaw: 9.0, ..Z }, Look { yaw: -9.0, ..Z }),
                    Show::Laughing => (
                        Look { shoulder: [3.0; 2], breath: 0.6, pitch: -3.0, ..Z },
                        Look { shoulder: [0.0; 2], breath: -0.3, ..Z },
                    ),
                    Show::Weeping => (Look { shoulder: [4.0; 2], breath: 0.7, ..Z }, Look { breath: -0.2, ..Z }),
                    _ => continue,
                };
                c = c.body(t, 0.18, hold_it.plus(&down, 1.0)).body(t + 0.2, 0.2, hold_it.plus(&up, 1.0));
            }
        }
        // --- the hands
        let (often, big, kinds) = hands_of(live.tone);
        if live.shows.contains(&Show::Pointing) {
            let s = hits.first().map(|h| h.at).unwrap_or(a + 0.3).max(0.35);
            let f = [0.95, 0.06, 0.0];
            let at = if his { [0.0, 22.0, 12.0] } else { [-4.0, 21.0, 12.0] };
            let h = hold(On::Room, By::Index, at, f, [-0.1, 0.85, 0.5], POINT);
            c = c
                .hand(1, (s - 0.35).max(free), 0.3, h.moved([-9.0, 3.0, 3.0]))
                .hand_by(1, s - 0.03, 0.17, h, Pace::Quick)
                .home(1, b.max(s + 0.5), 0.45);
            free = b.max(s + 0.5) + 0.2;
            continue;
        }
        if hits.is_empty() || b - a < 0.45 {
            continue;
        }
        // Hands that tremble are seen to when they lie still.
        if live.shows.contains(&Show::Trembling) {
            continue;
        }
        // Nothing for a hand to do in a cold voice.
        if live.tone == Tone::Cold {
            continue;
        }
        let one =
            if sit.pencil { 1 } else { sit.over.unwrap_or(if d.chance(if his { 0.25 } else { 0.7 }) { 1 } else { 0 }) };
        if live.tone == Tone::Afraid && b - a > 0.8 {
            // Up to the collar, and it stays there until it is said.
            let start = a.max(free);
            c = c.hand(one, start, 0.4, collar(one));
            free = b.max(start + 0.7);
            c = c.home(one, free, 0.5);
            free += 0.15;
            continue;
        }
        // The one uses hands for everything and hides them when frightened. The other one only where it matters.
        let plain = live.tone == Tone::Plain;
        let often = if his {
            often * (1.0 - if plain { 0.75 } else { 0.35 } * close)
        } else if plain {
            0.4
        } else {
            often * 0.8
        };
        if !d.chance(often) || b - a < 0.55 {
            // Small and exact, but there: whoever speaks can be seen to speak.
            let side = if sit.pencil { 0 } else { sit.over.unwrap_or(1) };
            let high = match live.tone {
                Tone::Formal => 3.0,
                Tone::Hard => 5.6,
                _ => 4.2,
            };
            let m = tick(who, sit, side, high * if his { 0.9 } else { 1.0 });
            (c, free) = strikes(c, side, &m, &hits, free.max(0.0), b, wait.filter(|_| side == 0), d);
            continue;
        }
        let mut kind = kinds[d.below(kinds.len())];
        if kind == last && kinds.len() > 1 {
            kind = kinds[(kinds.iter().position(|x| *x == kind).unwrap() + 1) % kinds.len()];
        }
        last = kind;
        let both = his && (live.tone == Tone::Pleading || (big >= 0.9 && kind != 6 && close < 0.4 && d.chance(0.3)));
        let sides: &[usize] = if both {
            &[0, 1]
        } else if one == 0 {
            &[0]
        } else {
            &[1]
        };
        let big = big * (1.0 - 0.4 * close) * d.within(0.85, 1.15) * if his { 1.0 } else { 0.7 };
        let from = free;
        for &side in sides {
            let m = beat(side, kind, big, if both { 4.5 } else { 0.0 }, d);
            let end;
            (c, end) = strikes(c, side, &m, &hits, from + if both && side == 1 { 0.05 } else { 0.0 }, b, None, d);
            free = f32::max(free, end);
        }
    }
    let end = p.seconds.max(0.3);
    if wait.is_some() {
        c = c.home(0, end, 0.5);
    }
    let asked = pieces.last().is_some_and(|p| p.words.trim_end().ends_with('?'));
    c = c.body(end + if asked { 0.6 } else { 0.05 }, 0.55, Z);
    c.len = end + if asked { 1.3 } else { 0.8 };
    // Cues of overlapping pieces, in order.
    for h in &mut c.hands {
        h.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    c.body.sort_by(|a, b| a.at.total_cmp(&b.at));
    c
}
