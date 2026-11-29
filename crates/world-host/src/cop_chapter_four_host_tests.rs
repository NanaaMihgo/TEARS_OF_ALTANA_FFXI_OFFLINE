//! Host-level The Savage (Chains of Promathia 4-2, 27F): examining Misareaux
//! Coast's Dilapidated Gate (a session actor added by the chapter 4
//! capability) opens the battlefield, the host carries the player into
//! Monarch Linn through the typed `promathia_zones::SavagePassage` with the
//! ordinary live-exit crossing (`pending_exit` + `cross_world`), wakes Ouryu
//! (and not the Ancient Vows Mammets) on arrival, saves and Continues
//! mid-fight exactly (save148/BCF2, journal130), carries the player back to
//! Misareaux after a loss, refuses the passage on foot, and a catalog without
//! the chapter 4 zones refuses the save.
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
    promathia_zones::{self as pz, SavagePassage},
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
fn policies(a: Authority, chapter_four: bool) -> Authority {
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
        .with_cop_chapter_four(chapter_four)
        .unwrap()
}
/// Misareaux Coast's upper terrace (flat, y=24) around the Dilapidated Gate;
/// its population is empty, the gate is the capability's session actor.
fn misareaux() -> Authority {
    let zone = pz::MISAREAUX_COAST;
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), vec![], Vec3::new(110., 24., 6.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(24., [96., 140.], [-20., 24.]),
            Vec2::new(110., 6.),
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
/// Monarch Linn's basin (flat, y=-1.8) with the Mammets and Ouryu (the
/// chapter 4 population).
fn linn_with(chapter_four: bool) -> Authority {
    let zone = pz::MONARCH_LINN;
    let actors = pz::LINN_WITH_OURYU
        .iter()
        .map(|h| Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home.with_y(-1.8),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), actors, Vec3::new(-14., -1.8, 0.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(-1.8, [-30., 30.], [-30., 30.]),
            Vec2::new(-14., 0.),
            zone.scene,
            area,
        )
        .unwrap(),
        chapter_four,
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
fn the_savage_crosses_into_monarch_linn_and_continues_exactly() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-cop-savage-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let rows = SavagePassage::ALL.map(|p| p.row()).join("\n");
    let routes = graph(&rows);
    let inward = routes
        .typed_edge(&SavagePassage::MisareauxToLinn.row())
        .unwrap();
    let outward = routes
        .typed_edge(&SavagePassage::LinnToMisareaux.row())
        .unwrap();
    let coast = save::SaveStore::new(&root, pz::MISAREAUX_COAST.scene);
    let arena = save::SaveStore::new(&root, pz::MONARCH_LINN.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(misareaux(), entry.gate(), coast.clone(), routes);
    entry
        .enter_with_starting_job("WyrmWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    // The capability placed the gate on the terrace floor.
    let e = cm::SAVAGE_ENTRANCE;
    assert!(host.state().npcs.iter().any(|n| n.id == e.id));
    // 1-1 to 4-1 complete with every earlier battlefield won (each step's own
    // talk or fight is covered in world-core).
    let mut cp = host.checkpoint();
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..7 {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    while progress.completed() < pz::THE_SAVAGE {
        assert!(progress.complete(&mut keys, &fields).unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
    cp.position = e.home + Vec3::new(-1.5, 0., 0.);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "nothing open");
    // The gate opens The Savage; once the page closes the host issues the
    // typed passage as its live exit permit.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::SAVAGE_BATTLEFIELD)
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
    let arrival = SavagePassage::MisareauxToLinn.exit().arrival;
    assert_eq!(s.player.position.xz(), arrival.xz());
    let ouryu = pz::SAVAGE_FOES[0].id;
    assert!(s.npc_visible(ouryu), "woken on arrival");
    for m in pz::LINN_FOES {
        assert!(!s.npc_visible(m.id), "the Mammets stay down");
    }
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
        let mut host = Host::with_connections(linn(), entry.gate(), arena.clone(), graph(&rows));
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert!(host.state().npc_visible(ouryu));
    }
    // A catalog without the chapter 4 zones refuses that save; nothing on
    // disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse =
        Host::with_connections(linn_with(false), entry.gate(), arena.clone(), graph(&rows));
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: carried back to Misareaux.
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
    assert_eq!(host.state().cop.completed(), pz::THE_SAVAGE);
    assert!(!host.state().npc_visible(ouryu));
    assert_eq!(host.pending_exit(), Some(outward));
    host.cross_world(outward, misareaux(), coast.clone(), camera())
        .unwrap();
    let back = SavagePassage::LinnToMisareaux.exit().arrival;
    assert_eq!(host.state().player.position.xz(), back.xz());
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Walking onto the inward passage on foot is refused.
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(126.5, 24., 4.);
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
    assert!(blocked, "The Savage's passage refuses a walk");
    assert!(host.state().player.position.x < 129.);
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}
