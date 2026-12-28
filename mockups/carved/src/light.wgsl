// One full-screen lighting pass over the G-buffer: lamp with contact-hardening shadow,
// cool door light, table bounce, ambient occlusion, haze.
@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var g_alb: texture_2d<f32>;
@group(0) @binding(2) var g_nrm: texture_2d<f32>;
@group(0) @binding(3) var g_ext: texture_2d<f32>;
@group(0) @binding(4) var g_dep: texture_depth_2d;
@group(0) @binding(5) var cube: texture_depth_2d_array;
@group(0) @binding(6) var rimmap: texture_depth_2d;
@group(0) @binding(7) var cmp: sampler_comparison;
@group(0) @binding(8) var pnt: sampler;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
fn world_at(px: vec2<f32>, d: f32) -> vec3<f32> {
  let uv = px / F.res.xy;
  let h = F.inv_view_proj * vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
  return h.xyz / h.w;
}
// ---- cube shadow map stored as a 2D array, near 0.02 far 8 ----
struct CF { uv: vec2<f32>, layer: i32, ma: f32 };
fn cube_face(v: vec3<f32>) -> CF {
  let a = abs(v);
  var o: CF;
  if (a.x >= a.y && a.x >= a.z) {
    o.ma = a.x; o.layer = select(1, 0, v.x > 0.0); o.uv = vec2(select(v.z, -v.z, v.x > 0.0), -v.y);
  } else if (a.y >= a.z) {
    o.ma = a.y; o.layer = select(3, 2, v.y > 0.0); o.uv = vec2(v.x, select(-v.z, v.z, v.y > 0.0));
  } else {
    o.ma = a.z; o.layer = select(5, 4, v.z > 0.0); o.uv = vec2(select(-v.x, v.x, v.z > 0.0), -v.y);
  }
  o.uv = o.uv / o.ma * 0.5 + 0.5;
  return o;
}
const ZN = 0.03;
const ZF = 8.0;
fn ma_depth(ma: f32) -> f32 { return ZF / (ZF - ZN) - (ZF * ZN) / (ZF - ZN) / ma; }
fn lin_ma(d: f32) -> f32 { return (ZF * ZN) / (ZF - d * (ZF - ZN)); }
fn vogel(i: f32, n: f32, r: f32) -> vec2<f32> {
  let a = i * 2.39996323 + r * 6.2831853;
  return sqrt((i + 0.5) / n) * vec2(cos(a), sin(a));
}
fn lamp_shadow(wp: vec3<f32>, n: vec3<f32>, noise: f32) -> f32 {
  let to = wp - F.lamp.xyz;
  let dist = length(to);
  let l = -to / dist;
  let nl = sat(dot(n, l));
  let p = to + n * mix(0.0035, 0.0010, nl) + l * 0.0012;
  let t = normalize(cross(l, vec3(0.31, 0.95, 0.11)));
  let b = cross(l, t);
  let dims = vec2<f32>(textureDimensions(cube));
  // blocker search
  var bd = 0.0;
  var bn = 0.0;
  let rad = F.lamp.w;
  for (var i = 0; i < 8; i++) {
    let o = vogel(f32(i), 8.0, noise) * rad * 0.5;
    let f = cube_face(p + t * o.x + b * o.y);
    let d = lin_ma(textureLoad(cube, vec2<i32>(f.uv * dims), f.layer, 0));
    if (d < f.ma - 0.002) { bd += d; bn += 1.0; }
  }
  if (bn < 0.5) { return 1.0; }
  let ratio = clamp(1.0 - (bd / bn) / cube_face(p).ma, 0.0, 1.0);
  let w = clamp(rad * ratio * 1.6, 0.0009, 0.05);
  var s = 0.0;
  for (var i = 0; i < 20; i++) {
    let o = vogel(f32(i), 20.0, fract(noise * 1.618 + 0.37)) * w;
    let f = cube_face(p + t * o.x + b * o.y);
    s += textureSampleCompareLevel(cube, cmp, f.uv, f.layer, ma_depth(f.ma) - 0.00002);
  }
  return s / 20.0;
}
fn rim_shadow(wp: vec3<f32>, n: vec3<f32>, noise: f32) -> f32 {
  let h = F.rim * vec4(wp + n * 0.006, 1.0);
  let c = h.xyz / h.w;
  let uv = vec2(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
  if (any(uv < vec2(0.0)) || any(uv > vec2(1.0))) { return 1.0; }
  var s = 0.0;
  for (var i = 0; i < 8; i++) {
    let o = vogel(f32(i), 8.0, noise) * 0.004;
    s += textureSampleCompareLevel(rimmap, cmp, uv + o, c.z - 0.0006);
  }
  return s / 8.0;
}
fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: f32) -> f32 {
  let h = normalize(v + l);
  let a = rough * rough;
  let nh = sat(dot(n, h));
  let nl = sat(dot(n, l));
  let nv = max(dot(n, v), 0.02);
  let d = nh * nh * (a * a - 1.0) + 1.0;
  let D = a * a / (3.14159 * d * d);
  let k = a * 0.5;
  let V = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
  let Fr = f0 + (1.0 - f0) * pow(1.0 - sat(dot(h, v)), 5.0);
  return D * V * Fr * nl;
}
// screen-space occlusion, for contact between separate pieces
fn ssao(px: vec2<f32>, wp: vec3<f32>, n: vec3<f32>, noise: f32) -> f32 {
  let cd = length(wp - F.cam.xyz);
  let radius = 0.055;
  let pr = min(radius / (cd * F.res.w) * F.res.y * 0.5, 120.0);
  var o = 0.0;
  for (var i = 0; i < 12; i++) {
    let q = px + vogel(f32(i), 12.0, noise) * pr;
    if (any(q < vec2(1.0)) || any(q >= F.res.xy - 1.0)) { continue; }
    let d = textureLoad(g_dep, vec2<i32>(q), 0);
    let s = world_at(floor(q) + 0.5, d) - wp;
    let l2 = dot(s, s);
    let c = dot(s, n) / sqrt(l2 + 1e-7);
    o += sat(c - 0.12) * sat(1.0 - l2 / (radius * radius * 2.2));
  }
  return sat(1.0 - o / 12.0 * 2.1);
}
fn cone_mask(to: vec3<f32>) -> f32 {
  let c = dot(normalize(to), F.lamp_dir.xyz);
  return smoothstep(F.lamp_dir.w - 0.05, F.lamp_dir.w + 0.17, c);
}
fn disc_bounce(wp: vec3<f32>, n: vec3<f32>) -> f32 {
  // light thrown back up by the bright pool on the table
  let d = F.pool.xyz - wp;
  let r2 = F.pool.w * F.pool.w;
  let l2 = dot(d, d);
  let dir = d / sqrt(l2);
  return r2 / (l2 + r2) * sat(dot(n, dir) * 0.75 + 0.25) * sat(-dir.y * 1.1 + 0.05);
}
@fragment fn fs(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
  let ip = vec2<i32>(fc.xy);
  let dep = textureLoad(g_dep, ip, 0);
  let wp = world_at(fc.xy, dep);
  let noise = ign(floor(fc.xy), F.cam.w);
  let v = normalize(F.cam.xyz - wp);
  var col = vec3(0.0);
  let lampc = F.lamp_col.rgb;
  if (dep < 1.0) {
    let ga = textureLoad(g_alb, ip, 0);
    let gn = textureLoad(g_nrm, ip, 0);
    let ge = textureLoad(g_ext, ip, 0);
    let mat = u32(ga.w * 255.0 + 0.5);
    let alb = ga.rgb * ga.rgb;
    let n = normalize(gn.xyz);
    let rough = gn.w;
    let skin = mat == M_SKIN;
    let ss = ssao(fc.xy, wp + n * 0.002, n, noise);
    let ao = ge.x * mix(1.0, ss, 0.85);
    // lamp
    let to = F.lamp.xyz - wp;
    let d2 = dot(to, to);
    let l = to / sqrt(d2);
    let att = 1.0 / (d2 + 0.03) * cone_mask(-to);
    let sh = select(1.0, lamp_shadow(wp, n, noise), att > 0.0005);
    let nl = dot(n, l);
    var diff = vec3(sat(nl));
    if (skin) {
      // light bleeding a little way round the form, reddest last
      let w = vec3(0.20, 0.11, 0.07);
      diff = pow(clamp((vec3(nl) + w) / (1.0 + w), vec3(0.0), vec3(1.0)), vec3(1.15));
    } else if (mat == M_FELT) {
      let w = 0.18;
      diff = vec3(sat((nl + w) / (1.0 + w)));
    }
    var shc = vec3(sh);
    if (skin) { shc = pow(vec3(sh), vec3(0.86, 1.0, 1.06)); }
    let cav = mix(0.45, 1.0, ao);
    let direct = diff * shc * att * cav;
    let metal = mat == M_METAL;
    let f0 = select(0.08 * ge.z, 0.55, metal);
    let sp = min(ggx(n, v, l, max(rough, select(0.22, 0.12, mat == M_EYE)), f0), 40.0) * sh * att * mix(0.3, 1.0, ao);
    var kd = alb / 3.14159;
    if (metal) { kd *= 0.25; }
    col += (kd * direct + sp * select(vec3(1.0), alb * 2.2, metal)) * lampc;
    // felt fuzz catches grazing light
    if (mat == M_FELT) {
      let fz = pow(1.0 - sat(dot(n, v)), 3.0) * sat(nl + 0.35) * sh * att;
      col += (alb * 0.8 + 0.01) * fz * lampc * 0.10;
    }
    // table bounce
    let bn = disc_bounce(wp, n);
    col += alb * F.pool_col.rgb * bn * mix(ao * ao, ao, 0.5);
    // the recorder's red lamp, a few centimetres of glow
    let et = F.eyes[0].xyz - wp;
    let e2 = dot(et, et);
    if (e2 < 0.09 && mat != M_LED) {
      col += vec3(1.0, 0.035, 0.02) * alb * sat(dot(n, et / sqrt(e2)) * 0.8 + 0.2) * F.eyes[0].w / (e2 + 0.0004) * sat(1.0 - e2 / 0.09) * ao;
    }
    // cool light from the door window, behind everyone
    let rt = F.rim_pos.xyz - wp;
    let rl = normalize(rt);
    let rnl = dot(n, rl);
    if (rnl > -0.2 && mat != M_WALL) {
      let rs = rim_shadow(wp, n, noise);
      let fre = pow(1.0 - sat(dot(n, v)), 2.0);
      let r = sat((rnl + 0.1) / 1.1) / max(dot(rt, rt), 0.3) * rs;
      col += F.rim_col.rgb * r * (alb * 0.45 * mix(0.6, 1.0, ao) + ggx(n, v, rl, max(rough, 0.35), 0.05) * select(0.5, 0.06, mat == M_WOOD) + (alb * 0.9 + select(0.0, 0.028, mat == M_SKIN || mat == M_HAIR || mat == M_FELT)) * fre);
    }
    // very soft fill from the interpreter's side of the room, so the dark half keeps its planes
    let fl = sat(dot(n, normalize(F.eyes[2].xyz)) * 0.6 + 0.4);
    col += alb * vec3(0.55, 0.78, 1.0) * F.eyes[2].w * fl * fl * ao;
    // cool ambient, a little stronger from above
    let up = 0.55 + 0.45 * n.y;
    col += alb * F.amb.rgb * mix(0.55, 1.0, up) * ao * ao;
    // wet eye: a clear coat with its own reflections of the lamp, the lit table and the door
    if (mat == M_EYE) {
      let r = reflect(-v, n);
      let ld = sat(dot(r, l));
      let hl = smoothstep(0.970, 0.986, ld) * mix(0.55, 1.0, sh) * cone_mask(-to);
      let tb = normalize(F.pool.xyz - wp);
      let tbl = smoothstep(0.90, 0.985, dot(r, tb));
      col *= mix(0.35, 1.0, ge.x);
      col += lampc * hl * 0.55 + F.pool_col.rgb * tbl * 0.10 * ao + F.rim_col.rgb * smoothstep(0.93, 0.97, dot(r, rl)) * 0.02;
    }
    if (mat == M_BULB) { col = lampc * vec3(1.0, 0.92, 0.80) * (1.6 + 2.6 * pow(sat(dot(n, v)), 1.5)); }
    if (mat == M_LED) { col = vec3(1.0, 0.020, 0.010) * 1.5 * (0.35 + 0.65 * sat(dot(n, v))) + vec3(1.0, 0.16, 0.08) * 0.9 * pow(sat(dot(n, v)), 24.0); }
    if (mat == M_FROST) { col = alb * F.rim_col.rgb * 0.13 * (0.6 + 0.6 * vnoise(wp * 60.0)); }
  }
  // haze: lamp light scattering in smoky air, marched with the same shadow map
  if (F.lamp_col.w > 0.0) {
    let ray = -v;
    let tmax = min(length(wp - F.cam.xyz), 4.0);
    var h = 0.0;
    let steps = 14.0;
    let t0 = 0.6;
    for (var i = 0.0; i < steps; i += 1.0) {
      let t = t0 + (tmax - t0) * (i + noise) / steps;
      let q = F.cam.xyz + ray * t;
      let to = q - F.lamp.xyz;
      let f = cube_face(to);
      let lit = textureSampleCompareLevel(cube, cmp, f.uv, f.layer, ma_depth(f.ma) - 0.0001);
      let sm = 0.6 + 0.8 * vnoise(q * vec3(5.0, 3.0, 5.0));
      h += lit * cone_mask(to) / (dot(to, to) + 0.02) * sm;
    }
    col += lampc * h * max(tmax - t0, 0.0) / steps * F.lamp_col.w;
  }
  return vec4(min(col, vec3(60.0)), 1.0);
}
