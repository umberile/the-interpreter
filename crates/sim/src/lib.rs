//! The conversation and belief simulation of The Interpreter.
//! See `docs/SIMULATION.md`. No window, no clock, no floats, no randomness.

pub mod check;
pub mod mind;
pub mod night;
pub mod parse;
pub mod players;
pub mod record;
pub mod script;
pub mod trace;
pub mod world;

pub use mind::*;
pub use night::*;
pub use parse::{Problem, parse};
pub use script::*;
pub use world::*;
