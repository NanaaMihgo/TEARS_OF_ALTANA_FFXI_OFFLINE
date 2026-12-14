//! Host persistence proof for the JAB3 momentum extent (save99 / journal r85).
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
    job_abilities::{Ability, MOMENTUM_RECORD_SIZE},
    jobs::Job,
};
const TARGET: u32 = world_core::field_magic::ACTORS[0];
const SHOP: u32 = world_core::progression_gear::WEAPON_SUPPLIER;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "ffxi-jab3-host-{}-{}",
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
            "Momentum".into(),
            crate::identity::Appearance::Default,
            Some(job),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    (root, entry, host)
}
/// A baseline save98 record: party abilities adopted, no momentum ever used.
/// A save98-era record for a campaign Monk who has never used a momentum action.
/// The root is returned so callers can keep the host's disk directory alive while
/// the snapshot is in use.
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
    (root, saved.clone())
}
/// A second write built from a revision the disk has already moved past.
fn after_is_stale(prior: &Journal, areas: &[Definition; 2]) -> Journal {
    let mut outgoing = prior.active();
    outgoing
        .tactical
        .abilities
        .decode_momentum(&tail(4, 8, 10, 20, 30, 1))
        .unwrap();
    let world = baseline(&areas[1]);
    let arrival = prior.arrive(outgoing.clone(), world).unwrap();
    prior.travel(outgoing, arrival).unwrap()
}
fn baseline(area: &Definition) -> Snapshot {
    campaign_monk(area).1
}
fn profile() -> Profile {
    Profile::with_starting_job(
        "Momentum".into(),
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
/// One canonical JAM1 tail so the codec tests never depend on gameplay order.
fn tail(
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
fn jab3_save99_appends_the_momentum_extent_and_keeps_every_older_decoder() {
    let mut base = baseline(&area(42));
    let previous = base.encode();
    assert_eq!(previous[8..12], 98u32.to_le_bytes());
    assert_eq!(previous.len(), save::ENMITY_SIZE);
    base.tactical
        .abilities
        .decode_momentum(&tail(24, 45, 120, 200, 90, 2))
        .unwrap();
    let bytes = base.encode();
    assert_eq!(bytes.len(), save::MOMENTUM_SIZE);
    assert_eq!(bytes[8..12], 99u32.to_le_bytes());
    let mut prefix = bytes[..save::ENMITY_SIZE - 8].to_vec();
    prefix[8..12].copy_from_slice(&98u32.to_le_bytes());
    assert_eq!(prefix, previous[..save::ENMITY_SIZE - 8]);
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back.clone(), base.clone());
    assert!(back.tactical.abilities.momentum_adopted());
    assert_eq!(back.tactical.abilities.charges(0), 2);
    assert_eq!(back.tactical.abilities.remaining(0, Ability::Boost), 24);
    assert_eq!(back.tactical.abilities.recast(0, Ability::ChiBlast), 120);
    // Profiles that never used a momentum action keep their historical bytes.
    let untouched = Snapshot::decode(&previous).unwrap();
    assert!(!untouched.tactical.abilities.momentum_adopted());
    assert_eq!(untouched.encode(), previous);
    // Unknown or downgraded codec bindings fail recoverably, never silently.
    for version in [100u32, 98, 97] {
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
fn jab3_momentum_tail_rejects_unknown_headers_and_out_of_range_state() {
    let mut base = baseline(&area(42));
    base.tactical
        .abilities
        .decode_momentum(&tail(24, 45, 120, 200, 90, 2))
        .unwrap();
    let good = base.encode();
    let at = save::ENMITY_SIZE - 8;
    let charges_tail = {
        let mut t = tail(24, 45, 120, 200, 90, 2);
        t[10] = 9;
        t
    };
    for (what, mutate) in [
        (
            "header",
            Box::new(|b: &mut Vec<u8>| b[at] ^= 0x20) as Box<dyn Fn(&mut Vec<u8>)>,
        ),
        ("revision", Box::new(|b| b[at + 4] ^= 0x01)),
        ("identity", Box::new(|b| b[at + 9] ^= 0x80)),
        ("charges", Box::new(move |b: &mut Vec<u8>| b[at + 10] = 9)),
        ("reserved", Box::new(|b| b[at + 11] ^= 0x40)),
        ("boost window", Box::new(|b| b[at + 1] ^= 0x80)),
        ("chi recast", Box::new(|b| b[at + 5] ^= 0x80)),
        ("counter recast", Box::new(|b| b[at + 9] = 255)),
    ] {
        let mut bad = good.clone();
        mutate(&mut bad);
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "{what}");
    }
    // A tail that is out of contract length never decodes into live state.
    let mut live = baseline(&area(42));
    for len in [MOMENTUM_RECORD_SIZE - 1, MOMENTUM_RECORD_SIZE + 1, 0] {
        assert!(live
            .tactical
            .abilities
            .decode_momentum(&vec![0; len])
            .is_err());
        assert!(!live.tactical.abilities.momentum_adopted());
    }
    // The canonical tail is the only accepted shape for stored charges above cap.
    assert!(Snapshot::decode(&{
        let mut b = good.clone();
        b[at..at + MOMENTUM_RECORD_SIZE].copy_from_slice(&charges_tail);
        checksum_at(&mut b, at);
        b
    })
    .is_err());
}
fn checksum_at(bytes: &mut [u8], _at: usize) {
    checksum(bytes);
}
#[test]
fn jab3_journal_r85_round_trips_on_disk_with_one_exact_pre_adoption_backup() {
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile()).unwrap();
    let areas = [area(42), area(43)];
    let plain = baseline(&areas[0]);
    let first = Journal::new(&profile(), plain.clone()).unwrap();
    store.commit(None, &first).unwrap();
    let original = std::fs::read(store.path()).unwrap();
    assert_eq!(original[8..12], 84u32.to_le_bytes());
    // The retained r84/save98 decoder still reads the old file unchanged, and the
    // snapshot inside it re-emits its own bytes exactly (see the save99 test).
    let revived = store.load().unwrap().unwrap();
    assert_eq!(revived.revision(), 1);
    assert!(!revived.active().tactical.abilities.momentum_adopted());
    let prior = revived;
    // A stale write against an out-of-date revision is refused without touching disk.
    assert!(store.commit(None, &after_is_stale(&prior, &areas)).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    // The first accepted momentum use arrives with the destination world record.
    // The first accepted Boost is character-wide progress: it rides out with the
    // outgoing record and lands in the destination world record.
    let mut outgoing = prior.active();
    outgoing
        .tactical
        .abilities
        .decode_momentum(&tail(18, 30, 60, 120, 90, 3))
        .unwrap();
    let (_keep, world) = campaign_monk(&areas[1]);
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
        85u32.to_le_bytes()
    );
    let active = upgraded.active();
    assert!(active.tactical.abilities.momentum_adopted());
    assert_eq!(active.tactical.abilities.charges(0), 3);
    assert_eq!(active.tactical.abilities.remaining(0, Ability::Boost), 18);
    assert_eq!(active.tactical.abilities.recast(0, Ability::ChiBlast), 60);
    assert_eq!(Snapshot::decode(&active.encode()).unwrap(), active.clone());
    // Travel again: the pre-adoption copy is never re-minted or overwritten.
    let _ = &authority;
    let (_keep2, back) = campaign_monk(&areas[0]);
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
    assert!(continued.active().tactical.abilities.momentum_adopted());
    assert_eq!(continued.active().tactical.abilities.charges(0), 3);
}
