//! A synthesis's crystal effect through the owned presenter.
use super::*;
use asset_cache::action_effects::{synthesis, SYNTHESIS_CATEGORY};
use formats::pc_tables::LookRace;

/// Owned data: the fire crystal's work and success schedulers, baked for
/// the Hume male body, start on the player with launches of their own, are
/// measured for the show, and stop when the show is cut short.
#[test]
fn owned_crystal_effects_run_on_the_player_and_stop() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let effect = synthesis::effect(0).unwrap();
    let (mut owned, poses, _) = tests::hold_fixture();
    let mut entries = Vec::new();
    for stage in [synthesis::Stage::Work, synthesis::Stage::Success] {
        entries.push(
            synthesis::bake(root, LookRace::HumeMale, effect, stage)
                .unwrap()
                .0,
        );
    }
    entries.sort_by_key(|e| e.key);
    owned.cache = std::sync::Arc::new(Cache { entries });
    owned.root_points = px::Point::root_table();
    owned.reconcile_lives(&poses);
    let request = crate::synth_show::Request {
        element: 0,
        result: synthesis::Stage::Success,
    };
    let (work, result) = owned.synthesis_lengths(request, &poses).unwrap();
    assert_eq!(work, 630);
    assert!(result > 30);
    // A result the cache lacks gives no lengths.
    let missing = crate::synth_show::Request {
        result: synthesis::Stage::Failure,
        ..request
    };
    assert_eq!(owned.synthesis_lengths(missing, &poses), None);
    let action = synthesis::action(effect, synthesis::Stage::Work).unwrap();
    owned.present_ability(SYNTHESIS_CATEGORY, action, 100, None);
    for ability in std::mem::take(&mut owned.abilities) {
        owned.add(ability, &poses);
    }
    assert_eq!(owned.running.len(), 1);
    let running = &owned.running[0];
    assert_eq!(running.accepted.source, ActorId::Player);
    assert!(
        running
            .tracks
            .iter()
            .map(|t| t.schedule.launches().len())
            .sum::<usize>()
            > 0,
        "the work scheduler launches its generators"
    );
    // Cutting the show short ends what runs and what waits.
    owned.present_ability(SYNTHESIS_CATEGORY, action, 200, None);
    owned.stop_show(SYNTHESIS_CATEGORY);
    assert!(owned.running.is_empty() && owned.abilities.is_empty());
}

/// Opt-in GPU capture (`FFXI_SHOW_EFFECTS_CAPTURE`, a NEW directory, with
/// `FFXI_ARMORY_TEST_REGISTRY`, `FFXI_ACTION_EFFECTS`, `FFXI_SHOW_EFFECTS`
/// and `FFXI_AUDIO_DEVICE=null`): the fire crystal's work and its
/// success, break and high-quality schedulers, and a Trust call's start
/// and finish, run through the
/// production presenter on the owned Hume male, as PNG frames with the
/// pixels each changes and the sounds each submits.
#[test]
fn show_effects_gpu_capture() {
    let Some(output) = std::env::var_os("FFXI_SHOW_EFFECTS_CAPTURE") else {
        return;
    };
    use asset_cache::action_effects::{trust_cast, TRUST_CAST_CATEGORY};
    use engine::mesh::{MeshData, MeshVertex};
    assert_eq!(std::env::var("FFXI_AUDIO_DEVICE").unwrap(), "null");
    let out = std::path::PathBuf::from(output);
    assert!(!out.exists(), "exclusive capture output required");
    std::fs::create_dir(&out).unwrap();
    let registry = asset_cache::avatar::Registry::read(std::path::Path::new(
        &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("owned registry required"),
    ))
    .unwrap();
    let character = registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .expect("owned HumeM presentation required");
    let local = character
        .sample_locomotion(asset_cache::character::Locomotion::Idle, 0.)
        .unwrap();
    let bones = character.original_bone_frames(&local, None, None).unwrap();
    let terrain = MeshData {
        vertices: [
            [-30., 0., -30.],
            [30., 0., -30.],
            [30., 0., 30.],
            [-30., 0., 30.],
        ]
        .into_iter()
        .map(|p| MeshVertex::new(p, [0., 1., 0.], [0.16; 3]))
        .collect(),
        indices: vec![0, 2, 1, 0, 3, 2],
    };
    let mut host = crate::play::PlayState::build_authority(&terrain).unwrap();
    let at = host.state().player.position;
    let eye = at + Vec3::new(0., 2.2, 4.5);
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 100.)
        * Mat4::look_at_rh(eye, at + Vec3::Y, Vec3::Y);
    let poses = vec![ActorPose {
        semantics: None,
        body_points: None,
        authored_stone_ordinary: false,
        reaction_state: None,
        reaction_control_holds: None,
        head_model: Some(13),
        ranged: asset_cache::action_effects::RangedEquipment::Empty,
        id: ActorId::Player,
        race: 1,
        world: Mat4::from_translation(at),
        bones,
        size: character.original_parameters().unwrap().0,
        generation: 1,
    }];
    let gpu = renderer::Headless::new().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut floor = MeshRenderer::new(&gpu.device, format);
    floor.upload(&gpu.device, &gpu.queue, &terrain);
    let mut body = MeshRenderer::new(&gpu.device, format);
    let mesh = character.mesh_from_local(&local, None).unwrap();
    body.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    body.attach_surface(
        &gpu.device,
        &gpu.queue,
        &mesh,
        &character.surface().unwrap(),
    )
    .unwrap();
    body.set_model(poses[0].world);
    let base = floor.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (960, 540),
        &mut [&mut body],
        None,
    );
    base.write_png(&out.join("base.png")).unwrap();
    let audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
    audio.active(true);
    let mut owned = Owned::load().unwrap();
    let mut capture = |owned: &mut Owned, state: &State| {
        let mut actors = vec![&mut body];
        actors.extend(
            owned
                .update(
                    &gpu.device,
                    &gpu.queue,
                    format,
                    state,
                    true,
                    eye,
                    &poses,
                    Some(&audio),
                )
                .unwrap(),
        );
        floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (960, 540),
            &mut actors,
            None,
        )
    };
    let changed = |a: &renderer::OffscreenFrame, b: &renderer::OffscreenFrame| {
        (0..a.pixels.len().min(b.pixels.len()) / 4)
            .filter(|i| a.pixels[i * 4..i * 4 + 4] != b.pixels[i * 4..i * 4 + 4])
            .count()
    };
    capture(&mut owned, host.state());
    let effect = synthesis::effect(0).unwrap();
    let mut report = vec![format!("adapter={:?}", gpu.adapter_info)];
    let shows: [(&str, u8, u16, &[u64]); 6] = [
        (
            "trust-start",
            TRUST_CAST_CATEGORY,
            trust_cast::Stage::Start as u16,
            &[160, 200, 260, 320],
        ),
        (
            "synthesis-work",
            SYNTHESIS_CATEGORY,
            synthesis::action(effect, synthesis::Stage::Work).unwrap(),
            &[200, 240, 300, 420, 600],
        ),
        (
            "synthesis-high-quality",
            SYNTHESIS_CATEGORY,
            synthesis::action(effect, synthesis::Stage::HighQuality).unwrap(),
            &[10, 30, 60, 100],
        ),
        (
            "synthesis-success",
            SYNTHESIS_CATEGORY,
            synthesis::action(effect, synthesis::Stage::Success).unwrap(),
            &[10, 30, 60, 90],
        ),
        (
            "synthesis-break",
            SYNTHESIS_CATEGORY,
            synthesis::action(effect, synthesis::Stage::Failure).unwrap(),
            &[10, 30, 50, 70],
        ),
        (
            "trust-finish",
            TRUST_CAST_CATEGORY,
            trust_cast::Stage::Finish as u16,
            &[5, 30, 80, 110],
        ),
    ];
    // Every crystal's work scheduler draws and sounds (one frame each),
    // and every show sound holds an audible wave.
    for element in 0..8u8 {
        let effect = synthesis::effect(element).unwrap();
        let action = synthesis::action(effect, synthesis::Stage::Work).unwrap();
        owned.stop_show(SYNTHESIS_CATEGORY);
        let voices = owned.voices.submitted();
        owned.present_ability(SYNTHESIS_CATEGORY, action, host.state().clock.ticks(), None);
        let mut frame = None;
        for _ in 0..=240 {
            host.advance(1. / 60.).unwrap();
            frame = Some(capture(&mut owned, host.state()));
        }
        let frame = frame.unwrap();
        let pixels = changed(&base, &frame);
        report.push(format!(
            "crystal element={element} effect={effect} age=240 changed_pixels={pixels} voices_submitted={}",
            owned.voices.submitted() - voices
        ));
        frame
            .write_png(&out.join(format!("crystal-{element}-work-240.png")))
            .unwrap();
        assert!(pixels > 20, "crystal {element}: no pixels changed");
        assert!(
            owned.voices.submitted() > voices,
            "crystal {element}: no sound submitted"
        );
    }
    let mut quiet = Vec::new();
    for e in owned.cache.entries.iter().filter(|e| {
        matches!(e.key.category, SYNTHESIS_CATEGORY | TRUST_CAST_CATEGORY) && e.key.race == 1
    }) {
        assert!(!e.sounds.is_empty(), "{:?} holds no sound", e.key);
        for s in &e.sounds {
            let peak = s
                .pcm
                .samples
                .iter()
                .map(|v| v.unsigned_abs())
                .max()
                .unwrap_or(0);
            if peak < 1000 {
                quiet.push((e.key, s.wave, peak));
            }
        }
    }
    report.push(format!("quiet show sounds: {quiet:?}"));
    assert!(quiet.is_empty(), "silent show sounds: {quiet:?}");
    for (label, category, action, ages) in shows {
        owned.stop_show(SYNTHESIS_CATEGORY);
        owned.stop_show(TRUST_CAST_CATEGORY);
        assert!(
            owned.has_show(category, action, &poses),
            "{label}: no entry"
        );
        let voices = owned.voices.submitted();
        owned.present_ability(category, action, host.state().clock.ticks(), None);
        let mut visible = 0;
        let last = *ages.last().unwrap();
        for age in 0..=last {
            host.advance(1. / 60.).unwrap();
            let frame = capture(&mut owned, host.state());
            if ages.contains(&age) {
                let pixels = changed(&base, &frame);
                visible = visible.max(pixels);
                report.push(format!(
                    "{label} age={age} changed_pixels={pixels} voices_submitted={}",
                    owned.voices.submitted() - voices
                ));
                frame
                    .write_png(&out.join(format!("{label}-{age:03}.png")))
                    .unwrap();
            }
        }
        std::fs::write(out.join("report.txt"), report.join("\n")).unwrap();
        assert!(visible > 20, "{label}: no pixels changed");
        assert!(
            owned.voices.submitted() > voices,
            "{label}: no sound submitted"
        );
    }
}
