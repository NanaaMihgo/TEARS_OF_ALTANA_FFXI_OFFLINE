//! PSR138/122 persistence and actual195 adoption. Cap, AF/trial completion and
//! study below are explicitly seeded domain eligibility, not human earned play
//! or actual WS combat proof. Metadata/arrival fixtures are not a road walk.
use super::puppetmaster_damage_record_tests::{at_level, capture, old132, rehash, temporary};
use super::puppetmaster_trial_instance_record_tests::invited136;
use super::puppetmaster_trial_source_record_tests::station_world_source;
use crate::{
    identity::CharacterEntry,
    journal::{Journal, Store},
    save::{
        self, SaveStore, Snapshot, PUPPETMASTER_STRINGING_SIZE, PUPPETMASTER_TRIAL_RUNTIME_SIZE,
    },
    Host,
};
use std::{fs, path::Path, sync::Arc};
use world_core::{
    area::Definition,
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::{ChangeContext, Job},
    puppetmaster_stringing::{self as psr, Action},
    puppetmaster_trial::{
        progress::{Attempt, Outcome},
        MENTOR_ACTOR,
    },
    puppetmaster_trial_instance as instance,
};

pub(super) fn eligible137() -> Snapshot {
    let mut saved = invited136();
    assert!(saved.puppetmaster_trial_runtime.adopt());
    // Pure-domain completed independent trial fixture. The real native combat
    // and checked report have independent acceptance tests; no such claim here.
    assert!({
        let portable_data = saved.data_mut();
        portable_data.puppetmaster_trial.admit_attempt(
            Attempt {
                number: 1,
                scene: instance::SCENE,
                population: instance::derived_population(),
                owner: MENTOR_ACTOR,
            },
            &mut portable_data.inventory,
            portable_data.storage,
        )
    }
    .unwrap());
    assert!(saved.puppetmaster_trial.progress.engage());
    assert!(saved.puppetmaster_trial.progress.observe(Outcome {
        player_alive: true,
        owner_hp: 0,
        owner_max_hp: 100,
        valkeng_alive: false,
    }));
    assert!(saved.puppetmaster_trial.leave_attempt().unwrap());
    assert!({
        let portable_data = saved.data_mut();
        portable_data.puppetmaster_trial.report(
            &mut portable_data.career,
            portable_data.stars,
            portable_data.puppetmaster_rewards,
            portable_data.puppetmaster_toolkit,
        )
    }
    .unwrap());
    saved = at_level(saved.clone(), 75, true);
    saved.clock = world_core::clock::WorldClock::decode(1000).unwrap();
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &137u32.to_le_bytes());
    saved
}
fn issued138() -> Snapshot {
    let mut saved = eligible137();
    assert!(saved.puppetmaster_stringing.adopt());
    // Explicit issued/study receipt fixture, not the paid source action.
    assert!(saved.puppetmaster_stringing.issue().unwrap());
    assert!(saved.inventory.add(Item::InfernoClaws, 1));
    for event in 101..=117 {
        assert!(saved.puppetmaster_stringing.credit(event, None));
    }
    saved.validate().unwrap();
    saved
}
fn station() -> Authority {
    station_world_source()
        .with_puppetmaster_trial_runtime_content(true)
        .unwrap()
        .with_puppetmaster_stringing_content(true)
        .unwrap()
}
fn backups(root: &Path) -> usize {
    fs::read_dir(root)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
        .count()
}
fn action(host: &mut Host, action: Action) -> Result<bool, String> {
    let bytes = Request {
        sequence: host.next_sequence(),
        command: Command::PuppetmasterStringing(action),
    }
    .encode()
    .unwrap();
    assert_eq!(bytes[9], 195);
    assert_eq!(bytes[20], action as u8);
    host.receive(&bytes)
}
fn load(root: &Path, areas: Vec<Definition>) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(root);
    let graph = crate::connections::puppetmaster_stringing_test_graph(areas);
    let mut host = Host::with_connections(
        station(),
        entry.gate(),
        SaveStore::new(root, world_core::campaign::SOUTHERN_SAN_DORIA),
        Arc::new(graph),
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}

#[test]
fn puppetmaster_stringing_save138_prefix_empty_absence_downgrade_and_canonical_receipts() {
    let old = eligible137();
    let original = old.encode();
    assert_eq!(Snapshot::decode(&original).unwrap(), old.clone());
    let mut adopted = old.clone();
    assert!(adopted.puppetmaster_stringing.adopt());
    let encoded = adopted.encode();
    assert_eq!(encoded.len(), PUPPETMASTER_STRINGING_SIZE);
    assert_eq!(&encoded[8..12], &138u32.to_le_bytes());
    assert_eq!(
        &encoded[12..PUPPETMASTER_TRIAL_RUNTIME_SIZE - 8],
        &original[12..original.len() - 8]
    );
    assert_eq!(Snapshot::decode(&encoded).unwrap(), adopted.clone());
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(137)).is_err());
    let mut explicit_empty = original[..original.len() - 8].to_vec();
    explicit_empty.extend([0; psr::RECORD_SIZE]);
    explicit_empty.extend([0; 8]);
    explicit_empty[8..12].copy_from_slice(&138u32.to_le_bytes());
    rehash(&mut explicit_empty);
    let empty = Snapshot::decode(&explicit_empty).unwrap();
    assert_eq!(empty.clone(), old.clone());
    assert_eq!(empty.encode(), original);
    assert!(!empty.puppetmaster_stringing.adopted());
    assert_eq!(empty.inventory.count(Item::InfernoClaws), 0);
    let at = PUPPETMASTER_TRIAL_RUNTIME_SIZE - 8;
    for offset in [0, 4, 8, 16, 17, 20, 23, 36, 127] {
        let mut bad = encoded.clone();
        bad[at + offset] ^= 0x40;
        rehash(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "PSR offset {offset}");
    }
    let mut tail = encoded.clone();
    tail.push(0);
    assert!(Snapshot::decode(&tail).is_err());
    let issued = issued138();
    let mut future = issued.clone();
    assert!({
        let portable_data = future.data_mut();
        portable_data
            .puppetmaster_stringing
            .credit(portable_data.clock.ticks() + 2, None)
    });
    assert!(future.validate().is_err());
    let mut no_receipt = issued.clone();
    no_receipt.puppetmaster_stringing = Default::default();
    // Nyzul Isle drops the same claws, with no receipt of the workshop.
    no_receipt.validate().unwrap();
    let mut no_toolkit = issued.clone();
    no_toolkit.puppetmaster_toolkit = Default::default();
    assert!(no_toolkit.validate().is_err());
}

#[test]
fn puppetmaster_stringing_actual195_all_visited_audit_backup_cas_and_cold_continue() {
    let root = temporary("stringing-actual195");
    let mut entry = CharacterEntry::load(&root);
    entry.create("StringVisits".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    // Historical unqualified133 visit, before PTK ownership. Only the active
    // domain eligibility fixture has since obtained the independent prerequisites.
    let mut old = old132();
    assert!(old.puppetmaster_damage.adopt());
    old.zone = 42;
    let old_host = super::beastmaster_record_tests::source_authority(old.clone(), true);
    old = capture(&old_host, old.clone());
    let field_area = old_host.state().area.as_ref().unwrap().as_ref().clone();
    let station_area = station().state().area.as_ref().unwrap().as_ref().clone();
    let active = eligible137();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let arrival = first.arrive(old.clone(), active.clone()).unwrap();
    let first = first.travel(old.clone(), arrival).unwrap();
    let original = first.checkpoint(active.clone()).unwrap().first_commit();
    let before_worlds = original.visited_worlds().collect::<Vec<_>>();
    assert_eq!(before_worlds.len(), 2);
    assert_eq!(
        before_worlds
            .iter()
            .filter(|s| s.puppetmaster_toolkit.adopted())
            .count(),
        1
    );
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &original).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &121u32.to_le_bytes());
    // Explicit empty122 carries complete138 records but grants no adoption or
    // item. Its ordinary instance trailer remains exact and has no active slot.
    let mut empty122 = bytes[..48].to_vec();
    empty122[8..12].copy_from_slice(&122u32.to_le_bytes());
    for old in &before_worlds {
        empty122.extend(old.encode_extended(138));
    }
    empty122.extend(&bytes[bytes.len() - 24..bytes.len() - 8]);
    empty122.extend([0; 8]);
    rehash(&mut empty122);
    fs::write(store.path(), &empty122).unwrap();
    let empty = store.load().unwrap().unwrap();
    assert_eq!(empty.active(), active.clone());
    assert!(empty
        .visited_worlds()
        .all(|s| !s.puppetmaster_stringing.used()));
    fs::write(store.path(), &bytes).unwrap();
    let mut changed_binding = field_area.binding();
    changed_binding.area_source ^= 1;
    let changed = Definition::new_with_spawn(
        changed_binding,
        field_area.actors().to_vec(),
        field_area.spawn().unwrap(),
    )
    .unwrap();
    for areas in [
        vec![station_area.clone()],
        vec![station_area.clone(), changed],
        vec![station_area.clone(), field_area.clone(), field_area.clone()],
    ] {
        let (_entry, mut host) = load(&root, areas);
        let before = host.checkpoint();
        assert!(action(&mut host, Action::Adopt).is_err());
        assert_eq!(host.checkpoint(), before.clone());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(backups(&root), 0);
    }
    let areas = vec![station_area, field_area];
    let (_entry, mut stale) = load(&root, areas.clone());
    let stale_before = stale.checkpoint();
    let competing = original.checkpoint(active.clone()).unwrap();
    store.commit(Some(original.revision()), &competing).unwrap();
    let latest_bytes = fs::read(store.path()).unwrap();
    assert!(action(&mut stale, Action::Adopt).is_err());
    assert_eq!(stale.checkpoint(), stale_before.clone());
    assert_eq!(fs::read(store.path()).unwrap(), latest_bytes);
    assert_eq!(backups(&root), 0);
    let (_entry, mut host) = load(&root, areas.clone());
    let before = host.checkpoint();
    assert!(action(&mut host, Action::Adopt).unwrap());
    let mut expected = before.clone();
    expected.puppetmaster_stringing.adopt();
    assert_eq!(host.checkpoint(), expected.clone());
    let upgraded = store.load().unwrap().unwrap();
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &122u32.to_le_bytes());
    let trailer = 48 + 2 * PUPPETMASTER_STRINGING_SIZE;
    assert_eq!(&upgraded_bytes[trailer..trailer + 4], b"PIS1");
    assert_eq!(&upgraded_bytes[trailer + 8..trailer + 16], &[0; 8]);
    for offset in [0, 4, 8, 12] {
        let mut malformed = upgraded_bytes.clone();
        malformed[trailer + offset] ^= 0x40;
        rehash(&mut malformed);
        fs::write(store.path(), &malformed).unwrap();
        assert!(store.load().is_err(), "122 trailer offset {offset}");
    }
    fs::write(store.path(), &upgraded_bytes).unwrap();
    assert_eq!(upgraded.revision(), competing.revision() + 1);
    for (before, after) in before_worlds.into_iter().zip(upgraded.visited_worlds()) {
        let mut expected = before.clone();
        if expected.puppetmaster_toolkit.adopted() && expected.puppetmaster_rewards.starter_earned()
        {
            expected.puppetmaster_stringing.adopt();
        }
        assert_eq!(after, expected.clone());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        competing.revision(),
        save::fingerprint(&latest_bytes)
    ));
    assert_eq!(fs::read(backup).unwrap(), latest_bytes);
    assert_eq!(backups(&root), 1);
    assert!(!action(&mut host, Action::Adopt).unwrap());
    assert_eq!(host.checkpoint(), expected.clone());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    assert_eq!(backups(&root), 1);
    let (_entry, cold) = load(&root, areas);
    assert_eq!(cold.checkpoint(), host.checkpoint());
    let mut absent_entry = CharacterEntry::load(&root);
    let mut absent = Host::new(
        station_world_source()
            .with_puppetmaster_trial_runtime_content(true)
            .unwrap(),
        absent_entry.gate(),
        SaveStore::new(&root, active.zone),
    );
    assert!(absent.continue_character(&mut absent_entry).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_stringing_two_disk_continues_travel_and_paid_issue_serial_preserve_history() {
    let root = temporary("stringing-history");
    let saved = issued138();
    let profile = crate::identity::Profile::new("StringHistory".into()).unwrap();
    let journal = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root, &profile).unwrap();
    let legacy = SaveStore::new(&root, saved.zone);
    store.commit(None, &journal).unwrap();
    legacy.write(saved.clone()).unwrap();
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), saved.clone());
    assert_eq!(legacy.read().unwrap(), saved.clone());
    let mut authority = station();
    authority
        .restore(crate::checkpoint(&(first.active())))
        .unwrap();
    assert_eq!(capture(&authority, saved.clone()), saved.clone());
    let original_bytes = fs::read(store.path()).unwrap();
    let mut regressed = saved.clone();
    regressed.puppetmaster_stringing = Default::default();
    assert!(regressed.inventory.remove(Item::InfernoClaws, 1));
    assert!(first.checkpoint(regressed.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original_bytes);
    let mut same_serial_rewind = saved.clone();
    let mut rewind = saved.puppetmaster_stringing.encode().unwrap();
    rewind[18..20].copy_from_slice(&16u16.to_le_bytes());
    same_serial_rewind.puppetmaster_stringing = psr::Field::decode(&rewind).unwrap();
    same_serial_rewind.validate().unwrap();
    assert!(first.checkpoint(same_serial_rewind.clone()).is_err());

    // Explicit receipt recovery domain case. Actual paid15000 action is tested
    // independently; serial, not net wallet delta, authenticates this reset.
    let mut reissued = saved.clone();
    assert!(reissued.inventory.remove(Item::InfernoClaws, 1));
    assert!(reissued.puppetmaster_stringing.issue().unwrap());
    assert!(reissued.inventory.add(Item::InfernoClaws, 1));
    assert!(reissued.puppetmaster_stringing.credit(118, None));
    assert_eq!(reissued.puppetmaster_stringing.issue_serial(), 2);
    assert_eq!(reissued.puppetmaster_stringing.points(), 1);
    reissued.validate().unwrap();
    let transaction = first.checkpoint(reissued.clone()).unwrap();
    store.commit(Some(first.revision()), &transaction).unwrap();
    legacy.write(reissued.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), reissued.clone());
    assert_eq!(legacy.read().unwrap(), reissued.clone());
    assert!(!reissued.puppetmaster_stringing.credit(118, None));
    assert_eq!(
        second.active(),
        reissued.clone(),
        "same event cannot replay after Continue"
    );
    assert_eq!(reissued.wallet, saved.wallet);
    assert_eq!(reissued.health, saved.health);
    assert_eq!(reissued.magic, saved.magic);
    assert_eq!(reissued.tactical, saved.tactical);
    let mut target = super::puppetmaster_trial_source_record_tests::old134();
    target.zone = 42;
    let destination = super::beastmaster_record_tests::source_authority(target.clone(), true);
    target = capture(&destination, target.clone());
    let arrival = second.arrive(reissued.clone(), target.clone()).unwrap();
    assert_eq!(
        arrival.puppetmaster_stringing,
        reissued.puppetmaster_stringing
    );
    assert_eq!(arrival.inventory, reissued.inventory);
    assert_eq!(arrival.wallet, reissued.wallet);
    let traveled = second.travel(reissued.clone(), arrival.clone()).unwrap();
    store.commit(Some(second.revision()), &traveled).unwrap();
    assert_eq!(store.load().unwrap().unwrap().active(), arrival);

    let mut learned = reissued.clone();
    for event in 119..=367 {
        assert!(learned.puppetmaster_stringing.credit(event, None));
    }
    assert!(learned.puppetmaster_stringing.temporary());
    assert!(learned.puppetmaster_stringing.report());
    assert!(!learned.puppetmaster_stringing.report());
    let learned_field = learned.puppetmaster_stringing;
    assert!(learned.inventory.remove(Item::InfernoClaws, 1));
    assert!(learned.puppetmaster_stringing.issue().unwrap());
    assert!(learned.inventory.add(Item::InfernoClaws, 1));
    assert!(learned.puppetmaster_stringing.permanent());
    assert_eq!(
        learned.puppetmaster_stringing.points(),
        learned_field.points()
    );
    assert_eq!(
        learned.puppetmaster_stringing.last_credit_tick(),
        learned_field.last_credit_tick()
    );
    let rules = world_core::job_content::rules_for(learned.career).unwrap();
    assert!(learned
        .career
        .change_main(
            Job::Warrior,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            rules
        )
        .unwrap());
    psr::validate_context(
        learned.puppetmaster_stringing,
        learned.career,
        learned.inventory,
        learned.puppetmaster_rewards,
        learned.puppetmaster_trial,
        learned.puppetmaster_toolkit,
    )
    .unwrap();
    assert!(learned.puppetmaster_stringing.permanent());
    // A stored copy remains owned; a second carried copy has no valid receipt.
    let mut stored = saved.clone();
    assert!({
        let portable_data = stored.data_mut();
        portable_data
            .storage
            .transfer(&mut portable_data.inventory, Item::InfernoClaws, 1, 1, true)
    });
    stored.validate().unwrap();
    assert!(stored.inventory.add(Item::InfernoClaws, 1));
    assert!(stored.validate().is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_stringing_labelled_ko_recovery_adapter_and_exp_loss_keep_earned_study() {
    let root = temporary("stringing-ko-history");
    let mut dead = issued138();
    assert_eq!(dead.tactical.amount(), 0);
    // Labelled KO eligibility fixture: this does not claim an enemy killed the
    // player. Exercise the actual recovery primitive after a real Respawn intent.
    dead.health.hp = 0;
    dead.validate().unwrap();
    let profile = crate::identity::Profile::new("StringKO".into()).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    let journal = Journal::new(&profile, dead.clone()).unwrap().first_commit();
    store.commit(None, &journal).unwrap();
    let cold = store.load().unwrap().unwrap();
    let mut authority = station();
    authority
        .restore(crate::checkpoint(&(cold.active())))
        .unwrap();
    let packet = Request {
        sequence: authority.next_sequence(),
        command: Command::Respawn,
    }
    .encode()
    .unwrap();
    assert!(authority.receive(&packet).unwrap());
    assert_eq!(authority.state().health.hp, 0, "intent cannot heal locally");
    // Trusted recovery adapter only; checked home terrain/loading is covered by
    // the ordinary home-return suite, not manufactured by this stationary test.
    let recovered = crate::snapshot_checkpoint(
        &(authority.recovered_checkpoint().unwrap()),
        dead.zone,
        crate::saved_camera(&(dead.clone())),
    );
    assert!(recovered.health.hp > 0);
    assert_eq!(
        recovered.puppetmaster_stringing,
        dead.puppetmaster_stringing
    );
    assert_eq!(recovered.inventory, dead.inventory);
    assert_eq!(recovered.wallet, dead.wallet);
    assert_eq!(
        recovered.career, dead.career,
        "current recovery charges no EXP"
    );
    let candidate = cold.checkpoint(recovered.clone()).unwrap();
    store.commit(Some(cold.revision()), &candidate).unwrap();
    let legacy = SaveStore::new(&root, recovered.zone);
    legacy.write(recovered.clone()).unwrap();
    let continued = store.load().unwrap().unwrap().active();
    assert_eq!(continued, recovered.clone());
    assert_eq!(legacy.read().unwrap(), recovered.clone());
    let mut restored = station();
    restored.restore(crate::checkpoint(&(continued))).unwrap();
    assert_eq!(capture(&restored, continued.clone()), continued);

    // The public EXP-loss primitive is separate from current Respawn rules.
    // Its legitimate level loss must not erase the historical issue receipt.
    let mut level_lost = recovered.clone();
    let rules = world_core::job_content::rules_for(level_lost.career).unwrap();
    assert_eq!(level_lost.career.lose_experience(1, rules).unwrap(), 1);
    assert_eq!(
        world_core::melee_skills::career_level(level_lost.career),
        74
    );
    let caps = level_lost.resource_caps();
    level_lost.health.hp = level_lost.health.hp.min(caps.hp);
    level_lost.magic.clamp_to_cap(caps.mp);
    {
        let portable_data = level_lost.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    level_lost.validate().unwrap();
    restored
        .restore(crate::checkpoint(&(level_lost.clone())))
        .unwrap();
    assert_eq!(
        restored.state().puppetmaster_stringing,
        recovered.puppetmaster_stringing
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_stringing_owned_inferno_actual409_pending_pair_and_recovery_continue() {
    use super::puppetmaster_damage_record_tests::{send, step};
    use super::puppetmaster_master_actions_record_tests::{approach, field, select};
    let root = temporary(&format!(
        "stringing-inferno409-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    // Explicitly seeded issued/study eligibility; the equip, physical approach,
    // encounter, paired attack and its elapsed recovery below are actual inputs.
    let mut saved = issued138();
    saved.zone = world_core::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == 151)
        .unwrap()
        .scene;
    saved.health.hp = saved.resource_caps().hp - 19;
    saved.tactical.normal_impact(true, 1, 480);
    assert!(saved.tactical.amount() > 0);
    let mut host = field(saved.clone());
    assert!(send(
        &mut host,
        Command::EquipWeapon(Some(Item::InfernoClaws))
    ));
    approach(&mut host);
    select(&mut host);
    assert!(send(&mut host, Command::Engage));
    assert!(send(&mut host, Command::Attack));
    let pending = capture(&host, saved.clone());
    pending.validate().unwrap();
    let pair = pending.practice.unwrap();
    assert!(pair.active());
    assert_eq!(
        (
            pair.hands(),
            pair.cycle_ticks,
            pair.player_swing,
            pair.cooldown
        ),
        (2, 409, Some(0), 409)
    );
    assert_eq!(pending.inventory.weapon, Some(Item::InfernoClaws));
    assert_eq!(pending.puppetmaster_stringing, saved.puppetmaster_stringing);
    let profile = crate::identity::Profile::new("InfernoPair".into()).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    let legacy = SaveStore::new(&root, pending.zone);
    let journal = Journal::new(&profile, pending.clone())
        .unwrap()
        .first_commit();
    store.commit(None, &journal).unwrap();
    legacy.write(pending.clone()).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &122u32.to_le_bytes()
    );
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), pending.clone());
    assert_eq!(legacy.read().unwrap(), pending.clone());
    let mut resumed = field(first.active());
    assert!(resumed.checkpoint() == host.checkpoint());
    select(&mut resumed);

    // Keep the actual catalog high priest in range. Its native5000HP pool
    // survives the real pair; neither HP nor a contact/cadence is injected.
    assert_eq!(pending.practice.unwrap().enemy_hp, 5000);
    step(&mut host, 15);
    step(&mut resumed, 15);
    assert!(host.checkpoint() == resumed.checkpoint());
    assert_eq!(host.state().practice.unwrap().player_swing, Some(15));
    step(&mut host, 6);
    step(&mut resumed, 6);
    assert!(host.checkpoint() == resumed.checkpoint());
    assert_eq!(host.state().practice.unwrap().player_swing, Some(21));
    step(&mut host, 39);
    step(&mut resumed, 39);
    assert!(host.checkpoint() == resumed.checkpoint());
    let recovery = capture(&host, pending.clone());
    let pair = recovery.practice.unwrap();
    assert!(pair.active());
    assert_eq!(pair.player_swing, None);
    assert_eq!(
        (pair.hands(), pair.cycle_ticks, pair.cooldown),
        (2, 409, 349)
    );
    assert!(pair.enemy_hp > 0);
    assert!(
        pair.enemy_hp < pending.practice.unwrap().enemy_hp,
        "actual Inferno pair must deliver positive contact damage"
    );
    assert_eq!(
        recovery.puppetmaster_stringing,
        pending.puppetmaster_stringing
    );
    assert_eq!(recovery.inventory, pending.inventory);
    assert_eq!(recovery.wallet, pending.wallet);
    assert!(recovery.health.hp <= pending.health.hp);
    assert_eq!(recovery.magic, pending.magic);
    recovery.validate().unwrap();
    let transaction = first.checkpoint(recovery.clone()).unwrap();
    store.commit(Some(first.revision()), &transaction).unwrap();
    legacy.write(recovery.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), recovery.clone());
    assert_eq!(legacy.read().unwrap(), recovery.clone());
    let mut second_continue = field(second.active());
    assert!(second_continue.checkpoint() == host.checkpoint());
    select(&mut second_continue);
    assert_eq!(
        second_continue.state().inventory.count(Item::InfernoClaws),
        1
    );
    assert_eq!(second_continue.state().puppetmaster_stringing.points(), 17);
    step(&mut host, 30);
    step(&mut second_continue, 30);
    assert!(second_continue.checkpoint() == host.checkpoint());
    assert_eq!(second_continue.state().practice.unwrap().cooldown, 319);
    assert_eq!(
        second_continue.state().puppetmaster_stringing,
        pending.puppetmaster_stringing
    );
    fs::remove_dir_all(root).unwrap();
}
