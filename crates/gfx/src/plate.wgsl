struct Place { to: vec4f, window: vec4f };
@group(0) @binding(0) var<uniform> place: Place;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) at: vec2f };

@vertex fn vs(@builtin(vertex_index) v: u32) -> Out {
    let c = vec2f(f32(v & 1u), f32(v >> 1u));
    let p = place.to.xy + c * place.to.zw;
    var o: Out;
    o.pos = vec4f(p.x / place.window.x * 2.0 - 1.0, 1.0 - p.y / place.window.y * 2.0, 0.0, 1.0);
    o.at = c;
    return o;
}
@fragment fn fs(i: Out) -> @location(0) vec4f {
    return vec4f(textureSample(picture, smooth_, i.at).rgb, 1.0);
}
