use crate::{
    mesh::{MeshRenderer, MmbCombiner},
    Headless,
};
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
};
use glam::{Mat4, Vec3};
fn srgb(x: f32) -> u8 {
    (if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    } * 255.)
        .round() as u8
}
#[test]
fn mmb_group_gpu_shared_weather_queue_handles_high_and_negative_mesh_keys() {
    let Some(gpu) = Headless::new() else { return };
    let make = |z, color, alpha, opaque| {
        let mesh = MeshData {
            vertices: [[-1., -1., z], [1., -1., z], [1., 1., z], [-1., 1., z]]
                .map(|p| MeshVertex::new(p, [0., 0., 1.], color))
                .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let surface = MeshSurface {
            repeat: true,
            vertices: vec![
                SurfaceVertex {
                    uv: [0.5; 2],
                    layer: 0,
                    alpha_cutoff: if opaque { 0. } else { 96. / 255. },
                    alpha_mode: if opaque {
                        AlphaMode::OPAQUE
                    } else {
                        AlphaMode::BLEND
                    },
                    opacity: 1.,
                };
                4
            ],
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![255; 4],
            }],
        };
        let mut r =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        r.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        if opaque {
            r.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
                .unwrap();
        } else {
            r.attach_particle_surface(&gpu.device, &gpu.queue, &mesh, &surface, &[alpha; 4], false)
                .unwrap();
        }
        r.set_unlit(true);
        r.set_fog_enabled(false);
        r
    };
    let mut world = make(0., [0., 1., 0.], 1., true);
    let mut cloud = make(0.6, [128. / 255., 0., 0.], 128. / 255., false);
    cloud
        .set_surface_parameters([1., 0., 0., 38. / 255.], [0.; 2])
        .unwrap();
    cloud.set_mmb_combiner(Some(MmbCombiner::Textured));
    // Deliberately nearer geometric cloud depth: native authored queue bias
    // places its group before the ordinary rain, not after a geometric sort.
    let mut rain = make(0.2, [0., 0., 1.], 0.5, false);
    let eye = Vec3::Z * 3.;
    let vp = Mat4::orthographic_rh(-1., 1., -1., 1., 0.1, 10.)
        * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    let render = |r: &mut MeshRenderer, c: &mut MeshRenderer, w: &mut MeshRenderer| {
        w.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (32, 32),
            &mut [r, c],
            None,
        )
    };
    let geometric = render(&mut rain, &mut cloud, &mut world);
    cloud.set_particle_group_order(Some(0));
    let grouped = render(&mut rain, &mut cloud, &mut world);
    let a = 38912. / 65025.;
    let expected = [srgb(a * 0.5), srgb((1. - a) * 0.5), srgb(0.5), 255];
    let actual = grouped.pixel(16, 16);
    for i in 0..4 {
        assert!(
            actual[i].abs_diff(expected[i]) <= 2,
            "cloud-before-rain GPU{actual:?}, expected{expected:?}"
        );
    }
    assert_ne!(
        grouped.pixels, geometric.pixels,
        "must distinguish grouped authored placement from old geometric result"
    );
    // A negative authored mesh key belongs AFTER positive rain in the same
    // particle queue. Both classes receive a common caller-computed rank;
    // there is no unconditional MMB-before-rain category within that queue.
    rain.set_particle_group_order(Some(0));
    cloud.set_particle_group_order(Some(1));
    let negative = render(&mut rain, &mut cloud, &mut world);
    let expected = [srgb(a), srgb((1. - a) * 0.5), srgb((1. - a) * 0.5), 255];
    let actual = negative.pixel(16, 16);
    for i in 0..4 {
        assert!(
            actual[i].abs_diff(expected[i]) <= 2,
            "negative mesh key must follow rain: {actual:?} vs {expected:?}"
        );
    }
    assert_ne!(negative.pixels, grouped.pixels);
    rain.set_particle_group_order(Some(1));
    cloud.set_particle_group_order(Some(0));
    assert_eq!(
        render(&mut rain, &mut cloud, &mut world).pixels,
        grouped.pixels,
        "shared ranks also reproduce high mesh key before rain"
    );
    rain.set_particle_group_order(None);
    cloud.set_particle_group_order(None);
    assert_eq!(
        render(&mut rain, &mut cloud, &mut world).pixels,
        geometric.pixels,
        "default path remains exact"
    );
}
