struct CharU { eye: vec4f, lids_l: vec4f, lids_r: vec4f, gaze: vec4f, ink: vec4f, ink2: vec4f, mouth: vec4f, style: vec4f }
struct MatU { key: vec4f, amb: vec4f, ext: vec4f }
struct Globals {
  vp: mat4x4f, lvp: array<mat4x4f, 5>,
  lamp: vec4f, cam: vec4f, fill: vec4f,
  res: vec4f,   // width and height in samples, samples per pixel side, samples per design pixel (the design is 1080 high)
  flags: vec4f, // view (0 print, 1 clay, 2 light shapes), radius of the penumbra, width scale of drawn lines, 0 when the lamp is out
  lamp2: vec4f, // strength, reach, falloff, -
  mats: array<MatU, 36>, chars: array<CharU, 2>,
  parts: array<vec4f, 128>, // per part number: where its cut edges are anchored (samples), how ragged, how much rim
}
// Whole-number hash: the same marks on every graphics card.
fn hi(a: i32, b: i32, c: i32) -> f32 {
  var h = bitcast<u32>(a) * 0x9E3779B1u ^ bitcast<u32>(b) * 0x85EBCA77u ^ bitcast<u32>(c) * 0xC2B2AE3Du;
  h = (h ^ (h >> 15u)) * 0x2C1B3C6Du; h = (h ^ (h >> 12u)) * 0x297A2D39u; h = h ^ (h >> 15u);
  return f32(h >> 8u) / 16777216.;
}
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0., 1.); return t * t * (3. - 2. * t); }
