//! re864: zone MMB coverage on the client's 0..0x80 alpha scale; re867:
//! with the vertex alpha (surface opacity) and the blended ZBIAS 8.
use super::*;
use crate::Headless;
use engine::surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex};

/// A black opaque floor at the back and one white layer in front.
fn scene(mode: AlphaMode, cutoff: f32, alpha: u8) -> (MeshData, MeshSurface) {
    let mut mesh = MeshData::new();
    let mut surface = MeshSurface {
        repeat: false,
        vertices: Vec::new(),
        images: Vec::new(),
    };
    for (z, mode, cutoff, colour) in [
        (0.6, AlphaMode::OPAQUE, 0., [0, 0, 0, 255]),
        (0.4, mode, cutoff, [255, 255, 255, alpha]),
    ] {
        let base = mesh.vertices.len() as u32;
        for (x, y) in [(-0.8, -0.8), (0.8, -0.8), (0.8, 0.8), (-0.8, 0.8)] {
            mesh.vertices
                .push(MeshVertex::new([x, y, z], [0., 0., 1.], [1.; 3]));
            surface.vertices.push(SurfaceVertex {
                uv: [0.5; 2],
                layer: surface.images.len() as u32,
                alpha_cutoff: cutoff,
                alpha_mode: mode,
                opacity: 1.,
            });
        }
        mesh.indices
            .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        surface.images.push(RgbaImage {
            width: 1,
            height: 1,
            pixels: colour.to_vec(),
        });
    }
    (mesh, surface)
}

fn shown(gpu: &Headless, data: (MeshData, MeshSurface), zone: bool) -> u8 {
    let mut r = MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    r.upload_dynamic(&gpu.device, &gpu.queue, &data.0);
    r.attach_surface(&gpu.device, &gpu.queue, &data.0, &data.1)
        .unwrap();
    r.set_unlit(true);
    r.set_zone_alpha(zone);
    let frame = r.render_offscreen(
        &gpu.device,
        &gpu.queue,
        Mat4::IDENTITY,
        Vec3::new(0., 0., 3.),
        32,
        32,
    );
    frame.pixel(16, 16)[0]
}

/// White over black at linear coverage `a`, as the sRGB byte.
fn srgb(a: f32) -> u8 {
    let s = if a <= 0.003_130_8 {
        12.92 * a
    } else {
        1.055 * a.powf(1. / 2.4) - 0.055
    };
    (s * 255.).round() as u8
}

#[test]
fn zone_gain_is_four_times_the_neutral_vertex_alpha() {
    assert_eq!(ZONE_TEXEL_ALPHA_GAIN, 4. * 128. / 255.);
    // BC2's 4-bit alpha 8 (0x88), the zone overlays' maximum, is opaque.
    const { assert!(ZONE_TEXEL_ALPHA_GAIN * 136. / 255. >= 1.) };
    // 4-bit 7 (0x77) is not.
    const { assert!(ZONE_TEXEL_ALPHA_GAIN * 119. / 255. < 1.) };
}

#[test]
fn zone_alpha_scales_blended_coverage_and_leaves_alpha_test_and_opaque_alone() {
    let Some(gpu) = Headless::new() else { return };
    eprintln!("zone alpha GPU: {:?}", gpu.adapter_info);
    let close = |got: u8, want: u8, what: &str| {
        assert!(got.abs_diff(want) <= 2, "{what}: got {got}, want {want}");
    };
    // Blended overlay at texel alpha 0x88: straight alpha off, opaque on.
    let blend = |a: u8| scene(AlphaMode::BLEND, 0., a);
    close(
        shown(&gpu, blend(136), false),
        srgb(136. / 255.),
        "0x88 off",
    );
    close(shown(&gpu, blend(136), true), 255, "0x88 on");
    // Fractional texels scale by the gain: 0x33 -> 0.402.
    close(shown(&gpu, blend(51), false), srgb(51. / 255.), "0x33 off");
    close(
        shown(&gpu, blend(51), true),
        srgb(ZONE_TEXEL_ALPHA_GAIN * 51. / 255.),
        "0x33 on",
    );
    // Zero stays clear.
    close(shown(&gpu, blend(0), true), 0, "0x00 on");
    // Alpha-test foliage (0x2000: cutoff 0.25, opaque target) compares the
    // texel's own alpha either way: 0x44 is kept, 0x33 is cut.
    let cut = |a: u8| scene(AlphaMode::OPAQUE, 0.25, a);
    for zone in [false, true] {
        close(shown(&gpu, cut(68), zone), 255, "cutout kept");
        close(shown(&gpu, cut(51), zone), 0, "cutout discarded");
    }
    // Opaque geometry ignores alpha.
    close(
        shown(&gpu, scene(AlphaMode::OPAQUE, 0., 17), true),
        255,
        "opaque",
    );
}

/// re867: an opaque black floor at `floor_z` and a white blended layer at
/// `layer_z` with texel alpha `alpha` and vertex opacity `opacity`.
fn layered(floor_z: f32, layer_z: f32, alpha: u8, opacity: f32) -> (MeshData, MeshSurface) {
    let (mut mesh, mut surface) = scene(AlphaMode::BLEND, 0., alpha);
    for (i, v) in mesh.vertices.iter_mut().enumerate() {
        v.position[2] = if i < 4 { floor_z } else { layer_z };
    }
    for v in &mut surface.vertices[4..] {
        v.opacity = opacity;
    }
    (mesh, surface)
}

#[test]
fn zone_vertex_alpha_multiplies_inside_the_clamp() {
    let Some(gpu) = Headless::new() else { return };
    let close = |got: u8, want: u8, what: &str| {
        assert!(got.abs_diff(want) <= 2, "{what}: got {got}, want {want}");
    };
    let at = |alpha: u8, byte: u8, zone: bool| {
        shown(
            &gpu,
            layered(0.6, 0.4, alpha, engine::surface::zone_vertex_opacity(byte)),
            zone,
        )
    };
    // The client's clamp(4 x texel x A/255).
    let client =
        |alpha: u8, byte: u8| (4. * f32::from(alpha) * f32::from(byte) / (255. * 255.)).min(1.);
    // A feathered 0x00 vertex is clear even under an opaque 0x88 texel.
    close(at(136, 0x00, true), 0, "0x88 at 0x00");
    // 0x3f: about half.
    close(at(136, 0x3f, true), srgb(client(136, 0x3f)), "0x88 at 0x3f");
    // 0x80 is the neutral re864 look; 0x7e is just under it.
    close(at(136, 0x80, true), 255, "0x88 at 0x80");
    close(at(51, 0x7e, true), srgb(client(51, 0x7e)), "0x33 at 0x7e");
    // Above 0x80 the product grows (clamped): 0x33 at 0xff is 0.8.
    close(at(51, 0xff, true), srgb(client(51, 0xff)), "0x33 at 0xff");
    // Off: texel x opacity.
    close(
        at(136, 0x40, false),
        srgb(136. / 255. * 0.5),
        "0x88 at 0x40 off",
    );
}

#[test]
fn zone_blended_layers_take_the_client_zbias_toward_the_camera() {
    let Some(gpu) = Headless::new() else { return };
    // The overlay lies three depth units behind the floor (2^-24 each at
    // 0.5): hidden without the bias, in front with ZBIAS 8.
    let behind = 0.5 + 3. * (2f32).powi(-24);
    assert!(behind > 0.5);
    let data = || layered(0.5, behind, 255, 1.);
    assert_eq!(shown(&gpu, data(), false), 0, "no bias: the floor wins");
    assert_eq!(shown(&gpu, data(), true), 255, "ZBIAS 8: the overlay wins");
    // Far behind (beyond the bias) the floor still wins.
    assert_eq!(
        shown(&gpu, layered(0.5, 0.52, 255, 1.), true),
        0,
        "beyond the bias"
    );
}
