//! Host-level A Century of Hardship (Chains of Promathia 5-3, Louverance's
//! path, 27H): with the shaft's operating lever (a COP1 branch bit set by the
//! Moblin Showman), examining Oldton Movalpolos's Rusty Lever (a population
//! resident) opens the battlefield, the host carries the player into Mine
//! Shaft #2716 through the typed `promathia_zones::ShaftPassage` with the
//! ordinary live-exit crossing (`pending_exit` + `cross_world`), wakes the
//! five opponents on arrival, saves and Continues mid-fight exactly
//! (save148 with COP1 branch bits and a BCF2 ledger, journal130), carries the
//! player back to the Rusty Lever after a loss, refuses the passage on foot,
//! and a catalog without Louverance's path refuses the save.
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
    mission_line::{self as ml, Promathia},
    promathia_zones::{self as pz, ShaftPassage},
};

/// Flat rectangles, one per (y, x range, z range).
fn floors(parts: &[(f32, [f32; 2], [f32; 2])]) -> CollisionWorld {
    CollisionWorld::new(parts.iter().flat_map(|(y, x, z)| {
        let y = *y;
        [
            [[x[0], y, z[0]], [x[1], y, z[1]], [x[1], y, z[0]]],
            [[x[0], y, z[0]], [x[0], y, z[1]], [x[1], y, z[1]]],
        ]
    }))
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
fn policies(a: Authority, louverance: bool) -> Authority {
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
        .with_cop_chapter_five(true)
        .unwrap()
        .with_cop_louverance(louverance)
        .unwrap()
}
/// Oldton Movalpolos's north bridge (flat, y=8) with Louverance and the
/// Rusty Lever, its population residents.
fn oldton() -> Authority {
    let zone = pz::OLDTON_MOVALPOLOS;
    let actors = pz::louverance_residents(zone.area)
        .map(|r| Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        })
        .collect();
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), actors, Vec3::new(-340., 8., 380.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floors(&[(8., [-350., -326.], [330., 440.])]),
            Vec2::new(-340., 380.),
            zone.scene,
            area,
        )
        .unwrap(),
        true,
    )
}
fn shaft() -> Authority {
    shaft_with(true)
}
/// Mine Shaft #2716's bridge (y=0) and platform (y=-2) with the five
/// A Century of Hardship opponents.
fn shaft_with(louverance: bool) -> Authority {
    let zone = pz::MINE_SHAFT;
    let actors = pz::CENTURY_FOES
        .iter()
        .map(|h| Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), actors, Vec3::new(20., 0., -40.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floors(&[(0., [15., 25.], [-70., -2.]), (-2., [4., 36.], [-2., 36.])]),
            Vec2::new(20., -40.),
            zone.scene,
            area,
        )
        .unwrap(),
        louverance,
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
/// Progress at 5-3 with every earlier battlefield won and Louverance's
/// operating lever in hand (each talk and fight is covered in world-core).
fn seeded(cp: &mut world_core::authority::Checkpoint) {
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..cm::CENTURY_BATTLEFIELD {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    while progress.completed() < ml::THREE_PATHS {
        assert!(progress
            .complete(&mut keys, &fields.waive(cm::NUNYUNUWI_BATTLEFIELD))
            .unwrap());
    }
    assert!(progress
        .mark(ml::LOUVERANCE_MET | ml::LOUVERANCE_LEVER)
        .unwrap());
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
fn a_century_of_hardship_crosses_into_the_mine_shaft_and_continues_exactly() {
    let root = root("century");
    let rows = ShaftPassage::ALL.map(|p| p.row()).join("\n");
    let routes = graph(&rows);
    let inward = routes
        .typed_edge(&ShaftPassage::OldtonToShaft.row())
        .unwrap();
    let outward = routes
        .typed_edge(&ShaftPassage::ShaftToOldton.row())
        .unwrap();
    let town = save::SaveStore::new(&root, pz::OLDTON_MOVALPOLOS.scene);
    let arena = save::SaveStore::new(&root, pz::MINE_SHAFT.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(oldton(), entry.gate(), town.clone(), routes);
    entry
        .enter_with_starting_job(
            "ShaftWalker".into(),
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
    seeded(&mut cp);
    cp.position = cm::CENTURY_ENTRANCE.home + Vec3::new(-1.5, 0., 0.);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "nothing open");
    // The Rusty Lever opens A Century of Hardship; once the page closes the
    // host issues the typed passage as its live exit permit.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::CENTURY_BATTLEFIELD)
    );
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    host.cross_world(inward, shaft(), arena.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        pz::MINE_SHAFT.area
    );
    let arrival = ShaftPassage::OldtonToShaft.exit().arrival;
    assert_eq!(s.player.position.xz(), arrival.xz());
    let foes = pz::CENTURY_FOES.map(|f| f.id);
    for id in foes {
        assert!(s.npc_visible(id), "woken on arrival: {id:#010x}");
    }
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the open fight holds the player");
    // Mid-fight: saved in save148 (journal130) with the path's branch bits
    // in COP1 and the ledger still in its BCF2 layout; two cold Continues
    // are exact.
    host.save(&arena, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF2");
    assert_eq!(fields[8], cm::CENTURY_BATTLEFIELD as u8 + 1);
    assert_eq!(saved.cop.encode().unwrap()[9], 0b011);
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::with_connections(shaft(), entry.gate(), arena.clone(), graph(&rows));
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        for id in foes {
            assert!(host.state().npc_visible(id));
        }
    }
    // A catalog without Louverance's path refuses that save; nothing on disk
    // changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse =
        Host::with_connections(shaft_with(false), entry.gate(), arena.clone(), graph(&rows));
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: carried back to the Rusty Lever, the
    // lever still in hand.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(shaft(), entry.gate(), arena.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(!host.state().cop_battlefields.won(cm::CENTURY_BATTLEFIELD));
    assert!(host.state().cop.has(ml::LOUVERANCE_LEVER));
    assert_eq!(host.state().cop.completed(), ml::THREE_PATHS);
    for id in foes {
        assert!(!host.state().npc_visible(id));
    }
    assert_eq!(host.pending_exit(), Some(outward));
    host.cross_world(outward, oldton(), town.clone(), camera())
        .unwrap();
    let back = ShaftPassage::ShaftToOldton.exit().arrival;
    assert_eq!(host.state().player.position.xz(), back.xz());
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Walking onto the inward passage on foot is refused.
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(-338.5, 8., 347.);
    assert!(
        walk_blocked(&mut host, &cp),
        "the Mine Shaft's passage refuses a walk"
    );
    assert!(host.state().player.position.x < -336.);
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}
