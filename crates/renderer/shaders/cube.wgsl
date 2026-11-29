// Phase 0 cube shader: one directional light + ambient, linear fog toward
// the sky color. Deliberately simple; Phase 2 replaces this with the mesh
// material pipeline (multi-light vertex shading à la the 2002-era look).

struct Globals {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    fog_range: vec4<f32>, // x = start, y = end
    light_dir: vec4<f32>, // xyz = light direction (toward surface normal side), w = ambient
};

@group(0) @binding(0) var<uniform> globals: Globals;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) normal: vec3<f32>,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    let world = globals.model * vec4<f32>(in.position, 1.0);
    out.clip_pos = globals.view_proj * world;
    out.world_pos = world.xyz;
    out.color = in.color;
    out.normal = normalize((globals.model * vec4<f32>(in.normal, 0.0)).xyz);
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let light = normalize(globals.light_dir.xyz);
    let ndl = max(dot(in.normal, light), 0.0);
    let ambient = globals.light_dir.w;
    var lit = in.color * (ambient + (1.0 - ambient) * ndl);

    let dist = distance(globals.camera_pos.xyz, in.world_pos);
    let fog_t = saturate((dist - globals.fog_range.x) / (globals.fog_range.y - globals.fog_range.x));
    lit = mix(lit, globals.fog_color.rgb, fog_t);

    return vec4<f32>(lit, 1.0);
}
