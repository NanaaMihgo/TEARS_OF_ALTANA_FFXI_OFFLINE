//! Host-level arena battlefields: an open Zilart battlefield whose opponents
//! wait in a separate arena zone carries the player there through the typed
//! `zilart_zones::ArenaPassage` with the ordinary live-exit crossing
//! (`pending_exit` + `cross_world`), wakes the opponents on arrival, refuses
//! the passage on foot, and carries the player back once it closes.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    battlefield,
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    zilart_missions as zm,
    zilart_zones::{self as z, ArenaPassage},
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
/// Upper Delkfutt's twelfth floor around the teleporter pad (flat, y=175.9).
fn delkfutt() -> Authority {
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: z::UPPER_DELKFUTT_SCENE,
                area_ordinal: z::UPPER_DELKFUTT_AREA,
                entity_slot: 6720 + u32::from(z::UPPER_DELKFUTT_AREA),
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: zm::DELKFUTT_PAD,
                source_row: zm::DELKFUTT_PAD & 0xfff,
                name: "Teleporter".into(),
                home: Vec3::new(-367., 175.9, -46.),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            Vec3::new(-364., 175.9, -46.),
        )
        .unwrap(),
    );
    Authority::new_area(
        floor(175.9, [-400., -330.], [-80., -10.]),
        Vec2::new(-366., -46.),
        z::UPPER_DELKFUTT_SCENE,
        area,
    )
    .unwrap()
    .with_zilart_content(true)
    .unwrap()
}
/// The Stellar Fulcrum's chamber floor (flat, y=-2.5) with Kam'lanaut.
fn fulcrum() -> Authority {
    let zone = z::STELLAR_FULCRUM;
    let kam = z::FULCRUM_FOES[0];
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: zone.scene,
                area_ordinal: zone.area,
                entity_slot: zone.entity_slot(),
                entity_source: zone.entity_source,
                area_source: 92,
            },
            vec![Actor {
                id: kam.id,
                source_row: kam.row,
                name: kam.name.into(),
                home: kam.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            Vec3::new(zone.spawn.x, -2.5, zone.spawn.z),
        )
        .unwrap(),
    );
    Authority::new_area(
        floor(-2.5, [-60., 60.], [-20., 80.]),
        Vec2::ZERO,
        zone.scene,
        area,
    )
    .unwrap()
    .with_zilart_content(true)
    .unwrap()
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

#[test]
fn arena_battlefield_crosses_by_typed_passage_and_returns_after_it_closes() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-zilart-arena-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let rows = [
        ArenaPassage::DelkfuttToFulcrum,
        ArenaPassage::FulcrumToDelkfutt,
    ]
    .map(|p| p.row())
    .join("\n");
    let graph = Arc::new(
        connections::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}\n").as_bytes()).unwrap(),
    );
    let inward = graph
        .typed_edge(&ArenaPassage::DelkfuttToFulcrum.row())
        .unwrap();
    let outward = graph
        .typed_edge(&ArenaPassage::FulcrumToDelkfutt.row())
        .unwrap();
    let tower = save::SaveStore::new(&root, z::UPPER_DELKFUTT_SCENE);
    let arena = save::SaveStore::new(&root, z::STELLAR_FULCRUM.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(delkfutt(), entry.gate(), tower.clone(), graph);
    entry
        .enter_with_starting_job(
            "FulcrumWalker".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // Zilart progress through step 7 (the Prismatic Fragment in hand).
    let mut cp = host.checkpoint();
    let mut fields = battlefield::Record::default();
    let (mut progress, mut keys) = (cp.zilart, cp.key_items);
    while progress.completed() < 7 {
        if let Some(i) = battlefield::for_step(progress.completed()) {
            assert!(fields.enter(i));
            fields.resolve(battlefield::Outcome::Won);
        }
        assert!(progress.complete(&mut keys, &fields).unwrap());
    }
    cp.zilart = progress;
    cp.key_items = keys;
    cp.battlefields = fields;
    host.restore(cp).unwrap();
    // Nothing open: no permit, and the passage refuses a walk.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // The teleporter opens the battlefield; once the page is closed the host
    // issues the typed passage as its live exit permit.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().battlefields.active_index(), Some(2));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "dialogue still open");
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    host.cross_world(inward, fulcrum(), arena.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(s.area.as_ref().unwrap().binding().area_ordinal, 179);
    assert_eq!(s.player.position, Vec3::new(0., -2.5, 30.));
    assert_eq!(s.battlefields.active_index(), Some(2));
    let kam = z::FULCRUM_FOES[0].id;
    assert!(s.npc_visible(kam), "woken on arrival");
    assert_eq!(s.area_combat.remaining(kam), Some(0));
    // The open battlefield keeps the player in the arena.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Mid-fight save and Continue are exact (the arena is the saved zone).
    host.save(&arena, camera()).unwrap();
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(
        fulcrum(),
        entry.gate(),
        arena.clone(),
        Arc::new(
            connections::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}\n").as_bytes()).unwrap(),
        ),
    );
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.checkpoint(), saved);
    assert_eq!(host.state().battlefields.active_index(), Some(2));
    assert!(host.state().npc_visible(kam));
    // The time running out loses it: no grants, and the host carries the
    // player back to the teleporter.
    let keys = host.state().key_items;
    let mut cp = host.checkpoint();
    let mut bytes = cp.battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.battlefields = battlefield::Record::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().battlefields.active(), None);
    assert_eq!(host.state().key_items, keys);
    assert_eq!(host.state().zilart.completed(), 7);
    assert_eq!(host.pending_exit(), Some(outward));
    host.cross_world(outward, delkfutt(), tower.clone(), camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        z::UPPER_DELKFUTT_AREA
    );
    assert_eq!(host.state().player.position, Vec3::new(-370., 175.9, -40.));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Walking onto the passage on foot is refused.
    let mut cp = host.checkpoint();
    // Beside the teleporter, whose body stands in its middle.
    cp.position = Vec3::new(-365.8, 175.9, -45.);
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
    assert!(blocked, "the arena passage refuses a walk");
    assert!(host.state().player.position.z > -46.);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}
