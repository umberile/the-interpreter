//! Shapes a hand takes. Angles as in `interp_stage::hand`: for each finger the three joints and the spread,
//! for the thumb the swing across the palm, the roll, and its two joints. A spread away from the middle finger is
//! negative for the forefinger and positive for the other two; the other way round they close.

use interp_stage::hand::HandPose;
pub use interp_stage::hand::{CLAW, DRAPE, FIST, FLAT, GRIP, GRIPPING, PENCIL, RELAX, REST};

const fn h(f: [[f32; 4]; 4], t: [f32; 4]) -> HandPose {
    HandPose { f, t }
}
/// How her hand is turned while it writes, fingers and back: found by trying them all over the whole sheet. In
/// this one the pencil touches the paper, the wrist can follow, and you see the knuckles and the pencil standing.
pub const WRITE: [[f32; 3]; 2] = [[0.33, -0.15, 0.93], [0.67, 0.74, -0.09]];
/// The forefinger out, the others folded away.
pub const POINT: HandPose = h(
    [[0.10, 0.12, 0.08, 0.0], [1.15, 1.45, 0.7, 0.02], [1.25, 1.55, 0.8, -0.03], [1.25, 1.5, 0.8, -0.08]],
    [0.35, 0.35, 0.45, 0.55],
);
/// Round a cup, from the side.
pub const CUP: HandPose = h(
    [[0.55, 0.75, 0.45, 0.06], [0.62, 0.78, 0.45, 0.02], [0.70, 0.80, 0.45, -0.02], [0.78, 0.80, 0.45, -0.08]],
    [0.10, 0.55, 0.20, 0.40],
);
/// All of it open and the fingers apart.
pub const OPEN: HandPose = h(
    [[0.02, 0.12, 0.05, -0.12], [0.0, 0.10, 0.05, -0.03], [0.05, 0.12, 0.06, 0.07], [0.10, 0.16, 0.08, 0.18]],
    [-0.25, 0.0, -0.05, 0.05],
);
/// Palm up and offering: open, but nobody opens a hand quite flat.
pub const OFFER: HandPose = h(
    [[0.10, 0.22, 0.15, -0.09], [0.18, 0.32, 0.2, -0.02], [0.28, 0.42, 0.25, 0.05], [0.38, 0.50, 0.28, 0.14]],
    [-0.18, 0.05, 0.10, 0.15],
);
/// Laid against something: the face, the lamp.
pub const PALM: HandPose = h(
    [[0.22, 0.26, 0.15, -0.06], [0.20, 0.28, 0.16, -0.01], [0.24, 0.30, 0.16, 0.04], [0.30, 0.32, 0.18, 0.10]],
    [-0.05, 0.10, 0.10, 0.20],
);
/// Over the eyes, fingers together.
pub const COVER: HandPose = h(
    [[0.30, 0.40, 0.25, 0.02], [0.32, 0.42, 0.25, 0.0], [0.36, 0.44, 0.25, -0.02], [0.42, 0.46, 0.25, -0.04]],
    [0.05, 0.25, 0.20, 0.25],
);
/// Thumb and forefinger together, the others loose.
pub const PINCH: HandPose = h(
    [[0.70, 0.75, 0.35, 0.02], [0.75, 0.85, 0.45, 0.02], [0.80, 0.95, 0.5, -0.02], [0.80, 0.95, 0.5, -0.08]],
    [0.40, 0.50, 0.25, 0.45],
);
/// Fingers bent at the knuckles, thumb opposite: holding a chin.
pub const CHIN: HandPose = h(
    [[0.55, 0.85, 0.45, 0.02], [0.70, 1.15, 0.6, 0.0], [0.80, 1.25, 0.65, -0.02], [0.85, 1.25, 0.65, -0.05]],
    [0.05, 0.35, 0.15, 0.25],
);
/// `n` fingers up, the others under the thumb.
pub fn count(n: usize) -> HandPose {
    let mut p = POINT;
    // Spread, or they are one broad finger.
    let up = [[0.0, 0.08, 0.05, -0.20], [-0.02, 0.08, 0.05, -0.05], [0.02, 0.10, 0.06, 0.10], [0.05, 0.14, 0.08, 0.24]];
    for i in 0..4 {
        if i < n {
            p.f[i] = up[i];
        }
    }
    if n >= 5 {
        p.t = [-0.5, -0.1, -0.1, 0.0];
    }
    p
}
