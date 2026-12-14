//! Host persistence proof for the JAB8 packs (save104 / journal r90): the
//! skillchain record (SCB1), the six earned merit weapon-skill bits (MWS1) and
//! that pack's one adoption byte. The appended equipment modifiers ride the
//! shared bag record, so they add no extent of their own.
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
    skillchains::{Chain, Closing},
    weapon_skills::Id,
};
const SHOP: u32 = world_core::progression_gear::WEAPON_SUPPLIER;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "ffxi-jab8-host-{}-{}",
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
    .with_party_ability_content(true)
    .unwrap()
    .with_area_shop(Arc::new(shop))
    .unwrap()
}
fn fresh(area: &Definition, job: Job) -> (Temporary, crate::identity::CharacterEntry, Host) {
    let root = Temporary::new();
    let store = save::SaveStore::new(&root.0, area.binding().scene);
    let mut entry = crate::identity::CharacterEntry::load(&root.0);
    let mut host = Host::new(authority(area), entry.gate(), store.clone());
    entry
        .enter_with_starting_job(
            "JabPacks".into(),
            crate::identity::Appearance::Default,
            Some(job),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    (root, entry, host)
}
/// A save103-era record: the THF toolkit adopted and no JAB8 pack.
fn baseline(area: &Definition) -> (Temporary, Snapshot) {
    let (root, _entry, mut host) = fresh(area, Job::Warrior);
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
    assert!({
        let portable_data = saved.data_mut();
        portable_data.thf.adopt(portable_data.career, true)
    }
    .unwrap());
    (root, saved.clone())
}
/// A save103 record: one adopted JAB7 pack and no JAB8 state.
fn with_jab7_pack(mut saved: Snapshot) -> Snapshot {
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .support_abilities
            .adopt(portable_data.career, true)
    }
    .unwrap());
    saved
}
/// The JAB8 packs at once: the adopted merit weapon-skill pack with one earned
/// row, and a closed Liquefaction chain with its open burst window.
fn with_jab8_packs(mut saved: Snapshot) -> Snapshot {
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .merit_weapon_skills
            .adopt(portable_data.career, true)
    }
    .unwrap());
    assert!(saved.merit_weapon_skill_book.learn(Id::MeritWarrior));
    let career = saved.career;
    assert_eq!(
        saved.skillchains.closing(career, Id::HardSlash),
        Closing::NoPair
    );
    assert_eq!(
        saved.skillchains.closing(career, Id::SecondGreatSword),
        Closing::Closed {
            chain: Chain::Liquefaction
        }
    );
    saved
}
fn profile() -> Profile {
    Profile::with_starting_job(
        "JabPacks".into(),
        crate::identity::Appearance::Default,
        Some(Job::Warrior),
    )
    .unwrap()
}
fn checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let sum = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
}

#[test]
fn jab8_save104_appends_the_skillchain_and_merit_weapon_skill_extents() {
    // The delivered layout: one 64-byte skillchain record, the 64-byte merit
    // weapon-skill book and that pack's single adoption byte.
    assert_eq!(world_core::skillchains::RECORD_SIZE, 64);
    assert_eq!(world_core::merit_weapon_skills::RECORD_SIZE, 64);
    assert_eq!(
        save::SKILLCHAINS_SIZE - save::WEAPON_UNLOCKS_SIZE,
        world_core::skillchains::RECORD_SIZE
    );
    assert_eq!(
        save::MERIT_WEAPON_SKILLS_SIZE - save::SKILLCHAINS_SIZE,
        world_core::merit_weapon_skills::RECORD_SIZE + 1
    );
    assert_eq!(save::JAB8_SIZE, save::MERIT_WEAPON_SKILLS_SIZE);
    let fixture = area(42);
    let (_root, base) = baseline(&fixture);
    // The frozen save103 prefix is the predecessor of the JAB8 tail.
    let previous = with_jab7_pack(base.clone()).encode();
    assert_eq!(previous[8..12], 103u32.to_le_bytes());
    assert_eq!(previous.len(), save::WEAPON_UNLOCKS_SIZE);
    let next = with_jab8_packs(with_jab7_pack(base));
    let bytes = next.encode();
    assert_eq!(bytes.len(), save::JAB8_SIZE);
    assert_eq!(bytes[8..12], 104u32.to_le_bytes());
    // Every older byte keeps its exact place and value.
    let mut prefix = bytes[..save::WEAPON_UNLOCKS_SIZE - 8].to_vec();
    prefix[8..12].copy_from_slice(&103u32.to_le_bytes());
    assert_eq!(prefix, previous[..save::WEAPON_UNLOCKS_SIZE - 8]);
    // The skillchain discovery and open burst window survive the round trip.
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back.clone(), next.clone());
    assert!(back.skillchains.discovered(Chain::Liquefaction));
    assert_eq!(back.skillchains.burst_chain(), Some(Chain::Liquefaction));
    assert_eq!(
        back.skillchains.burst_remaining(),
        world_core::skillchains::BURST_WINDOW
    );
    // The adopted pack and its one earned row survive too.
    assert!(back.merit_weapon_skills.adopted());
    assert!(back.merit_weapon_skill_book.learned(Id::MeritWarrior));
    assert_eq!(back.merit_weapon_skill_book.learned_count(), 1);
    assert_eq!(back.merit_weapon_skill_book, next.merit_weapon_skill_book);
    // Older records keep their historical bytes exactly and decode as unset.
    let untouched = Snapshot::decode(&previous).unwrap();
    assert_eq!(
        untouched.skillchains,
        world_core::skillchains::State::default()
    );
    assert!(!untouched.merit_weapon_skills.adopted());
    assert!(!untouched.merit_weapon_skill_book.learned(Id::MeritWarrior));
    assert_eq!(untouched.encode(), previous.clone());
    // Unknown, downgraded and truncated bindings fail recoverably.
    for version in [105u32, 103, 102] {
        let mut bad = bytes.clone();
        bad[8..12].copy_from_slice(&version.to_le_bytes());
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "version {version}");
    }
    for len in [
        save::JAB8_SIZE - 1,
        save::JAB8_SIZE - 2,
        save::MERIT_WEAPON_SKILLS_SIZE - 1,
        save::SKILLCHAINS_SIZE,
    ] {
        let mut short = bytes[..len].to_vec();
        checksum(&mut short);
        assert!(Snapshot::decode(&short).is_err(), "length {len}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    checksum(&mut longer);
    assert!(Snapshot::decode(&longer).is_err(), "one byte too long");
    // A save103 encoder still refuses to drop an enabled JAB8 pack.
    let mut downgraded = next.clone();
    downgraded.skillchains = world_core::skillchains::State::default();
    assert!(
        std::panic::catch_unwind(move || downgraded.encode_extended(103)).is_err(),
        "save103 cannot carry a JAB8 pack"
    );
}

#[test]
fn jab8_save103_file_still_loads_on_disk_and_reencodes_identically() {
    let fixture = area(42);
    let root = Temporary::new();
    let store = save::SaveStore::new(&root.0, fixture.binding().scene);
    let (_keep, base) = baseline(&fixture);
    let bytes = with_jab7_pack(base).encode();
    assert_eq!(bytes[8..12], 103u32.to_le_bytes());
    std::fs::create_dir_all(store.path.parent().unwrap()).unwrap();
    std::fs::write(&store.path, &bytes).unwrap();
    let loaded = store.read().unwrap();
    assert_eq!(loaded.encode(), bytes.clone());
    // The same file grows to save104 in place and reloads byte-identically.
    let upgraded = with_jab8_packs(loaded);
    store.write(upgraded.clone()).unwrap();
    assert_eq!(std::fs::read(&store.path).unwrap(), upgraded.encode());
    assert_eq!(store.read().unwrap(), upgraded.clone());
    assert_eq!(store.read().unwrap().encode()[8..12], 104u32.to_le_bytes());
}

#[test]
fn jab8_tail_rejects_a_corrupt_skillchain_merit_record_or_adoption_byte() {
    let fixture = area(42);
    let (_root, base) = baseline(&fixture);
    let base = with_jab8_packs(with_jab7_pack(base.clone()));
    let good = base.encode();
    let chain_at = save::WEAPON_UNLOCKS_SIZE - 8;
    let merit_at = save::SKILLCHAINS_SIZE - 8;
    let adoption_at = save::MERIT_WEAPON_SKILLS_SIZE - 9;
    for (what, mutate) in [
        (
            "skillchain header",
            Box::new(|b: &mut Vec<u8>| b[chain_at] ^= 0x20) as Box<dyn Fn(&mut Vec<u8>)>,
        ),
        ("skillchain revision", Box::new(|b| b[chain_at + 4] ^= 0x01)),
        ("skillchain identity", Box::new(|b| b[chain_at + 9] ^= 0x80)),
        ("skillchain padding", Box::new(|b| b[chain_at + 26] ^= 0x40)),
        (
            "skillchain step",
            Box::new(|b: &mut Vec<u8>| b[chain_at + 18] = 9),
        ),
        (
            "skillchain burst",
            Box::new(|b: &mut Vec<u8>| b[chain_at + 23] = 15),
        ),
        (
            "skillchain discovered bits",
            Box::new(|b: &mut Vec<u8>| {
                b[chain_at + 16..chain_at + 18].copy_from_slice(&0x8000u16.to_le_bytes())
            }),
        ),
        (
            "skillchain close window",
            Box::new(|b: &mut Vec<u8>| {
                b[chain_at + 21..chain_at + 23]
                    .copy_from_slice(&(world_core::skillchains::CLOSE_WINDOW + 1).to_le_bytes())
            }),
        ),
        ("merit header", Box::new(|b| b[merit_at] ^= 0x20)),
        ("merit revision", Box::new(|b| b[merit_at + 4] ^= 0x01)),
        ("merit identity", Box::new(|b| b[merit_at + 9] ^= 0x80)),
        ("merit padding", Box::new(|b| b[merit_at + 17] ^= 0x40)),
        (
            "merit learned bits",
            Box::new(|b: &mut Vec<u8>| b[merit_at + 16] = 0x80),
        ),
        (
            "merit adoption byte",
            Box::new(|b: &mut Vec<u8>| b[adoption_at] = 2),
        ),
    ] {
        let mut bad = good.clone();
        mutate(&mut bad);
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "{what}");
    }
    // The record decoders own their exact extents.
    assert!(
        world_core::skillchains::State::decode(&[0; world_core::skillchains::RECORD_SIZE - 1])
            .is_err()
    );
    assert!(
        world_core::skillchains::State::decode(&[0; world_core::skillchains::RECORD_SIZE + 1])
            .is_err()
    );
    assert!(world_core::merit_weapon_skills::Book::decode(
        &[0; world_core::merit_weapon_skills::RECORD_SIZE - 1]
    )
    .is_err());
    assert!(world_core::merit_weapon_skills::Book::decode(
        &[0; world_core::merit_weapon_skills::RECORD_SIZE + 1]
    )
    .is_err());
}

#[test]
fn jab8_journal_r90_round_trips_on_disk_with_one_exact_pre_adoption_backup() {
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile()).unwrap();
    let areas = [area(42), area(43)];
    let (_keep, plain) = baseline(&areas[0]);
    let first = Journal::new(&profile(), with_jab7_pack(plain)).unwrap();
    store.commit(None, &first).unwrap();
    let original = std::fs::read(store.path()).unwrap();
    assert_eq!(original[8..12], 89u32.to_le_bytes());
    let revived = store.load().unwrap().unwrap();
    assert_eq!(revived.revision(), 1);
    assert!(!revived.active().merit_weapon_skills.adopted());
    assert_eq!(
        revived.active().skillchains,
        world_core::skillchains::State::default()
    );
    let prior = revived;
    let outgoing = with_jab8_packs(prior.active());
    // The destination record predates the adoption; arrival carries the
    // character-wide packs instead of restoring the stale destination copy.
    let world = baseline(&areas[1]).1;
    let arrival = prior.arrive(outgoing.clone(), world.clone()).unwrap();
    let after = prior.travel(outgoing.clone(), arrival).unwrap();
    // A stale revision is refused and the committed journal is untouched.
    assert!(store.commit(None, &after).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    store.commit(Some(prior.revision()), &after).unwrap();
    let expected = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        prior.revision(),
        save::fingerprint(&original)
    ));
    assert_eq!(std::fs::read(&expected).unwrap(), original);
    let upgraded = store.load().unwrap().unwrap();
    assert_eq!(upgraded.revision(), prior.revision() + 1);
    assert_eq!(
        std::fs::read(store.path()).unwrap()[8..12],
        90u32.to_le_bytes()
    );
    let active = upgraded.active();
    assert!(active.merit_weapon_skills.adopted());
    assert!(active.merit_weapon_skill_book.learned(Id::MeritWarrior));
    assert!(active.skillchains.discovered(Chain::Liquefaction));
    assert_eq!(Snapshot::decode(&active.encode()).unwrap(), active.clone());
    // Dropping the committed adoption is refused and leaves the file intact.
    let committed = std::fs::read(store.path()).unwrap();
    let mut dropped = active.clone();
    dropped.merit_weapon_skills = world_core::merit_weapon_skills::Context::default();
    let regressed = upgraded.checkpoint(dropped.clone()).unwrap();
    assert!(store.commit(Some(upgraded.revision()), &regressed).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), committed);
    // Travelling again never re-mints or overwrites the pre-adoption copy.
    let back = baseline(&areas[0]).1;
    let arrival = upgraded.arrive(active.clone(), back.clone()).unwrap();
    let moved = upgraded.travel(active.clone(), arrival).unwrap();
    store.commit(Some(upgraded.revision()), &moved).unwrap();
    assert_eq!(std::fs::read(&expected).unwrap(), original);
    let matches: Vec<_> = std::fs::read_dir(store.path().parent().unwrap())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x.to_string_lossy().starts_with("bak"))
                && std::fs::read(e.path())
                    .map(|b| b == original)
                    .unwrap_or(false)
        })
        .collect();
    assert_eq!(matches.len(), 1);
    let continued = store.load().unwrap().unwrap();
    assert!(continued
        .active()
        .merit_weapon_skill_book
        .learned(Id::MeritWarrior));
    assert!(continued
        .active()
        .skillchains
        .discovered(Chain::Liquefaction));
}
