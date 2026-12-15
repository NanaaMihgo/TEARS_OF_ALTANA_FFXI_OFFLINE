// re738: Classic weather screen effects, drawn after the scene: kind-0x39
// lens flares along the sun/moon line, their screen glare, and the
// update-0x60 screen flashes, through one screen-colour accumulator.
// Visibility comes from the scene depth over 64 samples of each probe's
// footprint (the client's 16x16 mask read at even rows and columns).

struct Globals {
    view_proj: mat4x4<f32>,
    inverse_view_proj: mat4x4<f32>,
    // xyz: engine eye; w: the range from which a sample counts as open sky.
    eye: vec4<f32>,
    // width, height, 1 when the target encodes sRGB, probe count.
    viewport: vec4<f32>,
};
// a: flare (direction xyz, 0) or flash (world centre xyz, 1 with its 53
// cube, 2 without one);
// b: flare (glare rgb bytes, factor alpha 0-1) or flash (rgb bytes, distance ramp);
// c: flash squared screen ramp (near, far).
struct Probe {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    corners: array<vec4<f32>, 8>,
};
struct Probes { items: array<Probe, 64> };
// Per probe: screen x, screen y, count (4 x visible samples), valid.
struct Results { items: array<vec4<f32>, 64> };

// Draw passes (the probe results read as a uniform).

@group(0) @binding(0) var<uniform> draw_globals: Globals;
@group(0) @binding(1) var<uniform> draw_probes: Probes;
@group(0) @binding(2) var<uniform> found: Results;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

fn encode_out(rgb: vec3<f32>) -> vec3<f32> {
    // The client composes display values; an sRGB target re-encodes.
    if (draw_globals.viewport.z > 0.5) {
        let c = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
        return select(
            pow((c + 0.055) / 1.055, vec3<f32>(2.4)),
            c / 12.92,
            c <= vec3<f32>(0.04045),
        );
    }
    return rgb;
}

struct FlareOut {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) factor: f32,
};

@vertex
fn flare_vs(
    @location(0) offset: vec2<f32>,
    @location(1) t: f32,
    @location(2) colour: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) probe_index: u32,
) -> FlareOut {
    var out: FlareOut;
    let r = found.items[probe_index];
    let size = draw_globals.viewport.xy;
    out.uv = uv;
    out.factor = draw_probes.items[probe_index].b.w;
    if (r.w < 0.5 || r.z <= 0.0) {
        out.position = vec4<f32>(2.0, 2.0, 0.0, 1.0);
        out.colour = vec4<f32>(0.0);
        return out;
    }
    // The line from the source's screen point A to its reflection B
    // through the centre; elements sized by W/16 and H/16 separately.
    let a = r.xy;
    let b = size - a;
    let x = a + t * (b - a) + offset * size / 16.0;
    out.position = vec4<f32>(x.x / size.x * 2.0 - 1.0, 1.0 - x.y / size.y * 2.0, 0.0, 1.0);
    let alpha = min(255.0, floor(colour.a * 255.0 * r.z / 256.0)) / 255.0;
    out.colour = vec4<f32>(colour.rgb, alpha);
    return out;
}

@fragment
fn flare_fs(in: FlareOut) -> @location(0) vec4<f32> {
    let texel = textureSample(image, image_sampler, in.uv);
    // Stage 0: 2 x diffuse x texture (colour and alpha); stage 1: colour
    // kept, alpha 2 x current x texture-factor alpha.
    let rgb = clamp(2.0 * in.colour.rgb * texel.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let a0 = clamp(2.0 * in.colour.a * texel.a, 0.0, 1.0);
    let a = clamp(2.0 * a0 * in.factor, 0.0, 1.0);
    return vec4<f32>(encode_out(rgb), a);
}

struct ScreenOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn screen_vs(@builtin(vertex_index) index: u32) -> ScreenOut {
    var out: ScreenOut;
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    out.position = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

fn ramp(value: f32, bounds: vec2<f32>) -> f32 {
    if (value <= bounds.x) {
        return 1.0;
    }
    if (value >= bounds.y) {
        return 0.0;
    }
    return 1.0 - (value - bounds.x) / (bounds.y - bounds.x);
}

@fragment
fn screen_fs(in: ScreenOut) -> @location(0) vec4<f32> {
    let size = draw_globals.viewport.xy;
    let half = size * 0.5;
    let count = u32(draw_globals.viewport.w);
    var acc = vec3<f32>(0.0);
    for (var i = 0u; i < count; i = i + 1u) {
        let r = found.items[i];
        let item = draw_probes.items[i];
        if (r.w < 0.5 || r.z <= 0.0) {
            continue;
        }
        var add = vec3<f32>(0.0);
        if (item.a.w < 0.5) {
            // Glare: max(0, 1 - 2r/3) x 0.5 x floor(count / 8) / 128.
            let d = (half - r.xy) / half;
            let g = max(0.0, 1.0 - length(d) * 2.0 / 3.0) * 0.5 * floor(r.z / 8.0) / 128.0;
            add = floor(item.b.rgb * g);
        } else {
            let o = r.xy - half;
            let w = ramp(dot(o, o), item.c.xy) * item.b.w;
            add = max(vec3<f32>(0.0), floor(item.b.rgb * w));
        }
        acc = min(acc + add, vec3<f32>(255.0));
    }
    return vec4<f32>(encode_out(acc / 255.0), 1.0);
}
