//! Render explicit owned creature-cache candidates for visual inspection.
use asset_cache::creature::{Creature, Motion};
use glam::Vec3;
use renderer::{
    mesh::{frame_bounds_dir, MeshRenderer},
    Headless,
};
use std::path::Path;

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 && args.len() != 3 {
        return Err(
            "creature_preview <creature-cache> <exclusive-private-output-directory> [strip-steps]"
                .into(),
        );
    }
    // Optional filmstrip: every motion at `steps` evenly spaced frames.
    let steps: usize = match args.get(2) {
        Some(s) => s.parse().map_err(|_| "strip steps")?,
        None => 0,
    };
    let output = Path::new(&args[1]);
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
        || std::env::var_os("FFXI_DATA_DIR")
            .and_then(|p| std::fs::canonicalize(p).ok())
            .is_some_and(|root| parent.starts_with(root))
    {
        return Err(
            "Preview output must be outside tracked sources and owned installation.".into(),
        );
    }
    let creature = Creature::read(Path::new(&args[0]))?;
    std::fs::create_dir(output).map_err(|e| e.to_string())?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    println!(
        "GPU {:?}; candidate={:016x}",
        gpu.adapter_info,
        creature.identity()?
    );
    let mut renderer =
        MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let surface = creature.surface().map_err(|e| e.to_string())?;
    for (name, motion) in [
        ("idle", Motion::Idle),
        ("run", Motion::Move),
        ("attack", Motion::Strike),
        ("down", Motion::Downed),
    ] {
        let period = creature.period(motion).map_err(|e| e.to_string())?;
        let frames: Vec<(String, f32)> = if steps == 0 {
            vec![(name.to_string(), period * 0.5)]
        } else {
            (0..steps)
                .map(|i| {
                    let f = period * i as f32 / (steps - 1).max(1) as f32;
                    (format!("{name}-{i:02}"), f)
                })
                .collect()
        };
        for (label, frame) in frames {
            let mesh = creature.mesh(motion, frame).map_err(|e| e.to_string())?;
            let bounds = mesh.bounds().ok_or("creature pose has no bounds")?;
            renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
            for (view, direction) in [
                ("front", Vec3::new(0., 0.2, 1.)),
                ("side", Vec3::new(1., 0.2, 0.)),
            ] {
                let (view_proj, eye) = frame_bounds_dir(&bounds, 1., direction);
                renderer
                    .render_offscreen(&gpu.device, &gpu.queue, view_proj, eye, 512, 512)
                    .write_png(&output.join(format!("{label}-{view}.png")))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    println!("PASS candidate preview written to {}", output.display());
    Ok(())
}
