@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var aux: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
@group(0) @binding(4) var dep: texture_depth_2d;
@group(0) @binding(5) var txt: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
fn dist_at(px: vec2<f32>) -> f32 {
  let d = textureLoad(dep, vec2<i32>(clamp(px, vec2(0.0), F.res.xy - 1.0)), 0);
  // the projection has its far plane at 12 m
  let r = 12.0 / (F.res.z - 12.0);
  return r * F.res.z / (d + r);
}
// nearest of the pixel and its neighbours: keeps half-covered edge pixels out of the background blur
fn near_at(q: vec2<f32>) -> f32 {
  return min(dist_at(q), min(min(dist_at(q + vec2(1.0, 0.0)), dist_at(q - vec2(1.0, 0.0))), min(dist_at(q + vec2(0.0, 1.0)), dist_at(q - vec2(0.0, 1.0)))));
}
fn coc(z: f32) -> f32 {
  // thin lens, in pixels; a dead zone keeps both figures sharp
  let f = F.post.y;
  let c = (z - f) / z;
  let k = max(abs(c) - 0.13, 0.0) * F.post.z * F.res.y;
  return min(k, 0.022 * F.res.y) * sign(c);
}
// average of the jittered subframes (what a temporal filter converges to on a fixed camera)
@fragment fn fs_copy(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
  let c = textureLoad(src, vec2<i32>(p.xy), 0).rgb;
  return vec4(c, 1.0);
}
const TAPS = 96;
@fragment fn fs_dof(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
  let z0 = near_at(p.xy);
  let c0 = abs(coc(z0));
  let here = textureLoad(src, vec2<i32>(p.xy), 0).rgb;
  // widest disc that can reach this pixel; most of the picture is sharp and leaves early
  var maxr = c0;
  for (var i = 0; i < 12; i++) {
    let a = f32(i) * 0.5236;
    let z = dist_at(p.xy + vec2(cos(a), sin(a)) * 0.014 * F.res.y);
    if (z < z0) { maxr = max(maxr, abs(coc(z))); }
  }
  maxr = min(maxr + 1.0, 0.022 * F.res.y);
  if (maxr < 1.6) { return vec4(here, 1.0); }
  // each tap stands for an equal share of the largest disc; a pixel's light is spread over its own disc
  let area = maxr * maxr / f32(TAPS);
  var w = min(area, 1.0) / max(c0 * c0, 1.0);
  var acc = here * w;
  let noise = ign(floor(p.xy), 3.0);
  for (var i = 0; i < TAPS; i++) {
    let a = f32(i) * 2.39996323 + noise * 6.28;
    let r = sqrt((f32(i) + 0.5) / f32(TAPS)) * maxr;
    let q = p.xy + vec2(cos(a), sin(a)) * r;
    let z = near_at(q);
    var c = abs(coc(z));
    // background blur must not spill over sharp things in front, nor sharp things into it
    if (z > z0) { c = min(c, max(c0, 0.0)); }
    if (c < 0.9) { continue; }
    let k = smoothstep(c + 0.7, c - 0.7, r) * area / (c * c);
    acc += textureLoad(src, vec2<i32>(clamp(q, vec2(0.0), F.res.xy - 1.0)), 0).rgb * k;
    w += k;
  }
  return vec4(acc / w, 1.0);
}
@fragment fn fs_bright(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
  let d = vec2<f32>(textureDimensions(src));
  let uv = p.xy * 4.0 / d;
  var c = vec3(0.0);
  for (var y = -1.0; y <= 1.0; y += 2.0) { for (var x = -1.0; x <= 1.0; x += 2.0) {
    c += min(textureSampleLevel(src, smp, uv + vec2(x, y) / d, 0.0).rgb, vec3(12.0));
  } }
  c *= 0.25 * F.post.x;
  let l = dot(c, vec3(0.3, 0.6, 0.1));
  return vec4(c * smoothstep(0.5, 2.0, l), 1.0);
}
fn blur(p: vec2<f32>, dir: vec2<f32>) -> vec3<f32> {
  let d = vec2<f32>(textureDimensions(src));
  var c = vec3(0.0);
  var w = 0.0;
  for (var i = -14; i <= 14; i++) {
    let k = exp(-f32(i * i) / 70.0) + 0.12 * exp(-abs(f32(i)) / 9.0);
    c += textureSampleLevel(src, smp, (p + dir * f32(i) * 1.7) / d, 0.0).rgb * k;
    w += k;
  }
  return c / w;
}
@fragment fn fs_bx(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return vec4(blur(p.xy, vec2(1.0, 0.0)), 1.0); }
@fragment fn fs_by(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return vec4(blur(p.xy, vec2(0.0, 1.0)), 1.0); }

fn film(x: vec3<f32>) -> vec3<f32> {
  // filmic shoulder with a gentle toe
  let a = 2.35; let b = 0.03; let c = 2.25; let d = 0.55; let e = 0.12;
  return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3(0.0), vec3(1.0));
}
@fragment fn fs_final(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
  let uv = p.xy / F.res.xy;
  let ip = vec2<i32>(p.xy);
  var c = textureLoad(src, ip, 0).rgb;
  // a touch of local sharpening, limited so edges do not ring
  var lo = c;
  var hi = c;
  var av = vec3(0.0);
  for (var k = 0; k < 4; k++) {
    let o = vec2(select(0, 1 - k * 2, k < 2), select(0, 5 - k * 2, k >= 2));
    let s = textureLoad(src, clamp(ip + o, vec2(0), vec2<i32>(F.res.xy) - 1), 0).rgb;
    av += s * 0.25;
    lo = min(lo, s);
    hi = max(hi, s);
  }
  c = clamp(c + (c - av) * 0.7, lo, hi) * F.post.x;
  c += textureSampleLevel(aux, smp, uv, 0.0).rgb * 0.16;
  let q = (uv - 0.5) * vec2(1.0, 0.85);
  c *= 1.0 - dot(q, q) * 0.9;
  c *= 1.0 - F.eyes[1].x * smoothstep(0.76, 0.93, uv.y);
  // tone curve on luminance and channels mixed, so the lamp stays amber and does not go pink
  let l = max(dot(c, vec3(0.27, 0.60, 0.13)), 1e-5);
  let tl = film(vec3(l)).x;
  let byl = c / l * tl;
  let byc = film(c);
  c = mix(clamp(byl, vec3(0.0), vec3(1.0)), byc, 0.65);
  // grade: cool blacks, slightly less saturated highlights
  let g = dot(c, vec3(0.3, 0.59, 0.11));
  c = mix(vec3(g), c, 0.92);
  c += vec3(0.004, 0.010, 0.014) * (1.0 - smoothstep(0.0, 0.25, g));
  var s = pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
  let gr = (hash21(p.xy + 0.5) + hash21(p.xy * 1.37 + 71.0) - 1.0);
  s += gr * F.post.w * mix(1.0, 0.45, g);
  // captions: r,g,b premultiplied colour, a coverage; a soft dark halo keeps them legible
  let t = textureLoad(txt, vec2<i32>(p.xy), 0);
  s = s * (1.0 - t.a) + t.rgb;
  return vec4(s, 1.0);
}
