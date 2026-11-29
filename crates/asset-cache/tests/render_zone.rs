//! End-to-end proof: a real zone landscape file becomes a mesh and rasterizes
//! on the GPU. Gated on `FFXI_DATA_DIR`; skips cleanly when no adapter exists.

use renderer::mesh::{frame_bounds, frame_bounds_dir, MeshRenderer};
use renderer::Headless;
use std::path::{Component, Path, PathBuf};

#[test]
fn real_zone_terrain_renders_offscreen() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = Path::new(&root)
        .canonicalize()
        .expect("canonical FFXI root");
    let relative = std::env::var_os("FFXI_ZONE_DAT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("ROM/0/126.DAT"));
    assert!(
        !relative.is_absolute()
            && relative
                .components()
                .all(|component| matches!(component, Component::Normal(_))),
        "FFXI_ZONE_DAT must be a relative DAT path inside FFXI_DATA_DIR"
    );
    let path = root
        .join(relative)
        .canonicalize()
        .expect("canonical zone DAT");
    assert!(
        path.starts_with(&root),
        "zone DAT must remain inside FFXI_DATA_DIR"
    );
    let bytes = std::fs::read(path).expect("read zone file");
    let mesh = asset_cache::zone::terrain_mesh(&bytes).expect("decode terrain mesh");
    assert!(mesh.triangle_count() > 300_000);

    let Some(headless) = Headless::new() else {
        eprintln!("SKIPPING zone render: no GPU adapter available");
        return;
    };
    let bounds = mesh.bounds().expect("terrain bounds");
    let mut renderer = MeshRenderer::new(&headless.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.upload(&headless.device, &headless.queue, &mesh);

    // Three-quarter view: back-face culling must keep the upward-wound ground.
    let (view_proj, eye) = frame_bounds(&bounds, 1.0);
    let frame =
        renderer.render_offscreen(&headless.device, &headless.queue, view_proj, eye, 256, 256);
    let lit = frame.non_background_count();
    eprintln!("three-quarter view lit {lit} of {} pixels", 256 * 256);
    assert!(lit > 1000, "terrain rendered only {lit} pixels");

    // Top-down view sees the whole footprint and must light more.
    let (top_vp, top_eye) = frame_bounds_dir(&bounds, 1.0, glam::Vec3::new(0.0, 1.0, 0.02));
    let top =
        renderer.render_offscreen(&headless.device, &headless.queue, top_vp, top_eye, 256, 256);
    let top_lit = top.non_background_count();
    eprintln!("top-down view lit {top_lit} of {} pixels", 256 * 256);
    assert!(
        top_lit > lit,
        "top-down view ({top_lit}) should see more terrain than the oblique view ({lit})"
    );

    // Drop screenshot artifacts when a scratch dir is available.
    let out = std::path::Path::new("/tmp/opencode");
    if out.is_dir() {
        let _ = frame.write_png(&out.join("zone_oblique.png"));
        let _ = top.write_png(&out.join("zone_top.png"));
    }
}
