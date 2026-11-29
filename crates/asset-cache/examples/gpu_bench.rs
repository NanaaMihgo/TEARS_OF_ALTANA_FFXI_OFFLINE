//! Repeatable GPU-only zone benchmark. Assets and optional PNG stay external.
use renderer::mesh::{frame_bounds, MeshRenderer};
use renderer::Headless;
use std::time::Instant;

fn main() {
    let root = std::env::var_os("FFXI_DATA_DIR").expect("set FFXI_DATA_DIR");
    let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
    let begin = Instant::now();
    let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
    println!(
        "bake_ms={:.3} vertices={} triangles={} source_bytes={}",
        begin.elapsed().as_secs_f64() * 1000.0,
        mesh.vertices.len(),
        mesh.triangle_count(),
        mesh.vertices.len() * 36 + mesh.indices.len() * 4
    );
    let gpu = Headless::new().expect("GPU adapter");
    println!(
        "adapter={:?} backend={:?}",
        gpu.adapter_info.name, gpu.adapter_info.backend
    );
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    if std::env::var_os("FFXI_BENCH_FULL_PRECISION").is_some() {
        renderer.set_compact_vertices(false);
    }
    if std::env::var_os("FFXI_BENCH_NO_CULL").is_some() {
        renderer.set_culling(false);
    }
    let upload = Instant::now();
    renderer.upload(&gpu.device, &gpu.queue, &mesh);
    println!(
        "upload_cpu_ms={:.3}",
        upload.elapsed().as_secs_f64() * 1000.0
    );
    println!("upload_stats={:?}", renderer.upload_stats());
    let bounds = mesh.bounds().unwrap();
    for (name, vp, eye) in [
        {
            let (vp, eye) = frame_bounds(&bounds, 16.0 / 9.0);
            ("overview", vp, eye)
        },
        {
            let eye = glam::Vec3::from(bounds.center()) + glam::Vec3::new(0.0, 100.0, 150.0);
            let vp = glam::Mat4::perspective_rh(45f32.to_radians(), 16.0 / 9.0, 1.0, 3000.0)
                * glam::Mat4::look_at_rh(
                    eye,
                    eye + glam::Vec3::new(0.0, -0.4, -1.0),
                    glam::Vec3::Y,
                );
            ("close", vp, eye)
        },
    ] {
        let mut samples = renderer
            .benchmark_offscreen(&gpu.device, &gpu.queue, vp, eye, (1280, 720), 128)
            .expect("timestamp support unavailable");
        samples.sort_by(f64::total_cmp);
        println!(
            "visible_triangles={} draws={}",
            renderer.visible_triangle_count(),
            renderer.draw_count()
        );
        println!(
            "view={name} gpu_ms_p50={:.4} p95={:.4}",
            samples[64], samples[121]
        );
        let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720);
        println!("view={name} lit_pixels={}", frame.non_background_count());
        if let Some(out) = std::env::var_os("FFXI_BENCH_OUTPUT") {
            frame
                .write_png(&std::path::Path::new(&out).join(format!("{name}.png")))
                .unwrap();
        }
    }
}
