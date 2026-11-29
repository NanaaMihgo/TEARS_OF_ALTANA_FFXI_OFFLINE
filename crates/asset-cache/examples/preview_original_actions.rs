//! Native original stage/waist/transition proof, with no gameplay admission.
use asset_cache::{
    original_action::Set,
    original_body,
    original_gear::{Cache, Outfit, Prepared, Presentation},
    proof_output::Output,
};
use engine::mesh::MeshData;
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 || !matches!(args[2].to_str(), Some("audit" | "native")) {
        return Err(
            "preview_original_actions <owned-root> <new-target-output> <audit|native>".into(),
        );
    }
    let root = PathBuf::from(&args[0]);
    let allowed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output = Output::create(&PathBuf::from(&args[1]), &allowed, &root)?;
    let gpu = if args[2] == "native" {
        let gpu = Headless::new().ok_or("GPU unavailable")?;
        if std::env::var("FFXI_PROBE_GPU_NAME")
            .is_ok_and(|expected| !gpu.adapter_info.name.contains(&expected))
        {
            return Err("Unexpected proof GPU".into());
        }
        Some(gpu)
    } else {
        None
    };
    let mut cache = Cache::open(&root)?;
    let sets: Vec<_> = original_body::CANDIDATES
        .iter()
        .map(|(r, _)| Set::load(&root, *r))
        .collect::<Result<_, _>>()?;
    let mut evidence = "body\tfamily\troutine\tclip\trecord_offset\tcommand_offset\tdelay\tduration\tblend_in\tblend_out\tloops\tdata_hex\n".to_owned();
    let mut sources = "body\tpath\tbytes\tsha256\n".to_owned();
    let mut observations = "case\tvertices\tvisible_pixels\n".to_owned();
    let mut count = 0;
    let mut failures = "case\treason\n".to_owned();
    let mut unresolved = 0;
    for (body_index, (race, _)) in original_body::CANDIDATES.iter().enumerate() {
        let actions = &sets[body_index];
        let source = actions.source();
        writeln!(
            sources,
            "{}\t{}\t{}\t{}",
            *race as u8, source.path, source.bytes, source.sha256
        )
        .unwrap();
        for stage in actions.stages() {
            let (record, command) = stage.offsets();
            writeln!(
                evidence,
                "{}\t{}\t{}\t{}\t{record}\t{command}\t{}\t{}\t{}\t{}\t{}\t{}",
                *race as u8,
                stage.family().label(),
                String::from_utf8_lossy(&stage.routine()),
                String::from_utf8_lossy(&stage.clip()),
                stage.delay(),
                stage.duration(),
                stage.blend_in(),
                stage.blend_out(),
                stage.loops(),
                stage
                    .data()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            )
            .unwrap();
        }
        for model in [0, 1, 3] {
            println!(
                "Checking original action body {} outfit {model}",
                *race as u8
            );
            let prepared = cache.prepare(*race, Outfit { models: [model; 5] })?;
            for source in &prepared.sources {
                writeln!(
                    sources,
                    "{}\t{}\t{}\t{}",
                    *race as u8, source.path, source.bytes, source.sha256
                )
                .unwrap();
            }
            for stage in actions.stages() {
                let clip = String::from_utf8_lossy(&stage.clip()).into_owned();
                for (index, phase) in [0., 0.5, 1.].into_iter().enumerate() {
                    let name = format!("body{}-model{model}-{clip}-phase{index}", *race as u8);
                    let mesh = match prepared.mesh_action(stage, phase) {
                        Ok(mesh) => mesh,
                        Err(error) => {
                            writeln!(failures, "{name}\t{error}").unwrap();
                            unresolved += 1;
                            continue;
                        }
                    };
                    record(
                        &output,
                        gpu.as_ref(),
                        &prepared,
                        &mesh,
                        &name,
                        index == 1,
                        &mut observations,
                    )?;
                    count += 1;
                }
            }
            for pair in actions
                .stages()
                .windows(2)
                .filter(|p| p[0].family() == p[1].family())
            {
                let from = (&pair[0], 1.);
                let to = (&pair[1], 0.);
                if prepared.mesh_action(from.0, from.1).is_err()
                    || prepared.mesh_action(to.0, to.1).is_err()
                {
                    let name = format!(
                        "body{}-model{model}-{}-{}-blend",
                        *race as u8,
                        String::from_utf8_lossy(&pair[0].clip()),
                        String::from_utf8_lossy(&pair[1].clip())
                    );
                    writeln!(failures, "{name}\tstage-unresolved").unwrap();
                    unresolved += 1;
                    continue;
                }
                for (amount, expected) in [
                    (0., prepared.mesh_action(from.0, from.1)?),
                    (1., prepared.mesh_action(to.0, to.1)?),
                ] {
                    let blended = prepared.mesh_action_transition(from, to, amount)?;
                    if blended.vertices != expected.vertices || blended.indices != expected.indices
                    {
                        return Err("Original action blend endpoint changed".into());
                    }
                }
                let mesh = prepared.mesh_action_transition(from, to, 0.5)?;
                let name = format!(
                    "body{}-model{model}-{}-{}-blend",
                    *race as u8,
                    String::from_utf8_lossy(&pair[0].clip()),
                    String::from_utf8_lossy(&pair[1].clip())
                );
                record(
                    &output,
                    gpu.as_ref(),
                    &prepared,
                    &mesh,
                    &name,
                    true,
                    &mut observations,
                )?;
                count += 1;
            }
            let other = &sets[(body_index + 1) % sets.len()].stages()[0];
            if prepared.mesh_action(other, 0.).is_ok()
                || prepared.mesh_action(&actions.stages()[0], f32::NAN).is_ok()
                || prepared
                    .mesh_action_transition((&actions.stages()[0], 0.), (other, 0.), 0.5)
                    .is_ok()
            {
                return Err("Wrong-body/nonfinite original action accepted".into());
            }
            let mut current = Presentation::new(Arc::clone(&prepared), 7u32);
            if current
                .replace(&mut cache, Outfit { models: [model; 5] }, |p| {
                    p.mesh_action(other, 0.)?;
                    Ok(8)
                })
                .is_ok()
                || !Arc::ptr_eq(current.current(), &prepared)
                || *current.render() != 7
            {
                return Err("Failed action preparation replaced current presentation".into());
            }
        }
    }
    output.write("stages.tsv", evidence.as_bytes())?;
    output.write("sources.tsv", sources.as_bytes())?;
    output.write("observations.tsv", observations.as_bytes())?;
    output.write("unresolved.tsv", failures.as_bytes())?;
    println!("Verified {count} stage/transition poses; {unresolved} unresolved poses retained as failures. Checked exact blend endpoints, wrong-body/nonfinite rejection and failure retention. No gameplay admission or weapon attachment proof.");
    Ok(())
}
fn record(
    output: &Output,
    gpu: Option<&Headless>,
    prepared: &Prepared,
    mesh: &MeshData,
    name: &str,
    side: bool,
    observations: &mut String,
) -> Result<(), String> {
    if mesh.vertices.is_empty()
        || mesh.vertices.len() != prepared.surface().vertices.len()
        || mesh
            .vertices
            .iter()
            .any(|v| v.position.iter().chain(&v.normal).any(|x| !x.is_finite()))
    {
        return Err("Invalid original action geometry".into());
    }
    let Some(gpu) = gpu else {
        writeln!(observations, "{name}\t{}\t-", mesh.vertices.len()).unwrap();
        return Ok(());
    };
    let mut render = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    render.set_unlit(true);
    render.set_fog_enabled(false);
    render.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    render.attach_surface(&gpu.device, &gpu.queue, mesh, prepared.surface())?;
    let direction = if side {
        Vec3::new(1., 0.08, 0.)
    } else {
        Vec3::new(0., 0.08, 1.)
    };
    let (vp, eye) =
        renderer::mesh::frame_bounds_dir(&mesh.bounds().ok_or("Empty pose")?, 1., direction);
    for size in [384, 768] {
        let frame = render.render_offscreen(&gpu.device, &gpu.queue, vp, eye, size, size);
        if frame.non_background_count() < (size * size / 100) as usize {
            return Err("Original action did not rasterize".into());
        }
        let name = format!("{name}-{size}.png");
        output.write(&name, &frame.png_bytes())?;
        writeln!(
            observations,
            "{name}\t{}\t{}",
            mesh.vertices.len(),
            frame.non_background_count()
        )
        .unwrap();
    }
    Ok(())
}
