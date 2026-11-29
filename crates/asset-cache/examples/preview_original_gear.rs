//! Closed original model composition, cache reuse and failure-retention proof.
use asset_cache::{
    character::Locomotion,
    original_body,
    original_gear::{artifact_armor_model, Cache, Outfit, Presentation},
    proof_output::Output,
};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3
        || !matches!(
            args[2].to_str(),
            Some("audit" | "native" | "artifacts" | "endpoints")
        )
    {
        return Err("preview_original_gear <owned-root> <new-target-output> <audit|native|artifacts|endpoints>".into());
    }
    let mode = args[2].to_str().unwrap();
    let root = PathBuf::from(&args[0]);
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let mut cache = Cache::open(&root)?;
    let mut cases = Vec::new();
    let mut evidence = "case\trace\tmodels\twaist\thidden_faces\tvertices\n".to_owned();
    let mut sources = "case\tpath\tbytes\tsha256\n".to_owned();
    let mut artifacts = "body\titem\tjob\tslot\tmodel\tpolicy\tpath\tsha256\n".to_owned();
    for (race, _) in original_body::CANDIDATES {
        let base = cache.prepare(race, Outfit::BASE)?;
        let mut active = Presentation::new(Arc::clone(&base), 1u32);
        for slot in 0..5 {
            for model in [0, 1, 2, 3, 16] {
                let mut outfit = Outfit::BASE;
                outfit.models[slot] = model;
                let name = format!("body{}-slot{slot}-model{model}", race as u8);
                let p = cache
                    .prepare(race, outfit)
                    .map_err(|e| format!("{name}: {e}"))?;
                if !Arc::ptr_eq(&p, &cache.prepare(race, outfit)?) {
                    return Err("Compositions not shared".into());
                }
                cases.push((name, p, false));
            }
        }
        for (name, models) in [
            ("mixed", [2, 1, 3, 3, 1]),
            ("robe", [0, 3, 1, 1, 1]),
            ("set16", [16; 5]),
        ] {
            let p = cache.prepare(race, Outfit { models })?;
            cases.push((format!("body{}-{name}", race as u8), p, true));
        }
        for step in world_core::artifact_chains::tables() {
            if let Some((slot, model)) = artifact_armor_model(step.item) {
                let mut outfit = Outfit::BASE;
                outfit.models[slot as usize - 1] = model;
                let p = cache.prepare(race, outfit).map_err(|e| {
                    format!(
                        "AF body{} {} {}: {e}",
                        race as u8,
                        step.chain.key(),
                        step.piece.key()
                    )
                })?;
                let source = p.sources[slot as usize];
                writeln!(
                    artifacts,
                    "{}\t{}\t{}\t{}\t{model}\tauthored-original-model\t{}\t{}",
                    race as u8,
                    step.item as u32,
                    step.chain.key(),
                    step.piece.key(),
                    source.path,
                    source.sha256
                )
                .unwrap();
                cases.push((
                    format!(
                        "body{}-af-{}-{}",
                        race as u8,
                        step.chain.key(),
                        step.piece.key()
                    ),
                    p,
                    false,
                ));
            }
        }
        for (job, model) in [
            ("war", 64),
            ("mnk", 66),
            ("whm", 68),
            ("blm", 70),
            ("rdm", 72),
            ("thf", 74),
        ] {
            let p = cache
                .prepare(race, Outfit { models: [model; 5] })
                .map_err(|e| format!("AF body{} {job} set: {e}", race as u8))?;
            cases.push((format!("body{}-af-{job}-set", race as u8), p, true));
        }
        let previous = Arc::clone(active.current());
        if active
            .replace(&mut cache, Outfit { models: [65535; 5] }, |_| Ok(2))
            .is_ok()
            || !Arc::ptr_eq(&previous, active.current())
            || *active.render() != 1
        {
            return Err("Failed model resolution changed current presentation".into());
        }
        if active
            .replace(&mut cache, Outfit { models: [1; 5] }, |_| {
                Err("injected GPU preparation failure".into())
            })
            .is_ok()
            || !Arc::ptr_eq(&previous, active.current())
            || *active.render() != 1
        {
            return Err("Failed render preparation changed current presentation".into());
        }
        active.replace(&mut cache, Outfit { models: [1; 5] }, |_| Ok(3))?;
        if *active.render() != 3 || Arc::ptr_eq(active.current(), &previous) {
            return Err("Equip commit failed".into());
        }
        active.replace(&mut cache, Outfit::BASE, |_| Ok(4))?;
        if *active.render() != 4 || !Arc::ptr_eq(active.current(), &base) {
            return Err("Unequip/cache reuse failed".into());
        }
    }
    if mode == "artifacts" {
        cases.retain(|(name, _, _)| name.contains("-af-"));
    }
    if mode == "endpoints" {
        cases.retain(|(name, _, mixed)| *mixed && !name.contains("-af-"));
    }
    for (name, p, _) in &cases {
        let m = p.mesh(Locomotion::Idle, 0.)?;
        writeln!(
            evidence,
            "{name}\t{}\t{:?}\t{}\t{}\t{}",
            p.race() as u8,
            p.outfit().models,
            p.waist_variant,
            p.hidden_faces,
            m.vertices.len()
        )
        .unwrap();
        for s in &p.sources {
            writeln!(sources, "{name}\t{}\t{}\t{}", s.path, s.bytes, s.sha256).unwrap();
        }
    }
    let output = Output::create(&PathBuf::from(&args[1]), &target, &root)?;
    output.write("compositions.tsv", evidence.as_bytes())?;
    output.write("sources.tsv", sources.as_bytes())?;
    output.write("artifact-armor.tsv", artifacts.as_bytes())?;
    if args[2] == "audit" {
        println!("PASS {} compositions; {} shared decoded pieces; model and render failure retention; equip/unequip reuse. No gameplay admission.",cases.len(),cache.decoded_piece_count());
        return Ok(());
    }
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err("Unexpected proof GPU".into());
        }
    }
    let mut observations = "file\tvisible_pixels\tvertices\n".to_owned();
    let mut count = 0;
    for (name, p, mixed) in &cases {
        let states: &[(Locomotion, &str)] = if mode == "endpoints" {
            &[(Locomotion::Downed, "downed-end")]
        } else if *mixed {
            &[
                (Locomotion::Idle, "idle"),
                (Locomotion::Walk, "walk"),
                (Locomotion::Run, "run"),
                (Locomotion::Rest, "rest"),
                (Locomotion::Downed, "downed"),
            ]
        } else {
            &[(Locomotion::Idle, "idle")]
        };
        for (state, label) in states {
            let mesh = p.mesh(
                *state,
                if *state == Locomotion::Downed {
                    1.
                } else {
                    0.5
                },
            )?;
            // A fresh renderer is completely prepared before it is used. The
            // runtime can retain its old renderer until this preparation ends.
            let mut render = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            render.set_unlit(true);
            render.set_fog_enabled(false);
            render.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            render.attach_surface(&gpu.device, &gpu.queue, &mesh, p.surface())?;
            let bounds = mesh.bounds().ok_or("Empty composed bounds")?;
            let views: &[_] = if *mixed {
                &[
                    ("front", Vec3::new(0., 0.08, 1.)),
                    ("back", Vec3::new(0., 0.08, -1.)),
                    ("side", Vec3::new(1., 0.08, 0.)),
                ]
            } else {
                &[("front", Vec3::new(0., 0.08, 1.))]
            };
            for (view, direction) in views {
                let (vp, eye) = renderer::mesh::frame_bounds_dir(&bounds, 1., *direction);
                for size in [384, 768] {
                    let f = render.render_offscreen(&gpu.device, &gpu.queue, vp, eye, size, size);
                    if f.non_background_count() < (size * size / 100) as usize {
                        return Err("Composed outfit did not rasterize".into());
                    }
                    let file = format!("{name}-{label}-{view}-{size}.png");
                    output.write(&file, &f.png_bytes())?;
                    writeln!(
                        observations,
                        "{file}\t{}\t{}",
                        f.non_background_count(),
                        mesh.vertices.len()
                    )
                    .unwrap();
                    count += 1;
                }
            }
        }
    }
    output.write("observations.tsv", observations.as_bytes())?;
    println!("PASS {count} native composition captures. Visual inspection required; item mappings and gameplay admission remain gated.");
    Ok(())
}
