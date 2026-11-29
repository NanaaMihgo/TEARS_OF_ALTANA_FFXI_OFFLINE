//! Native original Bow/Wave proof at both supported square capture resolutions.
use asset_cache::{
    original_body,
    original_emote::{Emote, Playback},
    proof_output::Output,
};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("preview_original_emotes <owned-root> <new-target-output>".into());
    }
    let root = PathBuf::from(&args[0]);
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    // Validate the entire source cohort before creating output or GPU resources.
    let playback = original_body::CANDIDATES
        .iter()
        .map(|(_, c)| Playback::load(&root, *c))
        .collect::<Result<Vec<_>, _>>()?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err("Unexpected proof GPU".into());
        }
    }
    let output = Output::create(&PathBuf::from(&args[1]), &target, &root)?;
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let mut observations = "file\tvisible_pixels\tvertices\ttriangles\n".to_owned();
    let mut evidence = format!(
        "GPU {:?}\nOriginal clip/routine proof; no authored joint deformation.\n",
        gpu.adapter_info
    );
    let mut captures = 0;
    for ((race, candidate), playback) in original_body::CANDIDATES.iter().zip(playback) {
        let surface = playback.surface()?;
        for source in playback.sources() {
            writeln!(
                evidence,
                "body={} source={} bytes={} sha256={}",
                *race as u8, source.path, source.bytes, source.sha256
            )
            .unwrap();
        }
        let baseline = playback.mesh(Emote::Bow, 0.)?;
        for emote in Emote::ALL {
            writeln!(
                evidence,
                "body={} emote={} {}",
                *race as u8,
                emote.label(),
                playback.clip_evidence(emote)
            )
            .unwrap();
            for (phase, fraction) in [0., 0.25, 0.5, 0.75, 1.].into_iter().enumerate() {
                let mesh = playback.mesh(emote, fraction)?;
                if mesh.vertices.len() != baseline.vertices.len()
                    || mesh.indices != baseline.indices
                    || mesh
                        .vertices
                        .iter()
                        .any(|v| v.position.iter().chain(&v.normal).any(|x| !x.is_finite()))
                {
                    return Err("Original emote topology/nonfinite pose failure".into());
                }
                let bounds = mesh.bounds().ok_or("Empty original emote mesh")?;
                renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
                renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
                for (view, direction) in [
                    ("front", Vec3::new(0., 0.08, 1.)),
                    ("back", Vec3::new(0., 0.08, -1.)),
                    ("side", Vec3::new(1., 0.08, 0.)),
                ] {
                    let (vp, eye) = renderer::mesh::frame_bounds_dir(&bounds, 1., direction);
                    for size in [384, 768] {
                        let frame =
                            renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, size, size);
                        let visible = frame.non_background_count();
                        if visible < (size * size / 100) as usize {
                            return Err("Original emote did not rasterize".into());
                        }
                        let name = format!(
                            "{}-{}-{phase}-{view}-{size}.png",
                            candidate.key(),
                            emote.label()
                        );
                        output.write(&name, &frame.png_bytes())?;
                        writeln!(
                            observations,
                            "{name}\t{visible}\t{}\t{}",
                            mesh.vertices.len(),
                            mesh.indices.len() / 3
                        )
                        .unwrap();
                        captures += 1;
                    }
                }
            }
        }
    }
    if captures != 240 {
        return Err("Incomplete original emote capture matrix".into());
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.write("evidence.txt", evidence.as_bytes())?;
    println!("PASS 240 native original Bow/Wave captures: 4 bodies × 2 emotes × 5 phases × 3 views × 2 resolutions.");
    println!("Visual inspection remains required. This tool does not enable gameplay or assert wardrobe/action-family completion.");
    Ok(())
}
