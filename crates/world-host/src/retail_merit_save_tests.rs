//! re794: the retail merit record (RMT1) of save157 in a journal139: chosen
//! only when used, the engine's merit books mirroring it but stripped from
//! the frozen records, refused when tampered with or read as an older
//! version, and the save156 upgrade (authored spends refunded).
use super::*;
use glam::Vec3;
use world_core::{
    area::{Binding, Definition},
    retail_merits::{self as rm, Ledger},
};

pub(super) fn area() -> Definition {
    let table = world_core::field_spawns::table().unwrap();
    let zone = table
        .iter()
        .map(|s| s.zone)
        .find(|z| world_core::regional_content::region(*z).is_none())
        .expect("a field spawn zone");
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .map_or(0x5eed_0000 + u64::from(zone), |l| l.scene);
    Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: zone,
            entity_slot: 6720 + u32::from(zone),
            entity_source: 71,
            area_source: 72,
        },
        vec![],
        Vec3::new(0., -500., 0.),
    )
    .unwrap()
}

pub(super) fn saved(area: &Definition) -> Snapshot {
    let mut s = crate::save::tests::support_sample();
    s.career
        .adopt_encounters(world_core::jobs::ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        })
        .unwrap();
    s.zone = area.binding().scene;
    s.area_identity = area.identity();
    s.area_combat = world_core::area_combat::Population::new(area);
    s.area_motion = world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
    s.position = [0., -500., 0.];
    s.motion = Default::default();
    s.practice = None;
    s.area_objective = Default::default();
    s.area_loot = Default::default();
    s.area_shop = Default::default();
    if s.steal.enabled() {
        s.steal_claims = world_core::steal::Claims::new(area);
    }
    s.validate().unwrap();
    s
}

/// A retail ledger with points, limit points, limit mode and upgrades,
/// including Fealty (mirrored onto the Paladin book).
fn ledger() -> Ledger {
    let mut l = Ledger::default();
    l.activate();
    l.grant_points(30);
    l.raise(rm::index("str").unwrap()).unwrap();
    l.raise(rm::index("fealty").unwrap()).unwrap();
    l.raise(rm::index("warriors_charge").unwrap()).unwrap();
    l.add_limit(4_321);
    l.set_limit_mode(true);
    l
}

fn retail(mut s: Snapshot) -> Snapshot {
    s.merits.retail = ledger();
    world_core::retail_merit_books::project(world_core::retail_books!(s.data_mut()));
    s
}

fn fingerprinted(mut bytes: Vec<u8>) -> Vec<u8> {
    let end = bytes.len() - 8;
    let check = crate::save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&check.to_le_bytes());
    bytes
}

#[test]
fn used_retail_merits_are_a_save157_in_a_journal139_and_unused_keep_old_bytes() {
    let a = area();
    let plain = saved(&a);
    let plain_bytes = plain.encode();
    assert!(
        u32::from_le_bytes(plain_bytes[8..12].try_into().unwrap())
            < crate::save::RETAIL_MERITS_SAVE_VERSION
    );
    let s = retail(plain.clone());
    // The projection: Fealty and Warrior's Charge mirror the ledger.
    assert_eq!(
        s.paladin_rewards
            .rank(world_core::paladin_rewards::Merit::Fealty),
        1
    );
    assert!(s
        .merits
        .allocated(world_core::merits::Group2::WarriorsCharge));
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(bytes[8..12], 157u32.to_le_bytes());
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert_eq!(decoded.merits.retail, s.merits.retail);
    // RMT1 closes the tail, after the empty MOG1 slot.
    let rmt_at = bytes.len() - 8 - 4 - rm::RECORD_SIZE;
    assert_eq!(&bytes[rmt_at..rmt_at + 4], b"RMT1");
    let mog_at = rmt_at - world_core::mog_house::RECORD_SIZE;
    assert_eq!(&bytes[mog_at..mog_at + 4], b"MOG1");
    // The frozen records hold no mirrored rank: the body is the plain one's.
    let mut stripped = s.clone();
    world_core::retail_merit_books::strip(world_core::retail_books!(stripped.data_mut()));
    assert_eq!(
        stripped
            .paladin_rewards
            .rank(world_core::paladin_rewards::Merit::Fealty),
        0
    );
    // Tampering with the record is refused.
    for at in [rmt_at, rmt_at + 4, rmt_at + 7, rmt_at + 10, rmt_at + 40] {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // Read as a save156 (an older build's newest layout) it is refused.
    let mut older = bytes.clone();
    older[8..12].copy_from_slice(&crate::save::MOG_HOUSE_SAVE_VERSION.to_le_bytes());
    assert!(Snapshot::decode(&fingerprinted(older)).is_err());
    // A version past this build is unknown.
    let mut newer = bytes.clone();
    newer[8..12].copy_from_slice(&158u32.to_le_bytes());
    assert!(Snapshot::decode(&fingerprinted(newer)).is_err());
    // The journal is a journal139 and round-trips.
    let profile = Profile::new("RetailMerits".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 139u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(a.binding().scene).unwrap(), &s);
    // An older build's journal138 layout refuses it.
    let mut j138 = encoded.clone();
    j138[8..12].copy_from_slice(&138u32.to_le_bytes());
    assert!(Journal::decode(&j138).is_err());
    // Active retail merits with nothing used keep the predecessor bytes.
    let mut idle = plain.clone();
    idle.merits.retail.activate();
    assert_eq!(idle.encode(), plain_bytes);
}

#[test]
fn a_save156_with_authored_merits_still_loads_and_upgrades_with_a_refund() {
    let a = area();
    let mut s = saved(&a);
    // An authored pool: 9 earned, 2 held, Group-1 HP and STR spent.
    let mut book = world_core::merits::Book::default();
    book.earn(world_core::merits::POINTS_PER_EXCESS * 4);
    let mut general = world_core::merits::GeneralBook::default();
    general.spend_strength(&mut book).unwrap();
    let mut group1 = world_core::merits::Group1Book::default();
    group1.spend_hp(&mut book).unwrap();
    s.merits = book;
    s.general_merits = general;
    s.group1_merits = group1;
    s.validate().unwrap();
    let old = s.encode();
    let version = u32::from_le_bytes(old[8..12].try_into().unwrap());
    assert!(version < crate::save::RETAIL_MERITS_SAVE_VERSION);
    // It loads unchanged on this build.
    let loaded = Snapshot::decode(&old).unwrap();
    assert_eq!(loaded.encode(), old);
    assert!(!loaded.merits.retail.active());
    // The upgrade (what a retail host's restore does): 4 points back.
    let mut up = loaded.clone();
    let (refund, partial) =
        world_core::retail_merit_books::retire(world_core::retail_books!(up.data_mut()));
    assert_eq!((refund, partial), (4, 0));
    up.merits.retail.grant_points(refund);
    world_core::retail_merit_books::project(world_core::retail_books!(up.data_mut()));
    assert_eq!(up.merits.retail.points(), 4);
    assert_eq!(up.general_merits, Default::default());
    assert_eq!(up.group1_merits, Default::default());
    up.validate().unwrap();
    let new = up.encode();
    assert_eq!(new[8..12], 157u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&new).unwrap(), up);
}

/// re804 (re798's native141 verifier case): a character saved before retail
/// merits is adopted when a retail host restores it, wherever it stands. A
/// save taken while it is busy (here resting; there a Ranger's Maat trial)
/// persists that adoption, as a save of the same busy character always
/// could; a merit spent while busy is still refused.
#[test]
fn a_busy_save_persists_the_retail_adoption_but_not_a_spend() {
    let a = area();
    let mut s = saved(&a);
    s.health.resting = Some(37);
    s.validate().unwrap();
    assert!(!s.merits.retail.active());
    assert_eq!(
        safe_departure(&s).unwrap_err(),
        "Finish combat, casting or rest before travelling."
    );
    let root = std::env::temp_dir().join(format!("re804-retail-adoption-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let profile = Profile::new("BusyAdoption".into()).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap();
    store.commit(None, &journal).unwrap();
    // The adoption: active, the refunded authored points granted, no rank.
    let mut adopted = s.clone();
    adopted.merits.retail.activate();
    adopted.merits.retail.grant_points(30);
    world_core::retail_merit_books::project(world_core::retail_books!(adopted.data_mut()));
    adopted.validate().unwrap();
    let next = journal.checkpoint(adopted.clone()).unwrap();
    store.commit(Some(journal.revision()), &next).unwrap();
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active().merits.retail, adopted.merits.retail);
    // A rank raised while still resting needs a safe checkpoint.
    let mut spent = adopted.clone();
    spent
        .merits
        .retail
        .raise(rm::index("str").unwrap())
        .unwrap();
    world_core::retail_merit_books::project(world_core::retail_books!(spent.data_mut()));
    let after = next.checkpoint(spent).unwrap();
    assert_eq!(
        store.commit(Some(next.revision()), &after).unwrap_err(),
        "Finish combat, casting or rest before travelling."
    );
    // So does an adoption that arrives with limit mode or a rank in it.
    let mut moded = s.merits;
    moded.retail.activate();
    moded.retail.set_limit_mode(true);
    assert!(!retail_merit_adoption(&s.merits, &moded));
    let mut ranked = s.merits;
    ranked.retail.activate();
    ranked.retail.grant_points(30);
    ranked.retail.raise(rm::index("str").unwrap()).unwrap();
    assert!(!retail_merit_adoption(&s.merits, &ranked));
    assert!(retail_merit_adoption(&s.merits, &adopted.merits));
    fs::remove_dir_all(root).unwrap();
}

/// The Max HP and Max MP merits raise the maximum the record's body is
/// checked against: a character at full HP reads back unchanged.
#[test]
fn a_character_at_its_merited_maximum_reads_back() {
    let mut s = saved(&area());
    let own = s.resource_caps();
    let mut l = Ledger::default();
    l.activate();
    l.grant_points(30);
    l.raise(rm::index("max_hp").unwrap()).unwrap();
    l.raise(rm::index("max_mp").unwrap()).unwrap();
    s.merits.retail = l;
    world_core::retail_merit_books::project(world_core::retail_books!(s.data_mut()));
    let caps = s.resource_caps();
    assert!(caps.hp > own.hp);
    let d = s.data_mut();
    d.health.hp = caps.hp;
    d.health.resting = None;
    d.magic.mana = caps.mp;
    s.validate().unwrap();
    assert_eq!(Snapshot::decode(&s.encode()).unwrap(), s);
}

/// A save and a journal of an older build name the artifact pieces by the
/// engine's own numbers (`world_core::artifact_gear`): they are opened, and
/// written back with the real ones.
#[test]
fn a_save_with_the_former_artifact_numbers_is_opened() {
    use world_core::inventory::Item;
    /// The piece under its former number, and the checksum made anew.
    fn former(bytes: &mut [u8]) -> usize {
        let (own, old) = (
            (Item::FencingDegen as u32).to_le_bytes(),
            40_024u32.to_le_bytes(),
        );
        let mut found = 0;
        for at in 0..bytes.len() - 3 {
            if bytes[at..at + 4] == own {
                bytes[at..at + 4].copy_from_slice(&old);
                found += 1;
            }
        }
        found
    }
    fn reseal(bytes: &mut [u8]) {
        let end = bytes.len() - 8;
        let sum = crate::save::fingerprint(&bytes[..end]);
        bytes[end..].copy_from_slice(&sum.to_le_bytes());
    }
    let area = area();
    let mut s = saved(&area);
    s.merits.retail = Ledger::default();
    assert!(s.inventory.add(Item::FencingDegen, 1));
    s.validate().unwrap();
    let now = s.encode();
    let mut old = now.clone();
    assert!(former(&mut old) > 0);
    reseal(&mut old);
    let read = Snapshot::decode(&old).unwrap();
    assert_eq!(read.inventory.count(Item::FencingDegen), 1);
    assert_eq!(read.encode(), now);
    // A journal of this format (retail merits used) frames its records:
    // header, then length and record.
    let mut s = retail(saved(&area));
    assert!(s.inventory.add(Item::FencingDegen, 1));
    s.validate().unwrap();
    let profile = Profile::new("JourneyBegins".into()).unwrap();
    let journal = Journal::new(&profile, s).unwrap().first_commit();
    let now = journal.encode().unwrap();
    let mut old = now.clone();
    let count = u32::from_le_bytes(old[12..16].try_into().unwrap());
    let mut at = 48;
    let mut found = 0;
    for _ in 0..count {
        let len = u32::from_le_bytes(old[at..at + 4].try_into().unwrap()) as usize;
        let record = &mut old[at + 4..at + 4 + len];
        found += former(record);
        reseal(record);
        at += 4 + len;
    }
    assert!(found > 0);
    reseal(&mut old);
    let read = Journal::decode(&old).unwrap();
    assert_eq!(read.encode().unwrap(), now);
}
