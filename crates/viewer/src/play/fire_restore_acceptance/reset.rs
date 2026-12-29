//! Actual owned controller/GPU reset and disk Continue coverage. Population
//! presentation assignments are trusted fixture choices, not native model joins.
use super::*;
use crate::fire_restore::reset::{stage_reset, Destination};
use world_core::appearance::{Appearance, Size};

fn reset_authority() -> Authority {
    let collision = CollisionWorld::new([
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ]);
    let area = Arc::new(
        Definition::new(
            Binding {
                scene: 42,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![
                Actor {
                    id: 0x01064006,
                    source_row: 6,
                    name: "Yagudo fixture".into(),
                    home: Vec3::new(4., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                },
                Actor {
                    id: 0x01064007,
                    source_row: 7,
                    name: "Book fixture".into(),
                    home: Vec3::new(-4., 0., 0.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                },
            ],
        )
        .unwrap(),
    );
    Authority::new_area(collision, Vec2::ZERO, 42, area).unwrap()
}
fn assert_clean(npcs: &[crate::SceneNpc], old_generations: &[Option<u64>]) {
    assert_eq!(npcs.len(), old_generations.len());
    for (npc, generation) in npcs.iter().zip(old_generations) {
        if let Some(old) = generation {
            assert_ne!(npc.animation.action_generation(), Some(*old));
        }
        assert_eq!(npc.renderer.layer_opacity(), 1.);
        assert!(npc.renderer.upload_stats().uploaded_vertices > 0);
        match &npc.animation {
            npc_animation::Playback::Creature {
                holds,
                motion,
                frame,
                ..
            } => {
                assert_eq!(*holds, 0);
                assert_eq!(*motion, asset_cache::creature::Motion::Idle);
                assert_eq!(*frame, 0.);
            }
            npc_animation::Playback::Companion { playback, .. } => {
                assert!(npc.weapon.is_some());
                assert!(playback.gesture().is_none());
                assert!(!playback.has_event_bodies());
            }
            npc_animation::Playback::AuthoredBook
            | npc_animation::Playback::AuthoredCrystal
            | npc_animation::Playback::AuthoredFire => {}
            _ => panic!("unexpected fixture actor"),
        }
    }
}
#[test]
fn fire_reset_actual_disk_omission_corruption_all_npcs_and_static_source() {
    let Some(output) = std::env::var_os("FFXI_FIRE_RESET_OUTPUT") else {
        return;
    };
    let output = std::path::PathBuf::from(output);
    assert!(!output.exists(), "exclusive reset output required");
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repository));
    std::fs::create_dir(&output).unwrap();
    std::fs::write(output.join("report.txt"), "INCOMPLETE\ntrusted two-actor arena and companion presentation; actual owned rig, GPU uploads, real journal save/Continue; no native model-association claim\n").unwrap();
    let registry = Arc::new(
        asset_cache::avatar::Registry::read(Path::new(
            &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").unwrap(),
        ))
        .unwrap(),
    );
    let motions = Arc::new(
        asset_cache::original_cast::read(Path::new(
            &std::env::var_os("FFXI_CAST_MOTIONS").unwrap(),
        ))
        .unwrap(),
    );
    let rig = Arc::new(
        asset_cache::creature::Creature::load_owned_candidate(
            Path::new(&std::env::var_os("FFXI_DATA_DIR").unwrap()),
            Path::new("ROM/6/87.DAT"),
        )
        .unwrap(),
    );
    let gpu = renderer::Headless::new().expect("reset regression requires actual GPU");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let context = || fire_restore::Gpu {
        device: &gpu.device,
        queue: &gpu.queue,
        format,
    };
    let look = Appearance::Default.implied_look().with_size(Size::Small);
    let mut report = String::new();
    for malformed in [false, true] {
        let branch = if malformed { "malformed" } else { "absent" };
        let profile = output.join(branch);
        std::fs::create_dir(&profile).unwrap();
        let store = crate::save::SaveStore::new(&profile, 42);
        let mut initial =
            Client::fixture(reset_authority(), profile.clone(), store.clone()).unwrap();
        let mut entering = initial
            .begin_enter_with_look("Resetfixture".into(), Appearance::Default, look, None)
            .unwrap();
        wait(|| entering.poll(&mut initial).transpose());
        let camera = crate::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let mut saving = initial.begin_presentation_save(&store, camera).unwrap();
        let ticket = wait(|| saving.poll(&mut initial).transpose());
        let payload = malformed.then(|| {
            crate::presentation_checkpoint::encode_with_fire(None, &[], b"corrupt optional Fire")
                .unwrap()
        });
        let mut saving = initial.commit_presentation_save(ticket, payload).unwrap();
        wait(|| saving.poll(&mut initial).transpose());
        drop(initial);
        let mut cold_client = Client::fixture(reset_authority(), profile, store.clone()).unwrap();
        cold_client.require_presentation_restore_ack().unwrap();
        cold_client.enter("Resetfixture".into()).unwrap();
        if let Some(epoch) = cold_client.snapshot().pending_presentation_restore {
            cold_client.finish_presentation_restore(epoch).unwrap();
        }
        cold_client.load(&store).unwrap();
        let epoch = cold_client.snapshot().pending_presentation_restore.unwrap();
        let session = crate::session::Session::connected(cold_client.clone());
        assert_eq!(session.look(), look);
        let mut state = PlayState::from_client(cold_client, Some(store));
        assert!(state.authority.step(Vec2::ZERO, 0., 1. / 60.).is_err());
        let gameplay = state.snapshot(42);
        let mut source = source(&registry, &motions);
        source.set_cast(avatar::CastPhase::Casting);
        source.set_cast_host_age(Some(20.));
        source
            .update_action(false, true, 1. / 60., None, None)
            .unwrap();
        source.set_action_holds(3, false);
        source.react(asset_cache::original_states::Reaction::Damage, true);
        source.set_dialogue(true);
        if let Some(path) = std::env::var_os("FFXI_EVENTS") {
            let events = asset_cache::events::read(Path::new(&path)).unwrap();
            let program = asset_cache::original_emote::event_motion::Program::resolve(
                32712,
                events.motions.get(&32712).unwrap(),
                *b"tlk0",
                source.character(),
            )
            .unwrap()
            .unwrap();
            source.install_event_body(&program, 0).unwrap();
            assert!(source.has_event_bodies());
        }
        let mut creature = npc_animation::Playback::creature(rig.clone());
        if let npc_animation::Playback::Creature {
            motion,
            frame,
            holds,
            ..
        } = &mut creature
        {
            *motion = asset_cache::creature::Motion::Strike;
            *frame = 3.;
            *holds = 7;
        }
        let mut npcs = vec![
            npc_body::upload(&gpu.device, &gpu.queue, format, 0x01064006, creature, 1.).unwrap(),
            npc_body::upload(
                &gpu.device,
                &gpu.queue,
                format,
                0x01064007,
                npc_animation::Playback::AuthoredBook,
                1.,
            )
            .unwrap(),
        ];
        let member = world_core::party::Member::SanDoriaGuardian;
        let companion = npc_animation::Playback::Companion {
            member,
            rig: None,
            playback: source
                .npc(asset_cache::character::HumeHead::Default)
                .unwrap(),
        };
        let mut companion = npc_body::upload(
            &gpu.device,
            &gpu.queue,
            format,
            0xfff00000 + u32::from(member as u8),
            companion,
            1.,
        )
        .unwrap();
        let item =
            world_core::equipment::campaign_starter(world_core::party_battle::job(member)).unwrap();
        let mut prop = MeshRenderer::new(&gpu.device, format);
        prop.upload(&gpu.device, &gpu.queue, &crate::weapon::placeholder(item));
        companion.weapon = Some((item, prop));
        npcs.push(companion);
        for npc in &mut npcs {
            npc.renderer.set_layer_opacity(0.);
            npc.animation.set_action_holds(7, false);
        }
        let generations: Vec<_> = npcs
            .iter()
            .map(|npc| npc.animation.action_generation())
            .collect();
        let source_generation = source.action_generation();
        let source_mesh = source.mesh().unwrap();
        // Deliberately retain the preceding character's size, as the old
        // before-update caller did. The stage must refuse that stale binding.
        state.set_player_presentation(Appearance::Default, look.with_size(Size::Large), None);
        assert!(stage_reset(
            &state,
            &session,
            Some(&source),
            &npcs,
            &[],
            Some(&motions),
            context()
        )
        .is_err());
        state.set_player_presentation(session.appearance(), session.look(), None);
        let candidate = stage_reset(
            &state,
            &session,
            Some(&source),
            &npcs,
            &[],
            Some(&motions),
            context(),
        )
        .unwrap();
        let (appearance, selected_look, height) = candidate.player_presentation();
        assert!(height.is_some());
        state.set_player_presentation(appearance, selected_look, height);
        assert_eq!(
            state.player_scale(),
            appearance.presented_scale(selected_look.size())
        );
        candidate.validate(&state, &session).unwrap();
        assert_clean(&candidate.npcs, &generations);
        assert_ne!(
            candidate.source.as_ref().unwrap().action_generation(),
            source_generation
        );
        assert!(!candidate.source.as_ref().unwrap().has_event_bodies());
        assert!(candidate.source.as_ref().unwrap().gesture().is_none());
        candidate
            .source
            .as_ref()
            .unwrap()
            .validate_fire_host_phase(state.cast_phase(), effects::cast_host_age(state.real_magic))
            .unwrap();
        assert_eq!(source.action_generation(), source_generation);
        assert_eq!(
            source.mesh().unwrap(),
            source_mesh,
            "detached staging changed old source"
        );
        assert_eq!(
            state.snapshot(42),
            gameplay,
            "presentation staging mutated gameplay"
        );
        let mut fx = effects::Effects::new(&gpu.device, &gpu.queue, format);
        assert_eq!(
            fx.reset_owned_for_restore(None),
            effects::OwnedRestoreStatus::Ready
        );
        if malformed {
            let capsule = state.restored_weather().unwrap();
            let decoded = crate::presentation_checkpoint::decode(capsule.payload()).unwrap();
            assert!(fire_restore::stage(
                decoded.fire_candidate.unwrap(),
                &state,
                candidate.source.as_deref(),
                &candidate.npcs,
                &fx,
                None
            )
            .is_err());
            // No paid receipt exists: malformed optional bytes cannot invent
            // one. The ordinary candidate remains intact after refusal.
            assert_clean(&candidate.npcs, &generations);
        } else {
            assert!(state.restored_weather().is_none());
        }
        let mut actor = mesh_renderer(
            &gpu,
            format,
            &source_mesh,
            &source.surface().unwrap(),
            state.actor_model(),
        );
        let mut preview = mesh_renderer(
            &gpu,
            format,
            &source.preview_mesh().unwrap(),
            &source.surface().unwrap(),
            Mat4::from_translation(state.spawn),
        );
        let mut weapon = MeshRenderer::new(&gpu.device, format);
        let mut weapon_item = (world_core::inventory::Item::TrainingBlade, None);
        let mut sidearm = (MeshRenderer::new(&gpu.device, format), None);
        let mut source = Some(Box::new(source));
        candidate.publish(Destination {
            source: &mut source,
            npcs: &mut npcs,
            actor: &mut actor,
            preview: &mut preview,
            weapon: &mut weapon,
            weapon_item: &mut weapon_item,
            sidearm: &mut sidearm,
        });
        assert_clean(&npcs, &generations);
        // Render the actual newly uploaded bodies/book/companion prop once
        // while Host remains held, with no controller or effects service.
        let mut floor = MeshRenderer::new(&gpu.device, format);
        let mut terrain = MeshData::new();
        terrain.push_triangle(
            [-30., 0., -30.],
            [30., 0., 30.],
            [30., 0., -30.],
            [0., 1., 0.],
            [0.2; 3],
        );
        floor.upload(&gpu.device, &gpu.queue, &terrain);
        let eye = Vec3::new(0., 5., 15.);
        let camera = (
            renderer::perspective(45f32.to_radians(), 16. / 9., 0.05, 100.)
                * Mat4::look_at_rh(eye, Vec3::Y, Vec3::Y),
            eye,
        );
        let mut draws = vec![&mut actor];
        for npc in &mut npcs {
            draws.push(&mut npc.renderer);
            if let Some((_, prop)) = &mut npc.weapon {
                draws.push(prop);
            }
        }
        let frame = floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            camera,
            (640, 360),
            &mut draws,
            None,
        );
        frame
            .write_png(&output.join(format!("{branch}.png")))
            .unwrap();
        assert!(state.authority.step(Vec2::ZERO, 0., 1. / 60.).is_err());
        state.authority.finish_presentation_restore(epoch).unwrap();
        state.authority.step(Vec2::ZERO, 0., 1. / 60.).unwrap();
        // Static-source worlds must still reset all NPC controllers and clear
        // the old static renderer's opacity without replacing its geometry.
        let previous: Vec<_> = npcs
            .iter()
            .map(|npc| npc.animation.action_generation())
            .collect();
        let static_candidate = stage_reset(
            &state,
            &session,
            None,
            &npcs,
            &[],
            Some(&motions),
            context(),
        )
        .unwrap();
        assert_clean(&static_candidate.npcs, &previous);
        let vertices = actor.upload_stats().uploaded_vertices;
        actor.set_layer_opacity(0.);
        preview.set_layer_opacity(0.);
        static_candidate.publish(Destination {
            source: &mut source,
            npcs: &mut npcs,
            actor: &mut actor,
            preview: &mut preview,
            weapon: &mut weapon,
            weapon_item: &mut weapon_item,
            sidearm: &mut sidearm,
        });
        assert!(source.is_none());
        assert_eq!(actor.upload_stats().uploaded_vertices, vertices);
        assert_eq!(actor.layer_opacity(), 1.);
        assert_eq!(preview.layer_opacity(), 1.);
        assert_clean(&npcs, &previous);
        report.push_str(&format!("PASS {branch}: disk Continue; held GPU submission; actual source/NPC reset; book/companion weapon; correct selected scale; source=None NPC reset\n"));
    }
    std::fs::write(output.join("report.txt"), report).unwrap();
}
