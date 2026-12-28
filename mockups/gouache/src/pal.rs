//! Six pigments, and the flat tones each material is allowed to use.
use glam::Vec4;

pub const SKIN_P: u32 = 0;
pub const SKIN_I: u32 = 1;
pub const HAIR_P: u32 = 2;
pub const HAIR_I: u32 = 3;
pub const EYE_P: u32 = 4;
pub const EYE_I: u32 = 5;
pub const LINE_P: u32 = 6;
pub const LINE_I: u32 = 7;
pub const LIP_P: u32 = 8;
pub const LIP_I: u32 = 9;
pub const MOUTH: u32 = 10;
pub const JACKET_P: u32 = 11;
pub const SHIRT_P: u32 = 12;
pub const JACKET_I: u32 = 13;
pub const BLOUSE_I: u32 = 14;
pub const FRAME: u32 = 15;
pub const LENS: u32 = 16;
pub const WALL: u32 = 17;
pub const TABLE: u32 = 18;
pub const TABLE_SHADE: u32 = 19;
pub const METAL: u32 = 20;
pub const PAPER: u32 = 21;
pub const GLOW: u32 = 22;
pub const REDLIGHT: u32 = 23;
pub const REEL: u32 = 24;
pub const FOLDER: u32 = 25;
pub const PHOTO: u32 = 26;
pub const GLASS: u32 = 27;
pub const DOOR: u32 = 28;
pub const CLOCK: u32 = 29;
pub const WOOD: u32 = 30;
pub const NAIL_P: u32 = 31;
pub const NAIL_I: u32 = 32;
pub const SCAR: u32 = 33;
pub const NOTE: u32 = 34;
pub const INKLINE: u32 = 35;
pub const SEAM_P: u32 = 36;
pub const SEAM_I: u32 = 37;
pub const RECORD: u32 = 38;
pub const SHADE: u32 = 39;
pub const GOLD: u32 = 40;
pub const COUNT: usize = 41;

/// deep, shadow, half, lit, high; then which key light, spare values.
#[derive(Clone, Copy)]
pub struct Mat {
    pub c: [u32; 5],
    pub group: f32,
}

pub fn mats() -> [Mat; COUNT] {
    let m = |c: [u32; 5], group: f32| Mat { c, group };
    let flat = |c: u32, group: f32| Mat { c: [c; 5], group };
    let mut t = [flat(0xff00ff, 2.0); COUNT];
    let mut set = |i: u32, v: Mat| t[i as usize] = v;
    set(SKIN_P, m([0x1a2d31, 0x6b3526, 0xab5230, 0xdc9a45, 0xf0d394], 0.0));
    set(SKIN_I, m([0x20363b, 0x55625e, 0xb07a52, 0xe6c68e, 0xf6e8c6], 1.0));
    set(HAIR_P, m([0x0b181c, 0x14262a, 0x243636, 0x584734, 0x927047], 0.0));
    set(HAIR_I, m([0x1b2f34, 0x3d5455, 0x73807b, 0xb3b39f, 0xe6dfc6], 1.0));
    set(EYE_P, m([0x33474a, 0x7d8279, 0xb0a07e, 0xe2d2ac, 0xefe2c2], 0.0));
    set(EYE_I, m([0x33474a, 0x828982, 0xb9b39c, 0xeee5ca, 0xf5eed8], 1.0));
    set(LINE_P, m([0x0b181c, 0x1c2526, 0x4e2518, 0x7a3520, 0x8a3f24], 0.0));
    set(LINE_I, m([0x0f2025, 0x22383c, 0x5e4334, 0x8e5a3c, 0x9c6644], 1.0));
    set(LIP_P, m([0x1c2526, 0x5a2b1f, 0x8c4229, 0xc07a42, 0xdda55e], 0.0));
    set(LIP_I, m([0x22383c, 0x5a4a42, 0x94533c, 0xb96a4a, 0xd79a72], 1.0));
    set(MOUTH, flat(0x0d1a1e, 2.0));
    set(JACKET_P, m([0x0f1d20, 0x26312f, 0x43382c, 0x744f31, 0xb0783c], 0.0));
    set(SHIRT_P, m([0x1b2f34, 0x3b5252, 0x7e8074, 0xc3b48c, 0xe9dcb6], 0.0));
    set(JACKET_I, m([0x0a1a20, 0x142d36, 0x1f404a, 0x36585f, 0x74857c], 1.0));
    set(BLOUSE_I, m([0x20363b, 0x4a605f, 0x949384, 0xdccfa9, 0xf4e8c8], 1.0));
    set(FRAME, flat(0x1a2a2c, 2.0));
    set(GOLD, flat(0xe0a24c, 2.0));
    set(LENS, flat(0xf4e8c8, 1.0));
    set(WALL, m([0x0f2429, 0x17353a, 0x285054, 0x3c6765, 0x55807a], 2.0));
    set(TABLE, m([0x0d1d21, 0x142a2f, 0x3a3328, 0xb8752f, 0xdc9d44], 2.0));
    set(TABLE_SHADE, flat(0x3a2a20, 2.0));
    set(METAL, m([0x0b181c, 0x15292e, 0x31494a, 0x7f887f, 0xefe0bc], 2.0));
    set(PAPER, m([0x4a5c5a, 0x8d9284, 0xc9b88c, 0xead9b0, 0xf6ecd0], 2.0));
    set(GLOW, flat(0xfaedc6, 2.0));
    set(REDLIGHT, flat(0xe0452c, 2.0));
    set(REEL, m([0x15292e, 0x31494a, 0x4c6b6a, 0xa79a74, 0xefe0bc], 2.0));
    set(FOLDER, m([0x33302a, 0x5a4a35, 0x8a6a3c, 0xc9924a, 0xe2b368], 2.0));
    set(PHOTO, m([0x33474a, 0x7d8279, 0xc3b48c, 0xefe0bc, 0xf6ecd0], 2.0));
    set(GLASS, m([0x1c3539, 0x3c6765, 0x7f9a90, 0xcfc9a8, 0xfaedc6], 2.0));
    set(DOOR, m([0x0c1d21, 0x122a2f, 0x1c3a3e, 0x2c5053, 0x3c6765], 2.0));
    set(CLOCK, m([0x1b2f34, 0x4c6b6a, 0x72867c, 0x93a08f, 0xb8b697], 2.0));
    set(WOOD, m([0x3a2015, 0x5e2c1c, 0x8a3f24, 0xb8562e, 0xdc9a45], 2.0));
    set(NAIL_P, m([0x22363a, 0x7a4430, 0xb87048, 0xe6b878, 0xf3ddb0], 0.0));
    set(NAIL_I, m([0x2b4246, 0x6d766e, 0xbd9675, 0xefd9b0, 0xf8eed4], 1.0));
    set(SCAR, m([0x3b5252, 0x8a4a34, 0xc87a50, 0xf0d394, 0xf6e6be], 0.0));
    set(NOTE, m([0x35504f, 0x40585a, 0x5c7270, 0x8d9284, 0xc9b88c], 2.0));
    set(RECORD, m([0x0a171b, 0x12262b, 0x1c3539, 0x5a4a38, 0xc99a52], 2.0));
    set(SHADE, m([0x0b181c, 0x12262b, 0x1c3539, 0x31494a, 0x7d5a30], 2.0));
    set(INKLINE, flat(0x0b181c, 2.0));
    set(SEAM_P, m([0x071114, 0x0a171a, 0x0e2024, 0x1a2c2e, 0x24393a], 0.0));
    set(SEAM_I, m([0x060f12, 0x081417, 0x0b1a1e, 0x14262a, 0x24393a], 1.0));
    t
}

pub fn rgb(c: u32) -> Vec4 {
    Vec4::new((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32, 255.0) / 255.0
}
