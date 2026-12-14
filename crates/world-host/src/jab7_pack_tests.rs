//! Host persistence proof for the JAB7 packs (save103 / journal r89): the
//! support abilities (SUP1), the MNK toolkit (MHH1), the earned merits (MRT1),
//! the artifact chains (ART1) and the quested weapon-skill unlocks (WSU1).
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, Snapshot},
    Host,
};
use std::{path::PathBuf, sync::Arc};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    artifact_chains::{self, Chain, Live, Piece},
    authority::Authority,
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    merits::{self, Group2},
    mnk_toolkit, support_abilities,
    weapon_skills::Id,
};
const SHOP: u32 = world_core::progression_gear::WEAPON_SUPPLIER;
/// The authored Warrior quest source of the main-hand artifact piece.
const QUEST: u32 = SHOP + 1;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "ffxi-jab7-host-{}-{}",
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
        vec![
            Actor {
                id: SHOP,
                source_row: 2,
                name: "Fixture supplier".into(),
                home: glam::Vec3::new(1., 0., 1.5),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            },
            Actor {
                id: QUEST,
                source_row: 3,
                name: "Endracion".into(),
                home: glam::Vec3::new(-1., 0., 1.5),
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
/// A save102-era record: the THF toolkit adopted, no JAB7 pack.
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
/// The four record-only packs with observable state: adopted packs with their
/// timers, an earned merit pool and one quested unlock.
fn with_record_packs(mut saved: Snapshot) -> Snapshot {
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .support_abilities
            .adopt(portable_data.career, true)
    }
    .unwrap());
    assert!(saved
        .support_abilities
        .toggle_stance(support_abilities::Stance::Solace));
    assert!(saved.support_abilities.arm_retaliation());
    assert!(saved.support_abilities.toggle_composure());
    assert!(saved.support_abilities.arm_seal());
    assert!(saved
        .support_abilities
        .start_recast(support_abilities::Ability::Composure));
    assert!(saved.support_abilities.store_heal_charge());
    assert!({
        let portable_data = saved.data_mut();
        portable_data.mnk_toolkit.adopt(portable_data.career, true)
    }
    .unwrap());
    assert!(saved
        .mnk_toolkit
        .start_recast(mnk_toolkit::Ability::Footwork));
    saved.merits.earn(merits::POINTS_PER_EXCESS * 7 + 5);
    assert!(saved.merits.arm(Group2::Mantra));
    assert!(saved.merits.start_window(Group2::Mantra));
    assert!(saved.merits.start_recast(Group2::Feint));
    assert!(saved.weapon_skill_unlocks.learn(Id::QuestedSword));
    saved
}
/// The authored Warrior quest area. The host fixture zone is a synthetic scene,
/// so the artifact evidence is this real owned area identity instead: the claim
/// only reads the career, bag, record and live evidence.
fn quest_area() -> Definition {
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|landscape| landscape.area == 230)
        .expect("verified Southern San d'Oria")
        .scene;
    Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: 230,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: QUEST,
            source_row: 3,
            name: "Endracion".into(),
            home: glam::Vec3::new(-1., 0., 1.5),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        }],
        glam::Vec3::new(0., 0., 1.5),
    )
    .unwrap()
}
/// The earned artifact weapon, whose claim also changes the shared bag prefix.
fn with_artifact(mut saved: Snapshot) -> Snapshot {
    let area = quest_area();
    let mut bag = saved.inventory;
    let mut book = saved.artifacts;
    let earned = artifact_chains::claim(
        saved.career,
        &mut bag,
        &mut book,
        Chain::Warrior,
        Piece::Weapon,
        Live::Quest {
            area: &area,
            actor: QUEST,
        },
    )
    .unwrap();
    assert_eq!(
        earned,
        Some(artifact_chains::step(Chain::Warrior, Piece::Weapon).item)
    );
    saved.inventory = bag;
    saved.artifacts = book;
    saved
}
/// Every JAB7 pack at once.
fn with_packs(saved: Snapshot) -> Snapshot {
    with_artifact(with_record_packs(saved.clone()))
}
fn after_is_stale(prior: &Journal, areas: &[Definition; 2]) -> Journal {
    let outgoing = with_packs(prior.active());
    let world = with_packs(baseline(&areas[1]).1);
    let arrival = prior.arrive(outgoing.clone(), world).unwrap();
    prior.travel(outgoing, arrival).unwrap()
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
fn jab7_save103_appends_every_pack_and_keeps_every_older_decoder() {
    let fixture = area(42);
    let (_root, base) = baseline(&fixture);
    let previous = base.encode();
    assert_eq!(previous[8..12], 102u32.to_le_bytes());
    assert_eq!(previous.len(), save::THF_SIZE);
    // The four record-only packs leave the frozen save102 prefix untouched.
    let base = with_record_packs(base.clone());
    let bytes = base.encode();
    assert_eq!(bytes.len(), save::WEAPON_UNLOCKS_SIZE);
    assert_eq!(bytes[8..12], 103u32.to_le_bytes());
    let mut prefix = bytes[..save::THF_SIZE - 8].to_vec();
    prefix[8..12].copy_from_slice(&102u32.to_le_bytes());
    assert_eq!(prefix, previous[..save::THF_SIZE - 8]);
    // The artifact claim adds its piece to the bag and only its own extent.
    let base = with_artifact(base.clone());
    let claimed = base.encode();
    assert_eq!(claimed.len(), save::WEAPON_UNLOCKS_SIZE);
    assert_eq!(claimed[8..12], 103u32.to_le_bytes());
    assert_eq!(
        claimed[save::THF_SIZE - 8..save::MERITS_SIZE - 8],
        bytes[save::THF_SIZE - 8..save::MERITS_SIZE - 8]
    );
    assert_eq!(
        claimed[save::ARTIFACTS_SIZE - 8..save::WEAPON_UNLOCKS_SIZE - 8],
        bytes[save::ARTIFACTS_SIZE - 8..save::WEAPON_UNLOCKS_SIZE - 8]
    );
    assert_ne!(
        claimed[save::MERITS_SIZE - 8..save::ARTIFACTS_SIZE - 8],
        bytes[save::MERITS_SIZE - 8..save::ARTIFACTS_SIZE - 8]
    );
    let bytes = claimed;
    // Every pack's own state survives the round trip.
    let back = Snapshot::decode(&bytes).unwrap();
    assert_eq!(back.clone(), base.clone());
    assert!(back.support_abilities.enabled());
    assert_eq!(
        back.support_abilities.stance(),
        Some(support_abilities::Stance::Solace)
    );
    assert!(back.support_abilities.retaliating() && back.support_abilities.composed());
    assert!(back.support_abilities.seal_armed());
    assert_eq!(back.support_abilities.solace_charges(), 1);
    assert_eq!(
        back.support_abilities
            .recast(support_abilities::Ability::Composure),
        support_abilities::entry(support_abilities::Ability::Composure).recast
    );
    assert!(back.mnk_toolkit.enabled());
    assert_eq!(
        back.mnk_toolkit.recast(),
        mnk_toolkit::ability(mnk_toolkit::Ability::Footwork).recast
    );
    assert_eq!(back.merits, base.merits);
    assert_eq!((back.merits.earned(), back.merits.points()), (7, 7));
    assert_eq!(back.merits.partial(), 5);
    assert!(back.merits.armed(Group2::Mantra) && back.merits.window(Group2::Mantra) > 0);
    assert!(
        back.merits.recast(Group2::Feint) > 0,
        "the Feint recast survives"
    );
    assert!(back.artifacts.claimed(Chain::Warrior, Piece::Weapon));
    assert_eq!(back.artifacts.count(), 1);
    assert!(
        back.inventory
            .count(artifact_chains::step(Chain::Warrior, Piece::Weapon).item)
            == 1
    );
    assert_eq!(back.weapon_skill_unlocks, base.weapon_skill_unlocks);
    assert!(back.weapon_skill_unlocks.learned(Id::QuestedSword));
    // Older records keep their historical bytes exactly.
    let untouched = Snapshot::decode(&previous).unwrap();
    assert!(!untouched.support_abilities.enabled());
    assert!(!untouched.mnk_toolkit.enabled());
    assert!(!untouched.merits.used() && !untouched.artifacts.used());
    assert_eq!(untouched.encode(), previous);
    // Unknown, downgraded and truncated bindings fail recoverably.
    for version in [104u32, 102, 101, 100] {
        let mut bad = bytes.clone();
        bad[8..12].copy_from_slice(&version.to_le_bytes());
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "version {version}");
    }
    for len in [
        save::WEAPON_UNLOCKS_SIZE - 1,
        save::WEAPON_UNLOCKS_SIZE - 2,
        save::THF_SIZE,
    ] {
        let mut short = bytes[..len].to_vec();
        checksum(&mut short);
        assert!(Snapshot::decode(&short).is_err(), "length {len}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    checksum(&mut longer);
    assert!(Snapshot::decode(&longer).is_err(), "one byte too long");
    // A save102 encoder still refuses to drop an enabled JAB7 pack.
    let mut downgraded = base.clone();
    downgraded.thf = world_core::thf_toolkit::Context::default();
    let caught = std::panic::catch_unwind(move || downgraded.encode_extended(102));
    assert!(caught.is_err(), "save102 cannot carry a JAB7 pack");
}

#[test]
fn jab7_tail_rejects_unknown_headers_and_bad_pack_records() {
    let fixture = area(42);
    let (_root, base) = baseline(&fixture);
    let base = with_packs(base.clone());
    let good = base.encode();
    let at = [
        save::THF_SIZE - 8,
        save::SUPPORT_ABILITIES_SIZE - 8,
        save::MNK_TOOLKIT_SIZE - 8,
        save::MERITS_SIZE - 8,
        save::ARTIFACTS_SIZE - 8,
    ];
    for (what, mutate) in [
        (
            "support header",
            Box::new(|b: &mut Vec<u8>| b[at[0]] ^= 0x20) as Box<dyn Fn(&mut Vec<u8>)>,
        ),
        ("support revision", Box::new(|b| b[at[0] + 4] ^= 0x01)),
        ("support identity", Box::new(|b| b[at[0] + 9] ^= 0x80)),
        ("support padding", Box::new(|b| b[at[0] + 23] ^= 0x40)),
        (
            "support stance",
            Box::new(|b: &mut Vec<u8>| b[at[0] + 16] = u8::MAX),
        ),
        ("mnk header", Box::new(|b| b[at[1]] ^= 0x20)),
        ("mnk revision", Box::new(|b| b[at[1] + 4] ^= 0x01)),
        ("mnk identity", Box::new(|b| b[at[1] + 9] ^= 0x80)),
        ("mnk padding", Box::new(|b| b[at[1] + 20] ^= 0x40)),
        (
            "mnk timer",
            Box::new(|b: &mut Vec<u8>| {
                b[at[1] + 16..at[1] + 18].copy_from_slice(&u16::MAX.to_le_bytes())
            }),
        ),
        ("merit source", Box::new(|b| b[at[2] + 8] ^= 0x80)),
        (
            "merit pool",
            Box::new(|b: &mut Vec<u8>| {
                b[at[2] + 16..at[2] + 20].copy_from_slice(&(merits::POOL_CAP + 1).to_le_bytes())
            }),
        ),
        (
            "merit allocation",
            Box::new(|b: &mut Vec<u8>| {
                b[at[2] + 28..at[2] + 30].copy_from_slice(&u16::MAX.to_le_bytes())
            }),
        ),
        ("artifact source", Box::new(|b| b[at[3] + 8] ^= 0x80)),
        (
            "artifact bits",
            Box::new(|b: &mut Vec<u8>| {
                b[at[3] + 16..at[3] + 24].copy_from_slice(&u64::MAX.to_le_bytes())
            }),
        ),
        ("unlock header", Box::new(|b| b[at[4]] ^= 0x20)),
        ("unlock revision", Box::new(|b| b[at[4] + 4] ^= 0x01)),
        ("unlock identity", Box::new(|b| b[at[4] + 9] ^= 0x80)),
        ("unlock padding", Box::new(|b| b[at[4] + 18] ^= 0x40)),
        (
            "unlock bits",
            Box::new(|b: &mut Vec<u8>| {
                b[at[4] + 16..at[4] + 18].copy_from_slice(&u16::MAX.to_le_bytes())
            }),
        ),
    ] {
        let mut bad = good.clone();
        mutate(&mut bad);
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "{what}");
    }
    // Each pack's own decoder rejects a wrong extent length.
    for record in [
        world_core::support_abilities::RECORD_SIZE,
        world_core::mnk_toolkit::RECORD_SIZE,
        world_core::merits::RECORD_SIZE,
        world_core::artifact_chains::RECORD_SIZE,
        world_core::weapon_skill_unlocks::RECORD_SIZE,
    ] {
        assert!(world_core::support_abilities::Context::decode(&vec![0; record - 1]).is_err());
        assert!(world_core::mnk_toolkit::Context::decode(&vec![0; record + 1]).is_err());
        assert!(world_core::merits::Book::decode(&vec![0; record - 1]).is_err());
        assert!(world_core::artifact_chains::Book::decode(&vec![0; record + 1]).is_err());
        assert!(world_core::weapon_skill_unlocks::Book::decode(&vec![0; record + 1]).is_err());
    }
}

#[test]
fn jab7_journal_r89_round_trips_on_disk_with_one_exact_pre_adoption_backup() {
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile()).unwrap();
    let areas = [area(42), area(43)];
    let (_keep, plain) = baseline(&areas[0]);
    let first = Journal::new(&profile(), plain).unwrap();
    store.commit(None, &first).unwrap();
    let original = std::fs::read(store.path()).unwrap();
    assert_eq!(original[8..12], 88u32.to_le_bytes());
    let revived = store.load().unwrap().unwrap();
    assert_eq!(revived.revision(), 1);
    assert!(!revived.active().merits.used() && !revived.active().artifacts.used());
    let prior = revived;
    assert!(store.commit(None, &after_is_stale(&prior, &areas)).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    let outgoing = with_packs(prior.active());
    let world = with_packs(baseline(&areas[1]).1);
    let arrival = prior.arrive(outgoing.clone(), world.clone()).unwrap();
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
        89u32.to_le_bytes()
    );
    let active = upgraded.active();
    assert!(active.support_abilities.enabled() && active.mnk_toolkit.enabled());
    assert!(active.merits.used() && active.artifacts.used());
    assert!(active.weapon_skill_unlocks.learned(Id::QuestedSword));
    assert_eq!(Snapshot::decode(&active.encode()).unwrap(), active.clone());
    // Travelling again never re-mints or overwrites the pre-adoption copy.
    let back = with_packs(baseline(&areas[0]).1);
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
        .weapon_skill_unlocks
        .learned(Id::QuestedSword));
}
