//! Host-level Spire battlefields (Chains of Promathia 1-3, 27C): examining a
//! Promyvion's Memory Flux opens the Spire's battlefield, the host carries the
//! player in through the typed `promathia_zones::ArenaPassage` with the
//! ordinary live-exit crossing (`pending_exit` + `cross_world`), wakes the
//! boss on arrival, saves and Continues mid-fight exactly (save148/BCF2),
//! carries the player back after a loss, refuses the passages on foot, and,
//! once 1-3 has completed, carries the player on to Lufaise Meadows.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    battlefield::{self, Ledger, Outcome},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    key_items::KeyItem,
    mission_line::Promathia,
    promathia_zones::{self as pz, ArenaPassage},
};
#[path = "holla_retreat_host_tests.rs"]
mod holla_retreat_tests;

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
fn policies(a: Authority, spires: bool) -> Authority {
    a.with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
        .unwrap()
        .with_cop_spires(spires)
        .unwrap()
}
/// Promyvion - Holla's entry island (flat, y=0), spawn-only; the policy adds
/// the Memory Flux.
fn holla(spires: bool) -> Authority {
    let zone = pz::PROMYVIONS[0];
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), vec![], Vec3::new(-118., 0., -20.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(0., [-150., -90.], [-60., 0.]),
            Vec2::new(-118., -20.),
            zone.scene,
            area,
        )
        .unwrap(),
        spires,
    )
}
fn spire() -> Authority {
    spire_with(true)
}
/// The Spire of Holla's floor (flat, y=-1.2) with Wreaker.
fn spire_with(spires: bool) -> Authority {
    let zone = pz::SPIRE_OF_HOLLA;
    let w = pz::HOLLA_SPIRE_FOES[0];
    let area = Arc::new(
        Definition::new_with_spawn(
            binding(zone),
            vec![Actor {
                id: w.id,
                source_row: w.row,
                name: w.name.into(),
                home: Vec3::new(0., -1.2, 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            Vec3::new(zone.spawn.x, -1.2, zone.spawn.z),
        )
        .unwrap(),
    );
    policies(
        Authority::new_area(
            floor(-1.2, [-60., 60.], [-60., 60.]),
            Vec2::new(zone.spawn.x, zone.spawn.z),
            zone.scene,
            area,
        )
        .unwrap(),
        spires,
    )
}
/// Lufaise Meadows' grass rise (flat, y=24.2), spawn-only.
fn lufaise() -> Authority {
    let zone = pz::LUFAISE_MEADOWS;
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), vec![], Vec3::new(-10., 24.2, -6.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floor(24.2, [-30., 30.], [-30., 30.]),
            Vec2::new(-10., -6.),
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

#[test]
fn spire_battlefield_crosses_by_typed_passage_and_leads_on_to_lufaise() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-cop-spire-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let rows = [
        ArenaPassage::HollaToSpire,
        ArenaPassage::SpireToHolla,
        ArenaPassage::HollaSpireToLufaise,
    ]
    .map(|p| p.row())
    .join("\n");
    let routes = graph(&rows);
    let edge = |p: ArenaPassage| routes.typed_edge(&p.row()).unwrap();
    let (inward, outward, onward) = (
        edge(ArenaPassage::HollaToSpire),
        edge(ArenaPassage::SpireToHolla),
        edge(ArenaPassage::HollaSpireToLufaise),
    );
    let promyvion = save::SaveStore::new(&root, pz::PROMYVIONS[0].scene);
    let arena = save::SaveStore::new(&root, pz::SPIRE_OF_HOLLA.scene);
    let meadows = save::SaveStore::new(&root, pz::LUFAISE_MEADOWS.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(holla(true), entry.gate(), promyvion.clone(), routes);
    entry
        .enter_with_starting_job(
            "SpireWalker".into(),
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
    let flux = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == cm::SPIRE_ENTRANCES[0].id)
        .unwrap()
        .position;
    assert_eq!(flux, cm::SPIRE_ENTRANCES[0].home);
    // 1-1 and 1-2 complete (their speakers are in Jeuno; covered elsewhere).
    let mut cp = host.checkpoint();
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let none = Ledger::<Promathia>::default();
    while progress.completed() < 2 {
        assert!(progress.complete(&mut keys, &none).unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.position = flux + Vec3::new(0., 0., 1.5);
    host.restore(cp).unwrap();
    // Nothing open: no permit.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // The Memory Flux opens the Spire; once the page closes the host issues
    // the typed passage as its live exit permit.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().cop_battlefields.active_index(), Some(0));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "dialogue still open");
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    host.cross_world(inward, spire(), arena.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(s.area.as_ref().unwrap().binding().area_ordinal, 17);
    assert_eq!(s.player.position, Vec3::new(0., -1.2, 5.));
    let wreaker = pz::HOLLA_SPIRE_FOES[0].id;
    assert!(s.npc_visible(wreaker), "woken on arrival");
    assert_eq!(s.area_combat.remaining(wreaker), Some(0));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the open fight holds the player");
    // Mid-fight save selects save148 (journal130); two cold Continues are exact.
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
        assert_eq!(host.state().cop_battlefields.active_index(), Some(0));
        assert!(host.state().npc_visible(wreaker));
    }
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(spire(), entry.gate(), arena.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    // The time running out loses it: nothing granted, carried back home.
    let keys = host.state().key_items;
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert_eq!(host.state().key_items, keys);
    assert_eq!(host.state().cop.completed(), 2);
    assert_eq!(host.pending_exit(), Some(outward));
    host.cross_world(outward, holla(true), promyvion.clone(), camera())
        .unwrap();
    assert_eq!(host.state().player.position, Vec3::new(-118., 0., -32.));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Walking onto the inward passage on foot is refused.
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(-118., 0., -38.5);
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
    assert!(blocked, "the Spire passage refuses a walk");
    assert!(host.state().player.position.z > -40.);
    drop(host);
    drop(entry);
    // Back in through the Memory Flux: the crossing itself saves the
    // character in the Spire with the fight open.
    let mut entry = CharacterEntry::load(&root);
    let mut host =
        Host::with_connections(holla(true), entry.gate(), promyvion.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    cp.position = flux + Vec3::new(0., 0., 1.5);
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    host.cross_world(inward, spire(), arena.clone(), camera())
        .unwrap();
    assert_eq!(host.state().player.position, Vec3::new(0., -1.2, 5.));
    drop(host);
    drop(entry);
    // That Spire save is refused by a catalog without the Spires, and
    // nothing on disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host =
        Host::with_connections(spire_with(false), entry.gate(), arena.clone(), graph(&rows));
    assert!(host.continue_character(&mut entry).is_err());
    drop(host);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // With all three Spires won and 1-3 completed (Wreaker's defeat is
    // covered in world-core), the host carries the player on to Lufaise
    // Meadows, not back to the Promyvion.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(spire(), entry.gate(), arena.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().cop_battlefields.active_index(), Some(0));
    let mut cp = host.checkpoint();
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..3 {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    assert!(progress.complete(&mut keys, &fields).unwrap());
    assert!(keys.has(KeyItem::LightOfHolla) && keys.has(KeyItem::LightOfMea));
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(wreaker), "nothing open");
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(onward));
    host.cross_world(onward, lufaise(), meadows.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        pz::LUFAISE_MEADOWS.area
    );
    assert_eq!(s.player.position, Vec3::new(-3., 24.2, -3.));
    assert_eq!(s.cop.completed(), 3);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    drop(host);
    drop(entry);
    assert_eq!(battlefield::PROMATHIA.len(), 27);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn holla_authored_admission_is_context_bound_atomic_and_preserves_legacy_continue() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-holla-admission-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let rows = [ArenaPassage::HollaToSpire, ArenaPassage::SpireToHolla]
        .map(|p| p.row())
        .join("\n");
    let routes = graph(&rows);
    let inward = routes
        .typed_edge(&ArenaPassage::HollaToSpire.row())
        .unwrap();
    let outward = routes
        .typed_edge(&ArenaPassage::SpireToHolla.row())
        .unwrap();
    assert_eq!(
        inward.arrival_hint().0,
        pz::SPIRE_ARRIVAL_SOUTH,
        "the graph row's arrival is the platform's (re747)"
    );
    let source = save::SaveStore::new(&root, pz::PROMYVIONS[0].scene);
    let target = save::SaveStore::new(&root, pz::SPIRE_OF_HOLLA.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host =
        Host::with_connections(holla(true), entry.gate(), source.clone(), routes.clone());
    entry
        .enter_with_starting_job(
            "HollaAdmission".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    assert_eq!(
        host.cop_admission_arrival(Some(inward), &spire(), target.zone),
        None,
        "no active earned mission"
    );
    let mut cp = host.checkpoint();
    while cp.cop.completed() < 2 {
        let (mut progress, mut keys) = (cp.cop, cp.key_items);
        assert!(progress
            .complete(&mut keys, &Ledger::<Promathia>::default())
            .unwrap());
        cp.cop = progress;
        cp.key_items = keys;
    }
    cp.position = cm::SPIRE_ENTRANCES[0].home + Vec3::new(0., 0., 1.5);
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    assert!(send(&mut host, Command::CloseDialogue));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    assert!(host
        .cop_admission_arrival(Some(inward), &spire(), target.zone)
        .is_some());
    assert_eq!(
        host.cop_admission_arrival(Some(outward), &spire(), target.zone),
        None
    );
    assert_eq!(
        host.cop_admission_arrival(None, &spire(), target.zone),
        None,
        "menu travel is not admission"
    );
    assert_eq!(
        host.cop_admission_arrival(Some(inward), &lufaise(), target.zone),
        None
    );
    assert_eq!(
        host.cop_admission_arrival(Some(inward), &spire_with(false), target.zone),
        None
    );
    assert_eq!(
        host.cop_admission_arrival(Some(inward), &spire(), source.zone),
        None
    );
    let zone = pz::SPIRE_OF_HOLLA;
    let foe = pz::HOLLA_SPIRE_FOES[0];
    let area = Arc::new(
        Definition::new_with_spawn(
            binding(zone),
            vec![Actor {
                id: foe.id,
                source_row: foe.row,
                name: foe.name.into(),
                home: Vec3::new(0., -1.2, 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            Vec3::new(zone.spawn.x, -1.2, zone.spawn.z),
        )
        .unwrap(),
    );
    // Both the old outer arrival and boss are supported; only the newly
    // authored admission point lacks floor. Refusal must not fall back outside.
    let collision = CollisionWorld::new([
        [[-30., -1.2, 24.], [-5., -1.2, 44.], [-5., -1.2, 24.]],
        [[-30., -1.2, 24.], [-30., -1.2, 44.], [-5., -1.2, 44.]],
        [[-2., -1.2, -2.], [2., -1.2, 2.], [2., -1.2, -2.]],
        [[-2., -1.2, -2.], [-2., -1.2, 2.], [2., -1.2, 2.]],
    ]);
    let broken = policies(
        Authority::new_area(
            collision,
            Vec2::new(zone.spawn.x, zone.spawn.z),
            zone.scene,
            area,
        )
        .unwrap(),
        true,
    );
    host.save(&source, camera()).unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    let bytes = std::fs::read(&journal).unwrap();
    let before = host.checkpoint();
    assert!(host
        .cross_world(inward, broken, target.clone(), camera())
        .is_err());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.pending_exit(), Some(inward));
    assert_eq!(std::fs::read(&journal).unwrap(), bytes);
    host.cross_world(inward, spire(), target.clone(), camera())
        .unwrap();
    assert_eq!(host.state().player.position, Vec3::new(0., -1.2, 5.));
    assert!(host
        .state()
        .collision
        .can_stand(host.state().player.position, 0.3));
    let inner = host.checkpoint();
    // Explicit legacy compatibility fixture: an already-admitted old outer
    // profile must load exactly, without a retroactive transport or a reward.
    let mut old = host.checkpoint();
    old.position = Vec3::new(-12., -1.2, 30.);
    host.restore(old).unwrap();
    host.save(&target, camera()).unwrap();
    let saved = host.checkpoint();
    let bytes = std::fs::read(&journal).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(spire(), entry.gate(), target, routes);
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.checkpoint(), saved);
    assert_eq!(host.state().player.position, Vec3::new(-12., -1.2, 30.));
    assert_eq!(std::fs::read(&journal).unwrap(), bytes);
    host.restore(inner).unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(foe.id))));
    assert!(send(&mut host, Command::Engage));
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}
