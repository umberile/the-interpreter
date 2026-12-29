// The finished print laid under the window: a shift, sharp at any fraction of a pixel, and a veil of ink for menus.
struct Show { at: vec2f, step: vec2f, veil: f32, linear: f32, exact: f32, quick: f32 }
@group(0) @binding(0) var<uniform> W: Show;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return vec4f(p * 2. - 1., 0., 1.);
}
@fragment fn fs(@builtin(position) q: vec4f) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(pic)); let p = W.at + q.xy * W.step;
  var o: vec3f;
  if (W.exact > .5) { o = textureLoad(pic, vec2i(p), 0).xyz; } else if (W.quick > .5) { o = once(p, size); } else { o = between(p, size); }
  // past the edge of a print that was made for a smaller window there is only ink
  if (any(p < vec2f(0.)) || any(p > size)) { o = vec3f(.068, .056, .050); }
  o = clamp(mix(o, vec3f(.068, .056, .050), W.veil), vec3f(0.), vec3f(1.));
  // The print is kept in the numbers a screen takes. A window that wants light instead gets it converted.
  if (W.linear > .5) { o = select(pow((o + .055) / 1.055, vec3f(2.4)), o / 12.92, o <= vec3f(.04045)); }
  return vec4f(o, 1.);
}
// One read. The step from one pixel of the print to the next is made as steep as a pixel of the window.
fn once(p: vec2f, size: vec2f) -> vec3f {
  let b = floor(p - .5) + .5; let f = clamp((p - b - .5) / min(W.step, vec2f(1.)) + .5, vec2f(0.), vec2f(1.));
  return textureSampleLevel(pic, lin, (b + f) / size, 0.).xyz;
}
fn between(p: vec2f, size: vec2f) -> vec3f { // Catmull-Rom in nine reads instead of sixteen
  let b = floor(p - .5) + .5; let f = p - b;
  let w0 = f * (-.5 + f * (1. - .5 * f)); let w1 = 1. + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (.5 + f * (2. - 1.5 * f)); let w3 = f * f * (-.5 + .5 * f);
  let w = w1 + w2; let c = (b + w2 / w) / size; let a = (b - 1.) / size; let d = (b + 2.) / size;
  return textureSampleLevel(pic, lin, c, 0.).xyz * w.x * w.y
    + (textureSampleLevel(pic, lin, vec2f(a.x, c.y), 0.).xyz * w0.x + textureSampleLevel(pic, lin, vec2f(d.x, c.y), 0.).xyz * w3.x) * w.y
    + (textureSampleLevel(pic, lin, vec2f(c.x, a.y), 0.).xyz * w0.y + textureSampleLevel(pic, lin, vec2f(c.x, d.y), 0.).xyz * w3.y) * w.x
    + textureSampleLevel(pic, lin, a, 0.).xyz * w0.x * w0.y + textureSampleLevel(pic, lin, vec2f(d.x, a.y), 0.).xyz * w3.x * w0.y
    + textureSampleLevel(pic, lin, vec2f(a.x, d.y), 0.).xyz * w0.x * w3.y + textureSampleLevel(pic, lin, d, 0.).xyz * w3.x * w3.y;
}
