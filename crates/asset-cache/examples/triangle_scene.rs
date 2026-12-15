//! Explicit local type-31 GPU preview, not a spell controller executor.
use glam::{Mat4, Vec3};
use renderer::{
    mesh::{MeshRenderer, SurfaceBlend},
    Headless, OffscreenFrame,
};
use std::{
    io::{Read, Write},
    path::Path,
};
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
        return Err("triangle_scene <relative owned DAT> <hex type31 record> <group> <first triangle> <triangle count> <normalized|texels> <128|255> <NEW private output directory>".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let source = root
        .join(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !source.starts_with(&root) {
        return Err("source outside owned root".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(source)
        .map_err(|e| e.to_string())?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("source exceeds 8MiB preview bound".into());
    }
    let selection = effect_bake::TriangleSelection {
        record: usize::from_str_radix(args[1].strip_prefix("0x").unwrap_or(&args[1]), 16)
            .map_err(|e| e.to_string())?,
        group: args[2].parse().map_err(|_| "invalid group")?,
        first_triangle: args[3].parse().map_err(|_| "invalid first triangle")?,
        triangle_count: args[4].parse().map_err(|_| "invalid triangle count")?,
        uv_units: match args[5].as_str() {
            "normalized" => effect_bake::UvUnits::Normalized,
            "texels" => effect_bake::UvUnits::Texels,
            _ => return Err("explicit UV policy required".into()),
        },
        divisor: args[6].parse().map_err(|_| "invalid divisor")?,
    };
    let bake = effect_bake::triangle_geometry(&bytes, selection)?;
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
    // Private diagnostic export of the actual converted fields and decoded image.
    // T31PROOF + five u64 selection/skip words + vertex count,width,height u32;
    // each vertex has position,face normal,RGB,UV,opacity (12 little-endian f32).
    let image = &bake.surface.images[0];
    let mut proof = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("converted.bin"))
        .map_err(|e| e.to_string())?;
    proof.write_all(b"T31PROOF").map_err(|e| e.to_string())?;
    for n in [
        selection.record,
        selection.group,
        selection.first_triangle,
        selection.triangle_count,
        bake.skipped_degenerate,
    ] {
        proof
            .write_all(&(n as u64).to_le_bytes())
            .map_err(|e| e.to_string())?;
    }
    for n in [bake.mesh.vertices.len() as u32, image.width, image.height] {
        proof
            .write_all(&n.to_le_bytes())
            .map_err(|e| e.to_string())?;
    }
    for ((v, s), &alpha) in bake
        .mesh
        .vertices
        .iter()
        .zip(&bake.surface.vertices)
        .zip(&bake.opacity)
    {
        for x in v
            .position
            .into_iter()
            .chain(v.normal)
            .chain(v.color)
            .chain(s.uv)
            .chain([alpha])
        {
            proof
                .write_all(&x.to_le_bytes())
                .map_err(|e| e.to_string())?;
        }
    }
    proof.write_all(&image.pixels).map_err(|e| e.to_string())?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    println!("GPU {:?}", gpu.adapter_info);
    let mut effect =
        MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    effect.upload_dynamic(&gpu.device, &gpu.queue, &bake.mesh);
    effect.attach_surface_with_opacity(
        &gpu.device,
        &gpu.queue,
        &bake.mesh,
        &bake.surface,
        &bake.opacity,
    )?;
    effect.set_unlit(true);
    let resident = effect.upload_stats();
    let textures = effect.surface_stats().unwrap();
    let mut empty = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let bounds = bake.mesh.bounds().ok_or("empty type31 mesh")?;
    let center = Vec3::from(bounds.center());
    let extent = Vec3::from(bounds.size()).max_element().max(0.1);
    let normal = Vec3::from(bake.mesh.vertices[0].normal);
    let up = if normal.dot(Vec3::Y).abs() > 0.95 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    for (view, sign) in [("front", 1.), ("back", -1.)] {
        let eye = center + normal * (sign * extent * 2.5);
        let vp = renderer::perspective(50f32.to_radians(), 1., extent * 0.01, extent * 20.)
            * Mat4::look_at_rh(eye, center, up);
        let base = empty.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 640);
        base.write_png(&out.join(format!("{view}-base.png")))
            .map_err(|e| e.to_string())?;
        let mut first = None;
        for (label, blend) in [
            ("alpha", SurfaceBlend::Alpha),
            ("additive", SurfaceBlend::Additive),
        ] {
            effect.set_surface_blend(blend);
            effect.set_surface_parameters([1.; 4], [0.; 2])?;
            let frame = effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 640);
            let pixels = changed(&base, &frame);
            if pixels == 0 {
                return Err(format!("type31 {view}/{label} invisible"));
            }
            effect.set_culling(false);
            let uncull = effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 640);
            if changed(&frame, &uncull) != 0 {
                return Err("type31 culling changes preview".into());
            }
            effect.set_culling(true);
            frame
                .write_png(&out.join(format!("{view}-{label}.png")))
                .map_err(|e| e.to_string())?;
            if label == "alpha" {
                first = Some(frame);
            }
            effect.set_surface_parameters([1., 1., 1., 0.], [0.; 2])?;
            let zero = effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 640);
            if changed(&zero, &base) != 0 {
                return Err("zero-opacity type31 changes baseline".into());
            }
            println!("VIEW {view} eye={eye:?} target={center:?} up={up:?} extent={extent} blend={label} changed_pixels={pixels} culling_changed=0 zero_alpha_changed=0");
        }
        effect.set_surface_blend(SurfaceBlend::Alpha);
        effect.set_surface_parameters([1.; 4], [0.; 2])?;
        let restored = effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 640);
        if changed(&restored, first.as_ref().unwrap()) != 0 {
            return Err("restored type31 differs".into());
        }
    }
    let after = effect.upload_stats();
    let after_tex = effect.surface_stats().unwrap();
    if (
        resident.uploaded_vertices,
        resident.vertex_bytes,
        resident.index_bytes,
        textures.texel_bytes,
    ) != (
        after.uploaded_vertices,
        after.vertex_bytes,
        after.index_bytes,
        after_tex.texel_bytes,
    ) {
        return Err("resident type31 payload changed".into());
    }
    println!("PASS local type31 preview; resident={resident:?} textures={textures:?}; explicit source range, upward-Y reflection, geometric normals, Alpha/Additive, unlit and two-sided policies. No source attachment/timing/emission/frame schedule or gameplay binding. Shared blended index sorting still runs.");
    Ok(())
}
