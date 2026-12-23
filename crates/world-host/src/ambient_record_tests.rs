//! Ambient144/128 records and actual Host second-body admission/Continue.
//! Prior career/physical/control/enmity history and flat native-ID placements
//! are explicit analytical prerequisites, not job admission or a native route.
use crate::{
    identity::{CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{self, Camera, SaveStore, Snapshot, AMBIENT_SIZE, BARD_TEMPO_SIZE},
    Host,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use world_core::{
    ambient_combat::{self, Roster},
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    collision::CollisionWorld,
    party_battle::Order,
};
const FIRST: u32 = 0x01093023;
const SECOND: u32 = 0x01093024;
const THIRD: u32 = 0x01093025;
const SCENE: u64 = 42;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "ffxi-ambient-record-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn camera() -> Camera {
    Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn area(scene: u64) -> Arc<Definition> {
    Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 147,
                entity_slot: 6867,
                entity_source: 91,
                area_source: 92,
            },
            [FIRST, SECOND, THIRD]
                .into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: format!("Analytical ordinary body {i}"),
                    home: glam::Vec3::new(2., 0., i as f32 - 1.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect(),
            glam::Vec3::ZERO,
        )
        .unwrap(),
    )
}
pub(crate) fn authority(scene: u64, available: bool) -> Authority {
    let a = area(scene);
    Authority::new_area(
        CollisionWorld::new([
            [[-100., 0., -100.], [100., 0., 100.], [100., 0., -100.]],
            [[-100., 0., -100.], [-100., 0., 100.], [100., 0., 100.]],
        ]),
        glam::Vec2::ZERO,
        scene,
        a,
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_ambient_content(available)
    .unwrap()
}
fn graph() -> Arc<crate::connections::Graph> {
    Arc::new(crate::connections::puppetmaster_auxiliary_test_graph(vec![
        (*area(42)).clone(),
        (*area(43)).clone(),
    ]))
}
fn prerequisites() -> Snapshot {
    let mut saved = super::bard_record_tests::bard_with_physical(true);
    {
        let portable_data = saved.data_mut();
        portable_data.party_abilities.adopt(
            portable_data.career,
            portable_data.party_battle.physical,
            portable_data.tactical.abilities,
            true,
        )
    }
    .unwrap();
    saved.party_battle.set_order(Order::Hold);
    let a = area(SCENE);
    saved.area_identity = a.identity();
    saved.area_combat = world_core::area_combat::Population::new(&a);
    saved.area_motion =
        world_core::area_motion::Motion::from_population(&a, &saved.area_combat, None);
    saved.steal_claims = if saved.steal.enabled() {
        world_core::steal::Claims::new(&a)
    } else {
        Default::default()
    };
    saved.position = [0.; 3];
    saved.practice = None;
    saved.poison = Default::default();
    saved.battle_group = Default::default();
    saved.battle_magic = Default::default();
    saved.enmity.clear();
    saved.ambient = Default::default();
    saved.validate().unwrap();
    saved
}
fn seed(path: &Path) -> Profile {
    let mut entry = CharacterEntry::load(path);
    entry.create("AmbientCold".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    Store::new(path, &profile)
        .unwrap()
        .commit(
            None,
            &Journal::new(&profile, prerequisites())
                .unwrap()
                .first_commit(),
        )
        .unwrap();
    profile
}
fn fresh(path: &Path, scene: u64, available: bool) -> (CharacterEntry, Host) {
    let entry = CharacterEntry::load(path);
    let host = Host::with_connections(
        authority(scene, available),
        entry.gate(),
        SaveStore::new(path, scene),
        graph(),
    );
    (entry, host)
}
fn load(path: &Path, scene: u64, available: bool) -> (CharacterEntry, Host) {
    let (mut entry, mut host) = fresh(path, scene, available);
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}
fn send(h: &mut Host, c: Command) -> bool {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn step(h: &mut Host, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn pull(h: &mut Host, id: u32) {
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    assert!(send(h, Command::SetAutoAttack(false)));
}
fn three_bodies(h: &mut Host) {
    pull(h, FIRST);
    assert!(send(h, Command::Attack));
    step(h, 31);
    let first = h.state().practice.unwrap();
    assert!(first.player_swing.is_none() && first.cooldown > 0);
    pull(h, SECOND);
    let second = h.state().practice.unwrap();
    assert_eq!(
        (second.cooldown, second.cycle_ticks, second.hands()),
        (first.cooldown, first.cycle_ticks, first.hands())
    );
    let parked = h.state().ambient.enemy(FIRST).unwrap();
    assert_eq!(parked.cooldown, 0);
    assert!(parked.player_swing.is_none());
    pull(h, THIRD);
    assert_eq!(h.state().ambient.len(), 2);
    assert!(!h.state().battle_group.active());
}
fn files(path: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut v: Vec<(PathBuf, Vec<u8>)> = fs::read_dir(path)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (e.file_name().into(), fs::read(e.path()).unwrap())
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}
fn rehash(b: &mut [u8]) {
    let end = b.len() - 8;
    let hash = save::fingerprint(&b[..end]);
    b[end..].copy_from_slice(&hash.to_le_bytes());
}

#[test]
fn ambient_records_zero_extension_preserves_all_predecessor_codecs_and_natural_selection() {
    let old = save::tests::sample();
    // The production extended writer starts at11. Older immutable readers
    // have their own audited shorter prefix extents, not SIZE-byte envelopes.
    let legacy_prefix = old.encode_extended(14);
    for (version, extent) in [
        (1u32, 60usize),
        (2, 64),
        (3, 72),
        (4, 136),
        (5, 144),
        (6, 176),
        (7, 192),
        (8, 208),
        (9, 216),
        (10, 224),
    ] {
        let mut bytes = legacy_prefix[..extent].to_vec();
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        rehash(&mut bytes);
        let decoded = Snapshot::decode(&bytes).unwrap();
        assert!(!decoded.ambient.used());
        assert_eq!(decoded.position, old.position);
        assert_eq!(decoded.zone, old.zone);
        let mut canonical = decoded.encode_extended(14)[..extent].to_vec();
        canonical[8..12].copy_from_slice(&version.to_le_bytes());
        rehash(&mut canonical);
        assert_eq!(canonical, bytes, "legacy reader {version}");
    }
    // Save81/82 require an enabled version-specific Lightbringer record;
    // their real fixtures are covered by ambient_legacy_lightbringer below.
    for version in (11..=143).filter(|v| !matches!(*v, 81 | 82)) {
        let bytes = old.encode_extended(version);
        let decoded = Snapshot::decode(&bytes).unwrap();
        assert!(!decoded.ambient.used());
        assert_eq!(
            decoded.encode_extended(version),
            bytes,
            "predecessor {version}"
        );
    }
    for old in [
        save::tests::sample(),
        prerequisites(),
        super::puppetmaster_trial_instance_record_tests::ready135(),
    ] {
        let natural = old.encode();
        let extended = old.encode_extended(144);
        assert_eq!(extended.len(), AMBIENT_SIZE);
        assert!(extended[BARD_TEMPO_SIZE - 8..AMBIENT_SIZE - 8]
            .iter()
            .all(|b| *b == 0));
        assert_eq!(Snapshot::decode(&extended).unwrap().encode(), natural);
    }
}

#[test]
fn ambient_records_actual_host_two_peers_and_one_recovery_cold_continue_atomically() {
    let root = Temporary::new();
    seed(&root.0);
    let (entry, mut host) = load(&root.0, SCENE, true);
    three_bodies(&mut host);
    step(&mut host, 185);
    let expected = host.checkpoint();
    assert!(expected
        .combat_rounds()
        .into_iter()
        .flatten()
        .any(|r| r.enemy_swing.is_some()));
    host.save(&SaveStore::new(&root.0, SCENE), camera())
        .unwrap();
    let journal_path = host.character_save_path().unwrap().to_path_buf();
    let bytes = fs::read(&journal_path).unwrap();
    assert_eq!(&bytes[8..12], &128u32.to_le_bytes());
    drop(host);
    drop(entry);
    let disk = files(&root.0);
    let (mut absent_entry, mut absent) = fresh(&root.0, SCENE, false);
    let initial = absent.checkpoint();
    assert!(absent.continue_character(&mut absent_entry).is_err());
    assert_eq!(absent.checkpoint(), initial.clone());
    assert!(!absent_entry.view().playing);
    assert_eq!(files(&root.0), disk);
    drop(absent);
    drop(absent_entry);
    let (entry, mut host) = load(&root.0, SCENE, true);
    assert_eq!(host.checkpoint(), expected.clone());
    let mut reference = authority(SCENE, true);
    reference.restore(expected.clone()).unwrap();
    for _ in 0..90 {
        step(&mut host, 1);
        reference.advance(1. / 60.).unwrap();
        assert_eq!(host.checkpoint(), reference.checkpoint());
    }
    host.save(&SaveStore::new(&root.0, SCENE), camera())
        .unwrap();
    drop(host);
    drop(entry);
    let good = fs::read(&journal_path).unwrap();
    // The valid outer checksums cannot disguise an invalid ambient reserved byte.
    let mut bad = good.clone();
    let record = 48;
    bad[record + BARD_TEMPO_SIZE - 8 + 40] = 1;
    rehash(&mut bad[record..record + AMBIENT_SIZE]);
    rehash(&mut bad);
    fs::write(&journal_path, &bad).unwrap();
    let before = files(&root.0);
    let (mut entry, mut host) = fresh(&root.0, SCENE, true);
    let initial = host.checkpoint();
    assert!(host.continue_character(&mut entry).is_err());
    assert_eq!(host.checkpoint(), initial.clone());
    assert!(!entry.view().playing);
    assert_eq!(files(&root.0), before);
}

#[test]
fn ambient_records_used_append_is_exact_and_refuses_malformed_body_ownership() {
    let root = Temporary::new();
    let profile = seed(&root.0);
    let (_entry, mut host) = load(&root.0, SCENE, true);
    three_bodies(&mut host);
    let saved = crate::snapshot(host.state(), SCENE, camera());
    saved.validate().unwrap();
    let bytes = saved.encode();
    assert_eq!(bytes.len(), BARD_TEMPO_SIZE + 624);
    assert_eq!(&bytes[8..12], &144u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    assert!(std::panic::catch_unwind(|| saved.encode_extended(143)).is_err());
    let start = BARD_TEMPO_SIZE - 8;
    for offset in [
        start,
        start + 8,
        start + 12,
        start + 14,
        start + 16,
        start + 24,
        start + 32,
        start + 40,
        start + 64 + 32,
        start + 64 + 80 + 79,
        AMBIENT_SIZE - 9,
    ] {
        let mut bad = bytes.clone();
        bad[offset] ^= 128;
        rehash(&mut bad);
        assert!(
            Snapshot::decode(&bad).is_err(),
            "accepted ambient corruption at {offset}"
        );
    }
    let mut duplicate = bytes.clone();
    let first = duplicate[start + 64..start + 144].to_vec();
    duplicate[start + 144..start + 224].copy_from_slice(&first);
    rehash(&mut duplicate);
    assert!(Snapshot::decode(&duplicate).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes;
    extra.push(0);
    assert!(Snapshot::decode(&extra).is_err());
    // Even when its last parked body departs, world history cannot silently
    // return to an old envelope through a valid-looking empty snapshot.
    let mut empty = saved.clone();
    empty.retire_ambient().unwrap();
    assert!(empty.ambient.used() && !empty.ambient.has_rounds());
    empty.validate().unwrap();
    let journal = Journal::new(&profile, empty.clone()).unwrap();
    let mut erased = empty.clone();
    erased.ambient = Default::default();
    erased.validate().unwrap();
    assert!(journal.checkpoint(erased.clone()).is_err());
}

#[test]
fn ambient_records_actual_host_retreat_two_world_travel_preserves_empty_history() {
    let root = Temporary::new();
    seed(&root.0);
    let (entry, mut host) = load(&root.0, SCENE, true);
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    three_bodies(&mut host);
    // Ordinary actual movement, not a terminal Round patch, withdraws the group
    // of independently owned bodies before the existing safe travel adapter.
    assert!(send(
        &mut host,
        Command::Input {
            movement: -glam::Vec2::X,
            yaw: 0.
        }
    ));
    for _ in 0..900 {
        step(&mut host, 1);
        if host
            .state()
            .combat_rounds()
            .into_iter()
            .flatten()
            .all(|r| !r.active())
        {
            break;
        }
    }
    assert!(send(
        &mut host,
        Command::Input {
            movement: glam::Vec2::ZERO,
            yaw: 0.
        }
    ));
    assert!(host
        .state()
        .combat_rounds()
        .into_iter()
        .flatten()
        .all(|r| !r.active()));
    let resources = (
        host.state().health,
        host.state().magic,
        host.state().inventory,
        host.state().career,
    );
    let population = host.state().area_combat;
    host.travel(authority(43, true), SaveStore::new(&root.0, 43), camera())
        .unwrap();
    assert!(
        !host.state().ambient.used(),
        "outgoing world history is not character progress"
    );
    host.travel(
        authority(SCENE, false),
        SaveStore::new(&root.0, SCENE),
        camera(),
    )
    .unwrap();
    assert!(host.state().ambient.used());
    assert!(!host.state().ambient.has_rounds());
    assert_eq!(host.state().area_combat, population);
    assert_eq!(
        (
            host.state().health,
            host.state().magic,
            host.state().inventory,
            host.state().career
        ),
        resources
    );
    host.save(&SaveStore::new(&root.0, SCENE), camera())
        .unwrap();
    let expected = host.checkpoint();
    drop(host);
    drop(entry);
    let (_entry, host) = load(&root.0, SCENE, false);
    assert_eq!(host.checkpoint(), expected.clone());
}

#[test]
fn ambient_records_uniform128_keeps_unaffected_world_and_instance_zero_rosters() {
    let root = Temporary::new();
    let mut entry = CharacterEntry::load(&root.0);
    entry.create("AmbientInstance".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let mut source = super::puppetmaster_trial_instance_record_tests::invited136();
    let inside = super::puppetmaster_trial_instance_record_tests::inside(source.clone());
    // Envelope-only history fixture; no city combat or ordinary instance
    // acquisition is asserted by constructing this canonical empty record.
    let mut history = [0u8; ambient_combat::RECORD_SIZE];
    history[..8].copy_from_slice(b"FFXIAMBT");
    history[8..12].copy_from_slice(&1u32.to_le_bytes());
    history[14..16].copy_from_slice(&1u16.to_le_bytes());
    history[16..24].copy_from_slice(&ambient_combat::identity().to_le_bytes());
    history[24..32].copy_from_slice(&source.zone.to_le_bytes());
    history[32..40].copy_from_slice(&source.area_identity.to_le_bytes());
    source.ambient = Roster::decode(&history, source.career).unwrap();
    source.validate().unwrap();
    let j = Journal::new(&profile, source.clone())
        .unwrap()
        .enter_instance(source.clone(), inside.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &j).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &128u32.to_le_bytes());
    assert_eq!(&bytes[56..60], &144u32.to_le_bytes());
    let trailer = 48 + AMBIENT_SIZE;
    assert_eq!(&bytes[trailer..trailer + 4], b"PIS1");
    assert_eq!(
        &bytes[trailer + 8..trailer + 12],
        &(AMBIENT_SIZE as u32).to_le_bytes()
    );
    assert_eq!(&bytes[trailer + 24..trailer + 28], &144u32.to_le_bytes());
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active_instance(), Some(inside.clone()));
    assert_eq!(
        loaded
            .visited_worlds()
            .find(|world| world.zone == source.zone)
            .unwrap()
            .ambient,
        source.ambient
    );
}
