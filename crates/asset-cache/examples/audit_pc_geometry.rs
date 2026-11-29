//! PC body geometry audit for all eight races under the client's rules.
//!
//! For each race: assemble the default body through the original gear tables,
//! pose idle frame 0, check bindings/weights/finite output/mirror symmetry,
//! semantic point placement and the weapon bone block, then render front and
//! side views with semantic point markers. A montage at one shared camera and
//! the medium actor scale shows relative sizes. Read-only; no gameplay change.
use asset_cache::{
    pc_geometry::{self, Body, Tables},
    proof_output::Output,
};
use engine::{
    mesh::{Bounds, MeshData, MeshVertex},
    surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
};
use formats::{
    pc_tables::LookRace,
    skeleton::{point, BodySize},
};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, offscreen::OffscreenFrame, Headless};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
};

/// Source (Y down, X forward) to engine presentation, as the skinning does.
fn presentation(v: Vec3) -> Vec3 {
    Vec3::new(v.z, -v.y, v.x)
}

/// Append a small cube at `at` (engine coordinates) on a solid marker layer.
fn marker(mesh: &mut MeshData, surface: &mut MeshSurface, at: Vec3, size: f32, layer: u32) {
    let corners: Vec<Vec3> = (0..8)
        .map(|i| {
            at + size
                * Vec3::new(
                    if i & 1 == 0 { -1. } else { 1. },
                    if i & 2 == 0 { -1. } else { 1. },
                    if i & 4 == 0 { -1. } else { 1. },
                )
        })
        .collect();
    const FACES: [[usize; 4]; 6] = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    for f in FACES {
        for tri in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
            for i in tri {
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.vertices.push(MeshVertex::new(
                    corners[i].to_array(),
                    [0., 1., 0.],
                    [1., 1., 1.],
                ));
                surface.vertices.push(SurfaceVertex {
                    uv: [0.5, 0.5],
                    layer,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::OPAQUE,
                    opacity: 1.,
                });
            }
        }
    }
}

fn scaled(mesh: &MeshData, s: f32) -> MeshData {
    let mut out = mesh.clone();
    for v in &mut out.vertices {
        v.position = (Vec3::from_array(v.position) * s).to_array();
    }
    out
}

fn label(race: LookRace) -> &'static str {
    match race {
        LookRace::HumeMale => "hume-m",
        LookRace::HumeFemale => "hume-f",
        LookRace::ElvaanMale => "elvaan-m",
        LookRace::ElvaanFemale => "elvaan-f",
        LookRace::TarutaruMale => "taru-m",
        LookRace::TarutaruFemale => "taru-f",
        LookRace::Mithra => "mithra",
        LookRace::Galka => "galka",
    }
}

fn blit(dst: &mut OffscreenFrame, src: &OffscreenFrame, x0: u32, y0: u32) {
    for y in 0..src.height {
        let s = (y * src.bytes_per_row) as usize;
        let d = ((y0 + y) * dst.bytes_per_row + x0 * 4) as usize;
        dst.pixels[d..d + src.width as usize * 4]
            .copy_from_slice(&src.pixels[s..s + src.width as usize * 4]);
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("audit_pc_geometry <owned-root> <new-target-output>".into());
    }
    let root = PathBuf::from(&args[0]);
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;

    // Assemble and audit every race before creating output or GPU resources.
    let tables = Tables::open(&root)?;
    let mut bodies = Vec::new();
    let mut report = String::from(
        "race\tbones\tparts\tvertices\tinfluences\tkind0\tkind1\tkind2\tkind3\tkind0_parts\tmirrored_parts\tsymmetry_error\theight\tscale_s\tscale_m\tscale_l\thand_err_r\thand_err_l\tweapon_hand_err_r\tweapon_hand_err_l\tfoot_r\tfoot_l\tcamera_focus\thead_point\thit_min\thit_max\toverhead\tcollision_radius\tfree_bones\tshield_root_level\tmain0_bones\tsub0_bones\tranged0_bones\tmain0_class\tresult\n",
    );
    let mut sources = String::from("race\tlabel\tfile_id\tpath\n");
    let mut failed = 0;
    for race in LookRace::ALL {
        let body = Body::load_default(&root, &tables, race)?;
        let r = pc_geometry::audit(&body)?;
        let list = |v: &[usize]| v.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
        writeln!(
            report,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.4}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{:?}\t{}",
            label(race),
            r.bones,
            r.parts,
            r.vertices,
            r.influences,
            r.kind_counts[0],
            r.kind_counts[1],
            r.kind_counts[2],
            r.kind_counts[3],
            r.kind_zero_parts
                .iter()
                .map(|(s, t)| format!("{s:?}:{}", String::from_utf8_lossy(t)))
                .collect::<Vec<_>>()
                .join(","),
            r.mirrored_parts,
            r.symmetry_error,
            r.height,
            r.scales[0],
            r.scales[1],
            r.scales[2],
            r.hand_error[0],
            r.hand_error[1],
            r.weapon_hand_error[0],
            r.weapon_hand_error[1],
            r.foot_height[0],
            r.foot_height[1],
            r.focus_height,
            r.head_height,
            r.hit_height[0],
            r.hit_height[1],
            r.overhead_height,
            r.collision_radius,
            list(&r.free_bones),
            r.shield_root_level,
            list(&r.weapon_model_bones[0]),
            list(&r.weapon_model_bones[1]),
            list(&r.weapon_model_bones[2]),
            r.weapon_class,
            if r.passed() {
                "PASS".to_owned()
            } else {
                format!("FAIL {}", r.failures.join("; "))
            }
        )
        .unwrap();
        for s in &body.sources {
            writeln!(
                sources,
                "{}\t{}\t{}\t{}",
                label(race),
                s.label,
                s.file_id,
                s.path
            )
            .unwrap();
        }
        if !r.passed() {
            failed += 1;
            eprintln!("{}: {}", label(race), r.failures.join("; "));
        }
        bodies.push(body);
    }

    let gpu = Headless::new().ok_or("GPU unavailable")?;
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        if !gpu.adapter_info.name.contains(&expected) {
            return Err("Unexpected proof GPU".into());
        }
    }
    let output = Output::create(&PathBuf::from(&args[1]), &target, &root)?;
    output.write("report.tsv", report.as_bytes())?;
    output.write("sources.tsv", sources.as_bytes())?;

    let views = [
        ("front", Vec3::new(0., 0.08, 1.)),
        ("side", Vec3::new(1., 0.08, 0.)),
    ];
    let mut prepared = Vec::new();
    let mut shared = Bounds::empty();
    for body in &bodies {
        let pose = body.idle_pose()?;
        let (mut mesh, mut surface) = body.render(&pose)?;
        let layer = surface.images.len() as u32;
        surface.images.push(RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255, 32, 32, 255],
        });
        let height = mesh.bounds().ok_or("Empty body")?.size()[1];
        let size = 0.012 * height.max(1.);
        let mut points: Vec<Vec3> = [
            point::RIGHT_FOOT,
            point::LEFT_FOOT,
            point::RIGHT_HAND,
            point::LEFT_HAND,
        ]
        .into_iter()
        .map(|i| body.point(&pose, i))
        .collect::<Result<_, _>>()?;
        // Camera focus as the client uses it: 0.91 of the joint height.
        points.push(body.point(&pose, point::CAMERA_FOCUS)? * 0.91);
        for p in points {
            marker(&mut mesh, &mut surface, presentation(p), size, layer);
        }
        let scale = body.scale(BodySize::Medium);
        let m = scaled(&mesh, scale);
        let b = m.bounds().ok_or("Empty body")?;
        shared.extend(b.min);
        shared.extend(b.max);
        prepared.push((body.race, mesh, surface, scale));
    }
    // Lay the montage camera across the tallest body for every race.
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let tile = 320u32;
    let mut montage = OffscreenFrame {
        width: tile * 8,
        height: tile * 2,
        bytes_per_row: tile * 8 * 4,
        pixels: vec![0; (tile * 8 * tile * 2 * 4) as usize],
    };
    let mut observations = String::from("file\tvisible_pixels\tvertices\n");
    for (column, (race, mesh, surface, scale)) in prepared.iter().enumerate() {
        renderer.upload_dynamic(&gpu.device, &gpu.queue, mesh);
        renderer.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
        let bounds = mesh.bounds().ok_or("Empty body")?;
        for (view, direction) in views {
            let (vp, eye) = renderer::mesh::frame_bounds_dir(&bounds, 1., direction);
            let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 768, 768);
            let visible = frame.non_background_count();
            if visible < 768 * 768 / 100 {
                return Err(format!("{} {view} did not rasterize", label(*race)));
            }
            let name = format!("{}-idle0-{view}-768.png", label(*race));
            output.write(&name, &frame.png_bytes())?;
            writeln!(observations, "{name}\t{visible}\t{}", mesh.vertices.len()).unwrap();
        }
        // Shared camera at the medium actor scale.
        let m = scaled(mesh, *scale);
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &m);
        renderer.attach_surface(&gpu.device, &gpu.queue, &m, surface)?;
        for (row, (_, direction)) in views.iter().enumerate() {
            let (vp, eye) = renderer::mesh::frame_bounds_dir(&shared, 1., *direction);
            let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, tile, tile);
            blit(
                &mut montage,
                &frame,
                column as u32 * tile,
                row as u32 * tile,
            );
        }
    }
    output.write("montage-medium-scale.png", &montage.png_bytes())?;
    output.write("observations.tsv", observations.as_bytes())?;
    if failed != 0 {
        return Err(format!(
            "{failed} race(s) failed the geometry audit; see report.tsv"
        ));
    }
    println!(
        "PASS 8 races: bindings, weights, finite idle pose, mirror symmetry, semantic points and weapon bone block; 16 views + montage written. Visual inspection required; no gameplay admission."
    );
    Ok(())
}
