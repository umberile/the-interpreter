//! Two invented languages, the voices that speak them, and the sounds of the room.
//! Everything is made from arithmetic: there are no recordings.

pub mod manner;
pub mod mix;
pub mod phone;
pub mod room;
pub mod speech;
pub mod synth;
pub mod tongue;
pub mod track;
mod tune;

pub use manner::{How, Manner, Mood};
pub use mix::{Mixer, gain};
pub use room::{Noises, noise};
pub use speech::*;
pub use synth::{RATE, Voice};
pub use tongue::Tongue;
pub use track::{Needle, Pen, Track};

/// A WAV file, 16 bits.
pub fn wav(x: &[f32], channels: u16) -> Vec<u8> {
    let n = (x.len() * 2) as u32;
    let rate = RATE as u32;
    let mut b = Vec::with_capacity(44 + x.len() * 2);
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    b.extend(channels.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 2 * channels as u32).to_le_bytes());
    b.extend((2 * channels).to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for s in x {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}
