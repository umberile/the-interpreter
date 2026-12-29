//! How something is said: what the writing asks for, and on top of it what the night has done to whoever says it.

/// Matches the tones and signs in the content.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Manner {
    #[default]
    Plain,
    Gentle,
    Cold,
    Hard,
    Pleading,
    Bitter,
    Warm,
    Afraid,
    Mocking,
    Formal,
    Weeping,
    Laughing,
}

impl Manner {
    pub const ALL: [Manner; 12] = [
        Manner::Plain,
        Manner::Gentle,
        Manner::Cold,
        Manner::Hard,
        Manner::Pleading,
        Manner::Bitter,
        Manner::Warm,
        Manner::Afraid,
        Manner::Mocking,
        Manner::Formal,
        Manner::Weeping,
        Manner::Laughing,
    ];
}

/// The state somebody is in, each part 0 to 1. It colours every line until it changes.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Mood {
    pub anger: f32,
    pub fear: f32,
    pub grief: f32,
    pub tired: f32,
    pub warm: f32,
}

/// Everything about how a line is said.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct How {
    pub manner: Manner,
    pub mood: Mood,
    /// How much of the manner: 1 is all of it. Somebody who repeats another's words takes less.
    pub share: f32,
    /// Under the breath: no voice at all, only air.
    pub whisper: bool,
}

impl Default for How {
    fn default() -> How {
        How { manner: Manner::Plain, mood: Mood::default(), share: 1.0, whisper: false }
    }
}

impl From<Manner> for How {
    fn from(manner: Manner) -> How {
        How { manner, ..How::default() }
    }
}

/// What the throat makes of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way {
    /// Faster is more.
    pub pace: f32,
    /// How long the silences are.
    pub rest: f32,
    /// Semitones up.
    pub pitch: f32,
    /// How far the pitch moves.
    pub range: f32,
    /// How far a sentence sinks to its end.
    pub sink: f32,
    /// Decibels.
    pub loud: f32,
    /// Air beside the voice.
    pub air: f32,
    /// Loose is below 0, tight above.
    pub press: f32,
    /// A shake in the voice.
    pub shake: f32,
    pub rough: f32,
    pub creak: f32,
    /// Decibels on the consonants.
    pub bite: f32,
    /// Lips drawn back: everything rings a little higher.
    pub smile: f32,
    /// Strong syllables drawn out.
    pub drawl: f32,
}

const PLAIN: Way = Way {
    pace: 1.0,
    rest: 1.0,
    pitch: 0.0,
    range: 1.0,
    sink: 1.0,
    loud: 0.0,
    air: 0.0,
    press: 0.0,
    shake: 0.0,
    rough: 0.0,
    creak: 0.0,
    bite: 0.0,
    smile: 0.0,
    drawl: 0.0,
};

impl Manner {
    fn way(self) -> Way {
        match self {
            Manner::Plain => PLAIN,
            Manner::Gentle => Way {
                pace: 0.9,
                rest: 1.2,
                pitch: -0.6,
                range: 0.85,
                sink: 0.8,
                loud: -4.5,
                air: 0.10,
                press: -0.5,
                bite: -4.0,
                ..PLAIN
            },
            Manner::Cold => Way {
                pace: 0.94,
                rest: 1.35,
                pitch: -2.0,
                range: 0.4,
                sink: 0.8,
                loud: -1.0,
                press: 0.3,
                creak: 0.3,
                bite: 1.5,
                ..PLAIN
            },
            Manner::Hard => Way {
                pace: 1.06,
                rest: 0.7,
                pitch: 3.6,
                range: 1.35,
                sink: 1.1,
                loud: 5.0,
                press: 0.65,
                rough: 0.8,
                bite: 2.5,
                ..PLAIN
            },
            Manner::Pleading => Way {
                pace: 1.02,
                rest: 0.85,
                pitch: 3.0,
                range: 1.5,
                sink: 0.35,
                loud: 0.5,
                air: 0.08,
                press: -0.1,
                shake: 0.35,
                bite: -1.0,
                drawl: 0.18,
                ..PLAIN
            },
            Manner::Bitter => Way {
                pace: 0.9,
                rest: 1.15,
                pitch: -1.2,
                range: 1.15,
                sink: 1.35,
                loud: 0.0,
                press: 0.6,
                rough: 0.6,
                creak: 0.6,
                bite: 2.0,
                drawl: 0.15,
                ..PLAIN
            },
            Manner::Warm => Way {
                pace: 0.92,
                rest: 1.05,
                pitch: 0.8,
                range: 1.4,
                sink: 0.8,
                loud: -1.5,
                air: 0.05,
                press: -0.35,
                bite: -2.0,
                smile: 0.03,
                drawl: 0.08,
                ..PLAIN
            },
            Manner::Afraid => Way {
                pace: 1.16,
                rest: 0.75,
                pitch: 4.0,
                range: 0.7,
                sink: 0.4,
                loud: -3.5,
                air: 0.14,
                press: 0.15,
                shake: 0.65,
                rough: 0.8,
                ..PLAIN
            },
            Manner::Mocking => Way {
                pace: 0.93,
                pitch: 1.6,
                range: 1.9,
                sink: 0.9,
                loud: 1.0,
                press: 0.15,
                bite: 1.0,
                smile: 0.04,
                drawl: 0.3,
                ..PLAIN
            },
            Manner::Formal => {
                Way { pace: 0.88, rest: 1.3, pitch: -0.6, range: 0.65, loud: 1.0, press: 0.15, bite: 2.5, ..PLAIN }
            }
            Manner::Weeping => Way {
                pace: 0.84,
                rest: 1.35,
                pitch: 3.0,
                range: 1.1,
                sink: 0.7,
                loud: -2.0,
                air: 0.20,
                press: -0.35,
                shake: 1.0,
                rough: 1.6,
                creak: 0.4,
                bite: -2.0,
                ..PLAIN
            },
            Manner::Laughing => Way {
                pace: 1.05,
                rest: 0.9,
                pitch: 3.4,
                range: 1.6,
                sink: 0.8,
                loud: 1.5,
                air: 0.12,
                press: -0.15,
                rough: 0.5,
                smile: 0.06,
                ..PLAIN
            },
        }
    }
}

impl How {
    pub(crate) fn way(&self) -> Way {
        let (w, m, s) = (self.manner.way(), self.mood, self.share);
        let part = |x: f32, plain: f32| plain + (x - plain) * s;
        Way {
            pace: part(w.pace, 1.0) * (1.0 + 0.05 * m.anger + 0.08 * m.fear - 0.10 * m.grief - 0.07 * m.tired),
            rest: part(w.rest, 1.0) * (1.0 - 0.2 * m.anger - 0.1 * m.fear + 0.35 * m.grief + 0.25 * m.tired),
            pitch: part(w.pitch, 0.0) + 1.8 * m.anger + 2.0 * m.fear - 1.0 * m.grief - 0.8 * m.tired + 0.4 * m.warm,
            range: part(w.range, 1.0)
                * (1.0 + 0.25 * m.anger - 0.2 * m.fear - 0.25 * m.grief - 0.2 * m.tired + 0.2 * m.warm),
            sink: part(w.sink, 1.0) * (1.0 - 0.3 * m.fear + 0.1 * m.tired),
            loud: part(w.loud, 0.0) + 3.0 * m.anger - 1.5 * m.fear - 2.0 * m.grief - 1.0 * m.tired - 0.5 * m.warm,
            air: part(w.air, 0.0) + 0.05 * m.fear + 0.07 * m.grief + 0.03 * m.warm + 0.02 * m.tired,
            press: part(w.press, 0.0) + 0.4 * m.anger + 0.1 * m.fear - 0.2 * m.grief - 0.25 * m.warm,
            shake: part(w.shake, 0.0) + 0.4 * m.fear + 0.15 * m.grief,
            rough: part(w.rough, 0.0) + 0.4 * m.anger + 0.5 * m.fear + 0.4 * m.grief,
            creak: part(w.creak, 0.0) + 0.3 * m.grief + 0.4 * m.tired,
            bite: part(w.bite, 0.0) + 1.5 * m.anger - m.grief - m.tired,
            smile: part(w.smile, 0.0) + 0.015 * m.warm,
            drawl: part(w.drawl, 0.0),
        }
    }
}
