//! Host-level Ancient Vows (Chains of Promathia 2-5, 27D): examining the
//! Spatial Displacement of Riverne Site #A01 opens the battlefield, the host
//! carries the player into Monarch Linn through the typed
//! `promathia_zones::LinnPassage` with the ordinary live-exit crossing
//! (`pending_exit` + `cross_world`), wakes the three Mammets on arrival,
//! saves and Continues mid-fight exactly with a partial defeat mask
//! (save148/BCF2), carries the player back after a loss, refuses the passage
//! on foot, and a catalog without the chapter 2 zones refuses the save.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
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
    promathia_zones::{self as pz, LinnPassage},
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
fn policies(a: Authority, chapter_two: bool) -> Authority {
    a.with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
        .unwrap()
        .with_cop_spires(true)
        .unwrap()
        .with_cop_chapter_two(chapter_two)
        .unwrap()
}
/// Riverne A01's eastern platform (flat, y=-8) with the Spatial
/// Displacement at its authored place.
fn riverne() -> Authority {
    let zone = pz::RIVERNE_A01;
    let d = cm::LINN_ENTRANCE;
    let area = Arc::new(
        Definition::new_with_spawn(
            binding(zone),
            vec![Actor {
                id: d.id,
                source_row: d.row,
                name: d.name.into(),
                home: d.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            Vec3::new(100., -8., 360.),
        )
        .unwrap(),
    );
    policies(
        Authority::new_area(
            floor(-8., [80., 140.], [340., 400.]),
            Vec2::new(100., 360.),
            zone.scene,
            area,
        )
        .unwrap(),
        true,
    )
}
fn linn() -> Authority {
    linn_with(true)
}
/// Monarch Linn's basin (flat, y=-2) with the three Mammets.
fn linn_with(chapter_two: bool) -> Authority {
    let zone = pz::MONARCH_LINN;
    let actors = pz::LINN_FOES
        .iter()
        .map(|m| Actor {
            id: m.id,
            source_row: m.row,
            name: m.name.into(),
            home: m.home.with_y(-2.),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), actors, Vec3::new(-15., -2., -15.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(-2., [-40., 40.], [-40., 40.]),
            Vec2::new(-15., -15.),
            zone.scene,
            area,
        )
        .unwrap(),
        chapter_two,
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

#[test]
fn ancient_vows_crosses_into_monarch_linn_and_continues_exactly() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-cop-linn-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let rows = LinnPassage::ALL.map(|p| p.row()).join("\n");
    let routes = graph(&rows);
    let inward = routes
        .typed_edge(&LinnPassage::RiverneToLinn.row())
        .unwrap();
    let outward = routes
        .typed_edge(&LinnPassage::LinnToRiverne.row())
        .unwrap();
    let platform = save::SaveStore::new(&root, pz::RIVERNE_A01.scene);
    let arena = save::SaveStore::new(&root, pz::MONARCH_LINN.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(riverne(), entry.gate(), platform.clone(), routes);
    entry
        .enter_with_starting_job("LinnWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    // 1-1 to 2-4 complete with the three Spire wins (each step's own talk or
    // fight is covered in world-core).
    let mut cp = host.checkpoint();
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..3 {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    while progress.completed() < pz::ANCIENT_VOWS {
        assert!(progress.complete(&mut keys, &fields).unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
    cp.position = cm::LINN_ENTRANCE.home + Vec3::new(0., 0., 1.5);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "nothing open");
    // The Spatial Displacement opens Ancient Vows; once the page closes the
    // host issues the typed passage as its live exit permit.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::ANCIENT_VOWS_BATTLEFIELD)
    );
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    host.cross_world(inward, linn(), arena.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        pz::MONARCH_LINN.area
    );
    assert_eq!(s.player.position, Vec3::new(-12., -2., 4.));
    let mammets = pz::LINN_FOES.map(|m| m.id);
    for m in mammets {
        assert!(s.npc_visible(m), "woken on arrival");
    }
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the open fight holds the player");
    // One Mammet down (its defeat through combat is covered in world-core):
    // the partial mask is saved in save148 (journal130) and two cold
    // Continues are exact.
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[13] = 0b010;
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(mammets[1]));
    host.save(&arena, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::with_connections(linn(), entry.gate(), arena.clone(), graph(&rows));
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert!(host.state().npc_visible(mammets[0]));
        assert!(!host.state().npc_visible(mammets[1]));
    }
    // A catalog without the chapter 2 zones refuses that save; nothing on
    // disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse =
        Host::with_connections(linn_with(false), entry.gate(), arena.clone(), graph(&rows));
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: carried back to Riverne A01.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(linn(), entry.gate(), arena.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert_eq!(host.state().cop.completed(), pz::ANCIENT_VOWS);
    assert!(mammets.iter().all(|m| !host.state().npc_visible(*m)));
    assert_eq!(host.pending_exit(), Some(outward));
    host.cross_world(outward, riverne(), platform.clone(), camera())
        .unwrap();
    assert_eq!(host.state().player.position, Vec3::new(112., -8., 376.));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Walking onto the inward passage on foot is refused.
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(126.5, -8., 376.);
    let mut blocked = false;
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..30 {
            send(&mut host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            assert_eq!(host.pending_exit(), None);
        }
        send(
            &mut host,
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
    assert!(blocked, "the Monarch Linn passage refuses a walk");
    assert!(host.state().player.position.x < 129.);
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}
