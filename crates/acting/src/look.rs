//! How somebody holds themselves and what their face does, as numbers that can be added and mixed.
//!
//! Everything in this crate is written for the person on the left of the picture and turned round for the
//! other one. Pairs are `[far, near]` as seen from your chair. Angles that turn are positive away from you,
//! towards the other person, and negative towards you.

use interp_sim::Who;
use interp_stage::chr::{Arm, Pose};

macro_rules! look {
    ($($one:ident)* ; $($two:ident)*) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Look { $(pub $one: f32,)* $(pub $two: [f32; 2],)* }
        impl Look {
            pub const ZERO: Look = Look { $($one: 0.0,)* $($two: [0.0; 2],)* };
            pub fn zip(&self, o: &Look, f: impl Fn(f32, f32) -> f32) -> Look {
                Look { $($one: f(self.$one, o.$one),)* $($two: [f(self.$two[0], o.$two[0]), f(self.$two[1], o.$two[1])],)* }
            }
            /// Every number with its name, for tests and reports.
            pub fn each(&self, mut f: impl FnMut(&'static str, f32)) {
                $(f(stringify!($one), self.$one);)*
                $(f(stringify!($two), self.$two[0]); f(stringify!($two), self.$two[1]);)*
            }
        }
    };
}
look! {
    yaw pitch roll frown wide jaw press upper_lip pout cheek flare twist breath ;
    neck brow_in brow_out lid lower corner shoulder lean
}

impl Look {
    pub fn mix(&self, o: &Look, t: f32) -> Look {
        self.zip(o, |a, b| a + (b - a) * t)
    }
    pub fn plus(&self, o: &Look, k: f32) -> Look {
        self.zip(o, |a, b| a + b * k)
    }
    /// What has to be added to `o` to get this.
    pub fn less(&self, o: &Look) -> Look {
        self.zip(o, |a, b| a - b)
    }
    /// The same body with that much of another face.
    pub fn spoken(&self, face: &Look, t: f32) -> Look {
        let m = self.mix(face, t);
        Look {
            roll: self.roll + (face.roll - self.roll) * t * 0.6,
            brow_in: m.brow_in,
            brow_out: m.brow_out,
            frown: m.frown,
            lid: m.lid,
            lower: m.lower,
            corner: m.corner,
            pout: m.pout,
            press: m.press,
            upper_lip: m.upper_lip,
            wide: m.wide,
            ..*self
        }
    }
    /// Turned round for the person on the right, and back: `neck[1]` and `lean[1]` are sideways angles.
    pub fn turned(&self) -> Look {
        let s = |p: [f32; 2]| [p[1], p[0]];
        Look {
            yaw: -self.yaw,
            roll: -self.roll,
            twist: -self.twist,
            neck: [self.neck[0], -self.neck[1]],
            lean: [self.lean[0], -self.lean[1]],
            brow_in: s(self.brow_in),
            brow_out: s(self.brow_out),
            lid: s(self.lid),
            lower: s(self.lower),
            corner: s(self.corner),
            shoulder: s(self.shoulder),
            ..*self
        }
    }
    pub fn pose(&self, who: Who, gaze: [f32; 2], arm: [Arm; 2]) -> Pose {
        let l = if who == Who::Inspector { self.turned() } else { *self };
        Pose {
            yaw: l.yaw,
            pitch: l.pitch,
            roll: l.roll,
            neck: l.neck,
            brow_in: l.brow_in,
            brow_out: l.brow_out,
            frown: l.frown,
            lid: l.lid,
            lower: l.lower,
            gaze,
            corner: l.corner,
            wide: l.wide,
            jaw: l.jaw,
            press: l.press,
            upper_lip: l.upper_lip,
            pout: l.pout,
            cheek: l.cheek,
            flare: l.flare,
            shoulder: l.shoulder,
            lean: l.lean,
            twist: l.twist,
            breath: l.breath,
            arm,
        }
    }
}

const Z: Look = Look::ZERO;

/// The states a body can be in for a while. The numbers are those of the mock-up's expression sheet, with
/// the direction of the head left out: that belongs to what they are looking at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Patience,
    Fear,
    Doubt,
    Anger,
    Grief,
    Relief,
}
pub const MOODS: [Mood; 6] = [Mood::Fear, Mood::Doubt, Mood::Patience, Mood::Anger, Mood::Grief, Mood::Relief];

pub fn mood(who: Who, m: Mood) -> Look {
    if who == Who::Prisoner {
        match m {
            Mood::Patience => Look {
                pitch: 4.,
                neck: [11., 0.],
                brow_in: [0.1; 2],
                lid: [0.82, 0.80],
                lower: [0.8; 2],
                corner: [0.02, 0.05],
                lean: [2., 0.],
                breath: 0.2,
                ..Z
            },
            Mood::Fear => Look {
                pitch: 5.,
                roll: 5.,
                neck: [10., 4.],
                brow_in: [1.45, 1.35],
                brow_out: [0.5, 0.45],
                frown: 0.6,
                lid: [1.75, 1.7],
                lower: [1.28, 1.22],
                corner: [-0.8, -0.85],
                wide: 0.5,
                jaw: 0.16,
                press: 0.1,
                flare: 0.9,
                shoulder: [8.5, 9.5],
                lean: [2., 0.],
                breath: 0.6,
                ..Z
            },
            Mood::Doubt => Look {
                pitch: -5.,
                roll: -11.,
                neck: [6., -5.],
                brow_in: [-0.9, 0.5],
                brow_out: [-0.8, 1.7],
                frown: 0.55,
                lid: [0.52, 0.95],
                lower: [0.42, 0.70],
                corner: [0.4, -0.95],
                wide: -0.6,
                press: 0.4,
                pout: 0.9,
                upper_lip: 0.25,
                shoulder: [0.5, 4.0],
                lean: [-2., 3.],
                breath: 0.2,
                ..Z
            },
            Mood::Anger => Look {
                pitch: 1.,
                roll: -4.,
                neck: [25., 0.],
                brow_in: [-1.45, -1.5],
                brow_out: [-0.35, -0.3],
                frown: 1.4,
                lid: [1.0, 1.0],
                lower: [0.55, 0.55],
                corner: [-0.5, -0.55],
                wide: 0.45,
                jaw: 0.05,
                press: 0.9,
                upper_lip: 0.6,
                cheek: 0.4,
                flare: 1.5,
                shoulder: [5.5, 5.5],
                lean: [10., -2.],
                breath: 0.5,
                ..Z
            },
            Mood::Grief => Look {
                pitch: 14.,
                roll: 9.,
                neck: [24., 6.],
                brow_in: [1.65, 1.55],
                brow_out: [-1.0, -1.0],
                frown: 0.95,
                lid: [0.42, 0.40],
                lower: [0.6, 0.6],
                corner: [-1.35, -1.25],
                wide: 0.35,
                jaw: 0.06,
                upper_lip: 0.3,
                pout: 1.0,
                cheek: 0.5,
                flare: 0.5,
                shoulder: [-1.5, 0.5],
                lean: [9., 0.],
                breath: -0.3,
                ..Z
            },
            Mood::Relief => Look {
                pitch: -6.,
                roll: 4.,
                neck: [8., 2.],
                brow_in: [0.55, 0.5],
                brow_out: [0.5, 0.5],
                lid: [0.55, 0.55],
                lower: [0.5, 0.5],
                corner: [0.55, 0.5],
                jaw: 0.12,
                pout: 0.1,
                cheek: 0.25,
                flare: 0.2,
                shoulder: [-3.0, -3.0],
                lean: [-1., 0.],
                breath: 0.5,
                ..Z
            },
        }
    } else {
        // Written as seen from herself, then turned round.
        let own = match m {
            Mood::Patience => Look {
                pitch: 5.,
                neck: [5., 0.],
                brow_in: [0.05, 0.05],
                brow_out: [0.1, 0.1],
                lid: [0.80, 0.80],
                lower: [0.75, 0.75],
                corner: [0.1, 0.1],
                press: 0.1,
                lean: [2., 0.],
                breath: 0.2,
                ..Z
            },
            Mood::Fear => Look {
                pitch: -1.,
                roll: -5.,
                neck: [0., -3.],
                brow_in: [1.35, 1.3],
                brow_out: [0.85, 0.9],
                frown: 0.4,
                lid: [1.45, 1.4],
                lower: [1.12, 1.08],
                corner: [-0.7, -0.75],
                wide: 0.4,
                jaw: 0.14,
                flare: 0.8,
                shoulder: [6.0, 6.0],
                lean: [-5., 0.],
                breath: 0.6,
                ..Z
            },
            Mood::Doubt => Look {
                pitch: 9.,
                roll: 12.,
                neck: [7., 6.],
                brow_in: [0.9, -0.9],
                brow_out: [1.9, -0.7],
                frown: 0.45,
                lid: [0.96, 0.50],
                lower: [0.75, 0.45],
                corner: [0.55, -0.9],
                wide: -0.5,
                press: 0.5,
                pout: 0.6,
                shoulder: [0.0, 1.5],
                lean: [1., 0.],
                breath: 0.2,
                ..Z
            },
            Mood::Anger => Look {
                pitch: 3.,
                roll: 2.,
                neck: [16., 0.],
                brow_in: [-1.45, -1.4],
                brow_out: [0.5, 0.55],
                frown: 1.3,
                lid: [0.98, 0.98],
                lower: [0.5, 0.5],
                corner: [-0.9, -0.9],
                wide: 0.2,
                press: 1.3,
                upper_lip: 0.4,
                pout: 0.5,
                cheek: 0.25,
                flare: 1.4,
                shoulder: [3.0, 3.0],
                lean: [10., 0.],
                breath: 0.4,
                ..Z
            },
            Mood::Grief => Look {
                pitch: 13.,
                roll: 9.,
                neck: [14., 5.],
                brow_in: [1.5, 1.4],
                brow_out: [-0.8, -0.8],
                frown: 0.75,
                lid: [0.40, 0.40],
                lower: [0.6, 0.55],
                corner: [-1.25, -1.15],
                wide: 0.2,
                jaw: 0.03,
                pout: 1.0,
                cheek: 0.4,
                flare: 0.3,
                shoulder: [-1.0, 0.0],
                lean: [8., 0.],
                breath: -0.2,
                ..Z
            },
            Mood::Relief => Look {
                pitch: -4.,
                roll: -4.,
                neck: [1., -2.],
                brow_in: [0.5, 0.5],
                brow_out: [0.6, 0.6],
                lid: [0.55, 0.55],
                lower: [0.5, 0.5],
                corner: [0.45, 0.40],
                wide: -0.1,
                jaw: 0.08,
                pout: 0.1,
                cheek: 0.25,
                flare: 0.2,
                shoulder: [-2.5, -2.5],
                lean: [-4., 0.],
                breath: 0.5,
                ..Z
            },
        };
        own.turned()
    }
}
