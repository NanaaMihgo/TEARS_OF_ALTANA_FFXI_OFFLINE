use super::*;
fn view() -> (Mat4, Vec3) {
    let eye = Vec3::new(620., 5., -645.);
    (
        Mat4::perspective_rh(0.8, 1., 0.1, 100.)
            * Mat4::look_at_rh(eye, Vec3::new(620., 5., -660.), Vec3::Y),
        eye,
    )
}
fn scope(scene: u64, epoch: u64) -> ev::Scope {
    ev::Scope {
        scene,
        population: 2,
        epoch,
    }
}
fn request(serial: u64, scope: NamedEffectScope, source: u32, name: [u8; 4]) -> NamedEffectRequest {
    NamedEffectRequest {
        serial,
        tick: serial as f32,
        scope,
        source,
        target: source,
        name,
    }
}
#[test]
fn owned_area_effects_gate_repeat_pause_stop_and_scope_retirement() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let cache = ev::bake(std::path::Path::new(&root)).unwrap();
    let mut effects = AreaEffects::new(cache).unwrap();
    let outer_scope = scope(world_core::windurst_charge::OUTER_SCENE, 3);
    let outer = Some(outer_scope);
    assert!(!effects.world_backed_actor(outer, 0x010c2198));
    effects
        .sync_scope(
            Some(scope(world_core::windurst_charge::OUTER_SCENE, 3)),
            0,
            None,
        )
        .unwrap();
    assert!(effects.world_backed_actor(outer, 0x010c2198));
    assert!(!effects.world_backed_actor(outer, formats::event::PLAYER_ACTOR));
    assert!(!effects.world_backed_actor(None, 0x010c2198));
    let mut other_population = outer_scope;
    other_population.population += 1;
    assert!(!effects.world_backed_actor(Some(other_population), 0x010c2198));
    assert!(!effects.world_backed_actor(
        Some(scope(world_core::windurst_charge::WOODS_SCENE, 3)),
        0x010c2198
    ));
    effects.active = Some(effects.runtime.as_mut().unwrap().begin_scene().unwrap());
    effects
        .dispatch(request(1, NamedEffectScope::Area, 0x010c2198, *b"beam"))
        .unwrap();
    let (vp, eye) = view();
    let mut saw_mesh = false;
    for tick in 1..=130 {
        effects.advance(tick, vp, eye, None).unwrap();
        saw_mesh |= effects.runs.iter().any(|r| {
            r.simulation
                .draws(&effects.cache.particles)
                .iter()
                .any(|d| effects.cache.particles.visuals()[d.visual].kind().is_mmb())
        });
    }
    assert!(
        saw_mesh,
        "actual Gate graph must reach its owned hk material"
    );
    let paused = effects
        .runs
        .iter()
        .map(|r| {
            (
                r.id,
                r.simulation.tick(),
                r.simulation.draws(&effects.cache.particles),
            )
        })
        .collect::<Vec<_>>();
    effects.advance(130, vp, eye, None).unwrap();
    assert_eq!(
        paused,
        effects
            .runs
            .iter()
            .map(|r| (
                r.id,
                r.simulation.tick(),
                r.simulation.draws(&effects.cache.particles)
            ))
            .collect::<Vec<_>>()
    );
    effects
        .dispatch(request(2, NamedEffectScope::Actor, 0x010c2198, *b"klbm"))
        .unwrap();
    effects.end(true);
    assert!(effects.world_backed_actor(outer, 0x010c2198));
    assert!(!effects.runs.is_empty(), "normal event end preserves tails");
    for tick in 131..=400 {
        effects.advance(tick, vp, eye, None).unwrap();
    }
    assert_eq!(
        effects.runtime.as_ref().unwrap().live_tasks(),
        0,
        "authored klbm stops repeat tasks"
    );
    assert!(
        effects
            .runs
            .iter()
            .all(|r| r.simulation.live_particles() == 0),
        "finite particles drain after authored stop"
    );
    effects
        .sync_scope(
            Some(scope(world_core::windurst_charge::OUTER_SCENE, 4)),
            400,
            None,
        )
        .unwrap();
    assert!(effects.runs.is_empty());
    assert!(effects.active.is_none());
    assert!(!effects.world_backed_actor(outer, 0x010c2198));
    assert!(effects.world_backed_actor(
        Some(scope(world_core::windurst_charge::OUTER_SCENE, 4)),
        0x010c2198
    ));
    assert!(effects
        .dispatch(request(3, NamedEffectScope::Area, 0x010c2198, *b"beam"))
        .is_err());
    effects.retire(None);
    assert!(!effects.world_backed_actor(
        Some(scope(world_core::windurst_charge::OUTER_SCENE, 4)),
        0x010c2198
    ));
}
#[test]
fn owned_area_effects_qstc_nonspatial_voice_survives_normal_end_once() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    if std::env::var_os("FFXI_TEST_AUDIO").is_none() {
        return;
    }
    let audio =
        crate::music::Bgm::from_optional_pcm(None).expect("explicit owned audio test backend");
    audio.active(true);
    let mut effects = AreaEffects::new(ev::bake(std::path::Path::new(&root)).unwrap()).unwrap();
    effects
        .sync_scope(
            Some(scope(world_core::windurst_charge::WOODS_SCENE, 9)),
            0,
            Some(&audio),
        )
        .unwrap();
    effects.active = Some(effects.runtime.as_mut().unwrap().begin_scene().unwrap());
    let event = request(
        1,
        NamedEffectScope::Indexed {
            file: ev::QSTC_SLOT,
            repeat_operand: 0,
        },
        formats::event::PLAYER_ACTOR,
        *b"qstc",
    );
    effects.dispatch(event).unwrap();
    assert!(
        effects.dispatch(event).is_err(),
        "delivered serial cannot replay"
    );
    effects.end(true); // zero-length event ends before the independent voice
    let (vp, eye) = view();
    effects.advance(1, vp, eye, Some(&audio)).unwrap();
    assert_eq!(effects.voices.submitted(), 1);
    assert_eq!(effects.direct.len(), 1);
    effects
        .advance(1, vp, eye + Vec3::X * 100., Some(&audio))
        .unwrap();
    effects.advance(2, vp, eye, Some(&audio)).unwrap();
    assert_eq!(effects.voices.submitted(), 1);
    effects.retire(Some(&audio));
    assert!(effects.direct.is_empty());
}

#[test]
fn owned_area_effects_gate_gpu_ordinary_mmb_and_repeat_tail() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let mut effects = AreaEffects::new(ev::bake(std::path::Path::new(&root)).unwrap()).unwrap();
    effects
        .sync_scope(
            Some(scope(world_core::windurst_charge::OUTER_SCENE, 3)),
            0,
            None,
        )
        .unwrap();
    effects.active = Some(effects.runtime.as_mut().unwrap().begin_scene().unwrap());
    effects
        .dispatch(request(1, NamedEffectScope::Area, 0x010c2198, *b"beam"))
        .unwrap();
    let gpu =
        renderer::Headless::new().expect("explicit owned scene GPU acceptance requires an adapter");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut terrain = engine::mesh::MeshData::new();
    terrain.push_triangle(
        [600., 0., -680.],
        [640., 0., -640.],
        [640., 0., -680.],
        [0., 1., 0.],
        [0.1; 3],
    );
    terrain.push_triangle(
        [600., 0., -680.],
        [600., 0., -640.],
        [640., 0., -640.],
        [0., 1., 0.],
        [0.1; 3],
    );
    let mut floor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
    floor.upload(&gpu.device, &gpu.queue, &terrain);
    let (vp, eye) = view();
    let baseline = floor.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (512, 512),
        &mut [],
        None,
    );
    let output = std::env::var_os("FFXI_SCENE_CAPTURE").map(std::path::PathBuf::from);
    if let Some(output) = &output {
        std::fs::create_dir(output).expect("exclusive scene capture directory");
        baseline.write_png(&output.join("baseline.png")).unwrap();
    }
    let mut frames = vec![];
    let mut mmb_pool = crate::particle_pool::ParticlePool::default();
    for tick in 1..=120 {
        effects.advance(tick, vp, eye, None).unwrap();
        if ![10, 30, 60, 90, 120].contains(&tick) {
            continue;
        }
        let mut renderers = effects
            .renderers(&gpu.device, &gpu.queue, format, vp, eye)
            .unwrap();
        let full = floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (512, 512),
            &mut renderers,
            None,
        );
        drop(renderers);
        let draws = effects
            .runs
            .iter()
            .flat_map(|r| r.draws.iter().copied())
            .filter(|d| effects.cache.particles.visuals()[d.visual].kind().is_mmb())
            .collect::<Vec<_>>();
        let mut renderers = mmb_pool
            .update_scene(
                &gpu.device,
                &gpu.queue,
                format,
                effects.cache.particles.visuals(),
                &draws,
                eye,
            )
            .unwrap();
        let mesh = floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (512, 512),
            &mut renderers,
            None,
        );
        let changed = |pixels: &[u8]| {
            pixels
                .iter()
                .zip(&baseline.pixels)
                .filter(|(a, b)| a != b)
                .count()
        };
        frames.push((
            tick,
            draws.len(),
            changed(&full.pixels),
            changed(&mesh.pixels),
        ));
        if let Some(output) = &output {
            full.write_png(&output.join(format!("tick{tick:03}-all.png")))
                .unwrap();
            mesh.write_png(&output.join(format!("tick{tick:03}-hk.png")))
                .unwrap();
        }
    }
    assert!(
        frames.iter().any(|(_, _, _, changed)| *changed > 0),
        "ordinary hk MMB must visibly contribute: {frames:?}"
    );
    let target = Vec3::new(620., 7., -660.);
    let mut camera_checks = vec![];
    for (i, (label, eye, roll)) in [
        ("yaw", Vec3::new(635., 7., -645.), 0.),
        ("pitch", Vec3::new(620., 18., -640.), 0.),
        ("roll", Vec3::new(620., 7., -640.), 0.35),
    ]
    .into_iter()
    .enumerate()
    {
        let up = glam::Quat::from_axis_angle((target - eye).normalize(), roll) * Vec3::Y;
        let vp = Mat4::perspective_rh(0.8, 1., 0.1, 100.) * Mat4::look_at_rh(eye, target, up);
        effects.advance(121 + i as u64, vp, eye, None).unwrap();
        let retained = effects
            .runs
            .iter()
            .map(|r| {
                (
                    r.simulation.tick(),
                    r.simulation
                        .scene_distance_history()
                        .map(|(id, h)| (id, h.clone()))
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>();
        let baseline = floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (512, 512),
            &mut [],
            None,
        );
        let mut renderers = effects
            .renderers(&gpu.device, &gpu.queue, format, vp, eye)
            .unwrap();
        let frame = floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (512, 512),
            &mut renderers,
            None,
        );
        drop(renderers);
        let mut renderers = effects
            .renderers(&gpu.device, &gpu.queue, format, vp, eye)
            .unwrap();
        let repeated = floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (512, 512),
            &mut renderers,
            None,
        );
        drop(renderers);
        assert_eq!(
            frame.pixels, repeated.pixels,
            "paused {label} redraw must not update particles"
        );
        assert_eq!(
            retained,
            effects
                .runs
                .iter()
                .map(|r| (
                    r.simulation.tick(),
                    r.simulation
                        .scene_distance_history()
                        .map(|(id, h)| (id, h.clone()))
                        .collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>()
        );
        let changed = frame
            .pixels
            .iter()
            .zip(&baseline.pixels)
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > 0, "owned beams must contribute under {label}");
        camera_checks.push((label, changed));
        if let Some(output) = &output {
            frame
                .write_png(&output.join(format!("camera-{label}.png")))
                .unwrap();
        }
    }
    if let Some(output) = &output {
        std::fs::write(output.join("report.txt"),format!("PASS\nActual owned beam scheduler, hk ordinary MMB material and bit14 camera adapter, diagnostic floor/camera; no earned/world-apparatus/light/audio/cold/native-device claim.\nadapter={:?}\nframes(tick,hkdraws,allchangedbytes,hkchangedbytes)={frames:?}\ncamera_fixtures={camera_checks:?}\n",gpu.adapter_info)).unwrap();
    }
}
