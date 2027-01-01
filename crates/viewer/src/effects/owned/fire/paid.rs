//! Controlled host acceptance: trusted campaign/career/scroll and target-body
//! association, followed by normal authority requests and ticks.
use super::*;
use crate::effects::{ActorId, ActorPose, SemanticBinding};
use asset_cache::{
    action_effects::{self, Cache},
    character::Locomotion,
    creature::{Creature, Motion},
    creature_semantics, pc_semantics,
};
use engine::mesh::MeshData;
use std::path::Path;
use world_core::{
    authority::{Command, Request},
    battle::{Kind, Source},
    campaign::Campaign,
    jobs::{Career, Job},
    spellbook::{Scroll, Spell},
};

fn service(cache: Cache) -> super::super::Owned {
    super::super::Owned {
        cache: std::sync::Arc::new(cache),
        fire_normal_visible: true,
        root_points: px::Point::root_table(),
        running: Vec::new(),
        seen: None,
        last_tick: None,
        scene: None,
        lives: Vec::new(),
        hold_book: Default::default(),
        next_instance: 1,
        voices: Default::default(),
        reaction_requests: Vec::new(),
        haptic_requests: Vec::new(),
        fire_tick: None,
        fire_published: BTreeMap::new(),
        fire_colors: Default::default(),
        transfers: Default::default(),
        abilities: Vec::new(),
        held: Vec::new(),
        other: None,
    }
}
fn send(host: &mut world_core::authority::Authority, command: Command) -> bool {
    host.request(Request {
        sequence: host.next_sequence(),
        command,
    })
    .unwrap()
}
#[test]
// as_chunks is newer than the declared Rust 1.87 workspace minimum.
#[allow(clippy::chunks_exact_to_as_chunks)]
fn paid_host_fire_owned_hume_yagudo_runtime() {
    if std::env::var_os("FFXI_FIRE_PAID_TEST").is_none() {
        return;
    }
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
        .is_test(true)
        .try_init();
    let root = std::env::var_os("FFXI_DATA_DIR").expect("owned data root");
    let root = Path::new(&root);
    let registry = asset_cache::avatar::Registry::read(Path::new(
        &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("owned avatar registry"),
    ))
    .unwrap();
    let body = registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .unwrap();
    let source_bytes = std::fs::read(root.join("ROM/27/82.DAT")).unwrap();
    let source_bank = pc_semantics::Sidecar::bake(&body, &source_bytes).unwrap();
    let target_body = Creature::load_owned_candidate(root, Path::new("ROM/6/87.DAT")).unwrap();
    let target_bytes = std::fs::read(root.join("ROM/6/87.DAT")).unwrap();
    let target_bank = creature_semantics::Sidecar::bake(&target_body, &target_bytes).unwrap();
    let (entry, _) =
        action_effects::bake(root, formats::pc_tables::LookRace::HumeMale, 4, 144, 144).unwrap();
    assert!(entry.has_fire_provenance());
    for visual in entry.particles.visuals() {
        let surface = &visual.layer().surface;
        if !surface.repeat
            && surface
                .vertices
                .iter()
                .any(|v| v.uv.iter().any(|x| !(0. ..=1.).contains(x)))
        {
            let range = surface
                .vertices
                .iter()
                .flat_map(|v| v.uv)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                });
            eprintln!("owned Fire base visual {} {:?} admits finite UV range {range:?} under the host sampler contract; hi17 distortion uses its separate projected scratch sampler", String::from_utf8_lossy(&visual.name()), visual.kind());
        }
    }
    let cache = Cache {
        entries: vec![entry],
    };
    let mut terrain = MeshData::new();
    for tri in [
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ] {
        terrain.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [0.16; 3]);
    }
    let mut host = crate::play::PlayState::build_authority(&terrain).unwrap();
    let target = host.state().npcs[1].clone();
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
    // A normal ranged start gives this cast time to resolve; the close melee
    // fixture correctly interrupted Fire before impact. Host rules stay intact.
    cp.position = target.position + Vec3::Z * 9.;
    host.restore(cp).unwrap();
    let mana = host.state().magic.mana;
    let cost = host.state().real_magic.definition(Spell::Fire).mp;
    let casting = host
        .state()
        .real_magic
        .definition(Spell::Fire)
        .casting_ticks;
    let source_points = Arc::new(source_bank.points_for(&body).unwrap().to_vec());
    let target_points = Arc::new(target_bank.points_for(&target_body).unwrap().to_vec());
    let source_rig = semantic::RigIdentity::Pc(body.semantic_rig_identity());
    let target_rig = semantic::RigIdentity::Creature(target_body.identity().unwrap());
    let poses = |age: u16, state: &world_core::authority::State| {
        let local = body.sample_locomotion(Locomotion::Idle, 0.).unwrap();
        vec![
            ActorPose {
                semantics: Some(SemanticBinding {
                    rig: source_rig,
                    points: source_points.clone(),
                }),
                body_points: None,
                authored_stone_ordinary: false,
                reaction_state: None,
                reaction_control_holds: None,
                head_model: Some(13),
                ranged: Default::default(),
                id: ActorId::Player,
                generation: 1,
                race: 1,
                world: Mat4::from_translation(state.player.position),
                bones: body.original_bone_frames(&local, None, None).unwrap(),
                size: body.original_parameters().unwrap().0,
            },
            ActorPose {
                semantics: Some(SemanticBinding {
                    rig: target_rig,
                    points: target_points.clone(),
                }),
                body_points: None,
                authored_stone_ordinary: false,
                reaction_state: None,
                reaction_control_holds: None,
                head_model: None,
                ranged: Default::default(),
                id: ActorId::Npc(target.id),
                generation: 2,
                race: 0,
                world: Mat4::from_translation(target.position),
                bones: target_body
                    .bone_frames(Motion::Move, f32::from(age))
                    .unwrap(),
                size: 1.,
            },
        ]
    };
    let gpu = renderer::Headless::new().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut floor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
    floor.upload(&gpu.device, &gpu.queue, &terrain);
    let source_mesh = body.mesh(Locomotion::Idle, 0.).unwrap();
    let target_mesh = target_body.mesh(Motion::Move, 0.).unwrap();
    let mut caster = renderer::mesh::MeshRenderer::new(&gpu.device, format);
    caster.upload_dynamic(&gpu.device, &gpu.queue, &source_mesh);
    caster
        .attach_surface(
            &gpu.device,
            &gpu.queue,
            &source_mesh,
            &body.surface().unwrap(),
        )
        .unwrap();
    let mut recipient = renderer::mesh::MeshRenderer::new(&gpu.device, format);
    recipient.upload_dynamic(&gpu.device, &gpu.queue, &target_mesh);
    recipient
        .attach_surface(
            &gpu.device,
            &gpu.queue,
            &target_mesh,
            &target_body.surface().unwrap(),
        )
        .unwrap();
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for vertex in &target_mesh.vertices {
        min = min.min(Vec3::from(vertex.position));
        max = max.max(Vec3::from(vertex.position));
    }
    let center = target.position + (min + max) * 0.5;
    let eye = center + Vec3::new(0.9, 0.4, 1.8).normalize() * (max - min).length().max(1.) * 1.7;
    let vp = renderer::perspective(45f32.to_radians(), 16. / 9., 0.05, 200.)
        * Mat4::look_at_rh(eye, center, Vec3::Y);
    let output = std::env::var_os("FFXI_FIRE_CAPTURE_OUTPUT").map(std::path::PathBuf::from);
    if let Some(output) = &output {
        std::fs::create_dir(output).expect("exclusive new Fire capture directory");
        std::fs::write(output.join("report.txt"), "INCOMPLETE\n").unwrap();
    }
    let mut captured = std::collections::BTreeSet::new();
    let mut captures = Vec::new();
    let mut interrupted = host.clone();
    let mut interrupted_owned = service(cache.clone());
    let mut owned = service(cache);
    {
        let mut draw =
            |owned: &mut super::super::Owned, state: &world_core::authority::State, age: u16| {
                let poses = poses(age, state);
                owned.prepare_fire(state, true, &poses);
                let capture = owned
                    .running
                    .iter()
                    .find(|r| r.fire.is_some())
                    .and_then(|r| state.clock.ticks().checked_sub(r.accepted.tick))
                    .filter(|tick| [0, 10, 25, 39, 49, 69, 119, 148].contains(tick))
                    .filter(|tick| captured.insert(*tick));
                caster.set_model(poses[0].world);
                caster.set_fire_body_color(owned.fire_body_color(ActorId::Player, 1));
                recipient.set_model(poses[1].world);
                recipient.set_fire_body_color(owned.fire_body_color(ActorId::Npc(target.id), 2));
                if capture.is_some() {
                    recipient
                        .update_dynamic(
                            &gpu.queue,
                            &target_body.mesh(Motion::Move, f32::from(age)).unwrap(),
                        )
                        .unwrap();
                }
                let baseline = capture.map(|_| {
                    floor.render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        (vp, eye),
                        (960, 540),
                        &mut [&mut caster, &mut recipient],
                        None,
                    )
                });
                let mut renderers = owned
                    .update(
                        &gpu.device,
                        &gpu.queue,
                        format,
                        state,
                        true,
                        eye,
                        &poses,
                        None,
                    )
                    .unwrap();
                let count = renderers.len();
                if let Some(tick) = capture {
                    let baseline = baseline.as_ref().unwrap();
                    let full = {
                        let mut actors = vec![&mut caster, &mut recipient];
                        actors.append(&mut renderers);
                        floor.render_offscreen_with_actors(
                            &gpu.device,
                            &gpu.queue,
                            (vp, eye),
                            (960, 540),
                            &mut actors,
                            None,
                        )
                    };
                    drop(renderers);
                    let mut distortion = None;
                    for running in &mut owned.running {
                        if let Some(fire) = &mut running.fire {
                            let entry = &owned.cache.entries[running.entry];
                            for clone in &mut fire.clones {
                                if entry.particles.generators()[usize::from(clone.generator)].name()
                                    == *b"g005"
                                {
                                    let mut actors = vec![&mut caster, &mut recipient];
                                    actors.extend(
                                        clone
                                            .pool
                                            .update(
                                                &gpu.device,
                                                &gpu.queue,
                                                format,
                                                entry.particles.visuals(),
                                                &clone.draws,
                                                eye,
                                            )
                                            .unwrap(),
                                    );
                                    distortion = Some(floor.render_offscreen_with_actors(
                                        &gpu.device,
                                        &gpu.queue,
                                        (vp, eye),
                                        (960, 540),
                                        &mut actors,
                                        None,
                                    ));
                                }
                            }
                        }
                    }
                    let changed = |pixels: &[u8]| {
                        baseline
                            .pixels
                            .chunks_exact(4)
                            .zip(pixels.chunks_exact(4))
                            .filter(|(a, b)| a != b)
                            .count()
                    };
                    let full_changed = changed(&full.pixels);
                    let distortion_changed = distortion.as_ref().map_or(0, |d| changed(&d.pixels));
                    captures.push((tick, full_changed, distortion_changed));
                    if let Some(output) = &output {
                        baseline
                            .write_png(&output.join(format!("age{tick:03}-body.png")))
                            .unwrap();
                        full.write_png(&output.join(format!("age{tick:03}-effects.png")))
                            .unwrap();
                        if let Some(distortion) = distortion {
                            distortion
                                .write_png(&output.join(format!("age{tick:03}-g005.png")))
                                .unwrap();
                        }
                    }
                }
                count
            };
        draw(&mut owned, host.state(), 0);
        assert!(send(&mut host, Command::SelectTarget(Some(target.id))));
        assert!(
            send(&mut host, Command::CastReal(Spell::Fire)),
            "{:?}",
            host.state().real_spell_blocker(Spell::Fire)
        );
        assert_eq!(host.state().magic.mana, mana - cost);
        assert!(!send(&mut host, Command::CastReal(Spell::Fire)));
        let mut drew = false;
        for tick in 1..=casting + 150 {
            host.advance(1. / 60.).unwrap();
            drew |= draw(&mut owned, host.state(), tick) > 0;
            if tick == casting + 20 {
                assert!(
                    host.state().battle.entries().iter().any(|e| matches!(
                        e.kind,
                        Kind::Hit {
                            source: Source::Real(Spell::Fire),
                            ..
                        }
                    )),
                    "paid cast did not resolve: event={:?}, cast={:?}, feed={:?}",
                    host.state().real_magic.event(),
                    host.state().real_magic.cast(),
                    host.state().battle.entries()
                );
                let counts: Vec<_> = owned
                    .running
                    .iter()
                    .filter_map(|r| r.fire.as_ref())
                    .flat_map(|a| a.clones.iter().map(|c| c.simulation.tick()))
                    .collect();
                assert!(
                    !counts.is_empty(),
                    "accepted Fire did not reach live particle service"
                );
                assert!(send(&mut host, Command::TogglePause));
                for _ in 0..3 {
                    host.advance(1. / 60.).unwrap();
                    draw(&mut owned, host.state(), tick);
                }
                let frozen: Vec<_> = owned
                    .running
                    .iter()
                    .filter_map(|r| r.fire.as_ref())
                    .flat_map(|a| a.clones.iter().map(|c| c.simulation.tick()))
                    .collect();
                assert_eq!(counts, frozen, "paused redraw advanced Fire");
                assert!(send(&mut host, Command::TogglePause));
            }
        }
        assert!(drew, "paid Fire produced no live renderable draws");
        let hits = host
            .state()
            .battle
            .entries()
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    Kind::Hit {
                        source: Source::Real(Spell::Fire),
                        ..
                    }
                )
            })
            .count();
        assert_eq!(hits, 1, "Fire must apply one authoritative hit");
        assert_eq!(host.state().magic.mana, mana - cost);
        let before = host.state().clock.ticks();
        owned.prepare_fire(host.state(), false, &poses(0, host.state()));
        assert!(
            owned.running.is_empty(),
            "scene retirement must drain live service"
        );
        assert_eq!(host.state().clock.ticks(), before);
        draw(&mut interrupted_owned, interrupted.state(), 0);
        assert!(send(
            &mut interrupted,
            Command::SelectTarget(Some(target.id))
        ));
        assert!(send(&mut interrupted, Command::CastReal(Spell::Fire)));
        for tick in 1..=10 {
            interrupted.advance(1. / 60.).unwrap();
            draw(&mut interrupted_owned, interrupted.state(), tick);
        }
        assert!(send(
            &mut interrupted,
            Command::Input {
                movement: glam::Vec2::X,
                yaw: 0.
            }
        ));
        for tick in 11..=casting + 10 {
            interrupted.advance(1. / 60.).unwrap();
            draw(&mut interrupted_owned, interrupted.state(), tick);
        }
        assert_eq!(interrupted.state().magic.mana, mana - cost);
        assert!(!interrupted
            .state()
            .battle
            .entries()
            .iter()
            .any(|e| matches!(
                e.kind,
                Kind::Hit {
                    source: Source::Real(Spell::Fire),
                    ..
                }
            )));
        assert!(
            interrupted_owned.running.iter().all(|r| r.fire.is_none()),
            "interrupted cast must not create Fire impact"
        );
    }
    assert!(
        captures.iter().any(|(_, changed, _)| *changed > 0),
        "owned effects changed no GPU pixels"
    );
    assert!(
        captures.iter().any(|(_, _, changed)| *changed > 0),
        "owned hi17/g005 changed no GPU pixels"
    );
    if let Some(output) = &output {
        std::fs::write(output.join("report.txt"), format!("PASS\nTrusted BLM13/scroll and diagnostic floor; owned Hume/Yagudo with explicit stand-in target. Actual paid host Fire, one hit, independent g005 GPU contribution, pause and interruption. No earned/native-pixel/audio/cold claim.\nadapter={:?}\ncaptures(age,all-effects-pixels,g005-pixels)={captures:?}\n", gpu.adapter_info)).unwrap();
    }
    println!("PASS trusted BLM13/expanded+scroll and stand-in target; actual Hume/Yagudo, paid host Fire, one hit, live draw, pause and scene retirement; no earned/native/cold claim");
}
