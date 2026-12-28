@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var c0: texture_2d<f32>;
@group(0) @binding(2) var c1: texture_2d<f32>;
@group(0) @binding(3) var dt: texture_depth_2d;
@group(0) @binding(4) var seed_t: texture_2d<u32>;
@group(0) @binding(5) var lin: sampler;
@group(0) @binding(6) var text_t: texture_2d<f32>;
struct FL { step: u32 }
@group(0) @binding(0) var<uniform> F: FL;

@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return vec4f(p * 2. - 1., 0., 1.);
}
fn lind(p: vec2i) -> f32 { let z = textureLoad(dt, p, 0); return 4. * 420. / (420. - z * 416.); }
fn palm(a: i32) -> bool { return a == 7 || a == 13 || a == 26 || a == 32; }
// a finger growing out of its own palm is not an edge
fn same_hand(a: i32, b: i32) -> bool { if (min(a, b) == 20 && max(a, b) == 23) { return true; } return (palm(a) && b > a && b < a + 6) || (palm(b) && a > b && a < b + 6); }
// Contour seeds: a pixel owns a contour when it is nearer than a neighbour of another part.
@fragment fn fs_seed(@builtin(position) q: vec4f) -> @location(0) vec4u {
  let p = vec2i(q.xy); let m = vec2i(G.res.xy) - 1;
  let id = textureLoad(c1, p, 0).x; let z = lind(p);
  var e = false;
  for (var i = 0; i < 4; i++) {
    let o = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1))[i];
    let pp = clamp(p + o, vec2i(0), m); let z2 = lind(pp); let id2 = textureLoad(c1, pp, 0).x;
    if (abs(id2 - id) > .001 && z <= z2 && !same_hand(i32(id * 255. + .5), i32(id2 * 255. + .5))) { e = true; }
    if (z2 - z > .7) { e = true; }
  }
  return select(vec4u(65535u, 0u, 0u, 0u), vec4u(vec2u(p), 0u, 0u), e);
}
@fragment fn fs_flood(@builtin(position) q: vec4f) -> @location(0) vec4u {
  let p = vec2i(q.xy); let m = vec2i(textureDimensions(seed_t)) - 1; let s = i32(F.step);
  var best = vec2u(65535u, 0u); var bd = 1e9;
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
    let o = textureLoad(seed_t, clamp(p + vec2i(x, y) * s, vec2i(0), m), 0).xy;
    if (o.x != 65535u) { let d = vec2f(vec2i(o) - p); let l = dot(d, d); if (l < bd) { bd = l; best = o; } }
  } }
  return vec4u(best, 0u, 0u);
}

const PAPER = vec3f(.925, .866, .741);
const AMBER = vec3f(.835, .510, .118);
const RED = vec3f(.780, .130, .085);
const INK = vec3f(.068, .056, .050);

fn plates(p: vec2f) -> vec4f { // key-cut, amber-cut, red at a supersampled pixel
  return textureLoad(c0, clamp(vec2i(p), vec2i(0), vec2i(G.res.xy) - 1), 0);
}
@fragment fn fs_print(@builtin(position) q: vec4f) -> @location(0) vec4f {
  let S = G.res.z; let n = i32(S);
  let P = q.xy; // output pixel
  if (G.flags.x > .5) { var c = vec3f(0.); for (var y = 0; y < n; y++) { for (var x = 0; x < n; x++) { c += textureLoad(c0, vec2i(floor(P) * S) + vec2i(x, y), 0).xyz; } } return vec4f(c / S / S, 1.); }
  let U = G.res.w;
  var acc = vec3f(0.);
  let lampx = (G.vp * vec4f(G.lamp.xyz, 1.)); let lsc = vec2f(lampx.x, -lampx.y) / lampx.w;
  // Edges wander like cut lino, but not everywhere alike: long splinters in wood, clean on metal and glass.
  let id0 = i32(textureLoad(c1, clamp(vec2i(P * S), vec2i(0), vec2i(G.res.xy) - 1), 0).x * 255. + .5);
  var rough = .85; if (id0 >= 40 && id0 < 60) { rough = .35; } else if (id0 >= 88 && id0 < 104) { rough = .3; } else if (id0 >= 80 && id0 < 88) { rough = 1.5; }
  let rag = vec2f(vn(P * .23) - .5, vn(P * .23 + 31.) - .5) * 1.25 * rough * S;
  // The black is rolled ink on toothy paper: a faint grain along the block, never a hole.
  let grain = ss(.62, .80, vn(P * vec2f(.035, .75) + 7.) * .65 + vn(P * vec2f(.35, .5)) * .35) * vn(P * .009 + 5.);
  let fib = (h2(floor(P * .5)) - .5) * .012;
  for (var y = 0; y < n; y++) { for (var x = 0; x < n; x++) {
    let sp = floor(P) * S + vec2f(f32(x), f32(y)); let pk = sp + rag;
    let c = plates(pk); var key = c.x;
    let sd = textureLoad(seed_t, clamp(vec2i(pk), vec2i(0), vec2i(G.res.xy) - 1), 0).xy;
    if (sd.x != 65535u) {
      let o0 = textureLoad(c0, vec2i(sd), 0); let o1 = textureLoad(c1, vec2i(sd), 0);
      let d = distance(vec2f(sd), pk) / S;
      let own = f32(abs(textureLoad(c1, clamp(vec2i(pk), vec2i(0), vec2i(G.res.xy) - 1), 0).x - o1.x) < .002);
      let nn = (o1.zw - .5) * 2.; let ndc = vec2f(f32(sd.x) / G.res.x, 1. - f32(sd.y) / G.res.y) * 2. - 1.;
      let toL = normalize((vec2f(lsc.x, -lsc.y) - ndc) * vec2f(1.78, 1.) + 1e-4);
      let away = .5 - .5 * dot(normalize(nn + 1e-4), toL);
      let wv = .6 + .8 * vn(vec2f(sd) / S * .045);
      let lw = mix(1.3, 3.2, away * away) * wv * o1.y;
      if (d < mix(lw, lw * .55, own)) { key = 0.; }
    }
    let ca = plates(pk + vec2f(2.1, -1.4) * S);
    let cr = plates(pk + vec2f(-1.2, 1.0) * S);
    var col = PAPER * (1. + fib);
    if (ca.y < .5) { col = AMBER * (1. + .06 * grain + fib); }
    if (cr.z > .5) { col = RED; }
    col = mix(col, INK * (1. + .9 * grain), 1. - key);
    acc += col;
  } }
  var col = acc / (S * S);
  if (G.flags.w > .5) {
    let t = textureLoad(text_t, vec2i(P + (rag / S) * .35), 0);
    col = mix(col, select(PAPER, AMBER * 1.12, t.y > .5), t.x * (1. - .8 * f32(vn(P * .55) < .11)));
  }
  return vec4f(col, 1.);
}
