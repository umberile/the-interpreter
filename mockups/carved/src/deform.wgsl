// Runs once per frame per character part: morph targets, then linear blend skinning.
struct SV { px: f32, py: f32, pz: f32, nrm: u32, col: u32, par: u32, bones: u32, wgts: u32 };
struct DV { px: f32, py: f32, pz: f32, nrm: u32 };
struct Job { first: u32, count: u32, shapes: u32, weight_base: u32, morphed: u32, pad0: u32, pad1: u32, pad2: u32 };
@group(0) @binding(0) var<storage, read> sv: array<SV>;
@group(0) @binding(1) var<storage, read_write> dv: array<DV>;
@group(0) @binding(2) var<storage, read> bones: array<mat4x4<f32>>;
@group(0) @binding(3) var<storage, read> morphs: array<u32>;
@group(0) @binding(4) var<storage, read> weights: array<f32>;
@group(0) @binding(5) var<uniform> job: Job;

fn oct_dec(u: u32) -> vec3<f32> {
  let e = unpack2x16snorm(u);
  var n = vec3(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
  let t = max(-n.z, 0.0);
  n.x += select(t, -t, n.x >= 0.0);
  n.y += select(t, -t, n.y >= 0.0);
  return normalize(n);
}
fn oct_enc(v: vec3<f32>) -> u32 {
  let n = v / (abs(v.x) + abs(v.y) + abs(v.z));
  var e = n.xy;
  if (n.z < 0.0) {
    e = (1.0 - abs(n.yx)) * vec2(select(-1.0, 1.0, n.x >= 0.0), select(-1.0, 1.0, n.y >= 0.0));
  }
  return pack2x16snorm(e);
}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
  let k = id.x + id.y * nw.x * 64u;
  if (k >= job.count) { return; }
  let i = job.first + k;
  let s = sv[i];
  var p = vec3(s.px, s.py, s.pz);
  var n = oct_dec(s.nrm);
  let shapes = select(0u, job.shapes, k < job.morphed);
  for (var m = 0u; m < shapes; m++) {
    let w = weights[job.weight_base + m];
    if (w == 0.0) { continue; }
    let at = (m * job.morphed + k) * 3u;
    let a = unpack2x16snorm(morphs[at]);
    let b = unpack2x16snorm(morphs[at + 1u]);
    let c = unpack2x16snorm(morphs[at + 2u]);
    p += vec3(a.x, a.y, b.x) * 8.0 * w;
    n += vec3(b.y, c.x, c.y) * 2.0 * w;
  }
  let bi = vec4(s.bones & 255u, (s.bones >> 8u) & 255u, (s.bones >> 16u) & 255u, s.bones >> 24u);
  let bw = unpack4x8unorm(s.wgts);
  let sum = max(bw.x + bw.y + bw.z + bw.w, 0.001);
  let m = (bones[bi.x] * bw.x + bones[bi.y] * bw.y + bones[bi.z] * bw.z + bones[bi.w] * bw.w) * (1.0 / sum);
  let q = (m * vec4(p, 1.0)).xyz;
  let r = normalize((m * vec4(n, 0.0)).xyz);
  dv[i] = DV(q.x, q.y, q.z, oct_enc(r));
}
