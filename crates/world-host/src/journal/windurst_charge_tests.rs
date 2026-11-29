//! Durable orb history tests use authored progress fixtures, not earned gameplay.
use super::*;
use crate::{
    mixed_native_record_tests::Temporary,
    presentation::{Capsule, SavedBundle},
};
use world_core::{
    key_items::KeyItem,
    other_nations::{Nation, State as Nations},
    windurst_charge::{Action, Phase},
};

fn progress(stage: u8) -> Nations {
    let mut n = Nations::default();
    n.adopt(Nation::Windurst).unwrap();
    assert!(n.accept(Nation::Windurst));
    for _ in 0..stage {
        n.perform_step(Nation::Windurst).unwrap();
    }
    n
}
fn legacy(experiment: bool) -> Snapshot {
    let mut s = crate::save::tests::sample();
    s.other_nations = progress(4);
    if experiment {
        let mut n = progress(1);
        let mut keys = Default::default();
        let mut exp = world_core::windurst_experiment::State::default();
        assert!(exp.adopt(n));
        assert!(exp.begin_search(n, 2));
        exp.examine(&mut n, &mut keys, 2).unwrap();
        assert!(exp.report(&mut n, &mut keys).unwrap());
        s.windurst_experiment = exp;
    }
    s.validate().unwrap();
    s
}
fn adopted(experiment: bool) -> Snapshot {
    let mut s = legacy(experiment);
    let n = s.other_nations;
    let keys = s.key_items;
    assert!(s.windurst_charge.adopt(n, true, &keys));
    s.validate().unwrap();
    s
}
fn briefing(s: &mut Snapshot) {
    s.other_nations.perform_step(Nation::Windurst).unwrap();
    s.key_items.grant(KeyItem::DarkManaOrbs);
    let n = s.other_nations;
    let d = s.data_mut();
    assert!(d
        .windurst_charge
        .briefed_items(n, &mut d.key_items)
        .unwrap());
    s.validate().unwrap();
}
fn apply(s: &mut Snapshot, action: Action) {
    let d = s.data_mut();
    assert!(d.windurst_charge.apply(&mut d.key_items, action).unwrap());
    if d.windurst_charge.phase() == Phase::Collected || matches!(action, Action::Report) {
        d.other_nations.perform_step(Nation::Windurst).unwrap();
    }
    s.validate().unwrap();
}
fn sign(mut bytes: Vec<u8>) -> Vec<u8> {
    let end = bytes.len() - 8;
    let sum = fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
    bytes
}

#[test]
fn windurst_charge_save152_journal134_are_conditional_and_keep_legacy_bytes() {
    let profile = Profile::new("OrbVersions".into()).unwrap();
    for experiment in [false, true] {
        let previous = legacy(experiment);
        let old = previous.encode();
        assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
        let old_j = Journal::new(&profile, previous.clone())
            .unwrap()
            .encode()
            .unwrap();
        assert_eq!(Journal::decode(&old_j).unwrap().encode().unwrap(), old_j);
        let s = adopted(experiment);
        let bytes = s.encode();
        assert_eq!(&bytes[8..12], &152u32.to_le_bytes());
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s);
        if experiment {
            assert_eq!(&old[8..12], &151u32.to_le_bytes());
            assert_eq!(
                bytes.len(),
                old.len() + world_core::windurst_charge::RECORD_SIZE
            );
            let at = old.len() - 12;
            assert_eq!(&bytes[12..at], &old[12..at]);
            assert_eq!(&bytes[at..at + 4], b"WHC1");
        }
        assert!(std::panic::catch_unwind(|| s.encode_extended(144)).is_err());
        let j = Journal::new(&profile, s.clone()).unwrap();
        let encoded = j.encode().unwrap();
        assert_eq!(&encoded[8..12], &134u32.to_le_bytes());
        assert_eq!(Journal::decode(&encoded).unwrap(), j);
        assert!(j.checkpoint(previous.clone()).is_err());
        for version in [147u32, 149, 151] {
            let mut down = bytes.clone();
            down[8..12].copy_from_slice(&version.to_le_bytes());
            assert!(Snapshot::decode(&sign(down)).is_err());
        }
        let mut down = encoded;
        down[8..12].copy_from_slice(&133u32.to_le_bytes());
        assert!(Journal::decode(&sign(down)).is_err());
        let mut fake = old_j;
        fake[8..12].copy_from_slice(&134u32.to_le_bytes());
        assert!(Journal::decode(&sign(fake)).is_err());
        let mut unused = s;
        unused.windurst_charge = Default::default();
        assert_eq!(unused.encode(), old);
    }
}

#[test]
fn windurst_charge_every_orb_phase_survives_disk_and_journal_roundtrip() {
    let root = Temporary::new();
    let profile = Profile::new("OrbPhases".into()).unwrap();
    let mut saved = adopted(true);
    let save = SaveStore::new(&root.0, saved.zone);
    let disk = Store::new(&root.0, &profile).unwrap();
    let mut journal = Journal::new(&profile, saved.clone()).unwrap();
    disk.commit(None, &journal).unwrap();
    let mut checkpoints = vec![saved.clone()];
    briefing(&mut saved);
    checkpoints.push(saved.clone());
    apply(&mut saved, Action::GrantAccess);
    checkpoints.push(saved.clone());
    // Depositing before opening the back room is valid; the charge needs both.
    for i in [2, 5, 1, 3, 0, 4] {
        apply(&mut saved, Action::Deposit(i));
        checkpoints.push(saved.clone());
    }
    apply(&mut saved, Action::OpenLab);
    checkpoints.push(saved.clone());
    apply(&mut saved, Action::Charge);
    checkpoints.push(saved.clone());
    for i in [4, 0, 2, 1, 5, 3] {
        apply(&mut saved, Action::Retrieve(i));
        checkpoints.push(saved.clone());
    }
    apply(&mut saved, Action::Report);
    checkpoints.push(saved.clone());
    for (i, checkpoint) in checkpoints.into_iter().enumerate() {
        save.write(checkpoint.clone()).unwrap();
        let cold = save.read().unwrap();
        assert_eq!(cold, checkpoint, "disk phase {i}");
        let next = journal.checkpoint(cold).unwrap();
        disk.commit(Some(journal.revision()), &next).unwrap();
        journal = disk.load().unwrap().unwrap();
        assert_eq!(journal, next, "journal phase {i}");
    }
    assert_eq!(journal.active(), saved);
    assert_eq!(saved.other_nations.progress(Nation::Windurst).stage(), 7);
    assert!(!saved.key_items.used());
}

#[test]
fn windurst_charge_rejects_rechecksummed_malformed_record_keys_and_stage() {
    let mut s = adopted(false);
    briefing(&mut s);
    apply(&mut s, Action::GrantAccess);
    apply(&mut s, Action::Deposit(3));
    let bytes = s.encode();
    let at = bytes.len() - 12 - world_core::windurst_charge::RECORD_SIZE;
    for offset in [0, 4, 8, 9, 10, 11, 12, 16, 23] {
        let mut bad = bytes.clone();
        bad[at + offset] ^= 0x80;
        assert!(Snapshot::decode(&sign(bad)).is_err(), "offset {offset}");
    }
    let mut orphan = bytes.clone();
    orphan[at..at + world_core::windurst_charge::RECORD_SIZE].fill(0);
    assert!(Snapshot::decode(&sign(orphan)).is_err());
    for length in [0, 8, 12, at, at + 12, bytes.len() - 1] {
        assert!(Snapshot::decode(&bytes[..length]).is_err());
    }
    let mut bad = s.clone();
    bad.key_items.grant(KeyItem::DarkManaOrbFourth);
    assert!(bad.validate().is_err());
    assert!(bad.encode_mixed_save().is_err());
    bad = s.clone();
    bad.key_items.grant(KeyItem::DarkManaOrbs);
    assert!(bad.encode_mixed_save().is_err());
    bad = s.clone();
    bad.other_nations.perform_step(Nation::Windurst).unwrap();
    assert!(bad.encode_mixed_save().is_err());
    bad = s;
    bad.windurst_charge = Default::default();
    assert!(bad.encode_mixed_save().is_err());
}

#[test]
fn windurst_charge_travel_to_old_visited_world_carries_current_progress() {
    let profile = Profile::new("OrbTravel".into()).unwrap();
    let source = legacy(true);
    let mut destination = source.clone();
    destination.zone += 1;
    let first = Journal::new(&profile, source.clone()).unwrap();
    let arrival = first.arrive(source.clone(), destination).unwrap();
    let visited = first.travel(source.clone(), arrival).unwrap();
    let old = visited.active();
    let mut saved = old.clone();
    let n = saved.other_nations;
    let keys = saved.key_items;
    assert!(saved.windurst_charge.adopt(n, true, &keys));
    briefing(&mut saved);
    apply(&mut saved, Action::GrantAccess);
    apply(&mut saved, Action::Deposit(4));
    let current = visited.checkpoint(saved.clone()).unwrap();
    assert!(!current.record(source.zone).unwrap().windurst_charge.used());
    assert!(current.checkpoint(old.clone()).is_err());
    assert!(current.arrive(old, source.clone()).is_err());
    let incoming = current.arrive(saved.clone(), source).unwrap();
    assert_eq!(incoming.windurst_charge, saved.windurst_charge);
    assert_eq!(incoming.key_items, saved.key_items);
    let mut forged = incoming.clone();
    // A different individually-valid deposit history must not replace the
    // outgoing character during a travel commit.
    let d = forged.data_mut();
    assert!(d
        .windurst_charge
        .apply(&mut d.key_items, Action::Deposit(1))
        .unwrap());
    forged.validate().unwrap();
    assert!(current.travel(saved.clone(), forged).is_err());
    let traveled = current.travel(saved, incoming).unwrap();
    assert_eq!(
        Journal::decode(&traveled.encode().unwrap()).unwrap(),
        traveled
    );
}

#[test]
fn windurst_charge_wrapped_save_journal_capsules_stay_bound_to_exact_progress() {
    let mut s = adopted(true);
    briefing(&mut s);
    let bundle = SavedBundle {
        gameplay: s.clone(),
        presentation: Some(Capsule::new(&s, 0, vec![4, 3, 2]).unwrap()),
    };
    let bytes = bundle.encode().unwrap();
    assert_eq!(&bytes[8..12], &150u32.to_le_bytes());
    let (inner, _) =
        crate::presentation::unwrap(&bytes, b"FFXISAVE", 150, crate::save::MIXED_SAVE_MAX).unwrap();
    assert_eq!(&inner[8..12], &152u32.to_le_bytes());
    assert_eq!(SavedBundle::decode(&bytes).unwrap(), bundle);
    let mut stale = bundle;
    apply(&mut stale.gameplay, Action::GrantAccess);
    assert!(stale.encode().is_err());
    let profile = Profile::new("OrbCapsule".into()).unwrap();
    let j = Journal::new(&profile, s)
        .unwrap()
        .with_presentation(vec![5, 6])
        .unwrap();
    let bytes = j.encode().unwrap();
    let (inner, _) =
        crate::presentation::unwrap(&bytes, b"FFXIJRNL", 132, MIXED_MAX_BYTES).unwrap();
    assert_eq!(&inner[8..12], &134u32.to_le_bytes());
    assert_eq!(Journal::decode(&bytes).unwrap(), j);
}

#[test]
fn windurst_charge_restart_captured_history_and_concurrent_writes_preserve_disk() {
    let root = Temporary::new();
    let profile = Profile::new("OrbRestart".into()).unwrap();
    let saved = adopted(false);
    let j = Journal::new(&profile, saved.clone()).unwrap();
    let disk = Store::new(&root.0, &profile).unwrap();
    disk.commit(None, &j).unwrap();
    let before = fs::read(disk.path()).unwrap();
    let save = SaveStore::new(&root.0, saved.zone);
    assert!(crate::character::Character::fresh(&save, &profile, true, false).is_err());
    assert_eq!(fs::read(disk.path()).unwrap(), before);
    let mut fresh = crate::character::Character::fresh(&save, &profile, true, true).unwrap();
    assert_eq!(fs::read(disk.path()).unwrap(), before);
    let mut advanced = saved;
    briefing(&mut advanced);
    let newer = j.checkpoint(advanced).unwrap();
    disk.commit(Some(j.revision()), &newer).unwrap();
    let bytes = fs::read(disk.path()).unwrap();
    assert!(fresh.save(legacy(false)).is_err());
    assert!(disk.commit(Some(j.revision()), &newer).is_err());
    assert_eq!(fs::read(disk.path()).unwrap(), bytes);
    assert_eq!(disk.load().unwrap().unwrap(), newer);
}

#[test]
fn windurst_charge_disk_commit_rejects_reconstructed_journal_erasing_used_history() {
    let root = Temporary::new();
    let profile = Profile::new("OrbNoErase".into()).unwrap();
    let j = Journal::new(&profile, adopted(false)).unwrap();
    let disk = Store::new(&root.0, &profile).unwrap();
    disk.commit(None, &j).unwrap();
    let bytes = fs::read(disk.path()).unwrap();
    let backup = disk.path().with_extension("orb-backup");
    fs::write(&backup, &bytes).unwrap();
    let mut replacement = Journal::new(&profile, legacy(false)).unwrap();
    replacement.revision = j.revision() + 1;
    replacement.validate().unwrap();
    assert!(disk.commit(Some(j.revision()), &replacement).is_err());
    assert_eq!(fs::read(disk.path()).unwrap(), bytes);
    assert_eq!(fs::read(backup).unwrap(), bytes);
}

#[test]
fn windurst_charge_used_masks_cannot_regress_in_commits_or_active_world_selection() {
    let root = Temporary::new();
    let profile = Profile::new("OrbMasks".into()).unwrap();
    let mut first = adopted(false);
    briefing(&mut first);
    apply(&mut first, Action::GrantAccess);
    apply(&mut first, Action::Deposit(1));
    let earlier = first.clone();
    apply(&mut first, Action::Deposit(4));
    let journal = Journal::new(&profile, first.clone()).unwrap();
    assert!(journal.checkpoint(earlier.clone()).is_err());
    let disk = Store::new(&root.0, &profile).unwrap();
    disk.commit(None, &journal).unwrap();
    let bytes = fs::read(disk.path()).unwrap();
    let mut candidate = Journal::new(&profile, earlier.clone()).unwrap();
    candidate.revision = journal.revision() + 1;
    assert!(disk.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(fs::read(disk.path()).unwrap(), bytes);
    // Both records are valid individually; an old active selector still must
    // not restore a key already deposited in a later visited-world record.
    let mut bad = journal;
    let mut cached = first;
    cached.zone += 1;
    bad.records = vec![earlier, cached];
    assert!(bad.validate().is_err());
    assert!(bad.encode().is_err());
}

#[test]
fn windurst_charge_real_host_continue_travel_and_cold_restore_retain_capability_and_record() {
    use crate::{
        connections::{windurst_charge::ROWS, Graph},
        identity::CharacterEntry,
        Host,
    };
    use std::sync::Arc;
    use world_core::{
        area::{Binding, Definition},
        authority::Authority,
        collision::CollisionWorld,
        windurst_charge::{EAST_SCENE, OUTER_SCENE},
    };
    let areas: Vec<_> = [
        (EAST_SCENE, 116),
        (OUTER_SCENE, 194),
        (world_core::windurst_charge::WOODS_SCENE, 241),
    ]
    .into_iter()
    .map(|(scene, ordinal)| {
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap()
    })
    .collect();
    let tile = |p: [f32; 3], r: f32| {
        let [x, y, z] = p;
        [
            [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
            [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
        ]
    };
    let authority = |index: usize| {
        let triangles = tile([0.; 3], 20.)
            .into_iter()
            .chain(tile(world_core::windurst_charge::PORE_HOME, 3.))
            .chain(
                world_core::windurst_charge::HOMES
                    .into_iter()
                    .flat_map(|(_, p)| tile(p, 3.)),
            );
        Authority::new_area(
            CollisionWorld::new(triangles),
            glam::Vec2::ZERO,
            areas[index].binding().scene,
            Arc::new(areas[index].clone()),
        )
        .unwrap()
    };
    let graph = Arc::new(
        Graph::parse(format!("FFXI_CONNECTIONS_V1\n{}\n", ROWS.join("\n")).as_bytes())
            .unwrap()
            .with_windurst_charge_catalog(&areas)
            .unwrap(),
    );
    let root = Temporary::new();
    let mut entry = CharacterEntry::load(&root.0);
    entry.create("OrbHost".into()).unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let camera = crate::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let mut saved = crate::snapshot(authority(0).state(), EAST_SCENE, camera);
    saved.other_nations = progress(4);
    let n = saved.other_nations;
    let keys = saved.key_items;
    assert!(saved.windurst_charge.adopt(n, true, &keys));
    briefing(&mut saved);
    apply(&mut saved, Action::GrantAccess);
    apply(&mut saved, Action::Deposit(3));
    let journal = Journal::new(&profile, saved.clone())
        .unwrap()
        .with_presentation(vec![2, 5, 8])
        .unwrap();
    let disk = Store::new(&root.0, &profile).unwrap();
    disk.commit(None, &journal).unwrap();
    let bytes = fs::read(disk.path()).unwrap();
    let store = SaveStore::new(&root.0, EAST_SCENE);
    let mut unsupported = Host::new(authority(0), entry.gate(), store.clone());
    let before = unsupported.checkpoint();
    assert!(unsupported.initial_content_preflight(&profile).is_err());
    assert!(unsupported.continue_character(&mut entry).is_err());
    assert!(!entry.view().playing);
    assert_eq!(unsupported.checkpoint(), before);
    assert_eq!(fs::read(disk.path()).unwrap(), bytes);
    let mut host = Host::with_connections(authority(0), entry.gate(), store.clone(), graph.clone());
    assert_eq!(host.continue_character(&mut entry).unwrap(), camera);
    assert_eq!(host.checkpoint(), crate::checkpoint_ref(&saved));
    assert_eq!(
        host.state().windurst_charge_capability,
        graph.windurst_charge_capability().unwrap()
    );
    // Trusted host travel on a flat diagnostic fixture; this tests persistence
    // and destination admission, not the physical owned doorway/movement route.
    let outer_store = SaveStore::new(&root.0, OUTER_SCENE);
    host.travel(authority(1), outer_store.clone(), camera)
        .unwrap();
    assert_eq!(host.state().windurst_charge, saved.windurst_charge);
    assert_eq!(host.state().key_items, saved.key_items);
    assert_eq!(
        host.state().windurst_charge_capability,
        graph.windurst_charge_capability().unwrap()
    );
    let expected = host.checkpoint();
    let mut cold_entry = CharacterEntry::load(&root.0);
    let mut cold = Host::with_connections(authority(1), cold_entry.gate(), outer_store, graph);
    cold.continue_character(&mut cold_entry).unwrap();
    assert_eq!(cold.checkpoint(), expected);
    cold.travel(authority(0), store, camera).unwrap();
    assert_eq!(cold.state().windurst_charge, saved.windurst_charge);
    assert_eq!(cold.state().key_items, saved.key_items);
    assert_eq!(
        cold.state()
            .other_nations
            .progress(Nation::Windurst)
            .stage(),
        5
    );
}

#[test]
fn windurst_charge_legacy_in_progress_and_completed_orb_saves_keep_exact_bytes() {
    let profile = Profile::new("LegacyOrbs".into()).unwrap();
    for (stage, item) in [
        (5, Some(KeyItem::DarkManaOrbs)),
        (6, Some(KeyItem::GlowingManaOrbs)),
        (7, None),
    ] {
        for experiment in [false, true] {
            let mut old = legacy(experiment);
            old.other_nations = progress(stage);
            if let Some(item) = item {
                old.key_items.grant(item);
            }
            old.validate().unwrap();
            let bytes = old.encode();
            let cold = Snapshot::decode(&bytes).unwrap();
            assert_eq!(cold, old);
            assert_eq!(cold.encode(), bytes);
            assert!(!cold.windurst_charge.used());
            let journal = Journal::new(&profile, cold).unwrap();
            let bytes = journal.encode().unwrap();
            assert_eq!(Journal::decode(&bytes).unwrap().encode().unwrap(), bytes);
        }
    }
}
