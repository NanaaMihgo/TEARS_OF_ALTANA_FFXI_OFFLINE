use super::*;
#[test]
fn scene_named_stop_and_query_bind_resource_source_target_and_generation() {
    let resource = Resource {
        provider: OUTER_SLOT,
        record: 100,
        kind: 7,
        name: *b"hold",
        folders: vec![*b"test"],
        sha256: [1; 32],
    };
    let cache = Cache {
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
            name: *b"hold",
            program: 0,
        }],
        programs: vec![Program {
            resource,
            init: vec![Command {
                delay: 0,
                duration: 0,
                op: Op::End,
            }],
            main: vec![
                Command {
                    delay: 100,
                    duration: 0,
                    op: Op::Nop,
                },
                Command {
                    delay: 0,
                    duration: 0,
                    op: Op::End,
                },
            ],
        }],
        particles: crate::original_emote_particle::sample_particles(),
        ..Default::default()
    };
    let mut r = Runtime::new(
        Arc::new(cache),
        Scope {
            scene: world_core::windurst_charge::OUTER_SCENE,
            population: 2,
            epoch: 9,
        },
    )
    .unwrap();
    let owner = r.begin_scene().unwrap();
    let source = Endpoint {
        entity: 0x010c2198,
        generation: 9,
    };
    let target = Endpoint {
        entity: 0x010c2199,
        generation: 9,
    };
    r.dispatch(owner, Lookup::Area, source, source, *b"hold")
        .unwrap();
    r.dispatch(owner, Lookup::Area, source, target, *b"hold")
        .unwrap();
    assert!(r
        .named_active(Lookup::Area, source, source, *b"hold")
        .unwrap());
    assert!(r
        .named_active(Lookup::Area, source, target, *b"hold")
        .unwrap());
    r.stop_named(Lookup::Area, source, source, *b"hold")
        .unwrap();
    assert!(!r
        .named_active(Lookup::Area, source, source, *b"hold")
        .unwrap());
    assert!(r
        .named_active(Lookup::Area, source, target, *b"hold")
        .unwrap());
    let before = r.live_tasks();
    let stale = Endpoint {
        generation: 8,
        ..source
    };
    assert!(r.stop_named(Lookup::Area, stale, target, *b"hold").is_err());
    assert!(r
        .named_active(Lookup::Area, source, target, *b"none")
        .is_err());
    assert_eq!(r.live_tasks(), before);
}
