// Phase 2 static-mesh shader: one directional light + ambient and linear fog
// toward the sky color, matching the Phase-0 cube look. The mesh is already in
// world space for terrain; the model matrix positions actors. Color carries whatever
// the baker chose (terrain height/slope tint today, materials later).

struct Globals {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    fog_range: vec4<f32>, // x = start, y = end
    light_dir: vec4<f32>, // xyz = light direction, w = ambient
    light_color: vec4<f32>,
    surface_tint: vec4<f32>,
    surface_uv: vec4<f32>,
    // Optional per-actor light rig (world-space direction toward each light,
    // RGB colour); rig_ambient.w > 0.5 selects it instead of the sun light.
    rig_dirs: array<vec4<f32>, 4>,
    rig_colors: array<vec4<f32>, 4>,
    rig_ambient: vec4<f32>,
    actor_color: vec4<f32>,
    terrain_config: vec4<f32>, // mode:0 none,1 textured,2 null bypass,3 bump; y normal layer
    terrain_direction: vec4<f32>,
    terrain_direct: vec4<f32>,
    terrain_ambient: vec4<f32>,
    terrain_positions: array<vec4<f32>,4>, // local position, hard range
    terrain_colors: array<vec4<f32>,4>, // raw RGB/128, strength (no alpha)
    depth_remap: vec4<f32>, // z > 0.5: clip.z = x * clip.z + y * clip.w
    shading: vec4<f32>, // x > 0.5: lit surfaces take unit vertex colours (re786); y > 0: zone texel-alpha gain (re864); z > 0: surface materials' strength
    // re887: dynamic point lights. x = count (0: the original shading),
    // y = gain, z = wrap, w = d^2 floor; positions xyz + range w; colours
    // rgb = colour * strength.
    points: vec4<f32>,
    point_positions: array<vec4<f32>, 32>,
    point_colors: array<vec4<f32>, 32>,
    // re917: x = the light cluster table's key this draw's lights were
    // binned under (0: no table, every light is evaluated).
    cluster: vec4<f32>,
    // The optional water shading: x = strength (0: the original shading),
    // y = seconds on the scene's clock.
    water: vec4<f32>,
    water_sky: vec4<f32>, // the sky the water reflects (linear rgb)
    // The environment map stage (renderer::mesh::EnvironmentMap): x > 0.5
    // on, y = the image's encoded layer (bits), z > 0.5 clamp; its colour
    // factor; the world normal to map coordinates matrix.
    environment: vec4<f32>,
    environment_colour: vec4<f32>,
    environment_matrix: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;

// re917: clustered point lights (renderer::light_clusters). 16 x 9 screen
// tiles by 24 exponential view-depth slices; each cluster a bitmask of the
// draw's lights that can reach it. `key.x` names the light list the table
// was built for; a draw whose `globals.cluster.x` differs evaluates all.
const CLUSTER_X: u32 = 16u;
const CLUSTER_Y: u32 = 9u;
const CLUSTER_Z: u32 = 24u;
const CLUSTER_NEAR: f32 = 1.0;
const CLUSTER_SCALE: f32 = 3.8387942;
struct Clusters {
    key: vec4<u32>,
    masks: array<vec4<u32>, 864>,
};
@group(0) @binding(1) var<uniform> clusters: Clusters;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct VertexOut {
    @invariant @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

fn vertex_body(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    let world = globals.model * vec4<f32>(in.position,1.0);
    out.clip_pos = globals.view_proj * world;
    if globals.depth_remap.z > 0.5 {
        out.clip_pos.z = globals.depth_remap.x * out.clip_pos.z + globals.depth_remap.y * out.clip_pos.w;
    }
    out.world_pos = world.xyz;
    out.normal = (globals.model * vec4<f32>(in.normal,0.0)).xyz;
    out.color = in.color;
    return out;
}

// Ambient plus the sum of each rig light's colour times its Lambert term.
fn rig_light(normal: vec3<f32>) -> vec3<f32> {
    var sum = globals.rig_ambient.rgb;
    for (var i = 0u; i < 4u; i++) {
        sum += globals.rig_colors[i].rgb * max(dot(normal, globals.rig_dirs[i].xyz), 0.0);
    }
    return sum;
}

// re887: the owned zone-light law per light (colour * cosine * strength /
// d^2, hard range), with the engine's smooth window toward the range, a d^2
// floor and a little wrap; summed, scaled by the gain and softly capped
// (renderer::lighting::soft_cap). Only called
// while points.x > 0, so a draw without lights keeps its exact shading.
// re917: the lights (bits) a fragment at `world` evaluates: those of its
// cluster when the draw's lights were binned, else all `count`.
fn point_mask(world: vec3<f32>, count: u32) -> u32 {
    let all = select((1u << count) - 1u, 0xffffffffu, count >= 32u);
    let key = u32(globals.cluster.x);
    if key == 0u || key != clusters.key.x {
        return all;
    }
    let clip = globals.view_proj * vec4<f32>(world, 1.0);
    if !(clip.w > 1e-4) {
        return all;
    }
    let ndc = clip.xy / clip.w;
    let x = u32(clamp(floor((ndc.x * 0.5 + 0.5) * f32(CLUSTER_X)), 0.0, f32(CLUSTER_X - 1u)));
    let y = u32(clamp(floor((ndc.y * 0.5 + 0.5) * f32(CLUSTER_Y)), 0.0, f32(CLUSTER_Y - 1u)));
    let z = u32(clamp(floor(log(clip.w / CLUSTER_NEAR) * CLUSTER_SCALE), 0.0, f32(CLUSTER_Z - 1u)));
    let index = (z * CLUSTER_Y + y) * CLUSTER_X + x;
    return clusters.masks[index / 4u][index % 4u] & all;
}

fn point_light(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = u32(globals.points.x);
    let wrap = globals.points.z;
    // Ascending light order, as the plain loop over all lights.
    var mask = point_mask(world, count);
    loop {
        if mask == 0u {
            break;
        }
        let i = firstTrailingBit(mask);
        mask &= mask - 1u;
        let light = globals.point_positions[i];
        let d = light.xyz - world;
        let d2 = dot(d, d);
        let r2 = light.w * light.w;
        if d2 >= r2 {
            continue;
        }
        let l = d / max(sqrt(d2), 1e-4);
        let facing = max(dot(normal, l) * (1.0 - wrap) + wrap, 0.0);
        let window = saturate(1.0 - d2 / r2);
        sum += globals.point_colors[i].rgb * (facing * window * window / max(d2, globals.points.w));
    }
    // A hue-preserving soft cap (1.6) so a surface beside a light keeps the
    // light's colour instead of clipping toward the texture's own hue.
    let lit = sum * globals.points.y;
    let peak = max(lit.r, max(lit.g, lit.b));
    return lit / (1.0 + peak / 1.6);
}
fn has_points() -> bool {
    return globals.points.x > 0.5;
}

// re734: the standard sRGB transfer, both ways. The owned client composes
// colours in display (gamma-encoded) values; a display-referred draw does its
// colour arithmetic on encoded values and decodes the result once, so the
// presented pixel equals the client's product instead of a linear-light one.
fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), x * 12.92, x <= vec3<f32>(0.0031308));
}
fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    return select(pow((x + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}
// re734: a display-referred rig (rig_ambient.w > 1.5, the owned weather
// light): the lit sum is a display value; the vertex stage saturates at 1
// and the stage-0 MODULATE2X doubles it, so the factor on the encoded texel
// is min(vertex colour * sum, 2).
// re786: the vertex colour is the MMB colour byte/128 (0x80 = 1, the unit
// colour): the client's diffuse and ambient material, inside the clamp
// (SPEC-weather-night-lighting-re734 §2.4, §8). Linear rigs multiply it.
fn display_rig() -> bool {
    return globals.rig_ambient.w > 1.5;
}
// ENGINE: the indoor lift (LightRig::lift, carried above 2 in the mode): a
// dark display colour times up to 1 + lift, a full one unchanged, its hue
// kept. The fog is mixed in afterwards, so the distance keeps its colour.
fn rig_lift(lit: vec3<f32>) -> vec3<f32> {
    let lift = globals.rig_ambient.w - 2.0;
    if lift <= 0.0 {
        return lit;
    }
    return lit * ((1.0 + lift) / (1.0 + lift * max(lit.r, max(lit.g, lit.b))));
}
fn rig_shade(texel: vec3<f32>, colour: vec3<f32>, normal: vec3<f32>, dist: f32, world: vec3<f32>) -> vec3<f32> {
    let fog_t = saturate((dist - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001));
    let sum = rig_light(normal);
    // re887: the point lights join the zone's own lit sum, inside the
    // vertex-colour product and its clamp (the baked shading still applies).
    // re890: what they add rolls off softly toward white (soft_add), so
    // strong lamp light on pale stone never clips.
    if display_rig() {
        let enc = srgb_encode(texel);
        var lit = saturate(enc * min(colour * sum, vec3<f32>(2.0)));
        if has_points() {
            let lamp = enc * min(colour * (sum + point_light(world, normal)), vec3<f32>(2.0));
            lit = soft_add(lit, lamp);
        }
        lit = rig_lift(lit);
        return srgb_decode(mix(lit * globals.actor_color.rgb, srgb_encode(globals.fog_color.rgb), fog_t));
    }
    var lit = texel * colour * sum * globals.actor_color.rgb;
    if has_points() {
        lit = soft_add(lit, texel * colour * (sum + point_light(world, normal)) * globals.actor_color.rgb);
    }
    return mix(lit, globals.fog_color.rgb, fog_t);
}
// re890: the lamp-lit colour `lamp` (over the unlit `base`) through a
// hue-preserving shoulder: unchanged while its brightest channel stays at
// or below 0.8, above that compressed smoothly toward 1 (slope 1 at the
// knee, never reaching 1), never below `base`. Strong lamp light on pale
// stone keeps its colour instead of clipping to white.
fn soft_add(base: vec3<f32>, lamp: vec3<f32>) -> vec3<f32> {
    let m = max(lamp.r, max(lamp.g, lamp.b));
    if m <= 0.8 {
        return lamp;
    }
    let mapped = 0.8 + 0.2 * (1.0 - exp(-(m - 0.8) / 0.2));
    return max(base, lamp * (mapped / m));
}
// re786: the vertex colour a lit surface takes; unit when the scene's baked
// shading is off (Settings > Graphics).
fn surface_colour(colour: vec3<f32>) -> vec3<f32> {
    return select(colour, vec3<f32>(1.0), globals.shading.x > 0.5);
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    return vertex_body(in);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let light = normalize(globals.light_dir.xyz);
    let ndl = max(dot(normal, light), 0.0);
    let ambient = globals.light_dir.w;
    var lit = in.color * (ambient + (1.0 - ambient) * ndl);

    let dist = distance(globals.camera_pos.xyz, in.world_pos);
    let fog_t = saturate((dist - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001));
    lit *= globals.light_color.rgb;
    if globals.rig_ambient.w > 0.5 {
        return vec4<f32>(rig_shade(in.color, vec3<f32>(1.0), normal, dist, in.world_pos), 1.0);
    }
    if has_points() {
        lit = soft_add(lit, lit + in.color * point_light(in.world_pos, normal));
    }
    lit = mix(lit * globals.actor_color.rgb, globals.fog_color.rgb, fog_t);

    return vec4<f32>(lit, 1.0);
}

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
struct UvTransforms { layers:array<vec4<f32>,256> };
@group(1) @binding(17) var<uniform> uv_transforms:UvTransforms;
fn sample_image(group:u32,uv:vec2<f32>,layer:i32,dx:vec2<f32>,dy:vec2<f32>) -> vec4<f32> {
    switch group {
    case 0u: { return textureSampleGrad(images0,image_sampler,uv,layer,dx,dy); }
    case 1u: { return textureSampleGrad(images1,image_sampler,uv,layer,dx,dy); }
    case 2u: { return textureSampleGrad(images2,image_sampler,uv,layer,dx,dy); }
    case 3u: { return textureSampleGrad(images3,image_sampler,uv,layer,dx,dy); }
    case 4u: { return textureSampleGrad(images4,image_sampler,uv,layer,dx,dy); }
    case 5u: { return textureSampleGrad(images5,image_sampler,uv,layer,dx,dy); }
    case 6u: { return textureSampleGrad(images6,image_sampler,uv,layer,dx,dy); }
    case 7u: { return textureSampleGrad(images7,image_sampler,uv,layer,dx,dy); }
    case 8u: { return textureSampleGrad(images8,image_sampler,uv,layer,dx,dy); }
    case 9u: { return textureSampleGrad(images9,image_sampler,uv,layer,dx,dy); }
    case 10u: { return textureSampleGrad(images10,image_sampler,uv,layer,dx,dy); }
    case 11u: { return textureSampleGrad(images11,image_sampler,uv,layer,dx,dy); }
    case 12u: { return textureSampleGrad(images12,image_sampler,uv,layer,dx,dy); }
    case 13u: { return textureSampleGrad(images13,image_sampler,uv,layer,dx,dy); }
    case 14u: { return textureSampleGrad(images14,image_sampler,uv,layer,dx,dy); }
    default: { return textureSampleGrad(images15,image_sampler,uv,layer,dx,dy); }
    }
}

// The environment map's colour at a world normal: the camera-space normal
// through the map matrix, repeated or clamped, sampled at the full-size
// level and times the colour factor.
fn has_environment() -> bool {
    return globals.environment.x > 0.5;
}
fn environment_rgb(normal: vec3<f32>) -> vec3<f32> {
    let n = normalize(normal);
    let t = (globals.environment_matrix * vec4<f32>(n, 0.0)).xy;
    var uv = fract(t);
    if globals.environment.z > 0.5 {
        uv = clamp(t, vec2<f32>(0.0), vec2<f32>(1.0));
    }
    let encoded = bitcast<u32>(globals.environment.y);
    let transform = uv_transforms.layers[encoded >> 16u];
    let texel = sample_image((encoded >> 8u) & 255u, uv * transform.xy + transform.zw, i32(encoded & 255u), vec2<f32>(0.0), vec2<f32>(0.0));
    return saturate(texel.rgb * globals.environment_colour.rgb);
}

struct SurfaceIn {
    @location(3) uv: vec2<f32>,
    @location(4) layer: u32,
    @location(5) alpha_cutoff: f32,
    @location(6) opacity: f32,
};
struct SurfaceOut {
    @invariant @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) layer: u32,
    @location(5) @interpolate(flat) alpha_cutoff: f32,
    @location(6) opacity: f32,
    @location(7) terrain_ltan: vec3<f32>,
    @location(8) terrain_direct: vec3<f32>,
    @location(9) terrain_ambient_point: vec3<f32>,
};
fn surface_vertex(in: VertexIn, surface: SurfaceIn) -> SurfaceOut {
    let base = vertex_body(in);
    var out: SurfaceOut;
    out.clip_pos = base.clip_pos;
    out.world_pos = base.world_pos;
    out.normal = base.normal;
    out.color = base.color;
    out.uv = surface.uv + globals.surface_uv.xy;
    out.layer = surface.layer;
    out.alpha_cutoff = surface.alpha_cutoff;
    out.opacity = surface.opacity;
    out.terrain_ltan=vec3<f32>(0.0);
    out.terrain_direct=vec3<f32>(0.0);
    out.terrain_ambient_point=vec3<f32>(0.0);
    return out;
}
@vertex
fn vs_surface(in: VertexIn, surface: SurfaceIn) -> SurfaceOut {
    return surface_vertex(in,surface);
}
struct TerrainIn { @location(7) tangent:vec3<f32> };
@vertex
fn vs_terrain(in:VertexIn,surface:SurfaceIn,terrain:TerrainIn) -> SurfaceOut {
    var out=surface_vertex(in,surface);
    var point=vec3<f32>(0.0);
    // Original local position and normal, evaluated once per source vertex.
    // No nearest-light selection, sampled bump normal or hidden normalization.
    for (var i=0u;i<4u;i++) {
        let light=globals.terrain_positions[i];
        let rgb_strength=globals.terrain_colors[i];
        let delta=light.xyz-in.position;
        let squared=dot(delta,delta);
        let facing=max(dot(in.normal,delta),0.0);
        if squared>0.0 && squared<=light.w*light.w && facing>0.0 && rgb_strength.w>0.0 {
            point+=rgb_strength.rgb*(facing/sqrt(squared))*(rgb_strength.w/squared);
        }
    }
    let direction=globals.terrain_direction.xyz;
    let direct=globals.terrain_direct.rgb*in.color;
    let ambient_point=(globals.terrain_ambient.rgb+point)*in.color;
    if globals.terrain_config.x>2.5 {
        let bitangent=cross(in.normal,terrain.tangent);
        out.terrain_ltan=0.5*vec3<f32>(dot(terrain.tangent,direction),dot(bitangent,direction),dot(in.normal,direction))+vec3<f32>(0.5);
        out.terrain_direct=direct;
        out.terrain_ambient_point=ambient_point;
    } else {
        out.terrain_ambient_point=ambient_point+direct*max(dot(in.normal,direction),0.0);
    }
    return out;
}
fn terrain_sample(encoded:u32,uv_source:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>)->vec4<f32> {
    let transform=uv_transforms.layers[encoded>>16u];
    let native_uv=select(uv_source,fract(uv_source),transform.z>0.0);
    return sample_image((encoded>>8u)&255u,native_uv*transform.xy+transform.zw,i32(encoded&255u),dx*transform.xy,dy*transform.xy);
}
fn shade_terrain(in:SurfaceOut)->vec4<f32> {
    var diffuse=in.terrain_ambient_point;
    var alpha=in.opacity;
    var rgb=diffuse;
    // Null stage0 bypasses both modulation operations and performs no sample.
    if globals.terrain_config.x<1.5 || globals.terrain_config.x>2.5 {
        let dx=dpdx(in.uv);let dy=dpdy(in.uv);
        let base=terrain_sample(in.layer,in.uv,dx,dy);
        if globals.terrain_config.x>2.5 {
            let normal=2.0*terrain_sample(u32(globals.terrain_config.y),in.uv,dx,dy).rgb-vec3<f32>(1.0);
            let ltan=2.0*in.terrain_ltan-vec3<f32>(1.0);
            diffuse+=saturate(dot(normal,ltan))*in.terrain_direct;
        }
        rgb=saturate(2.0*base.rgb*diffuse);
        alpha=saturate(4.0*base.a*in.opacity);
    } else {
        rgb=saturate(diffuse);
        alpha=saturate(in.opacity);
    }
    if in.alpha_cutoff>0.0 && alpha<=in.alpha_cutoff {discard;}
    let dist=distance(globals.camera_pos.xyz,in.world_pos);
    let fog_t=saturate((dist-globals.fog_range.x)/max(globals.fog_range.y-globals.fog_range.x,0.001));
    return vec4<f32>(mix(rgb,globals.fog_color.rgb,fog_t),alpha);
}
// re864: zone MMB coverage. The client's zone stage-0 alpha is MODULATE4X
// (4 x texel x vertex alpha); the gain is 4 x 128/255 and (re867) the
// vertex alpha arrives as `opacity` = A / 0x80, so the product is the
// client's clamp(4 x texel x A/255): a 0x80 texel (BC2 0x88) at a 0x80
// vertex is opaque, a 0x00 vertex clear. Gain 0 = off: texel x opacity.
fn surface_alpha(texel_a: f32, opacity: f32) -> f32 {
    if globals.shading.y > 0.0 {
        return saturate(globals.shading.y * texel_a * opacity);
    }
    return saturate(texel_a * opacity);
}
// Surface materials (engine enhancement, off by default; shading.z is its
// strength). The texture's brightness is read as height: its screen-space
// slope tilts the normal (a bump from the texel's own light and dark
// detail), and pale unsaturated texels (stone, metal) are glossier than
// dark or strongly coloured ones (soil, foliage, skin).
// How far the water's ripples move its texture (texture units per slope).
const WATER_REFRACTION: f32 = 0.12;
const MATERIAL_RELIEF: f32 = 0.09;
// The slope's baseline in pixels.
const MATERIAL_STEP: f32 = 1.5;
struct Material {
    lum_dx: f32,
    lum_dy: f32,
    pos_dx: vec3<f32>,
    pos_dy: vec3<f32>,
};
fn has_materials() -> bool {
    return globals.shading.z > 0.0;
}
// The texture's brightness at `uv_source`, one mip coarser than drawn.
fn material_height(encoded: u32, uv_source: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let transform = uv_transforms.layers[encoded >> 16u];
    let native_uv = select(uv_source, fract(uv_source), transform.z > 0.0);
    let texel = sample_image((encoded >> 8u) & 255u, native_uv * transform.xy + transform.zw, i32(encoded & 255u), 2.0 * dx * transform.xy, 2.0 * dy * transform.xy);
    return dot(texel.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}
fn material_normal(n: vec3<f32>, m: Material) -> vec3<f32> {
    let h = MATERIAL_RELIEF * globals.shading.z;
    let r1 = cross(m.pos_dy, n);
    let r2 = cross(n, m.pos_dx);
    let det = dot(m.pos_dx, r1);
    let grad = sign(det) * (m.lum_dx * h * r1 + m.lum_dy * h * r2);
    let bumped = abs(det) * n - grad;
    let len = length(bumped);
    if !(len > 1e-12) || !(abs(det) > 1e-12) {
        return n;
    }
    // At most about 40 degrees of tilt, so a hard texel edge never turns
    // a face away from its light.
    let b = bumped / len;
    if dot(b, n) < 0.75 {
        return normalize(mix(n, b, 0.5));
    }
    return b;
}
fn material_gloss(texel: vec3<f32>) -> f32 {
    let hi = max(texel.r, max(texel.g, texel.b));
    let lo = min(texel.r, min(texel.g, texel.b));
    let saturation = (hi - lo) / max(hi, 1e-3);
    let l = dot(texel, vec3<f32>(0.2126, 0.7152, 0.0722));
    return (1.0 - smoothstep(0.12, 0.55, saturation)) * smoothstep(0.1, 0.6, l);
}
fn blinn(n: vec3<f32>, l: vec3<f32>, v: vec3<f32>, shininess: f32) -> f32 {
    if dot(l, l) < 1e-6 {
        return 0.0;
    }
    let ln = normalize(l);
    let ndl = dot(n, ln);
    if ndl <= 0.0 {
        return 0.0;
    }
    let h = normalize(ln + v);
    return pow(max(dot(n, h), 0.0), shininess) * smoothstep(0.0, 0.25, ndl);
}
// The highlight the scene's lights put on a surface of `texel` (linear).
fn material_specular(n: vec3<f32>, world: vec3<f32>, texel: vec3<f32>) -> vec3<f32> {
    let v = normalize(globals.camera_pos.xyz - world);
    let gloss = material_gloss(texel);
    let shininess = mix(12.0, 64.0, gloss);
    // Normalised so a tighter highlight is brighter, not just smaller.
    let amount = globals.shading.z * (0.03 + 0.2 * gloss) * (shininess + 8.0) / 32.0;
    var sum = vec3<f32>(0.0);
    if globals.rig_ambient.w > 0.5 {
        for (var i = 0u; i < 4u; i++) {
            let colour = globals.rig_colors[i].rgb;
            if display_rig() {
                sum += srgb_decode(min(colour, vec3<f32>(1.0))) * blinn(n, globals.rig_dirs[i].xyz, v, shininess);
            } else {
                sum += colour * blinn(n, globals.rig_dirs[i].xyz, v, shininess);
            }
        }
    } else {
        sum = globals.light_color.rgb * blinn(n, globals.light_dir.xyz, v, shininess);
    }
    return sum * amount;
}
// Water (engine enhancement, off by default; water.x is its strength, set
// only on a scene's bodies of water). ENGINE-AUTHORED: the owned client
// draws water as a scrolling texture and nothing else. The surface takes
// ripples (a sum of travelling waves over the world's horizontal plane),
// which move the texture a little, tilt the normal, reflect the sky more
// the flatter the view (Fresnel) and glint in the sun, moon and lamps.
fn has_water() -> bool {
    return globals.water.x > 0.0;
}
// Wavelength (world units), heading (radians), speed (units a second) and
// steepness of each wave.
const WATER_WAVES: array<vec4<f32>, 5> = array<vec4<f32>, 5>(
    vec4<f32>(5.3, 2.6, 0.9, 0.025),
    vec4<f32>(2.9, 3.7, 0.7, 0.045),
    vec4<f32>(1.7, 1.9, 0.5, 0.08),
    vec4<f32>(0.9, 0.3, 0.35, 0.07),
    vec4<f32>(0.45, 5.1, 0.25, 0.05),
);
// The ripples' slope at `p` (world x and z); `foot` is a pixel's size on
// the surface, and a wave fades out before it is smaller than a few
// pixels (no shimmer far off).
fn water_slope(p: vec2<f32>, t: f32, foot: f32) -> vec2<f32> {
    var slope = vec2<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        let wave = WATER_WAVES[i];
        let dir = vec2<f32>(cos(wave.y), sin(wave.y));
        let k = 6.2831853 / wave.x;
        // A slow sideways wander so the crests are not ruled lines.
        let wander = 1.3 * sin(dot(vec2<f32>(-dir.y, dir.x), p) * k * 0.37 + f32(i) * 1.7 + t * 0.21);
        let phase = (dot(dir, p) + t * wave.z) * k + wander;
        slope += dir * (cos(phase) * wave.w * saturate(1.0 - 3.0 * foot / wave.x));
    }
    return slope;
}
struct WaterSurface {
    // How level the surface is (0 for a fall), the ripples' slope, the
    // rippled normal.
    level: f32,
    slope: vec2<f32>,
    normal: vec3<f32>,
};
fn water_surface(normal: vec3<f32>, world: vec3<f32>, foot: f32) -> WaterSurface {
    let up = select(normal, -normal, normal.y < 0.0);
    let level = smoothstep(0.5, 0.8, up.y) * globals.water.x;
    let slope = water_slope(world.xz, globals.water.y, foot) * level;
    return WaterSurface(level, slope, normalize(up + vec3<f32>(-slope.x, 0.0, -slope.y)));
}
// The rippled surface over the drawn `shaded` colour and `alpha`: the
// sky's reflection by the view angle, and the lights' glints.
fn water_shade(shaded: vec3<f32>, alpha: f32, water: WaterSurface, world: vec3<f32>, fog_t: f32) -> vec4<f32> {
    let v = normalize(globals.camera_pos.xyz - world);
    let n = water.normal;
    let facing = saturate(dot(n, v));
    let fresnel = min(0.02 + 0.98 * pow(1.0 - facing, 5.0), 0.65) * globals.water.x;
    var r = reflect(-v, n);
    r.y = abs(r.y);
    // The horizon is the zone's haze, the zenith its sky.
    let sky = mix(globals.fog_color.rgb, globals.water_sky.rgb, pow(saturate(r.y), 0.6));
    // A little under the sky itself: banks and trees stand in it too.
    let reflection = mix(sky * 0.85, globals.fog_color.rgb, fog_t);
    var glint = vec3<f32>(0.0);
    if globals.rig_ambient.w > 0.5 {
        for (var i = 0u; i < 4u; i++) {
            var colour = globals.rig_colors[i].rgb;
            if display_rig() {
                colour = srgb_decode(min(colour, vec3<f32>(1.0)));
            }
            glint += colour * blinn(n, globals.rig_dirs[i].xyz, v, 180.0);
        }
    } else {
        glint = globals.light_color.rgb * blinn(n, globals.light_dir.xyz, v, 180.0);
    }
    if has_points() {
        glint += point_light(world, n) * 0.25;
    }
    let rgb = mix(shaded, reflection, fresnel) + glint * (0.7 * water.level * (1.0 - fog_t));
    return vec4<f32>(rgb, alpha + (1.0 - alpha) * fresnel * 0.9);
}
fn shade_surface(in: SurfaceOut) -> vec4<f32> {
    if globals.terrain_config.x>0.5 {return shade_terrain(in);}
    let transform=uv_transforms.layers[in.layer>>16u];
    let world_dx=dpdx(in.world_pos);
    let world_dy=dpdy(in.world_pos);
    let uv_dx=dpdx(in.uv);
    let uv_dy=dpdy(in.uv);
    var water=WaterSurface(0.0,vec2<f32>(0.0),vec3<f32>(0.0,1.0,0.0));
    var source_uv=in.uv;
    if has_water() {
        water=water_surface(normalize(in.normal),in.world_pos,max(length(world_dx),length(world_dy)));
        // The ripples move the drawn texture a little.
        source_uv+=water.slope*WATER_REFRACTION;
    }
    let native_uv=select(source_uv,fract(source_uv),transform.z>0.0);
    let uv=native_uv*transform.xy+transform.zw;
    let texel=sample_image((in.layer>>8u)&255u,uv,i32(in.layer&255u),uv_dx*transform.xy,uv_dy*transform.xy);
    // The materials' slopes (only while materials are on): the texture's
    // brightness one mip coarser, here and a pixel and a half along each
    // screen axis. The drawn texel's own screen derivative is a 2x2-block
    // difference of full-detail texels, which showed as grain.
    var material = Material(0.0, 0.0, world_dx, world_dy);
    if has_materials() {
        let here = material_height(in.layer, in.uv, uv_dx, uv_dy);
        material.lum_dx = (material_height(in.layer, in.uv + MATERIAL_STEP * uv_dx, uv_dx, uv_dy) - here) / MATERIAL_STEP;
        material.lum_dy = (material_height(in.layer, in.uv + MATERIAL_STEP * uv_dy, uv_dx, uv_dy) - here) / MATERIAL_STEP;
    }
    // The native particle-to-MMB adapter uses distinct staged gains/clamps;
    // a white texture is not its genuinely untextured branch. This opt-in
    // path is certified for specific unlit source fixtures; bit28 is
    // selected explicitly and does not use texture alpha.
    // re734: a display-referred particle draw (surface_uv.w > 0.5, owned
    // weather) combines encoded texels and decodes its result once.
    let display = globals.surface_uv.w > 0.5;
    if globals.surface_uv.z > 0.5 {
        var rgb: vec3<f32>;
        var alpha: f32;
        var texel = texel;
        if display {
            texel = vec4<f32>(srgb_encode(texel.rgb), texel.a);
        }
        if globals.surface_uv.z < 1.5 || (globals.surface_uv.z > 3.5 && globals.surface_uv.z < 4.5) {
            let stage0_rgb = saturate(texel.rgb * globals.surface_tint.rgb);
            let stage0_alpha = saturate(2.0 * texel.a * globals.surface_tint.a);
            rgb = saturate(4.0 * stage0_rgb * in.color);
            alpha = saturate(4.0 * stage0_alpha * in.opacity);
        } else if globals.surface_uv.z < 2.5 || globals.surface_uv.z > 4.5 {
            rgb = saturate(2.0 * in.color * globals.surface_tint.rgb);
            alpha = saturate(4.0 * in.opacity * globals.surface_tint.a);
        } else {
            let stage0_rgb = saturate(texel.rgb * in.color);
            rgb = saturate(4.0 * stage0_rgb * globals.surface_tint.rgb);
            alpha = saturate(4.0 * in.opacity * globals.surface_tint.a);
        }
        if globals.surface_uv.z < 2.5 && alpha <= in.alpha_cutoff { discard; }
        let dist = distance(globals.camera_pos.xyz, in.world_pos);
        let fog_t = saturate((dist - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001));
        if display {
            return vec4<f32>(srgb_decode(mix(rgb, srgb_encode(globals.fog_color.rgb), fog_t)), alpha);
        }
        return vec4<f32>(mix(rgb, globals.fog_color.rgb, fog_t), alpha);
    }
    if display && globals.rig_ambient.w < 0.5 {
        // An unlit display-referred sprite: texel times its colour factors.
        if texel.a < in.alpha_cutoff { discard; }
        let dist = distance(globals.camera_pos.xyz, in.world_pos);
        let fog_t = saturate((dist - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001));
        let rgb = saturate(srgb_encode(texel.rgb) * in.color * globals.surface_tint.rgb * globals.actor_color.rgb);
        return vec4<f32>(srgb_decode(mix(rgb, srgb_encode(globals.fog_color.rgb), fog_t)), surface_alpha(texel.a, in.opacity) * globals.surface_tint.a);
    }
    // Explicit development cutout policy; retail blend/material flags are pending.
    if texel.a < in.alpha_cutoff { discard; }
    var normal = normalize(in.normal);
    if has_materials() {
        normal = material_normal(normal, material);
    }
    let ndl = max(dot(normal, normalize(globals.light_dir.xyz)), 0.0);
    let colour = surface_colour(in.color);
    var lit = texel.rgb * colour * globals.surface_tint.rgb * (globals.light_dir.w + (1.0 - globals.light_dir.w) * ndl);
    let dist = distance(globals.camera_pos.xyz, in.world_pos);
    let fog_t = saturate((dist - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001));
    lit *= globals.light_color.rgb;
    if globals.rig_ambient.w > 0.5 {
        var shaded = rig_shade(texel.rgb * globals.surface_tint.rgb, colour, normal, dist, in.world_pos);
        if has_materials() {
            shaded += material_specular(normal, in.world_pos, texel.rgb) * (1.0 - fog_t);
        }
        if has_water() {
            return water_shade(shaded, surface_alpha(texel.a, in.opacity) * globals.surface_tint.a, water, in.world_pos, fog_t);
        }
        return vec4<f32>(shaded, surface_alpha(texel.a, in.opacity) * globals.surface_tint.a);
    }
    if has_points() {
        lit = soft_add(lit, lit + texel.rgb * colour * globals.surface_tint.rgb * point_light(in.world_pos, normal));
    }
    if has_environment() {
        // The map adds its colour scaled by the surface's alpha.
        lit += surface_alpha(texel.a, in.opacity) * globals.surface_tint.a * environment_rgb(in.normal);
    }
    var out = mix(lit * globals.actor_color.rgb, globals.fog_color.rgb, fog_t);
    if has_materials() {
        out += material_specular(normal, in.world_pos, texel.rgb) * (1.0 - fog_t);
    }
    if has_water() {
        return water_shade(out, surface_alpha(texel.a, in.opacity) * globals.surface_tint.a, water, in.world_pos, fog_t);
    }
    return vec4<f32>(out, surface_alpha(texel.a, in.opacity) * globals.surface_tint.a);
}
@fragment
fn fs_terrain(in:SurfaceOut)->@location(0) vec4<f32> {
    return shade_terrain(in);
}
@fragment
fn fs_surface(in: SurfaceOut) -> @location(0) vec4<f32> {
    let shaded = shade_surface(in);
    return vec4<f32>(shaded.rgb, 1.0);
}
@fragment
fn fs_surface_blend(in: SurfaceOut) -> @location(0) vec4<f32> {
    let shaded = shade_surface(in);
    // Premultiply before the normalized target's source-color clamp, so
    // overbright RGB at fractional opacity keeps its intended contribution.
    return vec4<f32>(shaded.rgb * shaded.a, shaded.a);
}
