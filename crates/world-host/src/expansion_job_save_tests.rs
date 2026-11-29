//! re795: the expansion job record (XJ2) of save158 in a journal140:
//! chosen only when Geomancer or Rune Fencer is unlocked, restored with the
//! career inside the body decode, refused when tampered with or read as an
//! older version, and every save without it byte-unchanged.
use super::*;
use world_core::jobs::{ChangeContext, Job, EXPANSION_RECORD};

fn context() -> ChangeContext {
    ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    }
}

fn plain() -> Snapshot {
    let s = crate::save::tests::support_sample();
    s.validate().unwrap();
    s
}

/// The sample with Geomancer unlocked and 1,234 Geomancer EXP banked (the
/// main job is changed to Geomancer to earn it, then back).
fn expanded(mut s: Snapshot) -> Snapshot {
    let main = s.career.main().unwrap();
    let rules = world_core::job_content::rules_for(s.career).unwrap();
    assert!(s.career.unlock_expansion_job(Job::Geomancer));
    assert!(!s.career.unlock_expansion_job(Job::Geomancer), "held once");
    assert!(s
        .career
        .change_main(Job::Geomancer, context(), rules)
        .unwrap());
    s.career.award(1_234, rules).unwrap();
    assert!(s.career.change_main(main, context(), rules).unwrap());
    assert_eq!(s.career.xp_of(Job::Geomancer), 1_234);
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
fn an_unlocked_expansion_job_is_a_save158_in_a_journal140_and_others_keep_old_bytes() {
    let plain = plain();
    let plain_bytes = plain.encode();
    let plain_version = u32::from_le_bytes(plain_bytes[8..12].try_into().unwrap());
    assert!(plain_version < crate::save::EXPANSION_JOBS_SAVE_VERSION);
    // Unused: the predecessor bytes, and a fresh decode round-trips them.
    assert_eq!(
        Snapshot::decode(&plain_bytes).unwrap().encode(),
        plain_bytes
    );
    let s = expanded(plain.clone());
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 158u32.to_le_bytes());
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert!(decoded.career.job_unlocked(Job::Geomancer));
    assert!(!decoded.career.job_unlocked(Job::RuneFencer));
    assert_eq!(decoded.career.xp_of(Job::Geomancer), 1_234);
    // XJ2 closes the tail, after the all-zero RMT1 slot (retail merits are
    // unused here) and the MOG1 slot.
    let xj2_at = bytes.len() - 8 - 4 - EXPANSION_RECORD;
    assert_eq!(&bytes[xj2_at..xj2_at + 4], b"XJ2\0");
    let rmt_at = xj2_at - world_core::retail_merits::RECORD_SIZE;
    assert!(bytes[rmt_at..xj2_at].iter().all(|b| *b == 0));
    let mog_at = rmt_at - world_core::mog_house::RECORD_SIZE;
    assert_eq!(&bytes[mog_at..mog_at + 4], b"MOG1");
    // Tampering is refused: magic, revision, job-order identity, an unknown
    // unlock bit, a Geomancer EXP word without its unlock, and a non-zero
    // byte in the unused RMT1 slot.
    for at in [xj2_at, xj2_at + 4, xj2_at + 9, rmt_at + 3] {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    let mut unknown = bytes.clone();
    unknown[xj2_at + 16] |= 4;
    assert!(Snapshot::decode(&fingerprinted(unknown)).is_err());
    let mut locked = bytes.clone();
    locked[xj2_at + 16] = 0;
    assert!(
        Snapshot::decode(&fingerprinted(locked)).is_err(),
        "EXP without unlock"
    );
    // Read as a save157 (an older build's newest layout) it is refused.
    let mut older = bytes.clone();
    older[8..12].copy_from_slice(&crate::save::RETAIL_MERITS_SAVE_VERSION.to_le_bytes());
    assert!(Snapshot::decode(&fingerprinted(older)).is_err());
    let mut newer = bytes.clone();
    newer[8..12].copy_from_slice(&159u32.to_le_bytes());
    assert!(Snapshot::decode(&fingerprinted(newer)).is_err());
    // The journal is a journal140 and round-trips; a journal139 refuses it.
    let profile = Profile::new("ExpansionJobs".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 140u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(s.zone).unwrap(), &s);
    let mut j139 = encoded.clone();
    j139[8..12].copy_from_slice(&139u32.to_le_bytes());
    assert!(Journal::decode(&j139).is_err());
    // A journal without an unlocked expansion job is not a journal140.
    let old = Journal::new(&profile, plain.clone())
        .unwrap()
        .first_commit();
    assert!(u32::from_le_bytes(old.encode().unwrap()[8..12].try_into().unwrap()) < 140);
}

#[test]
fn expansion_jobs_need_their_unlock_and_keep_used_retail_merits_beside_them() {
    // A held expansion job without its unlock is refused by the snapshot.
    let s = plain();
    let rules = world_core::job_content::rules_for(s.career).unwrap();
    let mut locked = s.clone();
    assert!(!locked
        .career
        .change_main(Job::RuneFencer, context(), rules)
        .unwrap());
    assert_eq!(locked.career, s.career, "a locked job is not changed to");
    // XJ2 with nothing unlocked and no EXP is never written, and is refused.
    let mut empty = s.career;
    assert!(empty
        .restore_expansion(&s.career.encode_expansion())
        .is_err());
    // An old save upgrades: it loads byte-unchanged, and unlocking Rune
    // Fencer later makes it a save158 that keeps used retail merits.
    let old = s.encode();
    let mut up = Snapshot::decode(&old).unwrap();
    assert_eq!(up.encode(), old);
    up.merits.retail.activate();
    up.merits.retail.grant_points(3);
    world_core::retail_merit_books::project(world_core::retail_books!(up.data_mut()));
    let with_merits = up.encode();
    assert_eq!(with_merits[8..12], 157u32.to_le_bytes());
    assert!(up.career.unlock_expansion_job(Job::RuneFencer));
    up.validate().unwrap();
    let new = up.encode();
    assert_eq!(new[8..12], 158u32.to_le_bytes());
    let back = Snapshot::decode(&new).unwrap();
    assert_eq!(back, up);
    assert_eq!(back.merits.retail.points(), 3);
    assert!(back.career.job_unlocked(Job::RuneFencer));
    // The save157 prefix is the save158's, up to its tail records.
    let xj2_at = new.len() - 8 - 4 - EXPANSION_RECORD;
    assert_eq!(new[12..xj2_at], with_merits[12..xj2_at]);
}
