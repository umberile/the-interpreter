//! With their back to the table: she goes to the stove behind her, takes the kettle to the tap beside it and stays
//! there, busy, until the night says that she turns back. No end is written into this. Whoever thinks for an hour
//! sees her back for an hour.
//!
//! Places and directions here are those of the room (x to the right, y up, z towards you), because all of this is on
//! one side of it. `there` turns them round for the rest of the crate.

use crate::dice::Dice;
use crate::gestures::{Scene, lay_pencil};
use crate::hold::{BAIL, By, Hold, On, hold};
use crate::look::Look;
use crate::room;
use crate::score::{At, Cue, Pace, Score};
use crate::shape::*;
use crate::sit::Sit;
use crate::things::{Handling::*, Kind};
use glam::{Vec3, vec3};
use interp_sim::Who;
use interp_stage::hand::HandPose;

const Z: Look = Look::ZERO;
const FAR: usize = 0;
const NEAR: usize = 1;

/// What is added to how somebody sits when they have turned their back: the trunk goes round on the chair, by way of
/// your side, until there is no face left to see.
pub const BEHIND: Look = Look { twist: -142.0, lean: [6.0, 0.0], neck: [7.0, 0.0], pitch: 5.0, ..Z };
/// How long it takes them to turn, in seconds.
pub const ROUND: f32 = 1.4;

/// And how long until they are back when they have to hurry.
pub const HURRY: f32 = 1.55;

/// A place of the room as somebody on the left would have it.
fn there(who: Who, by: By, at: Vec3, fingers: Vec3, back: Vec3, pose: HandPose) -> Hold {
    let q = |v: Vec3| if who == Who::Inspector { room::turned(v) } else { v }.to_array();
    hold(On::Room, by, q(at), q(fingers), q(back), pose)
}
/// Her hand on the kettle where it stands, and with it at the tap.
fn standing(who: Who) -> Hold {
    there(who, BAIL, room::KETTLE, vec3(0.62, 0.05, -0.78), vec3(-0.10, 0.99, 0.10), GRIP)
}
/// The kettle under the tap, in the corner beside the stove. It is in front of her and you do not see it: you see that
/// the stove is empty and what her shoulders do.
fn under() -> Hold {
    hold(On::Chest, BAIL, [-6.5, -1.0, 27.0], [0.42, -0.30, 0.86], [0.05, 0.95, 0.30], GRIP)
}
/// The other hand, in front of her: on the tap, and on the edge of the sink when it has nothing to do.
fn on_tap() -> Hold {
    hold(On::Chest, By::Pinch, [4.0, 8.0, 31.0], [-0.42, 0.0, 0.90], [0.1, 0.95, 0.1], PINCH)
}
fn on_sink() -> Hold {
    hold(On::Chest, By::Wrist, [9.5, 2.0, 24.0], [-0.60, -0.15, 0.78], [0.1, 0.97, 0.15], REST)
}
/// In front of the chest, for the way round: there it comes along with the trunk and never crosses it.
fn along(side: usize) -> Hold {
    let k = if side == FAR { 1.0 } else { -1.0 };
    hold(On::Chest, By::Wrist, [9.0 * k, 5.0, 21.0], [-0.55 * k, 0.05, 0.83], [0.1 * k, 0.95, 0.2], RELAX)
}

/// Where the hands are for as long as the back is turned.
pub fn sit(who: Who) -> Sit {
    let hands = if who == Who::Inspector {
        [on_sink(), under()]
    } else {
        // He has nothing to do there. His hands are in front of him, where only the wall sees them.
        [1.0f32, -1.0]
            .map(|k| hold(On::Chest, By::Wrist, [8.0 * k, 3.0, 22.0], [-0.8 * k, -0.1, 0.6], [0.0, 1.0, 0.2], RELAX))
    };
    Sit { name: "with the back to the table", hands, over: None, alone: hands, pencil: false, arch: [0.0; 2] }
}
/// Where the eyes are meanwhile.
pub fn work(who: Who) -> At {
    let p = if who == Who::Inspector { vec3(60.0, 6.0, -25.0) } else { vec3(-70.0, 12.0, -40.0) };
    spot(who, p)
}
fn spot(who: Who, p: Vec3) -> At {
    At::Spot(if who == Who::Inspector { room::turned(p) } else { p })
}

/// To the stove, the kettle off it, round to the tap, and the water on. The tap opens 2.9 s after it begins.
pub fn goes(s: &Scene) -> Score {
    if s.who == Who::Prisoner {
        return Score::new(ROUND + 0.4).thing(0.1, Turned(true, ROUND)).eyes(0.0, work(s.who), 0.9);
    }
    let k = standing(s.who);
    let reach = Look { twist: -34.0, lean: [7.0, 0.0], shoulder: [0.0, 4.0], ..Z };
    let c = if s.pencil { lay_pencil(s) } else { Score::new(0.0) };
    let mut c = c.eyes(0.0, spot(s.who, room::KETTLE), 0.95).body(0.0, 0.25, Look { lean: [4.0, 0.0], ..Z });
    c.len = 3.6;
    c.thing(0.2, Turned(true, 1.15))
        .body(0.25, 0.9, reach)
        .hand(NEAR, 0.1, 0.45, along(NEAR))
        .hand(NEAR, 0.68, 0.55, k)
        .hand_by(FAR, 0.29, 0.34, along(FAR).moved([0.0, 3.0, 0.0]), Pace::Late)
        .hand(FAR, 1.3, 0.5, on_sink())
        .thing(1.27, Take(Kind::Kettle, NEAR))
        .hand(NEAR, 1.36, 0.3, k.moved([1.0, 4.0, 2.0]))
        .body(1.36, 0.3, Look { shoulder: [0.0, 6.0], ..reach })
        .hand_by(NEAR, 1.7, 0.7, under(), Pace::Late)
        .body(1.7, 0.7, Z)
        .eyes(1.7, work(s.who), 0.9)
        .hand(FAR, 2.1, 0.6, on_tap())
        .hand_by(FAR, 2.8, 0.25, on_tap().tipped(0.0, 0.0, -45.0), Pace::Soft)
        .body(2.75, 0.25, Look { shoulder: [4.0, 0.0], ..Z })
        .thing(2.88, Tap(true))
        .body(3.1, 0.4, Z)
        .home(FAR, 3.1, 0.5)
}

/// She has said that she goes and is on her way while you still translate it: a hand on the kettle, no more.
pub fn rises(s: &Scene) -> Score {
    let mut c = goes(s);
    if s.who == Who::Inspector {
        for h in &mut c.hands {
            h.retain(|c| c.at < 1.3);
        }
        c.body.retain(|c| c.at < 1.3);
        c.eyes.retain(|e| e.0 < 1.3);
        c.things.retain(|t| t.0 < 1.2);
        // It has been there for a while. What is in it is felt, not seen.
        c.len = 600.0;
    }
    c
}

/// She is there already, with a hand on it: the rest of `goes`, at the same time as there.
pub fn lifts(s: &Scene) -> Score {
    let mut c = goes(s);
    if s.who == Who::Inspector {
        let first = |t: f32| t < 1.2;
        for h in &mut c.hands {
            h.retain(|c| !first(c.at));
        }
        let turned = c.body.iter().rfind(|b| first(b.at)).map(|b| b.to).unwrap_or(Z);
        c.body.retain(|b| !first(b.at));
        c.body.insert(0, Cue { at: 0.0, over: 0.05, to: turned, pace: Pace::Soft });
        c.things.retain(|t| !first(t.0));
        c.hands[NEAR].insert(0, Cue { at: 0.0, over: 0.3, to: Some(standing(s.who)), pace: Pace::Soft });
        c.hands[FAR].insert(0, Cue { at: 0.0, over: 0.3, to: Some(along(FAR)), pace: Pace::Soft });
    }
    c
}

/// The water stops with it. A second and a half later the kettle stands on the stove. Then the clock, then the table,
/// and you last.
pub fn back(s: &Scene) -> Score {
    if s.who == Who::Prisoner {
        return Score::new(ROUND + 0.6).thing(0.1, Turned(false, ROUND)).eyes(0.0, At::Other, 0.9).eyes_free(ROUND);
    }
    let k = standing(s.who);
    let reach = Look { twist: -36.0, lean: [8.0, 0.0], shoulder: [0.0, 5.0], ..Z };
    Score::new(5.0)
        .hand(FAR, 0.0, 0.1, on_tap())
        .thing(0.0, Tap(false))
        .eyes(0.3, spot(s.who, room::KETTLE), 0.9)
        .body(0.35, 0.6, reach)
        .hand(NEAR, 0.35, 0.75, k.moved([1.0, 4.0, 2.0]))
        .hand_by(NEAR, 1.2, 0.27, k, Pace::Fall)
        .thing(1.5, Leave(Kind::Kettle))
        .hand(FAR, 0.7, 0.5, on_sink())
        .eyes(1.7, spot(s.who, room::CLOCK), 1.0)
        .body(1.65, 0.4, Look { twist: -30.0, lean: [-3.0, 0.0], pitch: -8.0, ..Z })
        .thing(2.5, Turned(false, 1.35))
        .body(2.5, 0.8, Look { lean: [-1.0, 0.0], shoulder: [2.0; 2], ..Z })
        .hand(NEAR, 2.0, 0.5, along(NEAR))
        .hand(FAR, 2.1, 0.5, along(FAR))
        .home(NEAR, 3.5, 0.55)
        .home(FAR, 3.4, 0.55)
        .eyes(2.6, At::You, 0.9)
        // Down on the chair, and there.
        .body(3.5, 0.45, Look { lean: [5.0, 0.0], shoulder: [-1.5; 2], ..Z })
        .body(4.1, 0.6, Z)
        .eyes_free(4.6)
        .away(0.35)
}
/// The same for somebody who has to be there at once, because they speak.
pub fn hurries(s: &Scene) -> Score {
    if s.who == Who::Prisoner {
        return back(s);
    }
    Score::new(1.9)
        .thing(0.0, Tap(false))
        .hand(NEAR, 0.0, 0.4, standing(s.who))
        .thing(0.45, Leave(Kind::Kettle))
        .thing(0.3, Turned(false, 1.2))
        .hand(NEAR, 0.5, 0.4, along(NEAR))
        .hand(FAR, 0.0, 0.4, along(FAR))
        .home(NEAR, 1.35, 0.5)
        .home(FAR, 1.2, 0.5)
}

/// What there is to do at a tap: small, and seen in the shoulders and the back of a head. They listen all the while.
pub fn busy(n: usize, d: &mut Dice, who: Who) -> Score {
    let side = if d.chance(0.5) { 1.0 } else { -1.0 };
    let t = d.within(1.4, 2.8);
    match n % 6 {
        // How much is in it.
        0 => Score::new(t + 1.0)
            .body(0.0, 0.45, Look { pitch: 9.0, neck: [7.0, 0.0], lean: [5.0, 1.0], shoulder: [1.0, 3.0], ..Z })
            .body(t, 0.6, Z),
        // The wall, because it is there.
        1 => Score::new(t + 0.9).body(0.0, 0.45, Look { pitch: -11.0, neck: [-5.0, 0.0], ..Z }).body(t, 0.6, Z),
        // An ear to the room. It is an ear and a cheek, and no more than that.
        2 => Score::new(t + 1.6)
            .body(0.0, 0.5, Look { yaw: 24.0, roll: -5.0, pitch: 2.0, neck: [0.0, 2.0], twist: 6.0, ..Z })
            .still(0.5, t + 0.6)
            .body(t + 0.7, 0.6, Z),
        // The weight on the other foot.
        3 => Score::new(t + 1.9)
            .body(
                0.0,
                0.5,
                Look { lean: [1.0, 4.0 * side], neck: [0.0, -2.0 * side], shoulder: [side * 2.0, -side * 2.0], ..Z },
            )
            .body(t + 0.9, 0.7, Z),
        // Less water, to hear better.
        4 if who == Who::Inspector => Score::new(2.2)
            .hand(FAR, 0.0, 0.5, on_tap())
            .hand(FAR, 0.6, 0.3, on_tap().tipped(0.0, 0.0, 30.0))
            .body(0.0, 0.5, Look { lean: [3.0, 0.0], shoulder: [5.0, 0.0], pitch: 3.0, ..Z })
            .home(FAR, 1.3, 0.5)
            .body(1.3, 0.6, Z),
        // Swills it out.
        _ if who == Who::Inspector => {
            let mut c = Score::new(2.3).body(0.0, 0.3, Look { shoulder: [0.0, 3.5], pitch: 4.0, ..Z });
            for i in 0..3 {
                let t = 0.25 + 0.4 * i as f32;
                c = c.hand(NEAR, t, 0.2, under().moved([1.6, 1.6, -1.0]));
                c = c.hand(NEAR, t + 0.2, 0.2, under().moved([-1.2, 0.6, 1.4]));
            }
            c.home(NEAR, 1.5, 0.4).body(1.5, 0.5, Z)
        }
        _ => Score::new(1.6).body(0.0, 0.4, Look { shoulder: [3.0; 2], breath: 0.6, ..Z }).body(0.6, 0.7, Z),
    }
}
