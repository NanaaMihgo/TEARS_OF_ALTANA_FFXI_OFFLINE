//! Synthetic distinguishing VM fixtures; these do not establish owned assets.
use super::*;
use std::sync::Arc;
fn resource(kind: u8, record: u32, name: [u8; 4]) -> Resource {
    Resource {
        provider: OUTER_SLOT,
        record,
        kind,
        name,
        folders: vec![*b"test"],
        sha256: [1; 32],
    }
}
fn command(delay: i16, duration: i16, op: Op) -> Command {
    Command {
        delay,
        duration,
        op,
    }
}
fn end() -> Command {
    command(0, 0, Op::End)
}
fn program(record: u32, name: [u8; 4], main: Vec<Command>) -> Program {
    Program {
        resource: resource(7, record, name),
        init: vec![end()],
        main,
    }
}
fn cache(programs: Vec<Program>) -> Cache {
    Cache {
        sources: vec![
            (OUTER_SLOT, sha(OUTER_SHA).unwrap()),
            (QSTC_SLOT, sha(QSTC_SHA).unwrap()),
        ],
        bindings: (0..7)
            .map(|i| Binding {
                actor: 0x010c2198 + i,
                shape: *b"test",
                origin: Some([0.; 3]),
                placements: vec![i],
            })
            .collect(),
        roots: vec![Root {
            lookup: Lookup::Area,
            actor: 0,
            name: *b"root",
            program: 0,
        }],
        programs,
        generators: vec![Generator {
            resource: resource(5, 100, *b"part"),
            particle: Some(0),
            unavailable: None,
        }],
        particles: crate::original_emote_particle::sample_particles(),
        ..Default::default()
    }
}
fn light() -> Light {
    Light {
        resource: resource(5, 200, *b"lite"),
        position: [0., 0., 20.],
        init58: [
            3f32.to_bits(),
            12f32.to_bits(),
            0f32.to_bits(),
            (-1f32).to_bits(),
        ],
        color: 0x002b2191,
        init: vec![],
        update: vec![(0x2e, vec![25f32.to_bits(), 38f32.to_bits(), 0])],
    }
}
fn runtime(cache: Cache) -> (Runtime, Token, Endpoint) {
    let mut r = Runtime::new(
        Arc::new(cache),
        Scope {
            scene: world_core::windurst_charge::OUTER_SCENE,
            population: 2,
            epoch: 3,
        },
    )
    .unwrap();
    let owner = r.begin_scene().unwrap();
    (
        r,
        owner,
        Endpoint {
            entity: 0x010c2198,
            generation: 7,
        },
    )
}
fn launch(r: &mut Runtime, o: Token, e: Endpoint) {
    r.dispatch(o, Lookup::Area, e, e, *b"root").unwrap();
}

#[test]
fn scene_effects_repeat_rewinds_on_its_own_service_and_named_tail_survives_normal_end() {
    let c = cache(vec![
        program(
            1,
            *b"root",
            vec![
                command(
                    0,
                    0,
                    Op::Child {
                        program: 1,
                        repeat: true,
                    },
                ),
                end(),
            ],
        ),
        program(2, *b"loop", vec![command(42, 1, Op::Emit(0)), end()]),
    ]);
    let (mut r, o, e) = runtime(c);
    launch(&mut r, o, e);
    assert_eq!(r.take_output().particles.len(), 1);
    r.normal_scene_end(o);
    assert!(r.dispatch(o, Lookup::Area, e, e, *b"root").is_err());
    for _ in 0..42 {
        r.step(1.).unwrap();
        assert!(r.take_output().particles.is_empty());
    }
    r.step(1.).unwrap();
    assert_eq!(r.take_output().particles.len(), 1);
    assert!(r.active(1, e, e));
}

#[test]
fn scene_effects_owned_timers_keep_zero_boundary_and_snap_on_parent_destruction() {
    let mut c = cache(vec![program(
        1,
        *b"root",
        vec![
            command(
                10,
                2,
                Op::Light {
                    light: 0,
                    target_bits: 1,
                },
            ),
            end(),
        ],
    )]);
    c.lights.push(light());
    let (mut r, o, e) = runtime(c);
    launch(&mut r, o, e);
    assert_eq!(r.lights()[0].strength_multiplier, 0.);
    r.step(1.).unwrap();
    assert_eq!(r.live_tasks(), 2);
    r.step(1.).unwrap();
    assert_eq!(r.live_tasks(), 2);
    assert_eq!(r.lights()[0].strength_multiplier.to_bits(), 1);
    r.step(1.).unwrap();
    assert_eq!(r.live_tasks(), 1);
    let mut c = cache(vec![program(
        1,
        *b"root",
        vec![
            command(
                0,
                50,
                Op::Light {
                    light: 0,
                    target_bits: 1,
                },
            ),
            end(),
        ],
    )]);
    c.lights.push(light());
    let (mut r, o, e) = runtime(c);
    launch(&mut r, o, e);
    assert_eq!(r.live_tasks(), 2);
    r.step(1.).unwrap();
    assert_eq!(r.live_tasks(), 2); // end-check, not destruction
    r.step(1.).unwrap();
    assert_eq!(r.live_tasks(), 0);
    assert_eq!(r.lights()[0].strength_multiplier.to_bits(), 1); // owned timer destructor
}

#[test]
fn scene_effects_stop_uses_resolved_resource_across_owners_without_stopping_particle_tails() {
    let mut c = cache(vec![
        program(
            1,
            *b"root",
            vec![
                command(
                    0,
                    0,
                    Op::Child {
                        program: 1,
                        repeat: true,
                    },
                ),
                end(),
            ],
        ),
        program(2, *b"loop", vec![command(42, 1, Op::Emit(0)), end()]),
        program(3, *b"stop", vec![command(0, 0, Op::Stop(1)), end()]),
    ]);
    c.roots.push(Root {
        lookup: Lookup::Area,
        actor: 0,
        name: *b"stop",
        program: 2,
    });
    let (mut r, o, e) = runtime(c);
    let other = r.begin_scene().unwrap();
    launch(&mut r, o, e);
    launch(&mut r, other, e);
    let output = r.take_output();
    assert_eq!(output.particles.len(), 2);
    r.dispatch(o, Lookup::Area, e, e, *b"stop").unwrap();
    assert!(!r.active(1, e, e));
    assert!(r.take_output().particles.is_empty());
}

#[test]
fn scene_effects_cycle_failure_rolls_back_all_tasks_output_lights_and_cursors() {
    let c = cache(vec![program(
        1,
        *b"root",
        vec![
            command(0, 0, Op::Emit(0)),
            command(
                0,
                0,
                Op::Child {
                    program: 0,
                    repeat: false,
                },
            ),
            end(),
        ],
    )]);
    let (mut r, o, e) = runtime(c);
    assert!(r.dispatch(o, Lookup::Area, e, e, *b"root").is_err());
    assert_eq!(r.live_tasks(), 0);
    assert_eq!(r.take_output(), Output::default());
    assert!(r.step(f32::NAN).is_err());
    assert_eq!(r.live_tasks(), 0);
    assert!(r
        .dispatch(
            o,
            Lookup::Area,
            Endpoint { generation: 0, ..e },
            e,
            *b"root"
        )
        .is_err());
}

#[test]
fn scene_effects_retirement_drops_only_unpublished_matching_output_and_unload_drops_all() {
    let mut c = cache(vec![program(
        1,
        *b"root",
        vec![
            command(0, 1, Op::Emit(0)),
            command(
                10,
                0,
                Op::Sound {
                    wave: 8,
                    placement: SoundPlacement::Source,
                },
            ),
            end(),
        ],
    )]);
    c.sounds.push(crate::action_effects::Sound {
        wave: 8,
        source: 4,
        external_decode: false,
        pcm: crate::held::Held::new(formats::bgw::Music {
            rate: 48000,
            channels: 1,
            samples: vec![1, 2, 3, 4],
            loop_start: None,
        }),
    });
    let (mut r, a, first) = runtime(c);
    launch(&mut r, a, first);
    r.normal_scene_end(a);
    let published = r.take_output();
    assert_eq!((published.particles.len(), published.audio.len()), (1, 1));
    let a = r.begin_scene().unwrap();
    let b = r.begin_scene().unwrap();
    let replacement = Endpoint {
        generation: first.generation + 1,
        ..first
    };
    launch(&mut r, a, first);
    launch(&mut r, b, replacement);
    r.cancel_scene(a);
    let pending = r.take_output();
    assert_eq!((pending.particles.len(), pending.audio.len()), (1, 1));
    assert_eq!(pending.particles[0].source, replacement);
    launch(&mut r, b, first);
    launch(&mut r, b, replacement);
    r.retire_endpoint(first);
    let pending = r.take_output();
    assert_eq!((pending.particles.len(), pending.audio.len()), (1, 1));
    assert_eq!(pending.particles[0].source, replacement);
    launch(&mut r, b, replacement);
    r.unload();
    assert_eq!(r.live_tasks(), 0);
    assert_eq!(r.take_output(), Output::default());
    // A prior handoff is not a new dispatch and is not silently recategorized
    // as canceled: actual finite backend voices retain their own completion.
    assert_eq!(published.audio.len(), 1);
}

#[test]
fn scene_effects_retained_light_uses_prior_q_norm_not_packed_alpha_or_front_veto() {
    let mut c = cache(vec![program(
        1,
        *b"root",
        vec![
            command(
                10,
                0,
                Op::Light {
                    light: 0,
                    target_bits: 1f32.to_bits(),
                },
            ),
            end(),
        ],
    )]);
    c.lights.push(light());
    let (mut r, o, e) = runtime(c);
    launch(&mut r, o, e);
    r.step(1.).unwrap();
    r.update_lights(glam::Mat4::IDENTITY).unwrap();
    assert_eq!(r.light_submission(0).unwrap().strength, 0.); // initial Q0
    r.acknowledge_light(0).unwrap();
    r.update_lights(glam::Mat4::IDENTITY).unwrap();
    let s = r.light_submission(0).unwrap();
    assert_eq!(s.strength, 12.); // +Z20 is not culled
    assert_eq!(s.rgb, [43. / 128., 33. / 128., 145. / 128.]); // packed alpha0 does not black it
    let other = r.begin_scene().unwrap();
    r.normal_scene_end(o);
    assert!(!r.light_submission(0).unwrap().first_registration);
    r.normal_scene_end(other);
    r.unload();
    assert!(r.light_submission(0).is_none());
}

#[test]
fn scene_effects_codec_bounds_corruption_duplicate_identity_and_untrusted_indices() {
    let c = cache(vec![program(1, *b"root", vec![end()])]);
    let bytes = c.encode().unwrap();
    assert_eq!(Cache::decode(&bytes).unwrap(), c);
    for n in [0, 8, 12, bytes.len() - 1] {
        assert!(Cache::decode(&bytes[..n]).is_err());
    }
    let mut corrupt = bytes;
    corrupt[20] ^= 1;
    assert!(Cache::decode(&corrupt).is_err());
    let mut duplicate = c.clone();
    duplicate.programs.push(duplicate.programs[0].clone());
    assert!(duplicate.encode().is_err());
    let mut duplicate = c.clone();
    duplicate.roots.push(duplicate.roots[0].clone());
    assert!(duplicate.encode().is_err());
    let mut wrong = c.clone();
    wrong.programs[0].main[0].op = Op::Emit(u16::MAX);
    assert!(wrong.encode().is_err());
    let mut no_pcm = c.clone();
    no_pcm.programs[0].main[0].op = Op::Sound {
        wave: 8,
        placement: SoundPlacement::Source,
    };
    assert!(no_pcm.encode().is_err());
    assert!(sha(&"é".repeat(32)).is_err());
}

#[test]
fn scene_effects_codec_preserves_source_loop_frames_without_finite_coercion() {
    let mut c = cache(vec![program(1, *b"root", vec![end()])]);
    c.sounds.push(crate::action_effects::Sound {
        wave: 2092,
        source: 4,
        external_decode: false,
        pcm: crate::held::Held::new(formats::bgw::Music {
            rate: 48000,
            channels: 1,
            samples: vec![1, 2, 3, 4],
            loop_start: Some(2),
        }),
    });
    let restored = Cache::decode(&c.encode().unwrap()).unwrap();
    assert_eq!(restored, c);
    c.sounds[0].pcm.make_mut().loop_start = Some(4);
    assert!(c.encode().is_err());
}

#[test]
fn scene_effects_provider_and_terrain_scope_do_not_install_outer_lights_in_report_area() {
    let mut c = cache(vec![
        program(1, *b"root", vec![end()]),
        program(2, *b"qstc", vec![end()]),
    ]);
    c.programs[1].resource.provider = QSTC_SLOT;
    c.roots.push(Root {
        lookup: Lookup::Indexed(QSTC_SLOT),
        actor: 0,
        name: *b"qstc",
        program: 1,
    });
    c.lights.push(light());
    let cache = Arc::new(c.clone());
    let scope = Scope {
        scene: world_core::windurst_charge::WOODS_SCENE,
        population: 2,
        epoch: 3,
    };
    let mut woods = Runtime::new(cache.clone(), scope).unwrap();
    assert!(woods.lights().is_empty());
    assert!(woods.light_submission(0).is_none());
    let owner = woods.begin_scene().unwrap();
    let endpoint = Endpoint {
        entity: formats::event::PLAYER_ACTOR,
        generation: 1,
    };
    assert!(woods
        .dispatch(owner, Lookup::Area, endpoint, endpoint, *b"root")
        .is_err());
    woods
        .dispatch(
            owner,
            Lookup::Indexed(QSTC_SLOT),
            endpoint,
            endpoint,
            *b"qstc",
        )
        .unwrap();
    assert!(Runtime::new(
        cache,
        Scope {
            scene: 194,
            ..scope
        }
    )
    .is_err()); // ordinal is not terrain identity
    let outer = Runtime::new(
        Arc::new(c.clone()),
        Scope {
            scene: world_core::windurst_charge::OUTER_SCENE,
            ..scope
        },
    )
    .unwrap();
    assert_eq!(outer.lights().len(), 1);
    let mut wrong = c.clone();
    wrong.roots[1].program = 0;
    assert!(wrong.encode().is_err());
    let mut wrong = c.clone();
    wrong.programs[0].main[0].op = Op::Child {
        program: 1,
        repeat: false,
    };
    assert!(wrong.encode().is_err());
    let mut wrong = c.clone();
    wrong.programs[1].main[0].op = Op::Light {
        light: 0,
        target_bits: 0,
    };
    assert!(wrong.encode().is_err());
    let mut wrong = c;
    wrong.lights[0].resource.provider = QSTC_SLOT;
    assert!(wrong.encode().is_err());
}

/// Opt-in owned conversion/census only, not GPU/audio/mission acceptance.
#[test]
fn scene_effects_owned_windurst_registry_and_repeat_cleanup_census() {
    let Some(root) = owned_tests::reference() else {
        return;
    };
    let c = bake(std::path::Path::new(&root)).unwrap();
    assert_eq!(
        (c.bindings.len(), c.roots.len(), c.lights.len()),
        (7, 47, 11)
    );
    assert!(
        c.programs.iter().all(|p| p
            .init
            .iter()
            .chain(&p.main)
            .all(|c| !matches!(c.op, Op::Unsupported { .. }))),
        "{:?}",
        c.diagnostics
    );
    assert!(
        c.generators.iter().all(|g| g.particle.is_some()),
        "{:?}",
        c.diagnostics
    );
    assert!(c.particles.visuals().iter().any(|v| v.kind().is_mmb()));
    assert_eq!(c.scene_model_extents().len(), 1);
    assert_eq!(c.scene_model_extents()[0].resource().record, 358832);
    assert!((c.scene_model_extents()[0].radius() - f32::from_bits(0x40f03122)).abs() < 0.000001);
    let distance = c
        .particles
        .generators()
        .iter()
        .filter(|g| {
            g.ops(crate::original_emote_particle::Section::Emitter)
                .iter()
                .any(|o| o.code == 0x0a)
        })
        .collect::<Vec<_>>();
    assert_eq!(distance.len(), 9);
    for g in distance {
        let op = &g.ops(crate::original_emote_particle::Section::Emitter)[0];
        assert_eq!(
            op.args,
            [
                if g.name() == *b"jk06" {
                    90f32.to_bits()
                } else {
                    40f32.to_bits()
                },
                0,
                0
            ]
        );
    }
    let jk_particle = c
        .generators
        .iter()
        .find(|g| g.resource.name == *b"jk06")
        .unwrap()
        .particle
        .unwrap();
    let bones = [glam::Mat4::IDENTITY];
    let pose = crate::original_emote_particle::Pose {
        world: glam::Mat4::IDENTITY,
        bones: &bones,
        size: 1.,
        light: None,
        ground: None,
    };
    let mut particles = crate::original_emote_particle::Simulation::new(1);
    particles
        .advance_scene_tick_with_view_between_points(
            &c.particles,
            &[crate::original_emote_particle::ActionOp::Launch {
                generator: jk_particle,
                duration: 1,
            }],
            &pose,
            &pose,
            &[],
            &[],
            crate::original_emote_particle::SceneEmissionCamera {
                eye: [620., 0., -660.],
            },
            glam::Mat4::from_translation(glam::Vec3::new(-620., 0., 660.)),
            c.scene_model_extents(),
        )
        .unwrap();
    for (name, expected) in [
        (*b"hkf5", [615.94946, -0.449999, -667.01465]),
        (*b"hkf4", [624.0446, -0.449999, -667.0471]),
        (*b"hkf3", [620.01373, -0.449999, -660.0083]),
        (*b"hkf2", [624.06726, -0.449999, -653.0041]),
        (*b"hkf1", [615.93866, -0.449999, -652.9809]),
    ] {
        let positions = particles
            .scene_distance_history()
            .filter(|(_, h)| c.particles.generators()[h.generator()].name() == name)
            .map(|(_, h)| glam::Vec3::from(h.view_point()) + glam::Vec3::new(620., 0., -660.))
            .collect::<Vec<_>>();
        assert_eq!(
            positions.len(),
            1,
            "Expected one owned{} child",
            String::from_utf8_lossy(&name)
        );
        assert!(
            positions[0].distance(glam::Vec3::from(expected)) < 0.0002,
            "Wrong owned child{name:?} position {:?}",
            positions[0]
        );
    }
    let mut seen_mmb = particles
        .draws(&c.particles)
        .iter()
        .any(|d| c.particles.visuals()[d.visual].kind().is_mmb());
    for _ in 0..89 {
        particles
            .advance_scene_tick_with_view_between_points(
                &c.particles,
                &[],
                &pose,
                &pose,
                &[],
                &[],
                crate::original_emote_particle::SceneEmissionCamera {
                    eye: [620., 0., -660.],
                },
                glam::Mat4::from_translation(glam::Vec3::new(-620., 0., 660.)),
                c.scene_model_extents(),
            )
            .unwrap();
        seen_mmb |= particles
            .draws(&c.particles)
            .iter()
            .any(|d| c.particles.visuals()[d.visual].kind().is_mmb());
    }
    assert!(
        seen_mmb,
        "No actual owned hk draw during its90-tick fixed-camera CPU service"
    );
    assert_eq!(
        c.sounds.iter().map(|s| s.wave).collect::<Vec<_>>(),
        [8, 2092, 2093, 8214, 8215]
    );
    assert!(c.sound(2092).unwrap().loop_start.is_some());
    assert!(c.sound(2093).unwrap().loop_start.is_some());
    assert!(c.sound(8).unwrap().loop_start.is_none());
    assert_eq!(Cache::decode(&c.encode().unwrap()).unwrap(), c);
    if let Some(path) = std::env::var_os("FFXI_EVENT_EFFECTS_OUTPUT") {
        use std::io::Write;
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap();
        out.write_all(&c.encode().unwrap()).unwrap();
        out.sync_all().unwrap();
    }
    let c = Arc::new(c);
    let scope = Scope {
        scene: world_core::windurst_charge::OUTER_SCENE,
        population: 2,
        epoch: 3,
    };
    let mut r = Runtime::new(c.clone(), scope).unwrap();
    let owner = r.begin_scene().unwrap();
    let gate = Endpoint {
        entity: 0x010c2198,
        generation: 1,
    };
    r.dispatch(owner, Lookup::Area, gate, gate, *b"beam")
        .unwrap();
    let jk = c
        .programs
        .iter()
        .position(|p| p.resource.name == *b"jk06")
        .unwrap() as u16;
    assert!(r.active(jk, gate, gate));
    assert!(!r.take_output().particles.is_empty());
    for _ in 0..100 {
        r.step(1.).unwrap();
        r.take_output();
    }
    r.dispatch(owner, Lookup::Actor, gate, gate, *b"klbm")
        .unwrap();
    assert!(!r.active(jk, gate, gate));
    let mut q = Runtime::new(
        c,
        Scope {
            scene: world_core::windurst_charge::WOODS_SCENE,
            ..scope
        },
    )
    .unwrap();
    let owner = q.begin_scene().unwrap();
    let player = Endpoint {
        entity: formats::event::PLAYER_ACTOR,
        generation: 2,
    };
    q.dispatch(owner, Lookup::Indexed(QSTC_SLOT), player, player, *b"qstc")
        .unwrap();
    assert!(matches!(
        q.take_output().audio.as_slice(),
        [AudioEvent::Play {
            wave: 8,
            placement: SoundPlacement::NonSpatial,
            ..
        }]
    ));
    q.normal_scene_end(owner);
    for _ in 0..4 {
        q.step(1.).unwrap();
    }
    assert!(q.take_output().audio.is_empty());
}
