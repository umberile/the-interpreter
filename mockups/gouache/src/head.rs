//! The two heads. Each is one sculpted distance field (built from planes and
//! blocks, not from a scan), meshed once. `Face` drives everything after that:
//! a deformation of the sculpt, plus drawn shapes (lids, irises, brows, mouth,
//! lines) that ride on it.
use crate::mesh::{Mesh, vert};
use crate::sdf::*;
use glam::{Vec2, Vec3, Vec4, vec2, vec3, vec4};

/// Expression parameters. Index 0 is the character's own right side.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    /// Head turn (+ = towards the character's left), nod (+ = down), tilt.
    pub yaw: f32,
    pub nod: f32,
    pub tilt: f32,
    /// Gaze in radians relative to the head: x + = character's left, y + = up.
    pub gaze: Vec2,
    /// 1 = resting lid, 0 = shut, 1.4 = wide.
    pub lid: [f32; 2],
    /// Lower lid push up, 0..1.
    pub squint: f32,
    pub brow_in: [f32; 2],
    pub brow_out: [f32; 2],
    pub frown: f32,
    pub corner: [f32; 2],
    pub jaw: f32,
    /// Lips pressed together, 0..1.
    pub press: f32,
    /// Mouth width, -1..1.
    pub wide: f32,
    /// Upper lip and nostril lift, 0..1.
    pub sneer: f32,
}
impl Face {
    pub fn mix(&self, o: &Face, k: f32) -> Face {
        let m = |a: f32, b: f32| mix(a, b, k);
        let m2 = |a: [f32; 2], b: [f32; 2]| [m(a[0], b[0]), m(a[1], b[1])];
        Face {
            yaw: m(self.yaw, o.yaw), nod: m(self.nod, o.nod), tilt: m(self.tilt, o.tilt), gaze: self.gaze.lerp(o.gaze, k), lid: m2(self.lid, o.lid), squint: m(self.squint, o.squint),
            brow_in: m2(self.brow_in, o.brow_in), brow_out: m2(self.brow_out, o.brow_out), frown: m(self.frown, o.frown), corner: m2(self.corner, o.corner), jaw: m(self.jaw, o.jaw),
            press: m(self.press, o.press), wide: m(self.wide, o.wide), sneer: m(self.sneer, o.sneer),
        }
    }
}
impl Default for Face {
    fn default() -> Self {
        Face { yaw: 0.0, nod: 0.0, tilt: 0.0, gaze: Vec2::ZERO, lid: [1.0; 2], squint: 0.0, brow_in: [0.0; 2], brow_out: [0.0; 2], frown: 0.0, corner: [0.0; 2], jaw: 0.0, press: 0.0, wide: 0.0, sneer: 0.0 }
    }
}

pub struct Shape {
    pub prisoner: bool,
    /// y, half width, front z, back z, squareness.
    pub mass: &'static [[f32; 5]],
    pub cran_c: Vec3,
    pub cran_r: Vec3,
    pub brow: [Vec3; 2],
    pub brow_r: f32,
    pub eye: Vec3,
    pub eye_r: f32,
    pub eye_w: f32,
    pub socket: Vec3,
    /// y, ridge z, ridge radius, sideways shift.
    pub nose: &'static [[f32; 4]],
    pub nose_slope: f32,
    pub nose_tip: Vec3,
    pub nose_tip_r: f32,
    pub ala: Vec3,
    pub ala_r: f32,
    pub cheek: Vec3,
    pub cheek_r: Vec3,
    pub hollow: Vec4,
    pub mouth_y: f32,
    pub mouth_w: f32,
    pub lips: [f32; 2],
    pub chin: Vec3,
    pub chin_r: Vec3,
    pub under: [f32; 2],
    pub ear: Vec3,
    pub ear_s: f32,
    /// Light planes, front to back; mirrored left and right.
    pub planes: &'static [Plane],
    /// Centre of the skull base, where the head pivots on the neck.
    pub pivot: Vec3,
}

/// One painted plane of the face: where it lies, how far it reaches, which way
/// it is taken to face, and what it may show. Points near it are lit as if they
/// were flat to it, so light and dark meet along lines somebody chose.
pub struct Plane {
    c: [f32; 3],
    n: [f32; 3],
    r: f32,
    bias: f32,
    cap: f32,
    /// Darkest value it may show.
    lo: f32,
}
const fn pl(c: [f32; 3], n: [f32; 3], r: f32, bias: f32, cap: f32) -> Plane { Plane { c, n, r, bias, cap, lo: -0.24 } }
/// A plane that is one flat half-tone whatever the light does.
const fn half(c: [f32; 3], n: [f32; 3], r: f32) -> Plane { Plane { c, n, r, bias: 0.0, cap: 0.22, lo: 0.22 } }
/// Highest value that still paints as "lit"; above it comes the bone accent.
const LIT: f32 = 0.80;

const PLANES_P: &[Plane] = &[
    pl([1.4, 5.0, 8.6], [0.12, 0.30, 1.0], 1.5, 0.0, LIT),       // forehead
    pl([5.0, 4.6, 6.2], [0.70, 0.25, 0.60], 1.25, 0.0, LIT),     // forehead, turning
    pl([6.9, 1.6, 3.0], [1.0, 0.05, 0.05], 1.5, 0.0, LIT),       // temple
    pl([2.6, 2.2, 9.6], [0.15, 0.40, 1.0], 0.75, 0.10, LIT),     // brow
    half([2.4, 0.9, 8.4], [0.0, -0.95, 0.35], 0.55),               // under the brow
    half([1.45, 0.2, 8.8], [0.95, -0.35, 0.30], 0.50),              // corner of the eye
    pl([4.0, -1.7, 8.0], [0.25, 0.20, 0.95], 1.0, 0.0, LIT),     // under the eye
    pl([0.0, -1.6, 11.2], [0.0, 0.35, 1.0], 0.55, 0.20, 1.5),    // nose, ridge
    pl([0.0, -3.4, 12.2], [0.0, 0.35, 1.0], 0.62, 0.20, 1.5),    // nose, tip
    half([1.2, -2.4, 9.9], [1.0, -0.20, 0.10], 0.58),               // nose, side
    half([1.8, -4.1, 10.1], [0.9, -0.1, 0.35], 0.50),               // nose, wing
    pl([0.6, -4.9, 10.9], [0.0, -1.0, 0.10], 0.55, -0.45, 0.05), // nose, underneath
    pl([3.7, -3.9, 8.6], [0.45, -0.05, 0.88], 1.15, 0.0, LIT),   // cheek
    pl([6.3, -1.9, 5.2], [0.95, 0.25, 0.20], 1.2, 0.0, LIT),     // cheekbone
    pl([6.2, -5.4, 4.4], [1.0, -0.25, 0.05], 1.6, -0.02, LIT),   // hollow of the cheek
    pl([1.2, -5.9, 10.5], [0.15, 0.0, 1.0], 0.85, 0.0, LIT),     // upper lip
    pl([3.6, -7.4, 8.6], [0.70, -0.15, 0.65], 1.05, 0.0, LIT),   // corner of the mouth
    half([0.0, -8.8, 10.0], [0.0, -0.75, 0.55], 0.70),              // under the lip
    pl([0.0, -10.3, 10.2], [0.0, 0.25, 1.0], 0.95, 0.0, LIT),    // chin
    pl([3.6, -10.2, 7.6], [0.80, -0.20, 0.50], 1.2, 0.0, LIT),   // chin, turning
    pl([6.4, -8.6, 2.6], [1.0, -0.30, 0.0], 1.6, -0.03, LIT),    // jaw
];
const PLANES_I: &[Plane] = &[
    pl([1.2, 5.2, 8.8], [0.15, 0.30, 1.0], 1.5, 0.0, LIT),
    pl([4.6, 4.8, 6.0], [0.75, 0.25, 0.55], 1.15, 0.0, LIT),
    pl([6.0, 1.6, 3.0], [1.0, 0.05, 0.05], 1.5, 0.0, LIT),
    pl([2.4, 2.4, 9.2], [0.15, 0.40, 1.0], 0.75, 0.10, LIT),
    pl([2.6, 0.9, 8.2], [0.0, -0.6, 0.75], 0.55, -0.06, LIT),
    half([1.15, 0.5, 8.9], [0.95, -0.35, 0.30], 0.44),
    half([0.95, -0.9, 10.0], [1.0, -0.20, 0.10], 0.55),
    pl([3.6, -1.6, 7.9], [0.25, 0.20, 0.95], 1.0, 0.0, LIT),
    pl([0.0, -1.8, 11.9], [0.0, 0.35, 1.0], 0.45, 0.20, 1.5),
    pl([0.0, -4.0, 13.2], [0.0, 0.35, 1.0], 0.50, 0.20, 1.5),
    half([1.0, -2.9, 10.7], [1.0, -0.20, 0.10], 0.66),
    half([1.4, -4.7, 10.5], [0.9, -0.1, 0.35], 0.42),
    pl([0.5, -5.5, 11.2], [0.0, -1.0, 0.10], 0.50, -0.30, 0.12),
    pl([3.3, -4.2, 8.6], [0.42, 0.0, 0.90], 1.15, 0.0, LIT),
    pl([5.5, -2.1, 5.0], [1.0, 0.02, 0.02], 1.25, 0.0, LIT),
    pl([5.0, -5.8, 4.6], [1.0, -0.25, 0.05], 1.5, -0.02, LIT),
    pl([1.0, -6.4, 10.5], [0.15, 0.0, 1.0], 0.80, 0.0, LIT),
    pl([3.0, -8.0, 8.7], [0.65, -0.15, 0.70], 1.0, 0.0, LIT),
    half([0.0, -9.3, 9.8], [0.0, -0.75, 0.55], 0.55),
    pl([0.0, -10.8, 9.9], [0.0, 0.25, 1.0], 0.85, 0.08, 1.5),
    pl([2.7, -10.8, 7.6], [0.80, -0.20, 0.50], 1.1, 0.0, LIT),
    pl([4.6, -9.0, 2.8], [1.0, -0.30, 0.0], 1.5, -0.03, LIT),
];

pub const PRISONER: Shape = Shape {
    prisoner: true,
    mass: &[
        [-12.6, 3.6, 8.9, 1.0, 2.6],
        [-11.0, 4.7, 9.5, 0.2, 2.7],
        [-9.0, 5.9, 9.5, -0.6, 2.7],
        [-7.0, 6.6, 9.3, -1.2, 2.6],
        [-4.5, 6.9, 9.0, -1.6, 2.5],
        [-2.0, 7.2, 8.9, -2.0, 2.4],
        [0.0, 7.1, 9.0, -2.0, 2.4],
        [2.0, 7.0, 9.5, -2.0, 2.4],
        [4.5, 6.7, 8.9, -2.0, 2.3],
        [7.0, 5.6, 7.2, -2.0, 2.2],
        [9.5, 3.5, 4.0, -2.0, 2.2],
    ],
    cran_c: vec3(0.0, 2.4, -0.7),
    cran_r: vec3(7.5, 7.8, 8.7),
    brow: [vec3(0.9, 1.6, 9.0), vec3(5.7, 1.5, 6.2)],
    brow_r: 1.45,
    eye: vec3(3.3, -0.15, 7.15),
    eye_r: 1.9,
    eye_w: 1.5,
    socket: vec3(2.3, 1.25, 1.9),
    nose: &[[-4.6, 11.2, 0.95, 0.0], [-3.4, 11.7, 0.95, -0.05], [-2.0, 11.2, 0.85, 0.18], [-1.1, 10.6, 0.95, 0.25], [0.2, 9.9, 0.85, 0.12], [1.4, 9.5, 0.9, 0.0], [2.6, 9.0, 1.0, 0.0]],
    nose_slope: 0.44,
    nose_tip: vec3(-0.05, -3.75, 11.25),
    nose_tip_r: 1.25,
    ala: vec3(1.6, -4.05, 10.0),
    ala_r: 0.95,
    cheek: vec3(5.0, -2.3, 6.2),
    cheek_r: vec3(2.1, 1.7, 2.5),
    hollow: vec4(10.6, -6.4, 10.2, 5.6),
    mouth_y: -7.0,
    mouth_w: 2.75,
    lips: [0.42, 0.62],
    chin: vec3(0.0, -10.6, 8.7),
    chin_r: vec3(2.7, 1.6, 1.7),
    under: [-11.8, 0.42],
    ear: vec3(7.3, -1.2, -0.6),
    ear_s: 1.08,
    planes: PLANES_P,
    pivot: vec3(0.0, -5.0, -1.5),
};

pub const INSPECTOR: Shape = Shape {
    prisoner: false,
    mass: &[
        [-12.9, 2.2, 8.4, 2.0, 2.2],
        [-11.6, 3.2, 9.1, 1.0, 2.2],
        [-9.6, 4.3, 9.2, 0.2, 2.2],
        [-7.4, 5.0, 9.1, -0.6, 2.2],
        [-4.8, 5.6, 8.9, -1.2, 2.2],
        [-2.2, 6.1, 8.8, -1.6, 2.2],
        [0.0, 6.2, 8.9, -1.8, 2.2],
        [2.2, 6.2, 9.4, -2.0, 2.2],
        [5.0, 6.0, 9.1, -2.0, 2.2],
        [7.5, 5.2, 7.6, -2.0, 2.2],
        [10.5, 3.0, 4.2, -2.0, 2.2],
    ],
    cran_c: vec3(0.0, 2.8, -0.9),
    cran_r: vec3(6.7, 7.8, 7.9),
    brow: [vec3(0.8, 1.6, 8.7), vec3(5.0, 1.8, 6.1)],
    brow_r: 1.1,
    eye: vec3(2.95, -0.2, 7.0),
    eye_r: 1.8,
    eye_w: 1.45,
    socket: vec3(2.1, 1.4, 1.9),
    nose: &[[-5.4, 12.0, 0.50, 0.0], [-4.4, 12.75, 0.48, 0.0], [-3.0, 12.45, 0.45, 0.0], [-1.5, 11.75, 0.48, 0.05], [0.2, 10.15, 0.5, 0.0], [1.4, 9.55, 0.7, 0.0], [2.6, 8.95, 0.9, 0.0]],
    nose_slope: 0.34,
    nose_tip: vec3(0.0, -4.55, 12.25),
    nose_tip_r: 0.72,
    ala: vec3(1.1, -4.85, 10.6),
    ala_r: 0.68,
    cheek: vec3(4.5, -2.5, 6.1),
    cheek_r: vec3(1.8, 1.4, 2.4),
    hollow: vec4(9.8, -6.9, 9.9, 5.6),
    mouth_y: -7.6,
    mouth_w: 2.35,
    lips: [0.42, 0.6],
    chin: vec3(0.0, -10.9, 8.6),
    chin_r: vec3(2.0, 1.4, 1.4),
    under: [-12.1, 0.56],
    ear: vec3(5.45, -1.5, -0.9),
    ear_s: 1.0,
    planes: PLANES_I,
    pivot: vec3(0.0, -5.5, -1.8),
};

impl Shape {
    fn hairline(&self, p: Vec3) -> f32 {
        // Height of the hairline by angle round the head (0 = front, 180 = back).
        let a = p.x.abs().atan2(p.z).to_degrees();
        let t: &[[f32; 2]] = if self.prisoner {
            &[[0.0, 6.7], [12.0, 6.9], [24.0, 8.1], [33.0, 7.6], [42.0, 5.0], [50.0, 3.4], [57.0, 2.2], [63.0, 0.2], [69.0, -2.4], [80.0, -2.6], [86.0, 1.9], [100.0, 2.2], [112.0, 0.0], [125.0, -4.6], [180.0, -6.4]]
        } else {
            &[[0.0, 7.2], [12.0, 7.6], [26.0, 7.0], [38.0, 5.2], [48.0, 3.0], [58.0, 1.4], [70.0, 0.4], [84.0, 0.2], [100.0, -0.8], [115.0, -3.0], [180.0, -5.6]]
        };
        p.y - table(t, a)[1]
    }

    /// The sculpt. Centimetres; origin on the eye line between the ears,
    /// y up, z out of the face, x to the character's left.
    pub fn sdf(&self, p0: Vec3) -> f32 {
        let mut p = p0;
        // Nobody is symmetrical: shift the lower face a little.
        p.x += 0.12 * smoothstep(0.0, -10.0, p.y) * if self.prisoner { 1.0 } else { -0.7 };
        let ax = (p.x * p.x + 0.02).sqrt();
        let q = vec3(ax, p.y, p.z);

        let m = table(self.mass, p.y);
        let (w, c, d, e) = (m[1], (m[2] + m[3]) * 0.5, (m[2] - m[3]) * 0.5, m[4]);
        let r = ((ax / w).powf(e) + ((p.z - c) / d).abs().powf(e)).powf(1.0 / e);
        let mut f = (r - 1.0) * w.min(d) * 0.85;
        f = smax(f, p.y - 9.0, 2.0);
        if self.prisoner { f = smax(f, p.y - 9.2, 1.6); }
        // Under the jaw.
        f = smax(f, (self.under[0] + (9.0 - p.z) * self.under[1] - p.y) * 0.9, 1.3);
        f = smin(f, ellipsoid(p, self.cran_c, self.cran_r), 1.2);
        // Temples pressed in.
        f = ssub(f, sphere(q, vec3(self.cran_r.x + 5.4, 2.6, 6.8), 5.7), 1.2);

        // Brow ridge, sockets.
        f = smin(f, cone(q, self.brow[0], self.brow[1], self.brow_r, self.brow_r * 0.8), 1.8);
        let eye = self.eye;
        f = ssub(f, ellipsoid(q, vec3(eye.x - 0.1, eye.y - 0.05, 10.2), self.socket), 1.0);
        f = ssub(f, ellipsoid(q, vec3(1.75, 0.0, 9.9), vec3(0.8, 1.0, 1.1)), 0.8);
        // Lids over the ball.
        f = smin(f, sphere(q, eye, self.eye_r - 0.08), 0.35);

        // Cheekbone, and the plane that falls in below it.
        let ch = rot_y(q - self.cheek, 0.5);
        f = smin(f, ellipsoid(ch, Vec3::ZERO, self.cheek_r), 2.4);
        f = ssub(f, sphere(q, self.hollow.truncate(), self.hollow.w), 1.6);

        // Muzzle, chin.
        let my = self.mouth_y;
        f = smin(f, ellipsoid(p, vec3(0.0, my + 0.1, 7.9), vec3(self.mouth_w + 0.7, 3.0, 2.6)), 1.8);
        f = smin(f, ellipsoid(p, self.chin, self.chin_r), 1.4);

        // Nose: two side planes and a ridge, a block for the tip, two wings.
        let t = table(self.nose, p.y);
        let nx = ((p.x - t[3]) * (p.x - t[3]) + 0.01).sqrt();
        let (sa, ca) = (self.nose_slope.sin(), self.nose_slope.cos());
        let mut n = smax(nx * ca + (p.z - t[1]) * sa - t[2], (p.z - t[1]) * 0.93 - t[2] * 0.3, 0.5);
        n = smax(n, p.y - 2.4, 1.5);
        n = smin(n, sphere(p, self.nose_tip, self.nose_tip_r), 0.8);
        n = smin(n, ellipsoid(q, self.ala, vec3(self.ala_r * 0.85, self.ala_r * 0.8, self.ala_r * 1.3)), 0.4);
        // Flat underside, tipped up a touch.
        let base = self.ala.y - self.ala_r * 0.62;
        n = smax(n, base + (p.z - 10.4) * 0.12 - p.y, 0.5);
        n = smax(n, 6.5 - p.z, 0.3);
        f = smin(f, n, 0.6);
        f = ssub(f, ellipsoid(q, vec3(0.62, base - 0.05, self.nose_tip.z - 0.6), vec3(0.36, 0.42, 0.6)), 0.15);
        // The fold from nose to mouth: a soft step, the cheek standing over it.
        let fold_a = vec3(self.ala.x + 0.75, self.ala.y + 0.5, self.ala.z - 0.1);
        let fold_b = vec3(self.mouth_w + 0.9, my - 0.2, 8.8);
        f = smin(f, ellipsoid(q, (fold_a + fold_b) * 0.5 + vec3(1.3, 0.8, -1.9), vec3(1.6, 1.9, 1.7)), 1.6);
        f = ssub(f, capsule(q, fold_a, fold_b, 0.1), 0.7);

        // Lips and the dent under them.
        let lipz = 10.35;
        let up = capsule(q, vec3(0.0, my + 0.38, lipz), vec3(self.mouth_w - 0.3, my + 0.05, lipz - 1.35), self.lips[0] * 0.75);
        let lo = capsule(q, vec3(0.0, my - 0.52, lipz - 0.15), vec3(self.mouth_w - 0.7, my - 0.3, lipz - 1.25), self.lips[1] * 0.68);
        f = smin(f, up, 0.5);
        f = smin(f, lo, 0.4);
        f = ssub(f, capsule(q, vec3(0.0, my - 1.95, 10.75), vec3(1.4, my - 1.7, 10.2), 0.35), 0.9);
        f = ssub(f, sphere(q, vec3(self.mouth_w + 0.15, my - 0.1, 9.5), 0.18), 0.7);
        // Philtrum.
        f = ssub(f, capsule(p, vec3(0.0, my + 1.1, 11.05), vec3(0.0, my + 2.0, 11.2), 0.2), 0.5);

        // Cropped or pinned hair stands off the skull.
        let h = self.hairline(p);
        if self.prisoner {
            // A flat crown and a bump at the back: a skull, not an egg.
            let shell = ellipsoid(p, self.cran_c + vec3(0.0, 0.15, 0.0), self.cran_r + vec3(0.5, 0.75, 0.6));
            let shell = smax(shell, p.y - 9.95 + (p.z + 2.0).abs() * 0.05, 2.2);
            let shell = smin(shell, ellipsoid(p, vec3(0.0, 0.6, -6.3), vec3(5.6, 4.2, 3.9)), 1.2);
            f = smin(f, smax(shell, -h * 0.7, 0.4), 0.25);
        } else {
            // Swept straight back and up in one wedge, into a low knot.
            let shell = ellipsoid(p, vec3(0.0, 3.5, -1.0), vec3(7.2, 8.2, 8.5));
            f = smin(f, smax(shell, -h * 0.7, 0.8), 0.3);
            let knot = ellipsoid(rot_x(p - vec3(0.0, 3.3, -9.6), -0.5), Vec3::ZERO, vec3(3.3, 3.7, 2.6));
            f = smin(f, knot, 0.5);
            // The side hair is drawn back over the top of the ear.
            let over = ellipsoid(rot_x(q - vec3(5.6, 0.9, -1.6), 0.25), Vec3::ZERO, vec3(1.35, 1.75, 4.4));
            f = smin(f, over, 0.7);
        }
        smin(f, self.ear_sdf(q), 0.25)
    }

    fn ear_sdf(&self, q: Vec3) -> f32 {
        let mut e = (q - self.ear) / self.ear_s;
        if e.length() > 6.0 { return e.length() - 5.0; }
        e = rot_y(e, if self.prisoner { -0.42 } else { -0.22 });
        e = rot_x(e, 0.18);
        // Now x = thickness, y = up, z = forward.
        let taper = mix(0.72, 1.0, smoothstep(-3.0, 0.8, e.y));
        let o = vec3(e.x, e.y, (e.z + 0.35) / taper);
        let body = ellipsoid(o, vec3(0.15, 0.0, 0.0), vec3(0.62, 2.8, 1.85));
        let bowl = ellipsoid(o, vec3(0.75, 0.25, 0.1), vec3(0.75, 2.2, 1.25));
        let mut s = ssub(body, bowl, 0.25);
        // Inner fold and the little flap in front.
        s = smin(s, capsule(e, vec3(0.35, 1.2, -0.75), vec3(0.3, -1.2, -0.65), 0.28), 0.3);
        s = smin(s, sphere(e, vec3(0.3, -0.25, 1.15), 0.42), 0.4);
        s * self.ear_s * 0.8
    }

    /// 0 above the mouth, 1 on the jaw; a hard cut along the lips.
    fn jaw_weight(&self, p: Vec3) -> f32 {
        let ax = p.x.abs();
        let s = mix(0.02, 3.2, smoothstep(self.mouth_w * 0.75, self.mouth_w * 1.9, ax));
        let line = self.mouth_y + 0.9 * smoothstep(self.mouth_w, 6.0, ax);
        smoothstep(line + s, line - s, p.y) * smoothstep(-1.5, 2.5, p.z)
    }

    /// How strongly each control pulls on a point: fixed, so computed once.
    pub fn pull(&self, p: Vec3) -> Pull {
        let g = |c: Vec3, r: f32| (-((p - c) / r).length_squared()).exp();
        let side = |s: usize| {
            let sg = [-1.0, 1.0][s];
            let m = |v: Vec3| vec3(v.x * sg, v.y, v.z);
            [
                g(m(vec3(1.5, 2.0, 9.6)), 2.0), g(m(vec3(4.9, self.brow[1].y + 0.4, 7.6)), 2.2),
                g(m(vec3(self.mouth_w, self.mouth_y, 9.4)), 1.7), g(m(vec3(4.2, -3.6, 8.2)), 2.2), g(m(vec3(1.7, self.ala.y + 0.3, 10.0)), 1.5),
            ]
        };
        Pull {
            front: smoothstep(2.0, 5.0, p.z), side: [side(0), side(1)],
            lip: g(vec3(0.0, self.mouth_y + 0.8, 10.6), 1.7), mid: g(vec3(0.0, self.mouth_y, 10.4), 1.6), jaw: self.jaw_weight(p),
        }
    }
    pub fn deform(&self, p: Vec3, f: &Face, jaw: Option<f32>) -> Vec3 {
        self.apply(p, &self.pull(p), f, jaw)
    }
    /// The whole expression rig: moves a point of the resting sculpt.
    pub fn apply(&self, p: Vec3, pl: &Pull, f: &Face, jaw: Option<f32>) -> Vec3 {
        let mut o = p;
        let front = pl.front;
        if front > 0.0 {
            for s in 0..2 {
                let sg = [-1.0, 1.0][s];
                let [inner, outer, k, ck, al] = pl.side[s];
                o.y += (inner * f.brow_in[s] * 1.35 + outer * f.brow_out[s] * 1.05) * front;
                o.x -= sg * inner * f.frown * 0.55;
                o.y -= inner * f.frown * 0.55;
                o.z += inner * f.frown * 0.25;
                // Corners of the mouth, and the cheek that follows them.
                let c = f.corner[s];
                o.y += k * c * 0.85;
                o.x += sg * k * (f.wide * 0.55 + c.max(0.0) * 0.3);
                o.z -= k * c.max(0.0) * 0.25;
                o.y += ck * (c.max(0.0) * 0.55 + f.squint * 0.35);
                o.z += ck * c.max(0.0) * 0.3;
                o.y += al * f.sneer * 0.45;
            }
            let ul = pl.lip * (1.0 - jaw.unwrap_or(pl.jaw));
            o.y += ul * (f.sneer * 0.45 + f.jaw * 0.12);
            let ml = pl.mid;
            o.z -= ml * f.press * 0.28;
        }
        let w = jaw.unwrap_or(pl.jaw);
        if w > 0.0 && f.jaw != 0.0 {
            let piv = vec3(0.0, -1.5, 0.5);
            let r = rot_x(o - piv, self.jaw_angle(f)) + piv;
            o = o.lerp(r, w);
        }
        o
    }
}

/// Rig weights of one point: ten bumps, two for the lips, one for the jaw.
#[derive(Clone, Copy)]
pub struct Pull {
    front: f32,
    side: [[f32; 5]; 2],
    lip: f32,
    mid: f32,
    jaw: f32,
}

/// One drawn stroke that rides on the skin.
struct Stroke {
    /// Rest position, normal and side along the line, with half width.
    pts: Vec<(Vec3, Vec3, Vec3, f32)>,
    mat: u32,
    /// The one value it is painted in.
    value: f32,
    layer: f32,
    drive: Drive,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Drive {
    Always,
    Raise,
    Frown,
    Squint(usize),
}
/// One touch of the brush: a short leaf shape, placed by hand (or by a list).
struct Dab {
    p: Vec3,
    n: Vec3,
    along: Vec3,
    len: f32,
    w: f32,
    /// How far the far end lifts off the surface: bristles on an outline.
    rise: f32,
    mat: u32,
    value: [f32; 2],
    layer: f32,
}

pub struct Head {
    pub s: Shape,
    sculpt: Sculpt,
    pull: Vec<Pull>,
    aux: Vec<[f32; 4]>,
    /// Painted light per point: normal, tone, floor/cap/shadow/fray. All of it is
    /// fixed at load; nothing about shading is recomputed when the face moves.
    light: Vec<(Vec3, f32, [f32; 4])>,
    strokes: Vec<Stroke>,
    dabs: Vec<Dab>,
    /// Rest curves for the mouth: upper edge, line, lower edge.
    mouth: Vec<[Vec3; 3]>,
}

/// A hand draws over small bumps, it does not follow them.
fn relax(p: &mut [(Vec3, Vec3, Vec3, f32)]) {
    for _ in 0..12 {
        for i in 1..p.len() - 1 {
            p[i].0 = p[i].0 * 0.5 + (p[i - 1].0 + p[i + 1].0) * 0.25;
            p[i].1 = (p[i].1 * 0.5 + (p[i - 1].1 + p[i + 1].1) * 0.25).normalize();
        }
    }
    for _ in 0..60 {
        for i in 1..p.len() - 1 { p[i].0.z = p[i].0.z.max(p[i].0.z * 0.5 + (p[i - 1].0.z + p[i + 1].0.z) * 0.25); }
    }
}
/// Fixed "random" numbers for placed marks.
pub fn rnd(i: usize, k: usize) -> f32 {
    let x = ((i * 127 + k * 311) as f32 * 0.1031).fract();
    let y = x * (x + 33.33);
    ((y + y) * (y + 17.17 + k as f32)).fract()
}

pub const NM: usize = 28;
/// No drawn line is thinner than this (half width, cm): 1.6 pixels at 1080 lines.
const HAIRLINE: f32 = 0.056;

impl Head {
    pub fn new(s: Shape, step: f32) -> Head {
        let f = |p: Vec3| s.sdf(p);
        let sculpt = surface_nets(&f, vec3(-10.0, -14.0, -14.5), vec3(10.0, 14.0, 14.0), step);
        let aux: Vec<[f32; 4]> = sculpt.pos.iter().map(|&p| s.masks(p)).collect();
        let light = sculpt.pos.iter().zip(&aux).map(|(&p, a)| s.light(p, a)).collect();
        let mut h = Head { pull: sculpt.pos.iter().map(|&p| s.pull(p)).collect(), s, sculpt, light, aux, strokes: vec![], dabs: vec![], mouth: vec![] };
        h.draw();
        h
    }
    fn on_face(&self, x: f32, y: f32) -> Vec3 {
        march(&|p| self.s.sdf(p), vec3(x, y, 15.5), -Vec3::Z)
    }
    fn snap(&self, mut p: Vec3) -> (Vec3, Vec3) {
        let f = |p: Vec3| self.s.sdf(p);
        for _ in 0..10 { p -= grad(&f, p, 0.3) * f(p) * 0.9; }
        (p, grad(&f, p, 0.5))
    }
    fn stroke(&mut self, both: bool, pts: &[Vec2], w: [f32; 3], mat: u32, value: f32, layer: f32, drive: fn(usize) -> Drive) {
        for side in 0..2 {
            if !both && side == 0 { continue; }
            let sg = if both { [-1.0, 1.0][side] } else { 1.0 };
            let n = 18;
            let f = |p: Vec3| self.s.sdf(p);
            let mut out = vec![];
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let c = curve(pts, t);
                let c2 = curve(pts, (t + 0.03).min(1.0)) - curve(pts, (t - 0.03).max(0.0));
                let p = self.on_face(c.x * sg, c.y);
                let nr = grad(&f, p, 0.3);
                let ww = if t < 0.5 { mix(w[0], w[1], smoothstep(0.0, 0.5, t)) } else { mix(w[1], w[2], smoothstep(0.5, 1.0, t)) };
                out.push((p, nr, nr.cross(vec3(c2.x * sg, c2.y, 0.0)).normalize_or(Vec3::Y) * sg, ww));
            }
            relax(&mut out);
            self.strokes.push(Stroke { pts: out, mat, value, layer, drive: drive(side) });
        }
    }
    /// A line drawn on the side of the head, in (z, y).
    fn side_stroke(&mut self, pts: &[Vec2], w: [f32; 3], mat: u32, value: f32) {
        for sg in [-1.0f32, 1.0] {
            let f = |p: Vec3| self.s.sdf(p);
            let mut out = vec![];
            let n = 18;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let c = curve(pts, t);
                let c2 = curve(pts, (t + 0.03).min(1.0)) - curve(pts, (t - 0.03).max(0.0));
                let p = march(&f, vec3(13.0 * sg, c.y, c.x), vec3(-sg, 0.0, 0.0));
                let ww = if t < 0.5 { mix(w[0], w[1], smoothstep(0.0, 0.5, t)) } else { mix(w[1], w[2], smoothstep(0.5, 1.0, t)) };
                out.push((p, vec3(sg, 0.0, 0.0), vec3(0.0, -c2.x, c2.y).normalize_or(Vec3::Y), ww));
            }
            self.strokes.push(Stroke { pts: out, mat, value, layer: 4.0, drive: Drive::Always });
        }
    }
    fn dab(&mut self, at: Vec3, along: Vec3, len: f32, w: f32, rise: f32, mat: u32, value: [f32; 2], layer: f32) {
        let (p, n) = self.snap(at);
        let along = (along - n * along.dot(n)).normalize_or(Vec3::Y);
        self.dabs.push(Dab { p, n, along, len, w, rise, mat, value, layer });
    }
    /// Every drawn line on the face, in the front view, right half mirrored.
    fn draw(&mut self) {
        use crate::pal::*;
        let v = vec2;
        let al = |_| Drive::Always;
        let my = self.s.mouth_y;
        let mw = self.s.mouth_w;
        for i in 0..=NM {
            let t = i as f32 / NM as f32 * 2.0 - 1.0;
            let x = t * mw;
            let a = t.abs();
            let line = my + 0.10 * (1.0 - a) - 0.06 * (a * 6.0).sin() * (1.0 - a) - 0.12 * a * a;
            let up = line + self.s.lips[0] * (1.0 - a.powf(1.6)) * (1.0 + 0.35 * (-(a - 0.22).powi(2) / 0.03).exp() - 0.12 * (-a * a / 0.01).exp());
            let lo = line - self.s.lips[1] * (1.0 - a.powf(2.4)).max(0.0).powf(0.8);
            self.mouth.push([self.on_face(x, up), self.on_face(x, line), self.on_face(x, lo)]);
        }
        if self.s.prisoner {
            // Heavy straight brows, then a few loose hairs at each end.
            self.stroke(true, &[v(0.95, 1.65), v(2.5, 2.30), v(4.3, 2.40), v(5.7, 1.35)], [0.40, 0.52, 0.10], HAIR_P, -0.1, 3.0, al);
            for sg in [-1.0f32, 1.0] {
                for (x, y, dx, dy, l) in [(0.75, 1.75, 0.35, 1.0, 0.75), (1.15, 2.15, 0.5, 1.0, 0.7), (5.3, 1.75, 1.0, -0.35, 0.95), (5.6, 1.35, 1.0, -0.8, 0.85), (3.6, 2.85, 1.0, 0.25, 0.8), (2.2, 2.65, 1.0, 0.55, 0.7)] {
                    let p = self.on_face(x * sg, y);
                    self.dab(p, vec3(dx * sg, dy, 0.0), l, 0.10, 0.0, HAIR_P, [-0.1, -0.1], 3.0);
                }
            }
            // Fold from nose to mouth, bag under the eye.
            self.stroke(true, &[v(2.45, -3.8), v(3.0, -4.6), v(3.5, -5.5), v(3.75, -6.2)], [0.08, 0.17, 0.07], LINE_P, 0.2, 2.0, al);
            self.stroke(true, &[v(2.1, -1.75), v(3.1, -2.2), v(4.4, -2.0)], [0.05, 0.10, 0.05], LINE_P, 0.2, 2.0, al);
            // Brow furrows, only when they are used.
            self.stroke(false, &[v(-3.4, 4.2), v(-1.2, 3.95), v(1.2, 4.0), v(3.6, 4.35)], [0.05, 0.12, 0.05], LINE_P, 0.2, 2.0, |_| Drive::Raise);
            self.stroke(false, &[v(-2.4, 5.35), v(-0.8, 5.15), v(1.3, 5.2), v(2.6, 5.4)], [0.05, 0.10, 0.05], LINE_P, 0.2, 2.0, |_| Drive::Raise);
            self.stroke(true, &[v(0.75, 1.3), v(0.7, 2.3), v(0.95, 3.2)], [0.05, 0.12, 0.05], LINE_P, 0.2, 2.0, |_| Drive::Frown);
            self.stroke(true, &[v(5.0, 0.0), v(5.7, -0.1), v(6.2, 0.2)], [0.08, 0.07, 0.05], LINE_P, 0.2, 2.0, Drive::Squint);
            // Several days of beard: placed dabs along the jaw, all growing down and back.
            for i in 0..46usize {
                let sg = if i % 2 == 0 { -1.0 } else { 1.0 };
                let (r1, r2, r3) = (rnd(i, 1), rnd(i, 2), rnd(i, 3));
                let z = mix(7.4, 0.6, (i / 2) as f32 / 22.0 + (r1 - 0.5) * 0.06);
                let y = mix(-10.4, -5.2, smoothstep(9.0, 0.5, z)) + mix(-1.3, 1.5, r2);
                self.dab(vec3(sg * mix(1.6, 6.5, smoothstep(9.5, 3.0, z)), y, z), vec3(0.0, -1.0, -0.75 - r3 * 0.3), mix(0.45, 0.95, r3), 0.065, 0.0, HAIR_P, [0.2, 0.5], 1.4);
            }
            // Bristles where the crop ends: they start in the hair and run out over the skin.
            for i in 0..64usize {
                let sg = if i % 2 == 0 { -1.0 } else { 1.0 };
                let t = ((i / 2) as f32 + rnd(i, 4)) / 32.0;
                let (r1, r2) = (rnd(i, 5), rnd(i, 6));
                let a = mix(4.0, 80.0, t).to_radians();
                let y = self.s.hair_at(a.to_degrees()) + 0.45 + r1 * 0.5;
                let p = vec3(a.sin() * 7.0 * sg, y, a.cos() * 8.6);
                self.dab(p, vec3(0.35 * sg, -0.9 - t * 0.8, 0.5 - t * 1.3), mix(0.8, 1.5, r2), 0.10, 0.02, HAIR_P, [-9.0, 0.5], 1.0);
            }
            // And standing off the outline, so the crop is a crop and not a cap.
            for i in 0..260usize {
                let (a, b) = (rnd(i, 7) * std::f32::consts::TAU, rnd(i, 8));
                let d = vec3(a.cos() * (1.0 - b * b).sqrt(), b * 1.15 - 0.12, a.sin() * (1.0 - b * b).sqrt());
                let p = self.s.cran_c + d * (self.s.cran_r + Vec3::splat(0.5));
                if self.s.hairline(p) < 0.6 { continue; }
                self.dab(p, vec3(0.0, -0.35, -1.0) + vec3(rnd(i, 9) - 0.5, 0.0, rnd(i, 10) - 0.5) * 0.8, mix(0.5, 1.0, rnd(i, 11)), 0.13, 0.34, HAIR_P, [-9.0, 0.5], 0.3);
            }
        } else {
            self.stroke(true, &[v(1.05, 1.80), v(2.5, 2.42), v(4.0, 2.40), v(5.3, 1.45)], [0.20, 0.26, 0.06], HAIR_I, -0.1, 3.0, al);
            self.stroke(true, &[v(1.95, -4.5), v(2.7, -5.7), v(3.15, -7.2), v(3.05, -8.2)], [0.075, 0.12, 0.07], LINE_I, 0.2, 2.0, al);
            self.stroke(false, &[v(-2.8, 4.7), v(-1.0, 4.4), v(1.0, 4.45), v(3.0, 4.8)], [0.05, 0.08, 0.05], LINE_I, 0.3, 2.0, |_| Drive::Raise);
            self.stroke(false, &[v(-1.9, 5.7), v(-0.6, 5.5), v(1.1, 5.5), v(2.2, 5.75)], [0.05, 0.075, 0.05], LINE_I, 0.3, 2.0, |_| Drive::Raise);
            self.stroke(true, &[v(0.65, 1.2), v(0.6, 2.2), v(0.8, 3.0)], [0.05, 0.09, 0.05], LINE_I, 0.2, 2.0, |_| Drive::Frown);
            self.stroke(true, &[v(2.0, -1.75), v(2.9, -2.15), v(3.9, -1.95)], [0.05, 0.08, 0.05], LINE_I, 0.3, 2.0, al);
            self.stroke(true, &[v(4.5, -0.1), v(5.0, -0.35), v(5.4, -0.8)], [0.06, 0.06, 0.05], LINE_I, 0.3, 2.0, al);
            self.stroke(true, &[v(4.55, 0.2), v(5.2, 0.2), v(5.6, 0.0)], [0.06, 0.06, 0.05], LINE_I, 0.3, 2.0, Drive::Squint);
            // Two or three hairs that got away from the pins.
            for (x, y, z, dx, dy, dz, l) in [(5.9, -1.2, 1.2, 0.0, -1.0, -0.25, 1.9), (6.0, -0.7, 1.7, 0.0, -1.0, 0.1, 1.4), (4.2, -5.6, -7.0, 0.2, -1.0, -0.3, 1.8), (2.8, -6.0, -7.8, 0.1, -1.0, -0.3, 1.5)] {
                for sg in [-1.0f32, 1.0] { self.dab(vec3(x * sg, y, z), vec3(dx * sg, dy, dz), l, 0.075, 0.08, HAIR_I, [0.0, 0.3], 1.6); }
            }
        }
        // Ear: rim, bowl, lobe crease.
        let (e, k) = (self.s.ear, self.s.ear_s);
        let ln = if self.s.prisoner { LINE_P } else { LINE_I };
        let q = |z: f32, y: f32| vec2(e.z + z * k, e.y + y * k);
        // Her hair covers the top of it.
        if !self.s.prisoner {
            self.side_stroke(&[q(-1.45, 0.9), q(-1.6, 0.1), q(-1.1, -1.6), q(-0.2, -2.3)], [0.06, 0.12, 0.05], ln, 0.0);
            self.side_stroke(&[q(-0.45, 0.5), q(-0.65, -0.2), q(0.0, -1.15), q(0.75, -1.0)], [0.08, 0.26, 0.08], ln, 0.0);
            return;
        }
        self.side_stroke(&[q(0.7, 1.1), q(-0.1, 2.15), q(-1.35, 1.7), q(-1.6, 0.1), q(-1.1, -1.6), q(-0.2, -2.3)], [0.06, 0.13, 0.05], ln, 0.0);
        self.side_stroke(&[q(0.55, 0.75), q(-0.35, 0.9), q(-0.65, -0.2), q(0.0, -1.15), q(0.75, -1.0)], [0.10, 0.32, 0.10], ln, 0.0);
    }

    /// The posed head in its own space, before the neck transform.
    pub fn build(&self, f: &Face) -> Mesh {
        use crate::pal::*;
        let s = &self.s;
        let mut m = Mesh::default();
        let skin = if s.prisoner { SKIN_P } else { SKIN_I };
        m.v.reserve(self.sculpt.pos.len() + 12000);
        let jr = s.jaw_angle(f);
        for (((p, a), pl), (n, tone, ext)) in self.sculpt.pos.iter().zip(&self.aux).zip(&self.pull).zip(&self.light) {
            let n = if pl.jaw > 0.0 && f.jaw != 0.0 { rot_x(*n, jr * pl.jaw) } else { *n };
            let mut vt = vert(s.apply(*p, pl, f, None), n, skin | 1 << 8).rest(*p).loose(0.05).tone(*tone);
            vt.aux = *a;
            vt.ext = *ext;
            m.v.push(vt);
        }
        m.i = self.sculpt.idx.clone();

        for st in &self.strokes {
            let raise = |i: usize| (f.brow_in[i].max(0.0) * 0.8 + f.brow_out[i].max(0.0) * 0.5).min(1.0);
            let k = match st.drive {
                Drive::Always => 1.0,
                Drive::Raise => (raise(0) + raise(1)) * 0.75,
                Drive::Frown => f.frown.clamp(0.0, 1.0),
                Drive::Squint(i) => (f.squint + f.corner[i].max(0.0) * 0.6).min(1.0),
            };
            if k < 0.40 { continue; }
            // A wrinkle fades by getting shorter, never by getting thinner.
            let k = smoothstep(0.0, 0.8, k);
            let n = st.pts.len() - 1;
            m.grid(n, 2, |u, vv| {
                let x = (0.5 + (u - 0.5) * k) * n as f32;
                let (i, t) = ((x as usize).min(n - 1), x - (x as usize).min(n - 1) as f32);
                let (a, b) = (&st.pts[i], &st.pts[i + 1]);
                let end = (1.0 - (2.0 * u - 1.0).abs().powi(6)).max(0.0).sqrt();
                let w = mix(a.3, b.3, t).max(HAIRLINE) * end;
                let nr = a.1.lerp(b.1, t);
                let q = a.0.lerp(b.0, t) + a.2.lerp(b.2, t).normalize_or(Vec3::Y) * w * (vv * 2.0 - 1.0) + nr * 0.06;
                vert(s.deform(q, f, None), nr, st.mat).loose(0.0).layer(st.layer).ext(st.value, st.value, 0.0, 0.0)
            });
        }
        for d in &self.dabs {
            let side = d.along.cross(d.n).normalize();
            m.grid(3, 1, |u, vv| {
                let w = d.w * [0.55, 1.0, 0.85, 0.0][(u * 3.0).round() as usize];
                let q = d.p + d.along * d.len * u + side * w * (vv * 2.0 - 1.0) + d.n * (0.05 + d.rise * u);
                vert(s.deform(q, f, None), d.n, d.mat).loose(0.0).layer(d.layer).ext(d.value[0], d.value[1], 0.0, 0.0)
            });
        }
        self.eyes(&mut m, f);
        self.mouth(&mut m, f);
        m
    }

    fn eyes(&self, m: &mut Mesh, f: &Face) {
        use crate::pal::*;
        let s = &self.s;
        let (skin, line, eyem) = if s.prisoner { (SKIN_P, LINE_P, EYE_P) } else { (SKIN_I, LINE_I, EYE_I) };
        for side in 0..2 {
            let sg = [-1.0, 1.0][side];
            let c = vec3(s.eye.x * sg, s.eye.y, s.eye.z);
            let r = s.eye_r;
            let w = s.eye_w;
            let lift = |a: f32, b: f32, t: f32| a * (std::f32::consts::PI * t.powf(b)).sin().max(0.0).powf(0.75);
            // Lids in eye-plane centimetres; t runs from the nose outwards.
            let heavy = if s.prisoner { 0.0 } else { 0.03 };
            let base = |t: f32| mix(-0.10, 0.12, t) ;
            let gy = f.gaze.y;
            let sq = f.squint;
            let lower = |t: f32| base(t) - lift(0.42 - sq * 0.3 - gy.min(0.0) * 0.35, 1.25, t);
            let open = |t: f32| base(t) + lift(0.50 - heavy + gy * 0.45, 0.8, t);
            let l = f.lid[side] * (1.0 - sq * 0.12);
            let upper = |t: f32| mix(lower(t) + 0.02, open(t), l);
            let on = |x: f32, y: f32, r: f32| {
                let d = vec2(x * sg, y) / s.eye_r;
                let z = (1.0 - d.length_squared()).max(0.05).sqrt();
                (c + vec3(d.x, d.y, z) * r, vec3(d.x, d.y, z))
            };
            let xof = |t: f32| (t * 2.0 - 1.0) * w;
            // The iris never runs into the corner, except in open fear.
            let lim = w * mix(0.50, 0.74, smoothstep(1.2, 1.4, l));
            let gz = vec2((f.gaze.x.sin() * sg * s.eye_r * 0.86).clamp(-lim, lim), gy.sin() * s.eye_r * 0.86);
            // The glint sits towards the lamp and under the lid, wherever the lid is.
            let gx = 0.21 * sg * if s.prisoner { 1.0 } else { -1.0 };
            let ti = ((gz.x + gx) / w * 0.5 + 0.5).clamp(0.02, 0.98);
            let glint = [gx, (upper(ti) - gz.y - 0.17).min(0.17).max(lower(ti) - gz.y + 0.12), smoothstep(0.25, 0.5, l), 0.0];
            m.grid(26, 8, |t, v| {
                let y = mix(lower(t), upper(t), v);
                let (p, n) = on(xof(t), y, r + 0.02);
                let mut e = vert(p, n, eyem).loose(0.0).layer(3.0).aux(vec4(xof(t) - gz.x, y - gz.y, (upper(t) - y).max(0.0), xof(t)));
                e.ext = glint;
                e
            });
            // The lid itself: a plane of skin from the lashes up to the crease.
            let crease = |t: f32| base(t) + lift(0.98 + gy * 0.15 + (f.brow_out[side] + f.brow_in[side]) * 0.12, 0.85, t);
            let ln = vec3(0.0, 0.5, 0.86);
            m.grid(26, 5, |t, v| {
                let y = mix(upper(t), crease(t).max(upper(t) + 0.03), v);
                let (p, _) = on(xof(t), y, r + 0.05);
                vert(p, ln, skin).loose(0.0).layer(2.5).aux(vec4(-9.0, -9.0, 0.0, 0.0)).ext(-0.2, LIT, 0.0, 0.0)
            });
            let mut rib = |lo: &dyn Fn(f32) -> f32, hi: &dyn Fn(f32) -> f32, x0: f32, x1: f32, layer: f32, value: f32| {
                m.grid(26, 1, |t, v| {
                    let y = mix(lo(t), hi(t), v);
                    let (p, n) = on(mix(x0, x1, t), y, r + 0.07);
                    vert(p, n, line).loose(0.0).layer(layer).ext(value, value, 0.0, 0.0)
                });
            };
            // Lash line, thick over the iris, and running out past the corner.
            let th = if s.prisoner { 0.15 } else { 0.135 };
            let lash = |t: f32| th * (0.35 + 0.65 * (std::f32::consts::PI * (t * 0.8 + 0.12)).sin().max(0.0));
            rib(&|t| upper(t) - 0.03, &|t| upper(t) + lash(t), -w, w, 4.0, -0.9);
            rib(&|t| base(1.0) - 0.03 - t * 0.12, &|t| base(1.0) + lash(1.0) * (1.0 - t) - t * 0.12, w * 0.97, w * 1.14, 4.0, 0.0);
            // Crease above, lower lid edge below.
            let shut = smoothstep(0.05, 0.6, l);
            // A shut lid is smooth: no crease above it.
            if shut > 0.3 { rib(&|t| crease(t) - 0.03 * shut, &|t| crease(t) + (0.03 + 0.07 * shut) * (3.1 * t).sin().max(0.0), -w, w, 4.0, 0.2); }
            rib(&|t| lower(t) - 0.09 * (3.1 * (0.15 + t * 0.8)).sin().max(0.0) - 0.015, &|t| lower(t) + 0.01, -w, w, 4.0, 0.2);
        }
    }

    fn mouth(&self, m: &mut Mesh, f: &Face) {
        use crate::pal::*;
        let s = &self.s;
        let lip = if s.prisoner { LIP_P } else { LIP_I };
        let at = |i: usize, k: usize, jaw: f32| {
            let t = i as f32 / NM as f32 * 2.0 - 1.0;
            let mut p = self.mouth[i][k];
            // Pressing rolls the lips in.
            if k != 1 { p.y = mix(p.y, self.mouth[i][1].y, f.press * 0.6); }
            let ends = smoothstep(1.0, 0.72, t.abs());
            s.deform(p, f, Some(jaw * ends + 0.5 * (1.0 - ends))) + vec3(0.0, 0.0, 0.05)
        };
        let idx = |u: f32| (u * NM as f32).round() as usize;
        // Upper lip turned from the light, lower lip towards it: two flat tones.
        m.grid(NM, 3, |u, v| {
            let i = idx(u);
            vert(at(i, 1, 0.0).lerp(at(i, 0, 0.0), v), vec3(0.0, -0.7, 0.7), lip).loose(0.0).layer(2.5).tone(-0.15).ext(0.0, 0.3, 0.0, 0.0)
        });
        m.grid(NM, 3, |u, v| {
            let i = idx(u);
            vert(at(i, 1, 1.0).lerp(at(i, 2, 1.0), v), vec3(0.0, 0.3, 0.95), lip).loose(0.0).layer(2.5).ext(0.12, LIT, 0.0, 0.0)
        });
        // The opening (dark, with the upper teeth) and the line between the lips.
        m.grid(NM, 6, |u, v| {
            let i = idx(u);
            let (a, b) = (at(i, 1, 0.0), at(i, 1, 1.0));
            let t = u * 2.0 - 1.0;
            let ends = smoothstep(1.0, 0.94, t.abs());
            let th = ends * (0.085 + 0.05 * (t.abs() * 9.0).cos().max(0.0) + 0.06 * (-((t.abs() - 0.90) / 0.09).powi(2)).exp());
            let p = (a + vec3(0.0, th * (1.0 - 0.45 * f.press), 0.0)).lerp(b - vec3(0.0, th * 0.7, 0.0), v);
            vert(p, Vec3::Z, MOUTH).loose(0.0).layer(3.0).aux(vec4(t, v * (a.y - b.y + 0.1), a.y - b.y, 0.0))
        });
    }
}

impl Shape {
    pub fn hair_at(&self, deg: f32) -> f32 {
        let a = deg.to_radians();
        -self.hairline(vec3(a.sin(), 0.0, a.cos()))
    }
    pub fn jaw_angle(&self, f: &Face) -> f32 { f.jaw * if self.prisoner { 0.24 } else { 0.19 } }
    fn is_ear(&self, p: Vec3) -> bool {
        p.x.abs() > self.ear.x - 0.6 && (p - vec3(p.x, self.ear.y, self.ear.z)).length() < 3.6 && self.ear_sdf(vec3(p.x.abs(), p.y, p.z)) < 0.3
    }
    /// hair edge, stubble, blush, spare.
    fn masks(&self, p: Vec3) -> [f32; 4] {
        // Her hair covers the top of the ear.
        let ear = self.is_ear(p) && (self.prisoner || p.y < self.ear.y + 1.2);
        let hair = if ear { -3.0 } else { self.hairline(p) };
        let stub = if self.prisoner && !ear {
            let ax = p.x.abs();
            let top = mix(-5.3, -2.6, smoothstep(2.0, 6.8, ax));
            let lip = smoothstep(1.7, 0.8, ((p.y - self.mouth_y + 0.1) / 0.8).abs()) * smoothstep(4.2, 2.8, ax) * smoothstep(7.5, 8.6, p.z);
            smoothstep(top + 0.9, top - 0.9, p.y) * smoothstep(-2.0, 1.0, p.z) - lip
        } else { -1.0 };
        let nose = (-((p - self.nose_tip + vec3(0.0, 0.0, 0.3)) / 1.5).length_squared()).exp();
        [hair, stub, (nose * 0.72).max(if ear { 0.8 } else { 0.0 }), 0.0]
    }
    /// The painted light of one point of the head.
    fn light(&self, p: Vec3, a: &[f32; 4]) -> (Vec3, f32, [f32; 4]) {
        let f = |p: Vec3| self.sdf(p);
        let ns = grad(&f, p, 0.9);
        if self.is_ear(p) { return (grad(&f, p, 0.5), 0.10, [-0.24, if self.prisoner { LIT } else { 0.05 }, 0.6, 0.1]); }
        let hair = smoothstep(-0.2, 0.8, a[0]);
        // Soft choice of the nearest plane, sharp enough that borders are drawn lines.
        let q = vec3(p.x.abs(), p.y, p.z);
        let d = |k: &Plane| ((q - Vec3::from(k.c)) / k.r).length_squared();
        let near = self.planes.iter().map(d).fold(f32::MAX, f32::min);
        let (mut n, mut bias, mut cap, mut lo, mut sum) = (Vec3::ZERO, 0.0, 0.0, 0.0, 0.0);
        for k in self.planes {
            let w = (-(d(k).sqrt() - near.sqrt()) * 9.0).exp();
            let mut kn = Vec3::from(k.n).normalize();
            // Planes on the middle line are shared by both halves.
            if k.c[0] > 0.0 && p.x < 0.0 { kn.x = -kn.x; }
            n += kn * w; bias += k.bias * w; cap += k.cap * w; lo += k.lo * w; sum += w;
        }
        let under = smoothstep(self.under[0] + 1.6, self.under[0] + 0.4, p.y - (9.0 - p.z) * self.under[1]);
        let on = smoothstep(-1.0, 1.5, p.z) * (1.0 - hair) * (1.0 - under);
        let mut n = ns.lerp((n / sum).normalize_or(ns), 0.78 * on).normalize_or(ns);
        if !self.prisoner {
            // Pinned hair is one smooth form, whatever the skull does under it.
            let form = ((p - vec3(0.0, 3.5, -1.0)) / vec3(7.2 * 7.2, 8.2 * 8.2, 8.5 * 8.5)).normalize();
            n = n.lerp(form, hair * smoothstep(-9.1, -8.2, p.z)).normalize();
        }
        // Shadows are only allowed to fall where one was wanted: under the nose, and
        // behind the face. Anything else would draw streaks below the eyes.
        let base = self.ala.y - self.ala_r;
        let nose = smoothstep(1.0, 0.6, ((p - vec3(0.0, base - 0.55, self.nose_tip.z - 0.8)) / vec3(1.9, 1.15, 2.2)).length());
        // Hair is lit by its own form alone: the lamp's rim would cut boxes into it.
        let recv = nose.max(smoothstep(3.0, 0.5, p.z)).max(under) * (1.0 - hair);
        let cap = mix(0.84, cap / sum, on);
        let floor = if p.z > 2.0 && under < 0.5 && hair < 0.5 { mix(-0.24, lo / sum, on) } else { -9.0 };
        (n, bias / sum * on, [floor, cap, recv, mix(0.10, 0.55, smoothstep(6.8, 4.0, p.z))])
    }
}
