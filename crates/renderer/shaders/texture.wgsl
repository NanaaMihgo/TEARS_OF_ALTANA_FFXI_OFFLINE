struct Globals { scale: vec2<f32>, padding: vec2<f32> };
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;
@group(0) @binding(2) var<uniform> globals: Globals;
struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VertexOut {
    let positions = array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    var out: VertexOut;
    out.position = vec4(positions[i],0.0,1.0);
    out.uv = positions[i] * vec2(0.5,-0.5) + vec2(0.5);
    return out;
}
@fragment fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let uv = (in.uv-vec2(0.5))/globals.scale + vec2(0.5);
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { return vec4(0.025,0.025,0.025,1.0); }
    let checker = (u32(in.position.x/16.0)+u32(in.position.y/16.0)) % 2u;
    let background = select(vec3(0.08),vec3(0.16),checker == 0u);
    let texel = textureSampleLevel(image,image_sampler,uv,0.0);
    return vec4(mix(background,texel.rgb,texel.a),1.0);
}
