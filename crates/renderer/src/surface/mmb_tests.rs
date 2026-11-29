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
    let x = x.clamp(0., 1.);
    let s = if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    };
    (s * 255.).round() as u8
}

#[test]
fn mmb_bit28_gpu_ignores_texture_alpha_allows_low_alpha_and_writes_depth() {
    let Some(gpu) = Headless::new() else { return };
    if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
        assert!(gpu.adapter_info.name.contains(&name));
    }
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let make = |z: f32, color: [f32; 3], opacity: f32, tex_alpha: u8, depth: bool, opaque: bool| {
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
                pixels: vec![255, 255, 255, tex_alpha],
            }],
        };
        let mut renderer = MeshRenderer::new_with_cull(&gpu.device, format, None);
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        if opaque {
            renderer
                .attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
                .unwrap();
        } else {
            renderer
                .attach_particle_surface(
                    &gpu.device,
                    &gpu.queue,
                    &mesh,
                    &surface,
                    &[opacity; 4],
                    depth,
                )
                .unwrap();
            renderer.set_mmb_combiner(Some(MmbCombiner::TexturedBit28));
        }
        renderer.set_unlit(true);
        renderer.set_fog_enabled(false);
        renderer
    };
    let mut world = make(0., [0., 0., 1.], 1., 255, false, true);
    let mut near_zero = make(0.4, [178. / 255.; 3], 128. / 255., 0, true, false);
    let mut near_full = make(0.4, [178. / 255.; 3], 128. / 255., 255, true, false);
    let tint = [20. / 255., 19. / 255., 30. / 255., 120. / 255.];
    near_zero.set_surface_parameters(tint, [0.; 2]).unwrap();
    near_full.set_surface_parameters(tint, [0.; 2]).unwrap();
    let eye = Vec3::Z * 3.;
    let vp = Mat4::orthographic_rh(-1., 1., -1., 1., 0.1, 10.)
        * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    let render = |world: &mut MeshRenderer, actor: &mut MeshRenderer| {
        world
            .render_offscreen_with_actor(&gpu.device, &gpu.queue, vp, eye, (32, 32), actor)
            .pixel(16, 16)
    };
    let pixel = render(&mut world, &mut near_zero);
    assert_eq!(
        pixel,
        render(&mut world, &mut near_full),
        "bit28 source alpha must ignore texture alpha"
    );
    let a = 4. * (128. / 255.) * (120. / 255.);
    let rgb = [20., 19., 30.].map(|p| 4. * 178. * p / 65025.);
    let expected = [
        srgb(rgb[0] * a),
        srgb(rgb[1] * a),
        srgb(rgb[2] * a + 1. - a),
        255,
    ];
    assert!(
        pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2),
        "bit28 day0 fixture: {pixel:?} vs {expected:?}"
    );
    near_zero
        .set_surface_parameters([1., 0., 0., 47. / 255.], [0.; 2])
        .unwrap();
    let low = render(&mut world, &mut near_zero);
    assert_ne!(
        low,
        [0, 0, 255, 255],
        "alpha47 must survive ALWAYS, despite cutoff96 metadata"
    );
    near_zero
        .set_surface_parameters([1., 0., 0., 48. / 255.], [0.; 2])
        .unwrap();
    assert_ne!(
        render(&mut world, &mut near_zero),
        low,
        "47 and 48 both blend with their own alpha"
    );
    near_zero
        .set_surface_parameters([1., 0., 0., 47. / 255.], [0.; 2])
        .unwrap();
    near_zero.set_particle_group_order(Some(0));
    let mut far = make(0.2, [1.; 3], 1., 255, false, false);
    far.set_surface_parameters([0., 1., 0., 1.], [0.; 2])
        .unwrap();
    far.set_particle_group_order(Some(1));
    let without_far = render(&mut world, &mut near_zero);
    let with_far = world
        .render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (32, 32),
            &mut [&mut near_zero, &mut far],
            None,
        )
        .pixel(16, 16);
    assert_eq!(
        with_far, without_far,
        "low-alpha bit28 fragment must still write depth before farther group"
    );
    let mut no_write = make(0.4, [178. / 255.; 3], 128. / 255., 0, false, false);
    no_write
        .set_surface_parameters([1., 0., 0., 47. / 255.], [0.; 2])
        .unwrap();
    no_write.set_particle_group_order(Some(0));
    let without_depth = world
        .render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (32, 32),
            &mut [&mut no_write, &mut far],
            None,
        )
        .pixel(16, 16);
    assert_ne!(
        without_depth, with_far,
        "control verifies farther group was actually submitted"
    );
    let mut clear_depth = make(0.4, [178. / 255.; 3], 128. / 255., 255, true, false);
    clear_depth.set_mmb_combiner(Some(MmbCombiner::TexturedAlways));
    clear_depth
        .set_surface_parameters([1., 0., 0., 19. / 255.], [0.; 2])
        .unwrap();
    clear_depth.set_particle_group_order(Some(0));
    let clear_alone = render(&mut world, &mut clear_depth);
    assert_ne!(
        clear_alone,
        [0, 0, 255, 255],
        "certified clear-bit alpha19 survives ALWAYS"
    );
    let clear_with_far = world
        .render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (32, 32),
            &mut [&mut clear_depth, &mut far],
            None,
        )
        .pixel(16, 16);
    assert_eq!(
        clear_with_far, clear_alone,
        "certified low-alpha clear-bit fragment writes its specified depth"
    );
    eprintln!("MMB bit28 GPU PASS: texture alpha ignored, day0 stage values, alpha47/48 survive, depth write occludes later group; {:?}", gpu.adapter_info);
}

#[test]
fn mmb_group_gpu_preserves_whole_mesh_submission_and_world_depth_occlusion() {
    let Some(gpu) = Headless::new() else { return };
    let make = |color: [f32; 3], slope: f32, opaque: bool| {
        let mesh = MeshData {
            vertices: [
                [-1., -1., 0.4 - slope],
                [1., -1., 0.4 + slope],
                [1., 1., 0.4 + slope],
                [-1., 1., 0.4 - slope],
            ]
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
                    alpha_cutoff: 0.,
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
            r.attach_particle_surface(&gpu.device, &gpu.queue, &mesh, &surface, &[0.5; 4], false)
                .unwrap();
        }
        r.set_unlit(true);
        r.set_fog_enabled(false);
        r
    };
    let mut world = make([0., 1., 0.], 0., true);
    // World covers the right half at a nearer depth. Its left side is behind
    // both intersecting particle planes, so their complete grouped order is
    // visible there; depth still occludes them on the right.
    let mesh = MeshData {
        vertices: [
            [-1., -1., 0.],
            [0., -1., 0.],
            [0., 1., 0.],
            [-1., 1., 0.],
            [0., -1., 0.9],
            [1., -1., 0.9],
            [1., 1., 0.9],
            [0., 1., 0.9],
        ]
        .map(|p| MeshVertex::new(p, [0., 0., 1.], [0., 1., 0.]))
        .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
    };
    let surface = MeshSurface {
        repeat: true,
        vertices: vec![
            SurfaceVertex {
                uv: [0.5; 2],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::OPAQUE,
                opacity: 1.,
            };
            8
        ],
        images: vec![RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        }],
    };
    world.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    world
        .attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
        .unwrap();
    let mut red = make([1., 0., 0.], 0.2, false);
    let mut blue = make([0., 0., 1.], -0.2, false);
    let eye = Vec3::Z * 3.;
    let vp = Mat4::orthographic_rh(-1., 1., -1., 1., 0.1, 10.)
        * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    let render = |a: &mut MeshRenderer, b: &mut MeshRenderer, w: &mut MeshRenderer| {
        w.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (64, 64),
            &mut [a, b],
            None,
        )
    };
    let old = render(&mut red, &mut blue, &mut world);
    red.set_particle_group_order(Some(0));
    blue.set_particle_group_order(Some(1));
    let grouped = render(&mut red, &mut blue, &mut world);
    let expected = [srgb(0.25), srgb(0.25), srgb(0.5), 255];
    for p in [(8, 16), (8, 48), (24, 16), (24, 48)] {
        let actual = grouped.pixel(p.0, p.1);
        for i in 0..4 {
            assert!(
                actual[i].abs_diff(expected[i]) <= 2,
                "whole callback order {p:?}: {actual:?} vs {expected:?}"
            );
        }
    }
    assert_eq!(
        grouped.pixel(48, 32),
        [0, 255, 0, 255],
        "ordinary world depth must occlude grouped particles"
    );
    red.set_particle_group_order(Some(1));
    blue.set_particle_group_order(Some(0));
    let reversed = render(&mut red, &mut blue, &mut world);
    let expected = [srgb(0.5), srgb(0.25), srgb(0.25), 255];
    let actual = reversed.pixel(16, 32);
    for i in 0..4 {
        assert!(actual[i].abs_diff(expected[i]) <= 2);
    }
    assert_ne!(grouped.pixels, reversed.pixels);
    red.set_particle_group_order(None);
    blue.set_particle_group_order(None);
    assert_eq!(
        render(&mut red, &mut blue, &mut world).pixels,
        old.pixels,
        "None restores exact existing geometric sorting"
    );
}
#[test]
fn mmb_combiner_gpu_stages_final_cutoff_and_opt_in_restore_preserve_default_materials() {
    let Some(gpu) = Headless::new() else { return };
    eprintln!("MMB combiner proof adapter: {:?}", gpu.adapter_info);
    let mesh = |z, color| MeshData {
        vertices: [[-1., -1., z], [1., -1., z], [1., 1., z], [-1., 1., z]]
            .map(|p| MeshVertex::new(p, [0., 0., 1.], color))
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    let make = |z, color, vertex_alpha, pixel: [u8; 4], cutoff, mode| {
        let mesh = mesh(z, color);
        let surface = MeshSurface {
            repeat: true,
            vertices: vec![
                SurfaceVertex {
                    uv: [0.5; 2],
                    layer: 0,
                    alpha_cutoff: cutoff,
                    alpha_mode: mode,
                    opacity: 1.,
                };
                4
            ],
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: pixel.to_vec(),
            }],
        };
        let mut r =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        r.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        r.attach_particle_surface(
            &gpu.device,
            &gpu.queue,
            &mesh,
            &surface,
            &[vertex_alpha; 4],
            false,
        )
        .unwrap();
        r.set_unlit(true);
        r.set_fog_enabled(false);
        r
    };
    let mut world = make(0., [0., 0., 1.], 1., [255; 4], 0., AlphaMode::OPAQUE);
    let eye = Vec3::Z * 3.;
    let vp = Mat4::orthographic_rh(-1., 1., -1., 1., 0.1, 10.)
        * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    let render = |r: &mut MeshRenderer, w: &mut MeshRenderer| {
        w.render_offscreen_with_actor(&gpu.device, &gpu.queue, vp, eye, (32, 32), r)
    };
    let check = |pixel: [u8; 4], rgb: [f32; 3], alpha: f32| {
        let expected = [
            srgb(rgb[0] * alpha),
            srgb(rgb[1] * alpha),
            srgb(rgb[2] * alpha + 1. - alpha),
            255,
        ];
        for i in 0..4 {
            assert!(
                pixel[i].abs_diff(expected[i]) <= 2,
                "channel{i}: GPU{pixel:?}, expected{expected:?}"
            );
        }
    };
    // Reader-controlled 2wez inputs: texture alpha contributes, and the two
    // below-96 results must blend under the certified ALWAYS state.
    for (rgb, pa) in [([20., 23., 28.], 55.), ([10., 10., 10.], 91.)] {
        let mut sibling = make(
            0.4,
            [178. / 255.; 3],
            128. / 255.,
            [255, 255, 255, 64],
            96. / 255.,
            AlphaMode::BLEND,
        );
        sibling
            .set_surface_parameters(
                [rgb[0] / 255., rgb[1] / 255., rgb[2] / 255., pa / 255.],
                [0.; 2],
            )
            .unwrap();
        sibling.set_mmb_combiner(Some(MmbCombiner::Textured));
        assert_eq!(
            render(&mut sibling, &mut world).pixel(16, 16),
            [0, 0, 255, 255],
            "legacy cutoff discards the controlled sibling"
        );
        sibling.set_mmb_combiner(Some(MmbCombiner::TexturedAlways));
        let alpha = 8. * (64. / 255.) * (pa / 255.) * (128. / 255.);
        assert!(alpha < 96. / 255.);
        check(
            render(&mut sibling, &mut world).pixel(16, 16),
            rgb.map(|v| 4. * (178. / 255.) * (v / 255.)),
            alpha,
        );
    }
    let cutoff = 96. / 255.;
    for (combiner, pa, va, ta, cutoff, alpha) in [
        (
            MmbCombiner::Textured,
            38. / 255.,
            128. / 255.,
            255,
            cutoff,
            38912. / 65025.,
        ),
        (
            MmbCombiner::Textured,
            78. / 255.,
            128. / 255.,
            255,
            cutoff,
            1.,
        ),
        (
            MmbCombiner::Untextured,
            38. / 255.,
            128. / 255.,
            255,
            0.,
            19456. / 65025.,
        ),
        // Stage0 alpha saturates before stage1: collapsing gains would give.8.
        (MmbCombiner::Textured, 1., 0.1, 255, 0., 0.4),
        // Final alpha test: source texture alpha is below the cutoff but
        // native stage gains bring final alpha above it.
        (
            MmbCombiner::Textured,
            78. / 255.,
            128. / 255.,
            88,
            cutoff,
            8. * (88. / 255.) * (78. / 255.) * (128. / 255.),
        ),
    ] {
        let mut r = make(
            0.4,
            [128. / 255., 0., 0.],
            va,
            [255, 255, 255, ta],
            cutoff,
            AlphaMode::BLEND,
        );
        r.set_surface_parameters([1., 0., 0., pa], [0.; 2]).unwrap();
        r.set_mmb_combiner(Some(combiner));
        check(
            render(&mut r, &mut world).pixel(16, 16),
            [1., 0., 0.],
            alpha,
        );
    }
    for (pa, va) in [(19. / 255., 128. / 255.), (96. / 255., 0.25)] {
        let mut r = make(0.4, [1., 0., 0.], va, [255; 4], cutoff, AlphaMode::BLEND);
        let combiner = if va == 0.25 {
            MmbCombiner::Untextured
        } else {
            MmbCombiner::Textured
        };
        r.set_surface_parameters([1., 0., 0., pa], [0.; 2]).unwrap();
        r.set_mmb_combiner(Some(combiner));
        assert_eq!(
            render(&mut r, &mut world).pixel(16, 16),
            [0, 0, 255, 255],
            "at/below96 final alpha must discard"
        );
    }
    let mut certified = make(
        0.4,
        [128. / 255., 0., 0.],
        128. / 255.,
        [255; 4],
        96. / 255.,
        AlphaMode::BLEND,
    );
    certified
        .set_surface_parameters([1., 0., 0., 19. / 255.], [0.; 2])
        .unwrap();
    certified.set_mmb_combiner(Some(MmbCombiner::Textured));
    assert_eq!(
        render(&mut certified, &mut world).pixel(16, 16),
        [0, 0, 255, 255],
        "uncertified legacy mode stays guarded"
    );
    certified.set_mmb_combiner(Some(MmbCombiner::TexturedAlways));
    check(
        render(&mut certified, &mut world).pixel(16, 16),
        [1., 0., 0.],
        19456. / 65025.,
    );
    certified.set_mmb_combiner(Some(MmbCombiner::UntexturedAlways));
    check(
        render(&mut certified, &mut world).pixel(16, 16),
        [1., 0., 0.],
        9728. / 65025.,
    );
    let mut r = make(
        0.4,
        [128. / 255.; 3],
        128. / 255.,
        [255; 4],
        cutoff,
        AlphaMode::BLEND,
    );
    r.set_surface_parameters([20. / 255., 20. / 255., 30. / 255., 78. / 255.], [0.; 2])
        .unwrap();
    let old = render(&mut r, &mut world);
    r.set_mmb_combiner(Some(MmbCombiner::Textured));
    check(
        render(&mut r, &mut world).pixel(16, 16),
        [
            4. * 128. * 20. / 65025.,
            4. * 128. * 20. / 65025.,
            4. * 128. * 30. / 65025.,
        ],
        1.,
    );
    r.set_mmb_combiner(None);
    assert_eq!(
        render(&mut r, &mut world).pixels,
        old.pixels,
        "None restores exact default shader path"
    );
}
