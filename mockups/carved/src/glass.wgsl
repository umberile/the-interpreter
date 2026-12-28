// Clear things: spectacle lenses and the water glass. Drawn after lighting, reading a copy of it.
@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var lit: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct VOut { @builtin(position) clip: vec4<f32>, @location(0) n: vec3<f32>, @location(1) w: vec3<f32>, @location(2) col: vec4<f32> };
fn oct2(e: vec2<f32>) -> vec3<f32> {
  var n = vec3(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
  let t = max(-n.z, 0.0);
  n.x += select(t, -t, n.x >= 0.0);
  n.y += select(t, -t, n.y >= 0.0);
  return normalize(n);
}
@vertex fn vs(@location(0) pos: vec3<f32>, @location(1) nrm: vec2<f32>, @location(4) col: vec4<f32>) -> VOut {
  return VOut(F.view_proj * vec4(pos, 1.0), oct2(nrm), pos, col);
}
@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
  var n = normalize(i.n);
  let v = normalize(F.cam.xyz - i.w);
  if (dot(n, v) < 0.0) { n = -n; }
  let vn = (F.view * vec4(n, 0.0)).xyz;
  // col.r = refraction strength, col.g = tint amount
  let uv = i.clip.xy / F.res.xy + vec2(-vn.x, vn.y) * i.col.r * 0.10;
  var c = textureSampleLevel(lit, smp, clamp(uv, vec2(0.001), vec2(0.999)), 0.0).rgb;
  c *= mix(vec3(1.0), vec3(0.80, 0.88, 0.86), i.col.g);
  let fr = 0.03 + 0.97 * pow(1.0 - sat(dot(n, v)), 5.0);
  let l = normalize(F.lamp.xyz - i.w);
  let r = reflect(-v, n);
  let spec = smoothstep(0.985, 0.997, dot(r, l)) * 0.6 + pow(sat(dot(r, l)), 60.0) * 0.12;
  let tb = smoothstep(0.80, 0.98, dot(r, normalize(F.pool.xyz - i.w)));
  let rim = smoothstep(0.85, 0.97, dot(r, normalize(F.rim_pos.xyz - i.w)));
  c = c * (1.0 - fr * 0.6) + F.lamp_col.rgb * spec * i.col.b + F.pool_col.rgb * tb * fr * 0.7 + F.rim_col.rgb * (fr * 0.10 + rim * 0.05) + F.lamp_col.rgb * i.col.b * 0.10 * pow(1.0 - sat(dot(n, v)), 2.0);
  // the water's skin mirrors the lit room more than the walls do
  if (i.col.g > 0.95) { c = c * 0.75 + F.lamp_col.rgb * 0.030 + F.rim_col.rgb * 0.003; }
  return vec4(c, 1.0);
}
