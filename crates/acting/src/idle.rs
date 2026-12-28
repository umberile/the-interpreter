//! Small things nobody asked for. A body that waits is never quite still, and what it does says how it is.

use crate::dice::Dice;
use crate::hold::{Hold, On};
use crate::look::Look;
use crate::rest::Heart;
use crate::score::{At, Pace, Score};
use crate::shape::RELAX;
use crate::sit::Sit;
use interp_sim::Who;

const Z: Look = Look::ZERO;
pub const COUNT: usize = 11;

/// What to do next: how likely each is with this in the heart. Never what was done last.
pub fn pick(d: &mut Dice, h: &Heart, who: Who, last: usize) -> usize {
    let [fear, doubt, anger, grief, relief] = h.share;
    let his = who == Who::Prisoner;
    let mut w = [
        1.0,                                                          // the weight to the other side
        0.6 + fear + anger,                                           // a thumb, a finger
        0.5 + 0.8 * fear + 0.4 * doubt,                               // eyes to somewhere else
        0.4 + 1.2 * fear + 0.5 * anger,                               // swallows
        0.5 + 0.6 * h.tired,                                          // a shoulder
        0.5 + 0.9 * grief + 0.5 * fear + if his { 0.3 } else { 0.0 }, // looks at the hands
        0.3 + 0.8 * h.tired + 0.6 * relief + 0.4 * grief,             // a deep breath
        0.15 + 0.9 * anger + 0.8 * doubt,                             // taps
        0.5 + 0.7 * doubt,                                            // the head to one side
        0.3 + 0.8 * h.tired,                                          // a long blink
        if his { 0.3 + 0.5 * fear } else { 0.35 + 0.3 * h.tired },    // the other hand moves
    ];
    if last < COUNT {
        w[last] = 0.0;
    }
    d.weighted(&w)
}

/// `side` moved a little from where it rests. Hands that lie on each other move together.
fn stir(c: Score, s: &Sit, side: usize, at: f32, over: f32, by: [f32; 3], up: f32) -> Score {
    let h: Hold = s.hands[side];
    if h.on != On::Room {
        return c;
    }
    c.hand(side, at, over, h.moved(by).tipped(up, 0.0, 0.0))
}

pub fn idle(n: usize, d: &mut Dice, who: Who, s: &Sit, h: &Heart) -> Score {
    let side = |d: &mut Dice| if d.chance(0.5) { 1.0 } else { -1.0 };
    // The hand that is free to move: the upper one, and never the one with the pencil on the paper.
    let free = s.over.unwrap_or(1);
    let calm = who == Who::Inspector;
    let k = if calm { 0.7 } else { 1.0 };
    match n {
        0 => {
            let x = side(d) * d.within(1.6, 3.2) * k;
            let y = d.within(-1.5, 2.0);
            let l = Look { lean: [y, x], neck: [-y * 0.5, -x * 0.6], shoulder: [x * 0.5, -x * 0.5], twist: x, ..Z };
            let t = d.within(4.0, 9.0);
            Score::new(t + 1.4)
                .body(0.0, 0.35, l.plus(&Look { lean: [1.5, 0.0], ..Z }, 1.0))
                .body(0.35, 0.4, l)
                .body(t, 0.8, Z)
        }
        1 => {
            // One finger moves over the other hand, or over the wood.
            let mut c = Score::new(2.6);
            let r = d.within(0.8, 1.6);
            for i in 0..3 {
                let t = 0.42 * i as f32;
                c = stir(c, s, free, t, 0.2, [r, 0.05, 0.3], 0.0);
                c = stir(c, s, free, t + 0.21, 0.2, [-0.2, 0.0, 0.0], 0.0);
            }
            c.home(free, 1.5, 0.35)
        }
        2 => {
            let at = match d.below(4) {
                0 => At::Window,
                1 => At::Tape,
                2 => At::Nowhere,
                _ => At::Paper,
            };
            let t = d.within(0.7, 2.2);
            let turn = d.within(0.15, 0.55);
            Score::new(t + 0.6).eyes(0.0, at, turn).eyes_free(t)
        }
        3 => Score::new(1.2)
            .body(0.0, 0.15, Look { press: 0.55, pitch: 2.0, ..Z })
            .body(0.2, 0.17, Look { press: 0.7, pitch: -2.5, neck: [-1.5, 0.0], pout: 0.15, ..Z })
            .body(0.5, 0.4, Z),
        4 => {
            let x = d.below(2);
            let mut up = [0.6, 0.6];
            up[x] = 4.2 * k;
            let mut down = [0.0, 0.0];
            down[x] = -1.2;
            let r = if x == 0 { 1.0 } else { -1.0 };
            Score::new(1.9)
                .body(0.0, 0.3, Look { shoulder: up, roll: -3.0 * r, neck: [0.0, -1.5 * r], ..Z })
                .body(0.5, 0.35, Look { shoulder: down, roll: 1.5 * r, ..Z })
                .body(1.1, 0.5, Z)
        }
        5 => {
            let t = d.within(1.2, 3.0);
            Score::new(t + 0.9)
                .eyes(0.0, At::Hands, d.within(0.45, 0.8))
                .body(0.1, 0.5, Look { pitch: 2.0, lid: [-0.05; 2], ..Z })
                .eyes_free(t)
                .body(t, 0.5, Z)
        }
        6 => Score::new(3.4)
            .body(0.0, 0.7, Look { breath: 1.0, shoulder: [2.4, 2.4], pitch: -2.0, lid: [-0.08; 2], flare: 0.4, ..Z })
            .body(
                0.85,
                0.9,
                Look { breath: -0.7, shoulder: [-1.8, -1.8], pitch: 3.0, lean: [1.5, 0.0], pout: 0.18, ..Z },
            )
            .body(2.3, 0.9, Z),
        7 => {
            // Two or three with the fingers of one hand. They do not know that they do it.
            let mut c = Score::new(1.8);
            for i in 0..2 + d.below(2) {
                let t = 0.34 * i as f32;
                c = stir(c, s, free, t, 0.12, [0.0, 0.5, 0.0], 13.0);
                let h = s.hands[free];
                c = c.hand_by(free, t + 0.15, 0.1, h, Pace::Fall);
            }
            c.home(free, 1.2, 0.2)
        }
        8 => {
            let x = side(d) * d.within(4.0, 7.0) * k;
            let t = d.within(2.0, 4.5);
            Score::new(t + 0.8).body(0.0, 0.45, Look { roll: x, neck: [1.0, x * 0.3], ..Z }).body(t, 0.6, Z)
        }
        9 => {
            let l = Look { lid: [-1.1; 2], pitch: 2.5, press: 0.2, brow_out: [-0.1; 2], ..Z };
            let t = 0.45 + 0.5 * h.tired;
            Score::new(t + 0.8).body(0.0, 0.2, l).body(t, 0.18, Look { lid: [0.12; 2], brow_out: [0.35; 2], ..Z }).body(
                t + 0.35,
                0.4,
                Z,
            )
        }
        _ => {
            // The hands find another place for a while, close by.
            let t = d.within(2.5, 5.0);
            let by = [d.within(-1.8, 1.4), 0.0, d.within(-1.2, 1.6)];
            let turn = d.within(-9.0, 9.0);
            let h = s.alone[free].moved(by).tipped(0.0, turn, 0.0).with(RELAX);
            if s.pencil && free == 0 || s.hands[free].on != On::Room {
                return Score::new(0.1);
            }
            Score::new(t + 0.8).hand(free, 0.0, 0.45, h).home(free, t, 0.5)
        }
    }
}
