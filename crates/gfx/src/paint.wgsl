struct Screen { size: vec2f, pad: vec2f };
@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var ink: texture_2d<f32>;

struct In {
    @location(0) rect: vec4f,
    @location(1) data: vec4f,
    @location(2) color: vec4f,
    @location(3) other: vec4f,
    @location(4) kind: u32,
};
struct Out {
    @builtin(position) pos: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) rect: vec4f,
    @location(2) @interpolate(flat) data: vec4f,
    @location(3) @interpolate(flat) color: vec4f,
    @location(4) @interpolate(flat) other: vec4f,
    @location(5) @interpolate(flat) kind: u32,
};

// Chance that comes out the same on every graphics card: whole numbers only.
fn dice(n: u32) -> f32 {
    let a = n * 747796405u + 2891336453u;
    let b = ((a >> ((a >> 28u) + 4u)) ^ a) * 277803737u;
    return f32(((b >> 22u) ^ b) & 0xffffu) / 65535.0;
}
// A line that wanders between -1 and 1.
fn wander(x: f32, seed: u32) -> f32 {
    let i = floor(x);
    let f = x - i;
    let k = u32(i32(i) + 32768);
    return mix(dice(k * 31u + seed * 7919u), dice((k + 1u) * 31u + seed * 7919u), f * f * (3.0 - 2.0 * f)) * 2.0 - 1.0;
}
// Slow and quick together, as a hand does it.
fn hand(x: f32, seed: u32) -> f32 {
    return wander(x, seed) * 0.62 + wander(x * 3.1 + 0.37, seed + 977u) * 0.38;
}

@vertex fn vs(@builtin(vertex_index) v: u32, i: In) -> Out {
    let c = vec2f(f32(v & 1u), f32(v >> 1u));
    var pad = 0.0;
    if (i.kind == 0u || i.kind == 2u) { pad = i.data.y + 1.0; }
    var p = i.rect.xy - pad + c * (i.rect.zw + 2.0 * pad);
    if (i.kind == 3u) {
        // A stroke: rect holds both ends.
        let d = i.rect.zw - i.rect.xy;
        let n = normalize(d + vec2f(1e-6, 0.0));
        let half = i.data.x * 0.5 + 1.0;
        p = mix(i.rect.xy - n, i.rect.zw + n, c.x) + vec2f(-n.y, n.x) * (c.y * 2.0 - 1.0) * half;
    }
    var at = p;
    if (i.kind == 5u) {
        // A cut field: worked out as if it lay straight, then turned about its middle.
        at = i.rect.xy - 3.0 - i.data.x - max(i.data.z, i.data.w) + c * (i.rect.zw + 2.0 * (3.0 + i.data.x + max(i.data.z, i.data.w)));
        let mid = i.rect.xy + i.rect.zw * 0.5;
        let q = at - mid;
        let s = sin(i.data.y); let k = cos(i.data.y);
        p = mid + vec2f(q.x * k - q.y * s, q.x * s + q.y * k);
    }
    if (i.kind == 6u) {
        let d = i.rect.zw - i.rect.xy;
        let n = normalize(d + vec2f(1e-6, 0.0));
        p = mix(i.rect.xy - n, i.rect.zw + n, c.x) + vec2f(-n.y, n.x) * (c.y * 2.0 - 1.0) * (i.data.x * 0.8 + 2.0);
        at = p;
    }
    var o: Out;
    o.pos = vec4f(p.x / screen.size.x * 2.0 - 1.0, 1.0 - p.y / screen.size.y * 2.0, 0.0, 1.0);
    o.at = at; o.rect = i.rect; o.data = i.data; o.color = i.color; o.other = i.other; o.kind = i.kind;
    return o;
}

fn box(p: vec2f, r: vec4f, round: f32) -> f32 {
    let h = r.zw * 0.5;
    let q = abs(p - r.xy - h) - h + round;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - round;
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
    var a = 1.0;
    var c = i.color;
    switch i.kind {
        case 0u: { // fill: data = round, soft
            let d = box(i.at, i.rect, i.data.x);
            a = 1.0 - smoothstep(-0.5 - i.data.y, 0.5 + i.data.y, d);
        }
        case 1u: { // glyph: data = position in the ink texture
            let t = vec2i(i.data.xy + floor(i.at - i.rect.xy));
            let k = textureLoad(ink, t, 0).r;
            // Light letters on dark look thin without a little help.
            let light = dot(c.rgb, vec3f(0.3, 0.6, 0.1));
            a = pow(k, mix(0.92, 0.78, smoothstep(0.02, 0.4, light)));
        }
        case 2u: { // outline: data = round, 0, width
            let d = box(i.at, i.rect, i.data.x);
            a = clamp(0.5 - d, 0.0, 1.0) * clamp(d + i.data.z + 0.5, 0.0, 1.0);
        }
        case 3u: { // stroke
            let d = i.rect.zw - i.rect.xy;
            let l = max(length(d), 1e-4);
            let n = d / l;
            let q = i.at - i.rect.xy;
            let along = dot(q, n);
            let side = abs(dot(q, vec2f(-n.y, n.x)));
            a = clamp(i.data.x * 0.5 - side + 0.5, 0.0, 1.0) * clamp(along + 0.5, 0.0, 1.0) * clamp(l - along + 0.5, 0.0, 1.0);
        }
        case 4u: { // fade
            c = mix(i.color, i.other, clamp((i.at.y - i.rect.y) / i.rect.w, 0.0, 1.0));
            // Break up the bands a dark fade would otherwise show.
            let g = fract(sin(dot(floor(i.at), vec2f(12.9898, 78.233))) * 43758.547) - 0.5;
            c = vec4f(c.rgb + g / 700.0, c.a);
        }
        case 5u: { // cut field: data = rough, turn, torn left, torn right; other = grain, seed
            let q = i.at - i.rect.xy;
            let seed = u32(i.other.y);
            let g = i.other.x;
            let r = i.data.x;
            // Tears have splinters as well as a slow bend.
            let rip = vec2f(hand(q.y / g * 0.45, seed + 11u) * 0.7 + hand(q.y / g * 2.6, seed + 12u) * 0.3,
                            hand(q.y / g * 0.45, seed + 13u) * 0.7 + hand(q.y / g * 2.6, seed + 14u) * 0.3);
            let left = q.x - r * hand(q.y / g, seed + 1u) - i.data.z * rip.x;
            let right = i.rect.z - q.x - r * hand(q.y / g, seed + 2u) - i.data.w * rip.y;
            let top = q.y - r * hand(q.x / g, seed + 3u);
            let bottom = i.rect.w - q.y - r * hand(q.x / g, seed + 4u);
            a = clamp(min(min(left, right), min(top, bottom)) + 0.5, 0.0, 1.0);
        }
        case 6u: { // gouge: data = width, how much of each end runs out, seed
            let d = i.rect.zw - i.rect.xy;
            let l = max(length(d), 1e-4);
            let n = d / l;
            let q = i.at - i.rect.xy;
            let along = dot(q, n);
            let side = dot(q, vec2f(-n.y, n.x));
            let t = along / l;
            let w = i.data.x;
            let seed = u32(i.data.w);
            let g = max(w * 2.4, 5.0);
            // It enters the block, runs, and leaves it again.
            var swell = 1.0;
            if (i.data.y > 0.0) { swell *= sqrt(clamp(t / i.data.y, 0.0, 1.0)); }
            if (i.data.z > 0.0) { swell *= pow(clamp((1.0 - t) / i.data.z, 0.0, 1.0), 0.8); }
            let half = w * 0.5 * swell * (1.0 + 0.30 * hand(along / g, seed + 21u));
            let bend = w * 0.10 * hand(along / g * 0.4, seed + 22u);
            a = clamp(half - abs(side - bend) + 0.5, 0.0, 1.0) * clamp(along + 0.5, 0.0, 1.0) * clamp(l - along + 0.5, 0.0, 1.0);
            // The thinnest end is a hairline, not a row of dots.
            a *= clamp(half * 2.0, 0.0, 1.0);
        }
        default: {}
    }
    a *= c.a;
    return vec4f(c.rgb * a, a);
}
