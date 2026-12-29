//! The night, acted.
//!
//! `night::Acting` is the way in: it is given the night as the simulation has it, the moment on the screen and
//! the time, and gives back a `night::Frame` with the pose of both people and the few things in the room that
//! change. It works in prints, twelve a second, and draws nothing.
//!
//! Inside, from the outside in: `night` decides who looks at whom and what lands on whom, `rest` how somebody
//! is when nothing happens, `idle` what they do then, `talk` how they speak, `gestures` what every word of the
//! content files looks like. `actor` puts all of it together into one body. `limb` and `body` take the hands
//! there without going through anything. `room` says where things stand.
//!
//! Everything is written for the person on the left of the picture and turned round for the other one.

pub mod actor;
pub mod body;
pub mod dice;
pub mod gestures;
pub mod hold;
pub mod idle;
pub mod limb;
pub mod look;
pub mod measure;
pub mod night;
pub mod rehearse;
pub mod rest;
pub mod room;
pub mod score;
pub mod shape;
pub mod sit;
pub mod talk;
pub mod things;
pub mod view;

pub use night::{Acting, Frame, Now};
pub use talk::Speech;
