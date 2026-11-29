//! Opt-in actual194 adoption against the retained exact original Horlais area.
//! Synthetic Endracion/Keep populations and a private Graph metadata fixture
//! prove the all-visited transaction; no full road walk/native terrain claim.
use super::Graph;
use crate::{
    identity::CharacterEntry,
    journal::{Journal, Store},
    puppetmaster_trial_instance_record_tests::ready135,
    puppetmaster_trial_source_record_tests::{old134, source_world, station_world_source},
    save::{self, SaveStore, Snapshot},
    Host,
};
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use world_core::{
    area::Definition,
    authority::{Command, Request},
    puppetmaster_trial_instance as instance,
    puppetmaster_trial_travel::Action,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn backup_count(path: &Path) -> usize {
    fs::read_dir(path)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
        .count()
}
fn bind(mut saved: Snapshot, area: &Definition) -> Snapshot {
    // A private visited-record fixture; actual owned terrain is not loaded.
    saved.zone = area.binding().scene;
    saved.area_identity = area.identity();
    saved.area_combat = world_core::area_combat::Population::new(area);
    saved.area_motion =
        world_core::area_motion::Motion::from_population(area, &saved.area_combat, None);
    saved.area_objective = Default::default();
    saved.area_loot = Default::default();
    saved.area_shop = Default::default();
    saved.battle_group = Default::default();
    saved.battle_magic = Default::default();
    saved.practice = None;
    saved.position = area.spawn().unwrap().to_array();
    saved.motion = Default::default();
    saved.steal_claims = if saved.steal.enabled() {
        world_core::steal::Claims::new(area)
    } else {
        Default::default()
    };
    saved.validate().unwrap();
    saved
}
fn adopt(host: &mut Host) -> Result<bool, String> {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command: Command::PuppetmasterTrialTravel(Action::AdoptRuntime),
        }
        .encode()
        .unwrap(),
    )
}
fn load(path: &Path, areas: Vec<Definition>) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(path);
    let graph = Graph {
        populations: areas,
        ..Default::default()
    };
    let mut host = Host::with_connections(
        station_world_source()
            .with_puppetmaster_trial_runtime_content(true)
            .unwrap(),
        entry.gate(),
        SaveStore::new(path, instance::RETURN_SCENE),
        Arc::new(graph),
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}

#[test]
fn puppetmaster_selected_travel_actual194_adoption_all_visited_backup_cas_and_outside_continue_owned_base(
) {
    let Some(base_path) = std::env::var_os("FFXI_PUPPETMASTER_TRIAL_BASE") else {
        eprintln!("SKIP owned-base194 adoption: set FFXI_PUPPETMASTER_TRIAL_BASE to the exact retained original Horlais .area; no fresh owned-base proof in this run");
        return;
    };
    let mut base_bytes = Vec::new();
    File::open(&base_path)
        .unwrap()
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut base_bytes)
        .unwrap();
    assert!(
        base_bytes.len() <= 8 * 1024 * 1024,
        "bounded explicit owned area input"
    );
    let base = Definition::decode(&base_bytes).unwrap();
    instance::validate_base(&base).unwrap();
    assert_eq!(base.identity(), instance::BASE_POPULATION);
    let station = station_world_source()
        .state()
        .area
        .as_ref()
        .unwrap()
        .as_ref()
        .clone();
    let keep = source_world()
        .state()
        .area
        .as_ref()
        .unwrap()
        .as_ref()
        .clone();
    let areas = vec![station.clone(), keep.clone(), base.clone()];
    let path = std::env::temp_dir().join(format!(
        "ffxi-pup-adopt-owned-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let mut entry = CharacterEntry::load(&path);
    entry.create("PupAdoptOwned".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    // Historical Horlais precedes the AF/source proof. Eligibility earned later
    // is explicitly seeded only at the active Endracion checkpoint.
    let old = bind(old134(), &base);
    let first = Journal::new(&profile, old.clone()).unwrap();
    let old_station = first
        .arrive(old.clone(), bind(old.clone(), &station))
        .unwrap();
    let first = first.travel(old.clone(), old_station.clone()).unwrap();
    let qualified = first.checkpoint(ready135()).unwrap();
    let at_keep = qualified
        .arrive(qualified.active(), bind(qualified.active(), &keep))
        .unwrap();
    let away = qualified
        .travel(qualified.active(), at_keep.clone())
        .unwrap();
    let returned = away
        .arrive(
            at_keep.clone(),
            away.visited_worlds()
                .find(|s| s.zone == instance::RETURN_SCENE)
                .unwrap(),
        )
        .unwrap();
    let original = away
        .travel(at_keep.clone(), returned)
        .unwrap()
        .first_commit();
    assert_eq!(original.world_count(), 3);
    let before_worlds = original.visited_worlds().collect::<Vec<_>>();
    assert_eq!(
        before_worlds
            .iter()
            .filter(|s| s.puppetmaster_witness.adopted())
            .count(),
        2
    );
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &original).unwrap();
    let original_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&original_bytes[8..12], &119u32.to_le_bytes());
    // Two refusals reach actual194 with otherwise sufficient current authority
    // capability. Metadata audit must finish before any live/disk mutation.
    let missing = vec![station.clone(), keep.clone()];
    let mut changed_binding = base.binding();
    changed_binding.area_source ^= 1;
    let changed = Definition::new_with_spawn(
        changed_binding,
        base.actors().to_vec(),
        base.spawn().unwrap(),
    )
    .unwrap();
    for bad in [missing, vec![station.clone(), keep.clone(), changed]] {
        let (bad_entry, mut host) = load(&path, bad);
        let before = host.checkpoint();
        assert!(adopt(&mut host).is_err());
        assert_eq!(host.checkpoint(), before.clone());
        assert_eq!(fs::read(store.path()).unwrap(), original_bytes);
        assert_eq!(backup_count(&path), 0);
        drop(host);
        drop(bad_entry);
    }
    let (entry, mut host) = load(&path, areas.clone());
    let before = host.checkpoint();
    assert!(adopt(&mut host).unwrap());
    assert!(host.state().puppetmaster_instance.adopted());
    assert!(host.state().puppetmaster_trial_runtime.adopted());
    let mut expected = before.clone();
    expected.puppetmaster_instance.adopt();
    expected.puppetmaster_trial_runtime.adopt();
    assert_eq!(
        host.checkpoint(),
        expected.clone(),
        "actual194 may only adopt the two explicitly versioned policies"
    );
    let adopted = store.load().unwrap().unwrap();
    assert_eq!(adopted.revision(), original.revision() + 1);
    let adopted_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&adopted_bytes[8..12], &121u32.to_le_bytes());
    let after_worlds = adopted.visited_worlds().collect::<Vec<_>>();
    for (before, after) in before_worlds.iter().zip(&after_worlds) {
        let mut expected = before.clone();
        if before.puppetmaster_witness.adopted() {
            expected.puppetmaster_instance.adopt();
            expected.puppetmaster_trial_runtime.adopt();
            assert_eq!(&after.encode()[8..12], &137u32.to_le_bytes());
        }
        assert_eq!(
            *after,
            expected.clone(),
            "adoption preserves all previous identities, resources and earned records"
        );
    }
    let old_horlais = after_worlds
        .iter()
        .find(|s| s.zone == instance::SCENE)
        .unwrap();
    assert_eq!(
        old_horlais.encode(),
        old.encode(),
        "unqualified historical Horlais remains byte-exact and unadopted"
    );
    assert_eq!(backup_count(&path), 1);
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        original.revision(),
        save::fingerprint(&original_bytes)
    ));
    assert_eq!(fs::read(backup).unwrap(), original_bytes);
    assert!(!adopt(&mut host).unwrap());
    assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
    assert_eq!(backup_count(&path), 1);
    let stale = original
        .adopt_puppetmaster_trial_runtime_from(original.active(), &areas)
        .unwrap()
        .unwrap();
    assert!(store.commit(Some(original.revision()), &stale).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
    assert_eq!(backup_count(&path), 1);
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&path);
    let legacy = SaveStore::new(&path, instance::RETURN_SCENE);
    let mut missing_capability = Host::new(station_world_source(), entry.gate(), legacy.clone());
    assert!(missing_capability.continue_character(&mut entry).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
    drop(missing_capability);
    let mut continued = Host::new(
        station_world_source()
            .with_puppetmaster_trial_runtime_content(true)
            .unwrap(),
        entry.gate(),
        legacy,
    );
    continued.continue_character(&mut entry).unwrap();
    assert_eq!(continued.checkpoint(), expected.clone());
    assert_eq!(continued.state().inventory, before.inventory);
    assert_eq!(continued.state().career, before.career);
    assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
    assert_eq!(backup_count(&path), 1);
    fs::remove_dir_all(path).unwrap();
}
