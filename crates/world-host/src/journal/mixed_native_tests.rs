use super::*;
use crate::mixed_native_record_tests::{files, history, Temporary};

#[test]
fn mixed_journal_used_history_refuses_commit_without_touching_profile_journal_or_backup() {
    let root = Temporary::new();
    let mut entry = crate::identity::CharacterEntry::load(&root.0);
    entry.create("MixedCarryHistory".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let profile_path = root.0.join("characters.roster");
    let profile_bytes = fs::read(&profile_path).unwrap();
    let profile_backup = profile_path.with_extension("verified-before-mixed.bak");
    fs::write(&profile_backup, &profile_bytes).unwrap();
    let snapshot = crate::save::tests::sample();
    let journal = Journal::new(&profile, snapshot.clone()).unwrap();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    let backup = store.path().with_extension("verified-before-mixed.bak");
    fs::write(&backup, &bytes).unwrap();
    let before = files(&root.0);
    let mut candidate = journal.clone();
    candidate.records[0].mixed = history();
    candidate.revision += 1;
    let value = candidate.clone();
    assert!(candidate.validate().is_err());
    assert!(store.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(candidate, value);
    assert_eq!(files(&root.0), before);
    assert_eq!(fs::read(&backup).unwrap(), bytes);
    assert_eq!(fs::read(&profile_path).unwrap(), profile_bytes);
    assert_eq!(fs::read(&profile_backup).unwrap(), profile_bytes);
    assert_eq!(
        crate::identity::CharacterEntry::load(&root.0)
            .view()
            .profile
            .as_ref(),
        Some(&profile)
    );
    assert_eq!(store.load().unwrap().unwrap(), journal);
    let mut used = snapshot.clone();
    used.mixed = history();
    assert!(Journal::new(&profile, used.clone()).is_err());
    assert!(journal.checkpoint(used).is_err());
    assert_eq!(journal.active(), snapshot);
    // An unused incoming record cannot erase an unsupported live bundle.
    let mut held = journal.clone();
    held.records[0].mixed = history();
    let held_before = held.clone();
    assert!(held.checkpoint(snapshot).is_err());
    assert_eq!(held, held_before);
}

#[test]
fn mixed_arrival_refuses_source_destination_and_visited_history_without_discarding_any_bundle() {
    let profile = Profile::new("MixedCarryArrival".into()).unwrap();
    let source = crate::save::tests::sample();
    let mut target = source.clone();
    target.zone = source.zone + 1;
    let journal = Journal::new(&profile, source.clone()).unwrap();
    let mut used_source = source.clone();
    used_source.mixed = history();
    let source_before = used_source.clone();
    assert!(journal.arrive(used_source.clone(), target.clone()).is_err());
    assert_eq!(used_source, source_before);
    let mut used_target = target.clone();
    used_target.mixed = history();
    let target_before = used_target.clone();
    assert!(journal.arrive(source.clone(), used_target.clone()).is_err());
    assert_eq!(used_target, target_before);
    let incoming = journal.arrive(source.clone(), target).unwrap();
    let mut visited = journal.travel(source.clone(), incoming).unwrap();
    visited
        .records
        .iter_mut()
        .find(|r| r.zone == source.zone)
        .unwrap()
        .mixed = history();
    let before = visited.clone();
    assert!(visited.arrive(visited.active(), source).is_err());
    assert_eq!(visited, before);
}

use crate::mixed_native_record_tests::{area_sample, area_sample_at, bound_history};

#[test]
fn mixed_journal129_disk_continue_refuses_corruption_and_regression() {
    let root = Temporary::new();
    let profile = Profile::new("MixedContinue".into()).unwrap();
    let mut used = area_sample();
    used.mixed = bound_history(&used);
    let journal = Journal::new(&profile, used.clone()).unwrap();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &129u32.to_le_bytes());
    // Disk Continue: the loaded journal equals the committed one exactly.
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded, journal);
    assert_eq!(loaded.active(), used);
    assert_eq!(loaded.encode().unwrap(), bytes);
    // Corruption is refused without rewriting the file.
    let mut bad = bytes.clone();
    bad[HEADER + 20] ^= 1;
    fs::write(store.path(), &bad).unwrap();
    assert!(store.load().is_err());
    assert_eq!(fs::read(store.path()).unwrap(), bad);
    fs::write(store.path(), &bytes).unwrap();
    // An unused record can never erase the used history.
    assert!(journal.checkpoint(area_sample()).is_err());
    assert_eq!(store.load().unwrap().unwrap(), journal);
    // Predecessor journals keep their exact format.
    let plain = Journal::new(&profile, area_sample()).unwrap();
    let plain_bytes = plain.encode().unwrap();
    assert_ne!(&plain_bytes[8..12], &129u32.to_le_bytes());
    assert_eq!(Journal::decode(&plain_bytes).unwrap(), plain);
}

#[test]
fn mixed_journal129_travel_carries_character_history_and_keeps_world_history() {
    let profile = Profile::new("MixedTravel".into()).unwrap();
    let mut home = area_sample_at(42);
    home.mixed = bound_history(&home);
    let journal = Journal::new(&profile, home.clone()).unwrap();
    // Core departure releases the world-bound TP book before travel.
    let mut outgoing = home.clone();
    outgoing.mixed.tp.depart();
    let destination = area_sample_at(43);
    let incoming = journal.arrive(outgoing.clone(), destination).unwrap();
    assert!(incoming.mixed.used(), "character history travels");
    assert_eq!(incoming.mixed.tp.world(), None);
    let travelled = journal.travel(outgoing.clone(), incoming.clone()).unwrap();
    let bytes = travelled.encode().unwrap();
    assert_eq!(&bytes[8..12], &129u32.to_le_bytes());
    let decoded = Journal::decode(&bytes).unwrap();
    assert_eq!(decoded, travelled);
    assert!(decoded.record(42).unwrap().mixed.used());
    assert!(decoded.record(43).unwrap().mixed.used());
    // Return home: the visited record supplies world-local history; nothing
    // is resurrected or erased.
    let back = decoded
        .arrive(decoded.active(), decoded.record(42).unwrap().clone())
        .unwrap();
    assert!(back.mixed.used());
    assert_eq!(back.mixed.owners, decoded.record(42).unwrap().mixed.owners);
    let returned = decoded.travel(decoded.active(), back).unwrap();
    assert_eq!(
        Journal::decode(&returned.encode().unwrap()).unwrap(),
        returned
    );
}

#[test]
fn bard_rewards_save146_and_journal129_round_trip_and_never_regress() {
    use world_core::artifact_chains::Piece;
    let plain = area_sample();
    let predecessor = plain.encode();
    // Rewards only: save146 with an empty mixed envelope.
    let mut earned = plain.clone();
    assert!(earned.bard_rewards.claim(Piece::Weapon));
    let bytes = earned.encode();
    assert_eq!(&bytes[8..12], &146u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), earned);
    // Rewards plus used mixed history: save146 carrying the envelope.
    let mut both = earned.clone();
    both.mixed = bound_history(&both);
    let both_bytes = both.encode();
    assert_eq!(&both_bytes[8..12], &146u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&both_bytes).unwrap(), both);
    // Predecessors stay byte-exact.
    assert_eq!(plain.encode(), predecessor);
    assert_eq!(Snapshot::decode(&predecessor).unwrap(), plain);
    // Journal129 frames the save146 record and refuses claim regression.
    let profile = Profile::new("BardRewards".into()).unwrap();
    let journal = Journal::new(&profile, earned.clone()).unwrap();
    let encoded = journal.encode().unwrap();
    assert_eq!(&encoded[8..12], &129u32.to_le_bytes());
    assert_eq!(Journal::decode(&encoded).unwrap(), journal);
    assert!(
        journal.checkpoint(plain.clone()).is_err(),
        "claims never regress"
    );
    let mut more = earned.clone();
    assert!(more.bard_rewards.claim(Piece::Feet));
    assert!(journal.checkpoint(more).is_ok());
    // A corrupt rewards record is refused.
    let mut bad = bytes.clone();
    let at = crate::save::AMBIENT_SIZE - 8 + 9;
    bad[at] = 0xff;
    let end = bad.len() - 8;
    let check = crate::save::fingerprint(&bad[..end]);
    bad[end..].copy_from_slice(&check.to_le_bytes());
    assert!(Snapshot::decode(&bad).is_err());
}

#[test]
fn utsusemi_save147_and_journal129_round_trip_and_expire_back_to_predecessors() {
    use world_core::ninja_shadows::Tier;
    let plain = area_sample();
    let predecessor = plain.encode();
    // Shadows only: save147 with an all-zero BRW1 and an empty envelope.
    let mut shaded = plain.clone();
    assert!(shaded.ninja_shadows.cast(Tier::Ni));
    let bytes = shaded.encode();
    assert_eq!(&bytes[8..12], &147u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), shaded);
    // Shadows plus Bard claims and used mixed history in one save147.
    let mut all = shaded.clone();
    assert!(all
        .bard_rewards
        .claim(world_core::artifact_chains::Piece::Weapon));
    all.mixed = bound_history(&all);
    let all_bytes = all.encode();
    assert_eq!(&all_bytes[8..12], &147u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&all_bytes).unwrap(), all);
    // A pending ninjutsu alone (paid recast, no image yet) also needs save147.
    let mut casting = plain.clone();
    assert!(casting
        .ninja_runtime
        .begin(world_core::ninja_runtime::Quote {
            native: world_core::ninja_shadows::ICHI,
            casting: 240,
            recast: 1800,
        })
        .unwrap());
    let casting_bytes = casting.encode();
    assert_eq!(&casting_bytes[8..12], &147u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&casting_bytes).unwrap(), casting);
    // An ended image returns to the exact predecessor selection and bytes.
    let mut ended = shaded.clone();
    ended.ninja_shadows.clear();
    assert_eq!(ended.encode(), predecessor);
    assert_eq!(Snapshot::decode(&predecessor).unwrap(), plain);
    // Journal129 frames save147; shadows are state, not monotonic history.
    let profile = Profile::new("Utsusemi".into()).unwrap();
    let journal = Journal::new(&profile, shaded.clone()).unwrap();
    let encoded = journal.encode().unwrap();
    assert_eq!(Journal::decode(&encoded).unwrap(), journal);
    assert!(journal.checkpoint(plain.clone()).is_ok());
    // A corrupt image is refused.
    let mut bad = bytes.clone();
    let at = crate::save::AMBIENT_SIZE - 8 + world_core::bard_rewards::RECORD_SIZE + 9;
    bad[at] = 9;
    let end = bad.len() - 8;
    let check = crate::save::fingerprint(&bad[..end]);
    bad[end..].copy_from_slice(&check.to_le_bytes());
    assert!(Snapshot::decode(&bad).is_err());
}

#[test]
fn blue_book_alone_selects_save147_and_round_trips() {
    let plain = area_sample();
    let mut blue = plain.clone();
    let foot = world_core::blue_catalog::BLUE_MAGIC[0].native;
    assert!(blue.blue_book.learn(foot).unwrap());
    let bytes = blue.encode();
    assert_eq!(&bytes[8..12], &147u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), blue);
    // An unused book keeps the exact predecessor bytes.
    assert_eq!(
        plain.encode(),
        Snapshot::decode(&plain.encode()).unwrap().encode()
    );
    let profile = Profile::new("Blue".into()).unwrap();
    let journal = Journal::new(&profile, blue.clone()).unwrap();
    assert_eq!(
        Journal::decode(&journal.encode().unwrap()).unwrap(),
        journal
    );
}

#[test]
fn phantom_roll_alone_selects_save147_and_round_trips() {
    let plain = area_sample();
    let mut rolled = plain.clone();
    assert!(rolled.corsair_roll.roll(2, 4));
    let bytes = rolled.encode();
    assert_eq!(&bytes[8..12], &147u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), rolled);
    let profile = Profile::new("Corsair".into()).unwrap();
    let journal = Journal::new(&profile, rolled.clone()).unwrap();
    assert_eq!(
        Journal::decode(&journal.encode().unwrap()).unwrap(),
        journal
    );
}

#[test]
fn key_items_alone_select_save147_and_round_trip() {
    let plain = area_sample();
    let mut held = plain.clone();
    assert!(held
        .key_items
        .grant(world_core::key_items::KeyItem::MapOfNorg));
    let bytes = held.encode();
    assert_eq!(&bytes[8..12], &147u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), held);
    let profile = Profile::new("Keys".into()).unwrap();
    let journal = Journal::new(&profile, held.clone()).unwrap();
    assert_eq!(
        Journal::decode(&journal.encode().unwrap()).unwrap(),
        journal
    );
}

#[test]
fn scholar_arts_alone_select_save147_and_round_trip() {
    let plain = area_sample();
    let mut arts = plain.clone();
    assert!(arts.scholar_state.enter(world_core::scholar::Arts::Dark));
    let bytes = arts.encode();
    assert_eq!(&bytes[8..12], &147u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), arts);
}

/// Chains of Promathia progress at `completed` with the key items its steps
/// grant (through the line's own completion; no hand-assembled bytes).
fn promathia(
    completed: u8,
) -> (
    world_core::mission_line::PromathiaProgress,
    world_core::key_items::KeyItems,
) {
    let mut progress = world_core::mission_line::PromathiaProgress::default();
    let mut keys = world_core::key_items::KeyItems::default();
    let fields = world_core::battlefield::Ledger::default();
    while progress.completed() < completed {
        assert!(progress.complete(&mut keys, &fields).unwrap());
    }
    (progress, keys)
}

#[test]
fn promathia_progress_selects_save148_journal130_and_round_trips() {
    let plain = area_sample();
    let mut cop = plain.clone();
    (cop.cop, cop.key_items) = promathia(2);
    let bytes = cop.encode();
    assert_eq!(&bytes[8..12], &148u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), cop);
    // save148 is the save147 tail plus exactly COP1 and BCF2.
    let mut keys_only = plain.clone();
    keys_only.key_items = cop.key_items;
    let tail147 = keys_only.encode();
    assert_eq!(&tail147[8..12], &147u32.to_le_bytes());
    assert_eq!(bytes.len(), tail147.len() + 32);
    let at = tail147.len() - 12;
    assert_eq!(bytes[..8], tail147[..8]);
    assert_eq!(bytes[12..at], tail147[12..at]);
    assert_eq!(&bytes[at..at + 8], b"FFXICOP1");
    assert_eq!(bytes[at + 8], 2);
    assert_eq!(bytes[at + 16..at + 32], [0; 16], "unused BCF2");
    // Unused Promathia records keep the exact predecessor bytes and versions.
    assert_eq!(
        &plain.encode()[8..12],
        &Snapshot::decode(&plain.encode()).unwrap().encode()[8..12]
    );
    assert_eq!(
        keys_only.encode(),
        Snapshot::decode(&tail147).unwrap().encode()
    );
    // A tampered COP1 (beyond the line) or a forged 148 header on a 147 body refuse.
    let mut beyond = bytes.clone();
    beyond[at + 8] = 6;
    assert!(Snapshot::decode(&beyond).is_err());
    let mut forged = tail147.clone();
    forged[8..12].copy_from_slice(&148u32.to_le_bytes());
    assert!(Snapshot::decode(&forged).is_err());
    // journal130 carries it; journal129 stays for every other tail.
    let profile = Profile::new("Promathia".into()).unwrap();
    let journal = Journal::new(&profile, cop.clone()).unwrap();
    let encoded = journal.encode().unwrap();
    assert_eq!(&encoded[8..12], &130u32.to_le_bytes());
    assert_eq!(Journal::decode(&encoded).unwrap(), journal);
    let older = Journal::new(&profile, keys_only.clone())
        .unwrap()
        .encode()
        .unwrap();
    assert_eq!(&older[8..12], &129u32.to_le_bytes());
    // A journal129 header cannot carry a save148 record, nor journal130 none.
    let mut downgraded = encoded.clone();
    downgraded[8..12].copy_from_slice(&129u32.to_le_bytes());
    assert!(Journal::decode(&downgraded).is_err());
    let mut upgraded = older.clone();
    upgraded[8..12].copy_from_slice(&130u32.to_le_bytes());
    assert!(Journal::decode(&upgraded).is_err());
}

/// Treasures of Aht Urhgan progress at `completed` with the key items its
/// steps grant (through the line's own completion; no hand-assembled bytes).
fn aht_urhgan(
    completed: u8,
) -> (
    world_core::mission_line::AhtUrhganProgress,
    world_core::key_items::KeyItems,
) {
    let mut progress = world_core::mission_line::AhtUrhganProgress::default();
    let mut keys = world_core::key_items::KeyItems::default();
    let fields = world_core::battlefield::Ledger::default();
    while progress.completed() < completed {
        assert!(progress.complete(&mut keys, &fields).unwrap());
    }
    (progress, keys)
}

#[test]
fn aht_urhgan_progress_selects_save149_journal131_and_migrates_from_save148() {
    let plain = area_sample();
    // A save148 (Chains of Promathia 1-2) written by the 27B format.
    let mut cop = plain.clone();
    (cop.cop, cop.key_items) = promathia(2);
    let save148 = cop.encode();
    assert_eq!(&save148[8..12], &148u32.to_le_bytes());
    let profile = Profile::new("AhtUrhgan".into()).unwrap();
    let journal130 = Journal::new(&profile, cop.clone())
        .unwrap()
        .encode()
        .unwrap();
    assert_eq!(&journal130[8..12], &130u32.to_le_bytes());
    // It loads unchanged and re-encodes to the same bytes (migration in).
    let loaded = Snapshot::decode(&save148).unwrap();
    assert_eq!(loaded.encode(), save148);
    assert_eq!(
        Journal::decode(&journal130).unwrap().encode().unwrap(),
        journal130
    );
    // Mission 1 on that character selects save149: the save148 tail plus
    // exactly AHT1 and BCF4, every earlier byte (COP1 included) kept.
    let mut aht = loaded.clone();
    let (progress, keys) = aht_urhgan(1);
    aht.aht = progress;
    for k in keys.held() {
        aht.key_items.grant(k);
    }
    let bytes = aht.encode();
    assert_eq!(&bytes[8..12], &149u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), aht);
    let mut keys_only = loaded.clone();
    keys_only.key_items = aht.key_items;
    let tail148 = keys_only.encode();
    assert_eq!(&tail148[8..12], &148u32.to_le_bytes());
    assert_eq!(bytes.len(), tail148.len() + 32);
    let at = tail148.len() - 12;
    assert_eq!(bytes[..8], tail148[..8]);
    assert_eq!(bytes[12..at], tail148[12..at]);
    assert_eq!(&bytes[at - 32..at - 24], b"FFXICOP1", "COP1 kept in place");
    assert_eq!(&bytes[at..at + 8], b"FFXIAHT1");
    assert_eq!(bytes[at + 8], 1);
    assert_eq!(bytes[at + 16..at + 32], [0; 16], "unused BCF4");
    // A fresh character's mission 1 alone also selects save149 (zero COP1).
    let mut fresh = plain.clone();
    (fresh.aht, fresh.key_items) = aht_urhgan(1);
    let fresh_bytes = fresh.encode();
    assert_eq!(&fresh_bytes[8..12], &149u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&fresh_bytes).unwrap(), fresh);
    // Unused Aht Urhgan records keep every older version and byte.
    assert_eq!(
        plain.encode(),
        Snapshot::decode(&plain.encode()).unwrap().encode()
    );
    assert_eq!(&plain.encode()[8..12], &area_sample().encode()[8..12]);
    // Tampering refuses: beyond the line, a branch bit, a used BCF4 header,
    // a forged 149 header on a 148 body, a 148 header on a 149 body.
    // Each tamper is re-signed, so the refusal is the record's own.
    let sign = |mut b: Vec<u8>| {
        let end = b.len() - 8;
        let check = fingerprint(&b[..end]);
        b[end..].copy_from_slice(&check.to_le_bytes());
        b
    };
    assert_eq!(sign(bytes.clone()), bytes);
    let beyond = world_core::mission_line::AHT_URHGAN.len() as u8 + 1;
    for (offset, value) in [(at + 8, beyond), (at + 9, 1), (at + 15, 1)] {
        let mut t = bytes.clone();
        t[offset] = value;
        assert!(Snapshot::decode(&sign(t)).is_err(), "{offset}");
    }
    let mut ledger = bytes.clone();
    ledger[at + 16..at + 24].copy_from_slice(b"FFXIBCF4");
    assert!(Snapshot::decode(&sign(ledger)).is_err());
    let mut forged = tail148.clone();
    forged[8..12].copy_from_slice(&149u32.to_le_bytes());
    assert!(Snapshot::decode(&sign(forged)).is_err());
    let mut down = bytes.clone();
    down[8..12].copy_from_slice(&148u32.to_le_bytes());
    assert!(Snapshot::decode(&sign(down)).is_err());
    // journal131 carries it; journal130 and 129 stay for the older tails.
    let journal = Journal::new(&profile, aht.clone()).unwrap();
    let encoded = journal.encode().unwrap();
    assert_eq!(&encoded[8..12], &131u32.to_le_bytes());
    assert_eq!(Journal::decode(&encoded).unwrap(), journal);
    assert_eq!(sign(encoded.clone()), encoded);
    let mut downgraded = encoded.clone();
    downgraded[8..12].copy_from_slice(&130u32.to_le_bytes());
    assert!(Journal::decode(&sign(downgraded)).is_err());
    let mut upgraded = journal130.clone();
    upgraded[8..12].copy_from_slice(&131u32.to_le_bytes());
    assert!(Journal::decode(&sign(upgraded)).is_err());
}

fn windurst_experiment_legacy149() -> Snapshot {
    use world_core::other_nations::Nation;
    let mut saved = crate::save::tests::sample();
    saved.other_nations.adopt(Nation::Windurst).unwrap();
    assert!(saved.other_nations.accept(Nation::Windurst));
    assert_eq!(
        saved.other_nations.perform_step(Nation::Windurst),
        Some(world_core::other_nations::Performed::Advanced)
    );
    (saved.aht, saved.key_items) = aht_urhgan(1);
    saved.validate().unwrap();
    saved
}

#[test]
fn windurst_experiment_save151_journal133_preserve_legacy_and_reject_downgrades() {
    let legacy = windurst_experiment_legacy149();
    let old = legacy.encode();
    assert_eq!(&old[8..12], &149u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
    let profile = Profile::new("HorutotoCodec".into()).unwrap();
    let previous = Journal::new(&profile, legacy.clone()).unwrap();
    let old_journal = previous.encode().unwrap();
    assert_eq!(&old_journal[8..12], &131u32.to_le_bytes());
    assert_eq!(
        Journal::decode(&old_journal).unwrap().encode().unwrap(),
        old_journal
    );

    let mut adopted = legacy.clone();
    let nations = adopted.other_nations;
    assert!(adopted.windurst_experiment.adopt(nations));
    let bytes = adopted.encode();
    assert_eq!(&bytes[8..12], &151u32.to_le_bytes());
    assert_eq!(
        bytes.len(),
        old.len() + world_core::windurst_experiment::RECORD_SIZE
    );
    let at = old.len() - 12; // optional mixed length0, then checksum8
    assert_eq!(&bytes[..8], &old[..8]);
    assert_eq!(
        &bytes[12..at],
        &old[12..at],
        "entire predecessor body/tail preserved"
    );
    assert_eq!(&bytes[at..at + 4], b"WHE1");
    assert_eq!(Snapshot::decode(&bytes).unwrap(), adopted);
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(144)).is_err());
    let journal = previous.checkpoint(adopted.clone()).unwrap();
    let encoded = journal.encode().unwrap();
    assert_eq!(&encoded[8..12], &133u32.to_le_bytes());
    assert_eq!(Journal::decode(&encoded).unwrap(), journal);
    assert!(
        journal.checkpoint(legacy.clone()).is_err(),
        "used history cannot be erased"
    );

    let sign = |mut b: Vec<u8>| {
        let end = b.len() - 8;
        let check = fingerprint(&b[..end]);
        b[end..].copy_from_slice(&check.to_le_bytes());
        b
    };
    for offset in [at + 4, at + 8, at + 9, at + 10, at + 11, at + 16] {
        let mut corrupt = bytes.clone();
        corrupt[offset] ^= 0x80;
        assert!(Snapshot::decode(&sign(corrupt)).is_err(), "offset {offset}");
    }
    let mut old_header = bytes.clone();
    old_header[8..12].copy_from_slice(&149u32.to_le_bytes());
    assert!(Snapshot::decode(&sign(old_header)).is_err());
    let mut down = encoded.clone();
    down[8..12].copy_from_slice(&131u32.to_le_bytes());
    assert!(Journal::decode(&sign(down)).is_err());
    let mut fake_upgrade = old_journal;
    fake_upgrade[8..12].copy_from_slice(&133u32.to_le_bytes());
    assert!(Journal::decode(&sign(fake_upgrade)).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut unused = adopted;
    unused.windurst_experiment = Default::default();
    assert_eq!(unused.encode(), old, "unused predecessor bytes stay exact");
}

#[test]
fn windurst_experiment_portable_phases_keys_and_examined_mask_survive_disk_and_world_journal() {
    use world_core::windurst_experiment::{Examination, State as Experiment};
    let profile = Profile::new("HorutotoCarry".into()).unwrap();
    let mut saved = windurst_experiment_legacy149();
    let nations = saved.other_nations;
    saved.windurst_experiment.adopt(nations);
    saved.windurst_experiment.begin_search(nations, 3);
    let mut nations = saved.other_nations;
    let mut keys = saved.key_items;
    let mut experiment = saved.windurst_experiment;
    assert_eq!(
        experiment.examine(&mut nations, &mut keys, 0).unwrap(),
        Examination::Intact
    );
    saved.windurst_experiment = experiment;
    let bytes = saved.encode();
    let mut cold = Snapshot::decode(&bytes).unwrap();
    assert_eq!(cold.windurst_experiment.selected(), Some(3));
    assert_eq!(cold.windurst_experiment.examined(), 1);
    assert_eq!(cold.encode(), bytes);

    let mut destination = saved.clone();
    destination.zone += 1;
    destination.windurst_experiment = Default::default(); // actual fresh destination
    let journal = Journal::new(&profile, saved.clone()).unwrap();
    let arrival = journal.arrive(saved.clone(), destination).unwrap();
    assert_eq!(arrival.windurst_experiment, experiment);
    let traveled = journal.travel(saved, arrival).unwrap();
    assert!(traveled
        .records
        .iter()
        .all(|r| r.windurst_experiment == experiment));
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    store.commit(Some(journal.revision()), &traveled).unwrap();
    assert_eq!(store.load().unwrap().unwrap(), traveled);

    // Exact item+stage ownership remains coupled after cold decode. A stale
    // or repeated report cannot replay advancement or duplicate the key.
    experiment = cold.windurst_experiment;
    nations = cold.other_nations;
    keys = cold.key_items;
    assert_eq!(
        experiment.examine(&mut nations, &mut keys, 3).unwrap(),
        Examination::Obtained
    );
    cold.windurst_experiment = experiment;
    cold.other_nations = nations;
    cold.key_items = keys;
    let mut cold = Snapshot::decode(&cold.encode()).unwrap();
    assert!(cold
        .key_items
        .has(world_core::key_items::KeyItem::CrackedManaOrb));
    experiment = cold.windurst_experiment;
    nations = cold.other_nations;
    keys = cold.key_items;
    assert!(experiment.report(&mut nations, &mut keys).unwrap());
    cold.windurst_experiment = experiment;
    cold.other_nations = nations;
    cold.key_items = keys;
    assert!(!experiment.report(&mut nations, &mut keys).unwrap());
    assert_eq!(Snapshot::decode(&cold.encode()).unwrap(), cold);
    let mut orphan = cold.clone();
    orphan
        .key_items
        .grant(world_core::key_items::KeyItem::CrackedManaOrb);
    assert!(orphan.validate().is_err());
    assert!(orphan.encode_mixed_save().is_err());
    assert_eq!(
        Experiment::decode(&experiment.encode().unwrap()).unwrap(),
        experiment
    );
}

#[test]
fn windurst_experiment_gameplay_versions_coexist_with_unchanged_presentation_wrappers() {
    use crate::presentation::{Capsule, SavedBundle};
    let mut saved = windurst_experiment_legacy149();
    let nations = saved.other_nations;
    assert!(saved.windurst_experiment.adopt(nations));
    let plain = SavedBundle {
        gameplay: saved.clone(),
        presentation: None,
    };
    let encoded = plain.encode().unwrap();
    assert_eq!(&encoded[8..12], &151u32.to_le_bytes());
    assert_eq!(SavedBundle::decode(&encoded).unwrap(), plain);
    let presented = SavedBundle {
        gameplay: saved.clone(),
        presentation: Some(Capsule::new(&saved, 0, vec![1, 2, 3]).unwrap()),
    };
    let encoded = presented.encode().unwrap();
    assert_eq!(
        &encoded[8..12],
        &150u32.to_le_bytes(),
        "existing presentation save wrapper is unchanged"
    );
    let (inner, _) =
        crate::presentation::unwrap(&encoded, b"FFXISAVE", 150, crate::save::MIXED_SAVE_MAX)
            .unwrap();
    assert_eq!(&inner[8..12], &151u32.to_le_bytes());
    assert_eq!(SavedBundle::decode(&encoded).unwrap(), presented);

    let profile = Profile::new("HorutotoWrapped".into()).unwrap();
    let journal = Journal::new(&profile, saved)
        .unwrap()
        .with_presentation(vec![4, 5, 6])
        .unwrap();
    let encoded = journal.encode().unwrap();
    assert_eq!(
        &encoded[8..12],
        &132u32.to_le_bytes(),
        "existing presentation journal wrapper is unchanged"
    );
    let (inner, _) =
        crate::presentation::unwrap(&encoded, b"FFXIJRNL", 132, MIXED_MAX_BYTES).unwrap();
    assert_eq!(&inner[8..12], &133u32.to_le_bytes());
    assert_eq!(Journal::decode(&encoded).unwrap(), journal);
}

#[test]
fn windurst_experiment_return_to_pre_adoption_visited_world_carries_current_history() {
    let profile = Profile::new("HorutotoLegacyWorld".into()).unwrap();
    let source = windurst_experiment_legacy149();
    let mut destination = source.clone();
    destination.zone += 1;
    let initial = Journal::new(&profile, source.clone()).unwrap();
    let arrival = initial.arrive(source.clone(), destination.clone()).unwrap();
    let visited = initial.travel(source.clone(), arrival).unwrap();
    let mut adopted = visited.active();
    let nations = adopted.other_nations;
    adopted.windurst_experiment.adopt(nations);
    let current = visited.checkpoint(adopted.clone()).unwrap();
    assert!(!current
        .record(source.zone)
        .unwrap()
        .windurst_experiment
        .used());
    let before = current.clone();
    assert!(current.checkpoint(destination.clone()).is_err());
    assert!(
        current.arrive(destination, source.clone()).is_err(),
        "live outgoing history cannot be dropped"
    );
    let incoming = current.arrive(adopted.clone(), source).unwrap();
    assert_eq!(incoming.windurst_experiment, adopted.windurst_experiment);
    let returned = current.travel(adopted, incoming).unwrap();
    assert!(returned.active().windurst_experiment.used());
    assert_eq!(
        Journal::decode(&returned.encode().unwrap()).unwrap(),
        returned
    );
    assert_eq!(
        current, before,
        "staged arrival must not mutate the existing journal"
    );
}
