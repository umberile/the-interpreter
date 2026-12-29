@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var shadow_t: texture_depth_2d_array;
@group(0) @binding(2) var shadow_s: sampler_comparison;
@group(0) @binding(3) var face_t: texture_2d_array<f32>;
@group(0) @binding(4) var lin: sampler;
@group(0) @binding(5) var noise_t: texture_2d<f32>;
@group(0) @binding(6) var rep: sampler;

fn vn(p: vec2f) -> f32 { // smooth noise out of a small texture instead of arithmetic
  let i = floor(p); let f = p - i; let u = f * f * (3. - 2. * f);
  return textureSampleLevel(noise_t, rep, (i + u + .5) / 256., 0.).x;
}

struct VI { @location(0) rest: vec3f, @location(1) st: vec2f, @location(2) a: vec4f, @location(3) ids: u32, @location(4) pos: vec3f, @location(5) nt: vec4f }
struct VO { @builtin(position) clip: vec4f, @location(0) w: vec3f, @location(1) n: vec3f, @location(2) rest: vec3f, @location(3) st: vec2f, @location(4) a: vec4f, @location(5) @interpolate(flat) ids: u32 }

@vertex fn vs(v: VI) -> VO {
  var c = G.vp * vec4f(v.pos, 1.); if ((v.ids & 255u) == 26u) { c.z -= 5e-5 * c.w; } // marks lie on top of what they are cut into
  return VO(c, v.pos, v.nt.xyz, v.rest, v.st, vec4f(v.nt.w, v.a.xyz), v.ids); }

struct LM { m: mat4x4f }
@group(0) @binding(0) var<uniform> LMU: LM;
@vertex fn vs_shadow(@location(4) pos: vec3f) -> @builtin(position) vec4f { return LMU.m * vec4f(pos, 1.); }

struct Lit { k: i32, uv: vec2f, z: f32 }
fn lamp_uv(p: vec3f) -> Lit {
  let d = p - G.lamp.xyz; let a = abs(d);
  var k = 0;
  if (a.x >= a.y && a.x >= a.z) { k = select(1, 0, d.x > 0.); }
  else if (a.y >= a.z) { k = 2; if (d.y > 0.) { return Lit(-1, vec2f(0.), 0.); } }
  else { k = select(3, 4, d.z > 0.); }
  let c = G.lvp[k] * vec4f(p, 1.);
  return Lit(k, vec2f(c.x, -c.y) / c.w * .5 + .5, c.z / c.w - .00012);
}
fn lamp_shadow(p: vec3f) -> f32 {
  let q = lamp_uv(p); if (q.k < 0) { return 1.; }
  let r = G.flags.y / 2048.;
  var s = 0.;
  // Eight taps on a fixed spiral: the penumbra is only wide enough to give the gouge something to taper in.
  for (var i = 0; i < 8; i++) {
    let t = f32(i) + .5; let o = sqrt(t / 8.) * r; let an = t * 2.39996;
    s += textureSampleCompareLevel(shadow_t, shadow_s, q.uv + vec2f(cos(an), sin(an)) * o, q.k, q.z);
  }
  return s / 8.;
}
fn lamp_tap(p: vec3f) -> f32 {
  let q = lamp_uv(p); if (q.k < 0) { return 1.; }
  return textureSampleCompareLevel(shadow_t, shadow_s, q.uv, q.k, q.z);
}

// One field of gouge marks. st.x runs across the cuts, st.y along them (both cm).
// w: 0 = uncut black, 1 = cleared to paper. Returns coverage of the cut.
fn gouge(at: vec2f, w: f32, pitch0: f32, len0: f32, seed: f32, wild: f32) -> f32 {
  // No knife is finer than the paper shows: where cuts would lie closer than five pixels every second one is left out,
  // and again, so that there is black and paper and nothing between. Longer cuts go with it.
  let px = length(vec2f(dpdx(at.x), dpdy(at.x)));
  let fine = max(px * G.res.z * 5. / pitch0, 1.); let step = exp2(ceil(log2(fine) - .08));
  let st = at; let pitch = pitch0 * step; let len = len0 * sqrt(step);
  let aa = max(px / pitch * 1.15, 1e-4);
  if (w <= .001) { return 0.; }
  let wob = (vn(vec2f(st.y / len * .9 + seed, st.x / pitch * .13)) - .5) * .9 + (vn(vec2f(st.y / pitch * .22 + seed, st.x / pitch * .5)) - .5) * .30;
  let s = st.x / pitch + wob; let sd = i32(seed * 10.);
  let row = floor(s); let f = abs(fract(s) - .5) * 2.;
  let r = hi(i32(row), 0, sd);
  let t = st.y / len + r * 7.;
  let c = floor(t); let tf = fract(t);
  let r2 = hi(i32(row), i32(c), sd + 7);
  let tap = ss(0., .42, tf) * (1. - ss(.86, 1., tf)); // the tool goes in on a point and lifts out short
  let g = mix(tap, 1., ss(.42, .8, w));
  let skip = select(1., .45 + .9 * hi(i32(row), 1, sd), wild > .5); // on cloth no two cuts go equally deep
  var width = w * skip * mix(.80 + .40 * r2, .15 + 1.5 * r2, wild) * g * 1.24 + ss(.80, 1., w) * .7;
  if (width < .09) { return 0.; }
  return ss(-aa, aa, width - f);
}
fn aast(d: f32) -> f32 { let w = max(length(vec2f(dpdx(d), dpdy(d))), 1e-5); return clamp(d / w + .5, 0., 1.); }

struct Ey { ink: f32, cut: f32 }
// The eye is drawn, not modelled: a shape evaluated on the lid's sphere, so it is exact at any size and every
// lid position is just a number. The knife wanders a little, like everywhere else.
fn eye(rest: vec3f, ch: CharU, side: f32) -> Ey {
  let c = vec3f(ch.eye.x * side, ch.eye.yz); let r = ch.eye.w; let lids = select(ch.lids_r, ch.lids_l, side > 0.);
  let d = rest - c; let k = r / 1.42;
  // The last bit of the way the lid comes faster, and at 0 it lies on the lower one: the eye is shut.
  let lid = select(lids.x, mix(-.8 * max(lids.y, 0.) - .1, .3, max(lids.x, 0.) / .3), lids.x < .3);
  let u = atan2(d.x * side, d.z) * r; var v = asin(clamp(d.y / length(d), -1., 1.)) * r;
  if (d.z < 0. || length(d) > r * 1.6 || abs(u) > 2.5 * k || abs(v) > 1.9 * k) { return Ey(0., 0.); }
  v += (vn(vec2f(u * 2.6 + side * 9., 1.7)) - .5) * .07;
  let n = u / (1.62 * k); let nn = clamp(n, -1., 1.);
  // Upper lid: flat over the inner third, falling to a low outer corner. Lower lid: a shallow, late curve.
  let corner = lids.z * .16 * nn;
  let au = pow(max(1. - pow(abs(nn), 2.3), 0.), .80) * (1. - .20 * nn); let al = pow(max(1. - pow(abs(nn), 2.), 0.), .85) * (1. + .25 * nn);
  let yl = corner - lids.y * .44 * al * k; let yo = corner + lid * .72 * au * k; let yu = max(yo, yl + .01);
  let inside = aast(min(yu - v, v - yl)) * f32(abs(n) < 1.);
  let g = vec2f(ch.gaze.x * side, ch.gaze.y) * r; let e = vec2f(u, v) - g; let di = length(e * vec2f(1., .96));
  let iris = aast(.76 * k - di);
  // one hard wedge of lamp in the eye, on the lamp's side
  let hs = ch.gaze.z * side; let hx = e.x * hs - .30 * k; let hy = e.y - .20 * k; let hl = aast(min(min(.15 * k - abs(hx), .19 * k - abs(hy)), .13 * k + hx * .8 + hy * .45));
  var ball = max(1. - iris, hl * f32(lid > .25));
  let shade = (.10 + .20 * ss(.5, 1.0, lid)) * k * (1. + .35 * nn); // shadow of the upper lid on the ball
  ball *= aast(yu - shade * .72 - v);
  // the lower the lid, the heavier its line
  let lw = (.085 + .085 * ss(-1., .8, n)) * (1. + .75 * ss(1.15, .45, lid)) * k * ss(1.34, .96, n) * ss(-1.10, -.85, n);
  let tail = corner - max(n - 1., 0.) * .75; let yline = select(yu, tail, n > 1.);
  let upper = aast(lw - abs(v - yline - lw * .55));
  let low = aast(k * (.028 + .034 * ss(-.4, .5, n)) * ss(-1.0, -.8, n) * ss(1.10, .85, n) - abs(v - yl + .02));
  let gap = (.42 - .10 * lid) * k; let yc = yu + gap * (.5 + .5 * au) + .05;
  let crease = aast(.055 * k * ss(-.95, -.2, n) * ss(1.25, .7, n) * ss(-.3, .4, lid) - abs(v - yc));
  ball *= aast((mix(-1.2, 1.35, lids.w) - n) * 1.62 * k); // where the face is in the dark there is no lone eye
  var o: Ey; o.ink = max(max(max(upper, low), crease), inside * (1. - ball)); o.cut = inside * ball * (1. - upper) * (1. - low);
  return o;
}

struct FO { @location(0) c: vec4f, @location(1) i: vec4f }

// What every material wants to know about a point. Each has a program of its own, so that none is long to compile.
struct Here { mi: u32, ci: u32, id: u32, M: MatU, n: vec3f, l: vec3f, dist: f32, ndl: f32, fres: f32, seed: f32 }
fn here(v: VO) -> Here {
  var h: Here; h.mi = v.ids & 255u; h.ci = (v.ids >> 8u) & 255u; h.id = v.ids >> 16u; h.M = G.mats[h.mi]; h.seed = f32(h.id) * 3.7;
  let vd = normalize(G.cam.xyz - v.w); h.n = normalize(v.n); if (dot(h.n, vd) < -.25) { h.n = -h.n; }
  let L = G.lamp.xyz - v.w; h.dist = length(L); h.l = L / h.dist; h.ndl = dot(h.n, h.l); h.fres = 1. - max(dot(h.n, vd), 0.);
  return h;
}
// How much lamp reaches the point: the tone, and the lamp's own part of it. `sh` is 0 in somebody's shadow.
struct Lamp { tone: f32, key: f32 }
fn lamp(v: VO, h: Here, sh: f32) -> Lamp {
  let fall = min(pow(G.lamp2.y / h.dist, G.lamp2.z), 1.6);
  var cone = ss(G.lamp.w - .02, G.lamp.w + .02, h.l.y); if (h.id < 42u) { cone = mix(.62, 1., cone); }
  let ao = v.a.x; let key = max(h.ndl, 0.) * sh * cone * fall * G.lamp2.x * mix(ao, 1., .35);
  return Lamp((key + G.fill.w * pow(max(dot(h.n, G.fill.xyz) * .5 + .5, 0.), 2.) * ao * h.M.ext.y) * v.a.y, key);
}
fn above(v: VO, h: Here) -> vec3f { return v.w + h.n * .35 + h.l * .25; }
struct Two { key: f32, amber: f32 }
// The black block and the amber block, cut along `st` as far as the tone says.
fn cuts(st: vec2f, tone: f32, h: Here, wild: f32) -> Two {
  let M = h.M; let w = ss(M.key.x, M.key.y, tone); let wa = ss(M.amb.x, M.amb.y, tone);
  return Two(gouge(st, w, M.key.z, M.key.w, h.seed, wild), gouge(st + vec2f(M.key.z * .5, 1.3), wa, M.key.z * M.amb.z, M.key.w * 1.3, h.seed + 5., wild * .5));
}
fn carved(cut: f32, amber: f32, red: f32, tone: f32, h: Here) -> FO {
  return FO(vec4f(cut, amber, red, tone), vec4f(f32(h.id) / 255., h.M.ext.w, h.n.xy * .5 + .5));
}
// Views for judging the sculpt: clay, or the shapes of light as flat colours.
fn plain(v: VO, h: Here) -> FO {
  var c: vec3f;
  if (G.flags.x > 1.5) { c = vec3f(.07); if (v.a.x > .24) { c = vec3f(.83, .51, .12); } if (v.a.x > .6) { c = vec3f(.92, .87, .74); } }
  else { let k = max(dot(h.n, normalize(vec3f(.55, .6, .6))), 0.) * .75 + .22 * (h.n.y * .5 + .5) + .05; c = pow(vec3f(k), vec3f(.8)); }
  return FO(vec4f(c, 1.), vec4f(f32(h.id) / 255., 0., h.n.xy * .5 + .5));
}

@fragment fn fs_face(v: VO) -> FO {
  let h = here(v); let M = h.M; let ch = G.chars[h.ci]; let R = v.rest; let tone = v.a.x * G.lamp2.w; let pitch = M.key.z;
  if (G.flags.x > .5) {
    var o = plain(v, h); let e1 = eye(R, ch, 1.); let e2 = eye(R, ch, -1.);
    o.c = vec4f(mix(mix(o.c.xyz, vec3f(.95), max(e1.cut, e2.cut)), vec3f(.05), max(e1.ink, e2.ink)), 1.); return o;
  }
  let th = atan2(R.x, R.z + 1.);
  // Small feelings have to be seen from across the room. What the skin does the ink does more: brows go further than
  // the bone under them, and grow heavy when they are drawn together.
  let ax = abs(R.x); let own = select(vec4f(ch.ink2.yw, ch.style.w, 0.), vec4f(ch.ink2.xz, ch.style.z, 0.), R.x > 0.);
  let far = own.xy / (1. + .6 * abs(own.xy)); // but a face that is beside itself does not need it
  let lift = far.x * ss(3.4, 1.2, ax) * ss(.7, 1.2, ax) * .42 + far.y * ss(2.2, 4., ax) * ss(6.8, 5.2, ax) * .62;
  let droop = own.z * .42 * ss(.2, 1., ax / ch.mouth.z) * ss(1.5, .6, abs(R.y - ch.mouth.x)) * f32(R.z > 3.);
  let uv = vec2f(th / 4. + .5, (R.y + 14.) / 24.); let layer = i32(h.ci) * 2;
  var k0 = (textureSampleLevel(face_t, lin, uv - vec2f(0., droop / 24.), layer, 0.) - .5) * .8; // brows and mouth, and lines that come and go
  // The strokes of the brows lie between .6 and 3 above the eyes. They go by themselves: the lines of the forehead stay.
  let was = R.y - lift; let brow = f32(R.z > 0. && was > .6 && was < 3.);
  if (R.z > 0. && R.y > .6 && R.y < 3.) { k0.x = -.4; }
  if (brow > 0.) { k0.x = max(k0.x, (textureSampleLevel(face_t, lin, uv - vec2f(0., lift / 24.), layer, 0.).x - .5) * .8); }
  let k1 = (textureSampleLevel(face_t, lin, uv, layer + 1, 0.) - .5) * .8;
  // Marks follow the form: arched over the brow, rising from the mouth to the ear on the cheek, round the neck.
  let at = abs(th); let low = ss(1.5, -1.5, R.y) * ss(-13., -10., R.y);
  let phi = R.y + mix(1.5 * at * at, -2.6 * max(at - .30, 0.), low);
  let st = vec2f(phi, th * 8.);
  let w = ss(M.key.x, M.key.y, tone); var cut = gouge(st, w, pitch, M.key.w, h.seed, .25);
  let wa = ss(M.amb.x, M.amb.y, tone); var acut = gouge(st + vec2f(pitch * .5, 1.3), wa, pitch * M.amb.z, M.key.w * 1.3, h.seed + 5., .25);
  let rag = (vn(R.xy * 7.) - .5) * .05;
  var hair = 0.;
  if (ch.style.x > 0.) { hair = aast(k1.z + (vn(vec2f(th * 26., R.y * 1.5)) - .5) * .10); if (at > 1.99) { hair = 1.; } }
  cut *= 1. - hair; acut *= 1. - hair;
  // Drawn ink: always-there lines, then lines that the expression brings up.
  var ink = aast(k0.x + rag + brow * .07 * ch.ink.x);
  ink = max(ink, aast(k0.y + rag - (1. - ch.ink.x) * .16));
  ink = max(ink, aast(k0.z + rag - (1. - ch.ink.y) * .16));
  ink = max(ink, aast(k0.w + rag - (1. - ch.ink.z) * .16));
  ink = max(ink, aast(k1.y + rag - (1. - ch.ink.w) * .16));
  // the corner of the mouth: a hook that goes down with it, or up
  let mc = own.z; let ma = vec2f(ch.mouth.z - .12, ch.mouth.x + ch.mouth.y * ch.mouth.z * ch.mouth.z + .42 * mc); let mv = vec2f(.75, .85 * mc - .10 * sign(mc));
  let mt = clamp(dot(vec2f(ax, R.y) - ma, mv) / dot(mv, mv), 0., 1.);
  let hook = .21 * ss(.12, .7, abs(mc)) * (1. - .75 * mt) - length(vec2f(ax, R.y) - ma - mv * mt);
  if (R.z > 3. && abs(mc) > .12) { ink = max(ink, aast(hook + rag)); }
  if (R.y > 9.5) { ink = 0.; }
  if (ch.style.y > .5) { // where an inky finger has been: a blot, and the smear it was wiped into
    let b = R.xy - vec2f(1.5, -8.95); let l = dot(b, vec2f(.80, .60)); let q = dot(b, vec2f(-.60, .80));
    let body = .62 - length(vec2f(l * select(1., .55, l > 0.), q * 1.35)) + (vn(R.xy * 3.1) - .5) * .30;
    ink = max(ink, aast(min(body, (vn(vec2f(q * 7., l * .7)) - .30 + .45 * (.5 - l)) * .8)) * f32(R.z > 2.));
  }
  cut = min(cut, 1. - ink);
  // Mouth interior: the strip of skin stretched between the lips when the jaw drops.
  let ml = ch.mouth.x + ch.mouth.y * R.x * R.x; let my = R.y - ml;
  if (abs(R.x) < ch.mouth.z + .1 && R.z > 4. && abs(my) < .13 && ch.mouth.w > .02) {
    let up = (my + .13) / .26; cut = f32(up > .70 && abs(R.x) < ch.mouth.z * .68 && ch.mouth.w > .25); acut = 0.;
  }
  let e = eye(R, ch, select(-1., 1., R.x > 0.)); let lit = f32(tone > .20);
  cut = min(cut, 1. - e.ink); if (e.cut > 0.) { cut = max(cut, e.cut * G.flags.w); acut = max(acut * (1. - e.cut), e.cut * lit); }
  return carved(cut, acut, 0., tone, h);
}

// Cloth: black, with its lit edge cut clean.
@fragment fn fs_cloth(v: VO) -> FO {
  let h = here(v); let M = h.M; if (G.flags.x > .5) { return plain(v, h); }
  let t = lamp(v, h, lamp_shadow(above(v, h))); let tone = t.tone; let key = t.key;
  let w = ss(M.key.x, M.key.y, tone * select(.5, 1., v.a.w > .5)); // the body is drawn by hand, the sleeves by the light
  var cut = gouge(v.st, w, M.key.z, M.key.w, h.seed, M.ext.z);
  let e = ss(.02, .5, key) * .30; cut = max(cut, aast(h.fres - (.93 - e)) * f32(key > .05));
  if (v.a.w > 1.) {
    // In the black an arm is drawn by its folds: a cut along each crest, broad where it turns to the lamp, thin where
    // it only turns up, none where it turns away. Each starts and stops at its own place round the arm.
    let turned = ss(-.75, .55, h.ndl) * .85 + ss(.0, .9, h.n.y) * .4;
    let run = vn(vec2f(v.rest.y * 1.15 + floor(v.st.x / 2.6 + .5) * 5.7, h.seed)) ;
    let hw = (v.a.w - 1.) * turned * (ss(.30, .70, run) * .52) * (1. - ss(.25, .7, tone)) * G.flags.w;
    let pw = max(length(vec2f(dpdx(v.rest.z), dpdy(v.rest.z))), 1e-5);
    let least = .75 * G.res.z * pw; cut = max(cut, clamp((max(hw, least) - abs(v.rest.z)) / pw + .5, 0., 1.) * f32(hw > .07));
  }
  let cloth = cut;
  if (v.a.w > .5) { let hem = max(aast(.22 - v.a.z), aast(.07 - abs(v.a.z - 1.5)) * f32(vn(v.st.yx * 1.1) > .35)); cut = max(cut, hem); } // the cuff: a turned edge and its stitching
  else if (v.a.w > 0.) { let ln = aast(v.a.w * (.35 + 1.1 * vn(v.rest.xy * 1.7 + v.rest.z)) - abs(v.a.z)); cut = max(cut, ln * f32(cut < .5)); } // lapel and button line
  return carved(mix(cloth, cut, G.flags.w), 0., 0., tone, h);
}

@fragment fn fs_hand(v: VO) -> FO {
  let h = here(v); let M = h.M; if (G.flags.x > .5) { return plain(v, h); }
  let t = lamp(v, h, lamp_shadow(above(v, h))); let tone = t.tone; let r = v.rest;
  let c = cuts(v.st, tone, h, M.ext.z); var cut = c.key;
  let fw = ss(M.key.x, M.key.y, tone);
  // the hatching of the palm runs out between the roots of the fingers, one cut further than the next
  let q = v.st.x / M.key.z; let further = (hi(i32(floor(q)), 3, 7) - .4) * 4.2 - abs(fract(q) - .5) * 1.6;
  if (max(r.z - 10.2, r.x - 5.2) - further > .0) {
    // Fingers are too small for hatching: one clean edge. Where the lamp does not reach, the whole side that faces us
    // is cut, or only a dot would be left of each.
    cut = aast(fw - mix(.07, .34, ss(.0, .12, t.key)) - .14 * (vn(r.xz * vec2f(3.2, 1.1) + h.seed) - .5)) * f32(fw > .001);
  }
  if (h.id >= 32u && h.id < 38u) {
    // The writing hand of the inspector: a few blots where the pen leaks, on the sides of the first two fingers and the
    // thumb. None goes across a finger: its lit edge and its outline stay whole.
    var blot = -1.;
    let at = array<vec4f, 5>(vec4f(3.45, .42, 16.3, .31), vec4f(3.35, .62, 15.3, .22), vec4f(1.55, .42, 16.2, .30), vec4f(5.70, -.95, 8.7, .34), vec4f(5.35, -.75, 7.6, .24));
    for (var k = 0; k < 5; k++) { let q = r - at[k].xyz; blot = max(blot, at[k].w - length(q * vec3f(1., 1., .45))); }
    // it settles in the lines of the skin, so its edge is torn along the finger
    cut = min(cut, 1. - aast(blot + (vn(vec2f(r.x * 6. + r.y * 5., r.z * 1.6)) - .5) * .42));
  }
  return carved(cut, c.amber, 0., tone, h);
}

@fragment fn fs_hair(v: VO) -> FO {
  let h = here(v); if (G.flags.x > .5) { return plain(v, h); }
  let t = lamp(v, h, lamp_shadow(above(v, h))); let c = cuts(v.st, t.tone, h, h.M.ext.z); return carved(c.key, c.amber, 0., t.tone, h);
}

@fragment fn fs_table(v: VO) -> FO {
  let h = here(v); if (G.flags.x > .5) { return plain(v, h); }
  let at = above(v, h); var sh = lamp_shadow(at);
  for (var k = 0; k < 6; k++) { let q = f32(k) * 1.0472; sh = min(sh, lamp_tap(at + vec3f(cos(q), 0., sin(q)) * 1.8)); } // no pinholes of light between an arm and a chest
  let tone = lamp(v, h, sh).tone * (1. - ss(9., 27., v.w.z + 7. * vn(vec2f(v.w.x * .11, 3.)) + .10 * abs(v.w.x)));
  let c = cuts(v.st, tone, h, h.M.ext.z); return carved(c.key, c.amber, 0., tone, h);
}

@fragment fn fs_thing(v: VO) -> FO {
  let h = here(v); let M = h.M; let kind = i32(M.ext.x);
  if (G.flags.x > .5) { return plain(v, h); }
  // lines cut straight into the black go out with the lamp, except the window's
  var on = 1.; if (G.flags.w < 1. && !(h.id > 83u && h.id < 87u)) { on = f32(vn(v.st * .9 + v.rest.xz * .7 + h.seed) < G.flags.w * 1.3 - .15); }
  if (kind == 4) { return carved(M.key.y * on, M.key.x, 0., 0., h); }
  if (kind == 5) { return carved(0., 0., 1., 0., h); }
  if (kind == 10) { return carved(f32(vn(v.st.yx * vec2f(.22, .9) + h.seed) > 0.5 - M.key.x) * on, 0., 0., 0., h); } // a line cut straight into the dark
  if (kind == 11) { let r = length(v.rest.xz); return carved(1., gouge(vec2f(atan2(v.rest.x, v.rest.z) * 7., r), ss(11.2, 6.2, r), .8, 9., 2., .5), 0., 0., h); } // the lamp's own light
  var sh = 1.; if (h.id < 120u) { sh = lamp_shadow(above(v, h)); } // nobody's shadow reaches the stove: it would be lost
  let tone = lamp(v, h, sh).tone; let c = cuts(v.st, tone, h, M.ext.z); var cut = c.key;
  if (kind == 8) { let k = fract(v.st.x / 1.25); let e = min(k, 1. - k) * 1.25; cut = min(cut, 1. - aast(.045 - e) * f32(abs(v.st.y) > 1.2 && tone > M.key.y)); } // ruled, where the page is light enough to show it
  if (kind == 9) { // reel flange: three windows show the tape wound inside
    let q = v.rest.xz; let r = length(q); let a3 = abs(fract(atan2(q.x, q.y) / 6.28318 * 3.) - .5) * 2.;
    let win = min(min(r - 1.75, 4.15 - r), (a3 - .30) * r * .9);
    cut *= 1. - aast(win); let e = min(abs(r - 1.2), abs(r - 4.75)); cut *= 1. - aast(.07 - e);
  }
  return carved(cut, c.amber, 0., tone, h);
}

// An authored mark: a thin strip lying on what it is cut into. Its edge is a true coverage, and it never gets thinner
// than a line the press can hold: past that it stops.
@fragment fn fs_mark(v: VO) -> @location(0) vec4f {
  let M = G.mats[26]; let px = max(length(vec2f(dpdx(v.st.x), dpdy(v.st.x))), 1e-5);
  let vd = normalize(G.cam.xyz - v.w); let n = normalize(v.n); let nv = dot(n, vd);
  var tone = v.a.x; let tied = v.a.z > 15.5; let md = i32(v.a.z + .5) & 15; let id = v.ids >> 16u;
  if (tied) { tone *= G.lamp2.w; } else {
    let L = G.lamp.xyz - v.w; let dist = length(L); let l = L / dist;
    let fall = min(pow(G.lamp2.y / dist, G.lamp2.z), 1.6); let sh = lamp_shadow(v.w + n * .35 + l * .25);
    var cone = ss(G.lamp.w - .02, G.lamp.w + .02, l.y); if (id < 42u) { cone = mix(.62, 1., cone); }
    tone = max(dot(n, l), 0.) * sh * cone * fall * G.lamp2.x;
  }
  let sw = ss(M.key.x, M.key.y, tone); var hw = v.a.y;
  if (md == 1) { hw *= mix(1.25, .8, sw); } else if (md == 2) { hw *= mix(.45, 1., sw); } else if (md == 4) { hw *= ss(.22, .08, tone); } else { hw *= sw; }
  let wob = (vn(vec2f(v.st.y * .9, v.a.w * 7.)) - .5) * hw * .9 + (vn(vec2f(v.st.y * 4.3, v.a.w * 3.)) - .5) * .05;
  let least = .7 * G.res.z; let w = hw * select(1., G.flags.w, md != 1) / px;
  // a thin mark keeps the width that a press can hold and runs out in a point
  let wide = max(w, least) * ss(least * .22, least * .55, w);
  let c = clamp(min(wide - abs(v.st.x + wob) / px + .5, wide * 2.), 0., 1.);
  if (c < .02 || nv < .03) { discard; }
  return vec4f(f32(md != 1), f32(md == 3), 0., c);
}

// Glass: only its edges and one long reflection are cut, the rest is not there.
fn slit(q: f32, y: f32, at: f32, w: f32, lo: f32, hi: f32, px: f32) -> f32 {
  let h = w * ss(lo, lo + 1.7, y) * ss(hi, hi - 1.6, y); return clamp((h - abs(q - at)) / px + .5, 0., 1.) * f32(h > px * .3);
}
@fragment fn fs_glass(v: VO) -> @location(0) vec4f {
  let r = v.rest; let n = normalize(v.n); let vd = normalize(G.cam.xyz - v.w); let q = atan2(r.x, r.z);
  let nv = abs(dot(n, vd)); let pn = max(length(vec2f(dpdx(nv), dpdy(nv))), 1e-5); let pq = max(length(vec2f(dpdx(q), dpdy(q))), 1e-5);
  let rr = length(r.xz); let pr = max(length(vec2f(dpdx(rr), dpdy(rr))), 1e-5); let py = max(length(vec2f(dpdx(r.y), dpdy(r.y))), 1e-5);
  let least = 1.1 * G.res.z; var c = 0.;
  if (abs(n.y) > .8) { c = clamp((rr - v.a.z) / pr + least + .5, 0., 1.); } // a level seen from above: the line round it
  else {
    c = clamp((.24 - nv) / pn + .5, 0., 1.);
    c = max(c, max(slit(q, r.y, .62, .13, 1., 5.9, pq), max(slit(q, r.y, .60, .09, 6.9, 9.9, pq), slit(q, r.y, .36, .035, 1.6, 5., pq))));
    c = max(c, clamp((r.y - 10.35) / py + least + .5, 0., 1.));
  }
  c *= G.flags.w; if (c < .02) { discard; }
  return vec4f(1., 1., 0., c);
}