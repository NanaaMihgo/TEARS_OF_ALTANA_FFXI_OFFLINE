//! re803: the Abyssea record (AYS1) of save163 in a journal145: chosen only
//! when Abyssea progress is used ("A Journey Begins", Traverser Stones,
//! cruor, stored visitant time, activated confluxes), refused when tampered
//! with or read as an older or unknown version, and every save without it
//! byte-unchanged; it keeps save162's expansion spells beside it.
use super::*;
use world_core::abyssea::{Record, RECORD_SIZE};

fn plain() -> Snapshot {
    let s = crate::save::tests::support_sample();
    s.validate().unwrap();
    s
}

/// The sample after "A Journey Begins" (the first Traverser Stone), some
/// cruor and Abyssea - La Theine's first conflux.
fn abyssea(mut s: Snapshot) -> Snapshot {
    let mut r = Record::default();
    assert!(r.journey_arrived() && r.journey_done() && r.truth_entered());
    r.add_cruor(1_234);
    assert!(r.activate(132, 1));
    r.store(1_500);
    s.abyssea = r;
    s.validate().unwrap();
    s
}

fn fingerprinted(mut bytes: Vec<u8>) -> Vec<u8> {
    let end = bytes.len() - 8;
    let check = crate::save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&check.to_le_bytes());
    bytes
}

fn version(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}

#[test]
fn abyssea_progress_is_a_save163_in_a_journal145_and_others_keep_old_bytes() {
    let plain = plain();
    let plain_bytes = plain.encode();
    assert!(version(&plain_bytes) < crate::save::ABYSSEA_SAVE_VERSION);
    assert_eq!(
        Snapshot::decode(&plain_bytes).unwrap().encode(),
        plain_bytes
    );
    let s = abyssea(plain.clone());
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 163u32.to_le_bytes());
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert_eq!(decoded.abyssea.cruor(), 1_234);
    assert_eq!(decoded.abyssea.stones(), 1);
    assert!(decoded.abyssea.activated(132, 1) && !decoded.abyssea.activated(132, 2));
    // AYS1 closes the tail, after the all-zero XSP1 and XGS1 slots (no
    // expansion spell or skill here), re802's all-zero CWQ1 slot and the
    // all-zero JPT1 slot.
    let ays_at = bytes.len() - 8 - 4 - RECORD_SIZE;
    assert_eq!(&bytes[ays_at..ays_at + 4], b"AYS1");
    let xsp_at = ays_at - crate::save::EXPANSION_SPELLS_TAIL;
    assert!(bytes[xsp_at..ays_at].iter().all(|b| *b == 0));
    let cwq_at = xsp_at - world_core::crystal_war::RECORD_SIZE;
    assert!(bytes[cwq_at..xsp_at].iter().all(|b| *b == 0));
    let jpt_at = cwq_at - world_core::job_points::RECORD_SIZE;
    assert!(bytes[jpt_at..cwq_at].iter().all(|b| *b == 0));
    // Tampering is refused: magic, revision, unknown quest progress, too
    // many stones, a reserved byte, an unknown conflux bit, time over the
    // cap, a non-zero byte in the unused XSP1 slot.
    for (at, v) in [
        (ays_at, b'X'),
        (ays_at + 4, 2),
        (ays_at + 8, 3),
        (ays_at + 9, 9),
        (ays_at + 10, 4),
        (ays_at + 11, 1),
        (ays_at + 17, 0xff),
        (ays_at + 21, 1),
        (ays_at + 39, 1),
        (xsp_at + 2, 1),
    ] {
        let mut bad = bytes.clone();
        bad[at] = v;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // Read as a save162 (an older build's newest layout) or as re802's 161
    // or an unknown 165 it is refused (re810: 164 is save163 with AYA1).
    for v in [crate::save::EXPANSION_SPELLS_SAVE_VERSION, 161, 164, 165] {
        let mut other = bytes.clone();
        other[8..12].copy_from_slice(&v.to_le_bytes());
        assert!(Snapshot::decode(&fingerprinted(other)).is_err(), "{v}");
    }
    // An all-zero AYS1 slot in a save163 is noncanonical.
    let mut empty = bytes.clone();
    empty[ays_at..ays_at + RECORD_SIZE].fill(0);
    assert!(Snapshot::decode(&fingerprinted(empty)).is_err());
    // The journal is a journal145 and round-trips; journal144 and re802's
    // 143 (and an unknown 147) refuse it.
    let profile = Profile::new("JourneyBegins".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 145u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(s.zone).unwrap(), &s);
    for v in [143u32, 144, 147] {
        let mut older = encoded.clone();
        older[8..12].copy_from_slice(&v.to_le_bytes());
        assert!(Journal::decode(&older).is_err(), "journal{v}");
    }
    let old = Journal::new(&profile, plain).unwrap().first_commit();
    assert!(version(&old.encode().unwrap()) < 145);
}

#[test]
fn abyssea_progress_keeps_a_save162_record_beside_it() {
    // A save162 (a Matre Bell in the bag) loads byte-unchanged; Abyssea
    // progress then makes it a save163 that keeps the item beside AYS1.
    let mut s = plain();
    assert!(s.inventory.add(world_core::inventory::Item::MatreBell, 1));
    s.validate().unwrap();
    let old = s.encode();
    assert_eq!(old[8..12], 162u32.to_le_bytes());
    let up = Snapshot::decode(&old).unwrap();
    assert_eq!(up.encode(), old);
    let up = abyssea(up);
    let new = up.encode();
    assert_eq!(new[8..12], 163u32.to_le_bytes());
    let back = Snapshot::decode(&new).unwrap();
    assert_eq!(back, up);
    assert_eq!(
        back.inventory.count(world_core::inventory::Item::MatreBell),
        1
    );
    // Spending everything back to an empty record falls back to save162.
    let mut gone = back;
    gone.abyssea = Record::default();
    gone.validate().unwrap();
    assert_eq!(version(&gone.encode()), 162);
}

#[test]
fn held_atma_are_a_save164_in_a_journal146_and_abyssea_alone_stays_save163() {
    use world_core::abyssea::ATMA_RECORD_SIZE;
    // re810: Abyssea progress without atma keeps re803's save163 bytes.
    let s = abyssea(plain());
    let ays = s.encode();
    assert_eq!(version(&ays), 163);
    // An atma (and the Lunar Abyssite) make it a save164: AYS1 then AYA1.
    let mut a = s.clone();
    assert!(a.abyssea.gain_atma(1) && a.abyssea.gain_lunar());
    a.validate().unwrap();
    let bytes = a.encode();
    assert_eq!(version(&bytes), crate::save::ATMA_SAVE_VERSION);
    assert_eq!(bytes.len(), ays.len() + ATMA_RECORD_SIZE);
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back, a);
    assert_eq!(back.encode(), bytes);
    assert!(back.abyssea.has_atma(1) && back.abyssea.lunar() == 1);
    let aya_at = bytes.len() - 8 - 4 - ATMA_RECORD_SIZE;
    let ays_at = aya_at - RECORD_SIZE;
    assert_eq!(&bytes[aya_at..aya_at + 4], b"AYA1");
    assert_eq!(bytes[ays_at..aya_at], ays[ays_at..ays_at + RECORD_SIZE]);
    // Tampering is refused: magic, revision, an unknown Lunar Abyssite, a
    // reserved byte, an unknown atma, an all-zero AYA1.
    for (at, v) in [
        (aya_at, b'X'),
        (aya_at + 4, 2),
        (aya_at + 8, 8),
        (aya_at + 10, 1),
        (aya_at + 31, 0x80),
    ] {
        let mut bad = bytes.clone();
        bad[at] = v;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    let mut empty = bytes.clone();
    empty[aya_at..aya_at + ATMA_RECORD_SIZE].fill(0);
    assert!(Snapshot::decode(&fingerprinted(empty)).is_err());
    // Read as a save163 (an older build's newest layout) it is refused.
    let mut older = bytes.clone();
    older[8..12].copy_from_slice(&163u32.to_le_bytes());
    assert!(Snapshot::decode(&fingerprinted(older)).is_err());
    // An atma-only record (no other Abyssea field) still writes AYS1's magic.
    let mut only = plain();
    only.abyssea = Record::default();
    assert!(only.abyssea.gain_atma(2));
    only.validate().unwrap();
    let ob = only.encode();
    assert_eq!(version(&ob), 164);
    assert_eq!(Snapshot::decode(&ob).unwrap(), only);
    // The journal is a journal146 and round-trips; journal145 refuses it.
    let profile = Profile::new("AtmaHolder".into()).unwrap();
    let journal = Journal::new(&profile, a.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 146u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(a.zone).unwrap(), &a);
    for v in [144u32, 145, 147] {
        let mut older = encoded.clone();
        older[8..12].copy_from_slice(&v.to_le_bytes());
        assert!(Journal::decode(&older).is_err(), "journal{v}");
    }
    // Abyssea progress alone keeps journal145.
    let plain_abyssea = Journal::new(&profile, s).unwrap().first_commit();
    assert_eq!(version(&plain_abyssea.encode().unwrap()), 145);
}
