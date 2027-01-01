//! Private controlled host proof. The target-body association is a declared
//! fixture; normal selection, cast payment/result and presentation code execute.
use super::*;
use crate::effects::{ActorId, ActorPose, Effects};
use renderer::mesh::MeshRenderer;

#[test]
fn authored_stone_result_policy_paid_host_gpu_capture() {
    let Some(path) = std::env::var_os("FFXI_AUTHORED_STONE_CAPTURE") else {
        return;
    };
    use world_core::{
        battle::{EffectBOrigin, Kind, ResultPresentationPolicy, Source},
        jobs::{Career, Job, SpellId},
        spellbook::Spell,
    };
    let out = std::path::PathBuf::from(path);
    assert!(!out.exists(), "exclusive private output required");
    let parent = out.parent().unwrap().canonicalize().unwrap();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!parent.starts_with(repo));
    std::fs::create_dir(&out).unwrap();
    assert_eq!(std::env::var("FFXI_AUDIO_DEVICE").unwrap(), "null");
    let rig_path =
        std::env::var_os("FFXI_STONE_TARGET_CREATURE").expect("owned Yagudo body required");
    let rig =
        Arc::new(asset_cache::creature::Creature::read(std::path::Path::new(&rig_path)).unwrap());
    let registry = asset_cache::avatar::Registry::read(std::path::Path::new(
        &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("owned source registry required"),
    ))
    .unwrap();
    let source = registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .unwrap();
    let local = source
        .sample_locomotion(asset_cache::character::Locomotion::Idle, 0.)
        .unwrap();
    let mut terrain = MeshData::new();
    for tri in [
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ] {
        terrain.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [0.16; 3]);
    }
    // The control session is explicitly Unknown even if this test process was
    // itself launched with the ordinary user opt-in environment variable.
    let mut authority = PlayState::build_authority(&terrain)
        .unwrap()
        .with_result_presentation_policy(ResultPresentationPolicy::Unknown);
    let target = authority.state().npcs[1].clone();
    let mut cp = authority.checkpoint();
    cp.career = Career::start_real_cast(Job::BlackMage).unwrap();
    cp.career
        .learn(
            SpellId::new(159).unwrap(),
            world_core::job_content::real_spell_rules().unwrap(),
        )
        .unwrap();
    let caps = world_core::authority::checkpoint_resource_caps(&cp);
    cp.magic.mana = caps.mp;
    cp.health.hp = caps.hp;
    cp.position = target.position + Vec3::Z * 1.2;
    authority.restore(cp).unwrap();
    let authored = authority
        .clone()
        .with_result_presentation_policy(ResultPresentationPolicy::StoneQuarterStrength);
    let mut plays = [
        PlayState::from_client(Client::diagnostic(authority).unwrap(), None),
        PlayState::from_client(Client::diagnostic(authored).unwrap(), None),
    ];
    let gpu = renderer::Headless::new().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut floor = MeshRenderer::new(&gpu.device, format);
    floor.upload(&gpu.device, &gpu.queue, &terrain);
    let mut npcs = Vec::new();
    let mut effects = Vec::new();
    for _ in 0..2 {
        let animation = crate::npc_animation::Playback::creature(rig.clone());
        npcs.push(
            crate::npc_body::upload(&gpu.device, &gpu.queue, format, target.id, animation, 1.)
                .unwrap(),
        );
        effects.push(Effects::new(&gpu.device, &gpu.queue, format));
    }
    assert!(effects.iter().all(Effects::has_owned_action_cache));
    let source_pose = ActorPose {
        semantics: None,
        body_points: None,
        authored_stone_ordinary: false,
        reaction_state: None,
        reaction_control_holds: None,
        id: ActorId::Player,
        head_model: Some(13),
        ranged: asset_cache::action_effects::RangedEquipment::Empty,
        race: 1,
        world: plays[0].actor_model(),
        bones: source.original_bone_frames(&local, None, None).unwrap(),
        size: source.original_parameters().unwrap().0,
        generation: 1,
    };
    let base = npcs[0].animation.mesh().unwrap();
    let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for v in &base.vertices {
        let p = Vec3::from(v.position);
        min = min.min(p);
        max = max.max(p);
    }
    let center = target.position + (min + max) * 0.5;
    let radius = (max - min).length().max(1.);
    let eye = center + Vec3::new(0.9, 0.4, 1.8).normalize() * radius * 1.7;
    let vp = renderer::perspective(45f32.to_radians(), 16. / 9., 0.05, 200.)
        * Mat4::look_at_rh(eye, center, Vec3::Y);
    let audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
    audio.active(true);
    let mut report = vec![format!("adapter={:?}",gpu.adapter_info),
        format!("target_fixture_body={rig_path:?}; identity={:016x}",rig.identity().unwrap()),
        "Scope: two identical diagnostic host sessions with trusted BLM spell/setup and explicit owned Yagudo body association for the built-in scout. Normal SelectTarget/CastReal, actual payment/result, production collect_action_poses/Effects/native_react/slot5. Engine-authored effectB1 quarter strength, stationary ordinary recipient contract; default policy Unknown. Fixed source standing bones; no earned progression, native server rule, durable result/cold moving-bone or listening claim.".into()];
    std::fs::write(
        out.join("report.txt"),
        format!("INCOMPLETE\n{}", report.join("\n")),
    )
    .unwrap();
    // Prime normal scene/lifetime before result admission.
    for i in 0..2 {
        let mut poses =
            crate::collect_action_poses(&plays[i], None, std::slice::from_ref(&npcs[i]));
        poses.push(source_pose.clone());
        effects[i].prepare_actor_holds(&plays[i], true, &poses);
        assert!(plays[i].command(Command::SelectTarget(Some(target.id))));
        assert!(plays[i].command(Command::CastReal(Spell::Stone)));
        assert_eq!(plays[i].magic.mana, caps.mp - 4);
        assert!(!plays[i].command(Command::CastReal(Spell::Stone)));
    }
    assert_eq!(plays[0].snapshot(0), plays[1].snapshot(0));
    for (i, npc) in npcs.iter().enumerate() {
        report.push(format!(
            "policy{i} retained_owned_surface={:?}",
            npc.renderer.surface_stats().unwrap()
        ));
    }
    let mut reactions = [0usize; 2];
    let mut best_body_pixels = 0;
    let mut changed_bones = 0;
    for tick in 1..=250u64 {
        for p in &mut plays {
            p.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(
            plays[0].snapshot(0),
            plays[1].snapshot(0),
            "gameplay differed at tick{tick}"
        );
        let age = tick.saturating_sub(30);
        let capture = tick == 30
            || [37, 38, 40, 67, 68, 71, 138, 139, 142, 190, 220].contains(&age) && tick > 30;
        let mut body_frames = Vec::new();
        let mut bone_frames = Vec::new();
        for i in 0..2 {
            let play = &plays[i];
            let npc = &mut npcs[i];
            let fx = &mut effects[i];
            let mut poses = crate::collect_action_poses(play, None, std::slice::from_ref(npc));
            poses.push(source_pose.clone());
            fx.prepare_actor_holds(play, true, &poses);
            let generation = npc.animation.action_generation().unwrap();
            npc.animation.set_action_holds(
                fx.actor_hold_count(ActorId::Npc(target.id), generation),
                false,
            );
            npc.animation.set_action_scene(Some(0));
            npc.animation.set_action_tick(play.clock.ticks());
            for event in fx.take_native_reactions(play.clock.ticks()) {
                assert_eq!(event.recipient, ActorId::Npc(target.id));
                assert_eq!(event.generation, generation);
                assert!(npc
                    .animation
                    .native_react(&event.request, event.generation, event.started)
                    .unwrap());
                reactions[i] += 1;
                if reactions[i] == 1 {
                    assert!(
                        fx.actor_hold_count(ActorId::Npc(target.id), generation) > 0,
                        "ordinary20 busy must permit the first Stone reaction"
                    );
                }
                report.push(format!(
                    "policy{i} tick{tick} reaction{} start{} family{:?} amplitude{}",
                    reactions[i],
                    event.started,
                    event.request.family,
                    f32::from_bits(event.request.fields[0])
                ));
            }
            // Fixed-base source; recipient follows real NPC authored phase and
            // owned slot service. Both control sessions use the same updates.
            npc.animation
                .update(play, target.id, true, 1. / 60.)
                .unwrap();
            let mesh = npc.animation.mesh().unwrap();
            npc.renderer.update_dynamic(&gpu.queue, &mesh).unwrap();
            let surface = npc
                .renderer
                .surface_stats()
                .expect("production vertex update must retain owned textures");
            assert!(
                surface.images > 1 && surface.texel_bytes > 4,
                "owned target appearance must remain attached"
            );
            npc.renderer
                .set_model(crate::play::npc_model(play, &target) * npc.local);
            if capture {
                bone_frames.push(npc.animation.creature_bone_frames().unwrap().unwrap());
                let body = floor.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (960, 540),
                    &mut [&mut npc.renderer],
                    None,
                );
                body.write_png(&out.join(format!("policy{i}-age{age:03}-body.png")))
                    .unwrap();
                body_frames.push(body);
                let mut poses = crate::collect_action_poses(play, None, std::slice::from_ref(npc));
                poses.push(source_pose.clone());
                let mut actors = vec![&mut npc.renderer];
                actors.extend(
                    fx.update_all(
                        &gpu.device,
                        &gpu.queue,
                        format,
                        play,
                        true,
                        eye,
                        &poses,
                        Some(&audio),
                    )
                    .unwrap(),
                );
                floor
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        (vp, eye),
                        (960, 540),
                        &mut actors,
                        None,
                    )
                    .write_png(&out.join(format!("policy{i}-age{age:03}-effects.png")))
                    .unwrap();
            }
        }
        if capture {
            assert_eq!(body_frames[0].pixels.len(), body_frames[1].pixels.len());
            assert_eq!(body_frames[0].pixels.len() % 4, 0);
            let pixels = body_frames[0]
                .pixels
                .chunks(4)
                .zip(body_frames[1].pixels.chunks(4))
                .filter(|(a, b)| a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 3))
                .count();
            let bones = bone_frames[0]
                .iter()
                .zip(&bone_frames[1])
                .filter(|(a, b)| {
                    a.to_cols_array()
                        .iter()
                        .zip(b.to_cols_array())
                        .any(|(a, b)| (*a - b).abs() > 0.00001)
                })
                .count();
            best_body_pixels = best_body_pixels.max(pixels);
            changed_bones = changed_bones.max(bones);
            report.push(format!(
                "age{age} isolated_body_changed_pixels={pixels} changed_bones={bones}"
            ));
            if age >= 190 {
                assert_eq!(bones, 0, "finite reaction tails must retire");
            }
        }
        if tick == 30 {
            for (i, p) in plays.iter().enumerate() {
                assert_eq!(p.practice.unwrap().enemy_hp, 45);
                assert_eq!(p.magic.mana, caps.mp - 4);
                let receipt = p
                    .battle
                    .entries()
                    .iter()
                    .find(|e| {
                        matches!(
                            e.kind,
                            Kind::Hit {
                                source: Source::Real(Spell::Stone),
                                outgoing: true,
                                ..
                            }
                        )
                    })
                    .unwrap();
                let field = receipt.presentation.unwrap().effect_b;
                if i == 0 {
                    assert_eq!(field, None);
                } else {
                    assert_eq!(field.unwrap().value(), 1);
                    assert_eq!(field.unwrap().origin(), EffectBOrigin::EngineAuthored);
                }
                report.push(format!(
                    "policy{i} paid_result={receipt:?}; MP{} enemyHP45",
                    p.magic.mana
                ));
            }
        }
    }
    assert_eq!(reactions, [0, 3]);
    assert!(
        best_body_pixels > 20,
        "paid owned Stone produced no isolated receiver pixels"
    );
    assert!(
        changed_bones > 0,
        "paid owned Stone produced no receiver bone change"
    );
    report.push(format!("PASS reactions={reactions:?} max_body_pixels={best_body_pixels} max_changed_bones={changed_bones}; per-tick complete gameplay checkpoints equal"));
    std::fs::write(out.join("report.txt"), report.join("\n")).unwrap();
}
