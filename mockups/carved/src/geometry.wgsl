@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var decal: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
struct VIn {
  @location(0) pos: vec3<f32>,
  @location(1) nrm: vec2<f32>,
  @location(2) rest: vec3<f32>,
  @location(3) rnrm: vec2<f32>,
  @location(4) col: vec4<f32>,
  @location(5) par: vec4<f32>,
};
struct VOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) nrm: vec3<f32>,
  @location(1) rest: vec3<f32>,
  @location(2) rnrm: vec3<f32>,
  @location(3) col: vec4<f32>,
  @location(4) par: vec3<f32>,
  @location(5) @interpolate(flat) mat: u32,
  @location(6) wpos: vec3<f32>,
};
fn oct2(e: vec2<f32>) -> vec3<f32> {
  var n = vec3(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
  let t = max(-n.z, 0.0);
  n.x += select(t, -t, n.x >= 0.0);
  n.y += select(t, -t, n.y >= 0.0);
  return normalize(n);
}
@vertex fn vs(v: VIn) -> VOut {
  var o: VOut;
  o.clip = F.view_proj * vec4(v.pos, 1.0);
  o.nrm = oct2(v.nrm);
  o.rnrm = oct2(v.rnrm);
  o.rest = v.rest;
  o.col = v.col;
  o.par = v.par.xyz;
  o.mat = u32(v.par.w * 255.0 + 0.5);
  o.wpos = v.pos;
  return o;
}
struct GOut {
  @location(0) albedo: vec4<f32>,  // rgb (sqrt encoded), material id
  @location(1) normal: vec4<f32>,  // xyz, roughness
  @location(2) extra: vec4<f32>,   // ao, wear, specular level, bump-free facing
};
// wood grain: long fibres along rest y, bent by slow noise
fn grain(p: vec3<f32>) -> f32 {
  let w = vec2(vnoise(p * vec3(0.35, 0.06, 0.35)), vnoise(p * vec3(0.35, 0.06, 0.35) + 9.0)) * 3.0;
  let r = length(p.xz + w + vec2(3.0, -6.0)) * 5.0;
  let ring = abs(fract(r * 0.5) - 0.5) * 2.0;
  let fib = vnoise(vec3(p.x * 22.0, p.y * 0.9, p.z * 22.0));
  let fib2 = vnoise(vec3(p.x * 9.0, p.y * 0.35, p.z * 9.0) + 40.0);
  return ring * 0.35 + fib * 0.35 + fib2 * 0.3;
}
@fragment fn fs(i: VOut, @builtin(front_facing) ff: bool) -> GOut {
  var o: GOut;
  var n = normalize(i.nrm);
  var c = i.col.rgb * i.col.rgb;
  var rough = i.par.z;
  var ao = i.par.x;
  let wear = i.par.y;
  var spec = 0.5;
  let p = i.rest;
  let px = length(fwidth(p));            // cm per pixel, fades detail that would alias
  let fine = sat(1.0 - px * 6.0);
  if (i.mat == M_SKIN || i.mat == M_HAIR || i.mat == M_TEETH) {
    // thin matte paint over carved wood
    let g = grain(p);
    let gfade = sat(1.2 - px * 5.0);
    c *= 1.0 + (g - 0.5) * 0.34 * gfade;
    // dry brush: paint is thinner on ridges, wood shows through; wash collects in cuts
    let brk = vnoise(p * 5.0) * 0.6 + vnoise(p * 14.0) * 0.4;
    let ridge = smoothstep(0.60, 0.92, wear + (brk - 0.5) * 0.22);
    let wood = vec3(0.62, 0.40, 0.22) * (0.75 + 0.5 * g);
    let k = select(0.42, 0.55, i.mat == M_HAIR);
    c = mix(c, mix(c * 1.5, wood, 0.45), ridge * k);
    let cut = smoothstep(0.46, 0.15, wear);
    c *= mix(vec3(1.0), vec3(0.50, 0.36, 0.32), cut * 0.75);
    // stubble: a stiff brush dabbed in short strokes, thinning to an even shade with distance
    if (i.mat == M_SKIN && i.col.a > 0.01) {
      let q = vec3(p.x * 8.5, p.y * 5.0 + p.z * 3.0, p.z * 8.5);
      let dab = smoothstep(0.50, 0.66, vnoise(q)) * 0.65 + smoothstep(0.55, 0.7, vnoise(q * 1.9 + 5.0)) * 0.5;
      let d = mix(0.46, dab, sat(1.25 - px * 9.0));
      c = mix(c, vec3(0.052, 0.045, 0.042), sat(i.col.a * d) * 0.85);
    }
    if (i.mat == M_HAIR) { ao = mix(ao, 1.0, 0.45); }
    // brush strokes in the paint film
    let br = vnoise(vec3(p.x * 6.0, p.y * 2.0, p.z * 6.0));
    c *= 0.94 + 0.12 * br;
    rough += (g - 0.5) * 0.16 * gfade - ridge * 0.10;
    // grain as relief
    let e = 0.03;
    let gx = grain(p + vec3(e, 0.0, 0.0)) - g;
    let gz = grain(p + vec3(0.0, 0.0, e)) - g;
    n = normalize(n - vec3(gx, 0.0, gz) * 0.16 * gfade);
  } else if (i.mat == M_FELT) {
    let f1 = vnoise(p * vec3(26.0, 26.0, 26.0));
    let f2 = vnoise(p * 7.0);
    let f3 = vnoise(p * vec3(60.0, 9.0, 60.0));
    let fd = sat(1.3 - px * 7.0);
    c *= 0.86 + 0.18 * f2 + (f1 - 0.5) * 0.42 * fd + (f3 - 0.5) * 0.18 * fd;
    c *= mix(0.72, 1.0, smoothstep(0.2, 0.5, wear));
    c = mix(c, c * 1.55 + 0.012, smoothstep(0.62, 0.95, wear) * 0.7);
    let e = 0.04;
    let gx = vnoise((p + vec3(e, 0.0, 0.0)) * 26.0) - f1;
    let gy = vnoise((p + vec3(0.0, e, 0.0)) * 26.0) - f1;
    let gz = vnoise((p + vec3(0.0, 0.0, e)) * 26.0) - f1;
    n = normalize(n - vec3(gx, gy, gz) * 0.30 * fd);
    rough = 0.95;
    spec = 0.2;
  } else if (i.mat == M_WOOD) {
    // table: planks, varnish worn off, ring marks
    let q = p;
    let plank = floor(q.z / 14.0);
    let s = q + vec3(plank * 37.0, 0.0, 0.0);
    let w = vnoise(s * vec3(0.03, 1.0, 0.25)) * 4.0;
    let g1 = vnoise(vec3(s.x * 0.12, 0.0, s.z * 5.0 + w));
    let g2 = vnoise(vec3(s.x * 0.35, 5.0, s.z * 16.0 + w * 3.0));
    let tone = 0.75 + 0.5 * hash21(vec2(plank, 3.0));
    c *= (0.55 + 0.5 * g1 + 0.35 * g2) * tone;
    let seam = smoothstep(0.0, 0.12, abs(fract(q.z / 14.0) - 0.5) * -14.0 + 7.0);
    c *= mix(0.25, 1.0, seam);
    let worn = vnoise(q * vec3(0.05, 1.0, 0.16)) * 0.6 + vnoise(q * vec3(0.16, 1.0, 0.7)) * 0.4;
    c = mix(c, c * 1.5 + vec3(0.02, 0.014, 0.008), smoothstep(0.55, 0.85, worn) * 0.30);
    rough = mix(0.34, 0.62, smoothstep(0.35, 0.75, worn)) + (g2 - 0.5) * 0.15;
    n = normalize(n + vec3(0.0, 0.0, (g2 - 0.5) * 0.10 + (seam - 1.0) * 0.4));
  } else if (i.mat == M_WALL) {
    let q = p;
    let a = vnoise(q * 0.05) * 0.5 + vnoise(q * 0.17) * 0.3 + vnoise(q * 0.7) * 0.2;
    c *= 0.70 + 0.6 * a;
    let stain = smoothstep(0.52, 0.75, vnoise(q * vec3(0.05, 0.012, 0.05) + 7.0));
    c *= 1.0 - 0.35 * stain;
    let e = 0.6;
    let h = vnoise(q * 0.8);
    n = normalize(n + (vec3(vnoise((q + vec3(e, 0.0, 0.0)) * 0.8), vnoise((q + vec3(0.0, e, 0.0)) * 0.8), vnoise((q + vec3(0.0, 0.0, e)) * 0.8)) - h) * 0.35);
  } else if (i.mat == M_DECAL) {
    let t = textureSampleLevel(decal, samp, i.col.xy, 0.0).rgb;
    c = t * t * (0.8 + 0.2 * vnoise(p * 3.0));
  } else if (i.mat == M_PAPER) {
    c *= 0.9 + 0.14 * vnoise(p * vec3(8.0, 8.0, 8.0)) + 0.05 * vnoise(p * 60.0);
  } else if (i.mat == M_METAL) {
    c *= 0.8 + 0.4 * vnoise(p * 4.0);
    rough += (vnoise(p * 9.0) - 0.5) * 0.2;
    spec = 1.0;
  } else if (i.mat == M_ENAMEL || i.mat == M_PLASTIC) {
    let ch = smoothstep(0.70, 0.95, wear + (vnoise(p * 6.0) - 0.5) * 0.4);
    c = mix(c, vec3(0.35, 0.33, 0.30), ch * 0.5);
    rough += (vnoise(p * 5.0) - 0.5) * 0.12;
  } else if (i.mat == M_EYE) {
    // rest is in eye space, scaled so the eyeball has radius 1 and looks along +z; col.r = character
    let q = normalize(p);
    let r = length(q.xy) / 1.0;
    let ang = atan2(q.y, q.x);
    let who = i.col.r;
    let ir = select(0.46, 0.46, who > 0.5);
    let pu = select(0.21, 0.19, who > 0.5);
    let base = mix(vec3(0.50, 0.41, 0.32), vec3(0.55, 0.50, 0.43), step(0.5, who));
    var e = base * (0.92 + 0.12 * vnoise(q * 5.0));
    let vein = smoothstep(0.62, 0.70, vnoise(vec3(ang * 5.0, r * 3.0, 1.0)) ) * smoothstep(0.62, 0.95, r);
    e = mix(e, vec3(0.62, 0.22, 0.16), sat(vein * 0.55 + smoothstep(0.78, 1.0, r) * 0.45));
    let warm = mix(vec3(0.150, 0.066, 0.022), vec3(0.105, 0.150, 0.175), step(0.5, who));
    let streak = 0.55 + 0.9 * vnoise(vec3(ang * 7.0, r * 2.0, 4.0));
    var iris = warm * streak * mix(0.55, 1.75, smoothstep(pu, ir * 0.95, r) * (0.55 + 0.45 * sat(-q.y * 2.4 + 0.6)));
    iris *= 1.0 - smoothstep(ir * 0.80, ir, r) * 0.85;
    e = mix(iris, e, smoothstep(ir - 0.02, ir + 0.03, r));
    e = mix(vec3(0.006), e, smoothstep(pu - 0.015, pu + 0.02, r));
    c = e;
    rough = 0.18;
    spec = 1.0;
  }
  if (!ff) { n = -n; }
  o.albedo = vec4(sqrt(clamp(c, vec3(0.0), vec3(1.0))), f32(i.mat) / 255.0);
  o.normal = vec4(n, clamp(rough, 0.05, 1.0));
  o.extra = vec4(ao, wear, spec, i.col.a);
  return o;
}

// ---- depth only, for the shadow maps ----
struct SU { m: mat4x4<f32> };
@group(1) @binding(0) var<uniform> S: SU;
@vertex fn vs_shadow(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
  return S.m * vec4(pos, 1.0);
}
