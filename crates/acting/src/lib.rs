//! What two people do all night: how they sit, speak, listen and look, what their hands do with the things on the
//! table. It draws nothing.
//!
//! # Using it
//!
//! ```no_run
//! # use interp_acting::{Acting, Now, Speech};
//! # fn game(night: &interp_sim::Night, moment: usize, seconds: f32, mouth: &[interp_sound::Mouth], words: &[f32]) {
//! let mut acting = Acting::new(7); // the seed of the night: the same one moves in the same way
//!
//! // about twelve times a second, or at every refresh:
//! let speech = Speech { seconds: 3.2, mouth, words }; // when `moment` is spoken aloud, otherwise None
//! let view = acting.view(&Now { night, moment, since: seconds, speech: Some(speech) });
//! // stage.ask(view);
//! # }
//! ```
//!
//! `moment` is the number of the one of `night.moments` that is on the screen, and `since` how many seconds it has
//! been there. When all of them have been shown, `moment` is their number: then it is the player's turn, or the end.
//! What comes back is everything `interp_stage::Stage::ask` wants: both poses, what lies on the table and what is in
//! somebody's hand (as `Thing`s in their places: the hands close by themselves, so `holds` stays empty), the clock,
//! the recorder with its light and reels, the lamp, the window, the steam, the ink on her chin and the lines on her
//! pad. Between two prints it is the same view as before.
//!
//! - **Pause:** do not let `since` run on. Nothing else has to be said.
//! - **Click ahead:** the next `moment`, or one a few further on, with `since` at 0.
//! - **Another place in the night, a saved one, another night:** the same call. They sit there as they would, and
//!   the table is laid as it would be by then. The same place always opens with the same picture.
//!
//! For the sound, after `view`:
//! - `Acting::water` is true while the tap in the corner runs, `Acting::on_stove` while the kettle stands on the stove
//!   and not in her hand. Both hold for a night opened in the middle of it as well.
//! - `exactly::exactly(who, does, text)` is the word that is really played for a sentence of the page, and
//!   `gestures::gesture(word, &scene)` its score: `ink` is when a pencil writes in it and for how long, `things` when
//!   something is taken, put down or turned. Seconds after the word begins.
//! - The key of the recorder is under her finger from 0.5 to 1.1 s after `tape` begins.
//!
//! `Acting::doubting` says who is just showing that they do not believe you, for a sound or a pause in the text.
//! `Acting::last` has more than the stage wants to know, `Acting::at` takes a clock of its own. `rehearse` plays
//! whole nights by itself.
//!
//! # Inside
//!
//! From the outside in: `night` decides who looks at whom and what lands on whom, `laid` what the night has put on
//! the table, `rest` how somebody is when nothing happens, `idle` what they do then, `talk` how they speak,
//! `gestures` what every word of the content files looks like, `exactly` what a sentence beside such a word says more
//! exactly than the word, `stove` the time she has her back to the table. `actor` puts all of it together into one body, in
//! prints, twelve a second. `limb` and `body` take the hands there without going through anything. `room` says where
//! things stand, `view` puts it into the stage's words, `measure` finds what an eye would call wrong.
//!
//! Everything is written for the person on the left of the picture and turned round for the other one.

pub mod actor;
pub mod body;
pub mod dice;
pub mod exactly;
pub mod gestures;
pub mod hold;
pub mod idle;
pub mod laid;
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
pub mod stove;
pub mod talk;
pub mod things;
pub mod view;

pub use night::{Acting, Frame, Now};
pub use talk::Speech;
