//! What lies on the table and what is in somebody's hand.

use crate::{laid, room};
use glam::{Mat4, Quat, Vec3, vec3};
use interp_sim::Who;
use interp_stage::Thing as Real;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Between two points: `at` carries its tip to the origin and the shaft along +y.
    Pencil,
    /// Worn on the head: `at` is the skull. In a hand: wherever it is held, in the same space of its own.
    Glasses,
    /// Standing on its own bottom, 7 high and 3.5 round.
    CupHers,
    CupHis,
    /// A piece of bread, the size of a fist.
    Bread,
    /// Held by its handle, which is the origin; the spout points along +x (`room::SPOUT`). `amount` is how far it
    /// is tipped, in radians: `at` has that in it already. From `room::TIPPED` on it pours.
    Kettle,
    /// The cover of the folder with the sheet on it. `amount` is how far it is lifted, in radians.
    Folder,
    /// The top sheet of the pad. `amount` is how far it is turned over, 0 to 1.
    Page,
    /// A loose paper, 14 by 10, lying in its own xz plane. `amount` is how many of its two folds are made.
    Sheet,
}

/// Something that is not where it always is. What is not listed is at home: see `home`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub kind: Kind,
    /// Room space.
    pub at: Mat4,
    pub amount: f32,
}

/// What a gesture does with a thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handling {
    /// The hand of this side has it now.
    Take(Kind, usize),
    /// Back home, or where it is.
    Leave(Kind),
    /// It is changed by hand: to this amount, over so many seconds.
    Turn(Kind, f32, f32),
    /// It is there from now on, at this place.
    Bring(Kind, [f32; 3]),
    Gone(Kind),
    /// The whole body turns its back to the table, or comes round again, in so many seconds. It lasts.
    Turned(bool, f32),
    /// The water runs, or stops.
    Tap(bool),
}

/// A pencil from its two ends.
pub fn between(tip: Vec3, end: Vec3) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, (end - tip).normalize()), tip)
}

/// Where a thing is when nobody has touched it.
pub fn home(k: Kind) -> Mat4 {
    let t = Mat4::from_translation;
    match k {
        Kind::Pencil => {
            let (a, b) = room::pencil_down();
            between(a, b)
        }
        Kind::Glasses => Mat4::IDENTITY,
        Kind::CupHers => laid::place(Real::ChippedCup),
        Kind::CupHis => laid::place(Real::Water),
        Kind::Bread => t(vec3(-3.0, 2.2, 6.0)),
        Kind::Kettle => room::kettle(Who::Inspector, room::KETTLE, 0.0),
        Kind::Folder => room::folder(),
        Kind::Page => room::pad(),
        Kind::Sheet => laid::place(Real::Sheet),
    }
}
