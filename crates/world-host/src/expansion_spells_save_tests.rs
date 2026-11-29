//! re801: the expansion spell record (XSP1) and the Geomancy/Handbell skill
//! record (XGS1) of save162 in a journal144: chosen only when an expansion
//! spell, an effect overlay, a trained skill or one of re801's items is held,
//! refused when tampered with or read as an older version, and every other
//! save byte-unchanged.
use super::*;
use world_core::expansion_gear::Skills;
use world_core::expansion_magic::{Book, RECORD_SIZE};
use world_core::inventory::Item;
use world_core::spellbook::Spell;

fn plain() -> Snapshot {
    let s = crate::save::tests::support_sample();
    s.validate().unwrap();
    s
}

/// A Black Mage 50 with additional magic adopted (the expansion spells'
/// gate) and a Geomancer 50 behind it.
fn additional() -> Snapshot {
    use world_core::jobs::Job;
    let mut s = crate::save::tests::job_magic_sample(Job::BlackMage);
    let d = s.data_mut();
    // A Geomancer 50 in the career's history (levels 1-50 need no limit
    // break) knows Stonera (25); the main job stays Black Mage.
    let context = world_core::jobs::ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    assert!(d.career.unlock_expansion_job(Job::Geomancer));
    let rules = world_core::job_content::rules_for(d.career).unwrap();
    d.career
        .change_main(Job::Geomancer, context, rules)
        .unwrap();
    let xp = world_core::campaign::progression()
        .unwrap()
        .threshold(50)
        .unwrap();
    let rules = world_core::job_content::rules_for(d.career).unwrap();
    d.career.award(xp, rules).unwrap();
    let rules = world_core::job_content::rules_for(d.career).unwrap();
    d.career
        .change_main(Job::BlackMage, context, rules)
        .unwrap();
    d.real_magic.adopt_support(d.career).unwrap();
    d.tactical.abilities.adopt(d.career, true).unwrap();
    d.real_magic.adopt_control(d.career, true).unwrap();
    d.real_magic.adopt_additional(d.career, true).unwrap();
    d.afflictions.adopt(d.career, true).unwrap();
    s.party_battle.adopt_additional().unwrap();
    s.magic.mana = world_core::resources::caps(s.career).mp;
    s.validate().unwrap();
    assert!(s.real_magic.additional_enabled());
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
fn expansion_spells_are_a_save162_in_a_journal144_and_others_keep_old_bytes() {
    // Untouched saves keep their version and bytes.
    for s in [plain(), additional()] {
        let bytes = s.encode();
        assert!(version(&bytes) < crate::save::EXPANSION_SPELLS_SAVE_VERSION);
        assert_eq!(Snapshot::decode(&bytes).unwrap().encode(), bytes);
    }
    let mut s = additional();
    let mut book = Book::default();
    assert!(book.learn(Spell::Stonera));
    s.data_mut()
        .real_magic
        .restore_expansion_book(book)
        .unwrap();
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 162u32.to_le_bytes());
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert!(decoded.real_magic.expansion_book().knows(Spell::Stonera));
    // XGS1 closes the tail after XSP1, after the all-zero JPT1 slot (no job
    // points here) and the WTG1 slot.
    let xgs_at = bytes.len() - 8 - 4 - world_core::expansion_gear::RECORD_SIZE;
    assert!(
        bytes[xgs_at..xgs_at + world_core::expansion_gear::RECORD_SIZE]
            .iter()
            .all(|b| *b == 0)
    );
    let xsp_at = xgs_at - RECORD_SIZE;
    assert_eq!(&bytes[xsp_at..xsp_at + 4], b"XSP1");
    // re802: the all-zero CWQ1 slot sits between JPT1 and XSP1.
    let jpt_at =
        xsp_at - world_core::crystal_war::RECORD_SIZE - world_core::job_points::RECORD_SIZE;
    assert!(bytes[jpt_at..xsp_at].iter().all(|b| *b == 0));
    // Tampering is refused: magic, the table identity, an unknown spell id,
    // a recast above its bound, a byte in the unused JPT1 slot, skills
    // without their magic.
    for (at, v) in [
        (xsp_at, b'Y'),
        (xsp_at + 9, 0x5a),
        (xsp_at + 32, 1),
        (xsp_at + 35, 0xff),
        (jpt_at + 2, 1),
        (xgs_at + 4, 1),
    ] {
        let mut bad = bytes.clone();
        bad[at] = v;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // Read as a save160 (an older build's newest layout) or an unknown 161
    // or 163 it is refused.
    for v in [crate::save::JOB_POINTS_SAVE_VERSION, 161, 163] {
        let mut other = bytes.clone();
        other[8..12].copy_from_slice(&v.to_le_bytes());
        assert!(Snapshot::decode(&fingerprinted(other)).is_err(), "{v}");
    }
    // The journal is a journal144 and round-trips; a journal142 refuses it.
    let profile = Profile::new("ShellFive".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 144u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(s.zone).unwrap(), &s);
    for v in [142u32, 143] {
        let mut older = encoded.clone();
        older[8..12].copy_from_slice(&v.to_le_bytes());
        assert!(Journal::decode(&older).is_err(), "journal{v}");
    }
    let old = Journal::new(&profile, plain()).unwrap().first_commit();
    assert!(version(&old.encode().unwrap()) < 144);
}

#[test]
fn geomancer_items_and_skills_select_save162_and_round_trip() {
    // A Matre Bell in the bag alone selects save162 (older builds cannot
    // name it), with zero XSP1/XGS1 records.
    let mut s = plain();
    assert!(s.inventory.add(Item::MatreBell, 1));
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 162u32.to_le_bytes());
    let xsp_at = bytes.len() - 8 - 4 - crate::save::EXPANSION_SPELLS_TAIL;
    assert!(bytes[xsp_at..bytes.len() - 12].iter().all(|b| *b == 0));
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back, s);
    assert_eq!(back.inventory.count(Item::MatreBell), 1);
    // Trained skills ride XGS1.
    let mut t = plain();
    let mut skills = Skills::default();
    skills.train(60, true, 1);
    t.data_mut().real_magic.geomancy_skills = skills;
    t.validate().unwrap();
    let bytes = t.encode();
    assert_eq!(bytes[8..12], 162u32.to_le_bytes());
    let xgs_at = bytes.len() - 8 - 4 - world_core::expansion_gear::RECORD_SIZE;
    assert_eq!(&bytes[xgs_at..xgs_at + 4], b"XGS1");
    assert_eq!(
        Snapshot::decode(&bytes).unwrap().real_magic.geomancy_skills,
        skills
    );
    // Without the item or skills the version falls back to the predecessor.
    let mut gone = back;
    assert!(gone.inventory.remove(Item::MatreBell, 1));
    gone.validate().unwrap();
    assert!(version(&gone.encode()) < 162);
}
