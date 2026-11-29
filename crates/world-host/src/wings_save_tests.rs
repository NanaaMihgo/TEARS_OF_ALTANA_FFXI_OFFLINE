//! re797: the Wings of the Goddess record (WTG1) of save159 in a
//! journal141: chosen only when a Cavernous Maw is registered or a later
//! WotG mission is reached, checked against the key items (the Pure White
//! Feather), refused when tampered with or read as an older version, and
//! every save without it byte-unchanged (a re750 feather holder included).
use super::*;
use world_core::jobs::{Job, EXPANSION_RECORD};
use world_core::key_items::KeyItem;
use world_core::wotg::{Progress, RECORD_SIZE};

fn plain() -> Snapshot {
    let s = crate::save::tests::support_sample();
    s.validate().unwrap();
    s
}

/// The sample after WotG mission 1: the feather, mission 2 and the
/// Batallia Downs maw pair (bit 0) registered.
fn wings(mut s: Snapshot) -> Snapshot {
    s.key_items.grant(KeyItem::PureWhiteFeather);
    s.wotg.complete_mission_one();
    assert!(s.wotg.register(0));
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
fn wotg_progress_is_a_save159_in_a_journal141_and_others_keep_old_bytes() {
    let plain = plain();
    let plain_bytes = plain.encode();
    let plain_version = u32::from_le_bytes(plain_bytes[8..12].try_into().unwrap());
    assert!(plain_version < crate::save::WINGS_SAVE_VERSION);
    assert_eq!(
        Snapshot::decode(&plain_bytes).unwrap().encode(),
        plain_bytes
    );
    // A re750 feather holder (no WTG1) keeps its predecessor version: its
    // current mission is mission 2, implied by the key item.
    let mut feather = plain.clone();
    feather.key_items.grant(KeyItem::PureWhiteFeather);
    feather.validate().unwrap();
    let feather_bytes = feather.encode();
    assert!(u32::from_le_bytes(feather_bytes[8..12].try_into().unwrap()) < 159);
    let back = Snapshot::decode(&feather_bytes).unwrap();
    assert!(!back.wotg.used());
    assert_eq!(
        back.wotg.mission(&back.key_items),
        world_core::wotg::BACK_TO_THE_BEGINNING
    );
    let s = wings(plain.clone());
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 159u32.to_le_bytes());
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert!(decoded.wotg.registered(0) && !decoded.wotg.registered(1));
    // WTG1 closes the tail, after the all-zero XJ2 slot (no expansion job
    // is unlocked here), the all-zero RMT1 slot and the MOG1 slot.
    let wtg_at = bytes.len() - 8 - 4 - RECORD_SIZE;
    assert_eq!(&bytes[wtg_at..wtg_at + 4], b"WTG1");
    let xj2_at = wtg_at - EXPANSION_RECORD;
    assert!(bytes[xj2_at..wtg_at].iter().all(|b| *b == 0));
    let rmt_at = xj2_at - world_core::retail_merits::RECORD_SIZE;
    assert!(bytes[rmt_at..xj2_at].iter().all(|b| *b == 0));
    let mog_at = rmt_at - world_core::mog_house::RECORD_SIZE;
    assert_eq!(&bytes[mog_at..mog_at + 4], b"MOG1");
    // Tampering is refused: magic, revision, an unknown mission, a reserved
    // byte, an unknown maw bit, a non-zero byte in the unused XJ2 slot.
    for (at, v) in [
        (wtg_at, b'X'),
        (wtg_at + 4, 2),
        // re814: missions 6-8 are known; 9 (id 8) is not.
        (wtg_at + 8, 8),
        (wtg_at + 9, 1),
        (wtg_at + 11, 2),
        (wtg_at + 15, 1),
        (xj2_at + 2, 1),
    ] {
        let mut bad = bytes.clone();
        bad[at] = v;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // Read as a save158 (an older build's newest layout) it is refused, as
    // is a save160 (re799: its JPT1 slot is missing) and an unknown save161.
    for version in [crate::save::EXPANSION_JOBS_SAVE_VERSION, 160, 161] {
        let mut other = bytes.clone();
        other[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(
            Snapshot::decode(&fingerprinted(other)).is_err(),
            "{version}"
        );
    }
    // WTG1 without the feather is refused (the record is checked against
    // the restored key items).
    let mut no_feather = s.clone();
    no_feather.key_items = plain.key_items;
    assert!(no_feather.validate().is_err());
    // The journal is a journal141 and round-trips; a journal140 refuses it.
    let profile = Profile::new("WingsOfTheGoddess".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 141u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(s.zone).unwrap(), &s);
    let mut j140 = encoded.clone();
    j140[8..12].copy_from_slice(&140u32.to_le_bytes());
    assert!(Journal::decode(&j140).is_err());
    // A journal without WotG progress is not a journal141.
    let old = Journal::new(&profile, plain.clone())
        .unwrap()
        .first_commit();
    assert!(u32::from_le_bytes(old.encode().unwrap()[8..12].try_into().unwrap()) < 141);
}

#[test]
fn wotg_progress_keeps_an_unlocked_expansion_job_beside_it() {
    // An old save loads byte-unchanged; WotG progress later makes it a
    // save159 that keeps an unlocked Rune Fencer (XJ2) beside WTG1.
    let s = plain();
    let old = s.encode();
    let mut up = Snapshot::decode(&old).unwrap();
    assert_eq!(up.encode(), old);
    assert!(up.career.unlock_expansion_job(Job::RuneFencer));
    up.validate().unwrap();
    let with_job = up.encode();
    assert_eq!(with_job[8..12], 158u32.to_le_bytes());
    let up = wings(up);
    let new = up.encode();
    assert_eq!(new[8..12], 159u32.to_le_bytes());
    let back = Snapshot::decode(&new).unwrap();
    assert_eq!(back, up);
    assert!(back.career.job_unlocked(Job::RuneFencer));
    assert!(back.wotg.registered(0));
    // The save158's XJ2 record is the save159's, just before WTG1.
    let wtg_at = new.len() - 8 - 4 - RECORD_SIZE;
    let xj2_at = with_job.len() - 8 - 4 - EXPANSION_RECORD;
    assert_eq!(
        new[wtg_at - EXPANSION_RECORD..wtg_at],
        with_job[xj2_at..xj2_at + EXPANSION_RECORD]
    );
    assert_eq!(&new[wtg_at - EXPANSION_RECORD..][..4], b"XJ2\0");
    // Progress only grows.
    assert!(!Progress::default().retains_history(up.wotg));
}

#[test]
fn mission_four_status_rides_in_the_reserved_wtg1_byte_of_the_same_save() {
    // re813: mission 4's status is WTG1 byte 9 (zero before re813) and
    // mission 6 a new mission byte value; the save keeps its version (the
    // quest log makes it the CWQ1 save161), older builds refuse both.
    let mut s = plain();
    s.key_items.grant(KeyItem::PureWhiteFeather);
    s.wotg = Progress::verification_seed(3).unwrap();
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 161u32.to_le_bytes());
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back, s);
    assert_eq!(back.wotg.status(), 3);
    assert!(back.wotg.has_ticket(&back.key_items));
    // The WTG1 record holds the status at its byte 9.
    let wtg = bytes
        .windows(4)
        .position(|w| w == b"WTG1")
        .expect("WTG1 in the save");
    assert_eq!(bytes[wtg + 8], world_core::wotg::THE_QUEEN_OF_THE_DANCE);
    assert_eq!(bytes[wtg + 9], 3);
    // A status past 4 is refused.
    let mut bad = bytes.clone();
    bad[wtg + 9] = 5;
    assert!(Snapshot::decode(&fingerprinted(bad)).is_err());
    // Mission 6 current round-trips with status 0; a status beside it is
    // refused.
    let mut keys = s.key_items;
    let mut p = s.wotg;
    let mut cp = p;
    assert_eq!(cp.lion_springs(&keys).unwrap().event, 70);
    p = cp;
    p.arrive(&keys, Some(80), 80).unwrap();
    p.arrive(&keys, Some(80), 80).unwrap();
    p.arrive(&keys, Some(80), 81).unwrap();
    assert_eq!(p.mission(&keys), world_core::wotg::A_TIMESWEPT_BUTTERFLY);
    s.wotg = p;
    s.validate().unwrap();
    let bytes = s.encode();
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back.wotg, s.wotg);
    let wtg = bytes.windows(4).position(|w| w == b"WTG1").unwrap();
    let mut bad = bytes.clone();
    bad[wtg + 9] = 1;
    assert!(Snapshot::decode(&fingerprinted(bad)).is_err());
    keys.take(KeyItem::PureWhiteFeather);
    assert!(p.validate(&keys).is_err());
}

#[test]
fn missions_seven_and_eight_ride_in_the_same_wtg1_and_cwq1() {
    // re814: missions 6-8 are new values of WTG1's mission byte, mission
    // 7's status 0-2 its byte 9 (both refused before re814); Perils of the
    // Griffon's wait and progress ride in CWQ1's San d'Oria bytes after
    // Wrath of the Griffon (zero before re814) and its acceptance in the
    // quest bits; the save stays save161 in journal143.
    use world_core::crystal_war as cw;
    let mut s = plain();
    s.key_items.grant(KeyItem::PureWhiteFeather);
    s.wotg = Progress::purple_seed(1).unwrap();
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 161u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), s);
    let wtg = bytes.windows(4).position(|w| w == b"WTG1").unwrap();
    assert_eq!(
        (bytes[wtg + 8], bytes[wtg + 9]),
        (world_core::wotg::PURPLE_THE_NEW_BLACK, 1)
    );
    let mut bad = bytes.clone();
    bad[wtg + 9] = 3;
    assert!(Snapshot::decode(&fingerprinted(bad)).is_err());
    // Mission 8 current, and Perils of the Griffon accepted.
    let keys = s.key_items;
    let mut p = Progress::purple_seed(2).unwrap();
    p.arrive(&keys, Some(85), 85).unwrap();
    assert_eq!(
        p.mission(&keys),
        world_core::wotg::IN_THE_NAME_OF_THE_FATHER
    );
    let mut log = cw::Log::verification_seed(cw::WRATH_OF_THE_GRIFFON, 3).unwrap();
    log.complete(cw::BOY_AND_THE_BEAST);
    let held = cw::Held {
        day: 9,
        mission_seven_done: true,
        ..cw::Held::default()
    };
    assert!(cw::talk_with(cw::Actor::Rholont, &mut log, held).is_some());
    *p.quests_mut() = log;
    s.wotg = p;
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 161u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), s);
    let cwq = bytes.windows(4).position(|w| w == b"CWQ1").unwrap();
    // Bytes 44-45: the must-zone, the wait and day 9.
    assert_eq!(
        u16::from_le_bytes([bytes[cwq + 44], bytes[cwq + 45]]),
        0x4 | 0x8 | (9 << 4)
    );
    let mut bad = bytes.clone();
    bad[cwq + 44] &= !0x8;
    assert!(Snapshot::decode(&fingerprinted(bad)).is_err());
    let mut bad = bytes.clone();
    bad[wtg + 8] = world_core::wotg::IN_THE_NAME_OF_THE_FATHER + 1;
    assert!(Snapshot::decode(&fingerprinted(bad)).is_err());
}
