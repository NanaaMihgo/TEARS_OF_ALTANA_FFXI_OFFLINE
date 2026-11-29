//! re775: the Mog House record (MOG1) of save156 in a journal138: chosen
//! only when used, carried byte for byte, beside a mid-fight AXT1 record,
//! refused when tampered with, and adopted in place by an existing journal
//! of the shared saves folder (a save155/journal137 or older keeps its exact
//! bytes until the Mog House is used).
use super::*;
use glam::Vec3;
use world_core::{
    area::{Binding, Definition},
    inventory::Item,
    mog_house::{Record, Visit},
};

fn area(hostiles: bool) -> Definition {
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
    let before = Definition::new_with_spawn(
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
    .unwrap();
    if hostiles {
        world_core::field_spawns::extend(&before).unwrap().unwrap()
    } else {
        before
    }
}

fn saved(area: &Definition) -> Snapshot {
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

/// A Mog Safe holding one stack moved out of the bag.
fn with_safe(mut s: Snapshot) -> Snapshot {
    let item = s
        .inventory
        .stacks
        .iter()
        .filter_map(|st| st.item.filter(|i| s.inventory.equipped_count(*i) == 0))
        .find(|i| !world_core::mog_house::safe_refuses(*i))
        .unwrap_or(Item::Antidote);
    if s.inventory.count(item) == 0 {
        assert!(s.inventory.add(item, 1));
    }
    let mut record = Record::default();
    let mut bag = s.inventory;
    let n = bag.count(item);
    assert!(record.safe.transfer(&mut bag, item, n, n, true));
    s.inventory = bag;
    s.mog_house = record;
    s
}

fn fingerprinted(mut bytes: Vec<u8>) -> Vec<u8> {
    let end = bytes.len() - 8;
    let check = crate::save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&check.to_le_bytes());
    bytes
}

#[test]
fn a_used_mog_safe_is_a_save156_in_a_journal138_and_unused_keeps_old_bytes() {
    let small = area(false);
    let plain = saved(&small);
    let plain_bytes = plain.encode();
    let plain_version = u32::from_le_bytes(plain_bytes[8..12].try_into().unwrap());
    assert!(plain_version < crate::save::MOG_HOUSE_SAVE_VERSION);
    let mog = with_safe(plain.clone());
    mog.validate().unwrap();
    let bytes = mog.encode();
    assert_eq!(
        bytes[8..12],
        crate::save::MOG_HOUSE_SAVE_VERSION.to_le_bytes()
    );
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, mog);
    assert_eq!(decoded.encode(), bytes);
    // The AXT1 slot of a small population is zero; MOG1 follows it.
    let mog_at = bytes.len() - 8 - 4 - world_core::mog_house::RECORD_SIZE;
    let axt_at = mog_at - world_core::actor_extension::RECORD_SIZE;
    assert!(bytes[axt_at..mog_at].iter().all(|b| *b == 0));
    assert_eq!(&bytes[mog_at..mog_at + 4], b"MOG1");
    // Tampering with either record is refused.
    for at in [axt_at, mog_at, mog_at + 10, mog_at + 40, mog_at + 44] {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // A save156 whose Mog House is unused is not canonical.
    let mut unused = bytes.clone();
    unused[mog_at + 40..mog_at + world_core::mog_house::RECORD_SIZE].fill(0);
    assert!(Snapshot::decode(&fingerprinted(unused)).is_err());
    // The journal is a journal138 and round-trips.
    let profile = Profile::new("MogSafe".into()).unwrap();
    let journal = Journal::new(&profile, mog.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 138u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(small.binding().scene).unwrap(), &mog);
    // Without the Mog House the record keeps its predecessor version and bytes.
    let mut emptied = mog;
    emptied.mog_house = Record::default();
    emptied.inventory = plain.inventory;
    assert_eq!(emptied.encode(), plain_bytes);
}

/// A save taken mid-fight in a dense zone (an AXT1 population above the
/// inline rows) with an open Mog House visit and a used safe is a save156
/// carrying both records; each decodes to the same rows.
#[test]
fn a_mid_fight_population_and_the_mog_house_share_a_save156() {
    let dense = area(true);
    assert!(dense.actors().len() > world_core::area::LEGACY_ACTORS);
    let mut s = with_safe(saved(&dense));
    // An enemy beyond the inline rows has a running timer.
    let count = s.area_combat.ids().count();
    let last = s.area_combat.ids().last().unwrap();
    let mut overflow = s.area_combat.encode_overflow();
    let row = (count - 1 - world_core::area::LEGACY_ACTORS) * 8;
    overflow[row + 4..row + 8].copy_from_slice(&100u32.to_le_bytes());
    s.area_combat = world_core::area_combat::Population::decode_extended(
        &s.area_combat.encode(),
        Some(&overflow),
    )
    .unwrap();
    s.area_motion = world_core::area_motion::Motion::from_population(&dense, &s.area_combat, None);
    assert!(s.actors_extended());
    let exit = world_core::mog_house::exit(230, 1).unwrap();
    s.mog_house.visit = Some(Visit {
        zone: 230,
        entrance: 1,
        model: exit.own_model,
        back: exit.position,
        back_heading: exit.heading,
    });
    s.validate().unwrap();
    let bytes = s.encode();
    assert_eq!(
        bytes[8..12],
        crate::save::MOG_HOUSE_SAVE_VERSION.to_le_bytes()
    );
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert!(decoded.area_combat.remaining(last).unwrap() > 0);
    assert_eq!(decoded.mog_house.visit, s.mog_house.visit);
    // Without the Mog House the same fight is the save155 it was.
    let mut fight = s;
    fight.mog_house = Record::default();
    assert_eq!(
        fight.encode()[8..12],
        crate::save::ACTOR_EXTENSION_SAVE_VERSION.to_le_bytes()
    );
}

/// The shared saves folder: an older journal on disk (journal136/137)
/// loads unchanged, and the first checkpoint that uses the Mog Safe
/// rewrites it in place as a journal138 with a save156 record, which loads
/// back with the safe.
#[test]
fn an_older_journal_upgrades_in_place_when_the_mog_safe_is_used() {
    let small = area(false);
    let profile = Profile::new("MogSafeUpgrade".into()).unwrap();
    let old = Journal::new(&profile, saved(&small))
        .unwrap()
        .first_commit();
    let old_bytes = old.encode().unwrap();
    let old_version = u32::from_le_bytes(old_bytes[8..12].try_into().unwrap());
    assert!(old_version < 138);
    let root = std::env::temp_dir().join(format!(
        "ffxi-mog-house-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &old).unwrap();
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.encode().unwrap(), old_bytes);
    let used = loaded.checkpoint(with_safe(loaded.active())).unwrap();
    store.commit(Some(loaded.revision()), &used).unwrap();
    let back = store.load().unwrap().unwrap();
    let encoded = back.encode().unwrap();
    assert_eq!(encoded[8..12], 138u32.to_le_bytes());
    assert!(back
        .active()
        .mog_house
        .safe
        .slots()
        .iter()
        .any(|s| s.item.is_some()));
    assert_eq!(back.active().mog_house, used.active().mog_house);
    fs::remove_dir_all(&root).unwrap();
}
