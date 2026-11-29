//! Private proof of a closed owned body recipe. Does not register gameplay support.
use asset_cache::{
    body_probe::{audit_candidate, candidate_bind_mesh, load_candidate},
    character::Locomotion,
};
use engine::{mesh::MeshData, surface::MeshSurface};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::path::{Path, PathBuf};

fn exclusive_output(root: &Path, requested: &Path) -> Result<PathBuf, String> {
    let parent = requested
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let name = requested
        .file_name()
        .ok_or("output needs a directory name")?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(root)
        || (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
    {
        return Err("private output must be outside owned assets and tracked sources".into());
    }
    let output = parent.join(name);
    // Refuse an existing directory or symlink. A new proof cannot overwrite one.
    std::fs::create_dir(&output).map_err(|e| e.to_string())?;
    Ok(output)
}

fn capture(
    gpu: &Headless,
    renderer: &mut MeshRenderer,
    mesh: &MeshData,
    surface: &MeshSurface,
    output: &Path,
    name: &str,
) -> Result<usize, String> {
    let bounds = mesh.bounds().ok_or("empty candidate mesh")?;
    renderer.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    renderer.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    let mut count = 0;
    for (view, direction) in [
        ("front", Vec3::new(0., 0.08, 1.)),
        ("back", Vec3::new(0., 0.08, -1.)),
        ("side", Vec3::new(1., 0.08, 0.)),
    ] {
        let (view_proj, eye) = renderer::mesh::frame_bounds_dir(&bounds, 1., direction);
        for side in [384, 768] {
            let frame =
                renderer.render_offscreen(&gpu.device, &gpu.queue, view_proj, eye, side, side);
            let visible = frame.non_background_count();
            if visible < (side as usize * side as usize) / 100 {
                return Err(format!("candidate did not rasterize: {name}/{view}/{side}"));
            }
            frame
                .write_png(&output.join(format!("{name}-{view}-{side}.png")))
                .map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("preview_body_candidate <owned-root> <exclusive-private-output-directory>; run audit_body_candidate first".into());
    }
    let root = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let character = load_candidate(&root).map_err(|e| e.to_string())?;
    let report = audit_candidate(&character)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    let surface = character.surface().map_err(|e| e.to_string())?;
    let bind = candidate_bind_mesh(&character).map_err(|e| e.to_string())?;
    let output = exclusive_output(&root, Path::new(&args[1]))?;
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let mut captures = capture(&gpu, &mut renderer, &bind, &surface, &output, "bind")?;
    for (label, state) in [
        ("idle", Locomotion::Idle),
        ("walk", Locomotion::Walk),
        ("run", Locomotion::Run),
        ("rest", Locomotion::Rest),
        ("downed", Locomotion::Downed),
    ] {
        let period = character.period(state).map_err(|e| e.to_string())?;
        for (phase, fraction) in [("start", 0.), ("middle", 0.5), ("end", 1.)] {
            let mesh = character
                .mesh(state, period * fraction)
                .map_err(|e| e.to_string())?;
            captures += capture(
                &gpu,
                &mut renderer,
                &mesh,
                &surface,
                &output,
                &format!("{label}-{phase}"),
            )?;
        }
    }
    let evidence = format!(
        "GPU {:?}\n{report:#?}\ncaptures={captures}\nPrivate full-rig render proof only. No gameplay body registration, profile migration, semantic attachment, authored gesture, equipment model or manual acceptance claim. Source SHA-256 audit is a separate required command.\n",
        gpu.adapter_info
    );
    std::fs::write(output.join("proof.txt"), &evidence).map_err(|e| e.to_string())?;
    println!(
        "{evidence}PASS private captures written to {}",
        output.display()
    );
    Ok(())
}
