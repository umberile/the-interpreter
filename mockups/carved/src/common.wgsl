struct Frame {
  view_proj: mat4x4<f32>,
  inv_view_proj: mat4x4<f32>,
  view: mat4x4<f32>,
  cam: vec4<f32>,          // xyz eye, w subframe seed
  res: vec4<f32>,          // w, h, near, tan(half fovy)
  lamp: vec4<f32>,         // xyz bulb, w radius
  lamp_col: vec4<f32>,     // rgb intensity, w haze
  lamp_dir: vec4<f32>,     // axis of the shade, w cos outer
  rim: mat4x4<f32>,        // clip matrix of the cool door light
  rim_pos: vec4<f32>,
  rim_col: vec4<f32>,
  amb: vec4<f32>,          // cool ambient, w table height
  pool: vec4<f32>,         // table light pool: xyz centre, w radius
  pool_col: vec4<f32>,
  post: vec4<f32>,         // exposure, focus distance, aperture, grain
  eyes: array<vec4<f32>, 8>, // reserved
};

fn hash21(p: vec2<f32>) -> f32 {
  var q = fract(vec3<f32>(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
fn hash31(p: vec3<f32>) -> f32 {
  var q = fract(p * 0.1031);
  q += dot(q, q.zyx + 31.32);
  return fract((q.x + q.y) * q.z);
}
fn vnoise(p: vec3<f32>) -> f32 {
  let i = floor(p);
  let f = p - i;
  let u = f * f * (3.0 - 2.0 * f);
  let a = mix(mix(hash31(i), hash31(i + vec3(1.0, 0.0, 0.0)), u.x), mix(hash31(i + vec3(0.0, 1.0, 0.0)), hash31(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
  let b = mix(mix(hash31(i + vec3(0.0, 0.0, 1.0)), hash31(i + vec3(1.0, 0.0, 1.0)), u.x), mix(hash31(i + vec3(0.0, 1.0, 1.0)), hash31(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
  return mix(a, b, u.z);
}
fn ign(p: vec2<f32>, seed: f32) -> f32 {
  let q = p + 5.588238 * seed;
  return fract(52.9829189 * fract(0.06711056 * q.x + 0.00583715 * q.y));
}
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }

// material ids
const M_SKIN = 1u;
const M_HAIR = 2u;
const M_FELT = 3u;
const M_EYE = 4u;
const M_METAL = 5u;
const M_WOOD = 6u;
const M_WALL = 7u;
const M_PAPER = 8u;
const M_BULB = 9u;
const M_LED = 10u;
const M_PLASTIC = 11u;
const M_DECAL = 12u;
const M_FROST = 13u;
const M_TEETH = 14u;
const M_ENAMEL = 15u;
const M_GLASS = 20u;
