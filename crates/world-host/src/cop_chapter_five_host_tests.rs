//! Host-level Desires of Emptiness (Chains of Promathia 5-2, 27G): examining
//! Promyvion - Vahzl's Memory Flux (a population resident) opens the
//! battlefield, the host carries the player into the Spire of Vahzl through
//! the typed `promathia_zones::VahzlSpirePassage` with the ordinary
//! live-exit crossing (`pending_exit` + `cross_world`), wakes the three Empty
//! on arrival (only Procreator shows), saves and Continues mid-fight exactly
//! (save148/BCF2, journal130), carries the player back to the Memory Flux
//! after a loss, refuses the passage on foot, and a catalog without the
//! chapter 5 zones refuses the save. The walk from Pso'Xja into Promyvion -
//! Vahzl is sealed until 5-1 is complete.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    battlefield::{Ledger, Outcome},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    mission_line::Promathia,
    promathia_zones::{self as pz, VahzlPassage, VahzlSpirePassage},
};

fn floor(y: f32, x: [f32; 2], zs: [f32; 2]) -> CollisionWorld {
    CollisionWorld::new([
        [[x[0], y, zs[0]], [x[1], y, zs[1]], [x[1], y, zs[0]]],
        [[x[0], y, zs[0]], [x[0], y, zs[1]], [x[1], y, zs[1]]],
    ])
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn binding(z: pz::Zone) -> Binding {
    Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    }
}
fn policies(a: Authority, chapter_five: bool) -> Authority {
    a.with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
        .unwrap()
        .with_cop_spires(true)
        .unwrap()
        .with_cop_chapter_two(true)
        .unwrap()
        .with_cop_chapter_three(true)
        .unwrap()
        .with_cop_chapter_four(true)
        .unwrap()
        .with_cop_chapter_five(chapter_five)
        .unwrap()
}
/// Promyvion - Vahzl's entry island (flat, y=0) around the Memory Flux, its
/// population resident.
fn vahzl() -> Authority {
    let zone = pz::PROMYVION_VAHZL;
    let r = cm::VAHZL_ENTRANCE;
    let flux = Actor {
        id: r.id,
        source_row: r.row,
        name: r.name.into(),
        home: r.home,
        radius: 0.3,
        height: 1.8,
        role: Role::Interactable,
    };
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), vec![flux], Vec3::new(28., 0., 0.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(0., [16., 60.], [-20., 12.]),
            Vec2::new(28., 0.),
            zone.scene,
            area,
        )
        .unwrap(),
        true,
    )
}
fn spire() -> Authority {
    spire_with(true)
}
/// The Spire of Vahzl's platform floor (flat, y=0: re747's arrival stands
/// on its north arm) with the three Empty.
fn spire_with(chapter_five: bool) -> Authority {
    let zone = pz::SPIRE_OF_VAHZL;
    let actors = pz::DESIRES_FOES
        .iter()
        .map(|h| Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home.with_y(0.),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), actors, Vec3::new(10., 0., -34.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(0., [-30., 30.], [-45., 30.]),
            Vec2::new(10., -34.),
            zone.scene,
            area,
        )
        .unwrap(),
        chapter_five,
    )
}
/// Pso'Xja's upper corridor (flat, y=0) around the Stone Door, a session
/// actor of the chapter 5 capability; its population is empty here.
fn psoxja() -> Authority {
    let zone = pz::PSOXJA;
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), vec![], Vec3::new(10., 0., 70.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(0., [0., 40.], [60., 80.]),
            Vec2::new(10., 70.),
            zone.scene,
            area,
        )
        .unwrap(),
        true,
    )
}
fn send(host: &mut Host, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn graph(rows: &str) -> Arc<connections::Graph> {
    Arc::new(
        connections::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}\n").as_bytes()).unwrap(),
    )
}
fn journal_version(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"FFXIJRNL");
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}
fn root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-cop-{tag}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    std::fs::create_dir(&root).unwrap();
    root
}
/// Progress through `completed` steps, every earlier battlefield won (each
/// step's own talk or fight is covered in world-core).
fn seeded(cp: &mut world_core::authority::Checkpoint, completed: u8) {
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..cm::DESIRES_BATTLEFIELD {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    while progress.completed() < completed {
        assert!(progress
            .complete(&mut keys, &fields.waive(cm::NUNYUNUWI_BATTLEFIELD))
            .unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
}
fn walk_blocked(host: &mut Host, cp: &world_core::authority::Checkpoint) -> bool {
    let mut blocked = false;
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..30 {
            send(host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            assert_eq!(host.pending_exit(), None);
        }
        send(
            host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        );
        blocked |= host
            .state()
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, world_core::battle::Kind::PassageBlocked(_)));
    }
    blocked
}

#[test]
fn desires_of_emptiness_crosses_into_the_spire_and_continues_exactly() {
    let root = root("desires");
    let rows = VahzlSpirePassage::ALL.map(|p| p.row()).join("\n");
    let routes = graph(&rows);
    let inward = routes
        .typed_edge(&VahzlSpirePassage::VahzlToSpire.row())
        .unwrap();
    let outward = routes
        .typed_edge(&VahzlSpirePassage::SpireToVahzl.row())
        .unwrap();
    let island = save::SaveStore::new(&root, pz::PROMYVION_VAHZL.scene);
    let arena = save::SaveStore::new(&root, pz::SPIRE_OF_VAHZL.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(vahzl(), entry.gate(), island.clone(), routes);
    entry
        .enter_with_starting_job(
            "EmptyWalker".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    let mut cp = host.checkpoint();
    seeded(&mut cp, pz::DESIRES_OF_EMPTINESS);
    cp.position = cm::VAHZL_ENTRANCE.home + Vec3::new(-1.5, 0., 0.);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "nothing open");
    // The Memory Flux opens Desires of Emptiness; once the page closes the
    // host issues the typed passage as its live exit permit.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::DESIRES_BATTLEFIELD)
    );
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    host.cross_world(inward, spire(), arena.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        pz::SPIRE_OF_VAHZL.area
    );
    let arrival = VahzlSpirePassage::VahzlToSpire.exit().arrival;
    assert_eq!(s.player.position.xz(), arrival.xz());
    let [procreator, cumulator, agonizer] = pz::DESIRES_FOES.map(|f| f.id);
    assert!(s.npc_visible(procreator), "woken on arrival");
    assert!(
        !s.npc_visible(cumulator) && !s.npc_visible(agonizer),
        "one at a time"
    );
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the open fight holds the player");
    // Mid-fight: saved in save148 (journal130); two cold Continues are exact.
    host.save(&arena, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::with_connections(spire(), entry.gate(), arena.clone(), graph(&rows));
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert!(host.state().npc_visible(procreator));
        assert!(!host.state().npc_visible(cumulator));
    }
    // A catalog without the chapter 5 zones refuses that save; nothing on
    // disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse =
        Host::with_connections(spire_with(false), entry.gate(), arena.clone(), graph(&rows));
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: carried back to the Memory Flux.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(spire(), entry.gate(), arena.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert_eq!(host.state().cop.completed(), pz::DESIRES_OF_EMPTINESS);
    assert!(!host.state().npc_visible(procreator));
    assert_eq!(host.pending_exit(), Some(outward));
    host.cross_world(outward, vahzl(), island.clone(), camera())
        .unwrap();
    let back = VahzlSpirePassage::SpireToVahzl.exit().arrival;
    assert_eq!(host.state().player.position.xz(), back.xz());
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Walking onto the inward passage on foot is refused.
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(42.5, 0., -4.);
    assert!(
        walk_blocked(&mut host, &cp),
        "the Spire's passage refuses a walk"
    );
    assert!(host.state().player.position.x < 45.);
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_walk_into_promyvion_vahzl_opens_only_after_the_stone_door() {
    let root = root("stone-door");
    let rows = VahzlPassage::ALL.map(|p| p.row()).join("\n");
    let routes = graph(&rows);
    let walk = routes
        .typed_edge(&VahzlPassage::PsoxjaToVahzl.row())
        .unwrap();
    let store = save::SaveStore::new(&root, pz::PSOXJA.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(psoxja(), entry.gate(), store, routes);
    entry
        .enter_with_starting_job("DoorWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // The capability placed the Stone Door on the corridor floor.
    assert!(host.state().npcs.iter().any(|n| n.id == cm::STONE_DOOR.id));
    // At 5-1 the corridor's east plane refuses the walk.
    let mut cp = host.checkpoint();
    seeded(&mut cp, pz::ENDURING_TUMULT);
    cp.position = Vec3::new(22.5, 0., 70.);
    assert!(walk_blocked(&mut host, &cp), "sealed before 5-1");
    assert!(host.state().player.position.x < 25.);
    // The Stone Door completes 5-1 (Nunyunuwi's authored outcome).
    let mut cp = host.checkpoint();
    cp.position = cm::STONE_DOOR.home + Vec3::new(-1.5, 0., 0.);
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().cop.completed(), pz::DESIRES_OF_EMPTINESS);
    // Now the same walk east is the live exit into Promyvion - Vahzl.
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(22.5, 0., 70.);
    host.restore(cp).unwrap();
    let mut crossed = None;
    for _ in 0..120 {
        send(
            &mut host,
            Command::Input {
                movement: Vec2::X,
                yaw: 0.,
            },
        );
        host.advance(1. / 60.).unwrap();
        if host.pending_exit().is_some() {
            crossed = host.pending_exit();
            break;
        }
    }
    assert_eq!(crossed, Some(walk));
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}
