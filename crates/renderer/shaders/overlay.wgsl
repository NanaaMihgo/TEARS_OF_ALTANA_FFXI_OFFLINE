// Straight-alpha RGBA panel placed in physical pixels; padding.x is its opacity.
struct Sizes { screen: vec2<f32>, panel: vec2<f32>, origin: vec2<f32>, padding: vec2<f32> };
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var sampler_: sampler;
@group(0) @binding(2) var<uniform> sizes: Sizes;
struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
};
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> Output {
    let corners = array<vec2<f32>, 6>(vec2(0.0,0.0),vec2(1.0,0.0),vec2(0.0,1.0),vec2(0.0,1.0),vec2(1.0,0.0),vec2(1.0,1.0));
    let uv = corners[index];
    var out: Output;
    out.position = vec4(vec2(-1.0,1.0) + (sizes.origin + uv * sizes.panel) / sizes.screen * vec2(2.0,-2.0),0.0,1.0);
    out.uv = uv;
    out.alpha = sizes.padding.x;
    return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
    let c = textureSample(image, sampler_, in.uv);
    return vec4(c.rgb, c.a * in.alpha);
}
