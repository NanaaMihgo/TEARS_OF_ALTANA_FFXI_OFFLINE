//! Offscreen proof of the creation-preview ("dancer") runtime model: every race
//! posed at four performance times through its own baked camera 0, plus a
//! fixed front view and an alternate face/hair front view, plus front and
//! head views of the faces with per-face rules (Hume M 5/7 and Hume F 5/6
//! second variant, Elvaan M 6 and Galka 5/7 single-sided hair).
//! `preview_creation_dancer <cache-dir> <new-target-output>`.
use asset_cache::{
    creation_preview::{self, Mode, Preview, PreviewCamera, RACES},
    proof_output::Output,
};
use glam::{Mat4, Vec3};
use renderer::{mesh::MeshRenderer, Headless};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

fn view_proj(c: &PreviewCamera) -> (Mat4, Vec3) {
    let eye = Vec3::from(c.eye);
    let view = Mat4::look_to_rh(eye, Vec3::from(c.forward), Vec3::from(c.up));
    let proj = renderer::perspective(c.fov_y, WIDTH as f32 / HEIGHT as f32, 0.05, 500.0);
    (proj * view, eye)
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("preview_creation_dancer <cache-dir> <new-target-output>".into());
    }
    let caches = PathBuf::from(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    // Validate every race cache before creating output or GPU resources.
    let previews = (0..RACES)
        .map(|race| {
            let cache = creation_preview::read(&caches.join(creation_preview::file_name(race)))?;
            Preview::new(cache, 0, 0)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let output = Output::create(&PathBuf::from(&args[1]), &target, &caches)?;
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let mut observations = "file\trace\tface\thair\tt\tvisible_pixels\tvertices\ttriangles\troot\teye\teye_root_distance\tfov_deg\n".to_owned();
    let mut captures = 0;
    let mut expected = 0;
    for (race, mut preview) in previews.into_iter().enumerate() {
        let len = preview.performance_length();
        let mut record = |renderer: &mut MeshRenderer,
                          preview: &Preview,
                          name: String,
                          t: f32,
                          camera: PreviewCamera|
         -> Result<(), String> {
            let (vp, eye) = view_proj(&camera);
            let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, WIDTH, HEIGHT);
            let visible = frame.non_background_count();
            if visible < (WIDTH * HEIGHT / 400) as usize {
                return Err(format!("{name}: the preview did not rasterize"));
            }
            output.write(&name, &frame.png_bytes())?;
            let root = preview.root(t, Mode::Performance);
            let d = Vec3::from(root).distance(Vec3::from(camera.eye));
            writeln!(
                observations,
                "{name}\t{race}\t{}\t{}\t{t:.3}\t{visible}\t{}\t{}\t{root:.3?}\t{:.3?}\t{d:.3}\t{:.2}",
                preview.face(),
                preview.hair(),
                renderer.upload_stats().source_vertices,
                renderer.triangle_count(),
                camera.eye,
                camera.fov_y.to_degrees()
            )
            .unwrap();
            captures += 1;
            Ok(())
        };

        let mesh = preview.pose(0.0, Mode::Performance)?;
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &preview.surface()?)?;
        for (phase, fraction) in [0.0f32, 0.25, 0.5, 0.75].into_iter().enumerate() {
            let t = fraction * len;
            let mesh = preview.pose(t, Mode::Performance)?;
            renderer.update_dynamic(&gpu.queue, &mesh)?;
            let camera = preview.camera(0, t)?;
            record(
                &mut renderer,
                &preview,
                format!("race{race}-cam0-{phase}.png"),
                t,
                camera,
            )?;
        }
        // Fixed front view at t = 0: horizontal toward the camera-0 eye.
        let front = |preview: &Preview| -> Result<(PreviewCamera, f32), String> {
            let mesh = preview.pose(0.0, Mode::Performance)?;
            let b = mesh.bounds().ok_or("empty preview mesh")?;
            let c0 = preview.camera(0, 0.0)?;
            let center = Vec3::from(b.center());
            let mut dir = Vec3::from(c0.eye) - center;
            dir.y = 0.0;
            let dir = dir.normalize_or(Vec3::Z);
            let height = b.size()[1];
            let fov = 30f32.to_radians();
            let dist = 0.65 * height / (0.5 * fov).tan();
            Ok((
                PreviewCamera {
                    eye: (center + dir * dist).into(),
                    forward: (-dir).into(),
                    up: [0., 1., 0.],
                    fov_y: fov,
                },
                0.0,
            ))
        };
        let mesh = preview.pose(0.0, Mode::Performance)?;
        renderer.update_dynamic(&gpu.queue, &mesh)?;
        let (camera, t) = front(&preview)?;
        record(
            &mut renderer,
            &preview,
            format!("race{race}-front.png"),
            t,
            camera,
        )?;
        // Face close-up: centred on the head, looking against the eyes'
        // mean normal.
        let parts = preview.parts();
        let mut head_bounds = engine::mesh::Bounds::empty();
        let (mut eye_normal, mut eye_center, mut eyes) = (Vec3::ZERO, Vec3::ZERO, 0.0);
        for part in parts.iter().filter(|p| p.head) {
            for v in &mesh.vertices[part.vertices.clone()] {
                head_bounds.extend(v.position);
                if part.material.starts_with("eyeCHG") {
                    eye_normal += Vec3::from(v.normal);
                    eye_center += Vec3::from(v.position);
                    eyes += 1.0;
                }
            }
        }
        if eyes == 0.0 || head_bounds.is_empty() {
            return Err(format!("race {race}: no eye parts on the head"));
        }
        let size = Vec3::from(head_bounds.size()).max_element();
        let dir = eye_normal.normalize_or(Vec3::Z);
        let target = 0.5 * (Vec3::from(head_bounds.center()) + eye_center / eyes);
        record(
            &mut renderer,
            &preview,
            format!("race{race}-head.png"),
            0.0,
            PreviewCamera {
                eye: (target + dir * (2.2 * size)).into(),
                forward: (-dir).into(),
                up: [0., 1., 0.],
                fov_y: 30f32.to_radians(),
            },
        )?;
        // Alternate face and hair: topology changes, so upload again.
        preview.set_face(5)?;
        preview.set_hair(1)?;
        let mesh = preview.pose(0.0, Mode::Performance)?;
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &preview.surface()?)?;
        let (camera, t) = front(&preview)?;
        record(
            &mut renderer,
            &preview,
            format!("race{race}-front-face5-hair1.png"),
            t,
            camera,
        )?;
        // Faces with per-face rules, hair 0: front and head views.
        let special: &[u32] = match race {
            0 => &[5, 7],
            1 => &[5, 6],
            2 => &[6],
            7 => &[5, 7],
            _ => &[],
        };
        expected += 2 * special.len();
        preview.set_hair(0)?;
        for &face in special {
            preview.set_face(face)?;
            let mesh = preview.pose(0.0, Mode::Performance)?;
            renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &preview.surface()?)?;
            let (camera, t) = front(&preview)?;
            record(
                &mut renderer,
                &preview,
                format!("race{race}-front-face{face}.png"),
                t,
                camera,
            )?;
            let mut hb = engine::mesh::Bounds::empty();
            for part in preview.parts().iter().filter(|p| p.head) {
                for v in &mesh.vertices[part.vertices.clone()] {
                    hb.extend(v.position);
                }
            }
            let size = Vec3::from(hb.size()).max_element();
            let target = Vec3::from(hb.center());
            let dir = (Vec3::from(camera.eye) - target).normalize_or(Vec3::Z);
            record(
                &mut renderer,
                &preview,
                format!("race{race}-head-face{face}.png"),
                0.0,
                PreviewCamera {
                    eye: (target + dir * (2.2 * size)).into(),
                    forward: (-dir).into(),
                    up: [0., 1., 0.],
                    fov_y: 30f32.to_radians(),
                },
            )?;
        }
        preview.set_face(5)?;
        preview.set_hair(1)?;
        let mesh = preview.pose(0.0, Mode::Performance)?;
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &preview.surface()?)?;
        let (camera, _) = front(&preview)?;
        // Idle loop through the same fixed front framing.
        let mesh = preview.pose(1.0, Mode::Idle)?;
        renderer.update_dynamic(&gpu.queue, &mesh)?;
        let b = mesh.bounds().ok_or("empty idle mesh")?;
        let (vp, eye) = renderer::mesh::frame_bounds_dir(
            &b,
            WIDTH as f32 / HEIGHT as f32,
            Vec3::from(camera.eye) - Vec3::from(b.center()),
        );
        let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, WIDTH, HEIGHT);
        let name = format!("race{race}-idle.png");
        output.write(&name, &frame.png_bytes())?;
        writeln!(
            observations,
            "{name}\t{race}\t5\t1\t1.000\t{}\t{}\t{}\t-\t-\t-\t-",
            frame.non_background_count(),
            mesh.vertices.len(),
            mesh.triangle_count()
        )
        .unwrap();
        captures += 1;
    }
    if captures != RACES * 8 + expected {
        return Err("Incomplete creation preview capture matrix".into());
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.write(
        "evidence.txt",
        format!(
            "GPU {:?}\nUnlit, base textures x material colour; camera 0 uses the baked eye, axes and vertical FOV.\n",
            gpu.adapter_info
        )
        .as_bytes(),
    )?;
    println!(
        "PASS {captures} creation preview captures: {RACES} races × (4 camera-0 times + front + head + alternate face/hair + idle) + {expected} per-face-rule views."
    );
    println!("Visual inspection remains required.");
    Ok(())
}
