//! Host persistence proof for the trait extension (save101 / journal r87).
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
    job_abilities::MOMENTUM_RECORD_SIZE,
    jobs::Job,
};
const TARGET: u32 = world_core::field_magic::ACTORS[0];
const SHOP: u32 = world_core::progression_gear::WEAPON_SUPPLIER;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "ffxi-jab5-host-{}-{}",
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
            area_ordinal: 120,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        },
        vec![
            Actor {
                id: TARGET,
                source_row: 1,
                name: "Fixture opponent".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            },
            Actor {
                id: SHOP,
                source_row: 2,
                name: "Fixture supplier".into(),
                home: glam::Vec3::new(1., 0., 1.5),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            },
        ],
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
            "TraitsExtra".into(),
            crate::identity::Appearance::Default,
            Some(job),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    (root, entry, host)
}
/// A save99-era record: momentum adopted, no trait pack yet.
fn campaign_monk(area: &Definition) -> (Temporary, Snapshot) {
    let (root, _entry, mut host) = fresh(area, Job::Monk);
    let mut cp = host.checkpoint();
    {
        let portable_data = cp.data_mut();
        portable_data.career.award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(45)
                .unwrap(),
            world_core::job_content::rules_for(portable_data.career).unwrap(),
        )
    }
    .unwrap();
    {
        let portable_data = cp.data_mut();
        portable_data.party_battle.race_attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            portable_data.party_battle.attributes,
            world_core::attributes::Race::Hume,
            true,
        )
    }
    .unwrap();
    host.authority.restore(cp.clone()).unwrap();
    let mut saved = crate::snapshot(host.state(), area.binding().scene, camera());
    {
        let portable_data = saved.data_mut();
        portable_data
            .tactical
            .abilities
            .adopt(portable_data.career, true)
    }
    .unwrap();
    if !saved.party_abilities.enabled() {
        assert!({
            let portable_data = saved.data_mut();
            portable_data.party_abilities.adopt(
                portable_data.career,
                portable_data.party_battle.physical,
                portable_data.tactical.abilities,
                true,
            )
        }
        .unwrap());
    }
    saved
        .tactical
        .abilities
        .decode_momentum(&momentum_tail(24, 45, 120, 200, 90, 2))
        .unwrap();
    (root, saved.clone())
}
/// A save100-era record: WAR/MNK traits adopted, no extension yet.
fn baseline(area: &Definition) -> (Temporary, Snapshot) {
    let (root, mut saved) = campaign_monk(area);
    assert!({
        let saved = saved.data_mut();
        saved.party_battle.traits.adopt(saved.career, true)
    }
    .unwrap());
    (root, saved)
}
fn after_is_stale(prior: &Journal, areas: &[Definition; 2]) -> Journal {
    let mut outgoing = prior.active();
    assert!({
        let outgoing = outgoing.data_mut();
        outgoing
            .party_battle
            .traits_extra
            .adopt(outgoing.career, true)
    }
    .unwrap());
    let world = baseline(&areas[1]).1;
    let arrival = prior.arrive(outgoing.clone(), world).unwrap();
    prior.travel(outgoing, arrival).unwrap()
}
fn profile() -> Profile {
    Profile::with_starting_job(
        "TraitsExtra".into(),
        crate::identity::Appearance::Default,
        Some(Job::RedMage),
    )
    .unwrap()
}
fn checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let sum = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
}
fn momentum_tail(
    boost_left: u16,
    boost_recast: u16,
    chi_recast: u16,
    counter_left: u16,
    counter_recast: u16,
    charges: u8,
) -> Vec<u8> {
    let mut b = vec![0; MOMENTUM_RECORD_SIZE];
    b[..4].copy_from_slice(b"JAM1");
    b[4..8].copy_from_slice(&1u32.to_le_bytes());
    b[8..16].copy_from_slice(&world_core::job_abilities::momentum_identity().to_le_bytes());
    let at = 16;
    b[at..at + 2].copy_from_slice(&boost_left.to_le_bytes());
    b[at + 2..at + 4].copy_from_slice(&boost_recast.to_le_bytes());
    b[at + 4..at + 6].copy_from_slice(&chi_recast.to_le_bytes());
    b[at + 6..at + 8].copy_from_slice(&counter_left.to_le_bytes());
    b[at + 8..at + 10].copy_from_slice(&counter_recast.to_le_bytes());
    b[at + 10] = charges;
    b
}

#[test]
fn jab5_save101_appends_the_extension_and_keeps_every_older_decoder() {
    let (_root, mut base) = baseline(&area(42));
    let previous = base.encode();
    assert_eq!(previous[8..12], 100u32.to_le_bytes());
    assert_eq!(previous.len(), save::TRAITS_SIZE);
    assert!({
        let base = base.data_mut();
        base.party_battle.traits_extra.adopt(base.career, true)
    }
    .unwrap());
    assert_eq!(base.party_battle.traits_extra.apply_petrify(0, 300), 300);
    assert_eq!(base.party_battle.traits_extra.apply_gravity(0, 600), 600);
    let bytes = base.encode();
    assert_eq!(bytes.len(), save::TRAITS_EXTRA_SIZE);
    assert_eq!(bytes[8..12], 101u32.to_le_bytes());
    // The save100 prefix is byte-identical once its own version field is restored.
    let mut prefix = bytes[..save::TRAITS_SIZE - 8].to_vec();
    prefix[8..12].copy_from_slice(&100u32.to_le_bytes());
    assert_eq!(prefix, previous[..save::TRAITS_SIZE - 8]);
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back.clone(), base);
    assert!(back.party_battle.traits_extra.enabled());
    assert_eq!(back.party_battle.traits_extra.petrify(0), 300);
    assert_eq!(back.party_battle.traits_extra.gravity(0), 600);
    // Older records keep their historical bytes exactly.
    let untouched = Snapshot::decode(&previous).unwrap();
    assert!(!untouched.party_battle.traits_extra.enabled());
    assert_eq!(untouched.encode(), previous);
    // Unknown, downgraded and truncated bindings fail recoverably.
    for version in [102u32, 100, 99] {
        let mut bad = bytes.clone();
        bad[8..12].copy_from_slice(&version.to_le_bytes());
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "version {version}");
    }
    let mut short = bytes[..bytes.len() - 1].to_vec();
    checksum(&mut short);
    assert!(Snapshot::decode(&short).is_err());
}

#[test]
fn jab5_extension_tail_rejects_unknown_headers_and_bad_bindings() {
    let (_root, mut base) = baseline(&area(42));
    assert!({
        let base = base.data_mut();
        base.party_battle.traits_extra.adopt(base.career, true)
    }
    .unwrap());
    let good = base.encode();
    let at = save::TRAITS_SIZE - 8;
    for (what, mutate) in [
        (
            "header",
            Box::new(|b: &mut Vec<u8>| b[at] ^= 0x20) as Box<dyn Fn(&mut Vec<u8>)>,
        ),
        ("revision", Box::new(|b| b[at + 4] ^= 0x01)),
        ("identity", Box::new(|b| b[at + 9] ^= 0x80)),
        ("padding", Box::new(|b| b[at + 46] ^= 0x40)),
        (
            "petrify",
            Box::new(|b: &mut Vec<u8>| {
                b[at + 16..at + 18]
                    .copy_from_slice(&(world_core::job_traits_extra::PETRIFY_MAX + 1).to_le_bytes())
            }),
        ),
        (
            "gravity",
            Box::new(|b: &mut Vec<u8>| {
                b[at + 30..at + 32]
                    .copy_from_slice(&(world_core::job_traits_extra::GRAVITY_MAX + 1).to_le_bytes())
            }),
        ),
    ] {
        let mut bad = good.clone();
        mutate(&mut bad);
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "{what}");
    }
    for len in [
        world_core::job_traits_extra::EXTRA_RECORD_SIZE - 1,
        world_core::job_traits_extra::EXTRA_RECORD_SIZE + 1,
        0,
    ] {
        assert!(world_core::job_traits_extra::Context::decode(&vec![0; len]).is_err());
    }
}

#[test]
fn jab5_journal_r87_round_trips_on_disk_with_one_exact_pre_adoption_backup() {
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile()).unwrap();
    let areas = [area(42), area(43)];
    let (_keep, plain) = baseline(&areas[0]);
    let first = Journal::new(&profile(), plain).unwrap();
    store.commit(None, &first).unwrap();
    let original = std::fs::read(store.path()).unwrap();
    assert_eq!(original[8..12], 86u32.to_le_bytes());
    let revived = store.load().unwrap().unwrap();
    assert_eq!(revived.revision(), 1);
    assert!(!revived.active().party_battle.traits_extra.enabled());
    let prior = revived;
    assert!(store.commit(None, &after_is_stale(&prior, &areas)).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    let mut outgoing = prior.active();
    assert!({
        let portable_data = outgoing.data_mut();
        portable_data
            .party_battle
            .traits_extra
            .adopt(portable_data.career, true)
    }
    .unwrap());
    assert_eq!(
        outgoing.party_battle.traits_extra.apply_petrify(0, 240),
        240
    );
    let (_keep2, world) = baseline(&areas[1]);
    let arrival = prior.arrive(outgoing.clone(), world).unwrap();
    let after = prior.travel(outgoing.clone(), arrival).unwrap();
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
        87u32.to_le_bytes()
    );
    let active = upgraded.active();
    assert!(active.party_battle.traits_extra.enabled());
    assert_eq!(active.party_battle.traits_extra.petrify(0), 240);
    assert_eq!(Snapshot::decode(&active.encode()).unwrap(), active.clone());
    // Travel again: the pre-adoption copy is never re-minted or overwritten.
    let (_keep3, back) = baseline(&areas[0]);
    let arrival = upgraded.arrive(active.clone(), back).unwrap();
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
    assert!(continued.active().party_battle.traits_extra.enabled());
    assert_eq!(continued.active().party_battle.traits_extra.petrify(0), 240);
}
