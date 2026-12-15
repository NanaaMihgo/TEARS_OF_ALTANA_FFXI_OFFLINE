//! Controlled owned-data end-to-end fixture. The arena, career, scroll and
//! Yagudo body association are trusted setup; all cast/save operations are real.
mod reset;
use super::*;
use crate::{avatar, effects, fire_restore, npc_animation, npc_body};
use renderer::mesh::MeshRenderer;
use std::{
    path::Path,
    time::{Duration, Instant},
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    campaign::Campaign,
    jobs::{Career, Job},
    spellbook::{Scroll, Spell},
};

fn authority() -> Authority {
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
            vec![Actor {
                id: 0x01064006,
                source_row: 6,
                name: "Yagudo fixture".into(),
                home: Vec3::new(4., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap(),
    );
    Authority::new_area(collision, Vec2::ZERO, 42, area).unwrap()
}
fn paid_setup() -> Authority {
    let mut host = authority();
    let mut cp = host.checkpoint();
    cp.career = Career::start_campaign(Job::BlackMage, Campaign::SanDoria).unwrap();
    let xp = world_core::campaign::progression()
        .unwrap()
        .threshold(13)
        .unwrap();
    {
        let data = cp.data_mut();
        let rules = world_core::job_content::rules_for(data.career).unwrap();
        data.career.award(xp, rules).unwrap();
        data.real_magic.adopt(data.career).unwrap();
        assert!(data.inventory.add(Scroll::Fire.item(), 1));
        assert!(data
            .real_magic
            .learn_scroll(
                &mut data.career,
                &mut data.inventory,
                Scroll::Fire,
                data.journey
            )
            .unwrap());
    }
    let caps = world_core::authority::checkpoint_resource_caps(&cp);
    cp.magic.mana = caps.mp;
    cp.health.hp = caps.hp;
    cp.position = Vec3::new(4., 0., 9.);
    host.restore(cp).unwrap();
    host
}
fn wait<T>(mut f: impl FnMut() -> Result<Option<T>, String>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(result) = f().unwrap() {
            return result;
        }
        assert!(
            Instant::now() < deadline,
            "bounded asynchronous fixture timed out"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}
/// Corrupt a nested controller/voice checksum while preserving the enclosing
/// aggregate checksum, forcing validation to reach the selected inner decoder.
fn corrupt_inner(candidate: &[u8], section: usize) -> Option<Vec<u8>> {
    assert!(section < 4 && &candidate[..8] == b"FIREAG02");
    let lengths = [56, 60, 64, 68]
        .map(|i| u32::from_le_bytes(candidate[i..i + 4].try_into().unwrap()) as usize);
    if lengths[section] == 0 {
        return None;
    }
    assert!(lengths[section] >= 32);
    let start = 76 + lengths[..section].iter().sum::<usize>();
    let end = candidate.len() - 32;
    assert!(start + lengths[section] <= end);
    let mut changed = candidate.to_vec();
    let inner_byte = if section == 3 {
        assert!(&candidate[start..start + 8] == b"FVOW0001");
        let snapshot_len =
            u32::from_le_bytes(candidate[start + 8..start + 12].try_into().unwrap()) as usize;
        assert!(snapshot_len >= 32 && 16 + snapshot_len <= lengths[section]);
        start + 16 + snapshot_len - 1
    } else {
        start + lengths[section] - 1
    };
    changed[inner_byte] ^= 1;
    let digest = asset_cache::external_decode::sha256(&changed[..end]);
    changed[end..].copy_from_slice(&digest);
    Some(changed)
}
fn source(
    registry: &Arc<asset_cache::avatar::Registry>,
    motions: &Arc<asset_cache::original_cast::CastMotions>,
) -> avatar::Playback {
    let body = registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .unwrap_or_else(|| {
            registry
                .character(world_core::appearance::Appearance::Default)
                .unwrap()
        });
    let mut playback = avatar::Playback::owned_fixture(
        body,
        registry.clone(),
        world_core::appearance::Appearance::Default,
    );
    playback.install_cast_motions(Some(motions));
    playback.set_cast_family(Some(asset_cache::original_cast::Family::Black));
    playback
}
fn mesh_renderer(
    gpu: &renderer::Headless,
    format: wgpu::TextureFormat,
    mesh: &MeshData,
    surface: &engine::surface::MeshSurface,
    model: Mat4,
) -> MeshRenderer {
    let mut renderer = MeshRenderer::new(&gpu.device, format);
    renderer.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    renderer
        .attach_surface(&gpu.device, &gpu.queue, mesh, surface)
        .unwrap();
    renderer.set_model(model);
    renderer
}
fn frame(
    gpu: &renderer::Headless,
    format: wgpu::TextureFormat,
    floor: &mut MeshRenderer,
    player: &mut MeshRenderer,
    npc: &mut crate::SceneNpc,
    fx: &mut effects::Effects,
    play: &PlayState,
) -> renderer::OffscreenFrame {
    let eye = Vec3::new(4., 5., 18.);
    let camera = (
        renderer::perspective(45f32.to_radians(), 16. / 9., 0.05, 100.)
            * Mat4::look_at_rh(eye, Vec3::new(4., 1., 3.), Vec3::Y),
        eye,
    );
    let mut actors = vec![player, &mut npc.renderer];
    actors.extend(
        fx.render_frozen(&gpu.device, &gpu.queue, format, play, eye)
            .unwrap(),
    );
    floor.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        camera,
        (640, 360),
        &mut actors,
        None,
    )
}
#[test]
fn paid_fire_actual_controllers_disk_cold_first_frame() {
    let Some(output) = std::env::var_os("FFXI_FIRE_AGGREGATE_OUTPUT") else {
        return;
    };
    assert_eq!(std::env::var("FFXI_AUDIO_DEVICE").unwrap(), "null");
    assert_eq!(std::env::var("FFXI_FIRE_DISTORTION").unwrap(), "normal");
    for key in [
        "FFXI_DATA_DIR",
        "FFXI_ARMORY_TEST_REGISTRY",
        "FFXI_CAST_MOTIONS",
        "FFXI_ACTION_EFFECTS",
        "FFXI_PC_SEMANTICS",
        "FFXI_CREATURE_SEMANTICS",
    ] {
        assert!(std::env::var_os(key).is_some(), "missing {key}");
    }
    let output = std::path::PathBuf::from(output);
    assert!(!output.exists(), "exclusive output required");
    let output_parent = output.parent().unwrap().canonicalize().unwrap();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(
        !output_parent.starts_with(repository),
        "owned captures must remain outside the repository"
    );
    std::fs::create_dir(&output).unwrap();
    let mut report = String::from("INCOMPLETE\ncontrolled area, trusted BLM13/scroll, owned Hume and Yagudo body association; normal paid host request and real presentation save/continue; null audio, not earned or native-device acceptance\n");
    std::fs::write(output.join("report.txt"), &report).unwrap();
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
    let root = std::env::var_os("FFXI_DATA_DIR").unwrap();
    let rig = Arc::new(
        asset_cache::creature::Creature::load_owned_candidate(
            Path::new(&root),
            Path::new("ROM/6/87.DAT"),
        )
        .unwrap(),
    );
    let gpu = renderer::Headless::new().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut terrain = MeshData::new();
    terrain.push_triangle(
        [-30., 0., -30.],
        [30., 0., 30.],
        [30., 0., -30.],
        [0., 1., 0.],
        [0.16; 3],
    );
    terrain.push_triangle(
        [-30., 0., -30.],
        [-30., 0., 30.],
        [30., 0., 30.],
        [0., 1., 0.],
        [0.16; 3],
    );
    let mut floor = MeshRenderer::new(&gpu.device, format);
    floor.upload(&gpu.device, &gpu.queue, &terrain);
    let profile_root = output.join("profile");
    std::fs::create_dir_all(&profile_root).unwrap();
    let store = crate::save::SaveStore::new(&profile_root, 42);
    let mut initial = Client::fixture(paid_setup(), profile_root.clone(), store.clone()).unwrap();
    initial.enter("Firefixture".into()).unwrap();
    let mut play = PlayState::from_client(initial, Some(store.clone()));
    let mut player = source(&registry, &motions);
    let mut npc = npc_body::upload(
        &gpu.device,
        &gpu.queue,
        format,
        0x01064006,
        npc_animation::Playback::creature(rig.clone()),
        1.,
    )
    .unwrap();
    assert!(
        player.action_semantics().is_some(),
        "matching Hume semantic bank required"
    );
    assert!(
        npc.animation.creature_semantics().is_some(),
        "matching Yagudo semantic bank required"
    );
    let mut fx = effects::Effects::new(&gpu.device, &gpu.queue, format);
    assert!(fx.has_owned_action_cache());
    let audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
    audio.active(true);
    // Initial scene observation is reconstruction and intentionally mutes
    // historical one-shots. Bind actual actor lives before the paid cast.
    player.set_action_scene(Some(42));
    player.set_action_tick(play.clock.ticks());
    npc.animation.set_action_scene(Some(42));
    npc.animation.set_action_tick(play.clock.ticks());
    let initial_poses =
        crate::collect_action_poses(&play, Some(&player), std::slice::from_ref(&npc));
    fx.prepare_fire(&play, true, &initial_poses);
    let _ = fx
        .update_all(
            &gpu.device,
            &gpu.queue,
            format,
            &play,
            true,
            Vec3::new(4., 5., 18.),
            &initial_poses,
            Some(&audio),
        )
        .unwrap();
    let phase = std::env::var("FFXI_FIRE_AGGREGATE_PHASE").unwrap_or_else(|_| "casting".into());
    assert!(["casting", "impact", "tail", "interrupt"].contains(&phase.as_str()));
    let pre = play.magic.mana;
    assert!(play.command(Command::SelectTarget(Some(npc.id))));
    assert!(play.command(Command::CastReal(Spell::Fire)));
    let paid = play.magic.mana;
    assert!(paid < pre);
    assert!(matches!(
        play.fire_witness.receipt().unwrap().phase,
        world_core::fire_witness::Phase::Casting
    ));
    let mut reached = false;
    for step in 0..600 {
        player.set_cast(play.cast_phase());
        player.set_cast_host_age(effects::cast_host_age(play.real_magic));
        player.set_action_scene(Some(42));
        player.set_action_tick(play.clock.ticks());
        player
            .update_action(false, true, 1. / 60., None, None)
            .unwrap();
        npc.animation.set_action_scene(Some(42));
        npc.animation.set_action_tick(play.clock.ticks());
        npc.animation.update(&play, npc.id, true, 1. / 60.).unwrap();
        let poses = crate::collect_action_poses(&play, Some(&player), std::slice::from_ref(&npc));
        fx.prepare_fire(&play, true, &poses);
        let _ = fx
            .update_all(
                &gpu.device,
                &gpu.queue,
                format,
                &play,
                true,
                Vec3::new(4., 5., 18.),
                &poses,
                Some(&audio),
            )
            .unwrap();
        play.update(Vec2::ZERO, 1. / 60.);
        if phase == "interrupt" && step == 23 {
            assert!(play.command(Command::Input {
                movement: Vec2::X,
                yaw: 0.
            }));
        }
        let receipt = play
            .fire_witness
            .receipt()
            .expect("Fire receipt retired before checkpoint");
        reached = match (phase.as_str(), receipt.phase) {
            ("casting", world_core::fire_witness::Phase::Casting) => step >= 23,
            ("interrupt", world_core::fire_witness::Phase::Interrupted { .. }) => true,
            ("impact", world_core::fire_witness::Phase::Result { .. }) => true,
            ("tail", world_core::fire_witness::Phase::Result { tick, .. }) => {
                play.clock.ticks().saturating_sub(tick) >= 20
            }
            _ => false,
        };
        if reached {
            break;
        }
    }
    assert!(
        reached,
        "requested Fire phase was not reached by ordinary host combat"
    );
    // The current host and both controllers must be serviced at the same tick.
    player.set_cast(play.cast_phase());
    player.set_cast_host_age(effects::cast_host_age(play.real_magic));
    player.set_action_tick(play.clock.ticks());
    npc.animation.set_action_tick(play.clock.ticks());
    player
        .update_action(false, true, 1. / 60., None, None)
        .unwrap();
    npc.animation.update(&play, npc.id, true, 1. / 60.).unwrap();
    let poses = crate::collect_action_poses(&play, Some(&player), std::slice::from_ref(&npc));
    fx.prepare_fire(&play, true, &poses);
    let _ = fx
        .update_all(
            &gpu.device,
            &gpu.queue,
            format,
            &play,
            true,
            Vec3::new(4., 5., 18.),
            &poses,
            Some(&audio),
        )
        .unwrap();
    let mut draw_player = mesh_renderer(
        &gpu,
        format,
        &player.mesh().unwrap(),
        &player.surface().unwrap(),
        play.actor_model(),
    );
    draw_player.set_fire_body_color(
        fx.fire_body_color(effects::ActorId::Player, player.action_generation()),
    );
    npc.renderer.set_fire_body_color(fx.fire_body_color(
        effects::ActorId::Npc(npc.id),
        npc.animation.action_generation().unwrap(),
    ));
    npc.renderer
        .update_dynamic(&gpu.queue, &npc.animation.mesh().unwrap())
        .unwrap();
    let actual = play.npcs.iter().find(|n| n.id == npc.id).unwrap();
    npc.renderer
        .set_model(crate::play::npc_model(&play, actual) * npc.local);
    let mut warm = frame(
        &gpu,
        format,
        &mut floor,
        &mut draw_player,
        &mut npc,
        &mut fx,
        &play,
    );
    warm.write_png(&output.join("warm.png")).unwrap();
    let capture = if std::env::var_os("FFXI_FIRE_APP_SAVE").is_some() {
        // Exercise the same viewer ownership fence used by App's F5 path.
        play.enable_weather_checkpoint(true);
        audio.active(false);
        assert_eq!(
            play.save_key(KeyCode::F5, false, &store),
            KeyAction::Handled
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while play.weather_save_ticket().is_none() {
            play.poll_storage();
            assert!(Instant::now() < deadline, "F5 never reached capture");
            std::thread::sleep(Duration::from_millis(1));
        }
        let ticket = play.weather_save_ticket().unwrap().clone();
        assert_eq!(ticket.tick, play.clock.ticks());
        let mut runtime = crate::presentation_runtime::Runtime::default();
        let mut retries = 0;
        runtime.capture_submitted(
            &mut play,
            Some(&player),
            std::slice::from_ref(&npc),
            &fx,
            Some(&audio),
            None,
        );
        while play.storage_pending() || runtime.saving() {
            play.poll_storage();
            runtime.poll_save(&mut play, Some(&player), std::slice::from_ref(&npc), &fx);
            retries = retries.max(runtime.save_retry_count());
            if !runtime.saving() {
                break;
            }
            runtime.reconcile_save_frame(&mut play, &mut fx, Some(&audio), Vec3::new(4., 5., 18.));
            warm = frame(
                &gpu,
                format,
                &mut floor,
                &mut draw_player,
                &mut npc,
                &mut fx,
                &play,
            );
            runtime.capture_submitted(
                &mut play,
                Some(&player),
                std::slice::from_ref(&npc),
                &fx,
                Some(&audio),
                None,
            );
            assert!(Instant::now() < deadline, "App capture did not finish");
        }
        warm.write_png(&output.join("warm.png")).unwrap();
        assert_eq!(
            play.clock.ticks(),
            ticket.tick,
            "F5 must not advance gameplay"
        );
        report.push_str(&format!(
            "production_save_runtime=true worker_census_retries={retries}\n"
        ));
        None
    } else {
        let camera = crate::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let mut pending = play
            .authority
            .begin_presentation_save(&store, camera)
            .unwrap();
        let ticket = wait(|| pending.poll(&mut play.authority).transpose());
        assert_eq!(ticket.tick, play.clock.ticks());
        assert!(
            play.authority.step(Vec2::ZERO, 0., 1. / 60.).is_err(),
            "save barrier must hold authority"
        );
        let mut retries = 0;
        let voices = loop {
            let Some(mut ticket) = fx.begin_owned_fire_voice_capture(&audio).unwrap() else {
                break None;
            };
            let deadline = Instant::now() + Duration::from_secs(10);
            let outcome = loop {
                match ticket.try_take_classified() {
                    Ok(Some(snapshot)) => break Ok(snapshot),
                    Ok(None) => {
                        assert!(Instant::now() < deadline, "audio fence timed out");
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    Err(error) => break Err(error),
                }
            };
            match outcome {
                Ok(snapshot) => break Some(snapshot),
                Err(audio::playback::checkpoint::CaptureFailure::CensusChanged) if retries < 4 => {
                    retries += 1;
                    fx.reconcile_fire_capture_audio(&play, Vec3::new(4., 5., 18.), &audio)
                        .unwrap();
                    warm = frame(
                        &gpu,
                        format,
                        &mut floor,
                        &mut draw_player,
                        &mut npc,
                        &mut fx,
                        &play,
                    );
                    warm.write_png(&output.join("warm.png")).unwrap();
                }
                Err(error) => panic!("audio fence failed: {error}"),
            }
        };
        if std::env::var_os("FFXI_FIRE_REQUIRE_RETRY").is_some() {
            assert!(retries > 0, "actual census race was not observed");
        }
        report.push_str(&format!("worker_census_retries={retries}\n"));
        if phase == "casting" {
            assert!(voices.is_some(), "actual active Fire voice required");
        }
        let poses = crate::collect_action_poses(&play, Some(&player), std::slice::from_ref(&npc));
        let capture = fire_restore::capture(
            &play,
            Some(&player),
            std::slice::from_ref(&npc),
            &fx,
            &poses,
            voices,
        )
        .unwrap()
        .expect("actual witnessed Fire capture");
        let payload =
            crate::presentation_checkpoint::encode_with_fire(None, &[], capture.bytes()).unwrap();
        let mut pending = play
            .authority
            .commit_presentation_save(ticket, Some(payload))
            .unwrap();
        wait(|| pending.poll(&mut play.authority).transpose());
        Some(capture)
    };
    let saved = play.snapshot(42);
    let mut cold_client = Client::fixture(paid_setup(), profile_root, store.clone()).unwrap();
    cold_client.require_presentation_restore_ack().unwrap();
    cold_client.enter("Firefixture".into()).unwrap();
    if let Some(epoch) = cold_client.snapshot().pending_presentation_restore {
        cold_client.finish_presentation_restore(epoch).unwrap();
    }
    cold_client.load(&store).unwrap();
    let epoch = cold_client
        .snapshot()
        .pending_presentation_restore
        .expect("real restored epoch held");
    let mut cold = PlayState::from_client(cold_client, Some(store.clone()));
    assert!(
        cold.authority.step(Vec2::ZERO, 0., 1. / 60.).is_err(),
        "host must stay frozen before first draw"
    );
    assert_eq!(cold.snapshot(42), saved);
    let capsule = cold.restored_weather().unwrap();
    let encoded = crate::presentation_checkpoint::decode(capsule.payload()).unwrap();
    let candidate = encoded.fire_candidate.unwrap();
    if phase == "casting" {
        assert!(
            u32::from_le_bytes(candidate[68..72].try_into().unwrap()) > 0,
            "casting save must include actual fenced audio"
        );
    }
    let mut cold_player = source(&registry, &motions);
    let mut cold_npc = npc_body::upload(
        &gpu.device,
        &gpu.queue,
        format,
        npc.id,
        npc_animation::Playback::creature(rig.clone()),
        1.,
    )
    .unwrap();
    let mut cold_fx = effects::Effects::new(&gpu.device, &gpu.queue, format);
    let cold_audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
    cold_audio.active(true);
    let before_player_mesh = cold_player.mesh().unwrap();
    let before_npc_mesh = cold_npc.animation.mesh().unwrap();
    let before_source_generation = cold_player.action_generation();
    let before_target_generation = cold_npc.animation.action_generation().unwrap();
    let before_source_holds =
        cold_fx.actor_hold_count(effects::ActorId::Player, before_source_generation);
    let before_target_holds =
        cold_fx.actor_hold_count(effects::ActorId::Npc(cold_npc.id), before_target_generation);
    let before_audio_epoch = cold_audio.fire_voice_epoch();
    let actual = cold.npcs.iter().find(|n| n.id == cold_npc.id).unwrap();
    cold_npc
        .renderer
        .set_model(crate::play::npc_model(&cold, actual) * cold_npc.local);
    let mut before_renderer = mesh_renderer(
        &gpu,
        format,
        &before_player_mesh,
        &cold_player.surface().unwrap(),
        cold.actor_model(),
    );
    let before_effect_frame = frame(
        &gpu,
        format,
        &mut floor,
        &mut before_renderer,
        &mut cold_npc,
        &mut cold_fx,
        &cold,
    );
    let before_failure = cold.snapshot(42);
    for section in [1, 3] {
        let Some(inner_bad) = corrupt_inner(candidate, section) else {
            continue;
        };
        let result = fire_restore::stage(
            &inner_bad,
            &cold,
            Some(&cold_player),
            std::slice::from_ref(&cold_npc),
            &cold_fx,
            Some(&cold_audio),
        );
        let error = match result {
            Ok(_) => panic!("corrupted nested section {section} was admitted"),
            Err(error) => error,
        };
        assert!(
            !error.contains("aggregate checksum"),
            "test must reach the inner decoder: {error}"
        );
        assert_eq!(cold.snapshot(42), before_failure);
        assert_eq!(cold_player.mesh().unwrap(), before_player_mesh);
        assert_eq!(cold_npc.animation.mesh().unwrap(), before_npc_mesh);
        assert_eq!(
            cold_fx.actor_hold_count(effects::ActorId::Player, before_source_generation),
            before_source_holds
        );
        assert_eq!(
            cold_fx.actor_hold_count(effects::ActorId::Npc(cold_npc.id), before_target_generation),
            before_target_holds
        );
        assert_eq!(cold_audio.fire_voice_epoch(), before_audio_epoch);
        let after = frame(
            &gpu,
            format,
            &mut floor,
            &mut before_renderer,
            &mut cold_npc,
            &mut cold_fx,
            &cold,
        );
        assert_eq!(
            after.pixels, before_effect_frame.pixels,
            "rejected nested section changed retained visual state"
        );
    }
    let other_rig = Arc::new(
        asset_cache::creature::Creature::load_owned_candidate(
            Path::new(&root),
            Path::new("ROM/6/92.DAT"),
        )
        .unwrap(),
    );
    assert_ne!(other_rig.identity().unwrap(), rig.identity().unwrap());
    let wrong_npc = npc_body::upload(
        &gpu.device,
        &gpu.queue,
        format,
        npc.id,
        npc_animation::Playback::creature(other_rig),
        1.,
    )
    .unwrap();
    assert!(
        fire_restore::stage(
            candidate,
            &cold,
            Some(&cold_player),
            std::slice::from_ref(&wrong_npc),
            &cold_fx,
            Some(&cold_audio)
        )
        .is_err(),
        "different actual creature rig must refuse"
    );
    let mut stale = PlayState::from_client(Client::diagnostic(paid_setup()).unwrap(), None);
    stale.update(Vec2::ZERO, 1. / 60.);
    assert!(stale.command(Command::SelectTarget(Some(npc.id))));
    assert!(stale.command(Command::CastReal(Spell::Fire)));
    assert_ne!(
        stale.clock.ticks(),
        cold.clock.ticks(),
        "fixture requires a genuinely different paid action boundary"
    );
    assert!(
        fire_restore::stage(
            candidate,
            &stale,
            Some(&cold_player),
            std::slice::from_ref(&cold_npc),
            &cold_fx,
            Some(&cold_audio)
        )
        .is_err(),
        "different actual paid action must refuse"
    );
    assert_eq!(cold.snapshot(42), before_failure);
    assert_eq!(cold_player.mesh().unwrap(), before_player_mesh);
    assert_eq!(cold_npc.animation.mesh().unwrap(), before_npc_mesh);
    assert_eq!(cold_audio.fire_voice_epoch(), before_audio_epoch);
    let after_stale = frame(
        &gpu,
        format,
        &mut floor,
        &mut before_renderer,
        &mut cold_npc,
        &mut cold_fx,
        &cold,
    );
    assert_eq!(
        after_stale.pixels, before_effect_frame.pixels,
        "stale rejection changed presentation"
    );
    let mut corrupt = candidate.to_vec();
    let end = corrupt.len() - 1;
    corrupt[end] ^= 1;
    let before_failure = cold.snapshot(42);
    assert!(fire_restore::stage(
        &corrupt,
        &cold,
        Some(&cold_player),
        std::slice::from_ref(&cold_npc),
        &cold_fx,
        Some(&cold_audio)
    )
    .is_err());
    assert_eq!(
        cold.snapshot(42),
        before_failure,
        "failed staging must not mutate gameplay"
    );
    let mut stage = fire_restore::stage(
        candidate,
        &cold,
        Some(&cold_player),
        std::slice::from_ref(&cold_npc),
        &cold_fx,
        Some(&cold_audio),
    )
    .unwrap();
    let pending = wait(|| stage.try_take());
    let mut actor = MeshRenderer::new(&gpu.device, format);
    let mut preview = MeshRenderer::new(&gpu.device, format);
    let mut weapon = MeshRenderer::new(&gpu.device, format);
    let mut weapon_item = (world_core::inventory::Item::BronzeSword, None);
    let mut sidearm = (MeshRenderer::new(&gpu.device, format), None);
    let worker = fire_restore::publish(
        pending,
        fire_restore::Scene {
            state: &cold,
            source: &mut cold_player,
            npcs: std::slice::from_mut(&mut cold_npc),
            effects: &mut cold_fx,
            actor: &mut actor,
            preview: &mut preview,
            weapon: &mut weapon,
            weapon_item: &mut weapon_item,
            sidearm: &mut sidearm,
        },
        fire_restore::Gpu {
            device: &gpu.device,
            queue: &gpu.queue,
            format,
        },
    )
    .unwrap();
    let stream = worker.map(|worker| {
        let stream = worker.stream();
        cold_audio.publish_fire_restore(worker);
        wait(|| {
            cold_audio
                .fire_restore_committed(stream)
                .map(|ready| ready.then_some(()))
        });
        stream
    });
    let actual = cold.npcs.iter().find(|n| n.id == cold_npc.id).unwrap();
    actor.set_fire_body_color(
        cold_fx.fire_body_color(effects::ActorId::Player, cold_player.action_generation()),
    );
    cold_npc
        .renderer
        .set_fire_body_color(cold_fx.fire_body_color(
            effects::ActorId::Npc(cold_npc.id),
            cold_npc.animation.action_generation().unwrap(),
        ));
    cold_npc
        .renderer
        .set_model(crate::play::npc_model(&cold, actual) * cold_npc.local);
    let restored = frame(
        &gpu,
        format,
        &mut floor,
        &mut actor,
        &mut cold_npc,
        &mut cold_fx,
        &cold,
    );
    restored.write_png(&output.join("cold.png")).unwrap();
    assert_eq!(
        warm.pixels, restored.pixels,
        "first frozen frame must match"
    );
    assert_eq!(cold.magic.mana, paid);
    if let Some(capture) = capture {
        capture.release();
    }
    audio.active(true);
    cold.authority.finish_presentation_restore(epoch).unwrap();
    if let Some(stream) = stream {
        assert!(cold_audio.release_fire_restore(stream));
    }
    for step in 1..=40 {
        play.update(Vec2::ZERO, 1. / 60.);
        player.set_cast(play.cast_phase());
        player.set_cast_host_age(effects::cast_host_age(play.real_magic));
        player.set_action_tick(play.clock.ticks());
        player
            .update_action(false, true, 1. / 60., None, None)
            .unwrap();
        npc.animation.set_action_tick(play.clock.ticks());
        npc.animation.update(&play, npc.id, true, 1. / 60.).unwrap();
        let warm_poses =
            crate::collect_action_poses(&play, Some(&player), std::slice::from_ref(&npc));
        fx.prepare_fire(&play, true, &warm_poses);
        let _ = fx
            .update_all(
                &gpu.device,
                &gpu.queue,
                format,
                &play,
                true,
                Vec3::new(4., 5., 18.),
                &warm_poses,
                Some(&audio),
            )
            .unwrap();
        cold.update(Vec2::ZERO, 1. / 60.);
        cold_player.set_cast(cold.cast_phase());
        cold_player.set_cast_host_age(effects::cast_host_age(cold.real_magic));
        cold_player.set_action_tick(cold.clock.ticks());
        cold_player
            .update_action(false, true, 1. / 60., None, None)
            .unwrap();
        cold_npc.animation.set_action_tick(cold.clock.ticks());
        cold_npc
            .animation
            .update(&cold, cold_npc.id, true, 1. / 60.)
            .unwrap();
        let poses =
            crate::collect_action_poses(&cold, Some(&cold_player), std::slice::from_ref(&cold_npc));
        cold_fx.prepare_fire(&cold, true, &poses);
        let _ = cold_fx
            .update_all(
                &gpu.device,
                &gpu.queue,
                format,
                &cold,
                true,
                Vec3::new(4., 5., 18.),
                &poses,
                Some(&cold_audio),
            )
            .unwrap();
        assert_eq!(cold.magic.mana, paid, "Continue must not repeat MP payment");
        assert_eq!(
            cold.snapshot(42),
            play.snapshot(42),
            "host gameplay diverged at future tick {step}"
        );
        if [1, 20, 40].contains(&step) {
            draw_player
                .update_dynamic(&gpu.queue, &player.mesh().unwrap())
                .unwrap();
            draw_player.set_model(play.actor_model());
            draw_player.set_fire_body_color(
                fx.fire_body_color(effects::ActorId::Player, player.action_generation()),
            );
            npc.renderer
                .update_dynamic(&gpu.queue, &npc.animation.mesh().unwrap())
                .unwrap();
            npc.renderer.set_fire_body_color(fx.fire_body_color(
                effects::ActorId::Npc(npc.id),
                npc.animation.action_generation().unwrap(),
            ));
            let warm_target = play.npcs.iter().find(|n| n.id == npc.id).unwrap();
            npc.renderer
                .set_model(crate::play::npc_model(&play, warm_target) * npc.local);
            actor
                .update_dynamic(&gpu.queue, &cold_player.mesh().unwrap())
                .unwrap();
            actor.set_model(cold.actor_model());
            actor.set_fire_body_color(
                cold_fx.fire_body_color(effects::ActorId::Player, cold_player.action_generation()),
            );
            cold_npc
                .renderer
                .update_dynamic(&gpu.queue, &cold_npc.animation.mesh().unwrap())
                .unwrap();
            cold_npc
                .renderer
                .set_fire_body_color(cold_fx.fire_body_color(
                    effects::ActorId::Npc(cold_npc.id),
                    cold_npc.animation.action_generation().unwrap(),
                ));
            let cold_target = cold.npcs.iter().find(|n| n.id == cold_npc.id).unwrap();
            cold_npc
                .renderer
                .set_model(crate::play::npc_model(&cold, cold_target) * cold_npc.local);
            let a = frame(
                &gpu,
                format,
                &mut floor,
                &mut draw_player,
                &mut npc,
                &mut fx,
                &play,
            );
            let b = frame(
                &gpu,
                format,
                &mut floor,
                &mut actor,
                &mut cold_npc,
                &mut cold_fx,
                &cold,
            );
            assert_eq!(
                a.pixels, b.pixels,
                "presentation diverged at future tick {step}"
            );
        }
    }
    report.push_str(&format!(
        "PASS {phase} host_tick={} spent_mp={} adapter={:?}\n",
        cold.clock.ticks(),
        pre - paid,
        gpu.adapter_info
    ));
    std::fs::write(
        output.join("report.txt"),
        report.replacen("INCOMPLETE", "PASS", 1),
    )
    .unwrap();
}
