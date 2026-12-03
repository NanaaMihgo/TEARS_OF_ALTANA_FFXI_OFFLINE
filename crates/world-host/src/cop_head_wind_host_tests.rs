//! Host-level Head Wind (Chains of Promathia 5-3, Ulmia's path) records
//! saved while Shikaree Z's Wyvern and Shikaree X's Rabbit were opponents
//! that had to fall, before they became their masters' called pets
//! (`world_core::monster_pets`). A save on disk (written in a new, empty
//! folder of the test's own) with Head Wind open, its three Shikaree down
//! and both pets standing, Continues exactly and is won at its first tick;
//! one with Shikaree Z and her Wyvern down Continues open, its other two
//! Shikaree to fall.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::Authority,
    battlefield::{Ledger, Outcome},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    mission_line::{self as ml, Promathia},
    promathia_zones as pz,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
/// Boneyard Gully's floor (flat, y=0) with the Dark Miasma and Head Wind's
/// five opponents at their homes.
fn boneyard() -> Authority {
    let z = pz::BONEYARD_GULLY;
    let entrance = cm::HEAD_WIND_ENTRANCE;
    let actors = std::iter::once(Actor {
        id: entrance.id,
        source_row: entrance.row,
        name: entrance.name.into(),
        home: entrance.home.with_y(0.),
        radius: 0.3,
        height: 1.8,
        role: Role::Interactable,
    })
    .chain(pz::HEAD_WIND_FOES.iter().map(|f| Actor {
        id: f.id,
        source_row: f.row,
        name: f.name.into(),
        home: f.home.with_y(0.),
        radius: 0.3,
        height: 1.8,
        role: Role::Hostile,
    }))
    .collect();
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let spawn = Vec3::new(-37., 0., -40.);
    let area = Arc::new(Definition::new_with_spawn(binding, actors, spawn).unwrap());
    let (x, zs) = ([-60., 20.], [-80., 0.]);
    let floor = CollisionWorld::new([
        [[x[0], 0., zs[0]], [x[1], 0., zs[1]], [x[1], 0., zs[0]]],
        [[x[0], 0., zs[0]], [x[0], 0., zs[1]], [x[1], 0., zs[1]]],
    ]);
    Authority::new_area(floor, Vec2::new(spawn.x, spawn.z), z.scene, area)
        .unwrap()
        .with_zilart_content(true)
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
        .with_cop_louverance(true)
        .unwrap()
        .with_cop_three_paths(true)
        .unwrap()
}
fn graph() -> Arc<connections::Graph> {
    Arc::new(connections::Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap())
}
/// A new, empty folder of this test's own.
fn root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-head-wind-{tag}-{}-{}-{}",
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

/// A save written as the engine wrote it before Head Wind's pets were
/// called: 5-3 current with Yoran-Oran's word, every earlier battlefield
/// won, Head Wind open with defeat bits `mask` (bit 0 Shikaree Z, 1 Y, 2 X,
/// 3 Shikaree Z's Wyvern, 4 Shikaree X's Rabbit) in the BCF2 record.
fn old_save(root: &std::path::Path, name: &str, mask: u8) -> world_core::authority::Checkpoint {
    let store = save::SaveStore::new(root, pz::BONEYARD_GULLY.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(boneyard(), entry.gate(), store.clone(), graph());
    entry
        .enter_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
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
        .mark(ml::ULMIA_HINAREE | ml::ULMIA_CHASALVIGE | ml::ULMIA_YORAN)
        .unwrap());
    assert!(fields.enter(cm::HEAD_WIND_BATTLEFIELD));
    let mut bytes = fields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF2");
    bytes[13] = mask;
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    cp.position = Vec3::new(-20., 0., -44.);
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let saved = host.checkpoint();
    assert_eq!(saved.cop_battlefields.encode().unwrap()[13], mask);
    assert_eq!(
        saved.cop_battlefields.active_index(),
        Some(cm::HEAD_WIND_BATTLEFIELD)
    );
    saved
}

/// A Continue of the save in `root` (the entry kept: its gate holds the
/// character in play).
fn continued(root: &std::path::Path) -> (Host, CharacterEntry) {
    let store = save::SaveStore::new(root, pz::BONEYARD_GULLY.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(boneyard(), entry.gate(), store, graph());
    host.continue_character(&mut entry).unwrap();
    (host, entry)
}

#[test]
fn an_old_head_wind_save_with_its_shikaree_down_is_won_at_its_first_tick() {
    let root = root("settled");
    let saved = old_save(&root, "WindWalker", 0b00111);
    let foes = pz::HEAD_WIND_FOES.map(|f| f.id);
    // It Continues exactly, twice.
    for _ in 0..2 {
        let (host, _entry) = continued(&root);
        assert_eq!(host.checkpoint(), saved);
        assert!(host.state().cop_battlefields.settled());
    }
    // At its first tick the battlefield is won, as the last Shikaree's
    // fall wins it now; 5-3 waits for its paths (Flames for the Dead next).
    let (mut host, entry) = continued(&root);
    let t0 = host.state().clock.ticks();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().clock.ticks(), t0 + 1);
    let s = host.state();
    assert!(s.cop_battlefields.won(cm::HEAD_WIND_BATTLEFIELD));
    assert_eq!(s.cop_battlefields.active(), None);
    assert_eq!(s.cop.completed(), ml::THREE_PATHS);
    assert!(!s.cop.has(ml::ULMIA_PATH));
    for id in foes {
        assert!(!s.npc_visible(id), "{id:#010x}");
    }
    // The won record saves and Continues exactly.
    let store = save::SaveStore::new(&root, pz::BONEYARD_GULLY.scene);
    host.save(&store, camera()).unwrap();
    let won = host.checkpoint();
    drop(host);
    drop(entry);
    assert_eq!(continued(&root).0.checkpoint(), won);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_old_head_wind_save_with_a_pets_defeat_continues_open() {
    let root = root("partial");
    // Shikaree Z and her Wyvern down.
    let saved = old_save(&root, "GullyWalker", 0b01001);
    let foes = pz::HEAD_WIND_FOES.map(|f| f.id);
    let (mut host, entry) = continued(&root);
    assert_eq!(host.checkpoint(), saved);
    host.advance(1. / 60. + 1e-4).unwrap();
    let s = host.state();
    assert_eq!(
        s.cop_battlefields.active_index(),
        Some(cm::HEAD_WIND_BATTLEFIELD)
    );
    assert!(!s.cop_battlefields.settled());
    // Shikaree Y and X stand; Z and both pets do not (a pet shows only
    // once its master calls it).
    assert!(s.npc_visible(foes[1]) && s.npc_visible(foes[2]));
    for id in [foes[0], foes[3], foes[4]] {
        assert!(!s.npc_visible(id), "{id:#010x}");
    }
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}
