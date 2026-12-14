//! Host persistence proof for the JAB9 WSK1 record revision. The source policy
//! line was rewritten, so the record identity moved; the revision is in place —
//! same 64-byte extent, same dependencies, revision 1 bytes still decoded — so
//! save104/journal r90 stay the current versions and no second backup is minted.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, Snapshot},
    Host,
};
use std::{path::PathBuf, sync::Arc};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::Authority,
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    weapon_skills::{self, Id},
};
const SHOP: u32 = world_core::progression_gear::WEAPON_SUPPLIER;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "ffxi-jab9-record-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        )))
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.7,
        pitch: 0.35,
        distance: 6.,
    }
}
fn area(scene: u64) -> Definition {
    Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: 121,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: SHOP,
            source_row: 2,
            name: "Fixture supplier".into(),
            home: glam::Vec3::new(1., 0., 1.5),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        }],
        glam::Vec3::new(0., 0., 1.5),
    )
    .unwrap()
}
fn authority(area: &Definition) -> Authority {
    let shop = world_core::area_shop::Definition::new(
        area,
        SHOP,
        world_core::family_weapons::offers().unwrap(),
    )
    .unwrap();
    Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        area.binding().scene,
        Arc::new(area.clone()),
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_race_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_area_shop(Arc::new(shop))
    .unwrap()
}
fn profile() -> Profile {
    Profile::with_starting_job(
        "JabRecord".into(),
        crate::identity::Appearance::Default,
        Some(Job::Warrior),
    )
    .unwrap()
}
/// The WSK1 slice's first byte inside a save record.
const RECORD_AT: usize = save::RACE_ATTRIBUTES_SIZE - 8;
/// The WSK1 slice as a separate 64-byte record for the codec-level assertions.
fn record(bytes: &[u8]) -> [u8; weapon_skills::RECORD_SIZE] {
    bytes[RECORD_AT..RECORD_AT + weapon_skills::RECORD_SIZE]
        .try_into()
        .unwrap()
}
/// A save104 record carrying the adopted WSK1 pack and one JAB8 pack, so the
/// record reaches the current save104/journal r90 layout.
fn sample(area: &Definition) -> (Temporary, Snapshot) {
    let root = Temporary::new();
    let store = save::SaveStore::new(&root.0, area.binding().scene);
    let mut entry = crate::identity::CharacterEntry::load(&root.0);
    let mut host = Host::new(authority(area), entry.gate(), store.clone());
    entry
        .enter_with_starting_job(
            "JabRecord".into(),
            crate::identity::Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    let mut cp = host.checkpoint();
    {
        let portable_data = cp.data_mut();
        portable_data.career.award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            world_core::job_content::rules_for(portable_data.career).unwrap(),
        )
    }
    .unwrap();
    host.authority.restore(cp.clone()).unwrap();
    let mut saved = crate::snapshot(host.state(), area.binding().scene, camera());
    assert!(saved.weapon_skills.enabled());
    // The JAB8 pack is what makes the record save104; the WSK1 revision does not
    // move that version.
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .merit_weapon_skills
            .adopt(portable_data.career, true)
    }
    .unwrap());
    (root, saved.clone())
}
fn checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let sum = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
}
/// Rewrites one journal record's trailing checksum after an edit inside it.
fn recheck_record(bytes: &mut [u8], header: usize, index: usize) {
    let start = header + index * save::JAB8_SIZE;
    let end = start + save::JAB8_SIZE;
    let sum = save::fingerprint(&bytes[start..end - 8]);
    bytes[end - 8..end].copy_from_slice(&sum.to_le_bytes());
}
fn recheck_journal(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let sum = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
}
/// The journal header is the file minus its trailer and its r90 records.
fn journal_header(bytes: &[u8]) -> usize {
    let worlds = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    bytes.len() - 8 - worlds * save::JAB8_SIZE
}
/// Rewrites a revision 2 WSK1 record into the frozen revision 1 one, the shape a
/// save written before JAB9 holds.
fn as_revision1(bytes: &mut [u8]) {
    bytes[RECORD_AT + 4..RECORD_AT + 8].copy_from_slice(&1u32.to_le_bytes());
    bytes[RECORD_AT + 8..RECORD_AT + 16]
        .copy_from_slice(&weapon_skills::REVISION1_IDENTITY.to_le_bytes());
}
fn backups(root: &std::path::Path) -> Vec<PathBuf> {
    std::fs::read_dir(root)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|v| v == "bak"))
        .collect()
}

#[test]
fn jab9_weapon_skill_record_is_revision2_at_the_unchanged_extents() {
    // The frozen extents: the record itself, the save side and both outer
    // versions are untouched by the record revision.
    assert_eq!(weapon_skills::RECORD_SIZE, 64);
    assert_eq!(
        save::WEAPON_SKILL_CONTEXT_SIZE - save::RACE_ATTRIBUTES_SIZE,
        weapon_skills::RECORD_SIZE
    );
    assert_eq!(save::WEAPON_UNLOCKS_SIZE, 22_698);
    assert_eq!(save::JAB8_SIZE, 22_827);
    let fixture = area(42);
    let (_root, saved) = sample(&fixture);
    let bytes = saved.encode();
    assert_eq!(bytes.len(), save::JAB8_SIZE);
    assert_eq!(bytes[8..12], 104u32.to_le_bytes());
    // The written record is revision 2 over the current source, with the same
    // three dependencies as revision 1 and zero padding.
    let written = record(&bytes);
    assert_eq!(&written[..4], b"WSK1");
    assert_eq!(u32::from_le_bytes(written[4..8].try_into().unwrap()), 2);
    assert_eq!(
        u64::from_le_bytes(written[8..16].try_into().unwrap()),
        weapon_skills::identity()
    );
    assert_eq!(
        u64::from_le_bytes(written[16..24].try_into().unwrap()),
        world_core::physical::identity()
    );
    assert_eq!(
        u64::from_le_bytes(written[24..32].try_into().unwrap()),
        world_core::extra_skills::identity()
    );
    assert_eq!(
        u64::from_le_bytes(written[32..40].try_into().unwrap()),
        world_core::melee_skills::identity()
    );
    assert!(written[40..].iter().all(|v| *v == 0));
    let back = Snapshot::decode(&bytes).unwrap();
    assert!(back.weapon_skills.enabled());
    assert_eq!(back.clone(), saved);
    assert_eq!(back.encode(), bytes);
}

#[test]
fn jab9_revision1_record_still_loads_and_reencodes_as_revision2_in_place() {
    let fixture = area(42);
    let (_root, saved) = sample(&fixture);
    let current = saved.encode();
    // Revision 1 bytes: the same extent, the frozen identity, the same deps.
    let mut previous = current.clone();
    as_revision1(&mut previous);
    checksum(&mut previous);
    assert_eq!(previous.len(), current.len());
    let loaded = Snapshot::decode(&previous).unwrap();
    assert!(loaded.weapon_skills.enabled());
    // The next write publishes revision 2 at the same extent and offsets.
    assert_eq!(loaded.encode(), current);
    assert_eq!(Snapshot::decode(&current).unwrap(), loaded.clone());
    // An unknown revision, the current identity under revision 1 and the frozen
    // identity under revision 2 are all refused; the older bytes are preserved.
    for (what, mutate) in [
        (
            "revision 3",
            Box::new(|b: &mut Vec<u8>| {
                b[RECORD_AT + 4..RECORD_AT + 8].copy_from_slice(&3u32.to_le_bytes())
            }) as Box<dyn Fn(&mut Vec<u8>)>,
        ),
        (
            "current identity under revision 1",
            Box::new(|b: &mut Vec<u8>| {
                b[RECORD_AT + 4..RECORD_AT + 8].copy_from_slice(&1u32.to_le_bytes())
            }),
        ),
        (
            "frozen identity under revision 2",
            Box::new(|b: &mut Vec<u8>| {
                b[RECORD_AT + 8..RECORD_AT + 16]
                    .copy_from_slice(&weapon_skills::REVISION1_IDENTITY.to_le_bytes())
            }),
        ),
        (
            "source identity",
            Box::new(|b: &mut Vec<u8>| b[RECORD_AT + 9] ^= 0x80),
        ),
        (
            "dependency identity",
            Box::new(|b: &mut Vec<u8>| b[RECORD_AT + 24] ^= 0x40),
        ),
        (
            "padding",
            Box::new(|b: &mut Vec<u8>| b[RECORD_AT + 63] ^= 0x01),
        ),
    ] {
        let mut bad = current.clone();
        mutate(&mut bad);
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "{what}");
    }
    // The record codec owns its exact extent, as before the revision.
    assert!(weapon_skills::Context::decode(&record(&current)[..63]).is_err());
    assert_eq!(
        weapon_skills::Context::decode(&[0; weapon_skills::RECORD_SIZE]).unwrap(),
        weapon_skills::Context::default()
    );
    // The four legacy commands keep resolving through the shared catalogue.
    for id in world_core::legacy_weapon_skills::EVERY {
        assert_eq!(Id::from_id(id.id()).unwrap(), id);
    }
}

#[test]
fn jab9_journal_r90_round_trips_the_revision2_record_without_a_second_backup() {
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile()).unwrap();
    let fixture = area(42);
    let (_fixture_root, saved) = sample(&fixture);
    let journal = Journal::new(&profile(), saved.clone()).unwrap();
    store.commit(None, &journal).unwrap();
    let committed = std::fs::read(store.path()).unwrap();
    assert_eq!(committed[8..12], 90u32.to_le_bytes());
    let header = journal_header(&committed);
    assert_eq!(header, committed.len() - 8 - save::JAB8_SIZE);
    assert_eq!(
        u32::from_le_bytes(record(&committed[header..])[4..8].try_into().unwrap()),
        2
    );
    let loaded = store.load().unwrap().unwrap();
    assert!(loaded.active().weapon_skills.enabled());
    assert_eq!(loaded.active(), saved);
    // A revision 1 journal, hand-patched inside the first record, still loads:
    // the file keeps its r90 header and its one-record extent.
    let mut previous = committed.clone();
    as_revision1(&mut previous[header..]);
    recheck_record(&mut previous, header, 0);
    recheck_journal(&mut previous);
    std::fs::write(store.path(), &previous).unwrap();
    let revived = store.load().unwrap().unwrap();
    assert_eq!(revived.revision(), 1);
    assert!(revived.active().weapon_skills.enabled());
    assert_eq!(
        std::fs::read(store.path()).unwrap()[8..12],
        90u32.to_le_bytes()
    );
    // The next commit publishes revision 2 in place at the same r90 layout and
    // mints no second backup: the record revision never changes the version, so
    // the one exact predecessor copy belongs to the save104/journal r90 adoption
    // and is not minted again here.
    let elsewhere = area(43);
    let (_elsewhere_root, world) = sample(&elsewhere);
    let outgoing = revived.active();
    let arrival = revived.arrive(outgoing.clone(), world).unwrap();
    let moved = revived.travel(outgoing.clone(), arrival).unwrap();
    store.commit(Some(revived.revision()), &moved).unwrap();
    let written = std::fs::read(store.path()).unwrap();
    assert_eq!(written[8..12], 90u32.to_le_bytes());
    assert_eq!(
        u32::from_le_bytes(record(&written[header..])[4..8].try_into().unwrap()),
        2
    );
    assert!(backups(store.path().parent().unwrap()).is_empty());
    let continued = store.load().unwrap().unwrap();
    assert_eq!(continued.revision(), 2);
    assert!(continued.active().weapon_skills.enabled());
}
