use super::*;
use crate::area_effects::AreaEffects;
use glam::{Mat4, Vec3};

fn render(
    gpu: &renderer::Headless,
    world: &mut MeshRenderer,
    parts: &mut SceneSurfaces,
    camera: (Mat4, Vec3),
) -> renderer::OffscreenFrame {
    let mut draws = parts.renderers().collect::<Vec<_>>();
    world.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        camera,
        (512, 512),
        &mut draws,
        None,
    )
}

#[test]
fn owned_apparatus_world_draw_and_light_lifetime() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    // The sidecar is an optional opt-in, as it is in `from_environment`. It is
    // baked separately and not part of the install, so skip without it rather
    // than fail every FFXI_DATA_DIR run.
    let Some(cache_path) = std::env::var_os("FFXI_SCENE_SURFACES") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let cache = surfaces::read(std::path::Path::new(&cache_path)).unwrap();
    let tables = formats::ftable::FileTables::open(root).unwrap();
    let source = std::fs::read(
        root.join(
            tables
                .resolve(ev::OUTER_SLOT as usize)
                .unwrap()
                .relative_path(),
        ),
    )
    .unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let (mesh, surface) =
        asset_cache::zone::visual_mesh_with_calibration(&source, &literal, &calibration).unwrap();
    let mut bounds = engine::mesh::Bounds::empty();
    for part in cache
        .parts
        .iter()
        .filter(|p| (344..347).contains(&p.placement))
    {
        for vertex in &part.mesh().vertices {
            bounds.extend(
                part.engine_model()
                    .transform_point3(Vec3::from(vertex.position))
                    .to_array(),
            );
        }
    }
    assert!(!bounds.is_empty());
    let camera = renderer::mesh::frame_bounds_dir(&bounds, 1., Vec3::new(0.6, 0.3, 0.7));
    let gpu = renderer::Headless::new().expect("actual apparatus GPU required");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut scope = ev::Scope {
        scene: surfaces::SCENE,
        population: 17,
        epoch: 23,
    };
    let setup = std::time::Instant::now();
    let (remainder, mut parts) = SceneSurfaces::new(
        (&gpu.device, &gpu.queue, format),
        (&mesh, &surface),
        scope,
        cache,
    )
    .unwrap();
    assert_eq!(parts.draws.len(), 128);
    eprintln!(
        "apparatus shared setup: {} actual owned source parts in {:?} on {:?}",
        parts.draws.len(),
        setup.elapsed(),
        gpu.adapter_info
    );
    let mut world = MeshRenderer::new(&gpu.device, format);
    world.upload_dynamic(&gpu.device, &gpu.queue, &remainder);
    world
        .attach_surface(&gpu.device, &gpu.queue, &remainder, &surface)
        .unwrap();
    let lighting = Lighting {
        ambient: 0.,
        strength: 0.,
        ..Default::default()
    };
    world.set_lighting(lighting).unwrap();
    let mut effect_cache = ev::bake(root).unwrap();
    // Explicit synthetic intensity/visibility over the actual owned positions,
    // ranges and exact joins. Native timer word1 remains unchanged in production.
    for light in &mut effect_cache.lights {
        light.init58[1] = 4f32.to_bits();
        light.init58[3] = 0f32.to_bits();
        light.update.clear();
    }
    let count = effect_cache.lights.len() as u64;
    assert_eq!(count, 11);
    let mut effects = AreaEffects::new(effect_cache).unwrap();
    effects.sync_scope(Some(scope), 0, None).unwrap();
    parts.stage(Some(scope), lighting, Some(&effects)).unwrap();
    assert!(
        parts.pending.is_none(),
        "unserviced registry cannot register"
    );
    effects.advance(1, camera.0, camera.1, None).unwrap();
    parts.stage(Some(scope), lighting, Some(&effects)).unwrap();
    assert_eq!(parts.acknowledgments, 0, "CPU staging cannot acknowledge");
    let zero = render(&gpu, &mut world, &mut parts, camera);
    parts.submitted(Some(&mut effects)).unwrap();
    assert_eq!(parts.acknowledgments, count);
    parts.stage(Some(scope), lighting, Some(&effects)).unwrap();
    assert_eq!(
        zero.pixels,
        render(&gpu, &mut world, &mut parts, camera).pixels
    );
    parts.submitted(Some(&mut effects)).unwrap();
    assert_eq!(
        parts.acknowledgments, count,
        "paused redraw registers no second time"
    );
    effects.advance(2, camera.0, camera.1, None).unwrap();
    parts.stage(Some(scope), lighting, Some(&effects)).unwrap();
    let lit = render(&gpu, &mut world, &mut parts, camera);
    parts.submitted(Some(&mut effects)).unwrap();
    let changed = zero
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(lit.pixels.as_chunks::<4>().0.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        changed > 64,
        "actual associated apparatus must receive synthetic point light: {changed}"
    );
    effects.retire(None);
    parts.stage(Some(scope), lighting, Some(&effects)).unwrap();
    let retired = render(&gpu, &mut world, &mut parts, camera);
    assert_eq!(
        zero.pixels, retired.pixels,
        "provider retirement removes point contribution"
    );
    scope.epoch += 1;
    effects.sync_scope(Some(scope), 2, None).unwrap();
    effects.advance(3, camera.0, camera.1, None).unwrap();
    parts.stage(Some(scope), lighting, Some(&effects)).unwrap();
    assert_eq!(
        zero.pixels,
        render(&gpu, &mut world, &mut parts, camera).pixels
    );
    // A queued old service cannot acknowledge a later service, even when the
    // same scene/population/host is still current.
    effects.advance(4, camera.0, camera.1, None).unwrap();
    assert!(parts.submitted(Some(&mut effects)).is_err());
    assert_eq!(parts.acknowledgments, count);
    parts.stage(Some(scope), lighting, Some(&effects)).unwrap();
    let fresh = render(&gpu, &mut world, &mut parts, camera);
    assert_eq!(zero.pixels, fresh.pixels);
    parts.submitted(Some(&mut effects)).unwrap();
    assert_eq!(parts.acknowledgments, count * 2);
    if let Some(path) = std::env::var_os("FFXI_APPARATUS_SCENE_OUTPUT") {
        let path = std::path::Path::new(&path);
        std::fs::create_dir(path).unwrap();
        zero.write_png(&path.join("registration-zero.png")).unwrap();
        lit.write_png(&path.join("synthetic-lit.png")).unwrap();
        retired.write_png(&path.join("retired.png")).unwrap();
        std::fs::write(path.join("report.txt"), format!("PASS actual owned world and source-bound apparatus; synthetic intensity4, original positions/ranges/joins; changed_pixels={changed}; firstzero, paused redraw, provider retirement, fresh host and stale service checked.\n{}\nGPU={:?}\n", parts.report(), gpu.adapter_info)).unwrap();
    }
}
