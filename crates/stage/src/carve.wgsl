@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var shadow_t: texture_depth_2d_array;
@group(0) @binding(2) var shadow_s: sampler_comparison;
@group(0) @binding(3) var face_t: texture_2d_array<f32>;
@group(0) @binding(4) var lin: sampler;

struct VI { @location(0) pos: vec3f, @location(1) nrm: vec3f, @location(2) rest: vec3f, @location(3) st: vec2f, @location(4) a: vec4f, @location(5) ids: u32 }
struct VO { @builtin(position) clip: vec4f, @location(0) w: vec3f, @location(1) n: vec3f, @location(2) rest: vec3f, @location(3) st: vec2f, @location(4) a: vec4f, @location(5) @interpolate(flat) ids: u32 }

@vertex fn vs(v: VI) -> VO {
  var c = G.vp * vec4f(v.pos, 1.); if ((v.ids & 255u) == 26u) { c.z -= 5e-5 * c.w; } // marks lie on top of what they are cut into
  return VO(c, v.pos, v.nrm, v.rest, v.st, v.a, v.ids); }

struct LM { m: mat4x4f }
@group(0) @binding(0) var<uniform> LMU: LM;
@vertex fn vs_shadow(v: VI) -> @builtin(position) vec4f { return LMU.m * vec4f(v.pos, 1.); }

fn lamp_shadow(p: vec3f) -> f32 {
  let d = p - G.lamp.xyz; let a = abs(d);
  var k = 0;
  if (a.x >= a.y && a.x >= a.z) { k = select(1, 0, d.x > 0.); }
  else if (a.y >= a.z) { k = 2; if (d.y > 0.) { return 1.; } }
  else { k = select(3, 4, d.z > 0.); }
  let c = G.lvp[k] * vec4f(p, 1.);
  let uv = vec2f(c.x, -c.y) / c.w * .5 + .5; let z = c.z / c.w - .00012;
  let r = G.flags.y / 2048. * 1.0;
  var s = 0.;
  // Eight taps on a fixed spiral: the penumbra is only wide enough to give the gouge something to taper in.
  for (var i = 0; i < 8; i++) {
    let t = f32(i) + .5; let q = sqrt(t / 8.) * r; let an = t * 2.39996;
    s += textureSampleCompareLevel(shadow_t, shadow_s, uv + vec2f(cos(an), sin(an)) * q, k, z);
  }
  return s / 8.;
}

// One field of gouge marks. st.x runs across the cuts, st.y along them (both cm).
// w: 0 = uncut black, 1 = cleared to paper. Returns coverage of the cut.
fn gouge(st: vec2f, w: f32, pitch: f32, len: f32, seed: f32, wild: f32) -> f32 {
  let wob = (vn(vec2f(st.y / len * .9 + seed, st.x / pitch * .13)) - .5) * .9 + (vn(vec2f(st.y / pitch * .22 + seed, st.x / pitch * .5)) - .5) * .30;
  let s = st.x / pitch + wob;
  let row = floor(s); let f = abs(fract(s) - .5) * 2.;
  let r = h1(row + seed);
  let t = st.y / len + r * 7.;
  let c = floor(t); let tf = fract(t);
  let r2 = h2(vec2f(row, c) + seed);
  let tap = ss(0., .42, tf) * (1. - ss(.86, 1., tf)); // the tool goes in on a point and lifts out short
  let g = mix(tap, 1., ss(.42, .8, w));
  let skip = select(1., .45 + .9 * h1(row * 1.7 + seed), wild > .5); // on cloth no two cuts go equally deep
  var width = w * skip * mix(.80 + .40 * r2, .15 + 1.5 * r2, wild) * g * 1.24 + ss(.80, 1., w) * .7;
  if (width < .09) { return 0.; }
  let aa = max(length(vec2f(dpdx(s), dpdy(s))) * 1.6, 1e-4);
  if (aa > 1.5) { return 0.; }
  return ss(-aa, aa, width - f);
}
fn aast(d: f32) -> f32 { let w = max(length(vec2f(dpdx(d), dpdy(d))), 1e-5); return clamp(d / w + .5, 0., 1.); }

struct Ey { ink: f32, cut: f32 }
// The eye is drawn, not modelled: a shape evaluated on the lid's sphere, so it is exact at any size and every
// lid position is just a number. The knife wanders a little, like everywhere else.
fn eye(rest: vec3f, ch: CharU, side: f32) -> Ey {
  let c = vec3f(ch.eye.x * side, ch.eye.yz); let r = ch.eye.w; let lids = select(ch.lids_r, ch.lids_l, side > 0.);
  let d = rest - c; let k = r / 1.42;
  let u = atan2(d.x * side, d.z) * r; var v = asin(clamp(d.y / length(d), -1., 1.)) * r;
  if (d.z < 0. || length(d) > r * 1.6 || abs(u) > 2.5 * k || abs(v) > 1.9 * k) { return Ey(0., 0.); }
  v += (vn(vec2f(u * 2.6 + side * 9., 1.7)) - .5) * .07;
  let n = u / (1.62 * k); let nn = clamp(n, -1., 1.);
  // Upper lid: flat over the inner third, falling to a low outer corner. Lower lid: a shallow, late curve.
  let corner = (lids.z * .16 + ch.ink2.x) * nn;
  let au = pow(max(1. - pow(abs(nn), 2.3), 0.), .80) * (1. - .20 * nn); let al = pow(max(1. - pow(abs(nn), 2.), 0.), .85) * (1. + .25 * nn);
  let yl = corner - lids.y * .44 * al * k; let yo = corner + lids.x * .72 * au * k; let yu = max(yo, yl + .01);
  let inside = aast(min(yu - v, v - yl)) * f32(abs(n) < 1.);
  let g = vec2f(ch.gaze.x * side, ch.gaze.y) * r; let e = vec2f(u, v) - g; let di = length(e * vec2f(1., .96));
  let iris = aast(.76 * k - di);
  // one hard wedge of lamp in the eye, on the lamp's side
  let hs = ch.gaze.z * side; let hx = e.x * hs - .30 * k; let hy = e.y - .20 * k; let hl = aast(min(min(.15 * k - abs(hx), .19 * k - abs(hy)), .13 * k + hx * .8 + hy * .45));
  var ball = max(1. - iris, hl * f32(lids.x > .25));
  let shade = (.10 + .20 * ss(.5, 1.0, lids.x)) * k * (1. + .35 * nn); // shadow of the upper lid on the ball
  ball *= aast(yu - shade * .72 - v);
  let lw = (.085 + .085 * ss(-1., .8, n)) * k * ss(1.34, .96, n) * ss(-1.10, -.85, n);
  let tail = corner - max(n - 1., 0.) * .75; let yline = select(yu, tail, n > 1.);
  let upper = aast(lw - abs(v - yline - lw * .55));
  let low = aast(k * (.028 + .034 * ss(-.4, .5, n)) * ss(-1.0, -.8, n) * ss(1.10, .85, n) - abs(v - yl + .02));
  let gap = (.42 - .10 * lids.x) * k; let yc = yu + gap * (.5 + .5 * au) + .05;
  let crease = aast(.055 * k * ss(-.95, -.2, n) * ss(1.25, .7, n) * ss(-.3, .4, lids.x) - abs(v - yc));
  var o: Ey; o.ink = max(max(max(upper, low), crease), inside * (1. - ball)); o.cut = inside * ball * (1. - upper) * (1. - low);
  return o;
}

struct FO { @location(0) c: vec4f, @location(1) i: vec4f }

@fragment fn fs(v: VO, @builtin(front_facing) ff: bool) -> FO {
  let mi = v.ids & 255u; let ci = (v.ids >> 8u) & 255u; let id = v.ids >> 16u;
  let M = G.mats[mi]; let kind = i32(M.ext.x);
  let vd = normalize(G.cam.xyz - v.w);
  var n = normalize(v.n); let bk = dot(n, vd) < -.25; if (bk) { n = -n; }
  let L = G.lamp.xyz - v.w; let dist = length(L); let l = L / dist; let ndl = dot(n, l); let fres = 1. - max(dot(n, vd), 0.);

  if (G.flags.x > 1.5) { // the light plates as flat shapes
    var c = vec3f(.07); if (v.a.x > .24) { c = vec3f(.83, .51, .12); } if (v.a.x > .6) { c = vec3f(.92, .87, .74); }
    if (kind == 1) { let e1 = eye(v.rest, G.chars[ci], 1.); let e2 = eye(v.rest, G.chars[ci], -1.); c = mix(c, vec3f(.95), max(e1.cut, e2.cut)); c = mix(c, vec3f(.05), max(e1.ink, e2.ink)); }
    return FO(vec4f(c, 1.), vec4f(f32(id) / 255., 0., n.xy * .5 + .5));
  }
  if (G.flags.x > .5) { // clay view for judging the sculpt
    let k = max(dot(n, normalize(vec3f(.55, .6, .6))), 0.) * .75 + .22 * (n.y * .5 + .5) + .05;
    var c = vec3f(k); if (kind == 12) { c = select(vec3f(.75, .5, .2), vec3f(.1), v.a.z == 1.); if (abs(v.st.x) > v.a.y) { discard; } }
    if (kind == 1) { let e1 = eye(v.rest, G.chars[ci], 1.); let e2 = eye(v.rest, G.chars[ci], -1.); c = mix(c, vec3f(.95), max(e1.cut, e2.cut)); c = mix(c, vec3f(.05), max(e1.ink, e2.ink)); }
    return FO(vec4f(pow(c, vec3f(.8)), 1.), vec4f(f32(id) / 255., 0., n.xy * .5 + .5));
  }

  // --- tone: how much lamp reaches this point
  let fall = min(pow(G.lamp2.y / dist, G.lamp2.z), 1.6);
  var tone = 0.; var key = 0.;
  if (kind == 1 || (kind == 12 && v.a.x < .99)) { tone = v.a.x; } else {
    var sh = lamp_shadow(v.w + n * .35 + l * .25);
    if (kind == 3) { for (var k = 0; k < 6; k++) { let q = f32(k) * 1.0472; sh = min(sh, lamp_shadow(v.w + n * .35 + vec3f(cos(q), 0., sin(q)) * 1.8)); } } // no pinholes of light between an arm and a chest
    var cone = ss(G.lamp.w - .02, G.lamp.w + .02, l.y); if (id < 42u) { cone = mix(.62, 1., cone); }
    let ao = v.a.x; key = max(ndl, 0.) * sh * cone * fall * G.lamp2.x * mix(ao, 1., .35);
    tone = key + G.fill.w * pow(max(dot(n, G.fill.xyz) * .5 + .5, 0.), 2.) * ao * M.ext.y;
    if (kind != 12) { tone *= v.a.y; }
  }

  var st = v.st; var pitch = M.key.z; var len = M.key.w; var seed = f32(id) * 3.7;
  if (kind == 3) { tone *= 1. - ss(9., 27., v.w.z + 7. * vn(vec2f(v.w.x * .11, 3.)) + .10 * abs(v.w.x)); }
  var red = 0.; var cut = 0.; var acut = 0.; var line = M.ext.w;

  if (kind == 1) {
    // ---------------------------------------------------------------- a face
    let ch = G.chars[ci]; let R = v.rest; let th = atan2(R.x, R.z + 1.);
    let uv = vec2f(th / 4. + .5, (R.y + 14.) / 24.);
    let k0 = (textureSampleLevel(face_t, lin, uv, i32(ci) * 2, 0.) - .5) * .8;
    let k1 = (textureSampleLevel(face_t, lin, uv, i32(ci) * 2 + 1, 0.) - .5) * .8;
    // Marks follow the form: arched over the brow, rising from the mouth to the ear on the cheek, round the neck.
    let at = abs(th); let low = ss(1.5, -1.5, R.y) * ss(-13., -10., R.y);
    let phi = R.y + mix(1.5 * at * at, -2.6 * max(at - .30, 0.), low);
    st = vec2f(phi, th * 8.);
    let w = ss(M.key.x, M.key.y, tone); cut = gouge(st, w, pitch, len, seed, .25);
    let wa = ss(M.amb.x, M.amb.y, tone); acut = gouge(st + vec2f(pitch * .5, 1.3), wa, pitch * M.amb.z, len * 1.3, seed + 5., .25);
    let rag = (vn(R.xy * 7.) - .5) * .05;
    var hair = 0.;
    if (ch.style.x > 0.) { hair = aast(k1.z + (vn(vec2f(th * 26., R.y * 1.5)) - .5) * .10); if (at > 1.99) { hair = 1.; } }
    cut *= 1. - hair; acut *= 1. - hair;
    // Drawn ink: always-there lines, then lines that the expression brings up.
    var ink = aast(k0.x + rag);
    ink = max(ink, aast(k0.y + rag - (1. - ch.ink.x) * .16));
    ink = max(ink, aast(k0.z + rag - (1. - ch.ink.y) * .16));
    ink = max(ink, aast(k0.w + rag - (1. - ch.ink.z) * .16));
    ink = max(ink, aast(k1.y + rag - (1. - ch.ink.w) * .16));
    if (R.y > 9.5) { ink = 0.; }
    cut = min(cut, 1. - ink);
    // Mouth interior: the strip of skin stretched between the lips when the jaw drops.
    let ml = ch.mouth.x + ch.mouth.y * R.x * R.x; let my = R.y - ml;
    if (abs(R.x) < ch.mouth.z + .1 && R.z > 4. && abs(my) < .13 && ch.mouth.w > .02) {
      let up = (my + .13) / .26; cut = f32(up > .70 && abs(R.x) < ch.mouth.z * .68 && ch.mouth.w > .25); acut = 0.;
    }
    for (var k = 0; k < 2; k++) {
      let e = eye(R, ch, select(-1., 1., k == 0)); let lit = f32(tone > .20);
      cut = min(cut, 1. - e.ink); if (e.cut > 0.) { cut = max(cut, e.cut); acut = max(acut * (1. - e.cut), e.cut * lit); }
    }
    // the far edge of the shadow side: one cut that swells and thins as the form turns
    let edge = aast(fres - .80 - .16 * vn(vec2f(R.y * .42 + 3., 2.))) * f32(tone < .10) * f32(R.y > -13.);
    if (edge > cut) { cut = edge; acut = 0.; }
  } else if (kind == 12) {
    // ---------------------------------------------------------------- an authored mark
    let sw = ss(M.key.x, M.key.y, tone); var hw = v.a.y; let md = i32(v.a.z + .5);
    if (md == 0) { hw *= sw; } else if (md == 1) { hw *= mix(1.25, .8, sw); } else if (md == 2) { hw *= mix(.45, 1., sw); } else if (md == 3) { hw *= sw; } else { hw *= ss(.22, .08, tone); }
    let wob = (vn(vec2f(v.st.y * .9, v.a.w * 7.)) - .5) * hw * .9 + (vn(vec2f(v.st.y * 4.3, v.a.w * 3.)) - .5) * .05;
    if (hw < .022 || abs(v.st.x + wob) > hw || fres > .97 || bk) { discard; }
    cut = f32(md != 1); acut = f32(md == 3); line = 1.;
  } else if (kind == 13) {
    // ---------------------------------------------------------------- cloth: black, with its lit edge cut clean
    let w = ss(M.key.x, M.key.y, tone * select(.5, 1., v.a.w > .5)); cut = gouge(st, w, pitch, len, seed, M.ext.z); // the body is drawn by hand, the sleeves by the light
    let e = ss(.02, .5, key) * .30; cut = max(cut, aast(fres - (.93 - e)) * f32(key > .05));
    let back = aast(fres - .70 - .18 * vn(vec2f(v.rest.y * .13 + seed, v.rest.x * .13))) * f32(key < .05); cut = max(cut, back);
    if (v.a.w > .5) { let hem = max(aast(.22 - v.a.z), aast(.07 - abs(v.a.z - 1.5)) * f32(vn(v.st.yx * 1.1) > .35)); cut = max(cut, hem); } // the cuff: a turned edge and its stitching
  } else {
    let w = ss(M.key.x, M.key.y, tone); cut = gouge(st, w, pitch, len, seed, M.ext.z);
    let wa = ss(M.amb.x, M.amb.y, tone); acut = gouge(st + vec2f(pitch * .5, 1.3), wa, pitch * M.amb.z, len * 1.3, seed + 5., M.ext.z * .5);
  }
  if (kind == 15) { // hair: its outline and the knot, where the light has gone
    let edge = aast(fres - .70 - .20 * vn(v.rest.yz * .22 + 3.)) * f32(key < .10); if (edge > cut) { cut = edge; acut = 0.; }
  }
  if (kind == 14) { // a hand against the dark: one thin cut keeps the shape of each finger
    let fw = ss(M.key.x, M.key.y, tone); if (max(v.rest.z - 10.2, v.rest.x - 5.2) + .8 * vn(v.rest.xz * 2.) > .4) { cut = aast(fw - .34 - .14 * (vn(v.rest.xz * vec2f(3.2, 1.1) + seed) - .5)); } // fingers are too small for hatching: one clean edge
    let edge = aast(fres - .74 - .16 * vn(v.rest.xz * .5 + seed)) * f32(key < .10); if (edge > cut) { cut = edge; acut = 0.; }
  }
  if (kind != 1 && kind != 12 && v.a.w > 0. && v.a.w < .5) {
    let ln = aast(v.a.w * (.35 + 1.1 * vn(v.rest.xy * 1.7 + v.rest.z)) - abs(v.a.z));
    if (kind != 13) { cut = min(cut, 1. - ln); } else { cut = max(cut, ln * f32(cut < .5)); }
  }
  if (kind == 6) { // glass: only its edges and one long reflection are cut, the rest is not there
    let fr = 1. - abs(dot(n, vd)); let q = atan2(v.rest.x, v.rest.z);
    if (abs(n.y) > .8) { cut = f32(v.rest.y > 5.) * f32(length(v.rest.xz) > 2.55); acut = 1.; if (cut < .5) { discard; } }
    else { let hy = v.rest.y; let e = f32(fr > .74) + f32(abs(q - .62) < .13 * ss(1.0, 2.6, hy) * ss(5.9, 4.4, hy)) + f32(abs(q - .60) < .09 * ss(6.9, 7.8, hy) * ss(9.9, 8.6, hy)) + f32(abs(q - .36) < .035 * ss(1.6, 3., hy) * ss(5.0, 3.6, hy)) + f32(hy > 10.25); if (e < .5) { discard; } cut = 1.; acut = 1.; }
  }
  if (kind == 7) { // the photograph: a landing stage, a boat drawn up, net poles
    let q = v.st; let c2 = max(abs(q.x) - .90, abs(q.y) - .86);
    if (c2 < 0.) {
      let hz = q.y - .30; // sea line
      var k = 1.; if (hz < 0.) { k = f32(abs(fract(hz * 8. + .12 * sin(q.x * 14. + hz * 30.)) - .5) > .16 + .25 * ss(-.2, -1.1, hz)); }
      let bx = q.x + .12; let bot = -.62 + .30 * bx * bx; let top = -.12 + .42 * bx * bx;
      if (q.y > bot && q.y < top && abs(bx) < .78) { k = f32(abs(q.y - top + .10) < .025); } // hull with a cut strake
      if (abs(bx - .05 - .06 * q.y) < .022 && q.y > -.2 && q.y < .72) { k = 0.; } // mast
      if (q.y < -.70) { k = f32(fract(q.x * 6. + q.y * 3.) < .3); } // shingle
      cut = min(cut, k); acut = 0.;
    } else { acut = max(acut, ss(M.amb.x, M.amb.y, tone)); }
  }
  if (kind == 8) { let k = fract(v.st.x / 1.25); let e = min(k, 1. - k) * 1.25; cut = min(cut, 1. - aast(.045 - e) * f32(abs(v.st.y) > 1.2)); }
  if (kind == 9) { // reel flange: three windows show the tape wound inside
    let q = v.rest.xz; let r = length(q); let a3 = abs(fract(atan2(q.x, q.y) / 6.28318 * 3.) - .5) * 2.;
    let win = min(min(r - 1.75, 4.15 - r), (a3 - .30) * r * .9);
    cut *= 1. - aast(win); let e = min(abs(r - 1.2), abs(r - 4.75)); cut *= 1. - aast(.07 - e);
  }
  if (kind == 10) { cut = f32(vn(v.st.yx * vec2f(.22, .9) + seed) > .5 - M.key.x) ; acut = 0.; } // a line cut straight into the dark
  if (kind == 4) { cut = 1.; acut = M.key.x; }
  if (kind == 11) { let r = length(v.rest.xz); cut = 1.; acut = gouge(vec2f(atan2(v.rest.x, v.rest.z) * 7., r), ss(11.2, 6.2, r), .8, 9., 2., .5); } // the lamp's own light
  if (kind == 5) { cut = 1.; acut = 1.; red = 1.; }
  return FO(vec4f(cut, acut, red, tone), vec4f(f32(id) / 255., line, n.xy * .5 + .5));
}
