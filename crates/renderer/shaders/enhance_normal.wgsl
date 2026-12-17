// Surface normals for the optional post chain (engine enhancement, only
// drawn while ambient occlusion, shadows or natural light is on). The lit
// opaque world geometry is drawn once more against the scene's stored depth
// (Equal test, no depth write) and writes its shading normal, so the
// composite lights a pixel by the surface's own smooth normal. A normal
// rebuilt from the depth buffer shows every triangle as a flat facet and
// turns the depth buffer's rounding into grain at a distance. Unlit
// geometry that wrote depth (the Classic sky dome and its clouds, unlit
// effects) is drawn after it with alpha 0.5: the composite leaves those
// pixels as drawn (their depth-buffer normal far off showed as a fine
// hatching across the sky). Pixels this pass does not reach (alpha 0) keep
// the depth-buffer normal.
//
// The globals prefix and vertex math are the mesh shader's own (mesh.wgsl),
// so the positions land exactly on the stored depth.

struct Globals {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    fog_range: vec4<f32>,
    light_dir: vec4<f32>,
    light_color: vec4<f32>,
    surface_tint: vec4<f32>,
    surface_uv: vec4<f32>,
    rig_dirs: array<vec4<f32>, 4>,
    rig_colors: array<vec4<f32>, 4>,
    rig_ambient: vec4<f32>,
    actor_color: vec4<f32>,
    terrain_config: vec4<f32>,
    terrain_direction: vec4<f32>,
    terrain_direct: vec4<f32>,
    terrain_ambient: vec4<f32>,
    terrain_positions: array<vec4<f32>,4>,
    terrain_colors: array<vec4<f32>,4>,
    depth_remap: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

struct VertexOut {
    @invariant @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

// Identical to mesh.wgsl's vertex_body position math.
@vertex
fn vs_normal(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    let world = globals.model * vec4<f32>(in.position,1.0);
    out.clip_pos = globals.view_proj * world;
    if globals.depth_remap.z > 0.5 {
        out.clip_pos.z = globals.depth_remap.x * out.clip_pos.z + globals.depth_remap.y * out.clip_pos.w;
    }
    out.world_pos = world.xyz;
    out.normal = (globals.model * vec4<f32>(in.normal,0.0)).xyz;
    return out;
}

@fragment
fn fs_normal(in: VertexOut) -> @location(0) vec4<f32> {
    // The vertex normal as the scene's own shading reads it (mesh.wgsl
    // lights by it unflipped), so the composite's light agrees with the
    // light the pixel was drawn in: foliage cards and other two-sided
    // faces keep the side their mesh was lit from. A mesh without usable
    // normals takes the visible face's own, toward the eye.
    let len = length(in.normal);
    if len > 1e-6 {
        return vec4<f32>(in.normal / len * 0.5 + vec3<f32>(0.5), 1.0);
    }
    let v = globals.camera_pos.xyz - in.world_pos;
    var face = normalize(cross(dpdx(in.world_pos), dpdy(in.world_pos)));
    face = select(face, -face, dot(face, v) < 0.0);
    return vec4<f32>(face * 0.5 + vec3<f32>(0.5), 1.0);
}

// Unlit geometry: no normal, only the mark (alpha 0.5).
@fragment
fn fs_unlit(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.5, 0.5, 0.5, 0.5);
}
