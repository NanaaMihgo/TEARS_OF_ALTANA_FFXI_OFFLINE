//! re799: the job point record (JPT1) of save160 in a journal142: chosen
//! only when capacity points, job points or a rank are held, refused when
//! tampered with or read as an older version, and every save without it
//! byte-unchanged.
use super::*;
use world_core::job_points::{Ledger, RECORD_SIZE};
use world_core::jobs::Job;
use world_core::key_items::KeyItem;

fn plain() -> Snapshot {
    let s = crate::save::tests::support_sample();
    s.validate().unwrap();
    s
}

/// The sample with Warrior capacity points, two Warrior job points spent on
/// Berserk Effect (rank 1, then 1 left) and Geomancer capacity points.
fn job_points(mut s: Snapshot) -> Snapshot {
    let mut l = Ledger::default();
    l.add_capacity(Job::Warrior, 30_000 * 2 + 1_234);
    l.raise(Job::Warrior, 1).unwrap();
    l.add_capacity(Job::Geomancer, 777);
    s.merits.job_points = l;
    s.validate().unwrap();
    s
}

fn fingerprinted(mut bytes: Vec<u8>) -> Vec<u8> {
    let end = bytes.len() - 8;
    let check = crate::save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&check.to_le_bytes());
    bytes
}

#[test]
fn job_points_are_a_save160_in_a_journal142_and_others_keep_old_bytes() {
    let plain = plain();
    let plain_bytes = plain.encode();
    assert!(
        u32::from_le_bytes(plain_bytes[8..12].try_into().unwrap())
            < crate::save::JOB_POINTS_SAVE_VERSION
    );
    assert_eq!(
        Snapshot::decode(&plain_bytes).unwrap().encode(),
        plain_bytes
    );
    // The Job Breaker alone (a key item) does not need save160.
    let mut breaker = plain.clone();
    breaker.key_items.grant(KeyItem::JobBreaker);
    breaker.validate().unwrap();
    let breaker_bytes = breaker.encode();
    assert!(u32::from_le_bytes(breaker_bytes[8..12].try_into().unwrap()) < 160);
    assert!(Snapshot::decode(&breaker_bytes)
        .unwrap()
        .key_items
        .has(KeyItem::JobBreaker));
    let s = job_points(plain.clone());
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 160u32.to_le_bytes());
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    let l = decoded.merits.job_points;
    assert_eq!(
        (l.points(Job::Warrior), l.capacity(Job::Warrior)),
        (1, 1_234)
    );
    assert_eq!((l.rank(Job::Warrior, 1), l.spent(Job::Warrior)), (1, 1));
    assert_eq!(l.capacity(Job::Geomancer), 777);
    // JPT1 closes the tail, after the all-zero WTG1 slot (no WotG progress
    // here), the XJ2 and RMT1 slots and the MOG1 slot.
    let jpt_at = bytes.len() - 8 - 4 - RECORD_SIZE;
    assert_eq!(&bytes[jpt_at..jpt_at + 4], b"JPT1");
    let wtg_at = jpt_at - world_core::wotg::RECORD_SIZE;
    assert!(bytes[wtg_at..jpt_at].iter().all(|b| *b == 0));
    let xj2_at = wtg_at - world_core::jobs::EXPANSION_RECORD;
    let rmt_at = xj2_at - world_core::retail_merits::RECORD_SIZE;
    assert!(bytes[rmt_at..wtg_at].iter().all(|b| *b == 0));
    let mog_at = rmt_at - world_core::mog_house::RECORD_SIZE;
    assert_eq!(&bytes[mog_at..mog_at + 4], b"MOG1");
    // Tampering is refused: magic, a capacity or point count (the record's
    // checksum), a rank above 20 behind a fixed checksum, a byte in the
    // unused WTG1 slot.
    for (at, v) in [
        (jpt_at, b'X'),
        (jpt_at + 4, 0xff),
        (jpt_at + 6, 9),
        (jpt_at + 9, 21),
        (wtg_at + 3, 1),
    ] {
        let mut bad = bytes.clone();
        bad[at] = v;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // A record whose checksum is fixed but holds 30,000 capacity points or
    // a rank of 21 is refused too.
    for (offset, v) in [(4usize, [0x30, 0x75]), (8, [21, 0])] {
        let mut b = l.encode();
        b[offset..offset + 2].copy_from_slice(&v);
        let end = RECORD_SIZE - 8;
        let sum = world_core::area::fingerprint(&b[..end]) ^ world_core::job_points::identity();
        b[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(Ledger::decode(&b).is_err(), "offset {offset}");
    }
    // Read as a save159 (an older build's newest layout) it is refused, as
    // is an unknown save161.
    for version in [crate::save::WINGS_SAVE_VERSION, 161] {
        let mut other = bytes.clone();
        other[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(
            Snapshot::decode(&fingerprinted(other)).is_err(),
            "{version}"
        );
    }
    // The journal is a journal142 and round-trips; a journal141 refuses it.
    let profile = Profile::new("JobPoints".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 142u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(s.zone).unwrap(), &s);
    let mut j141 = encoded.clone();
    j141[8..12].copy_from_slice(&141u32.to_le_bytes());
    assert!(Journal::decode(&j141).is_err());
    // A journal without job points is not a journal142.
    let old = Journal::new(&profile, plain.clone())
        .unwrap()
        .first_commit();
    assert!(u32::from_le_bytes(old.encode().unwrap()[8..12].try_into().unwrap()) < 142);
}

#[test]
fn job_points_keep_wotg_progress_beside_them() {
    // An old save loads byte-unchanged; WotG progress makes it a save159,
    // job points later a save160 that keeps WTG1 just before JPT1.
    let s = plain();
    let old = s.encode();
    let mut up = Snapshot::decode(&old).unwrap();
    assert_eq!(up.encode(), old);
    up.key_items.grant(KeyItem::PureWhiteFeather);
    up.wotg.complete_mission_one();
    assert!(up.wotg.register(1));
    up.validate().unwrap();
    let wings = up.encode();
    assert_eq!(wings[8..12], 159u32.to_le_bytes());
    let up = job_points(up);
    let new = up.encode();
    assert_eq!(new[8..12], 160u32.to_le_bytes());
    let back = Snapshot::decode(&new).unwrap();
    assert_eq!(back, up);
    assert!(back.wotg.registered(1));
    let jpt_at = new.len() - 8 - 4 - RECORD_SIZE;
    let wtg_at = wings.len() - 8 - 4 - world_core::wotg::RECORD_SIZE;
    assert_eq!(
        new[jpt_at - world_core::wotg::RECORD_SIZE..jpt_at],
        wings[wtg_at..wtg_at + world_core::wotg::RECORD_SIZE]
    );
    assert_eq!(&new[jpt_at - world_core::wotg::RECORD_SIZE..][..4], b"WTG1");
}
