//! Fixture-only save/transaction acceptance; normal combat/claim is tested in core/viewer.
use super::*;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    area_objective::{Definition as Plan, Phase, Progress},
    authority::{Command, Request},
    collision::CollisionWorld,
    inventory::Item,
    jobs::{Career, Job},
};
fn root() -> std::path::PathBuf {
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "ffxi-area-equipment-{}-{serial}",
        std::process::id()
    ));
    std::fs::create_dir(&path).unwrap();
    path
}
fn world(zone: u64, equipment: bool, reward: u32) -> Authority {
    let area = std::sync::Arc::new(
        Definition::new(
            Binding {
                scene: zone,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            [
                (0x106e00b, Role::Hostile, glam::Vec3::new(4., 0., 0.)),
                (0x106e25a, Role::Interactable, glam::Vec3::new(-4., 0., 0.)),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (id, role, home))| Actor {
                id,
                source_row: i as u32 + 1,
                name: format!("Fixture {i}"),
                role,
                home,
                radius: 0.3,
                height: 1.8,
            })
            .collect(),
        )
        .unwrap(),
    );
    let plan = Plan::new(&area, 0x106e25a, vec![0x106e00b], 2, reward).unwrap();
    let plan = std::sync::Arc::new(if equipment {
        plan.with_equipment_reward().unwrap()
    } else {
        plan
    });
    Authority::new_area_with_objective(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        zone,
        area,
        plan,
    )
    .unwrap()
}
fn campaign_world(zone: u64) -> Authority {
    let area = std::sync::Arc::new(
        Definition::new(
            Binding {
                scene: zone,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x01064006,
                source_row: 1,
                name: "Young Wild Rabbit".into(),
                role: Role::Hostile,
                home: glam::Vec3::new(4., 0., 0.),
                radius: 0.3,
                height: 1.8,
            }],
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        zone,
        area,
    )
    .unwrap()
}
fn completed(host: &mut Host) {
    let mut cp = host.checkpoint();
    cp.position = glam::Vec3::new(-4., 0., 1.2);
    cp.career = Career::start_timed(Job::Warrior).unwrap();
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    {
        let portable_data = cp.data_mut();
        portable_data.career.award(
            135,
            world_core::job_content::rules_for(portable_data.career).unwrap(),
        )
    }
    .unwrap();
    cp.progression.wins = 2;
    assert!(cp.inventory.add(Item::OnionSword, 1));
    assert!({
        let portable_data = cp.data_mut();
        portable_data
            .inventory
            .equip(Some(Item::OnionSword), portable_data.career)
    });
    let mut record = cp.area_objective.encode();
    record[4] = Phase::Claimed as u8;
    record[6..8].copy_from_slice(&2u16.to_le_bytes());
    record[10] = Job::Warrior as u8;
    cp.area_objective = Progress::decode(&record, cp.area_identity, 2, cp.career).unwrap();
    host.restore(cp.clone()).unwrap();
}
fn request(host: &mut Host, command: Command) -> bool {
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
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.2,
        pitch: 0.35,
        distance: 6.,
    }
}
#[test]
fn fresh_campaign_monk_uses_unarmed_timing_while_legacy_starter_kit_is_preserved() {
    use world_core::campaign::Campaign;

    let root = root();
    let store = save::SaveStore::new(&root, 42);
    let mut entry = identity::CharacterEntry::load(&root);
    entry
        .enter_with_starting_job(
            "Monk".into(),
            identity::Appearance::Default,
            Some(Job::Monk),
        )
        .unwrap();
    let mut host = Host::new(campaign_world(42), entry.gate(), store);
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let state = host.state();
    assert_eq!(
        state.career,
        Career::start_campaign_encounters(Job::Monk, Campaign::SanDoria).unwrap()
    );
    assert_eq!(state.inventory.weapon, None);
    assert_eq!(state.inventory.count(Item::OnionStaff), 0);
    assert_eq!(
        world_core::campaign_timing::hands(state.career, state.inventory),
        2
    );
    assert_eq!(
        world_core::weapon_timing::cycle(state.career, state.inventory),
        400
    );
    // Historical non-campaign starter selection remains unchanged; existing
    // profiles are continued from their saved inventory and never reinitialized.
    assert_eq!(world_core::equipment::starter(Job::Monk), Item::OnionStaff);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn continue_exact_v1_extension_saves_v34_claims_once_and_preserves_disk_on_rejection() {
    let root = root();
    let store = save::SaveStore::new(&root, 42);
    let mut entry = identity::CharacterEntry::load(&root);
    let mut host = Host::new(world(42, false, 75), entry.gate(), store.clone());
    entry
        .enter_with_starting_job(
            "GearWalker".into(),
            identity::Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_shared_character(&entry).unwrap();
    // Host starting kit already contains the sword; fixture avoids an extra stack.
    let mut cp = host.checkpoint();
    cp.inventory.remove(Item::OnionSword, 1);
    cp.inventory.weapon = None;
    host.restore(cp.clone()).unwrap();
    completed(&mut host);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let mut old_snapshot = host.saved_record(&store).unwrap();
    old_snapshot.area_motion = Default::default();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    drop(host);
    drop(entry);
    // Generate a genuine pre-motion v32/Journal19 fixture, rather than a new runtime record.
    std::fs::remove_file(&path).unwrap();
    let legacy = journal::Journal::new(&profile, old_snapshot.clone())
        .unwrap()
        .first_commit();
    journal::Store::new(&root, &profile)
        .unwrap()
        .commit(None, &legacy)
        .unwrap();
    let old = std::fs::read(&path).unwrap();
    assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 19);
    let mut entry = identity::CharacterEntry::load(&root);
    let mut bad = Host::new(world(42, true, 76), entry.gate(), store.clone());
    let untouched = bad.checkpoint();
    assert!(bad.continue_character(&mut entry).is_err());
    assert_eq!(bad.checkpoint(), untouched.clone());
    assert!(!entry.view().playing);
    assert_eq!(std::fs::read(&path).unwrap(), old);
    drop(bad);
    let mut host = Host::new(world(42, true, 75), entry.gate(), store.clone());
    assert_eq!(host.continue_character(&mut entry).unwrap(), camera());
    let live = snapshot(host.state(), 42, camera());
    assert_eq!(live.area_objective.phase(), Phase::Claimed);
    assert!(live.area_objective.equipment_enabled());
    assert_eq!(live.area_objective.equipment_claimed(), None);
    assert_eq!(
        live.clone(),
        save::Snapshot::new(save::SnapshotData {
            area_motion: live.area_motion,
            area_loot: live.area_loot,
            area_shop: live.area_shop,
            wallet: live.wallet,
            area_objective: old_snapshot
                .area_objective
                .prepare(
                    host.state().area_objective_def.as_ref().unwrap(),
                    2,
                    old_snapshot.career
                )
                .unwrap(),
            ..(old_snapshot).data().clone()
        })
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        old,
        "Continue does not rewrite disk"
    );
    assert_eq!(host.saved_record(&store).unwrap(), old_snapshot);
    host.save(&store, camera()).unwrap();
    let upgraded = std::fs::read(&path).unwrap();
    assert_eq!(u32::from_le_bytes(upgraded[8..12].try_into().unwrap()), 21);
    assert_eq!(u32::from_le_bytes(upgraded[56..60].try_into().unwrap()), 34);
    assert_eq!(
        journal::Store::new(&root, entry.view().profile.as_ref().unwrap())
            .unwrap()
            .load()
            .unwrap()
            .unwrap()
            .active(),
        live.clone()
    );
    assert!(request(&mut host, Command::Interact));
    assert!(request(
        &mut host,
        Command::ClaimAreaEquipment(Item::BronzeSword)
    ));
    assert!(!request(
        &mut host,
        Command::ClaimAreaEquipment(Item::BronzeSword)
    ));
    assert!(request(&mut host, Command::CloseDialogue));
    assert!(request(
        &mut host,
        Command::EquipWeapon(Some(Item::BronzeSword))
    ));
    host.save(&store, camera()).unwrap();
    let earned = host.checkpoint();
    let bytes = std::fs::read(&path).unwrap();
    drop(host);
    drop(entry);
    let mut entry = identity::CharacterEntry::load(&root);
    let mut host = Host::new(world(42, true, 75), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.checkpoint(), earned.clone());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(request(&mut host, Command::Interact));
    assert!(!request(
        &mut host,
        Command::ClaimAreaEquipment(Item::BronzeSword)
    ));
    assert_eq!(host.checkpoint(), earned.clone());
    let saved = host.saved_record(&store).unwrap();
    let encoded = saved.encode();
    assert_eq!(save::Snapshot::decode(&encoded).unwrap(), saved);
    let mut downgrade = encoded;
    downgrade[8..12].copy_from_slice(&32u32.to_le_bytes());
    let end = downgrade.len() - 8;
    let check = save::fingerprint(&downgrade[..end]);
    downgrade[end..].copy_from_slice(&check.to_le_bytes());
    assert!(save::Snapshot::decode(&downgrade).is_err());
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn visited_destination_extension_is_checked_before_atomic_travel() {
    let root = root();
    let a = save::SaveStore::new(&root, 42);
    let b = save::SaveStore::new(&root, 43);
    let mut entry = identity::CharacterEntry::load(&root);
    let mut host = Host::new(world(42, false, 75), entry.gate(), a.clone());
    entry
        .enter_with_starting_job(
            "Traveller".into(),
            identity::Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_shared_character(&entry).unwrap();
    host.save(&a, camera()).unwrap();
    host.travel(world(43, false, 75), b.clone(), camera())
        .unwrap();
    host.travel(world(42, false, 75), a.clone(), camera())
        .unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let before = std::fs::read(&path).unwrap();
    let cp = host.checkpoint();
    assert!(host
        .travel(world(43, true, 76), b.clone(), camera())
        .is_err());
    assert_eq!(host.checkpoint(), cp.clone());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    host.travel(world(43, true, 75), b.clone(), camera())
        .unwrap();
    assert!(host.state().area_objective.equipment_enabled());
    assert_eq!(host.state().career, cp.career);
    assert_eq!(host.state().inventory, cp.inventory);
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 21);
    let journal = journal::Store::new(&root, entry.view().profile.as_ref().unwrap())
        .unwrap()
        .load()
        .unwrap()
        .unwrap();
    assert_eq!(journal.world_count(), 2);
    assert_eq!(journal.active().area_objective.phase(), Phase::Available);
    assert!(host.travel(world(42, true, 75), a, camera()).is_ok());
    std::fs::remove_dir_all(root).unwrap();
}
