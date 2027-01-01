// A full-screen factor over what is already drawn: the target's blend makes
// this 2 x colour x target, so 0.5 leaves the picture as it is.
struct Factor { rgb: vec4<f32> };
@group(0) @binding(0) var<uniform> factor: Factor;
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(corners[index], 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> {
    return vec4(factor.rgb.rgb * 0.5, 1.0);
}
