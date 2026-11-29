//! Cache-only assembly proof. Raw clip selectors are not named-action admission.
//! This laboratory does not exercise ScenePet or certify a native scheduler.
use asset_cache::{automaton::Automaton, proof_output::Output, puppetmaster_appearance::Registry};
use engine::{
    mesh::{Bounds, MeshData},
    surface::MeshSurface,
};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{collections::BTreeMap, fmt::Write, path::PathBuf};
use world_core::puppetmaster::Frame;

const CPU_FRACTIONS: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];
const GPU_FRACTIONS: [f32; 3] = [0., 0.5, 1.];
const TAGS: [[u8; 4]; 11] = [
    *b"idl0", *b"btl0", *b"wlk0", *b"run0", *b"at00", *b"at10", *b"at20", *b"ma00", *b"ma10",
    *b"ma20", *b"ded0",
];

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 || !matches!(args[2].to_str(), Some("cpu" | "native")) {
        return Err(
            "verify_puppetmaster_appearance <cache-manifest> <new-target-output> <cpu|native>"
                .into(),
        );
    }
    let manifest = PathBuf::from(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let cache_root = manifest.parent().ok_or("Cache manifest has no directory")?;
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output = Output::create(&PathBuf::from(&args[1]), &target, cache_root)?;
    let registry = Registry::read(&manifest)?;
    if !registry.complete() {
        return Err("Complete 24-assembly registry required".into());
    }
    let mut cpu = "profile\thead\tframe\tidentity\traw_tag\tfraction\tsource_frame\tperiod\trate\tvertices\ttriangles\tmin\tmax\n".to_owned();
    let mut camera_fits = BTreeMap::new();
    let mut cameras = "profile\traw_tag\tfit_min\tfit_max\n".to_owned();
    let mut samples = 0;
    for profile in registry.profiles() {
        let model = registry.get(profile).ok_or("Missing registered profile")?;
        let identity = model.identity()?;
        let encoded = model.encode()?;
        let roundtrip = Automaton::decode(&encoded)?;
        if roundtrip.encode()? != encoded
            || roundtrip.identity()? != identity
            || roundtrip.profile() != profile
            || roundtrip.head() != model.head()
            || roundtrip.frame() != model.frame()
        {
            return Err(format!(
                "Profile {profile}: unstable canonical codec identity"
            ));
        }
        let mut expected_tags = TAGS.to_vec();
        if model.frame() == Frame::Sharpshot {
            expected_tags.extend([*b"wz00", *b"wz10", *b"wz20"]);
        }
        if model.tags() != expected_tags || roundtrip.tags() != expected_tags {
            return Err(format!(
                "Profile {profile}: wrong raw tag set or canonical order"
            ));
        }
        let surface = model.surface()?;
        if surface != roundtrip.surface()? {
            return Err(format!("Profile {profile}: unstable decoded surface"));
        }
        for tag in model.tags() {
            let label = std::str::from_utf8(&tag).map_err(|e| e.to_string())?;
            let period = model.period(tag)?;
            let rate = model.rate(tag)?;
            if !period.is_finite() || period < 0. || !rate.is_finite() || rate <= 0. {
                return Err(format!(
                    "Profile {profile} raw {label}: invalid source timing"
                ));
            }
            let mut tag_fit = Bounds::empty();
            for fraction in CPU_FRACTIONS {
                let source_frame = period * fraction;
                let mesh = model.mesh(tag, source_frame)?;
                validate_mesh(&mesh, &surface)?;
                if mesh != roundtrip.mesh(tag, source_frame)? {
                    return Err(format!(
                        "Profile {profile} raw {label}: unstable decoded pose"
                    ));
                }
                let bounds = mesh.bounds().ok_or("Missing assembly bounds")?;
                tag_fit.extend(bounds.min);
                tag_fit.extend(bounds.max);
                writeln!(cpu, "{profile}\t{}\t{}\t{identity:016x}\t{label}\t{fraction:.2}\t{source_frame:.4}\t{period:.4}\t{rate:.6}\t{}\t{}\t{:?}\t{:?}", model.head().label(), model.frame().label(), mesh.vertices.len(), mesh.triangle_count(), bounds.min, bounds.max).map_err(|e| e.to_string())?;
                samples += 1;
            }
            // One shared fit per profile/raw tag preserves visible source
            // displacement across phases without recentering or scaling poses.
            writeln!(
                cameras,
                "{profile}\t{label}\t{:?}\t{:?}",
                tag_fit.min, tag_fit.max
            )
            .map_err(|e| e.to_string())?;
            camera_fits.insert((profile, tag), tag_fit);
        }
    }
    if samples != 1410 {
        return Err(format!(
            "Expected 1410 all-profile raw-tag poses, observed {samples}"
        ));
    }
    output.write("cpu-poses.tsv", cpu.as_bytes())?;
    output.write("camera-bounds.tsv", cameras.as_bytes())?;
    output.write("scope.txt", concat!(
        "Cache-only 24-assembly laboratory. No owned DAT access. Raw clip tags are provisional selectors, not certified action semantics.\n",
        "Authored camera: for each (profile, raw tag), union actual bounds at source-period fractions 0,0.25,0.5,0.75,1. Reuse this fixed fit for every rendered phase and view. Basic idl0 views share that profile's idl0 union. No mesh normalization, recentering or root correction. Camera fit bounds are in camera-bounds.tsv.\n",
        "Views use front(0,0.08,1), back(0,0.08,-1), side(1,0.08,0), aspect1, and the renderer's explicit frame_bounds_dir policy at384px. Native previews use unlit original textures, no fog, and the authored automaton zero-alpha-only mask (1/255 cutoff) from the derived cache.\n",
        "No ScenePet consumer, runtime timing, gameplay admission, Valkeng association or human fidelity acceptance is claimed.\n"
    ).as_bytes())?;
    if args[2] == "cpu" {
        println!("PASS 24 profiles, {samples} raw-tag poses, stable canonical codecs and actual surfaces. Asset laboratory only; no ScenePet or named-action admission.");
        return Ok(());
    }
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err("Unexpected proof GPU".into());
        }
    }
    output.write(
        "adapter.txt",
        format!("{:?}\n", gpu.adapter_info).as_bytes(),
    )?;
    let mut observations =
        "file\tprofile\traw_tag\tfraction\tsource_frame\tvertices\tvisible_pixels\n".to_owned();
    let mut captures = 0;
    for profile in registry.profiles() {
        let model = registry.get(profile).ok_or("Missing registered profile")?;
        let surface = model.surface()?;
        // Every assembly gets three basic views. Four matching head/frame
        // assemblies additionally get all selected raw tags at three phases.
        let mesh = model.mesh(*b"idl0", model.period(*b"idl0")? * 0.5)?;
        let idle_fit = camera_fits
            .get(&(profile, *b"idl0"))
            .ok_or("Missing fixed idl0 camera fit")?;
        for (view, direction) in [
            ("front", Vec3::new(0., 0.08, 1.)),
            ("back", Vec3::new(0., 0.08, -1.)),
            ("side", Vec3::new(1., 0.08, 0.)),
        ] {
            let name = format!("basic-p{profile}-raw-idl0-phase050-{view}");
            let pixels = capture(&output, &gpu, &mesh, &surface, idle_fit, direction, &name)?;
            writeln!(
                observations,
                "{name}-384.png\t{profile}\tidl0\t0.50\t{:.4}\t{}\t{pixels}",
                model.period(*b"idl0")? * 0.5,
                mesh.vertices.len()
            )
            .map_err(|e| e.to_string())?;
            captures += 1;
        }
        if model.head() as u8 != model.frame() as u8 {
            continue;
        }
        for tag in model.tags() {
            let label = std::str::from_utf8(&tag).map_err(|e| e.to_string())?;
            let tag_fit = camera_fits
                .get(&(profile, tag))
                .ok_or("Missing fixed raw-tag camera fit")?;
            for fraction in GPU_FRACTIONS {
                let source_frame = model.period(tag)? * fraction;
                let mesh = model.mesh(tag, source_frame)?;
                for (view, direction) in [
                    ("front", Vec3::new(0., 0.08, 1.)),
                    ("side", Vec3::new(1., 0.08, 0.)),
                ] {
                    let name = format!(
                        "matching-p{profile}-raw-{label}-phase{:03}-{view}",
                        (fraction * 100.) as u16
                    );
                    let pixels =
                        capture(&output, &gpu, &mesh, &surface, tag_fit, direction, &name)?;
                    writeln!(observations, "{name}-384.png\t{profile}\t{label}\t{fraction:.2}\t{source_frame:.4}\t{}\t{pixels}", mesh.vertices.len()).map_err(|e| e.to_string())?;
                    captures += 1;
                }
            }
        }
    }
    if captures != 354 {
        return Err(format!(
            "Expected 354 actual mesh captures, observed {captures}"
        ));
    }
    output.write("native-frames.tsv", observations.as_bytes())?;
    println!("PASS 24 profiles, {samples} raw-tag poses and {captures} actual native GPU previews. Raw clip labels only; visual inspection and ScenePet proof remain separate.");
    Ok(())
}

fn validate_mesh(mesh: &MeshData, surface: &MeshSurface) -> Result<(), String> {
    if mesh.vertices.is_empty()
        || mesh.indices.is_empty()
        || !mesh.indices.len().is_multiple_of(3)
        || mesh
            .indices
            .iter()
            .any(|&i| i as usize >= mesh.vertices.len())
        || mesh.vertices.iter().any(|v| {
            v.position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .any(|x| !x.is_finite())
        })
        || mesh.vertices.len() != surface.vertices.len()
        || surface.images.is_empty()
        || surface.vertices.iter().any(|v| {
            v.uv.iter().any(|x| !x.is_finite())
                || !v.alpha_cutoff.is_finite()
                || !(0. ..=1.).contains(&v.alpha_cutoff)
                || !v.alpha_mode.valid()
                || v.layer as usize >= surface.images.len()
        })
        || surface.images.iter().any(|image| {
            image.width == 0
                || image.height == 0
                || usize::try_from(u64::from(image.width) * u64::from(image.height))
                    .ok()
                    .and_then(|n| n.checked_mul(4))
                    != Some(image.pixels.len())
        })
    {
        return Err("Invalid actual assembly geometry or surface".into());
    }
    let bounds = mesh.bounds().ok_or("Empty actual assembly bounds")?;
    if bounds.min.iter().chain(&bounds.max).any(|x| !x.is_finite())
        || bounds.size().iter().any(|x| !x.is_finite() || *x < 0.)
        || bounds.size().iter().all(|x| *x == 0.)
    {
        return Err("Invalid actual assembly bounds".into());
    }
    Ok(())
}

fn capture(
    output: &Output,
    gpu: &Headless,
    mesh: &MeshData,
    surface: &MeshSurface,
    camera_fit: &Bounds,
    direction: Vec3,
    name: &str,
) -> Result<usize, String> {
    validate_mesh(mesh, surface)?;
    let mut render = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    // Explicit authored inspection camera and unlit texture policy, not a
    // recovered native light/material/scheduling certificate.
    render.set_unlit(true);
    render.set_fog_enabled(false);
    render.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    render.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    let (vp, eye) = renderer::mesh::frame_bounds_dir(camera_fit, 1., direction);
    let frame = render.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 384, 384);
    let pixels = frame.non_background_count();
    if pixels < 384 * 384 / 1000 {
        return Err(format!("{name}: actual assembly did not rasterize"));
    }
    output.write(&format!("{name}-384.png"), &frame.png_bytes())?;
    Ok(pixels)
}
