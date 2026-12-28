//! re876: crafting through the host's save: the main file and the older
//! sidecars hold none of it (what v121-v126 read is unchanged), `.crafts`
//! keeps it, Continue gives it back, a stale sidecar still applies its one
//! shared value and a damaged one is ignored.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    campaign::Campaign,
    collision::CollisionWorld,
    crafting::{Craft, Record},
    jobs::Job,
    warp_network as wn,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn northern_sandoria() -> Authority {
    town(231)
}
fn southern_sandoria() -> Authority {
    town(230)
}
fn town(zone: u16) -> Authority {
    let scene = wn::scene(zone).unwrap();
    let floor = CollisionWorld::new([
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ]);
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 86235 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            Vec3::new(1., 0., 1.),
        )
        .unwrap(),
    );
    Authority::new_area(floor, Vec2::ZERO, scene, definition).unwrap()
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-re876-{tag}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    fs::create_dir(&root).unwrap();
    root
}
/// `RE876_CRAFTS_FIXTURE`: a copy of the save folder (for the v121-v126
/// tools' read-only proof).
fn keep_fixture(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE876_CRAFTS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

#[test]
fn crafting_rides_beside_the_save_and_older_readers_see_the_same_bytes() {
    let root = temp_root("crafts");
    let store = save::SaveStore::new(&root, wn::scene(231).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // The save without crafting: what older builds write and read.
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let plain = fs::read(&path).unwrap();
    assert!(!crate::crafts::path(&path).exists());
    let extras_before = fs::read(crate::extras::path(&path)).ok();
    // Smithing 110.0 (Expert), Cooking above 100 is impossible within the
    // limit, so Cooking 70.0 and a satchel of logs.
    let mut crafts = Record::default()
        .with(Craft::Smithing, 1100, 10)
        .with(Craft::Cooking, 700, 7)
        .with(Craft::Fishing, 31, 0);
    assert!(crafts.satchel.add(688, 40));
    let mut cp = host.checkpoint();
    cp.crafts = crafts;
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let bytes = fs::read(&path).unwrap();
    // The main file holds no crafting: every record decodes with none.
    let journal = crate::journal::Journal::decode(&bytes).unwrap();
    for s in journal.snapshots() {
        assert!(s.crafts.is_default());
    }
    // Same length as without crafting (no field grew), and the older
    // sidecars are as they were (none appears for crafting).
    assert_eq!(bytes.len(), plain.len());
    let extras_now = fs::read(crate::extras::path(&path)).ok();
    assert_eq!(extras_now.is_some(), extras_before.is_some());
    // `.crafts` keeps it.
    let (exact, kept) =
        crate::crafts::decode(&fs::read(crate::crafts::path(&path)).unwrap(), &bytes).unwrap();
    assert!(exact);
    assert!(!kept.is_empty() && kept.iter().all(|(_, c)| *c == crafts));
    keep_fixture(&root);
    drop(host);
    drop(entry);
    // Continue: back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().crafts, crafts);
    assert_eq!(host.state().crafts.skill(Craft::Smithing), 1100);
    drop(host);
    drop(entry);
    // An older build rewrote the main file (another fingerprint): the one
    // shared value still applies.
    let mut stale = fs::read(crate::crafts::path(&path)).unwrap();
    stale[20] ^= 1;
    let n = stale.len();
    let check = save::fingerprint(&stale[..n - 8]);
    stale[n - 8..].copy_from_slice(&check.to_le_bytes());
    fs::write(crate::crafts::path(&path), &stale).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().crafts, crafts);
    drop(host);
    drop(entry);
    // A damaged sidecar: ignored, no crafting, loading still works.
    let mut bad = fs::read(crate::crafts::path(&path)).unwrap();
    bad[40] ^= 0x55;
    fs::write(crate::crafts::path(&path), &bad).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert!(host.state().crafts.is_default());
    // Saving without crafting removes the sidecar.
    host.save(&store, camera()).unwrap();
    assert!(!crate::crafts::path(&path).exists());
    let _ = fs::remove_dir_all(&root);
}

/// rc15 testers' report ("Invalid saved health/rest phase."): a character
/// whose meal holds its HP above the main record's own maximum saves, saves
/// again and continues; and a journal the older writer left with that HP in
/// it still opens, at the lower maximum.
#[test]
fn a_meals_raised_hp_never_makes_the_journal_unreadable() {
    let root = temp_root("raised-hp");
    let store = save::SaveStore::new(&root, wn::scene(231).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let own = host.state().resource_caps().hp;
    let mut cp = host.checkpoint();
    // The Rice Ball's HP +10.
    cp.meal = world_core::meals::Meal::eat(world_core::meals::food(4405).unwrap());
    cp.health.hp = own + 10;
    host.restore(cp).unwrap();
    assert_eq!(host.state().resource_caps().hp, own + 10);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let journal = crate::journal::Journal::decode(&fs::read(&path).unwrap()).unwrap();
    assert!(journal.snapshots().all(|s| s.health.hp <= own));
    // The next save reads this one first.
    host.save(&store, camera()).unwrap();
    assert_eq!(host.state().health.hp, own + 10, "the live HP is kept");
    // What the older writer left on disk.
    let broken = crate::journal::unclamped(|| {
        let mut raised = journal.clone();
        for s in raised.snapshots_mut() {
            let d = s.data_mut();
            d.meal = world_core::meals::Meal::eat(world_core::meals::food(4405).unwrap());
            d.health.hp = own + 10;
        }
        raised.encode_for_test()
    })
    .unwrap();
    let opened = crate::journal::Journal::decode(&broken).unwrap();
    assert!(opened.snapshots().all(|s| s.health.hp == own));
    drop(host);
    drop(entry);
    fs::write(&path, &broken).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert!(host.state().health.hp > 0);
    host.save(&store, camera()).unwrap();
    crate::journal::Journal::decode(&fs::read(&path).unwrap()).unwrap();
    fs::remove_dir_all(&root).unwrap();
}

/// rc21 testers' report ("Northern materials require their versioned loot
/// policy"): materials from a source the area's own loot table does not know
/// (a casket, a quest, a newer drop) neither stop the save nor the next area,
/// and come back on Continue.
#[test]
fn materials_from_any_source_save_and_change_area() {
    use world_core::inventory::Item;
    for item in [
        Item::BlackTigerFang,
        Item::TigerHide,
        Item::YagudoFeather,
        Item::RockSalt,
        Item::RabbitHide,
        Item::BatFang,
        Item::LizardSkin,
    ] {
        let root = temp_root("materials");
        let store = save::SaveStore::new(&root, wn::scene(231).unwrap());
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(northern_sandoria(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        world_core::debug_grants::enable();
        let grant = world_core::debug_grants::Grant::Item {
            id: item as u32 as u16,
            count: 1,
        };
        let request = world_core::authority::Request {
            sequence: host.next_sequence(),
            command: world_core::authority::Command::DebugGrant(grant),
        };
        assert!(
            host.receive(&request.encode().unwrap()).unwrap(),
            "{item:?}"
        );
        assert_eq!(host.state().inventory.count(item), 1, "{item:?}");
        host.save(&store, camera())
            .unwrap_or_else(|e| panic!("{item:?}: {e}"));
        let next = save::SaveStore::new(&root, wn::scene(230).unwrap());
        host.travel(southern_sandoria(), next.clone(), camera())
            .unwrap_or_else(|e| panic!("{item:?}: {e}"));
        assert_eq!(host.state().inventory.count(item), 1, "{item:?}");
        host.save(&next, camera()).unwrap();
        let checkpoint = host.checkpoint();
        host.restore(checkpoint).unwrap();
        drop(host);
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(southern_sandoria(), entry.gate(), next.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().inventory.count(item), 1, "{item:?}");
        drop(host);
        fs::remove_dir_all(&root).unwrap();
    }
}
