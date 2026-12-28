//! Two invented languages, the voices that speak them, and the sounds of the room.
//! Everything is made from arithmetic: there are no recordings.

pub mod phone;
pub mod speech;
pub mod synth;
pub mod tongue;

pub use speech::*;
pub use synth::{RATE, Voice};
pub use tongue::Tongue;
