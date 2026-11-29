use super::*;
use engine::surface::{AlphaMode, RgbaImage, SurfaceVertex};
use glam::Mat4;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
fn fixture(
    gpu: &crate::Headless,
    stages: TextureStages,
    color: [f32; 3],
    alpha: f32,
    texel: [u8; 4],
    cutoff: f32,
) -> MeshRenderer {
    let mesh = MeshData {
        vertices: [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
            .map(|p| MeshVertex::new(p, [0., 0., 1.], color))
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    let mut images = vec![RgbaImage {
        width: 1,
        height: 1,
        pixels: texel.to_vec(),
    }];
    if matches!(stages, TextureStages::Bump { .. }) {
        images.push(RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![128, 128, 255, 0],
        });
    }
    let surface = MeshSurface {
        repeat: true,
        vertices: vec![
            SurfaceVertex {
                uv: [0.5; 2],
                layer: 0,
                alpha_cutoff: cutoff,
                alpha_mode: AlphaMode::OPAQUE,
                opacity: 1.,
            };
            4
        ],
        images,
    };
    let material = Material {
        stages,
        alpha: vec![alpha; 4],
        tangents: if matches!(stages, TextureStages::Bump { .. }) {
            vec![[-1., 0., 0.]; 4]
        } else {
            Vec::new()
        },
    };
    let mut draw = MeshRenderer::new_with_cull(&gpu.device, FORMAT, None);
    draw.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    draw.attach_terrain_surface(&gpu.device, &gpu.queue, &mesh, &surface, &material)
        .unwrap();
    draw.set_fog_enabled(false);
    draw
}
fn camera() -> (Mat4, Vec3) {
    let eye = Vec3::new(0., 0., 3.);
    (
        Mat4::orthographic_rh(-1.2, 1.2, -1.2, 1.2, 0.1, 10.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y),
        eye,
    )
}
fn capture(gpu: &crate::Headless, draw: &mut MeshRenderer) -> crate::OffscreenFrame {
    let (vp, eye) = camera();
    draw.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 64, 64)
}
fn srgb(value: f32) -> f32 {
    let value = value.clamp(0., 1.);
    if value <= 0.0031308 {
        12.92 * value
    } else {
        1.055 * value.powf(1. / 2.4) - 0.055
    }
}
fn close(actual: [u8; 4], expected: [f32; 4], label: &str) {
    // The existing offscreen target performs the engine's sRGB output transfer;
    // material images themselves remain raw UNORM. Alpha is never transferred.
    let expected = std::array::from_fn::<_, 4, _>(|i| {
        let v = if i < 3 {
            srgb(expected[i])
        } else {
            expected[i].clamp(0., 1.)
        };
        (v * 255.).round() as u8
    });
    assert!(
        actual
            .into_iter()
            .zip(expected)
            .all(|(a, b)| a.abs_diff(b) <= 2),
        "{label}: {actual:?} vs {expected:?}"
    );
}

#[test]
fn terrain_material_gpu_uses_vertex_points_source_diffuse_and_atomic_slot_updates() {
    let Some(gpu) = crate::Headless::new() else {
        eprintln!("SKIPPING terrain material GPU verification: no GPU adapter available");
        return;
    };
    let mut draw = fixture(
        &gpu,
        TextureStages::Textured,
        [0.6; 3],
        128. / 255.,
        [64; 4],
        0.,
    );
    let env = Environment::default();
    let light = PointLight {
        position: [0., 0., 2.],
        range: 3.,
        rgb: [0.125, 0.25, 0.5],
        strength: 12.,
    };
    draw.set_terrain_lights(env, [Some(light), None, None, None])
        .unwrap();
    // Every quad corner is distance sqrt6 from this point. A per-fragment
    // implementation would wrongly use distance2 at its center and be brighter.
    let expected = light
        .contribution([-1., -1., 0.], [0., 0., 1.])
        .unwrap()
        .map(|e| 2. * 64. / 255. * 0.6 * e);
    let frame = capture(&gpu, &mut draw);
    close(
        frame.pixel(32, 32),
        [
            expected[0],
            expected[1],
            expected[2],
            4. * 64. * 128. / 65025.,
        ],
        "per-vertex point",
    );
    let per_fragment =
        2. * 64. / 255. * 0.6 * light.contribution([0.; 3], [0., 0., 1.]).unwrap()[2];
    assert!((f32::from(frame.pixel(32, 32)[2]) / 255. - srgb(per_fragment)).abs() > 0.1);
    // Four ordered slots remain independent; the same light in two slots
    // contributes twice, while an absent or out-of-range slot adds nothing.
    draw.set_terrain_lights(
        env,
        [
            Some(light),
            None,
            Some(light),
            Some(PointLight { range: 1., ..light }),
        ],
    )
    .unwrap();
    let twice = capture(&gpu, &mut draw);
    close(
        twice.pixel(32, 32),
        [
            2. * expected[0],
            2. * expected[1],
            2. * expected[2],
            4. * 64. * 128. / 65025.,
        ],
        "ordered duplicate slots",
    );
    let retained = draw.terrain_lights();
    draw.validate_terrain_lights(env, [None; 4]).unwrap();
    assert_eq!(retained, draw.terrain_lights());
    assert!(draw
        .set_terrain_lights(
            env,
            [
                Some(PointLight {
                    strength: f32::NAN,
                    ..light
                }),
                None,
                None,
                None
            ]
        )
        .is_err());
    assert_eq!(retained, draw.terrain_lights());
    assert_eq!(twice.pixels, capture(&gpu, &mut draw).pixels);
    draw.set_terrain_lights(env, [None; 4]).unwrap();
    close(
        capture(&gpu, &mut draw).pixel(32, 32),
        [0., 0., 0., 4. * 64. * 128. / 65025.],
        "zero teardown",
    );
    // An independently bound duplicate receives no unrelated light update.
    let mut control = fixture(
        &gpu,
        TextureStages::Textured,
        [0.6; 3],
        128. / 255.,
        [64; 4],
        0.,
    );
    control.set_terrain_lights(env, [None; 4]).unwrap();
    draw.set_terrain_lights(env, [Some(light), None, None, None])
        .unwrap();
    assert_ne!(
        capture(&gpu, &mut draw).pixel(32, 32),
        capture(&gpu, &mut control).pixel(32, 32)
    );
    eprintln!("PASS terrain point GPU: per-vertex source diffuse, four slots, atomic refusal/zero and independent draw; {:?}",gpu.adapter_info);
}

#[test]
fn terrain_material_gpu_null_alpha_cutoff_and_bump_are_distinct_stages() {
    let Some(gpu) = crate::Headless::new() else {
        eprintln!("SKIPPING terrain material GPU verification: no GPU adapter available");
        return;
    };
    let env = Environment {
        ambient: [1.; 3],
        ..Default::default()
    };
    let mut null = fixture(
        &gpu,
        TextureStages::NullBypass,
        [0.1, 0.2, 0.3],
        0.5,
        [255; 4],
        0.,
    );
    null.set_terrain_lights(env, [None; 4]).unwrap();
    close(
        capture(&gpu, &mut null).pixel(32, 32),
        [0.1, 0.2, 0.3, 0.5],
        "null cascade bypass",
    );
    let mut white = fixture(
        &gpu,
        TextureStages::Textured,
        [0.1, 0.2, 0.3],
        0.5,
        [255; 4],
        0.,
    );
    white.set_terrain_lights(env, [None; 4]).unwrap();
    close(
        capture(&gpu, &mut white).pixel(32, 32),
        [0.2, 0.4, 0.6, 1.],
        "actual bound white texture",
    );
    let mut low = fixture(
        &gpu,
        TextureStages::Textured,
        [0.6; 3],
        63. / 255.,
        [64; 4],
        96. / 255.,
    );
    low.set_terrain_lights(env, [None; 4]).unwrap();
    let rejected = capture(&gpu, &mut low);
    assert_eq!(rejected.pixel(32, 32), rejected.pixel(0, 0));
    let mut high = fixture(
        &gpu,
        TextureStages::Textured,
        [0.6; 3],
        128. / 255.,
        [64; 4],
        96. / 255.,
    );
    high.set_terrain_lights(env, [None; 4]).unwrap();
    let rgb = 2. * 64. / 255. * 0.6;
    close(
        capture(&gpu, &mut high).pixel(32, 32),
        [rgb, rgb, rgb, 4. * 64. * 128. / 65025.],
        "diffuse and texture alpha before GREATER cutoff",
    );
    let mut bump = fixture(
        &gpu,
        TextureStages::Bump { layer: 1 },
        [0.5; 3],
        0.5,
        [64; 4],
        0.,
    );
    let env = Environment {
        direction: [0., 0., 1.],
        directional: [0.4, 0.3, 0.2],
        ambient: [0.1; 3],
    };
    bump.set_terrain_lights(env, [None; 4]).unwrap();
    close(
        capture(&gpu, &mut bump).pixel(32, 32),
        [
            64. / 255. * 0.5,
            64. / 255. * 0.4,
            64. / 255. * 0.3,
            2. * 64. / 255.,
        ],
        "bump directional plus ambient",
    );
    let point = PointLight {
        position: [0., 0., 2.],
        range: 3.,
        rgb: [0.2, 0.1, 0.],
        strength: 4.,
    };
    bump.set_terrain_lights(env, [Some(point), None, None, None])
        .unwrap();
    let with = capture(&gpu, &mut bump);
    let point = point.contribution([-1., -1., 0.], [0., 0., 1.]).unwrap();
    close(
        with.pixel(32, 32),
        [
            64. / 255. * (0.5 + point[0]),
            64. / 255. * (0.4 + point[1]),
            64. / 255. * 0.3,
            2. * 64. / 255.,
        ],
        "bump geometric point addition",
    );
    eprintln!("PASS terrain material GPU: null bypass, bound-texture gains, source alpha/cutoff and bumped-directional/geometric-point distinction; {:?}",gpu.adapter_info);
}

#[test]
fn terrain_factory_gpu_matches_standalone_materials_and_keeps_draw_state_independent() {
    let Some(gpu) = crate::Headless::new() else {
        eprintln!("SKIPPING terrain factory comparison: no GPU adapter available");
        return;
    };
    let started = std::time::Instant::now();
    let factory =
        TerrainSurfaceFactory::new(&gpu.device, &gpu.queue, FORMAT, Some(wgpu::Face::Back));
    let compiled = started.elapsed();
    let mesh = MeshData {
        vertices: [
            [-0.9, -0.9, 0.],
            [0.9, -0.9, 0.],
            [0.9, 0.9, 0.],
            [-0.9, 0.9, 0.],
        ]
        .map(|p| MeshVertex::new(p, [0., 0., 1.], [0.45, 0.65, 0.25]))
        .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    let base = RgbaImage {
        width: 2,
        height: 2,
        pixels: vec![
            80, 100, 140, 64, 140, 60, 40, 80, 50, 180, 90, 96, 120, 70, 180, 128,
        ],
    };
    let normal = RgbaImage {
        width: 2,
        height: 2,
        pixels: vec![
            128, 128, 255, 0, 160, 112, 240, 0, 110, 150, 245, 0, 128, 128, 255, 0,
        ],
    };
    let env = Environment {
        direction: [0.2, 0.3, 0.9],
        directional: [0.3, 0.4, 0.2],
        ambient: [0.1; 3],
    };
    let point = PointLight {
        position: [0.2, -0.1, 2.],
        range: 4.,
        rgb: [0.15, 0.25, 0.3],
        strength: 3.,
    };
    let mut retained = Vec::new();
    for stages in [
        TextureStages::Textured,
        TextureStages::NullBypass,
        TextureStages::Bump { layer: 1 },
    ] {
        for alpha_mode in [AlphaMode::OPAQUE, AlphaMode::BLEND] {
            let ordinal = retained.len();
            let mut part_mesh = mesh.clone();
            for vertex in &mut part_mesh.vertices {
                vertex.position[0] =
                    vertex.position[0] * 0.28 + if ordinal % 2 == 0 { -0.5 } else { 0.5 };
                vertex.position[1] = vertex.position[1] * 0.28 + (ordinal / 2) as f32 * 0.7 - 0.7;
            }
            let mut image = base.clone();
            for texel in image.pixels.as_chunks_mut::<4>().0 {
                texel[0] = texel[0].saturating_add(ordinal as u8 * 7);
            }
            let surface = MeshSurface {
                repeat: true,
                vertices: [[-0.25, -0.25], [1.25, -0.25], [1.25, 1.25], [-0.25, 1.25]]
                    .map(|uv| SurfaceVertex {
                        uv,
                        layer: 0,
                        alpha_cutoff: 96. / 255.,
                        alpha_mode,
                        opacity: 1.,
                    })
                    .to_vec(),
                images: if matches!(stages, TextureStages::Bump { .. }) {
                    vec![image, normal.clone()]
                } else {
                    vec![image]
                },
            };
            let material = Material {
                stages,
                alpha: vec![0.5, 0.8, 0.6, 0.7],
                tangents: if matches!(stages, TextureStages::Bump { .. }) {
                    vec![[-1., 0., 0.]; 4]
                } else {
                    Vec::new()
                },
            };
            let mut standalone =
                MeshRenderer::new_with_cull(&gpu.device, FORMAT, Some(wgpu::Face::Back));
            standalone.upload_dynamic(&gpu.device, &gpu.queue, &part_mesh);
            standalone
                .attach_terrain_surface(&gpu.device, &gpu.queue, &part_mesh, &surface, &material)
                .unwrap();
            let mut shared = factory.create(&part_mesh, &surface, &material).unwrap();
            for draw in [&mut standalone, &mut shared] {
                draw.set_fog_enabled(false);
                draw.set_terrain_lights(env, [Some(point), None, None, None])
                    .unwrap();
            }
            let expected = capture(&gpu, &mut standalone);
            let actual = capture(&gpu, &mut shared);
            assert_eq!(
                expected.pixels, actual.pixels,
                "factory material differs: {stages:?}/{alpha_mode:?}"
            );
            assert!(
                actual.non_background_count() > 0,
                "fixture must draw actual geometry"
            );
            retained.push((shared, actual.pixels, standalone));
        }
    }
    // The scene's factory may drop after setup. Every draw keeps valid cloned
    // pipeline handles, independent uniforms, images and sorted-index buffers.
    drop(factory);
    for (draw, expected, _) in &mut retained {
        assert_eq!(
            *expected,
            capture(&gpu, draw).pixels,
            "factory drop invalidated a draw"
        );
    }
    let mut world = MeshRenderer::new_with_cull(&gpu.device, FORMAT, Some(wgpu::Face::Back));
    let expected = {
        let mut draws = retained
            .iter_mut()
            .map(|(_, _, draw)| draw)
            .collect::<Vec<_>>();
        world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            camera(),
            (64, 64),
            &mut draws,
            None,
        )
    };
    let actual = {
        let mut draws = retained
            .iter_mut()
            .map(|(draw, _, _)| draw)
            .collect::<Vec<_>>();
        world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            camera(),
            (64, 64),
            &mut draws,
            None,
        )
    };
    assert_eq!(
        expected.pixels, actual.pixels,
        "simultaneous part geometry/images/uniforms differ"
    );
    retained[0]
        .0
        .set_terrain_lights(Environment::default(), [None; 4])
        .unwrap();
    let changed = capture(&gpu, &mut retained[0].0);
    assert_ne!(retained[0].1, changed.pixels);
    for (draw, expected, _) in retained.iter_mut().skip(1) {
        assert_eq!(
            *expected,
            capture(&gpu, draw).pixels,
            "another part's light update changed this draw"
        );
    }
    eprintln!("PASS terrain factory: six textured/null/bump opaque/blended pixel-identical comparisons, wrapped UNORM images, alpha cutoff, culling, independent state and dropped-factory lifetime; shared compile {:?}, complete proof {:?}; {:?}",compiled,started.elapsed(),gpu.adapter_info);
}
