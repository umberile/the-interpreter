struct Globals {
  vp: mat4x4f, view: mat4x4f, shadow: array<mat4x4f, 2>,
  eye: vec4f, lamp: array<vec4f, 3>, fill: vec4f,
  screen: vec4f, misc: vec4f,
  mats: array<array<vec4f, 6>, 41>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var brush: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(3) var smap: texture_depth_2d_array;
@group(0) @binding(4) var scmp: sampler_comparison;
@group(0) @binding(5) var flat_tex: texture_2d<f32>;
@group(0) @binding(6) var text_tex: texture_2d<f32>;
@group(0) @binding(7) var shapes: texture_2d<f32>;
@group(0) @binding(8) var light_tex: texture_2d<f32>;

struct VIn {
  @location(0) pos: vec3f, @location(1) mat: u32, @location(2) nrm: vec3f, @location(3) tone: f32,
  @location(4) rest: vec3f, @location(5) loose: f32, @location(6) aux: vec4f, @location(7) layer: f32,
  @location(8) ext: vec4f,
};
struct VOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f, @location(1) nrm: vec3f, @location(2) rest: vec3f,
  @location(3) aux: vec4f, @location(4) tl: vec2f, @location(5) @interpolate(flat) mat: u32,
  @location(6) ext: vec4f, @location(7) @interpolate(flat) part: u32,
};

@vertex fn vs_shadow(v: VIn) -> @builtin(position) vec4f { return g.vp * vec4f(v.pos, 1.0); }

@vertex fn vs_paint(v: VIn) -> VOut {
  var o: VOut;
  o.clip = g.vp * vec4f(v.pos, 1.0);
  // Paint layers: pull the depth (only the depth) towards the eye.
  let toeye = normalize(g.eye.xyz - v.pos);
  let near = g.vp * vec4f(v.pos + toeye * v.layer * 0.09, 1.0);
  o.clip.z = near.z / near.w * o.clip.w;
  o.world = v.pos; o.nrm = v.nrm; o.rest = v.rest; o.aux = v.aux;
  o.tl = vec2f(v.tone, v.loose); o.mat = v.mat & 255u; o.part = v.mat >> 8u; o.ext = v.ext;
  return o;
}

fn bristle(r: vec3f, scale: f32) -> vec4f {
  let uv = vec2f(r.y * 0.9 + r.z * 0.35 + r.x * 0.25, r.x - r.z * 0.8 + r.y * 0.2);
  return textureSampleLevel(brush, lin, uv * scale, 0.0);
}

fn lit(grp: u32, p: vec3f, n: vec3f) -> f32 {
  let i = min(grp, 1u);
  let q = g.shadow[i] * vec4f(p + n * 0.25, 1.0);
  let uv = q.xy / q.w * vec2f(0.5, -0.5) + 0.5;
  let z = q.z / q.w - 0.0004;
  var s = 0.0;
  for (var k = 0; k < 4; k++) {
    let o = (vec2f(f32(k & 1), f32(k >> 1)) - 0.5) * (1.6 / 2048.0);
    s += textureSampleCompareLevel(smap, scmp, uv + o, i, z);
  }
  let inside = all(uv > vec2f(0.0)) && all(uv < vec2f(1.0)) && q.w > 0.0;
  return select(1.0, s * 0.25, inside);
}

fn cut(v: f32, t: f32, w: f32) -> f32 { return smoothstep(t - w, t + w, v); }

fn ramp(m: u32, v: f32, wide: f32) -> vec3f {
  // Where the light jumps, an edge must not turn into a glow.
  let w = min(wide, 0.05);
  // Five flat tones; the steps between them are edges, never gradients.
  var c = g.mats[m][0].rgb;
  c = mix(c, g.mats[m][1].rgb, cut(v, -0.30, w));
  c = mix(c, g.mats[m][2].rgb, cut(v, 0.10, w));
  c = mix(c, g.mats[m][3].rgb, cut(v, 0.36, w));
  c = mix(c, g.mats[m][4].rgb, cut(v, 0.86, w));
  return c;
}

/// The same five tones by number: 0 deep .. 4 high.
fn tones(m: u32, t: f32) -> vec3f {
  var c = g.mats[m][0].rgb;
  for (var k = 0u; k < 4u; k++) { c = mix(c, g.mats[m][k + 1u].rgb, clamp(t - f32(k), 0.0, 1.0)); }
  return c;
}

/// Light on a point before it is cut: x = value, y = unshadowed.
fn shade(i: VOut) -> vec2f {
  let grp = u32(g.mats[i.mat][5].x);
  let l = normalize(g.lamp[grp].xyz - i.world);
  let toeye = normalize(g.eye.xyz - i.world);
  var n = normalize(i.nrm);
  if (i.part == 0u && dot(n, toeye) < -0.25) { n = -n; }
  var sh = 1.0;
  if (grp < 2u && i.ext.z > 0.01) { sh = mix(1.0, lit(grp, i.world, n), i.ext.z); }
  let key = max(dot(n, l), 0.0) * sh;
  // In shadow the form is still turned, by a cold second light in one step.
  let dark = min(-0.66 + dot(n, normalize(g.fill.xyz)) * 0.72, 0.05);
  // Hair crosses from shadow to light without a jump, so the comb marks stay whole.
  let soft = select(0.0, 1.0, i.mat <= 1u && i.aux.x > 0.4 && i.part > 0u);
  let v = mix(select(dark, key, key > 0.08), key - 0.10 + min(dot(n, normalize(g.fill.xyz)), 0.0) * 0.60, soft) + i.tl.x;
  let eye = i.mat == 4u || i.mat == 5u;
  return vec2f(select(clamp(v, i.ext.x, i.ext.y), v, eye), sh);
}

// ---- light, and the shapes cut from it -------------------------------------

@fragment fn fs_tone(i: VOut) -> @location(0) vec4f {
  return vec4f(shade(i).x, f32(i.part), length(i.world - g.eye.xyz), 1.0);
}

/// A painter does not paint what the light does, he paints a few shapes. For every
/// tone we ask how much of a small disc is at least that bright, and cut at half:
/// slivers and islands go, edges come out clean and anti-aliased. The same disc
/// finds where one form passes behind another, and lays a broken line there, on
/// the side away from the lamp only.
@fragment fn fs_filter(@builtin(position) fc: vec4f) -> @location(0) vec4f {
  let p = vec2i(fc.xy);
  let c = textureLoad(light_tex, p, 0);
  if (c.y < 0.5) { return vec4f(0.0); }
  let person = c.y % 32.0;
  // Hands keep more detail than heads, cloth less.
  // Her thin hands are cut more simply than his.
  let hand = select(0.62, 0.85, c.y > 32.0);
  let size = select(select(1.35, 0.95, person < 2.5), hand, person > 2.5 && person < 4.5);
  let rad = 5.0 * size * g.screen.z;
  let th = vec4f(-0.30, 0.10, 0.36, 0.86);
  var cnt = clamp((c.x - th) / 0.03 + 0.5, vec4f(0.0), vec4f(1.0));
  var n = 1.0;
  var front = 0.0; var ring = 0.0; var dir = vec2f(0.0);
  for (var k = 1; k <= 3; k++) {
    let m = k * 6;
    for (var j = 0; j < m / 2; j++) {
      let a = (f32(j) + f32(k) * 0.37) * 6.2831853 / f32(m);
      let u = vec2f(cos(a), sin(a));
      let o = vec2i(round(u * rad * f32(k) / 3.0));
      let s0 = textureLoad(light_tex, p + o, 0);
      let s1 = textureLoad(light_tex, p - o, 0);
      if (s0.y == c.y && abs(s0.z - c.z) < 1.6) { cnt += clamp((s0.x - th) / 0.03 + 0.5, vec4f(0.0), vec4f(1.0)); n += 1.0; }
      if (s1.y == c.y && abs(s1.z - c.z) < 1.6) { cnt += clamp((s1.x - th) / 0.03 + 0.5, vec4f(0.0), vec4f(1.0)); n += 1.0; }
      // The line is measured on its own fixed disc, so its weight never depends on the
      // part. A steep surface is not a step: what one side gains the other must not lose.
      let d = vec2i(round(u * 5.0 * g.screen.z * f32(k) / 3.0));
      let q0 = textureLoad(light_tex, p + d, 0);
      let q1 = textureLoad(light_tex, p - d, 0);
      ring += 2.0;
      let g0 = c.z - q0.z; let g1 = c.z - q1.z;
      let st0 = q0.y > 0.5 && g0 > 0.42 && (q0.y != c.y || (q1.y == c.y && g0 + g1 * 1.3 > 0.42));
      let st1 = q1.y > 0.5 && g1 > 0.42 && (q1.y != c.y || (q0.y == c.y && g1 + g0 * 1.3 > 0.42));
      if (st0) { front += 1.0; dir += u; }
      if (st1) { front += 1.0; dir -= u; }
    }
  }
  var f = cnt / n;
  // A half-tone that is only the rim of something else is not a shape: close it up.
  let keep = smoothstep(0.42, 0.62, f.y - f.z);
  let mid = (f.y + f.z) * 0.5;
  if (person < 4.5) { f.y = mix(mid, f.y, keep); f.z = mix(mid, f.z, keep); }
  let cov = smoothstep(vec4f(0.5 - 0.085 / size), vec4f(0.5 + 0.085 / size), f);
  let t = dot(cov, vec4f(1.0));
  var ink = 0.0;
  if (front > 0.0) {
    let lp = g.vp * vec4f(g.lamp[2].xyz, 1.0);
    let ls = (lp.xy / lp.w * vec2f(0.5, -0.5) + 0.5) * g.screen.xy;
    let away = dot(normalize(dir + vec2f(1e-4)), normalize(ls - fc.xy));
    let b = textureSampleLevel(brush, lin, fc.xy / g.screen.z / 420.0, 0.0);
    let heavy = select(1.0, 0.62, person < 1.5);
    let wide = heavy * smoothstep(-0.55, 0.65, away) * 2.7 * smoothstep(0.10, 0.42, b.g + 0.12);
    let cut0 = 0.5 - wide * 0.125;
    ink = smoothstep(cut0 - 0.06, cut0 + 0.06, front / ring) * step(0.25, wide);
  }
  return vec4f(t / 4.0, ink, c.y / 255.0, 1.0);
}

// ---- paint -----------------------------------------------------------------

@fragment fn fs_paint(i: VOut, @builtin(front_facing) ff: bool) -> @location(0) vec4f {
  // Cloth is painted with a wider brush than skin.
  let b = bristle(i.rest, select(0.045, 0.026, i.part % 32u >= 5u));
  let hairy = i.mat <= 1u && i.part > 0u && i.aux.x > -1.6;
  var v = 0.0; var sh = 1.0; var t = -1.0; var ink = 0.0;
  if (i.part > 0u) {
    // Brush drag: the light edge is pulled along the light by the bristles of
    // the cloth or skin itself, so the marks travel with the person.
    let lp = g.vp * vec4f(g.lamp[2].xyz, 1.0);
    let ls = (lp.xy / lp.w * vec2f(0.5, -0.5) + 0.5) * g.screen.xy;
    let d = normalize(ls - i.clip.xy) * ((b.r - 0.5) * 30.0 + (b.a - 0.5) * 14.0) * i.ext.w * smoothstep(0.30, 0.75, b.g) * g.screen.z;
    let me = f32(i.part) / 255.0;
    let s = textureSampleLevel(shapes, lin, (i.clip.xy + d) / g.screen.xy, 0.0);
    let s0 = textureLoad(shapes, vec2i(i.clip.xy), 0);
    if (abs(s.b - me) < 0.0015) { t = s.r * 4.0; } else if (abs(s0.b - me) < 0.0015) { t = s0.r * 4.0; }
    if (abs(s0.b - me) < 0.0015) { ink = s0.g; }
    if (t < 0.0) {
      // On an outline the pixel may belong to the thing behind: ask the neighbours,
      // so the rim keeps the tone of the shape it closes.
      for (var k = 0; k < 24; k++) {
        let o = vec2i(round(vec2f(cos(f32(k) * 0.7854), sin(f32(k) * 0.7854)) * (1.5 + 2.0 * f32(k / 8))));
        let q = textureLoad(shapes, clamp(vec2i(i.clip.xy) + o, vec2i(0), vec2i(g.screen.xy) - 1), 0);
        if (abs(q.b - me) < 0.0015) { t = q.r * 4.0; ink = q.g; break; }
      }
    }
  }
  if (t < 0.0 || hairy) { let q = shade(i); v = q.x; sh = q.y; }
  if (g.screen.w > 1.5) { return vec4f(vec3f(select(0.55, 0.02, i.part > 0u || i.mat == 16u)), 0.0); }
  if (g.screen.w > 0.5) {
    let c = 0.12 + 0.65 * shade(i).x;
    return vec4f(vec3f(c), 0.0);
  }
  // Things and drawn marks: fray the step between two tones by a fixed width on
  // the paper, not by a fixed amount of light.
  let slope = min(fwidth(v) * g.screen.z, 0.02);
  if (i.part == 0u) { v += ((b.r - 0.5) * 11.0 + (b.a - 0.5) * 9.0) * slope * i.tl.y; }
  let w = max(fwidth(v) * 0.75, 0.0002);
  var col = ramp(i.mat, v, w);
  if (t >= 0.0) { col = tones(i.mat, t); }
  var loose = i.tl.y;

  if (i.mat == 17u || i.mat == 28u) {
    // The lamp's light is a cut shape: a cone standing between the two of them.
    // It is laid over wall and door alike, one step up in tone and warmer.
    let s = i.world.xy * (200.0 / -i.world.z);        // back to the lamp's distance
    // The brush follows the rays, so the edge frays along them.
    let ray = s - vec2f(g.lamp[2].x, 12.0);
    let rn = textureSampleLevel(brush, lin, vec2f(length(ray) * 0.006, atan2(ray.x, -ray.y) * 0.62 + 0.13), 0.0);
    let e = (rn.r - 0.5) * 3.2 * smoothstep(12.0, 40.0, length(ray)) + (rn.g - 0.5) * 0.8;
    let edge = abs(s.x - g.lamp[2].x) - 8.5 - max(2.6 - s.y, 0.0) * g.misc.z + e;
    let fe = max(fwidth(edge), 0.03);
    let incone = smoothstep(fe, -fe, edge) * smoothstep(3.0, 2.4, s.y) * (1.0 - g.misc.y);
    if (i.mat == 17u) {
      // Bare wall: a lit lower part, a dark upper one, met by a dragged brush.
      let far = length((s - vec2f(0.0, -14.0)) * vec2f(0.62, 1.0)) - g.misc.y * 6.0 + (textureSampleLevel(brush, lin, vec2f(s.x * 0.010 + s.y * 0.004, s.y * 0.020 - s.x * 0.009), 0.0).r - 0.5) * 9.0;
      let ff = max(fwidth(far), 0.05);
      col = mix(g.mats[17][1].rgb, g.mats[17][2].rgb, smoothstep(33.0 + ff, 33.0 - ff, far));
    }
    let warm = mix(col, vec3f(0.92, 0.66, 0.29), 0.60) + 0.02;
    col = mix(col, warm, incone);
    loose = select(loose, 0.3, i.mat == 17u);
  }
  if (i.mat == 18u) {
    // Table: one pool of lamplight with a hard brushed rim.
    let q = (i.world.xz - vec2f(g.lamp[2].x, -192.0)) / vec2f(47.0, 25.0);
    let e = (textureSampleLevel(brush, lin, vec2f(i.world.x * 0.004, i.world.z * 0.05), 0.0).r - 0.5) * 0.30;
    let d = length(q) + e;
    let fd = max(fwidth(d), 0.004);
    col = mix(g.mats[18][1].rgb, g.mats[18][2].rgb, smoothstep(1.28 + fd, 1.28 - fd, d));
    col = mix(col, g.mats[18][3].rgb, smoothstep(1.0 + fd, 1.0 - fd, d));
    col = mix(col, g.mats[18][4].rgb, smoothstep(0.52 + fd, 0.52 - fd, d));
    if (i.tl.x < -0.5) { col = g.mats[18][0].rgb; }
  }
  if (i.mat == 22u) {
    // Parchment shade: hot band at the bottom, ochre above.
    let k = i.aux.y + (b.r - 0.5) * 0.25;
    col = mix(vec3f(0.98, 0.93, 0.78), vec3f(0.93, 0.76, 0.46), step(0.22, k) * (1.0 - i.aux.x));
    col = mix(col, vec3f(0.86, 0.60, 0.28), step(0.72, k) * (1.0 - i.aux.x));
  }
  if (i.mat <= 1u && i.part > 0u) {
    // Skin: one accent of rust on nose, ear and knuckle.
    let be = i.aux.z + (b.g - 0.5) * 0.22;
    let blush = smoothstep(0.5 - max(fwidth(be), 0.01), 0.5 + max(fwidth(be), 0.01), be);
    col = mix(col, mix(col, g.mats[i.mat][2].rgb, 0.42), blush * step(1.5, t));
    if (i.mat == 0u) {
      // Stubble: one flat darker shape, dry-brushed along its upper edge.
      let k = i.aux.y + (b.r - 0.5) * 0.55 + (b.b - 0.5) * 0.10;
      let kw = max(fwidth(k), 0.01);
      let st = smoothstep(0.5 - kw, 0.5 + kw, k);
      col = mix(col, mix(col, vec3f(0.19, 0.16, 0.15), select(0.34, 0.44, t > 2.5)), st);
    }
    if (hairy) {
      let hw = max(fwidth(i.aux.x), 0.02);
      let he = i.aux.x + (b.r - 0.5) * select(0.7, 0.9, i.mat == 0u) + (b.a - 0.5) * 0.5;
      let hair = smoothstep(-hw, hw, he);
      // Cropped hair is stippled; pinned hair is combed.
      let az = atan2(i.rest.x, i.rest.y + 1.5);
      let hs = textureSampleLevel(brush, lin, vec2f(i.rest.z * 0.012 + i.rest.y * 0.006 + 0.5, az * 0.34 + 0.5), 0.0);
      let hc = textureSampleLevel(brush, lin, vec2f(i.rest.z * 0.10 + i.rest.x * 0.05, i.rest.y * 0.055 + i.rest.x * 0.04), 0.0);
      let hv = v + select((hs.r - 0.5) * 0.42, (hc.r - 0.5) * 0.34, i.mat == 0u);
      col = mix(col, ramp(i.mat + 2u, hv, max(fwidth(hv) * 0.75, 0.002)), hair);
    }
  }
  if (i.part > 0u) { col = mix(col, vec3f(0.045, 0.095, 0.11), ink); }
  if (i.mat == 4u || i.mat == 5u) {
    // Eye: aux.xy = distance from the iris centre, z = depth below the lid.
    let d = length(i.aux.xy);
    let fw = max(fwidth(d), 0.01);
    let lidshade = smoothstep(0.15 + fw, 0.15 - fw, i.aux.z);
    col = ramp(i.mat, max(v, 0.12) - lidshade * 0.34, w);
    let ir = 0.60;
    let iris = select(vec3f(0.24, 0.37, 0.38), vec3f(0.27, 0.16, 0.10), i.mat == 4u);
    let low = smoothstep(-0.05, -0.05 - fw * 2.0, i.aux.y + abs(i.aux.x) * 0.25);
    var ic = mix(iris, mix(iris, vec3f(0.66, 0.52, 0.28), 0.42), low);
    ic = mix(ic, iris * 0.5, lidshade);
    ic = mix(ic, vec3f(0.035, 0.075, 0.09), smoothstep(0.30 + fw, 0.30 - fw, d));
    ic = mix(ic, vec3f(0.05, 0.10, 0.12), smoothstep(ir - 0.10 - fw, ir - 0.10 + fw, d));
    col = mix(col, ic, smoothstep(ir + fw, ir - fw, d));
    // One lamp glint, a crisp dab, always inside the part of the iris you can see.
    let r = max(0.115, fw * 1.35);
    let gl = length(i.aux.xy - i.ext.xy);
    col = mix(col, vec3f(1.0, 0.95, 0.80), smoothstep(r + fw * 0.5, r - fw * 0.5, gl) * i.ext.z);
    // Wet corner by the nose.
    col = mix(col, g.mats[i.mat + 4u][2].rgb, smoothstep(-1.16, -1.24, i.aux.w));
  }
  if (i.mat == 10u && i.aux.z > 0.20) {
    // A slip of upper teeth, never the whole piano.
    let tw = max(fwidth(i.aux.y), 0.01);
    let low = min(0.36, i.aux.z * 0.55) - i.aux.x * i.aux.x * 0.25;
    let teeth = smoothstep(low + tw, low - tw, i.aux.y - 0.03) * smoothstep(0.70, 0.66, abs(i.aux.x));
    col = mix(col, vec3f(0.80, 0.73, 0.57), teeth);
  }
  return vec4f(col, clamp(loose, 0.0, 1.0));
}

// ---- the brush pass ------------------------------------------------------

@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn rot(p: vec2f, a: f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(c * p.x - s * p.y, s * p.x + c * p.y); }

@fragment fn fs_post(@builtin(position) fc: vec4f) -> @location(0) vec4f {
  let res = g.screen.xy;
  let px = g.screen.z;
  let p = fc.xy / px;             // position in 1080-line pixels
  let here = textureSampleLevel(flat_tex, lin, fc.xy / res, 0.0);
  if (g.screen.w > 0.5) { return vec4f(here.rgb, 1.0); }
  // Only the big loose shapes (wall, cone, table) are dragged by the brush; people
  // and drawn things keep the edge they were given. The pull fades with looseness,
  // so nothing switches from one pixel to the next.
  let zone = textureSampleLevel(brush, lin, p / 900.0, 0.0);
  let dir = vec2f(0.94, -0.34);
  let br = textureSampleLevel(brush, lin, vec2f(p.x * 0.94 - p.y * 0.34, p.x * 0.34 + p.y * 0.94) / vec2f(900.0, 640.0), 0.0);
  let wob = textureSampleLevel(brush, lin, p / 2300.0 + 0.37, 0.0);
  let wob2 = textureSampleLevel(brush, lin, p.yx / 2100.0 + 0.71, 0.0);
  let a = here.a;
  let full = dir * (br.r - 0.5) * 9.0 + (vec2f(wob.a, wob2.a) - 0.5) * 3.0;
  let there = textureSampleLevel(flat_tex, lin, clamp((p + full) * px, vec2f(1.0), res - 1.0) / res, 0.0).a;
  let pull = smoothstep(0.35, 0.9, min(a, there));
  let off = full * pull + (vec2f(wob.a, wob2.a) - 0.5) * 1.1;
  let c = textureSampleLevel(flat_tex, lin, clamp((p + off) * px, vec2f(1.0), res - 1.0) / res, 0.0);
  var col = c.rgb;
  // Pigment lies unevenly: streaks, blotches, and paper tooth.
  let lum = dot(col, vec3f(0.3, 0.6, 0.1));
  col *= 1.0 + (br.r - 0.5) * 0.08 + (zone.g - 0.5) * 0.08 + (wob.g - 0.5) * 0.05;
  let grain = textureSampleLevel(brush, lin, p / 512.0, 0.0).b;
  col += (grain - 0.5) * (0.035 + 0.035 * lum);
  let tx = textureSampleLevel(text_tex, lin, fc.xy / res, 0.0);
  col = mix(col, tx.rgb, tx.a);
  return vec4f(clamp(col, vec3f(0.0), vec3f(1.0)), 1.0);
}
