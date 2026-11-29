//! Explicit owned-data candidate-to-production-batch GPU probe. No live owner
//! admission, native depth readback or native pixel-equivalence claim.
use super::*;
use asset_cache::original_emote_particle::weather::{
    lightning::Coverage,
    lightning_candidate::{Answer, Candidate, Input, Progress},
    Camera, DrawGroup,
};

#[test]
fn committed_owned_wez4_frame_reaches_weather_batches_on_gpu() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let mut candidate = Candidate::probe_owned_wez4(std::path::Path::new(&root), 123).unwrap();
    assert!(candidate.frame(0, 10000, 1.).is_err());
    let mut input = Input {
        tick: 1,
        scene_epoch: 10,
        owner: 11,
        owner_generation: 12,
        source_identity: candidate.source_identity().unwrap(),
        frame: 10001,
        viewport: [640, 480],
        projection: Mat4::IDENTITY.to_cols_array(),
        camera: Camera {
            view: Mat4::from_translation(Vec3::new(0., 75., -100.)),
            distance: 150.,
        },
        focal: 1.,
        light: None,
        day_phase: 0.,
        base_rgba: [0, 0, 0, 128],
    };
    let mut wrong_source = input;
    wrong_source.source_identity ^= 1;
    assert!(
        candidate.begin(wrong_source).is_err(),
        "owned candidate must reject a different decoded-source fingerprint"
    );
    let mut best = None;
    for tick in 1..=100 {
        input.tick = tick;
        input.frame = 10000 + u64::from(tick);
        let mut progress = candidate.begin(input).unwrap();
        while let Progress::Need(request) = progress {
            assert!(
                candidate.frame(tick, input.frame, 1.).is_err(),
                "pending tick cannot expose a frame"
            );
            progress = candidate
                .answer(Answer {
                    request,
                    sort: 0.,
                    coverage: Coverage::from_samples(64).unwrap(),
                })
                .unwrap();
        }
        assert!(
            candidate.frame(tick, input.frame + 1, 1.).is_err(),
            "stale frame identity must fail"
        );
        let frame = candidate.frame(tick, input.frame, 1.).unwrap();
        let groups = plan(std::slice::from_ref(&frame)).unwrap();
        assert_eq!(
            groups.iter().map(|g| g.draws.len()).sum::<usize>(),
            frame.draws.len()
        );
        for group in &frame.groups {
            let d = frame.draws[group.range.start];
            if frame.groups.len() > 1
                && frame.particles.visuals()[d.visual].name() == *b"ligh"
                && best
                    .as_ref()
                    .is_none_or(|(_, _, old): &(Frame, DrawGroup, Draw)| d.tint[3] > old.tint[3])
            {
                best = Some((frame.clone(), group.clone(), d));
            }
        }
    }
    let (mut frame, group, draw) = best.expect("committed owned ligh draw");
    assert!(
        draw.tint[3] > 0. && frame.groups.len() > 1,
        "owned sibling callbacks must survive"
    );
    let names: Vec<_> = frame
        .groups
        .iter()
        .map(|g| frame.particles.visuals()[frame.draws[g.range.start].visual].name())
        .collect();
    assert_eq!(names.iter().filter(|n| **n == *b"2wez").count(), 2);
    assert!(names.contains(b"1wez") && names.contains(b"ligh"));
    let visual = &frame.particles.visuals()[draw.visual];
    let transform = Mat4::from_scale(Vec3::new(1., -1., 1.)) * draw.matrix;
    let positions: Vec<_> = visual
        .layer()
        .mesh
        .vertices
        .iter()
        .map(|v| transform.transform_point3(Vec3::from(v.position)))
        .collect();
    let center = positions.iter().copied().fold(Vec3::ZERO, |a, p| a + p) / positions.len() as f32;
    let radius = positions
        .iter()
        .map(|p| p.distance(center))
        .fold(0f32, f32::max);
    assert!(radius.is_finite() && radius > 0.001);
    let normal = visual
        .layer()
        .mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .find_map(|tri| {
            (positions[tri[1] as usize] - positions[tri[0] as usize])
                .cross(positions[tri[2] as usize] - positions[tri[0] as usize])
                .try_normalize()
        })
        .unwrap();
    let up = if normal.dot(Vec3::Y).abs() > 0.9 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let eye = center + normal * radius * 3.;
    let vp = Mat4::orthographic_rh(-radius, radius, -radius, radius, radius * 0.1, radius * 8.)
        * Mat4::look_at_rh(eye, center, up);
    let full_frame = frame.clone();
    let draws = frame.draws[group.range.clone()].to_vec();
    frame.draws = draws;
    frame.groups = vec![DrawGroup {
        particle: group.particle,
        range: 0..frame.draws.len(),
        key: group.key,
    }];
    frame.validate_groups().unwrap();
    let gpu = renderer::Headless::new().expect("owned lightning batch probe needs a GPU");
    if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
        assert!(gpu.adapter_info.name.contains(&name));
    }
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut pool = Batches::default();
    let mut world = MeshRenderer::new(&gpu.device, format);
    {
        let mut all = pool
            .update(&gpu.device, &gpu.queue, format, &[full_frame])
            .unwrap();
        assert_eq!(
            all.len(),
            4,
            "all sibling and ligh callbacks reach the real batch consumer"
        );
        world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (128, 128),
            &mut all,
            None,
        );
    }
    let mut actors = pool
        .update(&gpu.device, &gpu.queue, format, &[frame])
        .unwrap();
    let visible = world.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (128, 128),
        &mut actors,
        None,
    );
    let background = world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 128, 128);
    let changed = (0..128)
        .flat_map(|y| (0..128).map(move |x| (x, y)))
        .filter(|&(x, y)| visible.pixel(x, y) != background.pixel(x, y))
        .count();
    assert!(
        changed > 0,
        "owned child through real weather Batches must rasterize"
    );
    eprintln!("candidate to weather Batches GPU PASS: adapter={:?}, changed={changed}; supplied coverage, authored camera, no live/native equivalence", gpu.adapter_info);
}
