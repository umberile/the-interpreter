//! From what is acted to what the stage prints.

use crate::night::Frame;
use crate::things::{self, Kind};
use glam::Mat4;
use interp_stage::{Hold, Place, Room, Thing, View};

/// What the stage calls a thing that is handled.
fn stage(kind: Kind) -> Thing {
    match kind {
        Kind::Pencil => Thing::Pencil,
        Kind::Glasses => Thing::Glasses,
        Kind::CupHers => Thing::ChippedCup,
        Kind::CupHis => Thing::Water,
        Kind::Bread => Thing::Bread,
        Kind::Kettle => Thing::Kettle,
        Kind::Folder => Thing::Folder,
        Kind::Page => Thing::Pad,
        Kind::Sheet => Thing::Sheet,
    }
}

/// The room with nothing of the night in it yet: their cups, her folder with the pad and the pencil on it, the
/// kettle on the stove, your own notebook.
pub fn bare() -> Room {
    let mut r = Room::default();
    for t in [Thing::ChippedCup, Thing::Pencil, Thing::Notebook] {
        r.put(t);
    }
    r
}

/// Put down what is in somebody's hand, or not where it always is.
pub fn put(r: &mut Room, moved: &[things::Thing]) {
    for t in moved {
        let mut at = t.at;
        if t.kind == Kind::Bread {
            // A piece of it, not the loaf.
            at *= Mat4::from_scale(glam::Vec3::splat(0.42));
        }
        r.put_at(stage(t.kind), Place::from(at).amount(if t.kind == Kind::Pencil { 0.0 } else { t.amount }));
    }
}

/// One print as the stage wants it.
pub fn view(f: &Frame) -> View {
    let mut room = bare();
    room.minutes = f.clock;
    room.recording = f.tape;
    room.reels = f.reel;
    room.chin = f.ink;
    // A new page is empty.
    room.lines = f.lines % crate::room::PAD_LINES as f32;
    (room.tower, room.steam, room.drift) = (f.tower, f.steam, f.drift);
    for (thing, at) in &f.laid {
        room.put_at(*thing, *at);
    }
    put(&mut room, &f.things);
    View { people: f.pose, holds: [[Hold::Nothing; 2]; 2], room }
}
