//! Explicit owned type-33 GPU composite. This proves converted geometry/image
//! presentation, not retail billboard/selector/material/lifecycle execution.
use glam::{Mat4, Vec3};
use renderer::{
    mesh::{MeshRenderer, SurfaceBlend},
    Headless, OffscreenFrame,
};
use std::path::Path;
#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;

fn changed(a: &OffscreenFrame, b: &OffscreenFrame) -> usize {
    assert_eq!((a.width, a.height), (b.width, b.height));
    (0..a.height)
        .flat_map(|y| (0..a.width).map(move |x| (x, y)))
        .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
        .count()
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 8 {
        return Err("primitive_scene <bundle> <relative owned DAT> <hex program> <hex type33 record> <group> <normalized|texels> <128|255> <NEW private output directory>".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let source = root
        .join(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !source.starts_with(&root) {
        return Err("source outside owned root".into());
    }
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    if bundle.zone != effect_bake::identity(&bytes) {
        return Err("source/cache world identity differs".into());
    }
    let (world_mesh, world_surface) = bundle.visual.as_ref().ok_or("cache has no base visual")?;
    let hex = |s: &str| {
        usize::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).map_err(|e| e.to_string())
    };
    let archive = formats::effect::Archive::parse(&bytes).map_err(|e| e.to_string())?;
    let program_offset = hex(&args[2])?;
    let program = archive
        .programs
        .iter()
        .find(|p| p.offset == program_offset)
        .ok_or("selected program missing")?;
    let uv_units = match args[5].as_str() {
        "normalized" => effect_bake::UvUnits::Normalized,
        "texels" => effect_bake::UvUnits::Texels,
        _ => return Err("explicit normalized/texels UV policy required".into()),
    };
    let selection = effect_bake::PrimitiveSelection {
        record: hex(&args[3])?,
        group: args[4].parse::<usize>().map_err(|e| e.to_string())?,
        uv_units,
        divisor: args[6].parse::<f32>().map_err(|e| e.to_string())?,
    };
    let (mesh, surface, opacity) =
        effect_bake::primitive_geometry(&bytes, &archive, program, selection)?;
    let out = Path::new(&args[7]);
    let parent = out
        .parent()
        .ok_or("output needs parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo) || parent.starts_with(&root) {
        return Err("output must be outside repository and owned installation".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    println!("GPU {:?}", gpu.adapter_info);
    let mut world =
        MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    world.upload_dynamic(&gpu.device, &gpu.queue, world_mesh);
    world.attach_surface(&gpu.device, &gpu.queue, world_mesh, world_surface)?;
    let mut effect =
        MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    effect.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    effect.attach_surface_with_opacity(&gpu.device, &gpu.queue, &mesh, &surface, &opacity)?;
    effect.set_unlit(true);
    let resident = effect.upload_stats();
    let textures = effect.surface_stats().unwrap();
    let bounds = mesh.bounds().ok_or("empty primitive")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let extent = (Vec3::from(bounds.max) - Vec3::from(bounds.min))
        .max_element()
        .max(1.);
    let normal = Vec3::from(mesh.vertices[0].normal);
    let mut visible = 0;
    for (view, sign) in [("front", 1.), ("back", -1.)] {
        let eye = center + normal * (sign * extent * 2.5) + Vec3::Y * (extent * 0.2);
        let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(eye, center, Vec3::Y);
        let base = world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720);
        base.write_png(&out.join(format!("{view}-base.png")))
            .map_err(|e| e.to_string())?;
        let mut first = None;
        for (label, blend) in [
            ("alpha", SurfaceBlend::Alpha),
            ("additive", SurfaceBlend::Additive),
        ] {
            effect.set_surface_blend(blend);
            effect.set_surface_parameters([1.; 4], [0.; 2])?;
            let frame = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (1280, 720),
                &mut effect,
            );
            let pixels = changed(&base, &frame);
            visible += pixels;
            effect.set_culling(false);
            let uncull = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (1280, 720),
                &mut effect,
            );
            if changed(&frame, &uncull) != 0 {
                return Err("primitive culling changes composite".into());
            }
            effect.set_culling(true);
            frame
                .write_png(&out.join(format!("{view}-{label}.png")))
                .map_err(|e| e.to_string())?;
            println!("VIEW {view} eye={eye:?} target={center:?} blend={label} changed_pixels={pixels} culling_changed=0");
            if label == "alpha" {
                first = Some(frame);
            }
            effect.set_surface_parameters([1., 1., 1., 0.], [0.; 2])?;
            let zero = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (1280, 720),
                &mut effect,
            );
            if changed(&zero, &base) != 0 {
                return Err("zero-opacity primitive changes base".into());
            }
        }
        effect.set_surface_blend(SurfaceBlend::Alpha);
        effect.set_surface_parameters([1.; 4], [0.; 2])?;
        let restored = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            eye,
            (1280, 720),
            &mut effect,
        );
        if changed(&restored, first.as_ref().unwrap()) != 0 {
            return Err("restored primitive differs".into());
        }
    }
    if visible == 0 {
        return Err("selected primitive invisible from both composite views".into());
    }
    let after = effect.upload_stats();
    let after_textures = effect.surface_stats().unwrap();
    if (
        resident.uploaded_vertices,
        resident.vertex_bytes,
        resident.index_bytes,
        textures.texel_bytes,
    ) != (
        after.uploaded_vertices,
        after.vertex_bytes,
        after.index_bytes,
        after_textures.texel_bytes,
    ) {
        return Err("resident primitive payload changed".into());
    }
    println!("PASS explicit primitive composite; resident={resident:?} textures={textures:?}; Alpha/Additive, unlit/scene fog, two-sided, source static transform, caller UV/color/opacity policies; source billboard/selector/material/lifecycle unassigned. Shared blended index sorting still runs.");
    Ok(())
}
