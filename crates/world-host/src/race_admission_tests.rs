//! Independent C1 acceptance checks through the existing profile, Store and host APIs.
//! No additional presentation identity is admitted by these fixtures.
use crate::{identity::Profile, journal, save, Host};
use std::{fs, path::PathBuf, sync::Arc};
use world_core::{
    appearance::Appearance,
    area::{Binding, Definition},
    attributes::Race,
    authority::Authority,
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::Item,
    jobs::{Career, Job},
    race_attributes::Context,
};

struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ffxi-race-admission-{}-{serial}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn files(&self) -> Vec<(std::ffi::OsString, Vec<u8>)> {
        let mut files: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                assert!(entry.file_type().unwrap().is_file());
                (entry.file_name(), crate::snapshot_read(entry.path()))
            })
            // Windows keeps the session lock in a companion file of its own
            // (journal::session_lock), which appears once a character is
            // continued; it is no part of the saved character.
            .filter(|(name, _)| {
                !(cfg!(windows) && name.to_string_lossy().ends_with(".session.lock"))
            })
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        files
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.2,
        pitch: 0.35,
        distance: 6.,
    }
}
fn area(scene: u64) -> Definition {
    Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: 100,
            entity_slot: 6820,
            entity_source: 91,
            area_source: 92,
        },
        vec![],
        glam::Vec3::ZERO,
    )
    .unwrap()
}
fn authority(area: &Definition, ready: bool) -> Authority {
    Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        area.binding().scene,
        Arc::new(area.clone()),
    )
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_race_attribute_content(ready)
    .unwrap()
}
fn sample(area: &Definition) -> save::Snapshot {
    let mut cp = authority(area, true).checkpoint();
    cp.career = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria).unwrap();
    {
        let portable_data = cp.data_mut();
        portable_data
            .inventory
            .enable_loadout(portable_data.career, portable_data.journey)
    }
    .unwrap();
    {
        let portable_data = cp.data_mut();
        portable_data.party_battle.attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            true,
        )
    }
    .unwrap();
    cp.health.hp = 9;
    cp.magic.mana = 7;
    cp.magic.cooldown = 11;
    cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
    cp.tactical.normal_impact(true, 1, 240);
    assert!(cp.inventory.remove(Item::TrainingSalve, 1));
    let mut wallet = cp.wallet.prepare().encode();
    wallet[16..20].copy_from_slice(&731u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&wallet).unwrap();
    let snapshot = crate::snapshot_checkpoint(&(cp.clone()), area.binding().scene, camera());
    snapshot.validate().unwrap();
    snapshot
}
fn enable(mut snapshot: save::Snapshot, race: Race) -> save::Snapshot {
    {
        let portable_data = snapshot.data_mut();
        portable_data.party_battle.race_attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            portable_data.party_battle.attributes,
            race,
            true,
        )
    }
    .unwrap();
    snapshot.validate().unwrap();
    snapshot
}
fn profile(appearance: Appearance) -> Profile {
    Profile::with_starting_job("Raceproof".into(), appearance, Some(Job::RedMage)).unwrap()
}
fn visited(profile: &Profile, areas: &[Definition; 2]) -> journal::Journal {
    let journal = journal::Journal::new(profile, sample(&areas[0])).unwrap();
    let arrival = journal.arrive(journal.active(), sample(&areas[1])).unwrap();
    journal
        .travel(journal.active(), arrival)
        .unwrap()
        .first_commit()
}
fn checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let hash = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&hash.to_le_bytes());
}
fn backup(store: &journal::Store, revision: u64, original: &[u8]) -> PathBuf {
    store.path().with_extension(format!(
        "journeys.before-migration-r{revision}-{:016x}.bak",
        save::fingerprint(original)
    ))
}

// Construct the established envelope independently, without using candidate encode
// output as the expected old profile. The two frozen HF digests are literal facts.
fn old_profile(name: &str, alternate: bool, job: Option<Job>) -> Vec<u8> {
    let mut bytes = vec![0; 48];
    bytes[..8].copy_from_slice(b"FFXINAME");
    let version: u32 = if job.is_some() {
        3
    } else if alternate {
        2
    } else {
        1
    };
    bytes[8..12].copy_from_slice(&version.to_le_bytes());
    bytes[12] = name.len() as u8;
    bytes[13..13 + name.len()].copy_from_slice(name.as_bytes());
    bytes[37] = u8::from(alternate);
    bytes[38] = job.map_or(0, |j| j as u8);
    checksum(&mut bytes);
    bytes
}
#[test]
fn race_admission_current_profile_domain_preserves_old48_and_hf96_bytes() {
    for appearance in [
        Appearance::Default,
        Appearance::Alternate,
        Appearance::HumeFemale,
    ] {
        for job in [None, Some(Job::WhiteMage)] {
            let profile = Profile::with_starting_job("Raceproof".into(), appearance, job).unwrap();
            let mut expected = old_profile(&profile.name, appearance == Appearance::Alternate, job);
            if appearance == Appearance::HumeFemale {
                let nested = expected;
                expected = vec![0; 96];
                expected[..8].copy_from_slice(b"FFXINAME");
                expected[8..12].copy_from_slice(&4u32.to_le_bytes());
                expected[12..16].copy_from_slice(&96u32.to_le_bytes());
                expected[16..64].copy_from_slice(&nested);
                expected[64..66].copy_from_slice(&2u16.to_le_bytes());
                expected[66..68].copy_from_slice(&1u16.to_le_bytes());
                expected[72..80].copy_from_slice(&0x7d70_a004_3a0c_cf8bu64.to_le_bytes());
                expected[80..88].copy_from_slice(&0x9f73_5a55_a4aa_90d3u64.to_le_bytes());
                checksum(&mut expected);
            }
            assert_eq!(appearance.stat_race(), Race::Hume);
            assert_eq!(profile.encode(), expected);
            assert_eq!(Profile::decode(&expected).unwrap(), profile);
            assert_eq!(profile.identity(), save::fingerprint(&expected));
        }
    }
}

#[test]
fn race_admission_store_all_visits_one_backup_cas_idempotence_and_no_refill() {
    let areas = [area(42), area(43)];
    for appearance in [
        Appearance::Default,
        Appearance::Alternate,
        Appearance::HumeFemale,
    ] {
        let root = Temporary::new();
        let profile = profile(appearance);
        let store = journal::Store::new(&root.0, &profile).unwrap();
        let old = visited(&profile, &areas);
        store.commit(None, &old).unwrap();
        let bytes = fs::read(store.path()).unwrap();
        assert_eq!(&bytes[8..12], &77u32.to_le_bytes());
        assert!(store.adopt_race_attributes(1, &areas, true).unwrap());
        let next = store.load().unwrap().unwrap();
        assert_eq!(next.revision(), 2);
        assert_eq!(next.world_count(), 2);
        assert_eq!(
            &fs::read(store.path()).unwrap()[8..12],
            &82u32.to_le_bytes()
        );
        assert_eq!(fs::read(backup(&store, 1, &bytes)).unwrap(), bytes);
        for (before, mut after) in old.visited_worlds().zip(next.visited_worlds()) {
            assert_eq!(after.party_battle.race_attributes.race(), Some(Race::Hume));
            assert_eq!(after.health.hp, 9);
            assert_eq!(after.magic.mana, 7);
            assert_eq!(after.wallet.gil(), 731);
            assert_eq!(after.tactical.amount(), 100);
            after.party_battle.race_attributes = Context::default();
            // Includes world-local RNG, phases, paid resources, skills, gear,
            // currency, storage, earned progress, poses and camera in one comparison.
            assert_eq!(after, before);
        }
        let stable = root.files();
        assert!(!store.adopt_race_attributes(2, &areas, true).unwrap());
        assert!(store.adopt_race_attributes(1, &areas, true).is_err());
        assert_eq!(root.files(), stable);
        assert!(
            next.checkpoint(old.active()).is_err(),
            "context must not be stripped"
        );
        let incoming = next.arrive(next.active(), sample(&areas[0])).unwrap();
        assert_eq!(
            incoming.party_battle.race_attributes.race(),
            Some(Race::Hume)
        );
        assert_eq!(incoming.health, next.active().health);
        assert_eq!(incoming.magic, next.active().magic);
    }
}

#[test]
fn race_admission_failed_preflights_and_conflicting_backup_leave_exact_files() {
    let root = Temporary::new();
    let profile = profile(Appearance::Default);
    let areas = [area(42), area(43)];
    let store = journal::Store::new(&root.0, &profile).unwrap();
    store.commit(None, &visited(&profile, &areas)).unwrap();
    let original = fs::read(store.path()).unwrap();
    let files = root.files();
    assert!(store.adopt_race_attributes(1, &areas, false).is_err());
    assert!(store.adopt_race_attributes(0, &areas, true).is_err());
    assert!(store.adopt_race_attributes(1, &areas[..1], true).is_err());
    assert!(store
        .adopt_race_attributes(
            1,
            &[areas[0].clone(), areas[1].clone(), areas[0].clone()],
            true
        )
        .is_err());
    let mut changed = areas[1].binding();
    changed.entity_source += 1;
    let changed = Definition::new_with_spawn(changed, vec![], glam::Vec3::ZERO).unwrap();
    assert!(store
        .adopt_race_attributes(1, &[areas[0].clone(), changed], true)
        .is_err());
    assert_eq!(root.files(), files);
    let backup = backup(&store, 1, &original);
    fs::write(&backup, b"do not replace this conflicting backup").unwrap();
    let files = root.files();
    assert!(store.adopt_race_attributes(1, &areas, true).is_err());
    assert_eq!(root.files(), files);
    fs::remove_file(backup).unwrap();
    assert!(store.adopt_race_attributes(1, &areas, true).unwrap());
}

#[test]
fn race_admission_missing_ats1_and_active_rest_do_not_cancel_or_mutate() {
    let area = area(42);
    for missing_attributes in [false, true] {
        let root = Temporary::new();
        let profile = profile(Appearance::Default);
        let store = journal::Store::new(&root.0, &profile).unwrap();
        let mut saved = sample(&area);
        if missing_attributes {
            saved.party_battle.attributes = Default::default();
        } else {
            saved.tactical = world_core::tactical::Tactical::start(saved.career).unwrap();
            saved.health.resting = Some(37);
        }
        saved.validate().unwrap();
        let journal = journal::Journal::new(&profile, saved.clone()).unwrap();
        store.commit(None, &journal).unwrap();
        let files = root.files();
        assert!(store
            .adopt_race_attributes(1, std::slice::from_ref(&area), true)
            .is_err());
        assert_eq!(store.load().unwrap().unwrap().active(), saved.clone());
        assert_eq!(root.files(), files);
    }
}

#[test]
fn race_admission_foreign_active_inactive_and_mixed_disk_contexts_are_refused() {
    let areas = [area(42), area(43)];
    for appearance in [
        Appearance::Default,
        Appearance::Alternate,
        Appearance::HumeFemale,
    ] {
        let root = Temporary::new();
        let profile = profile(appearance);
        let foreign = enable(sample(&areas[0]), Race::Elvaan);
        // This is valid core/save data, but never a valid current character profile.
        foreign.validate().unwrap();
        assert_eq!(
            save::Snapshot::decode(&foreign.encode()).unwrap(),
            foreign.clone()
        );
        assert!(foreign.validate_profile(&profile).is_err());
        assert!(journal::Journal::new(&profile, foreign.clone()).is_err());
        let store = journal::Store::new(&root.0, &profile).unwrap();
        store.commit(None, &visited(&profile, &areas)).unwrap();
        store.adopt_race_attributes(1, &areas, true).unwrap();
        let good = fs::read(store.path()).unwrap();
        let record_size = save::RACE_ATTRIBUTES_SIZE;
        assert_eq!(good.len(), 48 + 2 * record_size + 8);
        // Sorted scene42 is inactive, scene43 active. Re-sign both checksums so
        // refusal must reach race/profile checks rather than checksum rejection.
        for (indices, disabled) in [
            (vec![0], false),
            (vec![1], false),
            (vec![0, 1], false),
            (vec![0], true),
        ] {
            let mut bad = good.clone();
            for index in indices {
                let record = &mut bad[48 + index * record_size..48 + (index + 1) * record_size];
                let context = save::RANGED_SIZE - 8;
                if disabled {
                    record[context..context + 64].fill(0);
                } else {
                    record[context + 24] = Race::Elvaan as u8;
                }
                checksum(record);
                save::Snapshot::decode(record).unwrap();
            }
            checksum(&mut bad);
            fs::write(store.path(), &bad).unwrap();
            let files = root.files();
            assert!(store.load().is_err());
            assert!(store.adopt_race_attributes(2, &areas, true).is_err());
            assert_eq!(root.files(), files);
        }
        fs::write(store.path(), &good).unwrap();
        assert!(store.load().unwrap().is_some());
    }
}

#[test]
fn race_admission_restore_requires_source_before_state_or_file_changes() {
    let root = Temporary::new();
    let area = area(42);
    let saved = enable(sample(&area), Race::Hume);
    let mut destination = authority(&area, false);
    let before = destination.checkpoint();
    assert!(destination
        .restore(crate::checkpoint(&(saved.clone())))
        .is_err());
    assert_eq!(destination.checkpoint(), before.clone());
    // The same destination continues to accept the old disabled ATS1 state.
    destination
        .restore(crate::checkpoint(&(sample(&area))))
        .unwrap();
    assert!(!destination.state().party_battle.race_attributes.enabled());
    let mut entry = crate::identity::CharacterEntry::load(&root.0);
    entry.enter("Raceproof".into()).unwrap();
    let mut host = Host::new(
        authority(&area, true),
        entry.gate(),
        save::SaveStore::new(&root.0, 42),
    );
    host.apply_snapshot(saved.clone()).unwrap();
    let checkpoint = host.checkpoint();
    let files = root.files();
    let foreign = enable(sample(&area), Race::Elvaan);
    assert!(host.apply_snapshot(foreign.clone()).is_err());
    assert_eq!(host.checkpoint(), checkpoint.clone());
    assert_eq!(root.files(), files);
}

#[test]
fn race_admission_checked_worker_continue_requires_source_and_preserves_legacy_entry() {
    let area = area(42);
    for adopted in [false, true] {
        let root = Temporary::new();
        let profile = profile(Appearance::Default);
        let mut entry = crate::identity::CharacterEntry::load(&root.0);
        entry
            .enter_with_starting_job(
                profile.name.clone(),
                profile.appearance,
                profile.starting_job,
            )
            .unwrap();
        drop(entry);
        let store = journal::Store::new(&root.0, &profile).unwrap();
        let saved = if adopted {
            enable(sample(&area), Race::Hume)
        } else {
            sample(&area)
        };
        store
            .commit(
                None,
                &journal::Journal::new(&profile, saved.clone()).unwrap(),
            )
            .unwrap();
        let world = save::SaveStore::new(&root.0, 42);
        let mut client = crate::transport::Client::fixture_shared(
            authority(&area, false),
            root.0.clone(),
            world.clone(),
        )
        .unwrap();
        assert!(!client.entry().playing);
        let before = crate::snapshot(client.state().unwrap(), 42, camera());
        let files = root.files();
        if adopted {
            let error = client.continue_saved().unwrap_err();
            assert!(
                error.contains("Saved race attributes require their exact content policy"),
                "{error}"
            );
            assert!(!client.entry().playing);
            assert_eq!(
                crate::snapshot(client.state().unwrap(), 42, camera()),
                before.clone()
            );
            assert_eq!(root.files(), files);
            drop(client);
            // A checked, source-ready retry restores exactly the persisted paid
            // resources and context rather than creating a replacement character.
            let mut client = crate::transport::Client::fixture_shared(
                authority(&area, true),
                root.0.clone(),
                world,
            )
            .unwrap();
            assert_eq!(client.continue_saved().unwrap(), camera());
            assert!(client.entry().playing);
            assert_eq!(
                crate::snapshot(client.state().unwrap(), 42, camera()),
                saved.clone()
            );
            assert_eq!(root.files(), files);
        } else {
            assert_eq!(client.continue_saved().unwrap(), camera());
            assert!(client.entry().playing);
            assert_eq!(
                crate::snapshot(client.state().unwrap(), 42, camera()),
                saved.clone()
            );
            assert_eq!(root.files(), files);
        }
    }
}

#[test]
fn v64_saved_races_reject_old_worlds_and_preserve_paid_state_and_profile_binding() {
    use world_core::race_attributes::{Readiness, SOURCE_V2};
    let area = area(42);
    for appearance in [
        Appearance::TarutaruMale,
        Appearance::TarutaruFemale,
        Appearance::Mithra,
        Appearance::Galka,
    ] {
        let profile = profile(appearance);
        let mut saved = sample(&area);
        let before = saved.clone();
        {
            let portable_data = saved.data_mut();
            portable_data
                .party_battle
                .race_attributes
                .adopt_with_readiness(
                    portable_data.career,
                    portable_data.inventory,
                    portable_data.party_battle.attributes,
                    appearance.stat_race(),
                    Readiness::from_source(42, SOURCE_V2).unwrap(),
                )
        }
        .unwrap();
        saved.validate_profile(&profile).unwrap();
        assert!(saved
            .validate_profile(&self::profile(Appearance::Default))
            .is_err());
        assert_eq!(
            save::Snapshot::decode(&saved.encode()).unwrap(),
            saved.clone()
        );
        let mut stripped = saved.clone();
        stripped.party_battle.race_attributes = Context::default();
        assert_eq!(stripped.clone(), before.clone());
        let mut old = authority(&area, true);
        let original = old.checkpoint();
        assert!(old.restore(crate::checkpoint(&(saved.clone()))).is_err());
        assert_eq!(old.checkpoint(), original.clone());
        let mut current = authority(&area, true)
            .with_race_attribute_source(Some(SOURCE_V2))
            .unwrap();
        current
            .restore(crate::checkpoint(&(saved.clone())))
            .unwrap();
        assert_eq!(current.checkpoint(), crate::checkpoint(&(saved.clone())));
        // A context round trip changes no health, mana, paid timer or wallet bytes.
        let root = Temporary::new();
        let store = journal::Store::new(&root.0, &profile).unwrap();
        let journal = journal::Journal::new(&profile, saved.clone())
            .unwrap()
            .first_commit();
        store.commit(None, &journal).unwrap();
        let files = root.files();
        assert_eq!(store.load().unwrap().unwrap().active(), saved.clone());
        let other = journal::Store::new(&root.0, &self::profile(Appearance::HumeFemale)).unwrap();
        assert!(other.load().is_err());
        assert_eq!(root.files(), files);
    }
}
