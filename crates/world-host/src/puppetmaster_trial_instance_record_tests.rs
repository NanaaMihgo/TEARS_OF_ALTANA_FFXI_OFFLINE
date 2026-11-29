//! Seeded domain/persistence foundation only. These tests do not establish
//! ordinary arena admission, actual mentor/Valkeng combat, placement or UI.
use super::puppetmaster_trial_source_record_tests::{initial, old134, prerequisites};
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, Snapshot, PUPPETMASTER_INSTANCE_SIZE, PUPPETMASTER_TRIAL_SIZE},
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    inventory::Item,
    pets::Target,
    puppetmaster_feedback::Key,
    puppetmaster_trial::progress::Attempt,
    puppetmaster_trial_instance::{self as instance, Binding},
    puppetmaster_trial_witness::{self as witness, Capture, Victory},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn root(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "ffxi-ppi-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    path
}
fn rehash(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let hash = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&hash.to_le_bytes());
}
pub(super) fn ready135() -> Snapshot {
    let mut saved = initial(prerequisites(old134(), 70), false);
    assert!(saved.puppetmaster_witness.adopt());
    assert!({
        let portable_data = saved.data_mut();
        portable_data.puppetmaster_trial.accept_proof(
            portable_data.career,
            true,
            portable_data.inventory,
            portable_data.storage,
        )
    }
    .unwrap());
    {
        let portable_data = saved.data_mut();
        portable_data
            .puppetmaster_witness
            .new_accept(portable_data.puppetmaster_trial.proof)
    }
    .unwrap();
    // Explicit pure-domain source witness fixture, not a real NPC victory.
    let reference = world_core::enemies::builtin()
        .unwrap()
        .actor(witness::SOURCE_ACTOR)
        .unwrap()
        .reference;
    let maximum = world_core::enemies::builtin()
        .unwrap()
        .resolve(reference)
        .unwrap()
        .hp;
    let key = Key {
        target: Target::Enemy(witness::SOURCE_ACTOR),
        epoch: 1,
    };
    let origin = {
        let portable_data = saved.data_mut();
        portable_data.puppetmaster_witness.capture(
            portable_data.puppetmaster_trial.proof,
            Capture {
                cycle: 1,
                area: witness::SOURCE_AREA,
                level: 70,
                scene: witness::SOURCE_SCENE,
                population: 9,
                actor: witness::SOURCE_ACTOR,
                reference,
                fresh_key: key,
                tick: 50,
                max_hp: maximum,
            },
        )
    }
    .unwrap()
    .unwrap();
    assert!({
        let portable_data = saved.data_mut();
        portable_data.puppetmaster_witness.resolve(
            &mut portable_data.puppetmaster_trial.proof,
            Victory {
                serial: origin.serial,
                cycle: 1,
                scene: witness::SOURCE_SCENE,
                population: 9,
                actor: witness::SOURCE_ACTOR,
                reference,
                key,
                tick: 60,
                max_hp: maximum,
                previous_active: true,
                now_won: true,
                enemy_hp: 0,
                player_alive: true,
                current_main_pup: true,
                current_level: 70,
            },
        )
    }
    .unwrap());
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .puppetmaster_trial
            .proof
            .claim(&mut portable_data.inventory, portable_data.storage)
    }
    .unwrap());
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &135u32.to_le_bytes());
    saved
}
pub(super) fn invited136() -> Snapshot {
    let mut saved = ready135();
    assert!(saved.puppetmaster_instance.adopt());
    assert!(saved.puppetmaster_trial.invite(true).unwrap());
    saved.validate().unwrap();
    saved
}
fn location(mut saved: Snapshot, scene: u64, population: u64) -> Snapshot {
    // Bounded non-rendered location fixture: no geometry/owned-source claim.
    saved.zone = scene;
    saved.area_identity = population;
    saved.practice = None;
    saved.battle_group = Default::default();
    saved.battle_magic = Default::default();
    saved.area_combat = Default::default();
    saved.area_motion = Default::default();
    saved.area_loot = Default::default();
    saved.area_objective = Default::default();
    saved.area_shop = Default::default();
    saved.steal_claims = if saved.steal.enabled() {
        world_core::steal::Claims::for_population(population, saved.area_combat)
    } else {
        Default::default()
    };
    saved.validate().unwrap();
    saved
}
pub(super) fn inside(outgoing: Snapshot) -> Snapshot {
    let mut saved = outgoing.clone();
    let attempt = Attempt {
        number: 1,
        scene: instance::SCENE,
        population: instance::derived_population(),
        owner: instance::MENTOR_ACTOR,
    };
    assert!({
        let portable_data = saved.data_mut();
        portable_data.puppetmaster_trial.admit_attempt(
            attempt,
            &mut portable_data.inventory,
            portable_data.storage,
        )
    }
    .unwrap());
    assert!(saved
        .puppetmaster_instance
        .bind(Binding {
            attempt,
            base_population: instance::BASE_POPULATION,
            return_scene: outgoing.zone,
            return_population: outgoing.area_identity,
        })
        .unwrap());
    saved.career = world_core::puppetmaster_trial_runtime_context::project_career(
        saved.career,
        saved.puppetmaster_trial,
        saved.puppetmaster_instance,
    )
    .unwrap();
    location(saved.clone(), attempt.scene, attempt.population)
}
fn backup_count(root: &std::path::Path) -> usize {
    fs::read_dir(root)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
        .count()
}
fn reject_fabricated_admissions(idle: &Journal, invited: Snapshot, inside: Snapshot) {
    let mut invalid = inside.clone();
    invalid.puppetmaster_instance = Default::default();
    assert!(idle
        .enter_instance(invited.clone(), invalid.clone())
        .is_err());
    invalid = inside.clone();
    invalid.puppetmaster_instance.leave();
    let mut binding = inside.puppetmaster_instance.binding().unwrap();
    binding.attempt.number += 1;
    assert!(invalid.puppetmaster_instance.bind(binding).unwrap());
    assert!(idle
        .enter_instance(invited.clone(), invalid.clone())
        .is_err());
    // Frozen135 has no PPI/PTE envelope and cannot authenticate arena progress.
    let mut source_only = inside.encode()[..PUPPETMASTER_TRIAL_SIZE - 8].to_vec();
    source_only.extend([0; 8]);
    source_only[8..12].copy_from_slice(&135u32.to_le_bytes());
    rehash(&mut source_only);
    assert!(Snapshot::decode(&source_only).is_err());
    invalid = inside.clone();
    assert!(invalid.puppetmaster_trial.boss.bind_valkeng(1));
    assert!(invalid
        .puppetmaster_trial_effects
        .bind_attempt(
            inside.puppetmaster_instance.binding().unwrap().attempt,
            Key {
                target: Target::Friendly(world_core::pets::Recipient::Player),
                epoch: 1
            },
            1,
        )
        .unwrap());
    assert!(
        idle.enter_instance(invited.clone(), invalid.clone())
            .is_err(),
        "a domain generation/effects binding is not an actual PET"
    );
    invalid = inside.clone();
    invalid.health.hp = invalid.health.hp.saturating_sub(1);
    assert_ne!(invalid.health, inside.health);
    assert!(idle
        .enter_instance(invited.clone(), invalid.clone())
        .is_err());
    // This PUP fixture has master MP cap0. It cannot prove a nonzero-MP
    // refill case; use a genuine unrelated resource change instead.
    invalid = inside.clone();
    let mut gil_record = invalid.wallet.encode();
    gil_record[16..20].copy_from_slice(&(invalid.wallet.gil() + 1).to_le_bytes());
    invalid.wallet = world_core::currency::Wallet::decode(&gil_record).unwrap();
    invalid.validate().unwrap();
    assert_ne!(invalid.wallet, inside.wallet);
    assert!(idle
        .enter_instance(invited.clone(), invalid.clone())
        .is_err());
    invalid = inside.clone();
    assert!(invalid.inventory.add(Item::PuppetmasterTestimony, 1));
    assert!(
        idle.enter_instance(invited.clone(), invalid.clone())
            .is_err(),
        "admission cannot retain or refund its one testimony"
    );
}

#[test]
fn puppetmaster_instance_save136_optional_prefix_zero_absence_and_downgrade() {
    let previous = ready135();
    let before = previous.encode();
    let mut adopted = previous.clone();
    assert!(adopted.puppetmaster_instance.adopt());
    adopted.validate().unwrap();
    let bytes = adopted.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_INSTANCE_SIZE);
    assert_eq!(&bytes[8..12], &136u32.to_le_bytes());
    assert_eq!(
        &bytes[12..PUPPETMASTER_TRIAL_SIZE - 8],
        &before[12..before.len() - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), adopted.clone());
    assert_eq!(Snapshot::decode(&before).unwrap(), previous.clone());
    let mut padded = before[..before.len() - 8].to_vec();
    padded.extend([0; instance::RECORD_SIZE + world_core::puppetmaster_trial_effects::RECORD_SIZE]);
    padded.extend([0; 8]);
    padded[8..12].copy_from_slice(&136u32.to_le_bytes());
    rehash(&mut padded);
    assert_eq!(Snapshot::decode(&padded).unwrap().encode(), before);
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(135)).is_err());
    for offset in [
        PUPPETMASTER_TRIAL_SIZE - 8 + 7,
        PUPPETMASTER_TRIAL_SIZE - 8 + 8,
        bytes.len() - 9,
    ] {
        let mut invalid = bytes.clone();
        invalid[offset] ^= 0x40;
        rehash(&mut invalid);
        assert!(
            Snapshot::decode(&invalid).is_err(),
            "forged136 offset{offset}"
        );
    }
}

#[test]
fn puppetmaster_instance_journal120_empty_slot_trailer_is_strict_and_backup_is_once() {
    let old = ready135();
    let profile = Profile::new("InstanceTrailer".into()).unwrap();
    let directory = root("trailer");
    let store = Store::new(&directory, &profile).unwrap();
    let before = Journal::new(&profile, old.clone()).unwrap();
    store.commit(None, &before).unwrap();
    let original = fs::read(store.path()).unwrap();
    let mut saved = old.clone();
    assert!(saved.puppetmaster_instance.adopt());
    let adopted = before.checkpoint(saved.clone()).unwrap();
    store.commit(Some(before.revision()), &adopted).unwrap();
    let valid = fs::read(store.path()).unwrap();
    assert_eq!(&valid[8..12], &120u32.to_le_bytes());
    let trailer = 48 + PUPPETMASTER_INSTANCE_SIZE;
    assert_eq!(&valid[trailer..trailer + 4], b"PIS1");
    assert_eq!(valid.len(), trailer + 16 + 8);
    assert_eq!(&valid[trailer + 8..trailer + 12], &0u32.to_le_bytes());
    assert_eq!(store.load().unwrap().unwrap().active(), saved.clone());
    assert_eq!(backup_count(&directory), 1);
    let backup = fs::read_dir(&directory)
        .unwrap()
        .filter_map(Result::ok)
        .find(|e| e.path().extension().is_some_and(|x| x == "bak"))
        .unwrap();
    assert_eq!(fs::read(backup.path()).unwrap(), original);
    for offset in [trailer, trailer + 4, trailer + 8, trailer + 12] {
        let mut invalid = valid.clone();
        invalid[offset] ^= 0x40;
        rehash(&mut invalid);
        fs::write(store.path(), invalid).unwrap();
        assert!(store.load().is_err(), "forged trailer offset{offset}");
    }
    let mut trailing = valid[..valid.len() - 8].to_vec();
    trailing.push(0);
    trailing.extend([0; 8]);
    rehash(&mut trailing);
    fs::write(store.path(), trailing).unwrap();
    assert!(store.load().is_err());
    fs::write(store.path(), &valid).unwrap();
    let repeated = adopted.checkpoint(saved.clone()).unwrap();
    store.commit(Some(adopted.revision()), &repeated).unwrap();
    assert_eq!(backup_count(&directory), 1);
    assert!(store.commit(Some(adopted.revision()), &repeated).is_err());
    assert_eq!(store.load().unwrap().unwrap(), repeated);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn puppetmaster_instance_seeded_slot_preserves_historical_horlais_and_paid_return_cas() {
    let old = ready135();
    let historical = location(old.clone(), instance::SCENE, instance::BASE_POPULATION);
    let profile = Profile::new("InstanceSlot".into()).unwrap();
    let first = Journal::new(&profile, historical.clone()).unwrap();
    let home = first.arrive(historical.clone(), old.clone()).unwrap();
    let first = first
        .travel(historical.clone(), home.clone())
        .unwrap()
        .first_commit();
    let directory = root("slot");
    let store = Store::new(&directory, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let invited = invited136();
    let idle = first.checkpoint(invited.clone()).unwrap();
    store.commit(Some(first.revision()), &idle).unwrap();
    let inside = inside(invited.clone());
    reject_fabricated_admissions(&idle, invited.clone(), inside.clone());
    let entered = idle
        .enter_instance(invited.clone(), inside.clone())
        .unwrap();
    assert_eq!(entered.active(), inside.clone());
    assert_eq!(
        entered.population_identity(instance::SCENE),
        Some(instance::BASE_POPULATION)
    );
    assert_eq!(
        entered
            .visited_worlds()
            .find(|s| s.zone == instance::SCENE)
            .unwrap(),
        historical.clone()
    );
    assert_eq!(entered.world_count(), 2);
    assert!(entered
        .enter_instance(invited.clone(), inside.clone())
        .is_err());
    assert!(entered.arrive(inside.clone(), home.clone()).is_err());
    assert!(entered.travel(inside.clone(), home.clone()).is_err());
    assert!(entered
        .adopt_puppetmaster_trial_source_from(inside.clone(), &[])
        .is_err());
    assert!(
        entered
            .instance_arrival(inside.clone(), home.clone())
            .is_err(),
        "running attempt cannot exit"
    );
    assert_eq!(inside.inventory.count(Item::PuppetmasterTestimony), 0);
    assert_eq!(inside.health, invited.health);
    assert_eq!(inside.magic, invited.magic);
    store.commit(Some(idle.revision()), &entered).unwrap();
    let continued = store.load().unwrap().unwrap();
    assert_eq!(continued.active_instance(), Some(inside.clone()));
    assert_eq!(continued.active(), inside.clone());
    assert_eq!(backup_count(&directory), 1);
    let mut changed = inside.clone();
    changed.puppetmaster_instance.leave();
    assert!(continued.checkpoint(changed.clone()).is_err());
    changed = inside.clone();
    changed.clock = world_core::clock::WorldClock::decode(inside.clock.ticks() - 1).unwrap();
    changed.validate().unwrap();
    assert!(
        continued.checkpoint(changed.clone()).is_err(),
        "a standalone-valid snapshot cannot rewind the committed instance clock"
    );
    let competing = continued.checkpoint(inside.clone()).unwrap();
    store
        .commit(Some(continued.revision()), &competing)
        .unwrap();
    let mut terminal = inside.clone();
    assert!(terminal.puppetmaster_trial.progress.withdraw());
    terminal.validate().unwrap();
    let returned = competing.instance_arrival(terminal.clone(), home).unwrap();
    assert!(!returned.career.solo_trial());
    assert!(!returned.puppetmaster_instance.active());
    assert!(returned.puppetmaster_instance.adopted());
    assert_eq!(returned.health, inside.health);
    assert_eq!(returned.magic, inside.magic);
    assert_eq!(returned.inventory, inside.inventory);
    assert_eq!(returned.stars, inside.stars);
    let stale = continued
        .leave_instance(terminal.clone(), returned.clone())
        .unwrap();
    assert!(store.commit(Some(continued.revision()), &stale).is_err());
    assert_eq!(store.load().unwrap().unwrap(), competing);
    let exited = competing
        .leave_instance(terminal.clone(), returned.clone())
        .unwrap();
    store.commit(Some(competing.revision()), &exited).unwrap();
    let again = store.load().unwrap().unwrap();
    assert_eq!(again.active(), returned);
    assert_eq!(again.active_instance(), None);
    assert_eq!(
        again
            .visited_worlds()
            .find(|s| s.zone == instance::SCENE)
            .unwrap()
            .encode(),
        historical.encode()
    );
    assert_eq!(backup_count(&directory), 1);
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &120u32.to_le_bytes()
    );
    assert!(again
        .leave_instance(terminal.clone(), returned.clone())
        .is_err());
    fs::remove_dir_all(directory).unwrap();
}
