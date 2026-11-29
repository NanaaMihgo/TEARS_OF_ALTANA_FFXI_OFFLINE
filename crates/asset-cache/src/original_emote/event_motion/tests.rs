use super::*;
fn endpoint(id: u32) -> Endpoint {
    Endpoint {
        entity: id,
        generation: 7,
    }
}
fn program(name: [u8; 4], loops: u8) -> Arc<Program> {
    let motion = |part| formats::motion::Motion {
        tag: [b'p', b'o', b'1', b'0' + part],
        record_offset: 0,
        header_word: 0,
        frame_count: 101,
        timing: 1.,
        bones: vec![],
    };
    let step = super::super::Step {
        family: *b"po1",
        start: 0,
        command: crate::original_blend::Command::new(0, 4, 8),
        loops,
    };
    let routine = EventRoutine {
        steps: vec![step, step],
        clips: vec![vec![motion(0), motion(1)], vec![motion(0), motion(1)]],
        selectors: vec![*b"po1?", *b"po1?"],
        unresolved: vec![],
        taru_core_only: false,
    };
    Arc::new(Program {
        body: BodyPolicy::Pc,
        rig: [1; 32],
        resource: Resource {
            file: 32464,
            source: [1; 32],
            record: 384,
            name,
        },
        routine: Arc::new(routine),
        action: None,
        commands: vec![
            Command {
                delay: 64.,
                op: Instruction::Body(0),
            },
            Command {
                delay: 0.,
                op: Instruction::Body(1),
            },
            Command {
                delay: 0.,
                op: Instruction::End,
            },
        ],
    })
}
#[test]
fn actor_program_stop_prevents_future_commands_but_preserves_installed_body_clocks() {
    let p = program(*b"poi1", 0);
    let source = endpoint(1);
    let target = endpoint(2);
    let mut runtime = Runtime::default();
    runtime.start(p.clone(), source, target).unwrap();
    let first = runtime.take_installs();
    assert_eq!(first.len(), 1);
    let mut body = BodyControllers::default();
    let InstallAction::Body(step) = first[0].action else {
        panic!("expected body");
    };
    body.install(&first[0].program, step).unwrap();
    for _ in 0..20 {
        runtime.advance(1.).unwrap();
        body.advance(1.).unwrap();
    }
    let before = body.diagnostic();
    assert!(!before.is_empty());
    runtime.stop(&p.resource, source, target);
    for _ in 0..80 {
        runtime.advance(1.).unwrap();
        body.advance(1.).unwrap();
    }
    assert!(
        runtime.take_installs().is_empty(),
        "stopped program cannot publish its second05"
    );
    assert!(
        !body.is_empty(),
        "infinite installed body controller outlives its named program"
    );
    assert_ne!(
        before,
        body.diagnostic(),
        "retained body clocks keep advancing"
    );
    let paused = body.diagnostic();
    body.advance(0.).unwrap();
    assert_eq!(body.diagnostic(), paused);
}
#[test]
fn ready_missing_replacement_stops_old_exact_target_and_remembers_literal_without_alias() {
    let p = program(*b"poi1", 0);
    let source = endpoint(1);
    let target = endpoint(2);
    let other = endpoint(3);
    let mut runtime = Runtime::default();
    runtime
        .replace(None, Lookup::Present(p.clone()), *b"poi1", source, target)
        .unwrap();
    runtime.take_installs();
    runtime.start(p.clone(), source, other).unwrap();
    runtime.take_installs();
    let proof = Absent {
        name: *b"poi3",
        providers: vec![(32464, [1; 32]), (0, [2; 32])],
    };
    runtime
        .replace(
            Some(&p.resource),
            Lookup::ReadyMissing(proof),
            *b"poi3",
            source,
            target,
        )
        .unwrap();
    assert!(!runtime.active(&p.resource, source, target));
    assert!(runtime.active(&p.resource, source, other));
    assert_eq!(runtime.remembered(source), Some((*b"poi3", target)));
    assert!(
        runtime.take_installs().is_empty(),
        "missing literal must not synthesize poi2 body"
    );
}
#[test]
fn named_task_end_check_and_physical_retirement_are_distinct_from_infinite_body() {
    let mut runtime = Runtime::default();
    let p = program(*b"test", 0);
    let a = endpoint(1);
    runtime.start(p.clone(), a, a).unwrap();
    runtime.take_installs();
    for _ in 0..63 {
        runtime.advance(1.).unwrap();
    }
    assert!(runtime.take_installs().is_empty());
    runtime.advance(1.).unwrap();
    assert_eq!(runtime.take_installs().len(), 1);
    assert!(runtime.active(&p.resource, a, a));
    runtime.advance(1.).unwrap();
    assert!(
        runtime.active(&p.resource, a, a),
        "pending deletion still queried as retained task"
    );
    runtime.advance(1.).unwrap();
    assert!(!runtime.active(&p.resource, a, a));
}
#[test]
fn finite_body_returns_through_blend_and_replacement_retains_older_layer() {
    let p = program(*b"body", 1);
    let mut body = BodyControllers::default();
    body.install(&p, 0).unwrap();
    for _ in 0..10 {
        body.advance(1.).unwrap();
    }
    body.install(&p, 0).unwrap();
    assert!(body.diagnostic().len() >= 4);
    for _ in 0..210 {
        body.advance(1.).unwrap();
    }
    assert!(body.is_empty());
}
#[test]
fn provider_codec_rejects_truncation_extent_and_checksum_before_parsing() {
    assert!(ProviderCache::decode(&[]).is_err());
    let mut bytes = b"FFXIEMP3".to_vec();
    bytes.extend([0xff; 32]);
    assert!(ProviderCache::decode(&bytes).is_err());
}
#[test]
fn owned_event_motion_provider_cache_bake_roundtrip_and_changed_appearance_refusal() {
    let (Some(root), Some(events)) = (
        std::env::var_os("FFXI_DATA_DIR"),
        std::env::var_os("FFXI_EVENTS"),
    ) else {
        return;
    };
    let events = crate::events::read(std::path::Path::new(&events)).unwrap();
    let actors = [
        0x010f1010, 0x010f1011, 0x010f1012, 0x010f1014, 0x010f1015, 0x010f1016, 0x010f1017,
        0x010742a8,
    ];
    let cache = ProviderCache::bake(std::path::Path::new(&root), &events, &actors).unwrap();
    let bytes = cache.encode().unwrap();
    let decoded = ProviderCache::decode(&bytes).unwrap();
    assert_eq!(decoded.encode().unwrap(), bytes);
    let binding = &decoded.bindings[0];
    let mut changed = binding.key.clone();
    changed.face ^= 1;
    assert!(decoded.bind(binding.actor, &changed).is_err());
    let mut damaged = decoded.clone();
    damaged.sources[0].bytes = Arc::from([0u8; 16]);
    assert!(damaged.encode().is_err());
    let mut partial = decoded.clone();
    partial.sources.remove(0);
    assert!(partial.encode().is_err());
    let mut partial = decoded.clone();
    partial.bindings[0].providers.remove(0);
    assert!(
        partial.encode().is_err(),
        "even otherwise valid sources cannot certify a truncated appearance closure"
    );
    let mut reordered = decoded.clone();
    reordered.bindings[0].providers.swap(0, 1);
    assert!(reordered.encode().is_err());
    let mut calibration = decoded.clone();
    calibration.calibration[0] ^= 1;
    assert!(calibration.encode().is_err());
    let zone = &events.zone(241).unwrap().data;
    for event in [137, 145] {
        for actor in 0x010f1019..=0x010f1021 {
            assert!(decoded.inert_participant(zone, event, actor).unwrap());
        }
    }
    assert!(!decoded.inert_participant(zone, 132, 0x010f1019).unwrap());
    assert!(!decoded.inert_participant(zone, 137, 0x010f1018).unwrap());
    let mut changed_zone = zone.clone();
    Arc::make_mut(&mut changed_zone.script).blocks[0].code[0] ^= 1;
    assert!(decoded
        .inert_participant(&changed_zone, 137, 0x010f1019)
        .is_err());
    assert!(decoded.validate_event_source(&changed_zone).is_err());
    if let Some(registry) = std::env::var_os("FFXI_AVATAR_TEST_REGISTRY") {
        let registry = crate::avatar::Registry::read(std::path::Path::new(&registry)).unwrap();
        let character = registry
            .character(world_core::appearance::Appearance::Mithra)
            .unwrap();
        let binding = decoded
            .bindings
            .iter()
            .find(|b| b.actor == 0x010f1010)
            .unwrap();
        assert_eq!(
            binding.key.weapons,
            vec![(6, 166)],
            "Rakoh's actual spear provider must be in the ready closure"
        );
        let mut providers = decoded.bind(binding.actor, &binding.key).unwrap();
        providers
            .load(32464, events.motions.get(&32464).cloned())
            .unwrap();
        assert!(matches!(
            providers.lookup(*b"poi1", &character),
            Lookup::Present(_)
        ));
        match providers.lookup(*b"poi3", &character) {
            Lookup::ReadyMissing(proof) => {
                assert_eq!(proof.name(), *b"poi3");
                assert_eq!(proof.providers().len(), binding.providers.len() + 1);
            }
            other => panic!("Actual complete poi3 lookup differs: {other:?}"),
        }
        providers.set_pending(true);
        assert!(matches!(
            providers.lookup(*b"poi3", &character),
            Lookup::Pending
        ));
        providers.set_pending(false);
        let mut corrupt = events.motions[&32464].to_vec();
        corrupt[20] ^= 1;
        assert!(providers.load(32464, Some(corrupt.into())).is_err());
        assert!(providers
            .load(99999, Some(events.motions[&32464].clone()))
            .is_err());
        assert!(providers.load(32464, None).is_err());
        // Actual source fixture: base40/32752 contains both reached resets,
        // and ordinary idl comes from this actual actor's selected providers.
        let pore = decoded
            .bindings
            .iter()
            .find(|b| b.actor == 0x010742a8)
            .unwrap();
        let taru = registry
            .character(world_core::appearance::Appearance::TarutaruMale)
            .unwrap();
        let mut pore_providers = decoded.bind(pore.actor, &pore.key).unwrap();
        pore_providers
            .load_event(32752, true, events.motions.get(&32752).cloned())
            .unwrap();
        for (name, record, due) in [(*b"poi0", 592, 156.), (*b"pas0", 1920, 152.)] {
            let Lookup::Present(program) = pore_providers.lookup(name, &taru) else {
                panic!("Pore reset fixture unavailable");
            };
            assert_eq!(program.resource.record, record);
            assert_eq!(
                program.resource.source,
                super::super::sha256_bytes(
                    "9bf5d74b2f33a3635240ea9474b31e4a4b5c8a9a2f2f3e77e4321123c065b04b"
                )
                .unwrap()
            );
            let mut tick = 0.;
            let mut resets = vec![];
            for command in &program.commands {
                if let Instruction::Ordinary { blend_in } = command.op {
                    resets.push((tick, blend_in.to_bits()));
                }
                tick += command.delay;
            }
            assert_eq!(resets, vec![(due, 30f32.to_bits())]);
        }
        let ordinary = pore_providers
            .ordinary(OrdinaryState::Normal { speed: 0. }, &taru)
            .unwrap();
        assert_eq!(
            ordinary.selection,
            OrdinarySelection {
                family: *b"idl",
                rate: 1.
            }
        );
        assert!(ordinary.clips.iter().any(|m| m.tag == *b"idl0"));
        assert!(ordinary.clips.iter().any(|m| m.tag == *b"idl1"));
        assert_eq!(
            ordinary.clips.iter().any(|m| m.tag == *b"idl2"),
            pore_providers.garment != 0
        );
        assert_eq!(ordinary.providers[0].0, 19776);
        let mut body = BodyControllers::default();
        body.install_ordinary(&ordinary, 30.).unwrap();
        assert!(body
            .diagnostic()
            .iter()
            .all(|x| x.2 == 0. && x.3 == 0 && x.4 == 0.));
        pore_providers.set_pending(true);
        assert!(pore_providers
            .ordinary(OrdinaryState::Normal { speed: 0. }, &taru)
            .is_err());
        let wrong = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .unwrap();
        assert!(matches!(
            providers.lookup(*b"poi3", &wrong),
            Lookup::Unavailable(_)
        ));
    }
    if let Some(path) = std::env::var_os("FFXI_EVENT_MOTION_BAKE_OUT") {
        let path = std::path::Path::new(&path);
        cache.write_new(path).unwrap();
        use std::io::Write;
        let mut report = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path.with_extension("providers.txt"))
            .unwrap();
        report
            .write_all(cache.report().unwrap().as_bytes())
            .unwrap();
        report.sync_all().unwrap();
    }
}

#[test]
fn named_start_failure_retracts_unpublished_body_outputs_atomically() {
    let mut p = program(*b"bad0", 0);
    Arc::make_mut(&mut p).commands = vec![Command {
        delay: 0.,
        op: Instruction::Body(0),
    }];
    let mut runtime = Runtime::default();
    let a = endpoint(1);
    assert!(runtime.start(p.clone(), a, a).is_err());
    assert!(!runtime.active(&p.resource, a, a));
    assert!(runtime.take_installs().is_empty());
    assert_eq!(runtime.tick(), 0.);
}

fn ordinary_fixture() -> OrdinaryFamily {
    let p = program(*b"idle", 0);
    let mut clips = p.routine.clips[0].clone();
    for clip in &mut clips {
        clip.tag[..3].copy_from_slice(b"idl");
    }
    OrdinaryFamily {
        selection: OrdinarySelection::select(OrdinaryState::Normal { speed: 0. }).unwrap(),
        providers: vec![(19776, [2; 32])],
        clips,
        rig: [1; 32],
        taru_core: false,
    }
}
fn resetting_program() -> Arc<Program> {
    let mut p = program(*b"poi0", 0);
    Arc::make_mut(&mut p).commands = vec![
        Command {
            delay: 156.,
            op: Instruction::Body(0),
        },
        Command {
            delay: 0.,
            op: Instruction::Ordinary { blend_in: 30. },
        },
        Command {
            delay: 0.,
            op: Instruction::End,
        },
    ];
    p
}
fn install_fixture(body: &mut BodyControllers, installs: Vec<Install>) {
    for install in installs {
        match install.action {
            InstallAction::Body(step) => body.install(&install.program, step).unwrap(),
            InstallAction::Ordinary { blend_in } => body
                .install_ordinary(&ordinary_fixture(), blend_in)
                .unwrap(),
            InstallAction::Action => panic!("body fixtures carry no action scheduler"),
        }
    }
}
#[test]
fn reset28_starts_fresh_source_clock_blends30_and_outlives_stop_and_named_end() {
    let p = resetting_program();
    let (source, target) = (endpoint(1), endpoint(2));
    let mut runtime = Runtime::default();
    let mut body = BodyControllers::default();
    let target_body = BodyControllers::default();
    runtime.start(p.clone(), source, target).unwrap();
    install_fixture(&mut body, runtime.take_installs());
    for _ in 0..156 {
        body.advance(1.).unwrap();
        runtime.advance(1.).unwrap();
    }
    let outputs = runtime.take_installs();
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].source, source);
    assert_eq!(outputs[0].target, target);
    assert_eq!(outputs[0].action, InstallAction::Ordinary { blend_in: 30. });
    install_fixture(&mut body, outputs);
    let at = body.diagnostic();
    for part in 0..2 {
        let old = at
            .iter()
            .find(|x| x.0 == part && &x.1[..3] == b"po1")
            .unwrap();
        let fresh = at
            .iter()
            .find(|x| x.0 == part && &x.1[..3] == b"idl")
            .unwrap();
        assert_eq!(old.2, 78.);
        assert_eq!((fresh.2, fresh.3, fresh.4), (0., 0, 0.));
    }
    assert_eq!(body.remembered_ordinary().unwrap().family, *b"idl");
    runtime.advance(1.).unwrap();
    runtime.advance(1.).unwrap();
    assert!(
        !runtime.active(&p.resource, source, target),
        "30 is a blend duration, never a scheduler wait"
    );
    runtime.stop(&p.resource, source, target);
    for _ in 0..15 {
        body.advance(1.).unwrap();
    }
    for x in body.diagnostic().iter().filter(|x| &x.1[..3] == b"idl") {
        assert_eq!(x.2, 7.5);
        assert!((x.4 - 0.5).abs() < 0.000001);
    }
    assert!(body
        .diagnostic()
        .iter()
        .filter(|x| &x.1[..3] == b"po1")
        .all(|x| x.2 == 85.5));
    let paused = body.diagnostic();
    body.advance(0.).unwrap();
    assert_eq!(body.diagnostic(), paused);
    for _ in 0..15 {
        body.advance(1.).unwrap();
    }
    assert!(body
        .diagnostic()
        .iter()
        .all(|x| &x.1[..3] == b"idl" && x.4 == 1.));
    assert!(
        target_body.is_empty(),
        "target never receives source28 body output"
    );
}
#[test]
fn stop_before28_and_end_without28_preserve_previous_body_without_inventing_idle() {
    let p = resetting_program();
    let a = endpoint(1);
    let mut runtime = Runtime::default();
    let mut body = BodyControllers::default();
    runtime.start(p.clone(), a, a).unwrap();
    install_fixture(&mut body, runtime.take_installs());
    for _ in 0..155 {
        runtime.advance(1.).unwrap();
        body.advance(1.).unwrap();
    }
    runtime.stop(&p.resource, a, a);
    for _ in 0..40 {
        runtime.advance(1.).unwrap();
        body.advance(1.).unwrap();
    }
    assert!(runtime.take_installs().is_empty());
    assert_eq!(body.remembered_ordinary(), None);
    assert!(body.diagnostic().iter().all(|x| &x.1[..3] == b"po1"));
    let no_reset = program(*b"end0", 0);
    runtime.start(no_reset, a, a).unwrap();
    install_fixture(&mut body, runtime.take_installs());
    for _ in 0..68 {
        runtime.advance(1.).unwrap();
        body.advance(1.).unwrap();
        install_fixture(&mut body, runtime.take_installs());
    }
    assert_eq!(body.remembered_ordinary(), None);
    assert!(body.diagnostic().iter().all(|x| &x.1[..3] == b"po1"));
}
#[test]
fn ordinary_selector_boundaries_float_blend_and_empty_ready_family() {
    let choose = |speed| OrdinarySelection::select(OrdinaryState::Normal { speed }).unwrap();
    assert_eq!(choose(f32::from_bits(0x38d1b717)).family, *b"idl");
    assert_eq!(choose(f32::from_bits(0x38d1b718)).family, *b"wlk");
    assert_eq!(choose(f32::from_bits(0x3eaaaaab)).rate, 1.);
    assert_eq!(
        choose(0.5),
        OrdinarySelection {
            family: *b"wlk",
            rate: 1.5
        }
    );
    assert_eq!(choose(f32::from_bits(0x3f000001)).family, *b"run");
    assert_eq!(
        choose(4.).rate,
        4.,
        "no arbitrary host rate clamp in native28 selector"
    );
    assert!(OrdinarySelection::select(OrdinaryState::Unsupported).is_err());
    assert!(OrdinarySelection::select(OrdinaryState::Normal { speed: f32::NAN }).is_err());
    let mut body = BodyControllers::default();
    body.install_ordinary(&ordinary_fixture(), 12.5).unwrap();
    body.advance(3.125).unwrap();
    body.advance(3.125).unwrap();
    assert!(body
        .diagnostic()
        .iter()
        .all(|x| (x.4 - 0.5).abs() < 0.000001));
    let before = body.diagnostic();
    assert!(body
        .install_ordinary(&ordinary_fixture(), f32::NAN)
        .is_err());
    assert_eq!(body.diagnostic(), before);
    let mut empty = ordinary_fixture();
    empty.clips.clear();
    empty.selection = choose(0.4);
    body.install_ordinary(&empty, 30.).unwrap();
    assert_eq!(body.diagnostic(), before);
    assert_eq!(body.remembered_ordinary(), Some(empty.selection));
}
#[test]
fn reset28_absent_source_continues_without_installing_on_target() {
    let mut p = resetting_program();
    Arc::make_mut(&mut p).commands.remove(0);
    let mut runtime = Runtime::default();
    runtime.start(p, endpoint(0), endpoint(2)).unwrap();
    assert!(runtime.take_installs().is_empty());
}

#[test]
fn event_optional_garment_shares_request_clock_and_retains_unreplaced_loop() {
    let mut p = program(*b"robe", 0);
    let routine = Arc::make_mut(&mut Arc::make_mut(&mut p).routine);
    let mut garment = routine.clips[0][0].clone();
    garment.tag[3] = b'2';
    routine.clips[0].push(garment);
    let mut body = BodyControllers::default();
    body.install(&p, 0).unwrap();
    for _ in 0..8 {
        body.advance(1.).unwrap();
    }
    let values = body.diagnostic();
    assert_eq!(values.len(), 3);
    assert!(values.iter().all(|x| x.2 == 4. && x.3 == 0 && x.4 == 1.));
    body.install_ordinary(&ordinary_fixture(), 30.).unwrap();
    for _ in 0..15 {
        body.advance(1.).unwrap();
    }
    let garment = body.diagnostic().into_iter().find(|x| x.0 == 2).unwrap();
    assert_eq!(garment.1, *b"po12");
    assert_eq!(garment.2, 11.5);
    assert_eq!(
        garment.4, 1.,
        "omitted still-looping garment is not blanket-cleared"
    );
}

fn runtime_at_nonzero_tick() -> Runtime {
    let mut runtime = Runtime::default();
    for _ in 0..25 {
        runtime.advance(4.).unwrap();
    }
    runtime.advance(0.25).unwrap();
    assert_eq!(runtime.tick(), 100.25);
    runtime
}
#[test]
fn manager_constructor_at_fractional_current_tick_does_not_consume_prebirth_elapsed() {
    let mut runtime = runtime_at_nonzero_tick();
    let p = resetting_program();
    let (a, b) = (endpoint(1), endpoint(2));
    runtime.start_at(p.clone(), a, b, 100.75).unwrap();
    let constructor = runtime.take_installs();
    assert_eq!(constructor.len(), 1);
    assert_eq!(constructor[0].tick, 100.75);
    assert_eq!(constructor[0].action, InstallAction::Body(0));
    // Same Host pass: its VM clock advanced by0.5 before creating the task.
    runtime.advance(0.5).unwrap();
    assert!(runtime.take_installs().is_empty());
    for _ in 0..38 {
        runtime.advance(4.).unwrap();
    }
    runtime.advance(3.5).unwrap();
    assert_eq!(runtime.tick(), 256.25);
    assert!(
        runtime.take_installs().is_empty(),
        "no156 reset at155.5 task ticks"
    );
    runtime.advance(0.5).unwrap();
    let reset = runtime.take_installs();
    assert_eq!(reset.len(), 1);
    assert_eq!(reset[0].tick, 256.75);
    assert_eq!(reset[0].action, InstallAction::Ordinary { blend_in: 30. });
}
#[test]
fn constructor_end_has_no_second_service_at_its_birth_timestamp() {
    let mut runtime = runtime_at_nonzero_tick();
    let a = endpoint(1);
    let mut p = program(*b"end0", 0);
    Arc::make_mut(&mut p).commands = vec![Command {
        delay: 0.,
        op: Instruction::End,
    }];
    runtime.start_at(p.clone(), a, a, 100.75).unwrap();
    runtime.advance(0.5).unwrap();
    assert!(runtime.active(&p.resource, a, a));
    runtime.advance(0.25).unwrap();
    assert!(
        runtime.active(&p.resource, a, a),
        "first eligible postconstructor service only marks deletion"
    );
    runtime.advance(0.25).unwrap();
    assert!(!runtime.active(&p.resource, a, a));
}
#[test]
fn fresh_stop_and_ready_missing_replacement_at_due_tick_precede_existing_task_service() {
    for replace in [false, true] {
        let mut runtime = runtime_at_nonzero_tick();
        let a = endpoint(1);
        let b = endpoint(2);
        let mut p = resetting_program();
        Arc::make_mut(&mut p).commands[0].delay = 0.5;
        runtime.start(p.clone(), a, b).unwrap();
        runtime.take_installs();
        if replace {
            runtime.remembered.insert(a, (*b"poi0", b));
            runtime
                .replace_at(
                    Some(&p.resource),
                    Lookup::ReadyMissing(Absent {
                        name: *b"miss",
                        providers: vec![(32752, [1; 32])],
                    }),
                    *b"miss",
                    a,
                    b,
                    100.75,
                )
                .unwrap();
        } else {
            runtime.stop(&p.resource, a, b);
        }
        runtime.advance(0.5).unwrap();
        assert!(
            runtime.take_installs().is_empty(),
            "due reset cannot run after fresh stop"
        );
        assert!(!runtime.active(&p.resource, a, b));
    }
}

#[test]
fn owned_catalog_named_endpoint_census_reports_player_and_real_model_requirements() {
    let Some(path) = std::env::var_os("FFXI_EVENTS") else {
        return;
    };
    let events = crate::events::read(std::path::Path::new(&path)).unwrap();
    let extras = [
        catalog::Scene {
            zone: 152,
            event: 44,
        },
        catalog::Scene {
            zone: 152,
            event: 42,
        },
    ];
    let scenes = catalog::supported_scenes(&events, &extras);
    let plan = catalog::Plan::build(&events, &scenes).unwrap();
    assert!(!scenes.is_empty());
    assert!(!plan.census.requirements.is_empty());
    if events.zone(152).is_some() {
        assert!(plan.creature_actors.contains(&0x01098014));
        assert!(plan.creature_actors.contains(&0x01098020));
    }
    if let Some(path) = std::env::var_os("FFXI_EVENT_CATALOG_REPORT") {
        use std::io::Write;
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap();
        writeln!(output,"SCENES={} PC_ACTORS={} CREATURE_ACTORS={} PLAYER_REQUIRED={} INCOMPLETE={} UNAVAILABLE={}",scenes.len(),plan.pc_actors.len(),plan.creature_actors.len(),plan.player_required,plan.census.incomplete.len(),plan.unavailable.len()).unwrap();
        output
            .write_all(plan.census.report(&events).unwrap().as_bytes())
            .unwrap();
        for issue in &plan.unavailable {
            writeln!(output, "UNAVAILABLE {issue}").unwrap();
        }
        output.sync_all().unwrap();
    }
}
#[test]
fn nonpc_body_routes_literal_single_part_without_fabricating_pc_pair() {
    let mut program = program(*b"thk1", 0);
    let p = Arc::make_mut(&mut program);
    p.body = BodyPolicy::NonPc;
    let routine = Arc::make_mut(&mut p.routine);
    routine.clips[0].truncate(1);
    routine.clips[0][0].tag = *b"th10";
    routine.selectors[0] = *b"th10";
    let mut body = BodyControllers::default();
    body.install(&program, 0).unwrap();
    for _ in 0..8 {
        body.advance(1.).unwrap();
    }
    assert_eq!(body.diagnostic().len(), 1);
    assert_eq!(body.diagnostic()[0].0, 0);
    assert_eq!(body.diagnostic()[0].1, *b"th10");
    Arc::make_mut(&mut program).body = BodyPolicy::Pc;
    body.install(&program, 0).unwrap();
    // A bound PC wildcard fills only the slots its scopes held (owned
    // Cornelia families carry part0 alone), never a fabricated part1.
    Arc::make_mut(&mut Arc::make_mut(&mut program).routine).selectors[0] = *b"th1?";
    body.install(&program, 0).unwrap();
    assert_eq!(body.diagnostic()[0].1, *b"th10");
    assert!(body.diagnostic().iter().all(|d| d.0 == 0));
    Arc::make_mut(&mut Arc::make_mut(&mut program).routine).clips[0].clear();
    assert!(
        body.install(&program, 0).is_err(),
        "a PC wildcard with no resolved part is refused"
    );
}
#[test]
fn owned_nonpc_model_provider_binding_samples_star_lion_named_clocks() {
    let (Some(root), Some(events)) = (
        std::env::var_os("FFXI_DATA_DIR"),
        std::env::var_os("FFXI_EVENTS"),
    ) else {
        return;
    };
    let root = std::path::Path::new(&root);
    let events = crate::events::read(std::path::Path::new(&events)).unwrap();
    let rows = crate::monster_models::table().unwrap();
    let mut cache = ProviderCache::bake(root, &events, &[]).unwrap();
    cache
        .add_creatures(root, &events, &[0x01098014, 0x01098020])
        .unwrap();
    let cache = ProviderCache::decode(&cache.encode().unwrap()).unwrap();
    for (id, file, name) in [
        (0x01098014, 32274, *b"tlc0"),
        (0x01098014, 32274, *b"zet0"),
        (0x01098020, 32200, *b"tlc0"),
        (0x01098020, 32199, *b"thk1"),
    ] {
        let row = crate::monster_models::lookup(&rows, &format!("entity:{id:08x}")).unwrap();
        let rig = row.load(root, std::path::Path::new(".")).unwrap();
        let key = cache.selected_creature(id, &rig).unwrap();
        let mut providers = cache.bind_creature(id, &key).unwrap();
        providers
            .load_event(file, false, events.motions.get(&file).cloned())
            .unwrap();
        let Lookup::Present(program) = providers.lookup(name, rig.event_character()) else {
            panic!("actual non-PC named routine unavailable");
        };
        assert_eq!(program.body, BodyPolicy::NonPc);
        let mut runtime = Runtime::default();
        let mut body = BodyControllers::default();
        let source = endpoint(id);
        runtime.start(program.clone(), source, source).unwrap();
        for tick in 0..240 {
            for request in runtime.take_installs() {
                let InstallAction::Body(step) = request.action else {
                    panic!("unexpected ordinary reset in exact fixture");
                };
                body.install(&request.program, step).unwrap();
            }
            if [0, 43, 85, 86, 150, 239].contains(&tick) {
                let mesh = rig
                    .event_controllers_mesh(crate::creature::Motion::Idle, 0., &body)
                    .unwrap();
                assert!(!mesh.is_empty());
                assert!(mesh
                    .vertices
                    .iter()
                    .flat_map(|v| v.position)
                    .all(f32::is_finite));
            }
            body.advance(1.).unwrap();
            runtime.advance(1.).unwrap();
        }
    }
}

fn control_program(name: [u8; 4], target: bool, duration: i16, delay: f32) -> Arc<Program> {
    let mut result = program(name, 0);
    Arc::make_mut(&mut result).commands = vec![
        Command {
            delay,
            op: Instruction::ControlHold { target, duration },
        },
        Command {
            delay: 0.,
            op: Instruction::End,
        },
    ];
    result
}
#[test]
fn control_hold07_and08_resolve_actual_endpoints_with_strict_negative_lifetime() {
    let a = endpoint(1);
    let b = endpoint(2);
    let actual = endpoint(3);
    for target in [false, true] {
        let mut runtime = Runtime::default();
        runtime
            .control_endpoints([(a.entity, actual), (b.entity, b)])
            .unwrap();
        let p = control_program(*b"ctl0", target, 2, 20.);
        runtime.start(p, a, b).unwrap();
        let owner = if target { b } else { actual };
        assert_eq!(runtime.control_count(owner), 1);
        assert_eq!(
            runtime.control_count(a),
            0,
            "proxy is not the captured actor"
        );
        runtime.advance(1.).unwrap();
        runtime.advance(1.).unwrap();
        assert_eq!(runtime.control_count(owner), 1, "exact zero stays alive");
        runtime.advance(0.).unwrap();
        assert_eq!(runtime.control_count(owner), 1);
        runtime.advance(1.).unwrap();
        assert_eq!(runtime.control_count(owner), 0);
    }
    let mut hold = control::Hold::new(actual, 2, 1.45).unwrap();
    hold.advance(2.);
    assert!(hold.alive(), "scaled2.9 was truncated to2 before service");
    hold.advance(0.01);
    assert!(!hold.alive());
}
#[test]
fn control_hold_parent_edges_stop_overlap_generation_and_pause_are_separate_from_body() {
    let a = endpoint(1);
    let b = endpoint(2);
    let mut runtime = Runtime::default();
    runtime
        .control_endpoints([(a.entity, a), (b.entity, b)])
        .unwrap();
    let p = control_program(*b"ctl0", false, 20, 0.);
    let q = control_program(*b"ctl1", false, 20, 20.);
    runtime.start(p.clone(), a, b).unwrap();
    runtime.start(q.clone(), a, b).unwrap();
    assert_eq!(runtime.control_count(a), 2, "00 is not physical deletion");
    runtime.advance(1.).unwrap();
    assert_eq!(
        runtime.control_count(a),
        2,
        "pending deletion retains children"
    );
    runtime.advance(1.).unwrap();
    assert_eq!(
        runtime.control_count(a),
        1,
        "physical owner deletion releases one"
    );
    runtime.suspend(&q.resource, a, b, true);
    for _ in 0..30 {
        runtime.advance(1.).unwrap();
    }
    assert_eq!(
        runtime.control_count(a),
        1,
        "owner suspension pauses children"
    );
    runtime.suspend(&q.resource, a, b, false);
    runtime.stop(&q.resource, a, b);
    runtime.stop(&q.resource, a, b);
    assert_eq!(
        runtime.control_count(a),
        0,
        "explicit destruction releases once"
    );
    runtime.start(q.clone(), a, b).unwrap();
    let newer = Endpoint {
        generation: a.generation + 1,
        ..a
    };
    runtime
        .control_endpoints([(a.entity, newer), (b.entity, b)])
        .unwrap();
    assert_eq!(runtime.control_count(a), 0);
    runtime.start(q.clone(), a, b).unwrap();
    assert_eq!(
        runtime.control_count(newer),
        1,
        "new actor owns only its new acquisition"
    );
    runtime.retire(a);
    assert_eq!(runtime.control_count(newer), 0);
}
#[test]
fn control_hold_constructor_child_service_and_stop_before_due_are_explicit() {
    let a = endpoint(1);
    let b = endpoint(2);
    let mut runtime = runtime_at_nonzero_tick();
    runtime.control_endpoints([(a.entity, a)]).unwrap();
    let p = control_program(*b"ctl0", false, 0, 20.);
    runtime.start_at(p.clone(), a, b, 100.75).unwrap();
    assert_eq!(runtime.control_count(a), 1, "D0 still constructs");
    runtime.advance(0.).unwrap();
    assert_eq!(runtime.control_count(a), 1);
    runtime.advance(0.5).unwrap();
    assert_eq!(
        runtime.control_count(a),
        0,
        "child may service later in its birth manager pass"
    );
    assert!(
        runtime.active(&p.resource, a, b),
        "timer expiry does not retire parent"
    );
    let mut delayed = control_program(*b"late", false, 20, 20.);
    Arc::make_mut(&mut delayed).commands.insert(
        0,
        Command {
            delay: 2.,
            op: Instruction::Marker,
        },
    );
    runtime.start(delayed.clone(), a, b).unwrap();
    runtime.advance(1.).unwrap();
    runtime.stop(&delayed.resource, a, b);
    runtime.advance(1.).unwrap();
    assert_eq!(
        runtime.control_count(a),
        0,
        "stop before due cannot create child"
    );
    let mut missing = Runtime::default();
    missing.start(p.clone(), a, b).unwrap();
    assert_eq!(missing.control_count(a), 0, "missing actor is a no-op");
    assert!(missing.active(&p.resource, a, b));
}
#[test]
fn control_hold07_never_releases_other59_busy_or_control_ownership() {
    use crate::action_effects::holds;
    let a = endpoint(1);
    let handle = holds::ActorHandle {
        entity: a.entity,
        generation: a.generation,
    };
    let owner = holds::Owner {
        instance: 1,
        task: 0,
    };
    let mut book = holds::Book::default();
    book.register_instance(1);
    book.reconcile_actors([handle]);
    assert!(book.begin_control(owner, handle, 120.));
    let mut runtime = Runtime::default();
    runtime.control_endpoints([(a.entity, a)]).unwrap();
    let p = control_program(*b"ctl0", false, 120, 120.);
    runtime.start(p.clone(), a, a).unwrap();
    assert_eq!(
        book.state(handle).control_count + runtime.control_count(a),
        2
    );
    runtime.stop(&p.resource, a, a);
    assert_eq!(
        book.state(handle).control_count + runtime.control_count(a),
        1
    );
    assert_eq!(book.state(handle).count, 1);
    assert_eq!(book.state(handle).watchdog, holds::WATCHDOG);
}

#[test]
fn owned_opening_tlk0_pc_literal_and_control_hold_keep_independent_clocks() {
    let (Some(root), Some(events), Some(registry)) = (
        std::env::var_os("FFXI_DATA_DIR"),
        std::env::var_os("FFXI_EVENTS"),
        std::env::var_os("FFXI_AVATAR_TEST_REGISTRY"),
    ) else {
        return;
    };
    let root = std::path::Path::new(&root);
    let events = crate::events::read(std::path::Path::new(&events)).unwrap();
    let registry = crate::avatar::Registry::read(std::path::Path::new(&registry)).unwrap();
    let character = registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .unwrap();
    let cache = ProviderCache::bake(root, &events, &[0x010eb00c, 0x010ec01e]).unwrap();
    let bytes = &events.motions[&32169];
    assert_eq!(bytes.len(), 215792);
    assert_eq!(
        sha256(bytes),
        super::super::sha256_bytes(
            "574453570e396c81dabdfd202ae84441c516e4e7606ff1a8cdb19a7c20f46391"
        )
        .unwrap()
    );
    for binding in &cache.bindings {
        let mut providers = cache.bind(binding.actor, &binding.key).unwrap();
        providers
            .load_event(32169, false, Some(bytes.clone()))
            .unwrap();
        let Lookup::Present(program) = providers.lookup(*b"tlk0", &character) else {
            panic!("exact actual Hume event literal and07 unavailable")
        };
        assert_eq!(program.routine.selectors(), &[*b"tlk0"]);
        assert_eq!(program.routine.layers(0).unwrap().len(), 1);
        assert_eq!(program.routine.layers(0).unwrap()[0].bones.len(), 65);
        let source = endpoint(binding.actor);
        let target = endpoint(2);
        let mut runtime = Runtime::default();
        runtime
            .control_endpoints([(source.entity, source), (target.entity, target)])
            .unwrap();
        runtime.start(program.clone(), source, target).unwrap();
        assert_eq!(runtime.control_count(source), 1);
        assert_eq!(runtime.control_count(target), 0);
        let mut body = BodyControllers::default();
        for install in runtime.take_installs() {
            let InstallAction::Body(step) = install.action else {
                panic!("unexpected install")
            };
            body.install(&install.program, step).unwrap();
        }
        for _ in 0..20 {
            body.advance(1.).unwrap();
            runtime.advance(1.).unwrap();
        }
        assert_eq!(body.diagnostic().len(), 1);
        assert_eq!(body.diagnostic()[0].0, 0);
        let frame = body.diagnostic()[0].2;
        runtime.stop(&program.resource, source, target);
        assert_eq!(runtime.control_count(source), 0);
        body.advance(1.).unwrap();
        assert_ne!(
            body.diagnostic()[0].2,
            frame,
            "stop destroys hold but preserves body clock"
        );
    }
}

#[test]
fn owned_opening_census_matches_clean_reached_program_scope_and_bakes_full_pc_plan() {
    let (Some(root), Some(path)) = (
        std::env::var_os("FFXI_DATA_DIR"),
        std::env::var_os("FFXI_EVENTS"),
    ) else {
        return;
    };
    let events = crate::events::read(std::path::Path::new(&path)).unwrap();
    let expected = [
        (230, 503, 30),
        (231, 535, 16),
        (232, 500, 49),
        (234, 1, 28),
        (235, 0, 7),
        (236, 1, 31),
        (238, 531, 21),
        (240, 305, 25),
        (241, 367, 28),
    ];
    let scenes = expected
        .iter()
        .map(|&(zone, event, _)| catalog::Scene { zone, event })
        .collect::<Vec<_>>();
    let plan = catalog::Plan::build(&events, &scenes).unwrap();
    assert!(
        plan.census.incomplete.is_empty(),
        "{:?}",
        plan.census.incomplete
    );
    assert!(plan.unavailable.is_empty(), "{:?}", plan.unavailable);
    assert!(
        !plan.player_required,
        "player-script owner is not a named request source"
    );
    assert!(plan.creature_actors.is_empty());
    for (zone, event, count) in expected {
        assert_eq!(
            catalog::Census::scene(&events.zone(zone).unwrap().data, event)
                .requirements
                .len(),
            count,
            "{zone}/{event} conservative census differs from clean spec"
        );
    }
    let cache = plan
        .bake(std::path::Path::new(&root), &events, &[])
        .unwrap();
    assert_eq!(cache.bindings.len(), plan.pc_actors.len());
    let decoded = ProviderCache::decode(&cache.encode().unwrap()).unwrap();
    assert_eq!(decoded.bindings.len(), cache.bindings.len());
    if let Some(path) = std::env::var_os("FFXI_EVENT_OPENINGS_BAKE") {
        decoded.write_new(std::path::Path::new(&path)).unwrap();
    }
    if let Some(path) = std::env::var_os("FFXI_EVENT_OPENINGS_REPORT") {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .unwrap();
        file.write_all(plan.census.report(&events).unwrap().as_bytes())
            .unwrap();
        file.write_all(decoded.report().unwrap().as_bytes())
            .unwrap();
        file.sync_all().unwrap();
    }
}
#[test]
fn owned_cornelia_local_miss_uses_retained_ordered_provider_and_never_aliases_bank() {
    let (Some(root), Some(path), Some(registry)) = (
        std::env::var_os("FFXI_DATA_DIR"),
        std::env::var_os("FFXI_EVENTS"),
        std::env::var_os("FFXI_AVATAR_TEST_REGISTRY"),
    ) else {
        return;
    };
    let events = crate::events::read(std::path::Path::new(&path)).unwrap();
    let registry = crate::avatar::Registry::read(std::path::Path::new(&registry)).unwrap();
    let character = registry
        .presentation(world_core::appearance::BodyKey::HumeFemale)
        .unwrap();
    let cache = ProviderCache::bake(std::path::Path::new(&root), &events, &[0x010ec004]).unwrap();
    let binding = &cache.bindings[0];
    let mut local = cache.bind(binding.actor, &binding.key).unwrap();
    local
        .load_event(32251, false, events.motions.get(&32251).cloned())
        .unwrap();
    assert!(
        matches!(local.lookup(*b"utu1", &character), Lookup::ReadyMissing(_)),
        "a local miss is not an implicit bank32252 attachment"
    );
    let mut retained = cache.bind(binding.actor, &binding.key).unwrap();
    for file in [32249, 32250, 32252, 32251] {
        retained
            .load_event(file, false, events.motions.get(&file).cloned())
            .unwrap();
    }
    assert_eq!(
        retained
            .attached
            .iter()
            .map(|(file, _)| *file)
            .collect::<Vec<_>>(),
        [32251, 32252, 32250, 32249]
    );
    let program = match retained.lookup(*b"utu1", &character) {
        Lookup::Present(program) => program,
        other => panic!("real retained Cornelia fallback unavailable: {other:?}"),
    };
    assert_eq!(program.resource.file, 32252);
    assert!(
        matches!(retained.identity(*b"utu1", &character), IdentityLookup::Present(resource) if resource == program.resource)
    );
}

#[test]
fn owned_existing_v2_pc_cache_remains_readable_without_claiming_new_actor_coverage() {
    let Some(path) = std::env::var_os("FFXI_EVENT_LEGACY_MOTIONS") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"FFXIEMP2", "supply actual accepted r2 cache");
    let decoded = ProviderCache::decode(&bytes).unwrap();
    assert!(decoded.creatures.is_empty());
    assert!(decoded.bindings.iter().any(|b| b.actor == 0x010f1010));
    for binding in &decoded.bindings {
        decoded.bind(binding.actor, &binding.key).unwrap();
    }
    let upgraded = decoded.encode().unwrap();
    assert_eq!(&upgraded[..8], b"FFXIEMP4");
    let roundtrip = ProviderCache::decode(&upgraded).unwrap();
    assert_eq!(roundtrip.bindings.len(), decoded.bindings.len());
    assert_eq!(roundtrip.encode().unwrap(), upgraded);
}
#[test]
fn area_file_follows_the_client_rule() {
    use super::catalog::area_file;
    assert_eq!(area_file(192), 292, "241/588 switches to area 192");
    assert_eq!(area_file(241), 341);
    assert_eq!(area_file(599), 699);
    assert_eq!(area_file(600), 600 + 0x144f7);
}
