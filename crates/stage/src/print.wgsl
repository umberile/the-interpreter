@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var c0: texture_2d<f32>;
@group(0) @binding(2) var c1: texture_2d<f32>;
@group(0) @binding(3) var dt: texture_depth_2d;
@group(0) @binding(4) var seed_t: texture_2d<u32>;
@group(0) @binding(5) var lin: sampler;
@group(0) @binding(6) var noise_t: texture_2d<f32>;
@group(0) @binding(7) var rep: sampler;
struct FL { step: u32 }
@group(0) @binding(0) var<uniform> F: FL;

fn vn(p: vec2f) -> f32 {
  let i = floor(p); let f = p - i; let u = f * f * (3. - 2. * f);
  return textureSampleLevel(noise_t, rep, (i + u + .5) / 256., 0.).x;
}
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return vec4f(p * 2. - 1., 0., 1.);
}
// A piece of the plates made new: nothing cut, nothing near.
struct New { @location(0) a: vec4f, @location(1) b: vec4f }
@vertex fn vs_wipe(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return vec4f(p * 2. - 1., 1., 1.);
}
@fragment fn fs_wipe() -> New { return New(vec4f(0.), vec4f(0.)); }

fn lind(p: vec2i) -> f32 { let z = textureLoad(dt, p, 0); return 4. * 420. / (420. - z * 416.); }
fn palm(a: i32) -> bool { return a == 7 || a == 13 || a == 26 || a == 32; }
// a finger growing out of its own palm is not an edge
fn same_hand(a: i32, b: i32) -> bool { if (min(a, b) == 20 && max(a, b) == 23) { return true; } return (palm(a) && b > a && b < a + 6) || (palm(b) && a > b && a < b + 6); }

// Contours: a sample owns one when it is nearer than a neighbour of another part. They are looked for sample by sample
// but kept on a grid of half the size, which holds the exact place.
@fragment fn fs_seed(@builtin(position) q: vec4f) -> @location(0) vec4u {
  let m = vec2i(G.res.xy) - 1; let b = vec2i(q.xy) * 2;
  // the block of 2 x 2 with its rim: ids and depths, corners left out
  var id: array<i32, 16>; var z: array<f32, 16>;
  for (var y = 0; y < 4; y++) { for (var x = 0; x < 4; x++) {
    if ((x == 0 || x == 3) && (y == 0 || y == 3)) { continue; }
    let p = clamp(b + vec2i(x, y) - 1, vec2i(0), m);
    id[y * 4 + x] = i32(textureLoad(c1, p, 0).x * 255. + .5); z[y * 4 + x] = lind(p);
  } }
  for (var k = 0; k < 4; k++) {
    let x = 1 + (k & 1); let y = 1 + (k >> 1u); let i = y * 4 + x; let a = id[i]; let za = z[i];
    // which way the neighbour lies, and whether there is air between the two
    var side = vec2u(0u); var air = 0u;
    for (var j = 0; j < 4; j++) {
      let n = i + array<i32, 4>(1, -1, 4, -4)[j]; let gap = z[n] - za;
      if ((id[n] != a && gap >= 0. && !same_hand(a, id[n])) || gap > .7) {
        // Written out, because the compiler of Direct3D cannot store to a component it has to look up.
        let to = 8192u | (u32(j & 1) << 14u); if (j < 2) { side.x |= to; } else { side.y |= to; }
        if (gap > 1.4) { air = 32768u; }
      }
    }
    if (any(side != vec2u(0u))) { return vec4u((vec2u(b + vec2i(x, y) - 1) | side) + vec2u(0u, air), 0u, 0u); }
  }
  return vec4u(65535u, 0u, 0u, 0u);
}
@fragment fn fs_flood(@builtin(position) q: vec4f) -> @location(0) vec4u {
  let p = vec2i(q.xy); let m = vec2i(textureDimensions(seed_t)) - 1; let s = i32(F.step);
  var best = vec2u(65535u, 0u); var bd = 1e9; let c = vec2f(p) * 2. + .5;
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
    let o = textureLoad(seed_t, clamp(p + vec2i(x, y) * s, vec2i(0), m), 0).xy;
    if (o.x != 65535u) { let d = vec2f(o & vec2u(8191u)) - c; let l = dot(d, d); if (l < bd) { bd = l; best = o; } }
  } }
  return vec4u(best, 0u, 0u);
}

const PAPER = vec3f(.925, .866, .741);
const AMBER = vec3f(.835, .510, .118);
const RED = vec3f(.780, .130, .085);
const INK = vec3f(.068, .056, .050);

fn plate(p: vec2f) -> vec4f { return textureSampleLevel(c0, lin, p / G.res.xy, 0.); } // key cut, amber cut, red, tone
fn ink(k: f32) -> f32 { return clamp((k - .5) * 1.7 + .5, 0., 1.); } // ink does not come in halves: a soft edge is pressed firm
fn px(p: vec2f) -> vec2i { return clamp(vec2i(floor(p)), vec2i(0), vec2i(G.res.xy) - 1); }
fn part(p: vec2f) -> i32 { return i32(textureLoad(c1, px(p), 0).x * 255. + .5); }
// The nearest contour, looked up in the four cells round the sample. What the grid holds are single samples; the line
// through them is found from their neighbours, so that a slanting edge is a line and not a staircase of dots.
struct Edge { at: vec2f, own: vec2f, d: f32, air: bool } // on the border, the sample it belongs to, how far, air behind it
fn cell(b: vec2i) -> vec2u { return textureLoad(seed_t, clamp(b, vec2i(0), vec2i(textureDimensions(seed_t)) - 1), 0).xy; }
fn spot(s: vec2u) -> vec2f { // on the border between two samples
  let f = vec2f((s >> vec2u(13u)) & vec2u(1u)) * (.5 - vec2f((s >> vec2u(14u)) & vec2u(1u)));
  return vec2f(s & vec2u(8191u)) + .5 + f;
}
fn way(s: vec2u) -> vec2f { return vec2f((s >> vec2u(13u)) & vec2u(1u)) * (1. - 2. * vec2f((s >> vec2u(14u)) & vec2u(1u))); }
// A sample stands for a stretch of the edge as long as its block.
fn off(s: vec2u, p: vec2f) -> f32 { let f = (s >> vec2u(13u)) & vec2u(1u); return length(max(abs(p - spot(s)) - select(vec2f(0.), vec2f(1.), f.yx == vec2u(1u) & f == vec2u(0u)), vec2f(0.))); }
fn near(p: vec2f, reach: f32) -> Edge {
  let b = vec2i(floor(p * .5 - .5)); var o = Edge(vec2f(0.), vec2f(0.), 1e6, false); var s = vec2u(65535u);
  for (var k = 0; k < 4; k++) {
    let c = cell(b + vec2i(k & 1, k >> 1u));
    if (c.x != 65535u) { let d = off(c, p); if (d < o.d) { o.d = d; s = c; } }
  }
  if (s.x == 65535u) { return o; }
  o.at = spot(s); o.own = vec2f(s & vec2u(8191u)) + .5; o.air = s.y > 32767u;
  if (o.d > reach) { return o; }
  let c = vec2i(s & vec2u(8191u)) >> vec2u(1u); let f = way(s);
  var w = 1.; var m = vec2f(0.); var xx = vec3f(0.);
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
    if (x == 0 && y == 0) { continue; }
    let e = cell(c + vec2i(x, y));
    if (e.x == 65535u || any((vec2i(e & vec2u(8191u)) >> vec2u(1u)) != c + vec2i(x, y)) || dot(way(e), f) <= 0.) { continue; }
    let q = spot(e) - o.at; w += 1.; m += q; xx += vec3f(q.x * q.x, q.y * q.y, q.x * q.y);
  } }
  if (w < 2.5) { return o; }
  m /= w; let v = xx / w - vec3f(m.x * m.x, m.y * m.y, m.x * m.y);
  let an = .5 * atan2(2. * v.z, v.x - v.y); let t = vec2f(cos(an), sin(an)); // the way they run
  let r = p - o.at - m; let k = clamp(dot(r, t), -2., 2.);
  let straight = ss(.5, .12, max(v.x + v.y - (v.x * t.x * t.x + v.y * t.y * t.y + 2. * v.z * t.x * t.y), 0.));
  o.d = mix(o.d, length(r - k * t), straight); return o;
}

@fragment fn fs_print(@builtin(position) q: vec4f) -> @location(0) vec4f {
  let S = G.res.z; let n = i32(ceil(S)); let K = G.res.w; let KL = K * G.flags.z;
  let P = floor(q.xy) * S; // first sample of this pixel
  if (G.flags.x > .5) { return vec4f(plate(P + S * .5).xyz, 1.); }
  // Edges wander like cut lino. The wandering belongs to the thing that is cut and travels with it: an edge that
  // moves keeps its shape. It is not alike everywhere: long splinters in wood, clean on metal and glass.
  let s0 = near(P + S * .5, 0.); let id0 = select(part(P), part(s0.own), s0.d < 9. * K);
  let pt = G.parts[clamp(id0, 0, 127)]; let U = (P + S * .5 - pt.xy) / K;
  let rag = vec2f(vn(U * .23) - .5, vn(U * .23 + 31.3) - .5) * 1.25 * pt.z * KL;
  // The black is rolled ink on toothy paper: a faint grain along the block, never a hole.
  let D = P / K;
  let grain = ss(.62, .80, vn(D * vec2f(.035, .75) + 7.) * .65 + vn(D * vec2f(.35, .5)) * .35) * vn(D * .009 + 5.);
  let fib = (textureLoad(noise_t, vec2i(D * .5) & vec2i(255), 0).x - .5) * .012;
  let lp = G.vp * vec4f(G.lamp.xyz, 1.); let lamp = vec2f(lp.x / lp.w * .5 + .5, .5 - lp.y / lp.w * .5) * G.res.xy;
  var acc = vec3f(0.);
  for (var y = 0; y < n; y++) { for (var x = 0; x < n; x++) {
    let pk = P + (vec2f(f32(x), f32(y)) + .5) * S / f32(n) + rag;
    var key = ink(plate(pk).x); var amber = ink(plate(pk + vec2f(2.1, -1.4) * KL).y); let red = ink(plate(pk + vec2f(-1.2, 1.) * KL).z);
    let sd = near(pk, 7. * KL);
    if (sd.d < 7. * KL) {
      let o1 = textureLoad(c1, px(sd.own), 0); let ids = i32(o1.x * 255. + .5); let ps = G.parts[clamp(ids, 0, 127)];
      let own = part(pk) == ids; let d = sd.d / KL;
      let out = normalize((o1.zw - .5) * vec2f(2., -2.) + 1e-4); // the way the form turns away, on the picture
      let away = .5 - .5 * dot(out, normalize(lamp - sd.at));
      let at = (sd.at - ps.xy) / K; let wv = .6 + .8 * vn(at * .045);
      let lw = mix(1.3, 3.2, away * away) * wv * o1.y;
      // Counterchange: a lit form is held by a black line, a dark form against the dark by a cut one.
      let dark = (1. - ink(plate(sd.at + out * 5. * KL).x)) * (1. - ss(.3, .7, textureLoad(c0, px(sd.own - out * 1.5 * KL), 0).x));
      if (own && ps.w > 0. && dark > .5 && sd.air) {
        // towards the lamp the cut is broad; round the back it thins, and is lost and found again
        let swell = vn(at * .026 + 3.); let lost = ss(.34, .60, vn(at * .017 + 11.) + .42 * (1. - away) * (1. - away));
        let rw = (.7 + 3.4 * (1. - away) * (1. - away) * swell + .9 * swell * swell) * lost * ps.w
          * select(1., ss(.74, .52, away), ids == 1); // round the back of his cropped skull it would be a hood
        // never thinner than a pixel and a half: where it would be, it runs out in a point
        let w = rw * KL / S; let wide = max(w, 1.5) * ss(.42, .75, w) * G.flags.w * S;
        let c = clamp(min(wide - sd.d + .5, wide * 2.), 0., 1.);
        if (c > key) { key = c; amber = 0.; }
      } else {
        key = min(key, 1. - clamp((mix(lw, lw * .55, f32(own)) - d) * KL + .5, 0., 1.) * f32(o1.y > .01));
      }
    }
    var col = mix(AMBER * (1. + .06 * grain + fib), PAPER * (1. + fib), amber);
    acc += mix(mix(INK * (1. + .9 * grain), col, key), RED, red); // the red block goes over both
  } }
  return vec4f(acc / f32(n * n), 1.);
}
