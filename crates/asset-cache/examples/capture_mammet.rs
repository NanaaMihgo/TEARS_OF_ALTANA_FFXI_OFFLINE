//! Controlled owned-asset encounter fixture, not an earned campaign route.
use asset_cache::mammet::{AuthoredPolicy, Form, Mammet, Motion};
use glam::Vec3;
use renderer::{
    mesh::{frame_bounds_dir, MeshRenderer},
    Headless,
};
use std::path::Path;
use world_core::{
    battlefield::Ledger, cop_missions::ANCIENT_VOWS_BATTLEFIELD, mission_line::Promathia,
    promathia_zones::LINN_FOES,
};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("capture_mammet <owned-cache> <new-private-output-directory>".into());
    }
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
        return Err("Output must be outside tracked sources and owned installation".into());
    }
    let mammet = Mammet::read(Path::new(&args[0]))?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    std::fs::create_dir(output).map_err(|e| e.to_string())?;
    let mut ledger = Ledger::<Promathia>::default();
    if !ledger.enter(ANCIENT_VOWS_BATTLEFIELD) {
        return Err("fixture battlefield entry failed".into());
    }
    let actor = LINN_FOES[0].id;
    let first = 900 + (actor % 3) * 180;
    let mut points = vec![("unarmed".to_string(), first - 1)];
    for (cycle, name) in ["sword", "polearm", "staff", "return"]
        .into_iter()
        .enumerate()
    {
        for (phase, dt) in [
            ("start", 0),
            ("hidden", 43),
            ("middle", 104),
            ("pose", 167),
            ("commit", 180),
            ("stable", 270),
        ] {
            points.push((format!("{name}-{phase}"), first + cycle as u32 * 2400 + dt));
        }
    }
    let mut policy = AuthoredPolicy::default();
    let mut renderer =
        MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let surface = mammet.surface().map_err(|e| e.to_string())?;
    let initial = mammet
        .mesh_for(policy.state(), Motion::Battle, 0.)
        .map_err(|e| e.to_string())?;
    let (view, eye) = frame_bounds_dir(
        &initial.bounds().ok_or("empty mesh")?,
        1.,
        Vec3::new(0., 0.2, 1.),
    );
    let mut elapsed = 0;
    let mut stable_pixels = Vec::new();
    for (label, target) in points {
        while elapsed < target {
            if ledger.tick().is_some() {
                return Err("fixture timed out".into());
            }
            elapsed += 1;
        }
        let (field, remaining) = ledger.active().ok_or("fixture inactive")?;
        if field.opponent(actor).is_none() || field.limit - remaining != elapsed {
            return Err("wrong encounter actor/time".into());
        }
        policy.sync(actor, Some(elapsed));
        let mut cold = AuthoredPolicy::default();
        let restored = Ledger::<Promathia>::decode(&ledger.encode()?)?;
        let (restored_field, restored_remaining) =
            restored.active().ok_or("restored fixture inactive")?;
        cold.sync(actor, Some(restored_field.limit - restored_remaining));
        if cold != policy {
            return Err(format!("cold policy mismatch at {label}"));
        }
        if label.ends_with("commit") || label.ends_with("stable") {
            let expected = if label.starts_with("sword") {
                Form::Sword
            } else if label.starts_with("polearm") {
                Form::Polearm
            } else if label.starts_with("staff") {
                Form::Staff
            } else {
                Form::Unarmed
            };
            if policy.state().selectors() != expected {
                return Err(format!("wrong selector at {label}"));
            }
        }
        let mesh = mammet
            .mesh_for(policy.state(), Motion::Battle, 0.)
            .map_err(|e| e.to_string())?;
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
        let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, view, eye, 512, 512);
        let cold_mesh = mammet
            .mesh_for(cold.state(), Motion::Battle, 0.)
            .map_err(|e| e.to_string())?;
        // upload_dynamic clears the attached surface; update the same fixed
        // topology so both captures use the same material and textures.
        renderer.update_dynamic(&gpu.queue, &cold_mesh)?;
        let cold_frame = renderer.render_offscreen(&gpu.device, &gpu.queue, view, eye, 512, 512);
        if frame.pixels != cold_frame.pixels {
            return Err(format!("cold GPU mismatch at {label}"));
        }
        frame
            .write_png(&output.join(format!("{label}.png")))
            .map_err(|e| e.to_string())?;
        if label.ends_with("stable") {
            stable_pixels.push(frame.pixels);
        }
    }
    if stable_pixels.windows(2).any(|p| p[0] == p[1]) {
        return Err("adjacent stable forms rendered identically".into());
    }
    std::fs::write(output.join("REPORT.txt"), format!("PASS\nAdapter: {:?}\nCache identity: {:016x}\nControlled fixture: real CoP ledger and Linn actor identity, owned Mammet asset, authored encounter clock. Captures show unarmed and four form transitions; ledger encode/decode and a new policy reproduce exact GPU pixels at every checkpoint. Adjacent stable forms produce different pixels.\nScope: ledger serialization only; no disk host cold Continue, earned mission route, in-world encounter camera, audio, or complete original attack graph verified. Form requests and companion choice are engine-authored, not recovered retail trigger policy.\n", gpu.adapter_info, mammet.identity()?)).map_err(|e| e.to_string())?;
    println!("PASS {}", output.display());
    Ok(())
}
