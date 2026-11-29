//! Closed source assembly snapshots; this tool cannot register a gameplay body.
use asset_cache::{
    character::Locomotion,
    proof_output::Output,
    rig_probe::{self, Candidate},
};
use engine::{mesh::MeshData, surface::MeshSurface};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

fn arguments(args: &[OsString]) -> Result<(Candidate, PathBuf, PathBuf), String> {
    if args.len() != 3 {
        return Err(
            "preview_rig_candidate <em_s99|ef_s99|mit_raw108|gal_raw107|tar_raw93|tar_althead_raw93> <owned-root> <exclusive-target-output>".into(),
        );
    }
    Ok((
        Candidate::parse(args[0].to_str().ok_or("Candidate key must be ASCII")?)?,
        PathBuf::from(&args[1]),
        PathBuf::from(&args[2]),
    ))
}

fn capture(
    gpu: &Headless,
    renderer: &mut MeshRenderer,
    mesh: &MeshData,
    surface: &MeshSurface,
    output: &Output,
    name: &str,
    observations: &mut String,
) -> Result<usize, String> {
    let bounds = mesh.bounds().ok_or("Empty candidate mesh")?;
    if mesh.vertices.iter().any(|v| {
        !v.position
            .iter()
            .chain(&v.normal)
            .chain(&v.color)
            .all(|v| v.is_finite())
    }) {
        return Err("Nonfinite preview mesh".into());
    }
    renderer.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    renderer.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    let mut count = 0;
    for (view, direction) in [
        ("front", Vec3::new(0., 0.08, 1.)),
        ("back", Vec3::new(0., 0.08, -1.)),
        ("side", Vec3::new(1., 0.08, 0.)),
    ] {
        let (vp, eye) = renderer::mesh::frame_bounds_dir(&bounds, 1., direction);
        for side in [384, 768] {
            let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, side, side);
            let visible = frame.non_background_count();
            if visible < (side as usize * side as usize) / 100 {
                return Err(format!("Candidate did not rasterize: {name}/{view}/{side}"));
            }
            let file = format!("{name}-{view}-{side}.png");
            output.write(&file, &frame.png_bytes())?;
            observations.push_str(&format!("{file}\t{visible}\t{}\n", side * side));
            count += 1;
        }
    }
    Ok(count)
}

fn run(candidate: Candidate, requested_root: &Path, requested_output: &Path) -> Result<(), String> {
    // Keep the original root spelling for the closed loader's symlink checks.
    let character = rig_probe::load_owned(requested_root, candidate)?;
    let report = rig_probe::audit(candidate, &character)?;
    let root = requested_root.canonicalize().map_err(|e| e.to_string())?;
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    let surface = character.surface().map_err(|e| e.to_string())?;
    let bind = rig_probe::bind_mesh(&character).map_err(|e| e.to_string())?;
    let output_path = if requested_output.is_absolute() {
        requested_output.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(requested_output)
    };
    let output = Output::create(&output_path, &target, &root)?;
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let mut observations = "file\tvisible_pixels\ttotal_pixels\n".to_owned();
    let mut captures = capture(
        &gpu,
        &mut renderer,
        &bind,
        &surface,
        &output,
        "bind",
        &mut observations,
    )?;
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
                &mut observations,
            )?;
        }
    }
    if captures != 96 {
        return Err("Incomplete closed native matrix".into());
    }
    let mut proof = format!("Closed candidate={}\nGPU {:?}\n{report:#?}\ncaptures={captures}\nFull source SHA/extent checks run before and after decoding by load_owned. Numerical audit includes twenty interpolated/endpoint poses. Sparse seam distances and visible-pixel counts are diagnostics, not anatomical or human acceptance. No gameplay registration, semantic joints, gestures, hand attachments, equipment models, race stats, profile migration or manual acceptance established.\n", candidate.key(), gpu.adapter_info);
    for source in rig_probe::files(candidate) {
        proof.push_str(&format!(
            "source {} bytes={} sha256={}\n",
            source.path, source.bytes, source.sha256
        ));
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.write("proof.txt", proof.as_bytes())?;
    output.verify()?;
    println!(
        "PASS candidate={} assembly={:016x} captures={captures} output={}\n{proof}",
        candidate.key(),
        report.identity,
        output.path().display()
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let (candidate, root, output) = arguments(&std::env::args_os().skip(1).collect::<Vec<_>>())?;
    run(candidate, &root, &output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rig_preview_requires_one_closed_candidate_and_explicit_output() {
        for args in [
            vec![],
            vec!["em_s99"],
            vec!["em_s99", "owned"],
            vec!["unknown", "owned", "out"],
            vec!["ef_s99", "owned", "out", "extra"],
        ] {
            assert!(arguments(&args.into_iter().map(OsString::from).collect::<Vec<_>>()).is_err());
        }
        for key in ["em_s99", "ef_s99"] {
            let (candidate, root, output) =
                arguments(&[key, "owned", "out"].map(OsString::from)).unwrap();
            assert_eq!(candidate.key(), key);
            assert_eq!(root, Path::new("owned"));
            assert_eq!(output, Path::new("out"));
        }
    }

    #[test]
    fn mg_a_preview_arguments_accept_closed_keys_without_admitting_aliases() {
        for (key, expected) in [
            ("mit_raw108", Candidate::MithraRaw108),
            ("gal_raw107", Candidate::GalkaRaw107),
            ("tar_raw93", Candidate::TaruRaw93),
            ("tar_althead_raw93", Candidate::TaruAlternateHeadRaw93),
        ] {
            let (candidate, root, output) = arguments(
                &[key, "/owned path/FFXI", "/target/exclusive output"].map(OsString::from),
            )
            .unwrap();
            assert_eq!(candidate, expected);
            assert_eq!(candidate.key(), key);
            assert_eq!(root, Path::new("/owned path/FFXI"));
            assert_eq!(output, Path::new("/target/exclusive output"));
            for args in [
                vec![key],
                vec![key, "owned"],
                vec![key, "owned", "out", "extra"],
            ] {
                assert!(
                    arguments(&args.into_iter().map(OsString::from).collect::<Vec<_>>()).is_err()
                );
            }
        }
        for key in [
            "mithra",
            "galka",
            "mit_raw107",
            "gal_raw108",
            "MIT_RAW108",
            "GAL_RAW107",
            "../mit_raw108",
            "gal_raw107/",
        ] {
            assert!(
                arguments(&[key, "owned", "out"].map(OsString::from)).is_err(),
                "accepted {key}"
            );
        }
    }
}
