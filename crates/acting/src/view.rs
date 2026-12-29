//! From what is acted to what the stage prints.

use crate::night::Frame;
use crate::things::{self, Kind};
use glam::Mat4;
use interp_sim::*;
use interp_stage::{Hold, Place, Room, Thing, View};

/// What the stage has for an item of the content files, by what it is called there.
pub fn thing(item: &Item) -> Thing {
    let title = item.title.to_lowercase();
    let has = |w: &str| title.split(|c: char| !c.is_alphanumeric()).any(|t| t == w);
    let list: [(&[&str], Thing); 9] = [
        (&["note", "page", "statement"], Thing::Letter),
        (&["receipt", "bill"], Thing::Receipt),
        (&["slip", "form", "card"], Thing::Sheet),
        (&["unsigned", "typed", "report", "order", "certificate"], Thing::Typed),
        (&["letter"], Thing::Letter),
        (&["tin", "lid"], Thing::Tin),
        (&["shoes"], Thing::Shoes),
        (&["soup", "bowl"], Thing::Soup),
        (&["bread", "loaf"], Thing::Bread),
    ];
    list.iter().find(|(words, _)| words.iter().any(|w| has(w))).map(|l| l.1).unwrap_or(Thing::Sheet)
}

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

/// One print as the stage wants it. `items` are those of the script.
pub fn view(f: &Frame, items: &[Item]) -> View {
    let mut room = bare();
    room.minutes = f.clock;
    room.recording = f.tape;
    room.reels = f.reel;
    room.chin = f.ink;
    // A new page is empty.
    room.lines = f.lines % crate::room::PAD_LINES as f32;
    for (item, at) in &f.papers {
        room.put_at(items.get(*item).map(thing).unwrap_or(Thing::Sheet), *at);
    }
    put(&mut room, &f.things);
    View { people: f.pose, holds: [[Hold::Nothing; 2]; 2], room }
}
