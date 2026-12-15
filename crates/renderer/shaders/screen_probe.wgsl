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

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> probes: Probes;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var<storage, read_write> results: array<vec4<f32>, 64>;

var<workgroup> visible: atomic<u32>;

fn to_screen(clip: vec4<f32>) -> vec3<f32> {
    let n = clip.xyz / clip.w;
    return vec3<f32>(
        (n.x + 1.0) * 0.5 * globals.viewport.x,
        (1.0 - n.y) * 0.5 * globals.viewport.y,
        n.z,
    );
}

@compute @workgroup_size(64)
fn probe(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    if (lane == 0u) {
        atomicStore(&visible, 0u);
    }
    workgroupBarrier();
    let index = group.x;
    let item = probes.items[index];
    let size = globals.viewport.xy;
    var ok = true;
    var rect = vec4<f32>(0.0);
    var reference = 0.0;
    var centre = vec2<f32>(0.0);
    if (item.a.w < 0.5) {
        // Flare: the source direction through the projection; behind the
        // camera draws nothing. Box half-size W/32 x H/32, open sky only.
        let clip = globals.view_proj * vec4<f32>(globals.eye.xyz + item.a.xyz, 1.0);
        if (clip.w <= 0.0) {
            ok = false;
        } else {
            let s = to_screen(clip);
            centre = s.xy;
            rect = vec4<f32>(s.xy - size / 32.0, s.xy + size / 32.0);
        }
    } else if (item.a.w > 1.5) {
        // Flash without a 53 cube: it counts in full when its centre lies
        // in front of the camera.
        let c = globals.view_proj * vec4<f32>(item.a.xyz, 1.0);
        if (c.w <= 0.0) {
            ok = false;
        } else {
            centre = to_screen(c).xy;
        }
        rect = vec4<f32>(vec2<f32>(0.0), size);
    } else {
        // Flash: the 53 cube's projected footprint; scene depth at or
        // beyond its nearest corner counts.
        var lo = vec3<f32>(1e30);
        var hi = vec3<f32>(-1e30);
        for (var k = 0u; k < 8u; k = k + 1u) {
            let clip = globals.view_proj * vec4<f32>(item.corners[k].xyz, 1.0);
            if (clip.w <= 0.0) {
                ok = false;
            } else {
                let s = to_screen(clip);
                lo = min(lo, s);
                hi = max(hi, s);
            }
        }
        let c = globals.view_proj * vec4<f32>(item.a.xyz, 1.0);
        if (c.w > 0.0) {
            centre = to_screen(c).xy;
        }
        rect = vec4<f32>(floor(lo.xy), ceil(hi.xy));
        reference = lo.z;
        if (lo.z < 0.0) {
            ok = false;
        }
    }
    let r0 = max(rect.xy, vec2<f32>(0.0));
    let r1 = min(rect.zw, size);
    if (any(r1 <= r0)) {
        ok = false;
    }
    if (ok) {
        let cell = vec2<f32>(f32((lane % 8u) * 2u), f32((lane / 8u) * 2u));
        let p = floor(r0 + (r1 - r0) * (cell + 0.5) / 16.0);
        let pixel = vec2<i32>(clamp(p, vec2<f32>(0.0), size - 1.0));
        let d = textureLoad(depth, pixel, 0);
        var seen = false;
        if (item.a.w < 0.5) {
            if (d >= 0.99999988) {
                seen = true;
            } else {
                let ndc = vec2<f32>(
                    (f32(pixel.x) + 0.5) / size.x * 2.0 - 1.0,
                    1.0 - (f32(pixel.y) + 0.5) / size.y * 2.0,
                );
                let w = globals.inverse_view_proj * vec4<f32>(ndc, d, 1.0);
                seen = length(w.xyz / w.w - globals.eye.xyz) >= globals.eye.w;
            }
        } else if (item.a.w > 1.5) {
            seen = true;
        } else {
            seen = d >= reference;
        }
        if (seen) {
            atomicAdd(&visible, 4u);
        }
    }
    workgroupBarrier();
    if (lane == 0u) {
        results[index] = vec4<f32>(centre, f32(atomicLoad(&visible)), select(0.0, 1.0, ok));
    }
}

