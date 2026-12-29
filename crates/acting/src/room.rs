//! Where things stand that hands and eyes go to. Room space: x to the right of the picture, y up from the
//! table top, z towards you, in centimetres. Whoever draws the room should take the places from here, or
//! move them here: the hands go where these say.

use glam::{Mat4, Vec3, vec3};
use interp_sim::Who;

/// Between your eyes, and your mouth: you sit behind the camera.
pub const YOU: Vec3 = vec3(0.0, 42.0, 168.0);
pub const YOUR_MOUTH: Vec3 = vec3(0.0, 35.0, 166.0);
/// The window. He would have to turn his back to you to see it: he looks out to the same side, past you.
pub fn window(who: Who) -> Vec3 {
    if who == Who::Inspector { interp_stage::room::WINDOW } else { vec3(-150.0, 62.0, 108.0) }
}
/// The clock on the wall, over her head to the left.
pub const CLOCK: Vec3 = vec3(29.0, 46.5, -119.0);
/// The rim of the hanging lamp, and the middle of its shade.
pub const LAMP: Vec3 = vec3(1.5, 46.5, 6.0);
pub const LAMP_RADIUS: f32 = 9.3;
/// How far a place is from the outside of the lamp: a wide cone, open below, with a neck on it.
pub fn lamp(p: Vec3) -> f32 {
    let q = p - interp_stage::BULB;
    // Radius and height, from the rim up, as `props::scenery` turns it.
    const SHADE: [(f32, f32); 5] = [(9.3, 0.2), (9.0, 1.0), (3.0, 5.4), (1.7, 8.8), (0.6, 9.2)];
    let (r, y) = (q.x.hypot(q.z), q.y);
    // Every side of it is a plane that everything inside lies behind, near enough.
    let sides = SHADE.windows(2).map(|w| {
        let ((r0, y0), (r1, y1)) = (w[0], w[1]);
        let (dr, dy) = (r1 - r0, y1 - y0);
        let t = (((r - r0) * dr + (y - y0) * dy) / (dr * dr + dy * dy)).clamp(0.0, 1.0);
        let (a, b) = (r - r0 - dr * t, y - y0 - dy * t);
        let out = (r - r0) * dy - (y - y0) * dr;
        (a.hypot(b), out)
    });
    let (mut near, mut inside) = (f32::MAX, y > SHADE[0].1);
    for (n, (d, out)) in sides.enumerate() {
        near = near.min(d);
        let (y0, y1) = (SHADE[n].1, SHADE[n + 1].1);
        if y >= y0 && y <= y1 {
            inside &= out < 0.0;
        }
    }
    inside &= y < SHADE[4].1;
    // From below: the opening counts as closed. The bulb is hot.
    if y <= SHADE[0].1 {
        near = near.min(vec3((r - SHADE[0].0).max(0.0), SHADE[0].1 - y, 0.0).length());
    }
    if inside { -near.min(y - SHADE[0].1) } else { near }
}
/// The recorder: its own space is 33 wide, 7.2 high in front, 15 deep.
pub fn recorder() -> Mat4 {
    Mat4::from_translation(vec3(13.0, 0.0, -21.0)) * Mat4::from_rotation_y(-0.30) * Mat4::from_scale(Vec3::splat(0.78))
}
/// Its red light and the first of its three knobs.
pub fn tape_light() -> Vec3 {
    recorder().transform_point3(vec3(-12.4, 3.9, 8.0))
}
pub fn tape_knob() -> Vec3 {
    recorder().transform_point3(vec3(-6.6, 3.6, 9.0))
}
/// The sheet she writes on, the folder under it, and the kettle, as the stage has them.
pub use interp_stage::room::{KETTLE, folder, pad};
pub const PAD_LINES: usize = 8;
const LINE: f32 = 1.5;
/// Where the pencil is after `lines` lines, on a sheet that takes `PAD_LINES` of them.
pub fn pad_at(lines: f32) -> Vec3 {
    let l = lines.rem_euclid(PAD_LINES as f32);
    pad().transform_point3(vec3(-6.2 + LINE * l.floor(), 0.05, 4.6 - 9.0 * l.fract()))
}
pub const FOLDER_HALF: Vec3 = vec3(10.5, 0.4, 7.4);

/// Their cups, standing.
pub fn cup(who: Who) -> Vec3 {
    if who == Who::Inspector { vec3(13.0, 0.0, -3.0) } else { vec3(-9.5, 0.0, 17.0) }
}
/// Radius half way up, and height. His is the glass of water of the first picture.
pub fn cup_size(who: Who) -> (f32, f32) {
    if who == Who::Inspector { (3.4, 7.0) } else { (2.6, 8.8) }
}
/// The end of its spout, from there, when it stands: the spout points along its own +x.
pub const SPOUT: Vec3 = vec3(11.8, -5.9, 0.0);
/// How far it is tipped to pour, in radians: until the spout runs down.
pub const TIPPED: f32 = 0.92;
/// How far the spout is turned towards you while it pours. Any less and the arm that holds it hides it.
pub const TOWARD: f32 = 1.15;
/// The kettle hanging from a hand at `at`, tipped by `tilt`. It turns its spout to the table, and near the cup of
/// the one who carries it to that cup from behind, so that you see both.
pub fn kettle(who: Who, at: Vec3, tilt: f32) -> Mat4 {
    let far = (at - cup(who)).length();
    let near = ((46.0 - far) / 20.0).clamp(0.0, 1.0);
    let toward = TOWARD * near;
    let turn = if who == Who::Inspector { std::f32::consts::PI + toward } else { -toward };
    Mat4::from_translation(at) * Mat4::from_rotation_y(turn) * Mat4::from_rotation_z(-tilt)
}
/// Where the handle has to be for the spout to be over the cup, tipped by `tilt`.
pub fn pouring(who: Who, tilt: f32) -> Vec3 {
    let rim = cup(who) + vec3(0.0, cup_size(who).1 + 2.2, 0.0);
    let spout = kettle(who, cup(who), tilt).transform_point3(SPOUT) - cup(who);
    // Tipped it empties itself into the cup. Before that it waits a little higher and further back.
    let short = 1.0 - (tilt / TIPPED).clamp(0.0, 1.0);
    rim - spout + vec3(0.0, 1.5 * short, 0.0)
}
/// Where the pencil lies when nobody holds it: tip and end. Along a line, on the part of the page that you see.
pub fn pencil_down() -> (Vec3, Vec3) {
    let p = pad();
    (p.transform_point3(vec3(-4.8, 0.6, -6.5)), p.transform_point3(vec3(-3.6, 0.6, 7.5)))
}
/// How high the ground is under a place: the table, or the folder with the pad on it.
pub fn floor(p: Vec3) -> f32 {
    let q = folder().inverse().transform_point3(p);
    if q.x.abs() < FOLDER_HALF.x && q.z.abs() < FOLDER_HALF.z { 0.85 + (q.x + FOLDER_HALF.x) * 0.05 } else { 0.0 }
}
/// The same place for the person on the left, and back.
pub fn turned(p: Vec3) -> Vec3 {
    vec3(-p.x, p.y, p.z)
}
