//! Closed geometric joint observations, without semantic joint admission.
use asset_cache::{
    character::Locomotion,
    proof_output::Output,
    rig_bind,
    rig_probe::{self, Candidate},
};
use engine::mesh::{Bounds, MeshData};
use engine::surface::MeshSurface;
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{
    ffi::OsString,
    path::{Component, Path, PathBuf},
};

const USAGE: &str = "preview_rig_bind <mit_raw108|gal_raw107|tar_raw93|tar_althead_raw93> <owned-root> <exclusive-target-output>";

fn arguments(args: &[OsString]) -> Result<(Candidate, PathBuf, PathBuf), String> {
    if args.len() != 3 {
        return Err(USAGE.into());
    }
    let candidate = match args[0].to_str() {
        Some("mit_raw108") => Candidate::MithraRaw108,
        Some("gal_raw107") => Candidate::GalkaRaw107,
        Some("tar_raw93") => Candidate::TaruRaw93,
        Some("tar_althead_raw93") => Candidate::TaruAlternateHeadRaw93,
        _ => return Err(USAGE.into()),
    };
    for arg in &args[1..] {
        if arg.is_empty()
            || Path::new(arg)
                .components()
                .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
        {
            return Err(USAGE.into());
        }
    }
    Ok((candidate, (&args[1]).into(), (&args[2]).into()))
}

// Integer palette makes the correspondence to TSV bone indices reproducible.
fn color(index: usize) -> [f32; 3] {
    [73, 151, 199].map(|factor| (64 + (index * factor) % 192) as f32 / 255.)
}

fn box_mesh(mesh: &mut MeshData, center: Vec3, axes: [Vec3; 3], color: [f32; 3]) {
    let [x, y, z] = axes;
    let corners = [
        center - x - y - z,
        center + x - y - z,
        center + x + y - z,
        center - x + y - z,
        center - x - y + z,
        center + x - y + z,
        center + x + y + z,
        center - x + y + z,
    ];
    for [a, b, c, d] in [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [3, 7, 6, 2],
        [0, 4, 7, 3],
        [1, 2, 6, 5],
    ] {
        let [a, b, c, d] = [a, b, c, d].map(|i| corners[i]);
        let normal = (b - a).cross(c - a).normalize().to_array();
        mesh.push_triangle(a.to_array(), b.to_array(), c.to_array(), normal, color);
        mesh.push_triangle(a.to_array(), c.to_array(), d.to_array(), normal, color);
    }
}

fn graph(points: &[[f32; 3]], parents: &[usize], height: f32) -> Result<MeshData, String> {
    if points.is_empty()
        || points.len() > 108
        || points.len() != parents.len()
        || !height.is_finite()
        || height <= 0.
        || points.iter().flatten().any(|x| !x.is_finite())
        || parents
            .iter()
            .enumerate()
            .any(|(i, &p)| if i == 0 { p != 0 } else { p >= i })
    {
        return Err("Invalid closed joint graph".into());
    }
    let mut mesh = MeshData::new();
    for (index, (&point, &parent)) in points.iter().zip(parents).enumerate() {
        let center = Vec3::from_array(point);
        let radius = height * 0.006;
        box_mesh(
            &mut mesh,
            center,
            [Vec3::X * radius, Vec3::Y * radius, Vec3::Z * radius],
            color(index),
        );
        if index == 0 {
            continue;
        }
        let other = Vec3::from_array(points[parent]);
        let delta = center - other;
        let length = delta.length();
        if length <= height * 1e-6 {
            continue; // Coincident origins are not invented branch directions.
        }
        let z = delta / length;
        let reference = if z.dot(Vec3::Y).abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::X
        };
        let x = z.cross(reference).normalize();
        let y = z.cross(x);
        let edge_radius = height * 0.0018;
        box_mesh(
            &mut mesh,
            (center + other) * 0.5,
            [x * edge_radius, y * edge_radius, z * (length * 0.5)],
            color(index).map(|v| v * 0.65),
        );
    }
    validate_mesh(&mesh)?;
    Ok(mesh)
}

fn validate_mesh(mesh: &MeshData) -> Result<(), String> {
    if mesh.indices.is_empty()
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
    {
        return Err("Invalid native observation mesh".into());
    }
    Ok(())
}

fn validate_surface(mesh: &MeshData, surface: &MeshSurface) -> Result<(), String> {
    validate_mesh(mesh)?;
    // observe() first runs rig_probe::audit, including all UV/material/layer
    // checks. character.surface() prepends one white fallback to five pinned
    // source images; check its produced correspondence without confusing counts.
    if surface.vertices.len() != mesh.vertices.len() || surface.images.len() != 6 {
        return Err("Actual body surface correspondence changed".into());
    }
    Ok(())
}

fn legend(count: usize) -> String {
    let mut out = "bone\tvertex_red\tvertex_green\tvertex_blue\n".to_owned();
    for index in 0..count {
        let [r, g, b] = color(index);
        out.push_str(&format!("{index}\t{r:.9}\t{g:.9}\t{b:.9}\n"));
    }
    out
}

fn capture(
    gpu: &Headless,
    renderer: &mut MeshRenderer,
    output: &Output,
    mesh: &MeshData,
    bounds: &Bounds,
    label: &str,
    observations: &mut String,
) -> Result<usize, String> {
    validate_mesh(mesh)?;
    renderer.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    let mut count = 0;
    for (view, direction) in [
        ("front", Vec3::new(0., 0.08, 1.)),
        ("back", Vec3::new(0., 0.08, -1.)),
        ("side", Vec3::new(1., 0.08, 0.)),
    ] {
        let (vp, eye) = renderer::mesh::frame_bounds_dir(bounds, 1., direction);
        for side in [384, 768] {
            let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, side, side);
            let visible = frame.non_background_count();
            // Graph-only coverage is naturally much smaller than a filled body.
            let minimum = if label.ends_with("graph") {
                16
            } else {
                (side * side / 100) as usize
            };
            if visible < minimum {
                return Err(format!(
                    "Native joint observation did not rasterize: {label}/{view}/{side}"
                ));
            }
            let name = format!("{label}-{view}-{side}.png");
            output.write(&name, &frame.png_bytes())?;
            observations.push_str(&format!("{name}\t{visible}\t{}\n", side * side));
            count += 1;
        }
    }
    Ok(count)
}

fn run(candidate: Candidate, requested_root: &Path, requested_output: &Path) -> Result<(), String> {
    // One pinned closed load; all later audits and poses use this same character.
    let character = rig_probe::load_owned(requested_root, candidate)?;
    let report = rig_bind::observe(candidate, &character)?;
    let parents: Vec<_> = report.bones.iter().map(|bone| bone.parent).collect();
    if report.bones.iter().enumerate().any(|(i, b)| b.index != i) {
        return Err("Observation bone index order changed".into());
    }
    let surface = character.surface().map_err(|e| e.to_string())?;
    let bind = rig_probe::bind_mesh(&character).map_err(|e| e.to_string())?;
    let idle = character
        .mesh(Locomotion::Idle, 0.)
        .map_err(|e| e.to_string())?;
    for mesh in [&bind, &idle] {
        validate_surface(mesh, &surface)?;
    }
    let mut bounds = bind.bounds().ok_or("Empty bind body")?;
    for vertex in &idle.vertices {
        bounds.extend(vertex.position);
    }
    let height = bounds.size()[1];
    let root = requested_root.canonicalize().map_err(|e| e.to_string())?;
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output_path = if requested_output.is_absolute() {
        requested_output.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(requested_output)
    };
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err(format!("GPU mismatch: {:?}", gpu.adapter_info));
        }
    }
    let output = Output::create(&output_path, &target, &root)?;
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let mut observations = "file\tvisible_pixels\ttotal_pixels\n".to_owned();
    let mut captures = 0;
    for (label, mut body, pose) in [
        ("bind", bind, None),
        ("idle-start", idle, Some((Locomotion::Idle, 0.))),
    ] {
        let points = rig_bind::joint_positions(candidate, &character, pose)?;
        let markers = graph(&points, &parents, height)?;
        for vertex in &mut body.vertices {
            vertex.color = [0.22; 3];
        }
        body.append(&markers);
        captures += capture(
            &gpu,
            &mut renderer,
            &output,
            &body,
            &bounds,
            &format!("{label}-body-markers"),
            &mut observations,
        )?;
        captures += capture(
            &gpu,
            &mut renderer,
            &output,
            &markers,
            &bounds,
            &format!("{label}-graph"),
            &mut observations,
        )?;
    }
    if captures != 24 {
        return Err("Incomplete native joint observation matrix".into());
    }
    let mut proof = format!(
        "Closed geometric observation candidate={} assembly={:016x} raw_bone_frame={:016x}\nGPU {:?}\ncaptures={captures}\nTwo states (bind and actual Idle0), three views, two resolutions, body-markers and graph-only. All cameras share full body bounds {:?}.\nTexture sampling is DISABLED for these marker overlays: the actual assembled body is gray (vertex RGB 0.22), and the same source surface correspondence is checked in memory. MG-A source-textured captures remain the separate texture proof.\nMarker legend: marker-colors.tsv indexes actual bone rows in observations.tsv; RGB=(64+(index*[73,151,199]) mod192)/255, unlit vertex colors. Each child-to-parent edge uses 0.65 times the child's RGB. Cubes have halfwidth 0.006*body height, edges halfwidth 0.0018*height. Coincident origins have cubes but no invented edge direction. Root has parent 0. Joint graph carries no anatomical names.\nSparse markers and native coverage do not prove semantic hands, left/right, gestures, prop grip, public body admission or race stats.\n",
        candidate.key(),
        report.assembly,
        report.bone_frame,
        gpu.adapter_info,
        bounds
    );
    for source in rig_probe::files(candidate) {
        proof.push_str(&format!(
            "source {} bytes={} sha256={}\n",
            source.path, source.bytes, source.sha256
        ));
    }
    output.write("observations.tsv", report.to_tsv().as_bytes())?;
    output.write("capture-observations.tsv", observations.as_bytes())?;
    output.write("marker-colors.tsv", legend(parents.len()).as_bytes())?;
    if matches!(candidate, Candidate::MithraRaw108 | Candidate::GalkaRaw107) {
        let motion = rig_bind::mg_motion_observations(candidate, &character)?;
        output.write("motion-observations.tsv", motion.as_bytes())?;
    } else if matches!(
        candidate,
        Candidate::TaruRaw93 | Candidate::TaruAlternateHeadRaw93
    ) {
        let motion = rig_bind::tar_motion_observations(candidate, &character)?;
        output.write("motion-observations.tsv", motion.as_bytes())?;
    }
    output.write("proof.txt", proof.as_bytes())?;
    output.verify()?;
    println!(
        "PASS geometric observation candidate={} assembly={:016x} frame={:016x} captures={captures} output={}",
        candidate.key(),
        report.assembly,
        report.bone_frame,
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
    fn mg_b0_closed_arguments_reject_before_source_access() {
        for (key, candidate) in [
            ("mit_raw108", Candidate::MithraRaw108),
            ("gal_raw107", Candidate::GalkaRaw107),
            ("tar_raw93", Candidate::TaruRaw93),
            ("tar_althead_raw93", Candidate::TaruAlternateHeadRaw93),
        ] {
            let parsed =
                arguments(&[key, "/owned path/FFXI", "target/new-output"].map(OsString::from))
                    .unwrap();
            assert_eq!(
                parsed,
                (
                    candidate,
                    PathBuf::from("/owned path/FFXI"),
                    PathBuf::from("target/new-output")
                )
            );
        }
        for args in [
            vec![],
            vec!["mit_raw108"],
            vec!["mit_raw108", "owned"],
            vec!["mit_raw108", "owned", "out", "extra"],
            vec!["em_s99", "owned", "out"],
            vec!["ef_s99", "owned", "out"],
            vec!["mithra", "owned", "out"],
            vec!["MIT_RAW108", "owned", "out"],
            vec!["../gal_raw107", "owned", "out"],
            vec!["gal_raw107", "", "out"],
            vec!["gal_raw107", "owned", ""],
            vec!["gal_raw107", "owned/../FFXI", "out"],
            vec!["gal_raw107", "owned", "target/../out"],
        ] {
            assert!(
                arguments(&args.iter().map(OsString::from).collect::<Vec<_>>()).is_err(),
                "accepted {args:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn mg_b0_candidate_non_utf8_rejected_but_root_preserved() {
        use std::os::unix::ffi::OsStringExt;
        let root = OsString::from_vec(vec![b'/', b'o', 0xff]);
        let parsed = arguments(&["mit_raw108".into(), root.clone(), "target/out".into()]).unwrap();
        assert_eq!(parsed.1.as_os_str(), root.as_os_str());
        assert!(arguments(&[OsString::from_vec(vec![0xff]), root, "out".into()]).is_err());
    }

    #[test]
    fn mg_b0_marker_geometry_preserves_origins_edges_and_unit_normals() {
        let points = [[0., 0., 0.], [1., 2., 3.], [1., 2., 3.]];
        let mesh = graph(&points, &[0, 0, 1], 4.).unwrap();
        assert_eq!(mesh.triangle_count(), 4 * 12); // Three cubes, one nonzero edge.
        assert_eq!(mesh.vertices.len(), 4 * 36);
        assert!(mesh
            .vertices
            .iter()
            .all(|v| (Vec3::from_array(v.normal).length() - 1.).abs() < 1e-5));
        for (index, origin) in points.iter().enumerate() {
            let vertices: Vec<_> = mesh
                .vertices
                .iter()
                .filter(|v| v.color == color(index))
                .collect();
            assert_eq!(vertices.len(), 36);
            let mut bounds = Bounds::empty();
            for v in vertices {
                bounds.extend(v.position);
            }
            assert!(Vec3::from_array(bounds.center()).distance(Vec3::from_array(*origin)) < 1e-6);
        }
        let mut palette = std::collections::BTreeSet::new();
        for index in 0..108 {
            assert!(palette.insert(color(index).map(f32::to_bits)));
        }
        assert_eq!(legend(108).lines().count(), 109);
    }

    #[test]
    fn mg_b0_marker_geometry_rejects_bad_graphs_and_nonfinite_inputs() {
        for (points, parents, height) in [
            (vec![], vec![], 1.),
            (vec![[0.; 3]], vec![], 1.),
            (vec![[0.; 3]], vec![1], 1.),
            (vec![[0.; 3]; 2], vec![0, 1], 1.),
            (vec![[0.; 3]; 2], vec![0, 2], 1.),
            (vec![[f32::NAN; 3]], vec![0], 1.),
            (vec![[0.; 3]], vec![0], f32::INFINITY),
            (vec![[0.; 3]], vec![0], 0.),
            (vec![[0.; 3]; 109], vec![0; 109], 1.),
        ] {
            assert!(graph(&points, &parents, height).is_err());
        }
    }

    #[test]
    fn mg_b0_surface_mapping_accepts_fallback_plus_five_source_images() {
        use engine::surface::{AlphaMode, RgbaImage, SurfaceVertex};
        let mut mesh = MeshData::new();
        mesh.push_triangle([0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [1.; 3]);
        let surface = MeshSurface {
            repeat: false,
            images: vec![
                RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4]
                };
                6
            ],
            vertices: vec![
                SurfaceVertex {
                    uv: [0., 1.],
                    layer: 5,
                    alpha_cutoff: 0.5,
                    alpha_mode: AlphaMode::OPAQUE,
                    opacity: 1.,
                };
                3
            ],
        };
        validate_surface(&mesh, &surface).unwrap();
        let mut wrong_count = surface.clone();
        wrong_count.images.pop();
        assert!(validate_surface(&mesh, &wrong_count).is_err());
        wrong_count
            .images
            .extend(surface.images[..2].iter().cloned());
        assert!(validate_surface(&mesh, &wrong_count).is_err());
        let mut wrong_vertices = surface;
        wrong_vertices.vertices.pop();
        assert!(validate_surface(&mesh, &wrong_vertices).is_err());
    }
}
