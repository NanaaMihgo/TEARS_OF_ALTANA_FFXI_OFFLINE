//! Owned character assembly rasterizes from both sides with back-face culling.
use renderer::{
    mesh::{frame_bounds_dir, MeshRenderer},
    Headless,
};

#[test]
fn owned_alternate_head_renders_distinct_textured_appearance() {
    use asset_cache::character::{AnimatedCharacter, HumeHead, Locomotion};
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let gpu = Headless::new().expect("owned appearance GPU verification requires an adapter");
    let mut first = None;
    for (label, head) in [
        ("default", HumeHead::Default),
        ("alternate", HumeHead::Alternate),
    ] {
        let character =
            AnimatedCharacter::load_hume_with_head(std::path::Path::new(&root), head).unwrap();
        let mesh = character.mesh(Locomotion::Idle, 0.).unwrap();
        let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        renderer
            .attach_surface(
                &gpu.device,
                &gpu.queue,
                &mesh,
                &character.surface().unwrap(),
            )
            .unwrap();
        let eye = glam::Vec3::new(0.1, 1.65, 1.2);
        let vp = glam::Mat4::perspective_rh(0.65, 1., 0.05, 100.)
            * glam::Mat4::look_at_rh(eye, glam::Vec3::new(0., 1.65, 0.), glam::Vec3::Y);
        let capture = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512);
        assert!(capture.non_background_count() > 5000);
        if let Some(first) = &first {
            assert_ne!(
                first, &capture.pixels,
                "head appearances rasterize identically"
            );
        } else {
            first = Some(capture.pixels.clone());
        }
        if let Some(dir) = std::env::var_os("FFXI_HEAD_CAPTURE_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            capture
                .write_png(&dir.join(format!("head-{label}.png")))
                .unwrap();
        }
    }
}

#[test]
fn owned_character_pose_renders_from_front_and_back() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let mesh = asset_cache::character::load_hume_bind_pose(std::path::Path::new(&root)).unwrap();
    let Some(gpu) = Headless::new() else {
        return;
    };
    let bounds = mesh.bounds().unwrap();
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.upload(&gpu.device, &gpu.queue, &mesh);
    for (name, dir) in [
        ("front", glam::Vec3::new(0.2, 0.1, 1.)),
        ("back", glam::Vec3::new(-0.2, 0.1, -1.)),
    ] {
        let (vp, eye) = frame_bounds_dir(&bounds, 1., dir);
        let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512);
        assert!(
            frame.non_background_count() > 5000,
            "character {name} did not fill expected view"
        );
        frame
            .write_png(&std::path::PathBuf::from(format!(
                "/tmp/ffxi-character-{name}.png"
            )))
            .unwrap();
    }
}

#[test]
fn owned_run_cycle_renders_distinct_coherent_poses() {
    use asset_cache::character::{AnimatedCharacter, Locomotion};
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let character = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
    let reference = character.mesh(Locomotion::Idle, 0.).unwrap();
    let bounds = reference.bounds().unwrap();
    let Some(gpu) = Headless::new() else {
        return;
    };
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let (vp, eye) = frame_bounds_dir(&bounds, 1., glam::Vec3::new(1., 0.1, 0.6));
    let mut first = None;
    for (i, frame) in [0f32, 2.5, 5., 7.5].into_iter().enumerate() {
        let mesh = character.mesh(Locomotion::Run, frame).unwrap();
        let b = mesh.bounds().unwrap();
        assert!(
            b.min[1] > -0.3 && b.max[1] > 1.4 && b.max[1] < 2.1,
            "bad pose bounds {b:?}"
        );
        if i == 0 {
            renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            renderer
                .attach_surface(
                    &gpu.device,
                    &gpu.queue,
                    &mesh,
                    &character.surface().unwrap(),
                )
                .unwrap();
        } else {
            renderer.update_dynamic(&gpu.queue, &mesh).unwrap();
        }
        let capture = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512);
        let mut reference = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        reference.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        reference
            .attach_surface(
                &gpu.device,
                &gpu.queue,
                &mesh,
                &character.surface().unwrap(),
            )
            .unwrap();
        let fresh = reference.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512);
        assert_eq!(
            capture.pixels, fresh.pixels,
            "updated GPU buffer differs from fresh pose upload"
        );
        assert!(capture.non_background_count() > 5000);
        if let Some(first) = &first {
            assert_ne!(first, &capture.pixels);
        } else {
            first = Some(capture.pixels.clone());
        }
        capture
            .write_png(&std::path::PathBuf::from(format!(
                "/tmp/ffxi-run-pose-{i}.png"
            )))
            .unwrap();
    }
}
