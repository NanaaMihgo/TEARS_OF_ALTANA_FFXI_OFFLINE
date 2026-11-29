// Optional shadow map (engine enhancement, off by default): depth only, from
// the scene light. One light-space transform per draw (dynamic offset).

struct Draw { light_model: mat4x4<f32> };
@group(0) @binding(0) var<uniform> draw: Draw;

@vertex
fn vs_shadow(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return draw.light_model * vec4<f32>(position, 1.0);
}

// re887: textured casters (the zone, characters) cut their alpha-tested
// texels out of the map, as the main pass does, so foliage, fences and
// hair cast their real outline. The image bindings match mesh.wgsl's.
@group(1) @binding(0) var images0: texture_2d_array<f32>;
@group(1) @binding(1) var images1: texture_2d_array<f32>;
@group(1) @binding(2) var images2: texture_2d_array<f32>;
@group(1) @binding(3) var images3: texture_2d_array<f32>;
@group(1) @binding(4) var images4: texture_2d_array<f32>;
@group(1) @binding(5) var images5: texture_2d_array<f32>;
@group(1) @binding(6) var images6: texture_2d_array<f32>;
@group(1) @binding(7) var images7: texture_2d_array<f32>;
@group(1) @binding(8) var images8: texture_2d_array<f32>;
@group(1) @binding(9) var images9: texture_2d_array<f32>;
@group(1) @binding(10) var images10: texture_2d_array<f32>;
@group(1) @binding(11) var images11: texture_2d_array<f32>;
@group(1) @binding(12) var images12: texture_2d_array<f32>;
@group(1) @binding(13) var images13: texture_2d_array<f32>;
@group(1) @binding(14) var images14: texture_2d_array<f32>;
@group(1) @binding(15) var images15: texture_2d_array<f32>;
@group(1) @binding(16) var image_sampler: sampler;
struct UvTransforms { layers: array<vec4<f32>, 256> };
@group(1) @binding(17) var<uniform> uv_transforms: UvTransforms;

fn sample_alpha(group: u32, uv: vec2<f32>, layer: i32) -> f32 {
    switch group {
    case 0u: { return textureSampleLevel(images0, image_sampler, uv, layer, 0.0).a; }
    case 1u: { return textureSampleLevel(images1, image_sampler, uv, layer, 0.0).a; }
    case 2u: { return textureSampleLevel(images2, image_sampler, uv, layer, 0.0).a; }
    case 3u: { return textureSampleLevel(images3, image_sampler, uv, layer, 0.0).a; }
    case 4u: { return textureSampleLevel(images4, image_sampler, uv, layer, 0.0).a; }
    case 5u: { return textureSampleLevel(images5, image_sampler, uv, layer, 0.0).a; }
    case 6u: { return textureSampleLevel(images6, image_sampler, uv, layer, 0.0).a; }
    case 7u: { return textureSampleLevel(images7, image_sampler, uv, layer, 0.0).a; }
    case 8u: { return textureSampleLevel(images8, image_sampler, uv, layer, 0.0).a; }
    case 9u: { return textureSampleLevel(images9, image_sampler, uv, layer, 0.0).a; }
    case 10u: { return textureSampleLevel(images10, image_sampler, uv, layer, 0.0).a; }
    case 11u: { return textureSampleLevel(images11, image_sampler, uv, layer, 0.0).a; }
    case 12u: { return textureSampleLevel(images12, image_sampler, uv, layer, 0.0).a; }
    case 13u: { return textureSampleLevel(images13, image_sampler, uv, layer, 0.0).a; }
    case 14u: { return textureSampleLevel(images14, image_sampler, uv, layer, 0.0).a; }
    default: { return textureSampleLevel(images15, image_sampler, uv, layer, 0.0).a; }
    }
}

struct CutIn {
    @location(0) position: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) layer: u32,
    @location(5) cutoff: f32,
};
struct CutOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) @interpolate(flat) cutoff: f32,
};

@vertex
fn vs_shadow_cut(in: CutIn) -> CutOut {
    var out: CutOut;
    out.pos = draw.light_model * vec4<f32>(in.position, 1.0);
    out.uv = in.uv;
    out.layer = in.layer;
    out.cutoff = in.cutoff;
    return out;
}

@fragment
fn fs_shadow_cut(in: CutOut) {
    if in.cutoff > 0.0 {
        let transform = uv_transforms.layers[in.layer >> 16u];
        let native_uv = select(in.uv, fract(in.uv), transform.z > 0.0);
        let uv = native_uv * transform.xy + transform.zw;
        if sample_alpha((in.layer >> 8u) & 255u, uv, i32(in.layer & 255u)) < in.cutoff {
            discard;
        }
    }
}
