//! re802: the Crystal War quest log (CWQ1) of save161 in a journal143:
//! chosen only when the log is used, refused when tampered with or read as
//! an older version; a save162 carries its slot (all zero when unused)
//! before XSP1; every other save byte-unchanged.
use super::*;
use world_core::crystal_war::{Key, Log, RECORD_SIZE};
use world_core::key_items::KeyItem;

fn feathered() -> Snapshot {
    let mut s = crate::save::tests::support_sample();
    s.data_mut().key_items.grant(KeyItem::PureWhiteFeather);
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
fn the_quest_log_is_a_save161_in_a_journal143_and_others_keep_old_bytes() {
    // Without a quest log the save keeps its version and bytes.
    let plain = feathered();
    let old = plain.encode();
    assert!(version(&old) < crate::save::CRYSTAL_WAR_SAVE_VERSION);
    assert_eq!(Snapshot::decode(&old).unwrap().encode(), old);
    // The Windurst chain under way.
    let mut s = plain.clone();
    let mut log = Log::default();
    log.grant(Key::GreenRecommendationLetter);
    world_core::crystal_war::talk(world_core::crystal_war::Actor::MiahRiyuh, &mut log).unwrap();
    assert!(log.accepted(world_core::crystal_war::SNAKE_ON_THE_PLAINS));
    *s.data_mut().wotg.quests_mut() = log;
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(version(&bytes), 161);
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert_eq!(decoded.wotg.quests(), log);
    // CWQ1 closes the tail after the all-zero JPT1 and WTG1 slots.
    let cwq_at = bytes.len() - 8 - 4 - RECORD_SIZE;
    assert_eq!(&bytes[cwq_at..cwq_at + 4], b"CWQ1");
    let jpt_at = cwq_at - world_core::job_points::RECORD_SIZE;
    assert!(bytes[jpt_at..cwq_at].iter().all(|b| *b == 0));
    // Tampering is refused: magic, revision, allegiance, the chains'
    // variables without their quests (re806; re807: the high San d'Oria
    // byte), a byte in the unused JPT1 slot. (re807: key bits 13-15 hold
    // Boy and the Beast's and Wrath of the Griffon's key items, so no key
    // bit is unknown.)
    for (at, v) in [
        (cwq_at, b'X'),
        (cwq_at + 4, 2),
        (cwq_at + 40, 9),
        (cwq_at + 45, 0x80),
        (cwq_at + 44, 1),
        (cwq_at + 46, 1),
        (jpt_at + 3, 1),
    ] {
        let mut bad = bytes.clone();
        bad[at] = v;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // An all-zero CWQ1 in a save161 is noncanonical.
    let mut zero = bytes.clone();
    zero[cwq_at..cwq_at + RECORD_SIZE].fill(0);
    assert!(Snapshot::decode(&fingerprinted(zero)).is_err());
    // Read as a save160 or a save162 it is refused.
    for v in [160u32, 162] {
        let mut other = bytes.clone();
        other[8..12].copy_from_slice(&v.to_le_bytes());
        assert!(Snapshot::decode(&fingerprinted(other)).is_err(), "{v}");
    }
    // The quest log needs the Pure White Feather.
    let mut stray = s.clone();
    stray.data_mut().key_items.take(KeyItem::PureWhiteFeather);
    assert!(stray.validate().is_err());
    // The journal is a journal143 and round-trips; a journal142 refuses it.
    let profile = Profile::new("CobraUnit".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 143u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(s.zone).unwrap(), &s);
    let mut older = encoded.clone();
    older[8..12].copy_from_slice(&142u32.to_le_bytes());
    assert!(Journal::decode(&older).is_err());
    let old = Journal::new(&profile, plain).unwrap().first_commit();
    assert!(version(&old.encode().unwrap()) < 143);
}

/// re806: the San d'Oria and Bastok chains ride in CWQ1's last four bytes
/// (and the key byte's high bits) inside the same save161: a log of the
/// Windurst chain alone keeps re802's bytes (all four zero), a log of the
/// new chains round-trips, and builds before re806 (which refused any of
/// those bytes) refuse it.
#[test]
fn the_san_doria_and_bastok_chains_ride_in_the_same_cwq1_of_save161() {
    use world_core::crystal_war::{self as cw, Actor};
    let mut s = feathered();
    let mut log = Log::default();
    cw::talk(Actor::TurbulentStorm, &mut log).unwrap();
    cw::talk(Actor::Adelbrecht, &mut log).unwrap();
    cw::talk(Actor::Gebhardt, &mut log).unwrap();
    cw::talk(Actor::Randecque, &mut log).unwrap();
    assert!(log.accepted(cw::THE_FIGHTING_FOURTH) && log.has(Key::RedRecommendationLetter));
    *s.data_mut().wotg.quests_mut() = log;
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(version(&bytes), 161);
    let cwq_at = bytes.len() - 8 - 4 - RECORD_SIZE;
    assert_eq!(&bytes[cwq_at..cwq_at + 4], b"CWQ1");
    // The Fighting Fourth at progress 1 (byte 46), the Red Recommendation
    // Letter (key bit 4, byte 41).
    assert_eq!(bytes[cwq_at + 46], 1);
    assert_eq!(bytes[cwq_at + 41] & 0x10, 0x10);
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded.wotg.quests(), log);
    assert_eq!(decoded.encode(), bytes);
    // A Windurst-only log keeps re802's layout: bytes 44-47 zero.
    let mut windurst = Log::default();
    windurst.grant(Key::GreenRecommendationLetter);
    assert!(windurst.encode()[44..].iter().all(|b| *b == 0));
    // A Bastok progress claiming a second Bastok quest is refused.
    let mut bad = bytes.clone();
    bad[cwq_at + 46] = 0x05;
    assert!(Snapshot::decode(&fingerprinted(bad)).is_err());
}

/// re813: Light in the Darkness's progress rides in CWQ1 byte 46's high
/// bits (zero before re813: older builds refuse it) inside the same
/// save161; the Mine Shaft Key is that progress, not a key bit.
#[test]
fn light_in_the_darkness_rides_in_the_high_bastok_bits_of_the_same_cwq1() {
    use world_core::crystal_war::{self as cw, Actor, Held};
    let mut s = feathered();
    let mut log = Log::with_completed(cw::FIRES_OF_DISCONTENT);
    let held = Held {
        mission_two_done: true,
        gil: 9000,
        ..Held::default()
    };
    for actor in [
        Actor::GentleTiger,
        Actor::Pagdako,
        Actor::Blatherix,
        Actor::Blatherix,
    ] {
        cw::talk_with(actor, &mut log, held).unwrap();
    }
    assert!(log.mine_shaft_key());
    cw::arrive(&mut log, Some(cw::GRAUBERG_S), cw::PASHHOW_MARSHLANDS_S).unwrap();
    assert_eq!(log.light_progress(), cw::LIGHT_LAST);
    *s.data_mut().wotg.quests_mut() = log;
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(version(&bytes), 161);
    let cwq_at = bytes.len() - 8 - 4 - RECORD_SIZE;
    assert_eq!(&bytes[cwq_at..cwq_at + 4], b"CWQ1");
    assert_eq!(bytes[cwq_at + 46], 4 << 5);
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded.wotg.quests(), log);
    assert_eq!(decoded.encode(), bytes);
    // Progress 5 (the instance, not served) is refused.
    let mut bad = bytes.clone();
    bad[cwq_at + 46] = 5 << 5;
    assert!(Snapshot::decode(&fingerprinted(bad)).is_err());
}
