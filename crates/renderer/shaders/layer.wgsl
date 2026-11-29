// Whole-actor opacity layer: composite a premultiplied off-screen actor image
// over the scene with one opacity factor (`params.x`). The layer texture has
// the same size as the target, so pixels are fetched 1:1 without filtering.

@group(0) @binding(0) var layer: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: vec4<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(layer, vec2<i32>(position.xy), 0) * params.x;
}
