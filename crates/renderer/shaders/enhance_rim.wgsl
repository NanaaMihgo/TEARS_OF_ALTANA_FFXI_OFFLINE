// Optional rim lighting (engine enhancement, off by default). An additive
// Fresnel rim plus a faint Blinn-Phong highlight over rim-lit actors, drawn after the scene against its stored
// depth with an Equal depth test. The globals block and vertex math are the
// mesh shader's own (mesh.wgsl), so the rim lands exactly on visible surfaces.
//
// re868: both terms take their colour and strength from the light the actor
// is already lit by (mesh.wgsl's rig: the zone's ambient and directional
// lights for the hour and weather, or the scene light without a rig), times
// the actor's own colour, so a rim is the zone's light grazing the
// silhouette: warm in a daytime town, faint and blue at night, almost none
// in a dark dungeon. A brightness gate fades both out in dim scenes. The
// owned client draws no rim or Phong term on characters at all (its
// characters are fixed-function lit by the same lights; see
// docs/research/equipment-material-classes.md), so the enhancement stays
// subtle.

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
fn vs_rim(in: VertexIn) -> VertexOut {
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

// re868: the rim's strength (was a fixed 0.38 warm white) and the
// highlight's (was 0.10).
const RIM_STRENGTH: f32 = 0.2;
const SPECULAR_STRENGTH: f32 = 0.04;

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    return select(pow((x + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

// mesh.wgsl's rig sum: ambient plus each rig light's Lambert term.
fn rig_light(normal: vec3<f32>) -> vec3<f32> {
    var sum = globals.rig_ambient.rgb;
    for (var i = 0u; i < 4u; i++) {
        sum += globals.rig_colors[i].rgb * max(dot(normal, globals.rig_dirs[i].xyz), 0.0);
    }
    return sum;
}

// A rig value in the target's (linear) units: a display-referred rig's sum is
// an encoded value, clamped at 1 as the mesh shader's lit white texel is.
fn rig_linear(sum: vec3<f32>) -> vec3<f32> {
    if globals.rig_ambient.w > 1.5 {
        return srgb_decode(saturate(sum) * globals.actor_color.rgb);
    }
    return sum * globals.actor_color.rgb;
}

// The light the actor's own lighting puts on a white surface facing `dir`.
fn light_on(dir: vec3<f32>) -> vec3<f32> {
    if globals.rig_ambient.w > 0.5 {
        return rig_linear(rig_light(dir));
    }
    let light = normalize(globals.light_dir.xyz);
    let ambient = globals.light_dir.w;
    return globals.light_color.rgb * globals.actor_color.rgb
        * (ambient + (1.0 - ambient) * max(dot(dir, light), 0.0));
}

// A faint Blinn-Phong sheen from each light, tinted by that light.
fn sheen(n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    if globals.rig_ambient.w > 0.5 {
        var sum = vec3<f32>(0.0);
        for (var i = 0u; i < 4u; i++) {
            let l = globals.rig_dirs[i].xyz;
            if dot(l, l) < 1e-6 {
                continue;
            }
            let dir = normalize(l);
            let h = normalize(v + dir);
            let ndl = dot(n, dir);
            sum += rig_linear(globals.rig_colors[i].rgb) * pow(saturate(dot(n, h)), 24.0) * smoothstep(0.0, 0.2, ndl);
        }
        return sum;
    }
    let light = normalize(globals.light_dir.xyz);
    let h = normalize(v + light);
    return globals.light_color.rgb * globals.actor_color.rgb
        * pow(saturate(dot(n, h)), 24.0) * smoothstep(0.0, 0.2, dot(n, light));
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_rim(in: VertexOut) -> @location(0) vec4<f32> {
    let to_eye = globals.camera_pos.xyz - in.world_pos;
    let v = normalize(to_eye);
    // The visible face's own normal, toward the eye. Decoded meshes are not
    // always consistently wound and smoothed normals can disagree with the
    // posed surface; the vertex normal is used only where it agrees.
    var face = normalize(cross(dpdx(in.world_pos), dpdy(in.world_pos)));
    face = select(face, -face, dot(face, v) < 0.0);
    var n = normalize(in.normal);
    n = select(n, -n, dot(n, face) < 0.0);
    n = select(face, n, dot(n, face) > 0.5);
    let facing = saturate(dot(n, v));
    let rim = pow(1.0 - facing, 4.0);
    // The light grazing the silhouette: what reaches the edge's own normal
    // and what comes from behind the actor (a back-lit edge is brighter).
    let edge = light_on(n);
    let behind = light_on(-v);
    let grazing = 0.5 * edge + 0.5 * behind;
    // Dim scenes (night, dungeons) fade out instead of glowing: nothing below
    // a lit white of 0.03, the full term from 0.35.
    let gate = smoothstep(0.03, 0.35, luminance(max(edge, behind)));
    let dist = length(to_eye);
    let fog_t = saturate((dist - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001));
    let fade = gate * (1.0 - fog_t);
    let colour = grazing * (RIM_STRENGTH * rim * fade) + sheen(n, v) * (SPECULAR_STRENGTH * fade);
    // Alpha 0 with a colour-additive, alpha-keeping blend leaves target alpha.
    return vec4<f32>(colour, 0.0);
}
