struct Params {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    viewport_scalar_alpha: vec4<f32>,
};
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;
@group(0) @binding(2) var<uniform> params: Params;

struct FullOut { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn copy_vs(@builtin(vertex_index) i: u32) -> FullOut {
    let positions = array<vec2<f32>, 3>(vec2(-1.0,-1.0), vec2(3.0,-1.0), vec2(-1.0,3.0));
    let p = positions[i];
    var out: FullOut;
    out.position = vec4(p, 0.0, 1.0);
    out.uv = vec2((p.x+1.0)*0.5, (1.0-p.y)*0.5);
    return out;
}
@fragment fn copy_fs(in: FullOut) -> @location(0) vec4<f32> {
    let inv = 0.5 / params.viewport_scalar_alpha.xy;
    let uv = vec2(in.uv.x-inv.x, 1.0-in.uv.y-inv.y);
    return vec4(textureSample(image,image_sampler,uv).rgb, 128.0/255.0);
}
@fragment fn present_fs(in: FullOut) -> @location(0) vec4<f32> {
    return textureSample(image,image_sampler,in.uv);
}

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(6) opacity: f32,
};
struct MeshOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) opacity: f32,
};
@vertex fn mesh_vs(in: VertexIn) -> MeshOut {
    let shift = params.viewport_scalar_alpha.z;
    let world = params.view_proj * params.model;
    let uvclip = world * vec4(in.position + vec3(shift,shift,0.0),1.0);
    let denom = select(abs(uvclip.w), 1.0, uvclip.w == 0.0);
    var out: MeshOut;
    out.position = world * vec4(in.position,1.0);
    out.uv = vec2((uvclip.x/denom+1.0)*0.5 + 0.5/params.viewport_scalar_alpha.x,
                  (uvclip.y/denom+1.0)*0.5 - 0.5/params.viewport_scalar_alpha.y);
    out.opacity = in.opacity * (128.0/255.0);
    return out;
}
@fragment fn mesh_fs(in: MeshOut) -> @location(0) vec4<f32> {
    let sampled = textureSample(image,image_sampler,in.uv);
    let byte = params.viewport_scalar_alpha.w;
    let promoted = select(byte,255.0,byte >= 127.0) / 255.0;
    let stage0 = clamp(2.0*in.opacity*promoted,0.0,1.0);
    return vec4(sampled.rgb, clamp(2.0*sampled.a*stage0,0.0,1.0));
}
