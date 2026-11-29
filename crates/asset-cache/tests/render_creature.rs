//! Actual GPU proof for the independently assembled owned creature candidate.
use asset_cache::creature::{Creature, Motion};

#[test]
fn owned_bat_motion_rasterizes_coherent_textured_frames() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let creature = Creature::load_bat(std::path::Path::new(&root)).unwrap();
    verify_creature(creature, "bat", true);
}

#[test]
fn owned_wasp_motion_rasterizes_coherent_textured_frames() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    verify_creature(
        Creature::load_wasp(std::path::Path::new(&root)).unwrap(),
        "wasp",
        false,
    );
}

#[test]
fn owned_rabbit_motion_rasterizes_coherent_textured_frames() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    verify_creature(
        Creature::load_rabbit(std::path::Path::new(&root)).unwrap(),
        "rabbit",
        false,
    );
}

fn verify_creature(creature: Creature, label_prefix: &str, compare_cutoff: bool) {
    let gpu = renderer::Headless::new().expect("owned creature proof requires a GPU adapter");
    let reference = creature.mesh(Motion::Idle, 0.).unwrap();
    let mut bounds = reference.bounds().unwrap();
    for motion in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed] {
        for frame in 0..=creature.period(motion).unwrap() as u32 {
            let pose = creature
                .mesh(motion, frame as f32)
                .unwrap()
                .bounds()
                .unwrap();
            for axis in 0..3 {
                bounds.min[axis] = bounds.min[axis].min(pose.min[axis]);
                bounds.max[axis] = bounds.max[axis].max(pose.max[axis]);
            }
        }
    }
    println!("all motion bounds={bounds:?}");
    let (vp, eye) = renderer::mesh::frame_bounds_dir(&bounds, 1., glam::Vec3::new(0.8, 0.3, 1.));
    let surface = creature.surface().unwrap();
    for image in surface.images.iter().skip(1) {
        let mut transparent = 0;
        let mut partial = 0;
        let mut alpha_counts = std::collections::BTreeMap::new();
        for pixel in image.pixels.as_chunks::<4>().0 {
            *alpha_counts.entry(pixel[3]).or_insert(0usize) += 1;
            if pixel[3] == 0 {
                transparent += 1;
            } else if pixel[3] != 255 {
                partial += 1;
            }
        }
        println!(
            "image={}x{} alpha_zero={transparent} alpha_partial={partial}",
            image.width, image.height
        );
        println!("alpha histogram={alpha_counts:?}");
    }
    let mut actor =
        renderer::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    actor.upload_dynamic(&gpu.device, &gpu.queue, &reference);
    actor
        .attach_surface(&gpu.device, &gpu.queue, &reference, &surface)
        .unwrap();
    // Regression: the borrowed Hume cutoff removes half the nonzero wing
    // texels. Compare the same pose/camera/images with only that policy changed.
    let mut hume_cutoff = surface.clone();
    for vertex in &mut hume_cutoff.vertices {
        vertex.alpha_cutoff = 0.5;
    }
    let mut cutout =
        renderer::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    cutout.upload_dynamic(&gpu.device, &gpu.queue, &reference);
    cutout
        .attach_surface(&gpu.device, &gpu.queue, &reference, &hume_cutoff)
        .unwrap();
    let filled = actor.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512);
    let holes = cutout.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512);
    if compare_cutoff {
        assert!(filled.non_background_count() > holes.non_background_count());
    }
    println!(
        "silhouette pixels: nonzero={} Hume-cutoff={}",
        filled.non_background_count(),
        holes.non_background_count()
    );
    for (label, motion) in [
        ("idle", Motion::Idle),
        ("move", Motion::Move),
        ("strike", Motion::Strike),
        ("downed", Motion::Downed),
    ] {
        let end = creature.period(motion).unwrap();
        let mut first = None;
        for (index, frame) in [0., end * 0.5, end].into_iter().enumerate() {
            let mesh = creature.mesh(motion, frame).unwrap();
            actor.update_dynamic(&gpu.queue, &mesh).unwrap();
            let capture = actor.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512);
            assert!(
                capture.non_background_count() > 1000,
                "{label} frame{frame} did not render"
            );
            let mut fresh =
                renderer::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            fresh.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            fresh
                .attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
                .unwrap();
            assert_eq!(
                capture.pixels,
                fresh
                    .render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512)
                    .pixels
            );
            if index == 0 {
                first = Some(capture.pixels.clone());
            }
            if index == 1 {
                assert_ne!(
                    first.as_ref().unwrap(),
                    &capture.pixels,
                    "{label} motion did not change GPU pose"
                );
            }
            if let Some(dir) = std::env::var_os("FFXI_CREATURE_CAPTURE_DIR") {
                let dir = std::path::PathBuf::from(dir);
                std::fs::create_dir_all(&dir).unwrap();
                capture
                    .write_png(&dir.join(format!("{label_prefix}-{label}-{index}.png")))
                    .unwrap();
            }
            println!(
                "{label} frame{frame} bounds={:?} visible={}",
                mesh.bounds().unwrap(),
                capture.non_background_count()
            );
        }
    }
}
