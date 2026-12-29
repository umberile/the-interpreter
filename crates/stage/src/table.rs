//! The table: a board with a place cut out for each of the two who sit at it, so that hands can go down in front of
//! a belly and come up again. Whoever draws the room draws `TOP`, and the hands keep out of `wood`: the same board.
//! Room space: x to the right of the picture, y up from the board, z towards you, in centimetres.

use glam::{Vec2, Vec3, vec2, vec3};

/// How thick the board is. Its upper side is at height nothing.
pub const THICK: f32 = 3.0;
/// Where it begins on your side of them, to the left and right of both.
const LINE: f32 = 17.5;
/// Its edge in front of him, from the near end to the far one, and in front of her.
const HIS: [Vec2; 2] = [vec2(-48.1, LINE), vec2(-12.0, -19.8)];
const HERS: [Vec2; 2] = [vec2(47.0, LINE), vec2(21.7, -8.7)];
/// Behind the two edges it goes on to the far side. Beside her stands the recorder.
const BACK: [Vec2; 3] = [vec2(-25.1, -34.0), vec2(29.1, -34.0), vec2(28.3, -13.4)];
const FRONT: f32 = 60.0;
const SIDE: f32 = 160.0;

/// All the way round.
pub const OUTLINE: [Vec2; 11] = [
    vec2(-SIDE, FRONT),
    vec2(SIDE, FRONT),
    vec2(SIDE, LINE),
    HERS[0],
    HERS[1],
    BACK[2],
    BACK[1],
    BACK[0],
    HIS[1],
    HIS[0],
    vec2(-SIDE, LINE),
];
const fn up(p: Vec2) -> Vec3 {
    vec3(p.x, 0.0, p.y)
}
/// Its upper side in four-cornered pieces.
pub const TOP: [[Vec3; 4]; 4] = [
    [up(OUTLINE[0]), up(OUTLINE[1]), up(OUTLINE[2]), up(OUTLINE[10])],
    [up(HIS[0]), up(HERS[0]), up(HERS[1]), up(HIS[1])],
    [up(HIS[1]), up(HERS[1]), up(BACK[2]), up(BACK[1])],
    [up(BACK[0]), up(HIS[1]), up(BACK[1]), up(BACK[1])],
];

/// How far a place is from the edge, seen from above: positive over the wood, negative beside it.
pub fn over(p: Vec3) -> f32 {
    // Far in the middle of it nobody wants to know exactly.
    if p.z > LINE + 12.0 && p.z < FRONT - 12.0 && p.x.abs() < SIDE - 12.0 {
        return 12.0;
    }
    let q = vec2(p.x, p.z);
    let (mut near, mut inside) = (f32::MAX, false);
    let mut a = OUTLINE[OUTLINE.len() - 1];
    for b in OUTLINE {
        let (e, w) = (b - a, q - a);
        near = near.min((w - e * (w.dot(e) / e.length_squared()).clamp(0.0, 1.0)).length_squared());
        if (a.y > q.y) != (b.y > q.y) && w.x * e.y.abs() < e.x * w.y * e.y.signum() {
            inside = !inside;
        }
        a = b;
    }
    if inside { near.sqrt() } else { -near.sqrt() }
}
/// How far a place is from the board. Negative inside.
pub fn wood(p: Vec3) -> f32 {
    let (side, high) = (-over(p), p.y.max(-THICK - p.y));
    if side > 0.0 && high > 0.0 { side.hypot(high) } else { side.max(high) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_drawn_is_where_the_hands_stop() {
        let inside = |q: &[Vec3; 4], p: Vec3| {
            let mut a = q[3];
            q.iter().all(|b| {
                let (e, w) = (*b - a, p - a);
                a = *b;
                e.x * w.z - e.z * w.x <= 1e-3
            })
        };
        for i in -80..80 {
            for k in -40..64 {
                let p = vec3(i as f32 * 0.93 + 0.11, 0.0, k as f32 * 0.91 + 0.07);
                let drawn = TOP.iter().any(|q| inside(q, p));
                let far = over(p);
                assert!(drawn == (far > 0.0) || far.abs() < 0.01, "{p}: {drawn}, {far}");
            }
        }
        assert!(wood(vec3(-40.0, -1.0, 30.0)) < 0.0 && wood(vec3(-40.0, -4.0, 30.0)) > 0.9);
        assert!(wood(vec3(-45.0, -1.0, -5.0)) > 5.0);
    }
}
