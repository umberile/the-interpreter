struct CharU { eye: vec4f, lids_l: vec4f, lids_r: vec4f, gaze: vec4f, ink: vec4f, ink2: vec4f, mouth: vec4f, style: vec4f }
struct MatU { key: vec4f, amb: vec4f, ext: vec4f }
struct Globals {
  vp: mat4x4f, lvp: array<mat4x4f, 5>,
  lamp: vec4f, cam: vec4f, fill: vec4f, res: vec4f, flags: vec4f, lamp2: vec4f,
  mats: array<MatU, 28>, chars: array<CharU, 2>,
}
fn h1(n: f32) -> f32 { return fract(sin(n * 127.1 + 11.7) * 43758.547); }
fn h2(p: vec2f) -> f32 { return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.547); }
fn vn(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3. - 2. * f);
  return mix(mix(h2(i), h2(i + vec2f(1., 0.)), u.x), mix(h2(i + vec2f(0., 1.)), h2(i + vec2f(1., 1.)), u.x), u.y);
}
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0., 1.); return t * t * (3. - 2. * t); }
