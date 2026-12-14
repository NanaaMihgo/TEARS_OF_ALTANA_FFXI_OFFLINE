//! Owned-data visual-geometry diagnostic. All assets and captures stay external.
use glam::{Mat4, Vec3};
use renderer::mesh::{frame_bounds, MeshRenderer};
fn main() {
    let root = std::env::var_os("FFXI_DATA_DIR").expect("set FFXI_DATA_DIR");
    let root = std::path::PathBuf::from(root);
    let bytes = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let reference = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let decoder = formats::mmb_encoded::Decoder::from_containers(&reference, &bytes).unwrap();
    let records = formats::rom::walk_chunks(&bytes).unwrap();
    let models = decoder.collect(&bytes, &records).unwrap();
    let world = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, m)| m).collect(),
    )
    .unwrap();
    let textures = formats::texture::textures(&bytes).unwrap();
    for (i, t) in textures.iter().enumerate() {
        for other in &textures[..i] {
            if t.name == other.name {
                println!(
                    "duplicate {:?} dimensions={:?}/{:?} equal={}",
                    String::from_utf8_lossy(&t.name),
                    (t.width, t.height),
                    (other.width, other.height),
                    t.decode_rgba() == other.decode_rgba()
                );
            }
        }
    }
    let mut refs = std::collections::BTreeMap::new();
    let mut uv_bounds = [f32::INFINITY, f32::NEG_INFINITY];
    let mut outside = 0;
    let mut total = 0;
    for m in &world.models {
        for p in &m.pieces {
            for m in &p.models {
                *refs.entry((m.texture_name, m.blend)).or_insert(0usize) += 1;
                for v in &m.vertices {
                    total += 1;
                    for x in v.uv {
                        uv_bounds[0] = uv_bounds[0].min(x);
                        uv_bounds[1] = uv_bounds[1].max(x);
                    }
                    if v.uv.iter().any(|v| !(0.0..=1.0).contains(v)) {
                        outside += 1;
                    }
                }
            }
        }
    }
    println!(
        "images={} refs={} outside_uv={outside}/{total}",
        textures.len(),
        refs.len()
    );
    for ((name, blend), count) in refs {
        println!(
            "texture {:?} models={count} blend={blend} matched={}",
            String::from_utf8_lossy(&name),
            textures.iter().any(|t| t.name == name)
        );
    }
    println!("uv_bounds={uv_bounds:?}");
    let (mesh, surface) = asset_cache::zone::textured_placed_mesh(&bytes, &world).unwrap();
    let mut dimensions = std::collections::BTreeMap::new();
    for image in &surface.images {
        *dimensions
            .entry((image.width, image.height))
            .or_insert(0usize) += 1;
    }
    println!("image dimension groups={dimensions:?}");
    println!(
        "visual triangles={} placements={} unmatched={}",
        mesh.triangle_count(),
        world.placements.len(),
        world.unmatched
    );
    let gpu = renderer::Headless::new().expect("GPU adapter");
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    renderer
        .attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
        .unwrap();
    println!("surface stats={:?}", renderer.surface_stats().unwrap());
    let (vp, eye) = frame_bounds(&mesh.bounds().unwrap(), 16. / 9.);
    renderer
        .render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1024, 576)
        .write_png(std::path::Path::new("/tmp/ffxi-decoded-world-overview.png"))
        .unwrap();
    let target = Vec3::new(-42.66678, 17.15, -38.666775);
    let eye = target + Vec3::new(0., 0.35f32.sin(), 0.35f32.cos()) * 6.;
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
        * Mat4::look_at_rh(eye, target, Vec3::Y);
    renderer
        .render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1024, 576)
        .write_png(std::path::Path::new("/tmp/ffxi-decoded-world-close.png"))
        .unwrap();
}
