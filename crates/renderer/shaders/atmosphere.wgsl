// Modern sky and weather (re725): engine-authored, not reverse engineered.
// Built only while a scene renderer has an `Atmosphere`; otherwise none of
// this runs and the renderer takes its original passes.
//
// Passes:
//  fs_clouds  low-resolution sky: single-scattering atmosphere plus
//             raymarched volumetric clouds, blended with the reprojected
//             previous frame (temporal accumulation of jittered samples).
//  fs_sky     full resolution, before the scene: upsampled sky, sun and
//             moon discs, stars, lightning bolt, exposure.
//  fs_weather after the scene: cloud shadows, wet surfaces with rain
//             ripples, lightning flash and weather fog, blended over the
//             scene (out = src.rgb + dst * src.a).
//  vs_precip / fs_precip  rain streaks, snow flakes, dust and splashes as
//             procedural instanced quads, soft depth tested against the
//             scene depth.

struct Atmos {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    inv_rot_vp: mat4x4<f32>,
    prev_rot_vp: mat4x4<f32>,
    camera: vec4<f32>,    // xyz eye, w animation time (s)
    sun: vec4<f32>,       // xyz toward the sun, w daylight 0..1
    moon: vec4<f32>,      // xyz toward the moon, w moon light 0..1
    sun_color: vec4<f32>, // rgb sun radiance after the atmosphere, w night 0..1
    ambient: vec4<f32>,   // rgb sky ambient for clouds, w exposure
    clouds: vec4<f32>,    // x coverage, y darkness, z history weight, w quality 0/1/2
    wind: vec4<f32>,      // xy cloud offset (world xz), zw wind velocity xz (units/s)
    weather: vec4<f32>,   // x rain, y snow, z wetness, w fog
    weather2: vec4<f32>,  // x flash, y dust, z overcast, w flags (1 sky, 2 weather)
    fog_color: vec4<f32>, // rgb weather fog / haze colour, w fog density scale
    size: vec4<f32>,      // full width, height, 1/width, 1/height
    lowres: vec4<f32>,    // low-res width, height, primary steps, light steps
    frame: vec4<f32>,     // x frame index, y bolt seed, z bolt azimuth, w bolt strength
    counts: vec4<f32>,    // x rain, y snow, z splash, w dust instances
};

@group(0) @binding(0) var<uniform> a: Atmos;
@group(0) @binding(1) var noise: texture_3d<f32>;
@group(0) @binding(2) var history: texture_2d<f32>;
@group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var lowres: texture_2d<f32>;
@group(0) @binding(5) var repeat_linear: sampler;
@group(0) @binding(6) var clamp_linear: sampler;

const PI: f32 = 3.14159265;
const CLOUD_BASE: f32 = 1500.0;
const CLOUD_TOP: f32 = 2900.0;
const CLOUD_SCALE: f32 = 5200.0;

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

// ---------------------------------------------------------------- helpers

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}
fn rand(i: u32, k: u32) -> f32 {
    return f32(pcg(i * 1664525u + k * 1013904223u + 12345u)) * (1.0 / 4294967295.0);
}
fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
fn hash13(p: vec3<f32>) -> f32 {
    var p3 = fract(p * 0.1031);
    p3 += dot(p3, p3.zyx + 31.32);
    return fract((p3.x + p3.y) * p3.z);
}
// Interleaved gradient noise: a cheap per-pixel jitter that averages well
// over the accumulated frames.
fn ign(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}
fn remap(v: f32, l0: f32, h0: f32, l1: f32, h1: f32) -> f32 {
    return l1 + (v - l0) * (h1 - l1) / max(h0 - l0, 1e-4);
}
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}
fn hg(mu: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * mu, 1e-4), 1.5));
}
fn ray_dir(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    let p = a.inv_rot_vp * ndc;
    return normalize(p.xyz / p.w);
}
fn has_sky() -> bool {
    return (u32(a.weather2.w) & 1u) != 0u;
}
fn has_weather() -> bool {
    return (u32(a.weather2.w) & 2u) != 0u;
}

// ------------------------------------------------------------ atmosphere

const R_PLANET: f32 = 6360.0;
const R_ATMOS: f32 = 6420.0;
const BETA_R: vec3<f32> = vec3<f32>(5.8e-3, 13.5e-3, 33.1e-3);
const BETA_M: f32 = 5e-3;
const H_R: f32 = 8.0;
const H_M: f32 = 1.2;

fn sphere_far(o: vec3<f32>, d: vec3<f32>, r: f32) -> f32 {
    let b = dot(o, d);
    let c = dot(o, o) - r * r;
    let h = b * b - c;
    if h < 0.0 {
        return -1.0;
    }
    return -b + sqrt(h);
}

fn light_depth(p: vec3<f32>, l: vec3<f32>) -> vec2<f32> {
    let t = sphere_far(p, l, R_ATMOS);
    let dt = t / 4.0;
    var od = vec2<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let q = p + l * dt * (f32(i) + 0.5);
        let h = length(q) - R_PLANET;
        if h < 0.0 {
            return vec2<f32>(1e6);
        }
        od += exp(-vec2<f32>(h / H_R, h / H_M)) * dt;
    }
    return od;
}

// Single scattering of light from direction `l` with radiance `power` along
// view direction `d` from a viewer 0.3 km above the ground.
fn scatter(d_in: vec3<f32>, l: vec3<f32>, power: f32) -> vec3<f32> {
    let d = normalize(vec3<f32>(d_in.x, max(d_in.y, 0.0) + 0.002, d_in.z));
    let o = vec3<f32>(0.0, R_PLANET + 0.3, 0.0);
    let steps = 12;
    let t = sphere_far(o, d, R_ATMOS);
    let dt = t / f32(steps);
    var odv = vec2<f32>(0.0);
    var sr = vec3<f32>(0.0);
    var sm = vec3<f32>(0.0);
    for (var i = 0; i < steps; i++) {
        let p = o + d * dt * (f32(i) + 0.5);
        let h = length(p) - R_PLANET;
        let dens = exp(-vec2<f32>(h / H_R, h / H_M)) * dt;
        odv += dens;
        let odl = light_depth(p, l);
        let tau = BETA_R * (odv.x + odl.x) + vec3<f32>(BETA_M * 1.1 * (odv.y + odl.y));
        let att = exp(-tau);
        sr += dens.x * att;
        sm += dens.y * att;
    }
    let mu = dot(d, l);
    let pr = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
    let g = 0.76;
    let pm = 3.0 / (8.0 * PI) * ((1.0 - g * g) * (1.0 + mu * mu))
        / ((2.0 + g * g) * pow(max(1.0 + g * g - 2.0 * g * mu, 1e-4), 1.5));
    return power * (sr * BETA_R * pr + sm * BETA_M * pm);
}

fn sky_radiance(d_in: vec3<f32>) -> vec3<f32> {
    // Below the horizon (seen past the scene's far plane) the haze of the
    // horizon darkens toward the ground; the very horizon is lifted a
    // little so its long path does not band.
    let below = smoothstep(0.0, -0.2, d_in.y);
    let d = normalize(vec3<f32>(d_in.x, max(d_in.y, 0.0) * 0.96 + 0.035, d_in.z));
    var c = scatter(d, normalize(a.sun.xyz), 20.0);
    if a.moon.w > 0.0 {
        c += scatter(d, normalize(a.moon.xyz), 20.0 * 0.025 * a.moon.w);
    }
    // Night floor so the sky never goes fully black.
    c += vec3<f32>(0.0025, 0.0035, 0.0075) * a.sun_color.w;
    // Overcast greys and dims the sky under the cloud deck.
    let overcast = a.weather2.z;
    let grey = vec3<f32>(luma(c)) * vec3<f32>(0.95, 0.97, 1.0);
    c = mix(c, grey * (0.8 - 0.45 * a.clouds.y), overcast);
    return c * (1.0 - 0.55 * below);
}

// --------------------------------------------------------------- clouds

fn cloud_density(p: vec3<f32>, detail: bool) -> f32 {
    let h = (p.y - CLOUD_BASE) / (CLOUD_TOP - CLOUD_BASE);
    if h < 0.0 || h > 1.0 {
        return 0.0;
    }
    let cov = a.clouds.x;
    let uvw = vec3<f32>(p.x + a.wind.x, p.y * 1.3, p.z + a.wind.y) / CLOUD_SCALE;
    let n = textureSampleLevel(noise, repeat_linear, uvw, 0.0);
    let fbm = n.g * 0.625 + n.b * 0.25 + n.a * 0.125;
    var shape = remap(n.r, fbm - 1.0, 1.0, 0.0, 1.0);
    // Cumulus: rounded base, tapering top; overcast: flatter and fuller.
    let bottom = smoothstep(0.0, 0.08 + 0.1 * (1.0 - cov), h);
    let top = 1.0 - smoothstep(mix(0.35, 0.8, cov), 1.0, h);
    shape *= bottom * top;
    // Cover sets the density threshold over the shape: a few small
    // cumulus when clear, a full deck when overcast.
    var dn = remap(shape, 0.66 - 0.36 * cov, 1.0, 0.0, 1.0);
    if detail && dn > 0.0 {
        // Erode the edges with high-frequency Worley detail; thick cores
        // keep their density.
        let m = textureSampleLevel(noise, repeat_linear, uvw * 4.7 + vec3<f32>(0.0, a.camera.w * 0.0015, 0.0), 0.0);
        let df = m.g * 0.625 + m.b * 0.25 + m.a * 0.125;
        dn -= (1.0 - dn) * df * 0.3 * (1.0 - 0.5 * h);
    }
    return clamp(dn * (0.6 + 0.6 * cov), 0.0, 1.0);
}

fn march_clouds(d: vec3<f32>, jitter: f32) -> vec4<f32> {
    if d.y < 0.01 || a.clouds.x <= 0.0 {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let eye = a.camera.xyz;
    var t0 = max((CLOUD_BASE - eye.y) / d.y, 0.0);
    var t1 = (CLOUD_TOP - eye.y) / d.y;
    if t1 <= t0 || t0 > 80000.0 {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    t1 = min(t1, t0 + 9000.0);
    let steps = i32(a.lowres.z);
    let light_steps = i32(a.lowres.w);
    let dt = (t1 - t0) / f32(steps);
    let l = normalize(select(a.moon.xyz, a.sun.xyz, a.sun.y > -0.05));
    let light = select(vec3<f32>(0.6, 0.65, 0.8) * a.moon.w, a.sun_color.rgb, a.sun.y > -0.05);
    let mu = dot(d, l);
    let phase = mix(hg(mu, 0.65), hg(mu, -0.25), 0.35) * 4.0 * PI;
    let dark = a.clouds.y;
    let sigma_scale = 0.035 * (1.0 + 1.5 * dark);
    let albedo = mix(0.95, 0.2, dark);
    let flash = a.weather2.x;
    var T = 1.0;
    var L = vec3<f32>(0.0);
    let detail = a.clouds.w > 0.5;
    for (var i = 0; i < steps; i++) {
        let p = eye + d * (t0 + dt * (f32(i) + jitter));
        let dn = cloud_density(p, detail);
        if dn > 0.002 {
            var od = 0.0;
            var step = 90.0;
            var q = p;
            for (var j = 0; j < light_steps; j++) {
                q += l * step;
                od += cloud_density(q, false) * step;
                step *= 1.6;
            }
            // Multiple scattering, approximated by octaves of ever weaker
            // extinction (bright interiors instead of black cores), and a
            // powder term darkening the sun-facing edges' interior.
            let ods = od * sigma_scale;
            let ms = 0.7 * exp(-ods) + 0.3 * exp(-ods * 0.08);
            let powder = 1.0 - 0.6 * exp(-dn * 6.0);
            let h = (p.y - CLOUD_BASE) / (CLOUD_TOP - CLOUD_BASE);
            // Sky light, greyed (it reaches the cloud from all around), plus
            // the sunlight diffused through the deck that lights overcast.
            let ambient = mix(a.ambient.rgb, vec3<f32>(luma(a.ambient.rgb)), 0.6) * (0.6 + 0.9 * h)
                + light * 0.018 * (0.5 + 0.5 * h) * (1.0 - 0.5 * dark);
            let S = albedo * (light * ms * powder * mix(1.0, phase, 0.6) * 0.045 + ambient)
                + vec3<f32>(0.75, 0.8, 1.0) * flash * 3.0 * (1.0 - 0.6 * h);
            let sigma = dn * sigma_scale;
            let Tr = exp(-sigma * dt);
            L += T * S * (1.0 - Tr);
            T *= Tr;
            if T < 0.01 {
                break;
            }
        }
    }
    // Distant clouds fade into the sky toward the horizon.
    let fade = exp(-t0 / 30000.0);
    return vec4<f32>(L * fade, mix(1.0, T, fade));
}

@fragment
fn fs_clouds(in: FullScreen) -> @location(0) vec4<f32> {
    let d = ray_dir(in.uv);
    let jitter = fract(ign(in.pos.xy + vec2<f32>(a.frame.x * 5.588, a.frame.x * 3.17)));
    let sky = sky_radiance(d);
    let cl = march_clouds(d, jitter);
    let current = vec4<f32>(sky * cl.a + cl.rgb, cl.a);
    // Reproject: the same direction in the previous frame's camera.
    let prev = a.prev_rot_vp * vec4<f32>(d, 0.0);
    var weight = a.clouds.z;
    if prev.w <= 0.0 {
        weight = 0.0;
    }
    let ndc = prev.xy / max(prev.w, 1e-5);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        weight = 0.0;
    }
    let old = textureSampleLevel(history, clamp_linear, uv, 0.0);
    return mix(current, old, weight);
}

// ------------------------------------------------------------- full sky

fn bolt(d: vec3<f32>) -> f32 {
    let strength = a.frame.w;
    if strength <= 0.0 || d.y < 0.0 {
        return 0.0;
    }
    let az = atan2(d.z, d.x);
    let el = asin(clamp(d.y, -1.0, 1.0));
    let top = 0.55;
    if el > top {
        return 0.0;
    }
    // A jagged polyline from the cloud base toward the horizon.
    let s = a.frame.y;
    let k = el / top;
    var x = a.frame.z;
    x += (hash12(vec2<f32>(floor(k * 7.0), s)) - 0.5) * 0.05;
    x += (hash12(vec2<f32>(floor(k * 23.0), s + 3.0)) - 0.5) * 0.015;
    var dist = abs(az - x);
    dist = min(dist, 2.0 * PI - dist);
    let core = smoothstep(0.0025, 0.0, dist);
    let glow = smoothstep(0.03, 0.0, dist) * 0.25;
    return (core + glow) * strength;
}

@fragment
fn fs_sky(in: FullScreen) -> @location(0) vec4<f32> {
    let d = ray_dir(in.uv);
    let lr = textureSampleLevel(lowres, clamp_linear, in.uv, 0.0);
    var c = lr.rgb;
    // The discs and stars show only through thin cloud.
    let clear = smoothstep(0.35, 1.0, lr.a);
    let sun = normalize(a.sun.xyz);
    let horizon = smoothstep(-0.02, 0.02, d.y);
    let mu = dot(d, sun);
    let disc = smoothstep(0.99993, 0.99997, mu);
    c += a.sun_color.rgb * 60.0 * disc * clear * horizon;
    c += a.sun_color.rgb * 0.06 * pow(max(mu, 0.0), 400.0) * clear * horizon;
    let moon = normalize(a.moon.xyz);
    let mm = dot(d, moon);
    let mdisc = smoothstep(0.99985, 0.9999, mm);
    c += vec3<f32>(0.75, 0.78, 0.85) * 0.35 * mdisc * clear * horizon * a.moon.w;
    // Stars at night.
    let night = a.sun_color.w;
    if night > 0.0 && d.y > 0.0 {
        let g = floor(d * 420.0);
        let h = hash13(g);
        if h > 0.9965 {
            let tw = 0.6 + 0.4 * sin(a.camera.w * (2.0 + h * 5.0) + h * 40.0);
            c += vec3<f32>(0.9, 0.92, 1.0) * ((h - 0.9965) / 0.0035) * 0.05 * tw * night * clear * clear;
        }
    }
    c += vec3<f32>(0.8, 0.85, 1.0) * bolt(d) * 3.0;
    let exposure = a.ambient.w;
    c = vec3<f32>(1.0) - exp(-max(c, vec3<f32>(0.0)) * exposure);
    return vec4<f32>(c, 1.0);
}

// ----------------------------------------------------- scene weather pass

fn depth_size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(depth));
}
fn load_depth(px: vec2<i32>) -> f32 {
    return textureLoad(depth, clamp(px, vec2<i32>(0), depth_size() - vec2<i32>(1)), 0);
}
fn world_at(px: vec2<i32>, d: f32) -> vec3<f32> {
    let uv = (vec2<f32>(px) + vec2<f32>(0.5)) * a.size.zw;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    let w = a.inv_view_proj * ndc;
    return w.xyz / w.w;
}
fn normal_at(px: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    let r = world_at(px + vec2<i32>(1, 0), load_depth(px + vec2<i32>(1, 0)));
    let l = world_at(px - vec2<i32>(1, 0), load_depth(px - vec2<i32>(1, 0)));
    let u = world_at(px + vec2<i32>(0, 1), load_depth(px + vec2<i32>(0, 1)));
    let dn = world_at(px - vec2<i32>(0, 1), load_depth(px - vec2<i32>(0, 1)));
    let dx = select(p - l, r - p, length(r - p) < length(p - l));
    let dy = select(p - dn, u - p, length(u - p) < length(p - dn));
    var n = normalize(cross(dx, dy));
    if dot(n, a.camera.xyz - p) < 0.0 {
        n = -n;
    }
    return n;
}
fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash12(i), hash12(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash12(i + vec2<f32>(0.0, 1.0)), hash12(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

// Animated rain ripples on a horizontal surface: rings expanding from
// random points in a world-space grid. Returns a slope (xz) perturbation.
fn ripples(xz: vec2<f32>, t: f32, amount: f32) -> vec2<f32> {
    var slope = vec2<f32>(0.0);
    let cell = 0.7;
    let base = floor(xz / cell);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = base + vec2<f32>(f32(x), f32(y));
            let h = hash12(c * 1.37 + 0.11);
            let center = (c + vec2<f32>(hash12(c + 5.3), hash12(c + 9.1))) * cell;
            let period = 0.9 + 0.6 * h;
            let age = fract(t / period + h);
            let r = age * 0.55;
            let v = xz - center;
            let dist = length(v);
            let ring = exp(-pow((dist - r) * 28.0, 2.0)) * (1.0 - age) * step(h, amount + 0.15);
            slope += (v / max(dist, 1e-3)) * ring * sin((dist - r) * 60.0);
        }
    }
    return slope * 0.6;
}

fn cloud_shadow(p: vec3<f32>) -> f32 {
    let l = normalize(a.sun.xyz);
    if l.y < 0.05 {
        return 0.0;
    }
    let t = (CLOUD_BASE + 500.0 - p.y) / l.y;
    let q = p + l * t;
    let dn = cloud_density(q, false);
    return clamp(dn * 3.0, 0.0, 1.0);
}

@fragment
fn fs_weather(in: FullScreen) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.pos.xy);
    let d = load_depth(px);
    let flash = a.weather2.x;
    let flash_color = vec3<f32>(0.8, 0.85, 1.0) * flash;
    let fog_scale = a.fog_color.w;
    if d >= 1.0 {
        if !has_weather() {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        // Behind the classic sky: overcast and rain haze, plus the flash.
        var haze = clamp(a.weather2.z * 0.55 + a.weather.x * 0.25 + a.weather.w * 0.5 + a.weather2.y * 0.4, 0.0, 0.85);
        if has_sky() {
            haze *= 0.35;
        }
        return vec4<f32>(a.fog_color.rgb * haze + flash_color * 0.12, 1.0 - haze);
    }
    let p = world_at(px, d);
    let eye = a.camera.xyz;
    let to_eye = eye - p;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    var mult = 1.0;
    var add = vec3<f32>(0.0);
    var n = vec3<f32>(0.0, 1.0, 0.0);
    let near = dist < 220.0;
    if near {
        n = normal_at(px, p);
    }
    if has_sky() && a.sun.w > 0.05 {
        let s = cloud_shadow(p);
        mult *= mix(1.0, 0.62, s * a.sun.w * (1.0 - 0.6 * a.weather2.z));
    }
    if has_weather() {
        let wet = a.weather.z;
        if wet > 0.0 && near {
            let up = smoothstep(0.55, 0.9, n.y);
            let fade = 1.0 - smoothstep(120.0, 220.0, dist);
            let puddle = smoothstep(0.55, 0.75, value_noise(p.xz * 0.12) * 0.7 + value_noise(p.xz * 0.5) * 0.3);
            let w = wet * fade;
            // Wet surfaces darken; puddles darken less but reflect more.
            mult *= 1.0 - w * (0.28 * (0.4 + 0.6 * up) + 0.1 * puddle * up);
            var nn = n;
            if a.weather.x > 0.0 && up > 0.0 {
                let s = ripples(p.xz, a.camera.w, a.weather.x) * up * (1.0 - smoothstep(25.0, 60.0, dist));
                nn = normalize(n + vec3<f32>(s.x, 0.0, s.y));
            }
            let r = reflect(-v, nn);
            let fres = 0.02 + 0.98 * pow(1.0 - max(dot(nn, v), 0.0), 5.0);
            let sky_ref = mix(a.fog_color.rgb, a.ambient.rgb * 1.8, clamp(r.y, 0.0, 1.0));
            let sun = normalize(a.sun.xyz);
            let spec = pow(max(dot(r, sun), 0.0), 180.0) * a.sun.w * (1.0 - a.weather2.z * 0.8);
            add += (sky_ref * fres * (0.35 + 0.65 * puddle) + vec3<f32>(spec * 1.5)) * w * up;
        }
        add += flash_color * 0.3 * (0.35 + 0.65 * max(n.y, 0.0));
    }
    // Exponential distance fog with a height falloff; Modern weather sets
    // its density, Modern sky alone adds a light aerial haze.
    let height = exp(-max(p.y - eye.y + 40.0, 0.0) * 0.004);
    let density = fog_scale * (0.0002 + 0.0025 * a.weather.w + 0.0008 * a.weather.x + 0.0015 * a.weather2.y + 0.0008 * a.weather.y);
    let f = clamp((1.0 - exp(-dist * density)) * mix(0.6, 1.0, height), 0.0, 0.92);
    return vec4<f32>(add * (1.0 - f) + a.fog_color.rgb * f, mult * (1.0 - f));
}

// ------------------------------------------------------- precipitation

struct Particle {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
};

fn wrap_box(o: vec3<f32>, size: vec3<f32>) -> vec3<f32> {
    let eye = a.camera.xyz;
    return eye + (fract((o - eye) / size) - vec3<f32>(0.5)) * size;
}

fn project(p: vec3<f32>) -> vec4<f32> {
    return a.view_proj * vec4<f32>(p, 1.0);
}

fn degenerate() -> Particle {
    var out: Particle;
    out.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.uv = vec2<f32>(0.0);
    out.color = vec4<f32>(0.0);
    out.kind = 0u;
    return out;
}

// A screen-space quad of half-width `w_px` pixels joining the projections
// of `p0` (head) and `p1` (tail).
fn streak(p0: vec3<f32>, p1: vec3<f32>, w_px: f32, corner: vec2<f32>) -> vec4<f32> {
    let c0 = project(p0);
    let c1 = project(p1);
    if c0.w < 0.2 || c1.w < 0.2 {
        return vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    let s0 = c0.xy / c0.w;
    let s1 = c1.xy / c1.w;
    var dir = (s1 - s0) * a.size.xy;
    if length(dir) < 0.5 {
        dir = vec2<f32>(0.0, 1.0);
    }
    dir = normalize(dir);
    let side = vec2<f32>(-dir.y, dir.x) * w_px * 2.0 * a.size.zw;
    let c = select(c0, c1, corner.y > 0.5);
    let s = select(s0, s1, corner.y > 0.5) + side * (corner.x * 2.0 - 1.0);
    return vec4<f32>(s * c.w, c.z, c.w);
}

fn particle_light() -> vec3<f32> {
    let day = a.sun.w;
    return mix(vec3<f32>(0.16, 0.18, 0.24), vec3<f32>(0.78, 0.8, 0.84), day) * (1.0 - 0.35 * a.clouds.y)
        + vec3<f32>(0.8, 0.85, 1.0) * a.weather2.x * 0.8;
}

@vertex
fn vs_precip(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> Particle {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let corner = corners[vi % 6u];
    let t = a.camera.w;
    let wind = vec3<f32>(a.wind.z, 0.0, a.wind.w);
    let rain_n = u32(a.counts.x);
    let snow_n = u32(a.counts.y);
    let splash_n = u32(a.counts.z);
    let dust_n = u32(a.counts.w);
    var out: Particle;
    out.uv = corner;
    if ii < rain_n {
        let size = vec3<f32>(36.0, 26.0, 36.0);
        let speed = 11.0 + 3.0 * rand(ii, 4u);
        let vel = vec3<f32>(0.0, -speed, 0.0) + wind * 0.6;
        let o = vec3<f32>(rand(ii, 1u), rand(ii, 2u), rand(ii, 3u)) * size * 7.0 + vel * t;
        let head = wrap_box(o, size);
        let tail = head - vel * 0.045;
        out.pos = streak(head, tail, 0.7, corner);
        let dist = distance(head, a.camera.xyz);
        let fade = smoothstep(0.5, 2.0, dist) * (1.0 - smoothstep(10.0, 18.0, dist));
        out.color = vec4<f32>(particle_light(), 0.32 * fade * clamp(a.weather.x * 1.5, 0.0, 1.0));
        out.kind = 1u;
        return out;
    }
    var i = ii - rain_n;
    if i < snow_n {
        let size = vec3<f32>(40.0, 24.0, 40.0);
        let speed = 1.1 + 0.6 * rand(i, 14u);
        let ph = rand(i, 15u) * 6.283;
        let sway = vec3<f32>(sin(t * 0.9 + ph), 0.0, cos(t * 0.7 + ph * 1.3)) * 0.35;
        let vel = vec3<f32>(0.0, -speed, 0.0) + wind * 0.9;
        let o = vec3<f32>(rand(i, 11u), rand(i, 12u), rand(i, 13u)) * size * 7.0 + vel * t;
        let p = wrap_box(o, size) + sway;
        let c = project(p);
        if c.w < 0.2 {
            return degenerate();
        }
        // The projection's vertical scale: the length of view_proj's row 1.
        let p11 = length(vec3<f32>(a.view_proj[0][1], a.view_proj[1][1], a.view_proj[2][1]));
        let r = (0.035 + 0.03 * rand(i, 16u)) * p11;
        let offset = (corner * 2.0 - vec2<f32>(1.0)) * vec2<f32>(r * a.size.y * a.size.z, r);
        out.pos = vec4<f32>(c.xy + offset, c.z, c.w);
        let dist = distance(p, a.camera.xyz);
        let fade = smoothstep(0.4, 1.5, dist) * (1.0 - smoothstep(12.0, 20.0, dist));
        out.color = vec4<f32>(particle_light() * 1.15 + vec3<f32>(0.08), 0.85 * fade * clamp(a.weather.y * 1.5, 0.0, 1.0));
        out.kind = 2u;
        return out;
    }
    i -= snow_n;
    if i < splash_n {
        // A splash at a random visible ground point, re-rolled each cycle.
        let rate = 3.0;
        let cycle = floor(t * rate + rand(i, 21u));
        let age = fract(t * rate + rand(i, 21u));
        let k = u32(cycle) * 7919u + i;
        let uv = vec2<f32>(rand(k, 22u), 0.35 + 0.65 * rand(k, 23u));
        let px = vec2<i32>(uv * a.size.xy);
        let dd = load_depth(px);
        if dd >= 1.0 {
            return degenerate();
        }
        let p = world_at(px, dd);
        let dist = distance(p, a.camera.xyz);
        if dist > 30.0 {
            return degenerate();
        }
        let n = normal_at(px, p);
        if n.y < 0.75 {
            return degenerate();
        }
        let r = 0.03 + 0.11 * age;
        let tangent = normalize(cross(n, vec3<f32>(0.0, 0.0, 1.0)));
        let bitangent = cross(tangent, n);
        let q = p + n * 0.03 + (tangent * (corner.x * 2.0 - 1.0) + bitangent * (corner.y * 2.0 - 1.0)) * r;
        out.pos = project(q);
        out.color = vec4<f32>(particle_light() * 0.95, 0.28 * (1.0 - age) * clamp(a.weather.x * 1.3, 0.0, 1.0) * smoothstep(1.5, 4.0, dist) * (1.0 - smoothstep(18.0, 30.0, dist)));
        out.kind = 3u;
        return out;
    }
    i -= splash_n;
    if i < dust_n {
        let size = vec3<f32>(50.0, 14.0, 50.0);
        let gust = 1.0 + 0.5 * sin(t * 0.4 + rand(i, 35u) * 6.0);
        let vel = wind * (1.8 * gust) + vec3<f32>(0.0, 0.3 * sin(t + rand(i, 36u) * 6.0), 0.0);
        let o = vec3<f32>(rand(i, 31u), rand(i, 32u), rand(i, 33u)) * size * 7.0 + vel * t;
        var head = wrap_box(o, size);
        head.y = a.camera.y - 3.0 + fract(rand(i, 34u)) * 9.0;
        let tail = head - vel * 0.12;
        out.pos = streak(head, tail, 1.6, corner);
        let dist = distance(head, a.camera.xyz);
        let fade = smoothstep(0.8, 3.0, dist) * (1.0 - smoothstep(16.0, 25.0, dist));
        let tint = mix(vec3<f32>(0.62, 0.52, 0.38), particle_light(), 0.35);
        out.color = vec4<f32>(tint, 0.22 * fade * clamp(a.weather2.y * 1.5, 0.0, 1.0));
        out.kind = 4u;
        return out;
    }
    return degenerate();
}

@fragment
fn fs_precip(in: Particle) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.pos.xy);
    let scene = load_depth(px);
    // Soft depth test against the scene (no depth attachment).
    if in.pos.z > scene {
        discard;
    }
    var alpha = in.color.a;
    if in.kind == 1u || in.kind == 4u {
        // Streak: soft across, tapered along.
        let across = 1.0 - abs(in.uv.x * 2.0 - 1.0);
        alpha *= across * (0.35 + 0.65 * in.uv.y);
    } else if in.kind == 2u {
        let r = length(in.uv * 2.0 - vec2<f32>(1.0));
        alpha *= 1.0 - smoothstep(0.45, 1.0, r);
    } else {
        let r = length(in.uv * 2.0 - vec2<f32>(1.0));
        alpha *= smoothstep(0.65, 0.9, r) * (1.0 - smoothstep(0.9, 1.0, r));
    }
    if alpha <= 0.002 {
        discard;
    }
    return vec4<f32>(in.color.rgb, alpha);
}
