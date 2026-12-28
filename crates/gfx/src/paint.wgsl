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
    var o: Out;
    o.pos = vec4f(p.x / screen.size.x * 2.0 - 1.0, 1.0 - p.y / screen.size.y * 2.0, 0.0, 1.0);
    o.at = p; o.rect = i.rect; o.data = i.data; o.color = i.color; o.other = i.other; o.kind = i.kind;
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
        default: {}
    }
    a *= c.a;
    return vec4f(c.rgb * a, a);
}
