// Optional post chain (engine enhancements, off by default): screen-space
// ambient occlusion, screen-space application of the shadow map, bloom with a
// highlight-shoulder tone map, and FXAA. Only built when an option needs it.

struct Post {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    light_dir: vec4<f32>, // xyz toward the light, w = scene ambient
    flags: vec4<f32>,     // x ssao, y shadows, z bloom, w bloom strength (re740)
    size: vec4<f32>,      // width, height, 1/width, 1/height
    shadow: vec4<f32>,    // x map texels, y PCF radius, z normal offset, w depth bias
    extra: vec4<f32>,     // x shadow strength (re887; 1 = the original), y the lit sum's full sun-and-ambient luma (re890), z the surface normals are drawn
    tint_light: vec4<f32>, // natural light: the light's tint (luma 1), w on
    tint_sky: vec4<f32>,   // the sky's fill tint (luma 1), w atmospherics on
    haze: vec4<f32>,       // the haze (fog) colour, w the scene light is display-referred
    look: vec4<f32>,       // x shadowed square's half extent, y sun or moon power for glow and shafts
    // re890: the scene draw's point lights (mesh.wgsl's `points` layout), so
    // a shadow removes only the sun or moon's share, never a lamp's.
    points: vec4<f32>,
    point_positions: array<vec4<f32>, 32>,
    point_colors: array<vec4<f32>, 32>,
};

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var ao: texture_2d<f32>;
@group(0) @binding(4) var bloom: texture_2d<f32>;
@group(0) @binding(5) var shadow_map: texture_depth_2d;
@group(0) @binding(6) var linear_clamp: sampler;
@group(0) @binding(7) var shadow_compare: sampler_comparison;
@group(0) @binding(8) var source: texture_2d<f32>;
@group(0) @binding(9) var normals: texture_2d<f32>;

struct FullScreen {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) index: u32) -> FullScreen {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: FullScreen;
    out.pos = vec4<f32>(p * 2.0 - vec2<f32>(1.0), 0.0, 1.0);
    out.uv = vec2<f32>(p.x, 1.0 - p.y);
    return out;
}

fn depth_size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(depth));
}

fn load_depth(px: vec2<i32>) -> f32 {
    return textureLoad(depth, clamp(px, vec2<i32>(0), depth_size() - vec2<i32>(1)), 0);
}

fn world_at(px: vec2<i32>, d: f32) -> vec3<f32> {
    let uv = (vec2<f32>(px) + vec2<f32>(0.5)) * post.size.zw;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    let w = post.inv_view_proj * ndc;
    return w.xyz / w.w;
}

// Normal from the depth buffer: the smaller of the one-sided differences on
// each axis avoids smearing across silhouettes. Faces the camera.
fn normal_at(px: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    let r = world_at(px + vec2<i32>(1, 0), load_depth(px + vec2<i32>(1, 0)));
    let l = world_at(px - vec2<i32>(1, 0), load_depth(px - vec2<i32>(1, 0)));
    let u = world_at(px + vec2<i32>(0, 1), load_depth(px + vec2<i32>(0, 1)));
    let d = world_at(px - vec2<i32>(0, 1), load_depth(px - vec2<i32>(0, 1)));
    let dx = select(p - l, r - p, length(r - p) < length(p - l));
    let dy = select(p - d, u - p, length(u - p) < length(p - d));
    var n = normalize(cross(dx, dy));
    if dot(n, post.camera_pos.xyz - p) < 0.0 {
        n = -n;
    }
    return n;
}

// The surface's own shading normal where the normals pass drew one (lit
// opaque world geometry), else the depth buffer's.
fn surface_normal(px: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    if post.extra.z > 0.5 {
        let stored = textureLoad(normals, px, 0);
        if stored.a > 0.75 {
            return normalize(stored.xyz * 2.0 - vec3<f32>(1.0));
        }
    }
    return normal_at(px, p);
}

// Whether unlit geometry (the Classic sky dome and its clouds, unlit
// effects) drew this pixel: the normals pass marks it with alpha 0.5. The
// scene light never lit it, so no occlusion, shadow or relight applies.
fn drawn_unlit(px: vec2<i32>) -> bool {
    if post.extra.z > 0.5 {
        let a = textureLoad(normals, px, 0).a;
        return a > 0.25 && a < 0.75;
    }
    return false;
}

fn noise4(px: vec2<i32>) -> f32 {
    // 4x4 ordered pattern; the composite's 4x4 blur averages it out.
    let x = u32(px.x) & 3u;
    let y = u32(px.y) & 3u;
    var bayer = array<f32, 16>(0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
    return (bayer[y * 4u + x] + 0.5) / 16.0;
}

var<private> KERNEL: array<vec3<f32>, 12> = array<vec3<f32>, 12>(
    vec3<f32>(0.53, 0.27, 0.40), vec3<f32>(-0.42, 0.51, 0.31), vec3<f32>(0.11, -0.63, 0.22),
    vec3<f32>(-0.18, -0.24, 0.58), vec3<f32>(0.71, -0.15, 0.36), vec3<f32>(-0.66, -0.31, 0.47),
    vec3<f32>(0.25, 0.79, 0.29), vec3<f32>(-0.09, 0.12, 0.93), vec3<f32>(0.37, -0.36, 0.71),
    vec3<f32>(-0.47, 0.18, 0.12), vec3<f32>(0.08, 0.31, 0.19), vec3<f32>(0.15, -0.12, 0.08),
);

@fragment
fn fs_ssao(in: FullScreen) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.pos.xy);
    let d = load_depth(px);
    if d >= 1.0 || drawn_unlit(px) {
        return vec4<f32>(1.0);
    }
    let p = world_at(px, d);
    let n = surface_normal(px, p);
    let eye_dist = distance(post.camera_pos.xyz, p);
    let radius = clamp(eye_dist * 0.035, 0.35, 2.5);
    // The depth buffer's own step at this pixel (world units): far off it
    // is as large as the occlusion's threshold, and counting it showed as
    // dark specks on distant ground. A gap must clear three steps, and the
    // occlusion fades out where the step nears the radius.
    let quantum = distance(p, world_at(px, d - 1.2e-7));
    let threshold = max(0.02 * radius, 3.0 * quantum);
    let trust = 1.0 - smoothstep(0.03, 0.12, quantum / radius);
    if trust <= 0.0 {
        return vec4<f32>(1.0);
    }
    let angle = noise4(px) * 6.2831853;
    let random = vec3<f32>(cos(angle), sin(angle), 0.37);
    let t = normalize(random - n * dot(random, n));
    let b = cross(n, t);
    var occlusion = 0.0;
    for (var i = 0u; i < 12u; i++) {
        let k = KERNEL[i];
        let s = p + (t * k.x + b * k.y + n * k.z) * radius;
        let clip = post.view_proj * vec4<f32>(s, 1.0);
        if clip.w <= 0.0 {
            continue;
        }
        let ndc = clip.xy / clip.w;
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
            continue;
        }
        let spx = vec2<i32>(uv * post.size.xy);
        let sd = load_depth(spx);
        if sd >= 1.0 {
            continue;
        }
        let scene_dist = distance(post.camera_pos.xyz, world_at(spx, sd));
        let sample_dist = distance(post.camera_pos.xyz, s);
        let gap = sample_dist - scene_dist;
        if gap > threshold {
            occlusion += smoothstep(0.0, 1.0, radius / max(abs(eye_dist - scene_dist), 1e-4));
        }
    }
    let visibility = 1.0 - 0.85 * trust * occlusion / 12.0;
    return vec4<f32>(visibility, visibility, visibility, 1.0);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_bright(in: FullScreen) -> @location(0) vec4<f32> {
    // Half resolution: one bilinear tap is the 2x2 average of the scene.
    let c = textureSampleLevel(source, linear_clamp, in.uv, 0.0).rgb;
    let l = luma(c);
    // re740: knee raised from 0.3..0.8 so only real highlights glow.
    let knee = smoothstep(0.4, 0.9, l);
    return vec4<f32>(c * knee, 1.0);
}

fn blur(uv: vec2<f32>, axis: vec2<f32>) -> vec4<f32> {
    // 9-tap Gaussian folded into 5 bilinear taps, spread over two texels.
    let texel = axis * 2.0 / vec2<f32>(textureDimensions(source));
    var sum = textureSampleLevel(source, linear_clamp, uv, 0.0).rgb * 0.2270270;
    sum += textureSampleLevel(source, linear_clamp, uv + texel * 1.3846154, 0.0).rgb * 0.3162162;
    sum += textureSampleLevel(source, linear_clamp, uv - texel * 1.3846154, 0.0).rgb * 0.3162162;
    sum += textureSampleLevel(source, linear_clamp, uv + texel * 3.2307692, 0.0).rgb * 0.0702703;
    sum += textureSampleLevel(source, linear_clamp, uv - texel * 3.2307692, 0.0).rgb * 0.0702703;
    return vec4<f32>(sum, 1.0);
}

@fragment
fn fs_blur_h(in: FullScreen) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(1.0, 0.0));
}

@fragment
fn fs_blur_v(in: FullScreen) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(0.0, 1.0));
}

// re887: soft shadows. A 16-tap Poisson disc replaces the square grid; the
// disc radius is the PCF radius in texels. Every pixel takes the same disc
// (each tap a bilinear 2x2 comparison), so the penumbra is a smooth ramp:
// a per-pixel rotation of the disc showed as grain over every shadow edge.
var<private> POISSON: array<vec2<f32>, 16> = array<vec2<f32>, 16>(
    vec2<f32>(-0.94201624, -0.39906216), vec2<f32>(0.94558609, -0.76890725),
    vec2<f32>(-0.09418410, -0.92938870), vec2<f32>(0.34495938, 0.29387760),
    vec2<f32>(-0.91588581, 0.45771432), vec2<f32>(-0.81544232, -0.87912464),
    vec2<f32>(-0.38277543, 0.27676845), vec2<f32>(0.97484398, 0.75648379),
    vec2<f32>(0.44323325, -0.97511554), vec2<f32>(0.53742981, -0.47373420),
    vec2<f32>(-0.26496911, -0.41893023), vec2<f32>(0.79197514, 0.19090188),
    vec2<f32>(-0.24188840, 0.99706507), vec2<f32>(-0.81409955, 0.91437590),
    vec2<f32>(0.19984126, 0.78641367), vec2<f32>(0.14383161, -0.14100790),
);

fn shadow_visibility(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let texel_world = post.shadow.z;
    // re887: the receiver's depth changes across the filter disc by its
    // slope to the light (tan of the light angle): a slope-scaled bias over
    // the disc radius keeps lit surfaces free of acne, more so for a low sun.
    let ndl = saturate(dot(n, normalize(post.light_dir.xyz)));
    let slope = min(sqrt(max(1.0 - ndl * ndl, 0.0)) / max(ndl, 0.05), 6.0);
    let disc = max(post.shadow.y, 1.0) * 1.5;
    let bias = post.shadow.w * (1.0 + 0.25 * (disc + 1.0) * slope);
    let offset = p + n * texel_world * 1.5;
    let clip = post.light_view_proj * vec4<f32>(offset, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) || ndc.z >= 1.0 || ndc.z <= 0.0 {
        return 1.0;
    }
    let texel_step = 1.0 / post.shadow.x;
    let radius = disc * texel_step;
    // Low takes every other tap.
    let step = select(1u, 2u, post.shadow.y < 1.5);
    var lit = 0.0;
    var taps = 0.0;
    for (var i = 0u; i < 16u; i += step) {
        let o = POISSON[i] * radius;
        lit += textureSampleCompareLevel(shadow_map, shadow_compare, uv + o, ndc.z - bias);
        taps += 1.0;
    }
    // Fade out toward the edge of the shadowed square.
    let edge = max(abs(ndc.x), abs(ndc.y));
    return mix(lit / taps, 1.0, smoothstep(0.85, 1.0, edge));
}

// re890: mesh.wgsl's point_light term at a reconstructed surface (the same
// law, window, wrap, d^2 floor, gain and soft cap), for the composite's
// shadow: what the lamps add to the pixel's lit sum.
fn point_light(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = u32(post.points.x);
    let wrap = post.points.z;
    for (var i = 0u; i < count; i++) {
        let light = post.point_positions[i];
        let d = light.xyz - world;
        let d2 = dot(d, d);
        let r2 = light.w * light.w;
        if d2 >= r2 {
            continue;
        }
        let l = d / max(sqrt(d2), 1e-4);
        let facing = max(dot(normal, l) * (1.0 - wrap) + wrap, 0.0);
        let window = saturate(1.0 - d2 / r2);
        sum += post.point_colors[i].rgb * (facing * window * window / max(d2, post.points.w));
    }
    let lit = sum * post.points.y;
    let peak = max(lit.r, max(lit.g, lit.b));
    return lit / (1.0 + peak / 1.6);
}

fn tone_map(c: vec3<f32>) -> vec3<f32> {
    // Identity below 0.8; above, a smooth shoulder toward 1.0 (slope 1 at the
    // knee). Applied to the brightest channel so hue is preserved.
    let m = max(max(c.r, c.g), c.b);
    if m <= 0.8 {
        return c;
    }
    let mapped = 0.8 + 0.2 * (1.0 - exp(-(m - 0.8) / 0.2));
    return c * (mapped / m);
}

// The owned weather light composes its lit sum in display (gamma-encoded)
// values; a darkening of that sum is applied there too.
fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), x * 12.92, x <= vec3<f32>(0.0031308));
}
fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    return select(pow((x + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}
// `c` with its light scaled by `factor`, in display values for a
// display-referred scene, else linearly.
fn scale_light(c: vec3<f32>, factor: vec3<f32>) -> vec3<f32> {
    if post.haze.w > 0.5 {
        return srgb_decode(srgb_encode(c) * factor);
    }
    return c * factor;
}

// Henyey-Greenstein, 1 for isotropic scattering.
fn phase_hg(mu: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / pow(max(1.0 + g2 - 2.0 * g * mu, 1e-4), 1.5);
}

// The shadow map's single-tap light visibility at `p` (1 outside it).
fn shadow_lit(p: vec3<f32>) -> f32 {
    let clip = post.light_view_proj * vec4<f32>(p, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) || ndc.z >= 1.0 || ndc.z <= 0.0 {
        return 1.0;
    }
    return textureSampleCompareLevel(shadow_map, shadow_compare, uv, ndc.z - post.shadow.w);
}

// ENGINE atmospherics: haze density at the camera's feet (per world
// unit), its height scale, the light shafts' density, the march length
// beyond the shadowed square and the distance a sky pixel is taken at.
const HAZE_DENSITY: f32 = 0.0004;
const HAZE_HEIGHT: f32 = 24.0;
const HAZE_MAX: f32 = 0.12;
const SHAFT_DENSITY: f32 = 0.00045;
const SKY_DISTANCE: f32 = 400.0;

// Optical depth of the height haze from the camera along `dir` for `dist`.
fn haze_depth(eye_y: f32, dir_y: f32, dist: f32) -> f32 {
    let base = eye_y - 3.0;
    let at_eye = HAZE_DENSITY * exp(-(eye_y - base) / HAZE_HEIGHT);
    let k = dir_y * dist / HAZE_HEIGHT;
    if abs(k) < 1e-3 {
        return at_eye * dist;
    }
    return at_eye * dist * (1.0 - exp(-k)) / k;
}

// ENGINE natural light: the gain on the sky's share of a pixel's light
// and on the sun or moon's (each then tinted by its source).
const NATURAL_SKY: f32 = 0.95;
const NATURAL_SUN: f32 = 1.3;

@fragment
fn fs_composite(in: FullScreen) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.pos.xy);
    let base = textureLoad(scene, px, 0);
    var c = base.rgb;
    let d = load_depth(px);
    let l = normalize(post.light_dir.xyz);
    if d < 1.0 && !drawn_unlit(px) {
        if post.flags.x > 0.5 {
            var sum = 0.0;
            let size = vec2<i32>(textureDimensions(ao)) - vec2<i32>(1);
            for (var y = -2; y < 2; y++) {
                for (var x = -2; x < 2; x++) {
                    sum += textureLoad(ao, clamp(px + vec2<i32>(x, y), vec2<i32>(0), size), 0).r;
                }
            }
            c *= sum / 16.0;
        }
        let shadows = post.flags.y > 0.5;
        let natural = post.tint_light.w > 0.5;
        if shadows || natural {
            let p = world_at(px, d);
            let n = surface_normal(px, p);
            let ndl = max(dot(n, l), 0.0);
            let ambient = clamp(post.light_dir.w, 0.05, 1.0);
            var local = 0.0;
            if post.points.x > 0.5 {
                local = luma(point_light(p, n)) / max(post.extra.y, 1e-3);
            }
            // One relight of the pixel's lit sum, which the scene drew as
            // ambient + (1 - ambient) * n.l (+ the lamps' share, re890, in
            // the same units): the shadow takes away the sun or moon's
            // share only (never the sky's or a lamp's), and the natural
            // light colours each share by its source. Shade is never
            // darkened twice.
            let direct = (1.0 - ambient) * ndl;
            var reach = 1.0;
            if shadows {
                let visibility = shadow_visibility(p, n);
                // re887: shadows fade in as the light clears the horizon.
                let height = smoothstep(0.03, 0.35, l.y);
                reach = 1.0 - saturate(0.9 * post.extra.x * height * (1.0 - visibility));
            }
            var sky = vec3<f32>(1.0);
            var sun = vec3<f32>(1.0);
            if natural {
                let rise = smoothstep(-0.02, 0.25, l.y);
                let k = rise * max(post.extra.x, 0.35);
                // The sky's fill is a little weaker on undersides; what
                // the sun or moon reaches is brighter than the scene's
                // flat light drew it.
                let hemi = 0.94 + 0.06 * n.y;
                sky = mix(vec3<f32>(1.0), post.tint_sky.rgb * (NATURAL_SKY * hemi), k);
                sun = mix(vec3<f32>(1.0), post.tint_light.rgb * NATURAL_SUN, k);
            }
            let relit = sky * ambient + sun * (direct * reach) + vec3<f32>(local);
            c = scale_light(c, relit / (ambient + direct + local));
        }
    }
    if post.tint_sky.w > 0.5 {
        // Atmospherics: height haze in the zone's fog colour (thicker low
        // down and far off), brightened toward the sun or moon, and light
        // shafts through the shadow map.
        let eye = post.camera_pos.xyz;
        let sky = d >= 1.0;
        let far = world_at(px, select(d, 0.9999, sky));
        let along = far - eye;
        let span = max(length(along), 1e-3);
        let dir = along / span;
        let dist = select(span, SKY_DISTANCE, sky);
        let mu = dot(dir, l);
        let power = post.look.y * smoothstep(-0.05, 0.2, l.y);
        let glow = post.tint_light.rgb * power * (0.1 * phase_hg(mu, 0.5) + 0.05);
        if !sky {
            let haze = min(1.0 - exp(-haze_depth(eye.y, dir.y, dist)), HAZE_MAX);
            let colour = post.haze.rgb * (vec3<f32>(1.0) + glow);
            c = mix(c, colour, haze);
        }
        if post.flags.y > 0.5 && power > 0.0 {
            let reach = min(dist, post.look.x * 1.5);
            // Evenly spaced steps, the same for every pixel: a per-pixel
            // jitter showed as a dither pattern across the whole frame.
            let steps = 24u;
            let jitter = 0.5;
            var lit = 0.0;
            for (var i = 0u; i < steps; i++) {
                let t = (f32(i) + jitter) / f32(steps) * reach;
                lit += shadow_lit(eye + dir * t);
            }
            let shaft = (lit / f32(steps)) * reach * SHAFT_DENSITY;
            c += post.tint_light.rgb * power * phase_hg(mu, 0.3) * shaft;
        }
    }
    // re740: the strength is the intensity setting (0 = no bloom, no tone map).
    if post.flags.z > 0.5 && post.flags.w > 0.0 {
        c += textureSampleLevel(bloom, linear_clamp, in.uv, 0.0).rgb * post.flags.w;
        c = tone_map(c);
    }
    return vec4<f32>(c, base.a);
}

fn fxaa_luma(c: vec3<f32>) -> f32 {
    return sqrt(max(luma(c), 0.0));
}

@fragment
fn fs_fxaa(in: FullScreen) -> @location(0) vec4<f32> {
    let inv = post.size.zw;
    let uv = in.uv;
    let center = textureSampleLevel(source, linear_clamp, uv, 0.0);
    let nw = fxaa_luma(textureSampleLevel(source, linear_clamp, uv + vec2<f32>(-1.0, -1.0) * inv, 0.0).rgb);
    let ne = fxaa_luma(textureSampleLevel(source, linear_clamp, uv + vec2<f32>(1.0, -1.0) * inv, 0.0).rgb);
    let sw = fxaa_luma(textureSampleLevel(source, linear_clamp, uv + vec2<f32>(-1.0, 1.0) * inv, 0.0).rgb);
    let se = fxaa_luma(textureSampleLevel(source, linear_clamp, uv + vec2<f32>(1.0, 1.0) * inv, 0.0).rgb);
    let m = fxaa_luma(center.rgb);
    let lo = min(m, min(min(nw, ne), min(sw, se)));
    let hi = max(m, max(max(nw, ne), max(sw, se)));
    if hi - lo < max(0.0312, hi * 0.125) {
        return center;
    }
    var dir = vec2<f32>(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
    let reduce = max((nw + ne + sw + se) * 0.25 * 0.125, 1.0 / 128.0);
    let rcp = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * rcp, vec2<f32>(-8.0), vec2<f32>(8.0)) * inv;
    let a = 0.5 * (textureSampleLevel(source, linear_clamp, uv + dir * (1.0 / 3.0 - 0.5), 0.0).rgb
        + textureSampleLevel(source, linear_clamp, uv + dir * (2.0 / 3.0 - 0.5), 0.0).rgb);
    let b = a * 0.5 + 0.25 * (textureSampleLevel(source, linear_clamp, uv - dir * 0.5, 0.0).rgb
        + textureSampleLevel(source, linear_clamp, uv + dir * 0.5, 0.0).rgb);
    let lb = fxaa_luma(b);
    if lb < lo || lb > hi {
        return vec4<f32>(a, center.a);
    }
    return vec4<f32>(b, center.a);
}
