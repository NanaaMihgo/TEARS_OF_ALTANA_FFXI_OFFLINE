//! Controlled pre-KO host fixture, not earned Moon Reading admission/balance.
//! Owned textured body+primary alpha only; every other consumer stays omitted.
use super::*;
use crate::npc_animation::Playback;
use asset_cache::{creature::Creature, creature_defeat::Bank};
use std::path::Path;
const ACTOR: u32 = 0x010aa001;
const SCENE: u64 = 0xfed0_fed0_0000_0170;

fn arena() -> Authority {
    use world_core::area::{Actor, Binding, Definition, Role};
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SCENE,
                area_ordinal: 170,
                entity_slot: 6890,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: ACTOR,
                source_row: 1,
                name: "Fenrir Prime".into(),
                home: Vec3::new(2., 0., 0.),
                radius: 0.4,
                height: 1.5,
                role: Role::Hostile,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-60., 0., -60.], [60., 0., 60.], [60., 0., -60.]],
            [[-60., 0., -60.], [-60., 0., 60.], [60., 0., 60.]],
        ]),
        Vec2::ZERO,
        SCENE,
        area,
    )
    .unwrap()
}
fn playback(actor: &Arc<Creature>, bank: &Arc<Bank>) -> Playback {
    let mut p = Playback::creature(actor.clone());
    if std::env::var_os("FFXI_FENRIR_CAPTURE_REQUIRE_AUTO").is_some() {
        assert!(
            matches!(&p, Playback::Creature { fenrir: Some(_), .. }),
            "normal Playback constructor must discover the exact sidecar through FFXI_FENRIR_DEFEAT"
        );
    } else {
        p.attach_fenrir_defeat(bank.clone()).unwrap();
    }
    p
}
fn set_age(mut saved: crate::save::Snapshot, age: u16) -> crate::save::Snapshot {
    assert!(age < 600);
    let mut record = saved.area_combat.encode();
    let count = usize::from(u16::from_le_bytes(record[4..6].try_into().unwrap()));
    let index = (0..count)
        .find(|i| u32::from_le_bytes(record[16 + i * 8..20 + i * 8].try_into().unwrap()) == ACTOR)
        .unwrap();
    record[20 + index * 8..24 + index * 8].copy_from_slice(&(600 - u32::from(age)).to_le_bytes());
    saved.area_combat = world_core::area_combat::Population::decode(&record).unwrap();
    saved
}

#[test]
fn fenrir_defeat_owned_host_gpu_and_disk_cold_motion_alpha_only() {
    let (Some(root), Some(output)) = (
        std::env::var_os("FFXI_DATA_DIR"),
        std::env::var_os("FFXI_FENRIR_CAPTURE_OUTPUT"),
    ) else {
        return;
    };
    let root = Path::new(&root);
    let output = std::path::PathBuf::from(output);
    assert!(output.is_absolute());
    std::fs::create_dir(&output).expect("exclusive new capture output required");
    let report = output.join("report.txt");
    std::fs::write(
        &report,
        "INCOMPLETE controlled Fenrir motion/primary-alpha proof\n",
    )
    .unwrap();
    let actor =
        Arc::new(Creature::load_owned_hidden_defeat(root, Path::new("ROM/97/67.DAT")).unwrap());
    let old = actor.encode().unwrap();
    let bank = Arc::new(Bank::bake(root, &actor).unwrap());
    bank.write(&output.join("fenrir.defeat")).unwrap();
    assert_eq!(
        actor.encode().unwrap(),
        old,
        "legacy creature bytes unchanged"
    );
    let mut authority = arena();
    // Explicit trusted pre-KO setup only. Eligibility, payment/action timing,
    // impact and victory/population clocks are still the ordinary host path.
    let mut cp = authority.checkpoint();
    let mut round = world_core::practice::Round::for_opponent(
        world_core::practice::Opponent::Area(ACTOR),
        cp.health.hp,
    );
    round.enemy_hp = 1;
    cp.practice = Some(round);
    cp.area_motion = world_core::area_motion::Motion::from_population(
        authority.state().area.as_deref().unwrap(),
        &cp.area_combat,
        cp.practice,
    );
    authority.restore(cp).unwrap();
    let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
    assert!(
        play.command(Command::Attack),
        "ordinary host attack must be accepted"
    );
    for _ in 0..120 {
        if play
            .practice
            .is_some_and(|r| r.outcome == world_core::practice::Outcome::Won)
        {
            break;
        }
        play.update(Vec2::ZERO, 1. / 60.);
    }
    assert!(play
        .practice
        .is_some_and(|r| r.outcome == world_core::practice::Outcome::Won));
    let remaining = play.area_combat.remaining(ACTOR).unwrap();
    assert!(
        (590..=600).contains(&remaining),
        "normal victory starts actual saved population timer"
    );
    let won = play.snapshot(SCENE);
    let baseline_wins = play.progression.wins;
    let baseline_wallet = play.wallet;
    let gpu = renderer::Headless::new().expect("owned Fenrir GPU proof requires GPU");
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        assert!(gpu.adapter_info.name.contains(&expected));
    }
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let initial = bank.alpha(0);
    assert_eq!(initial, 1.);
    let mesh = actor.mesh(asset_cache::creature::Motion::Idle, 0.).unwrap();
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for v in &mesh.vertices {
        let p = Vec3::from(v.position);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let center = (lo + hi) * 0.5;
    let radius = (hi - lo).length().max(1.);
    let eye = center + Vec3::new(radius * 0.7, radius * 0.25, radius * 1.2);
    let vp = glam::Mat4::perspective_rh(45f32.to_radians(), 4. / 3., 0.1, radius * 10.)
        * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
    let mut scene = renderer::mesh::MeshRenderer::new_with_cull(&gpu.device, format, None);
    let mut p = playback(&actor, &bank);
    let mut renderer = renderer::mesh::MeshRenderer::new_with_cull(&gpu.device, format, None);
    renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    renderer
        .attach_surface(&gpu.device, &gpu.queue, &mesh, &actor.surface().unwrap())
        .unwrap();
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let mut notes = vec![
        format!("adapter={:?}", gpu.adapter_info),
        format!("omitted={:?}", bank.omitted()),
        format!(
            "binding={}",
            if std::env::var_os("FFXI_FENRIR_CAPTURE_REQUIRE_AUTO").is_some() {
                "production Playback constructor via FFXI_FENRIR_DEFEAT; no test attachment"
            } else {
                "explicit test-only sidecar attachment; environment discovery not proved"
            }
        ),
    ];
    let mut visible_pixels = None;
    for age in [
        (600 - remaining) as u16,
        70,
        109,
        131,
        160,
        182,
        200,
        269,
        270,
    ] {
        // For frames beyond the actual first impact this controlled fixture
        // advances the real host, never rewrites the population timer.
        while play.area_combat.remaining(ACTOR).unwrap() > 600 - u32::from(age) {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        if let Some(mesh) = p.update(&play, ACTOR, true, 1. / 60.).unwrap() {
            renderer.update_dynamic(&gpu.queue, &mesh).unwrap();
        }
        let alpha = p.defeat_alpha(&play, ACTOR).unwrap();
        renderer.set_layer_opacity(alpha);
        let shown = p.visible(&play, ACTOR);
        let frame = if shown {
            scene.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (640, 480),
                &mut renderer,
            )
        } else {
            scene.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 480)
        };
        frame
            .write_png(&output.join(format!("fenrir-age{age:03}.png")))
            .unwrap();
        let saved = play.snapshot(SCENE);
        let store = crate::save::SaveStore::new(&output.join(format!("cold-{age:03}")), SCENE);
        store.write(saved.clone()).unwrap();
        let loaded = store.read().unwrap();
        assert_eq!(saved, loaded);
        let mut cold = PlayState::from_client(Client::diagnostic(arena()).unwrap(), None);
        cold.restore(loaded, SCENE).unwrap();
        assert_eq!(
            cold.snapshot(SCENE),
            saved,
            "complete restored gameplay at{age}"
        );
        let mut fresh = playback(&actor, &bank);
        fresh.update(&cold, ACTOR, false, 0.).unwrap();
        assert_eq!(
            fresh.mesh().unwrap(),
            p.mesh().unwrap(),
            "fresh process-local binding at{age}"
        );
        assert_eq!(fresh.defeat_alpha(&cold, ACTOR), Some(alpha));
        assert_eq!(fresh.visible(&cold, ACTOR), shown);
        renderer
            .update_dynamic(&gpu.queue, &fresh.mesh().unwrap())
            .unwrap();
        renderer.set_layer_opacity(alpha);
        let cold_frame = if shown {
            scene.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (640, 480),
                &mut renderer,
            )
        } else {
            scene.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 480)
        };
        assert_eq!(
            frame.pixels, cold_frame.pixels,
            "exact GPU disk/cold snapshot at{age}"
        );
        let frozen = cold.snapshot(SCENE);
        cold.toggle_pause();
        let paused = cold.snapshot(SCENE);
        for _ in 0..12 {
            cold.update(Vec2::ZERO, 1. / 60.);
            assert!(fresh.update(&cold, ACTOR, false, 99.).unwrap().is_none());
        }
        assert_eq!(cold.snapshot(SCENE), paused);
        cold.toggle_pause();
        assert_eq!(cold.snapshot(SCENE).area_combat, frozen.area_combat);
        assert_eq!(play.progression.wins, baseline_wins);
        assert_eq!(play.wallet, baseline_wallet);
        if age == 70 {
            visible_pixels = Some(frame.pixels.clone());
        }
        if age >= 182 {
            assert!(!shown, "primary alpha is fully invisible");
            assert_ne!(visible_pixels.as_ref().unwrap(), &frame.pixels);
        }
        notes.push(format!("PASS host-age{age} remaining={} alpha={alpha} shown={shown};exact disk/new-client/GPU;pause;reward nonrepeat",play.area_combat.remaining(ACTOR).unwrap()));
    }
    // Loss/stop-style recovery must never borrow the victory presentation.
    let mut recovery = PlayState::from_client(Client::diagnostic(arena()).unwrap(), None);
    let mut saved = set_age(won, 420); // remaining180 is ambiguous/recovery, not supported KO age.
    saved.practice = None;
    recovery.restore(saved, SCENE).unwrap();
    let mut p = playback(&actor, &bank);
    p.update(&recovery, ACTOR, false, 0.).unwrap();
    assert_eq!(p.defeat_alpha(&recovery, ACTOR), Some(1.));
    notes.insert(0,"PASS CONTROLLED Fenrir motion+primary-alpha ONLY: actual owned body/materials/sidecar; synthetic flat area and trusted1HP pre-KO round, normal host Attack/impact/victory and subsequent host ticks; disk snapshot/new-client exact core GPU reconstruction; deterministic idle lower pose; no earned Moon Reading/admission, full routine, particles/audio/secondary colour/scale/controls or historical native blend claim.".into());
    std::fs::write(&report, notes.join("\n") + "\n").unwrap();
}
