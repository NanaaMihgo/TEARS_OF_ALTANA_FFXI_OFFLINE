//! Actual authority combat and disk IO after explicitly seeded paid domain
//! admission. Analytical terrain, seeded eligibility and direct Journal slot
//! transactions do not establish ordinary invitation/transport or native assets.
use super::{
    puppetmaster_damage_record_tests::{capture, send, step},
    puppetmaster_trial_instance_record_tests::{inside, invited136},
};
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, Snapshot, PUPPETMASTER_INSTANCE_SIZE, PUPPETMASTER_TRIAL_RUNTIME_SIZE},
};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command},
    inventory::Item,
    jobs::Job,
    pets::Owner,
    puppetmaster_trial::{
        boss::Action,
        progress::{Phase, Reason},
    },
    puppetmaster_trial_instance as instance,
};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn directory(label: &str) -> PathBuf {
    loop {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-ppr-{label}-{}-{nanos}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!(
                "Cannot create runtime test directory {}: {error}",
                path.display()
            ),
        }
    }
}

fn rehash(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let hash = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&hash.to_le_bytes());
}
pub(super) fn area() -> Arc<Definition> {
    // Exact frozen3-actor projection; construction here is analytical fixture
    // setup and does not bypass the production derive(base) owned-source audit.
    let area = Definition::new_with_spawn(
        Binding {
            scene: instance::SCENE,
            area_ordinal: instance::AREA,
            entity_slot: 6859,
            entity_source: 0x2667ffb395626ba2,
            area_source: 0xb297813519156883,
        },
        vec![
            Actor {
                id: instance::CIRCLE_ACTORS[0],
                source_row: 544,
                name: "Burning Circle".into(),
                home: glam::Vec3::new(-156., 26.666868, 135.),
                radius: 0.1,
                height: 0.8,
                role: Role::Interactable,
            },
            Actor {
                id: instance::CIRCLE_ACTORS[1],
                source_row: 543,
                name: "Burning Circle".into(),
                home: glam::Vec3::new(-520., -160., -210.),
                radius: 0.1,
                height: 0.8,
                role: Role::Interactable,
            },
            Actor {
                id: instance::MENTOR_ACTOR,
                source_row: 1000,
                name: "Puppetmaster Mentor".into(),
                home: glam::Vec3::new(-156., 25.250616, 118.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            },
        ],
        glam::Vec3::new(-531., -160.25124, -211.),
    )
    .unwrap();
    assert_eq!(area.identity(), instance::derived_population());
    instance::validate_derived(&area).unwrap();
    Arc::new(area)
}
fn world(available: bool) -> Authority {
    let area = area();
    // Four independent supported analytical patches at the original actor and
    // spawn heights. These are not the retained Horlais native geometry.
    let mut triangles = Vec::new();
    for (x, y, z, r) in [
        (-156., 25.250616, 118., 8.),
        (-156., 26.666868, 135., 3.),
        (-531., -160.25124, -211., 3.),
        (-520., -160., -210., 3.),
    ] {
        triangles.push([[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]]);
        triangles.push([[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]]);
    }
    Authority::new_area(
        world_core::collision::CollisionWorld::new(triangles),
        glam::Vec2::ZERO,
        instance::SCENE,
        area,
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_puppetmaster_trial_source_content(true)
    .unwrap()
    .with_puppetmaster_trial_runtime_content(available)
    .unwrap()
}
fn prepare(low_hp: bool) -> (Snapshot, Snapshot) {
    let mut home = invited136();
    // Explicit starting-health fixture before admission, never a live refill.
    home.health.hp = if low_hp { 1 } else { home.resource_caps().hp };
    assert!(home.puppetmaster_trial_runtime.adopt());
    home.validate().unwrap();
    let mut prepared = inside(home.clone());
    let area = area();
    prepared.area_combat = world_core::area_combat::Population::new(&area);
    prepared.area_motion =
        world_core::area_motion::Motion::from_population(&area, &prepared.area_combat, None);
    prepared.steal_claims = if prepared.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    prepared.position = [-153., 25.250616, 118.];
    prepared.motion = Default::default();
    prepared.validate().unwrap();
    (home.clone(), prepared.clone())
}
fn restore(saved: Snapshot) -> Authority {
    let mut host = world(true);
    host.restore(crate::checkpoint(&(saved.clone()))).unwrap();
    assert_eq!(
        capture(&host, saved.clone()),
        saved.clone(),
        "restore cannot patch a paid runtime checkpoint"
    );
    host
}
fn start(prepared: Snapshot) -> Authority {
    let mut host = restore(prepared.clone());
    assert!(send(
        &mut host,
        Command::SelectTarget(Some(instance::MENTOR_ACTOR))
    ));
    assert!(send(&mut host, Command::Engage));
    assert_eq!(
        host.state().puppetmaster_trial.progress.phase(),
        Phase::Engaged
    );
    let pet = host.state().pets.hostile();
    assert!(pet.alive() && pet.placed());
    assert_eq!(pet.owner(), Some(Owner::Hostile(instance::MENTOR_ACTOR)));
    assert_eq!(pet.level(), 70);
    assert_eq!(pet.hp(), 870);
    assert_eq!(pet.mp(), 395);
    assert_eq!(pet.scene(), instance::SCENE);
    assert_eq!(pet.population(), instance::derived_population());
    assert_eq!(
        host.state().puppetmaster_trial.boss.valkeng_generation(),
        Some(pet.generation())
    );
    assert_eq!(
        host.state().puppetmaster_trial_effects.valkeng_generation(),
        Some(pet.generation())
    );
    assert_eq!(host.state().practice.unwrap().enemy_hp, 3300);
    host
}
fn wait_paid(host: &mut Authority, camera: Snapshot) -> Snapshot {
    for _ in 0..300 {
        if let Some(receipt) = host.state().puppetmaster_trial.boss.pet_pending() {
            assert_eq!(receipt.action, Action::ExceptionalShockSpikes);
            let real = host
                .state()
                .pets
                .hostile()
                .pending()
                .expect("boss receipt requires a real PET channel");
            assert_eq!(real.action, receipt.action.action_id());
            assert_eq!(real.remaining, receipt.remaining);
            assert_eq!(real.paid_mp, receipt.paid_mp);
            assert!(real.paid_mp > 0);
            assert_eq!(
                host.state().pets.hostile().mp(),
                receipt.mp_before - receipt.paid_mp
            );
            return capture(host, camera.clone());
        }
        assert!(
            host.state().health.hp > 0,
            "living fixture must reach its first paid PET channel"
        );
        step(host, 1);
    }
    panic!("actual runtime did not admit a paid exceptional channel");
}

#[test]
fn puppetmaster_trial_runtime_save137_preserves136_zero_absence_and_rejects_downgrade() {
    let old = invited136();
    let before = old.encode();
    assert_eq!(before.len(), PUPPETMASTER_INSTANCE_SIZE);
    let mut saved = old.clone();
    assert!(saved.puppetmaster_trial_runtime.adopt());
    saved.validate().unwrap();
    let bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_TRIAL_RUNTIME_SIZE);
    assert_eq!(&bytes[8..12], &137u32.to_le_bytes());
    assert_eq!(
        &bytes[12..PUPPETMASTER_INSTANCE_SIZE - 8],
        &before[12..before.len() - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    assert_eq!(Snapshot::decode(&before).unwrap(), old.clone());
    let mut padded = before[..before.len() - 8].to_vec();
    padded.extend([0; world_core::puppetmaster_trial_runtime::RECORD_SIZE]);
    padded.extend([0; 8]);
    padded[8..12].copy_from_slice(&137u32.to_le_bytes());
    rehash(&mut padded);
    assert_eq!(Snapshot::decode(&padded).unwrap().encode(), before);
    assert!(std::panic::catch_unwind(|| saved.encode_extended(136)).is_err());
    let at = PUPPETMASTER_INSTANCE_SIZE - 8;
    for offset in [at + 6, at + 8, at + 24, bytes.len() - 9] {
        let mut invalid = bytes.clone();
        invalid[offset] ^= 0x40;
        rehash(&mut invalid);
        assert!(
            Snapshot::decode(&invalid).is_err(),
            "forged PPR byte{offset}"
        );
    }
    let mut zero_rng = bytes;
    zero_rng[at + 16..at + 24].fill(0);
    rehash(&mut zero_rng);
    assert!(Snapshot::decode(&zero_rng).is_err());
}

#[test]
fn puppetmaster_trial_runtime_real_preparation_paid_channel_impact_two_disk_continues_and_retaliation(
) {
    let (home, prepared) = prepare(false);
    let mut host = restore(prepared.clone());
    assert_eq!(
        host.state().puppetmaster_trial.progress.phase(),
        Phase::Preparing
    );
    assert!(host.state().practice.is_none());
    assert!(!host.state().pets.hostile().present());
    step(&mut host, 30);
    assert!(host.state().practice.is_none());
    assert!(!host.state().pets.hostile().present());
    assert_eq!(host.state().health, prepared.health);
    // Actual new owner encounter, not a fabricated Round/HP/Won receipt.
    assert!(send(
        &mut host,
        Command::SelectTarget(Some(instance::MENTOR_ACTOR))
    ));
    assert!(send(&mut host, Command::Engage));
    assert!(send(&mut host, Command::Disengage));
    assert!(host.state().practice.unwrap().active());
    let paid = wait_paid(&mut host, prepared.clone());
    let profile = Profile::new("RuntimePaid".into()).unwrap();
    let root = directory("paid");
    let store = Store::new(&root, &profile).unwrap();
    let journal = Journal::new(&profile, home.clone()).unwrap();
    store.commit(None, &journal).unwrap();
    let entered = journal.enter_instance(home, prepared).unwrap();
    store.commit(Some(journal.revision()), &entered).unwrap();
    let checkpointed = entered.checkpoint(paid.clone()).unwrap();
    store
        .commit(Some(entered.revision()), &checkpointed)
        .unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &121u32.to_le_bytes()
    );
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active(), paid.clone());
    let mut resumed = restore(loaded.active());
    let remaining = usize::from(paid.pets.hostile().pending().unwrap().remaining);
    step(&mut host, remaining);
    step(&mut resumed, remaining);
    assert_eq!(host.checkpoint(), resumed.checkpoint());
    let generation = resumed.state().pets.hostile().generation();
    assert!(
        resumed
            .state()
            .puppetmaster_trial_effects
            .spikes(generation)
            .is_some(),
        "paid actual PET impact must install Lightning spikes"
    );
    assert!(resumed.state().pets.hostile().mp() <= paid.pets.hostile().mp());
    let impacted = capture(&resumed, paid.clone());
    let next = loaded.checkpoint(impacted.clone()).unwrap();
    store.commit(Some(loaded.revision()), &next).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), impacted.clone());
    let mut twice = restore(second.active());
    step(&mut resumed, 1);
    step(&mut twice, 1);
    assert_eq!(resumed.checkpoint(), twice.checkpoint());
    // Real hero melee into buffed Valkeng, rather than a hostile PET attacking
    // itself. Misses can occur; the saved proc stream changes only after an
    // eligible positive incoming contact delivers actual retaliation.
    let rng = twice.state().puppetmaster_trial_runtime;
    assert!(send(
        &mut twice,
        Command::SelectHostilePet {
            owner: instance::MENTOR_ACTOR,
            generation
        }
    ));
    for _ in 0..1200 {
        if twice.state().puppetmaster_trial_runtime != rng {
            break;
        }
        if twice.state().player_action_blocked() {
            step(&mut twice, 1);
            continue;
        }
        send(&mut twice, Command::Attack);
        step(&mut twice, 1);
        assert!(
            twice.state().health.hp > 0,
            "surviving real retaliation fixture"
        );
    }
    assert_ne!(
        twice.state().puppetmaster_trial_runtime,
        rng,
        "actual hero-to-Valkeng melee must advance saved retaliation RNG"
    );
    assert_eq!(
        twice.state().inventory.count(Item::PuppetmasterTestimony),
        0
    );
    assert!(twice.state().puppetmaster_instance.active());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_trial_runtime_paid_receipts_reject_wrong_generation_and_unavailable_restore() {
    let (_, prepared) = prepare(false);
    let mut host = start(prepared.clone());
    let paid = wait_paid(&mut host, prepared);
    let checkpoint = host.checkpoint();
    assert!(
        world(false).restore(checkpoint.clone()).is_err(),
        "active runtime cannot restore through old136/content-unavailable authority"
    );
    let mut invalid = paid.clone();
    let attempt = paid.puppetmaster_instance.binding().unwrap().attempt;
    invalid.puppetmaster_trial_effects = Default::default();
    assert!(invalid
        .puppetmaster_trial_effects
        .bind_attempt(
            attempt,
            paid.puppetmaster_trial_effects.player_key().unwrap(),
            paid.pets.hostile().generation() + 1
        )
        .unwrap());
    assert!(invalid.validate().is_err());
    assert!(host
        .preflight_restore(crate::checkpoint(&(invalid.clone())))
        .is_err());
    assert_eq!(
        host.checkpoint(),
        checkpoint.clone(),
        "negative restore cannot modify actual paid state"
    );
    invalid = paid.clone();
    assert!(invalid.puppetmaster_trial.boss.cancel());
    assert!(
        invalid.validate().is_err(),
        "a real paid PET channel cannot lose its matching Boss receipt"
    );
    invalid = paid.clone();
    assert!(invalid.pets.hostile_mut().cancel_action());
    assert!(
        invalid.validate().is_err(),
        "a paid Boss receipt cannot survive deletion of its real PET channel"
    );
    invalid = paid.clone();
    assert_eq!(invalid.pets.hostile_mut().restore_mp(1), 1);
    assert!(
        invalid.validate().is_err(),
        "pending Continue cannot refund actual Valkeng MP above the captured paid balance"
    );
    let mut absent = paid.clone();
    absent.puppetmaster_trial_runtime = Default::default();
    assert!(host
        .preflight_restore(crate::checkpoint(&(absent.clone())))
        .is_err());
    assert_eq!(capture(&host, paid.clone()), paid.clone());
}

#[test]
fn puppetmaster_trial_runtime_actual_defeat_clears_channels_without_rewards_or_refund_and_continues_inside(
) {
    let (home, prepared) = prepare(true);
    let mut host = start(prepared.clone());
    assert!(send(&mut host, Command::Disengage));
    let before_mp = host.state().pets.hostile().mp();
    for _ in 0..6000 {
        if !host.state().puppetmaster_trial.progress.running() {
            break;
        }
        step(&mut host, 1);
    }
    assert_eq!(
        host.state().health.hp,
        0,
        "actual hostile contacts must defeat the1HP starting fixture"
    );
    assert_eq!(
        host.state().puppetmaster_trial.progress.phase(),
        Phase::Lost
    );
    assert_eq!(
        host.state().puppetmaster_trial.progress.reason(),
        Reason::Defeat
    );
    assert!(host.state().puppetmaster_trial.progress.inside());
    assert!(host.state().puppetmaster_trial.boss.pet_pending().is_none());
    assert!(host
        .state()
        .puppetmaster_trial
        .boss
        .owner_pending()
        .is_none());
    assert!(host.state().pets.hostile().pending().is_none());
    assert!(host.state().pets.hostile().mp() <= before_mp);
    assert_eq!(host.state().wallet, prepared.wallet);
    assert_eq!(host.state().inventory, prepared.inventory);
    assert_eq!(host.state().progression, prepared.progression);
    assert_eq!(
        host.state().career.xp_of(Job::Puppetmaster),
        prepared.career.xp_of(Job::Puppetmaster)
    );
    assert!(!host.state().puppetmaster_trial.progress.completed());
    let terminal = capture(&host, prepared.clone());
    terminal.validate().unwrap();
    let profile = Profile::new("RuntimeDefeat".into()).unwrap();
    let root = directory("defeat");
    let store = Store::new(&root, &profile).unwrap();
    let first = Journal::new(&profile, home.clone()).unwrap();
    store.commit(None, &first).unwrap();
    let entered = first.enter_instance(home, prepared.clone()).unwrap();
    store.commit(Some(first.revision()), &entered).unwrap();
    let lost = entered.checkpoint(terminal.clone()).unwrap();
    store.commit(Some(entered.revision()), &lost).unwrap();
    let loaded = store.load().unwrap().unwrap();
    let mut resumed = restore(loaded.active());
    let before = resumed.state().puppetmaster_trial.progress;
    step(&mut resumed, 180);
    assert_eq!(resumed.state().puppetmaster_trial.progress, before);
    assert_eq!(resumed.state().health.hp, 0);
    assert!(resumed.state().puppetmaster_instance.active());
    assert_eq!(resumed.state().wallet, prepared.wallet);
    assert_eq!(resumed.state().inventory, prepared.inventory);
    fs::remove_dir_all(root).unwrap();
}
