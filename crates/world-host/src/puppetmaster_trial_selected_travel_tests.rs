//! Actual checked commands/Host transactions/worker disk recovery after labelled
//! seeded AF/source proof eligibility. Analytical floors and private journal
//! seeding do not establish native routes, earned human play or retail balance.
use super::{
    puppetmaster_trial_instance_record_tests::ready135,
    puppetmaster_trial_runtime_record_tests::area,
    puppetmaster_trial_source_record_tests::station_world_source,
};
use crate::{
    identity::CharacterEntry,
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    transport::{Client, PendingTravel},
    Host,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use world_core::{
    authority::{Authority, Command, Request},
    inventory::Item,
    puppetmaster_trial::{acquisition::Stage, progress::Reason},
    puppetmaster_trial_instance as instance,
    puppetmaster_trial_travel::Action,
    puppetmaster_trial_witness::Action as SourceAction,
    WorldSelection,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn root(label: &str) -> PathBuf {
    loop {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-pup-selected-{label}-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("Cannot create isolated selected-world test directory: {error}"),
        }
    }
}

fn camera() -> Camera {
    Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
pub(super) fn station() -> Authority {
    station_world_source()
        .with_puppetmaster_trial_runtime_content(true)
        .unwrap()
}
pub(super) fn room(supported_entry: bool) -> Authority {
    let area = area();
    let mut triangles = Vec::new();
    if supported_entry {
        // Analytical continuous slope through both exact frozen actor feet.
        let y = |z: f32| 25.250616 + (z - 118.) * (26.666868 - 25.250616) / 17.;
        triangles.push([
            [-180., y(95.), 95.],
            [-130., y(150.), 150.],
            [-130., y(95.), 95.],
        ]);
        triangles.push([
            [-180., y(95.), 95.],
            [-180., y(150.), 150.],
            [-130., y(150.), 150.],
        ]);
    }
    for (x, y, z, r) in if supported_entry {
        vec![(-531., -160.25124, -211., 3.), (-520., -160., -210., 3.)]
    } else {
        // All original actors/spawn supported; actual entry at132 lacks ground.
        vec![
            (-156., 25.250616, 118., 3.),
            (-156., 26.666868, 135., 0.4),
            (-531., -160.25124, -211., 3.),
            (-520., -160., -210., 3.),
        ]
    } {
        triangles.push([[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]]);
        triangles.push([[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]]);
    }
    Authority::new_area(
        world_core::collision::CollisionWorld::new(triangles),
        glam::Vec2::ZERO,
        instance::SCENE,
        area,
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
    .with_puppetmaster_trial_source_content(true)
    .unwrap()
    .with_puppetmaster_trial_runtime_content(true)
    .unwrap()
}
fn command(host: &mut Host, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn travel_action(host: &mut Host, action: Action) -> bool {
    command(host, Command::PuppetmasterTrialTravel(action))
}
fn step(host: &mut Host, ticks: usize) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}
fn home(low_hp: bool) -> Snapshot {
    let mut saved = ready135();
    saved.puppetmaster_instance.adopt();
    saved.puppetmaster_trial_runtime.adopt();
    saved.health.hp = if low_hp { 1 } else { saved.resource_caps().hp };
    saved.validate().unwrap();
    saved
}
fn historical(mut saved: Snapshot) -> Snapshot {
    // Distinct old ordinary visit, deliberately nonrendered fixture metadata.
    saved.zone = instance::SCENE;
    saved.area_identity = instance::BASE_POPULATION;
    saved.area_combat = Default::default();
    saved.area_motion = Default::default();
    saved.area_objective = Default::default();
    saved.area_loot = Default::default();
    saved.area_shop = Default::default();
    saved.battle_group = Default::default();
    saved.battle_magic = Default::default();
    saved.practice = None;
    saved.steal_claims = if saved.steal.enabled() {
        world_core::steal::Claims::for_population(saved.area_identity, saved.area_combat)
    } else {
        Default::default()
    };
    saved.validate().unwrap();
    saved
}
pub(super) fn seed(path: &Path, low_hp: bool) -> (CharacterEntry, Host, Snapshot) {
    seed_record(path, home(low_hp))
}
fn seed_record(path: &Path, saved: Snapshot) -> (CharacterEntry, Host, Snapshot) {
    let old = historical(saved.clone());
    seed_records(path, saved.clone(), old.clone(), station())
}
fn seed_records(
    path: &Path,
    saved: Snapshot,
    old: Snapshot,
    authority: Authority,
) -> (CharacterEntry, Host, Snapshot) {
    let mut entry = CharacterEntry::load(path);
    entry.create("SelectedPup".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let journal = Journal::new(&profile, old.clone()).unwrap();
    let arrival = journal.arrive(old.clone(), saved.clone()).unwrap();
    let journal = journal.travel(old.clone(), arrival).unwrap().first_commit();
    Store::new(path, &profile)
        .unwrap()
        .commit(None, &journal)
        .unwrap();
    SaveStore::new(path, instance::SCENE)
        .write(old.clone())
        .unwrap();
    let mut host = Host::new(authority, entry.gate(), SaveStore::new(path, saved.zone));
    host.continue_character(&mut entry).unwrap();
    (entry, host, old.clone())
}
pub(super) fn enter(host: &mut Host, path: &Path) -> WorldSelection {
    assert!(travel_action(host, Action::Invite));
    assert!(travel_action(host, Action::Enter));
    let selected = host.pending_world_selection().unwrap();
    host.service_travel_selected(
        room(true),
        SaveStore::new(path, instance::SCENE),
        camera(),
        selected,
    )
    .unwrap();
    assert_eq!(host.world_selection(), Some(selected));
    selected
}
pub(super) fn walk(host: &mut Host, target: glam::Vec3, distance: f32) {
    for _ in 0..900 {
        let delta = target - host.state().player.position;
        if delta.length() <= distance {
            command(
                host,
                Command::Input {
                    movement: glam::Vec2::ZERO,
                    yaw: 0.,
                },
            );
            step(host, 1);
            return;
        }
        let yaw = (-delta.x).atan2(-delta.z);
        command(
            host,
            Command::Input {
                // Slight ordinary lateral steering passes a conceding living
                // mentor body rather than trying to walk through its center.
                movement: glam::Vec2::new(0.25, 1.),
                yaw,
            },
        );
        step(host, 1);
        assert!(
            host.state().health.hp > 0,
            "living analytical traversal fixture"
        );
    }
    panic!("actual grounded movement did not reach target{target:?}, current={:?}, phase={:?}, blocked={}, motion={:?}, pet={:?}", host.state().player.position, host.state().puppetmaster_trial.progress.phase(), host.state().player_action_blocked(),host.state().player.motion,host.state().pets.player().position());
}
pub(super) fn engage(host: &mut Host) {
    let mentor = host
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(instance::MENTOR_ACTOR)
        .unwrap()
        .home;
    walk(host, mentor, 7.);
    assert!(command(
        host,
        Command::SelectTarget(Some(instance::MENTOR_ACTOR))
    ));
    assert!(command(host, Command::Engage));
    assert!(command(host, Command::Disengage));
}
fn wait_pending(host: &mut Host) {
    for _ in 0..600 {
        if host.state().puppetmaster_trial.boss.pet_pending().is_some() {
            return;
        }
        step(host, 1);
        assert!(host.state().health.hp > 0);
    }
    panic!("actual PET channel not admitted");
}
fn selected_client(path: &Path, selection: WorldSelection) -> Client {
    Client::shared_with_campaign_admitted_selected(
        room(true),
        path.to_path_buf(),
        SaveStore::new(path, instance::SCENE),
        Arc::new(crate::connections::Graph::default()),
        false,
        Some(world_core::campaign::Campaign::SanDoria),
        None,
        None,
        selection,
    )
    .unwrap()
}
fn wait(client: &mut Client, pending: &mut PendingTravel) -> Camera {
    // re881: a harness bound only; the pending reply settles by itself
    // ("outcome unknown") at the host's 30 s storage deadline.
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(result) = pending.poll(client) {
            return result.unwrap();
        }
        assert!(Instant::now() < end, "selected transaction did not finish");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn puppetmaster_selected_travel_steal_claims_use_fresh_instance_despite_ordinary_archive() {
    let path = root("steal-instance");
    let mut starting = home(false);
    // Labelled prior earned Steal adoption. The consumer under test below is
    // actual checked selected travel, not Steal acquisition or a native road.
    assert!({
        let portable_data = starting.data_mut();
        portable_data
            .steal
            .adopt(portable_data.career, portable_data.royal_mission.enabled())
    }
    .unwrap());
    starting.steal_claims =
        world_core::steal::Claims::for_population(starting.area_identity, starting.area_combat);
    starting.validate().unwrap();
    let old = historical(starting.clone());
    let (entry, mut host, old) = seed_records(
        &path,
        starting.clone(),
        old.clone(),
        station().with_steal_content(true).unwrap(),
    );
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let journal_store = Store::new(&path, &profile).unwrap();
    let ordinary_store = SaveStore::new(&path, instance::SCENE);
    let ordinary_bytes = fs::read(&ordinary_store.path).unwrap();
    assert!(travel_action(&mut host, Action::Invite));
    assert!(travel_action(&mut host, Action::Enter));
    let selection = host.pending_world_selection().unwrap();
    host.service_travel_selected(
        room(true).with_steal_content(true).unwrap(),
        ordinary_store.clone(),
        camera(),
        selection,
    )
    .unwrap();
    let expected = world_core::steal::Claims::for_population(
        host.state().area.as_ref().unwrap().identity(),
        host.state().area_combat,
    );
    assert_eq!(
        host.state().area.as_ref().unwrap().identity(),
        instance::derived_population()
    );
    assert!(host.state().steal.enabled());
    assert_eq!(host.state().steal_claims, expected);
    assert_ne!(host.state().steal_claims, old.steal_claims);
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    let saved = journal_store.load().unwrap().unwrap();
    assert_eq!(saved.world_count(), 2);
    assert_eq!(saved.active_instance().unwrap().steal_claims, expected);
    assert_eq!(
        saved
            .visited_worlds()
            .find(|s| s.zone == instance::SCENE)
            .unwrap()
            .encode(),
        old.encode()
    );
    host.save(&ordinary_store, camera()).unwrap();
    let paid = host.checkpoint();
    drop(host);
    drop(entry);

    let mut entry = CharacterEntry::load(&path);
    let mut host = Host::new(
        room(true).with_steal_content(true).unwrap(),
        entry.gate(),
        ordinary_store.clone(),
    )
    .with_world_selection(selection)
    .unwrap();
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.checkpoint(), paid.clone());
    assert_eq!(host.state().steal_claims, expected);
    let circle = host
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(instance::CIRCLE_ACTORS[0])
        .unwrap()
        .home;
    walk(&mut host, circle, 2.2);
    assert!(travel_action(&mut host, Action::Exit));
    let returning = host.pending_world_selection().unwrap();
    host.service_travel_selected(
        station().with_steal_content(true).unwrap(),
        SaveStore::new(&path, instance::RETURN_SCENE),
        camera(),
        returning,
    )
    .unwrap();
    assert!(!host.state().puppetmaster_instance.active());
    assert_eq!(host.state().steal_claims, starting.steal_claims);
    let saved = journal_store.load().unwrap().unwrap();
    assert!(saved.active_instance().is_none());
    assert_eq!(
        saved
            .visited_worlds()
            .find(|s| s.zone == instance::SCENE)
            .unwrap()
            .encode(),
        old.encode()
    );
    assert_eq!(fs::read(&ordinary_store.path).unwrap(), ordinary_bytes);
    drop(host);
    drop(entry);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_selected_travel_ordinary_revisit_keeps_a_previously_spent_steal_claim() {
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        area_combat::Population,
        area_motion::Motion,
        steal::Claims,
    };
    let mut source = home(false);
    assert!({
        let portable_data = source.data_mut();
        portable_data
            .steal
            .adopt(portable_data.career, portable_data.royal_mission.enabled())
    }
    .unwrap());
    source.steal_claims = Claims::for_population(source.area_identity, source.area_combat);
    source.validate().unwrap();
    let mut old = historical(source.clone());
    // A distinct synthetic ordinary population with a prior spent claim; this
    // pure Journal case asserts revisit semantics without claiming owned data.
    let actor = instance::TEMPLATE_ACTOR;
    let area = Definition::new(
        Binding {
            scene: old.zone,
            area_ordinal: instance::AREA,
            entity_slot: 6859,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: actor,
            source_row: 25,
            name: "Private ordinary claim".into(),
            role: Role::Hostile,
            home: glam::Vec3::new(8., 0., 0.),
            radius: 0.3,
            height: 1.8,
        }],
    )
    .unwrap();
    old.area_identity = area.identity();
    old.area_combat = Population::new(&area);
    old.area_motion = Motion::from_population(&area, &old.area_combat, None);
    old.steal_claims = Claims::new(&area);
    assert!(old.steal_claims.mark(actor));
    old.validate().unwrap();
    let profile = crate::identity::Profile::new("OrdinaryClaim".into()).unwrap();
    let journal = Journal::new(&profile, old.clone()).unwrap();
    let path = root("ordinary-spent-claim");
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let arrival = journal.arrive(old.clone(), source.clone()).unwrap();
    let away = journal.travel(old.clone(), arrival.clone()).unwrap();
    store.commit(Some(journal.revision()), &away).unwrap();
    let mut base = old.clone();
    base.steal_claims = Claims::new(&area);
    assert!(!base.steal_claims.spent(actor));
    let returned = away.arrive(arrival.clone(), base.clone()).unwrap();
    assert_eq!(returned.steal_claims, old.steal_claims);
    assert!(returned.steal_claims.spent(actor));
    let revisited = away.travel(arrival, returned).unwrap();
    store.commit(Some(away.revision()), &revisited).unwrap();
    assert_eq!(revisited.active().steal_claims, old.steal_claims);
    assert_eq!(
        store.load().unwrap().unwrap().active().steal_claims,
        old.steal_claims
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_selected_travel_load_cancel_debit_once_and_keeps_ordinary_horlais() {
    let path = root("entry");
    let (entry, mut host, old) = seed(&path, false);
    let profile = entry.view().profile.as_ref().unwrap();
    let store = Store::new(&path, profile).unwrap();
    let before = fs::read(store.path()).unwrap();
    let legacy = SaveStore::new(&path, instance::SCENE);
    let legacy_bytes = fs::read(&legacy.path).unwrap();
    assert!(travel_action(&mut host, Action::Invite));
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 1);
    assert!(travel_action(&mut host, Action::Enter));
    let selected = host.pending_world_selection().unwrap();
    let source = host.checkpoint();
    assert!(host
        .service_travel_selected(room(false), legacy.clone(), camera(), selected)
        .is_err());
    assert_eq!(host.checkpoint(), source.clone());
    assert_eq!(host.pending_world_selection(), Some(selected));
    assert_eq!(fs::read(store.path()).unwrap(), before);
    host.cancel_exit();
    assert_eq!(host.pending_world_selection(), None);
    assert!(host
        .service_travel_selected(room(true), legacy.clone(), camera(), selected)
        .is_err());
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 1);
    assert!(travel_action(&mut host, Action::Enter));
    let hp = host.state().health.hp;
    let tp = host.state().tactical.amount();
    host.service_travel_selected(room(true), legacy.clone(), camera(), selected)
        .unwrap();
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    assert!(host.state().health.hp <= hp);
    assert_eq!(host.state().tactical.amount(), tp);
    let committed = fs::read(store.path()).unwrap();
    assert!(host
        .service_travel_selected(room(true), legacy.clone(), camera(), selected)
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), committed);
    let saved = store.load().unwrap().unwrap();
    assert_eq!(saved.active().world_selection().unwrap(), selected);
    assert_eq!(
        saved
            .visited_worlds()
            .find(|s| s.zone == instance::SCENE)
            .unwrap()
            .encode(),
        old.encode()
    );
    assert_eq!(fs::read(&legacy.path).unwrap(), legacy_bytes);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_selected_travel_real_paid_worker_continue_withdraw_return_and_fresh_retry() {
    let path = root("continue");
    let (entry, mut host, _) = seed(&path, false);
    let selected = enter(&mut host, &path);
    engage(&mut host);
    wait_pending(&mut host);
    let arena_store = SaveStore::new(&path, instance::SCENE);
    host.save(&arena_store, camera()).unwrap();
    let paid = host.saved_record(&arena_store).unwrap();
    let remaining = paid.pets.hostile().pending().unwrap().remaining;
    let generation = paid.pets.hostile().generation();
    let mp = paid.pets.hostile().mp();
    drop(host);
    drop(entry);
    let mut wrong = selected_client(
        &path,
        WorldSelection::puppetmaster(world_core::puppetmaster_trial::progress::Attempt {
            number: 2,
            ..paid.puppetmaster_instance.binding().unwrap().attempt
        })
        .unwrap(),
    );
    assert!(wrong.continue_saved().is_err());
    drop(wrong);
    let mut client = selected_client(&path, selected);
    client.continue_saved().unwrap();
    assert_eq!(client.snapshot().world_selection, Some(selected));
    assert_eq!(client.saved_record(&arena_store).unwrap(), paid);
    for _ in 0..remaining {
        client.step(glam::Vec2::ZERO, 0., 1. / 60.).unwrap();
    }
    assert!(client
        .state()
        .unwrap()
        .puppetmaster_trial_effects
        .spikes(generation)
        .is_some());
    assert!(client.state().unwrap().pets.hostile().mp() <= mp);
    client.save(&arena_store, camera()).unwrap();
    let impacted = client.saved_record(&arena_store).unwrap();
    drop(client);
    let mut client = selected_client(&path, selected);
    client.continue_saved().unwrap();
    assert_eq!(client.saved_record(&arena_store).unwrap(), impacted);
    assert!(
        !client
            .command(Command::PuppetmasterTrialTravel(Action::Exit))
            .unwrap(),
        "living return needs the actual circle"
    );
    // Actual movement to retained circle on the analytical floor.
    for _ in 0..900 {
        let state = client.state().unwrap();
        let circle = state
            .area
            .as_ref()
            .unwrap()
            .actor(instance::CIRCLE_ACTORS[0])
            .unwrap()
            .home;
        let delta = circle - state.player.position;
        if delta.length() <= 2.2 {
            client
                .command(Command::Input {
                    movement: glam::Vec2::ZERO,
                    yaw: 0.,
                })
                .unwrap();
            client.step(glam::Vec2::ZERO, 0., 1. / 60.).unwrap();
            break;
        }
        client
            .step(glam::Vec2::Y, (-delta.x).atan2(-delta.z), 1. / 60.)
            .unwrap();
        assert!(
            client.state().unwrap().health.hp > 0,
            "living return fixture"
        );
    }
    assert!(client
        .command(Command::PuppetmasterTrialTravel(Action::Exit))
        .unwrap());
    assert_eq!(
        client.state().unwrap().puppetmaster_trial.progress.reason(),
        Reason::Withdraw
    );
    let health = client.state().unwrap().health;
    let items = client.state().unwrap().inventory;
    let target = client.snapshot().pending_world_selection.unwrap();
    let source_store = SaveStore::new(&path, instance::RETURN_SCENE);
    let mut pending = client
        .begin_service_travel_selected(station(), source_store.clone(), camera(), target)
        .unwrap();
    wait(&mut client, &mut pending);
    assert_eq!(
        client.snapshot().world_selection,
        Some(WorldSelection::ordinary(instance::RETURN_SCENE))
    );
    assert_eq!(client.state().unwrap().health, health);
    assert_eq!(client.state().unwrap().inventory, items);
    assert!(!client.state().unwrap().puppetmaster_instance.active());
    assert!(client
        .command(Command::PuppetmasterTrialSource(SourceAction::AcceptProof))
        .unwrap());
    assert_eq!(client.state().unwrap().puppetmaster_trial.proof.cycle(), 2);
    assert_eq!(
        client.state().unwrap().puppetmaster_trial.proof.stage(),
        Stage::Accepted
    );
    assert!(!client
        .command(Command::PuppetmasterTrialSource(SourceAction::ClaimProof))
        .unwrap());
    assert!(!client
        .command(Command::PuppetmasterTrialTravel(Action::Invite))
        .unwrap());
    assert_eq!(
        client
            .state()
            .unwrap()
            .inventory
            .count(Item::PuppetmasterTestimony),
        0
    );
    client.save(&source_store, camera()).unwrap();
    drop(client);
    let loaded = Store::new(
        &path,
        CharacterEntry::load(&path).view().profile.as_ref().unwrap(),
    )
    .unwrap()
    .load()
    .unwrap()
    .unwrap();
    assert_eq!(loaded.active().puppetmaster_trial.proof.cycle(), 2);
    assert!(loaded.active_instance().is_none());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_selected_travel_actual_defeat_returns_corpse_without_circle_or_free_revive() {
    let path = root("corpse");
    let (entry, mut host, _) = seed(&path, true);
    let selected = enter(&mut host, &path);
    engage(&mut host);
    for _ in 0..6000 {
        if !host.state().puppetmaster_trial.progress.running() {
            break;
        }
        step(&mut host, 1);
    }
    assert_eq!(host.state().health.hp, 0);
    assert_eq!(
        host.state().puppetmaster_trial.progress.reason(),
        Reason::Defeat
    );
    let old = host.state().inventory;
    assert!(travel_action(&mut host, Action::Exit));
    assert_ne!(host.pending_world_selection(), Some(selected));
    let target = host.pending_world_selection().unwrap();
    host.service_travel_selected(
        station(),
        SaveStore::new(&path, instance::RETURN_SCENE),
        camera(),
        target,
    )
    .unwrap();
    assert_eq!(host.state().health.hp, 0);
    assert_eq!(host.state().inventory, old);
    assert!(!host.state().puppetmaster_instance.active());
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&path);
    let mut again = Host::new(
        station(),
        entry.gate(),
        SaveStore::new(&path, instance::RETURN_SCENE),
    );
    again.continue_character(&mut entry).unwrap();
    assert_eq!(again.state().health.hp, 0);
    assert_eq!(
        again.state().inventory.count(Item::PuppetmasterTestimony),
        0
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_selected_travel_actual_owner_concession_return_report_and_disk_cap() {
    const APPROACH: f32 = 2.0;
    use glam::Vec3Swizzles;
    use world_core::{artifact_chains::Piece, loadout::Slot, puppetmaster::Ability};
    let path = root("actual-win");
    let mut starting = home(false);
    // Labelled eligible predecessor with finite owned ordinary equipment/items.
    // No battle HP, enemy HP, outcome or victory receipt is manufactured below.
    let weapon = Item::decode(16422).unwrap(); // Valid level66 Tigerfangs.
    if starting.inventory.count(weapon) == 0 {
        assert!(starting.inventory.add(weapon, 1));
    }
    assert!({
        let portable_data = starting.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Main, Some(weapon), portable_data.career)
    });
    for piece in [Piece::Head, Piece::Legs] {
        let gear = world_core::puppetmaster_gear::step(piece);
        assert!(starting.puppetmaster_rewards.claimed(piece));
        if starting.inventory.count(gear.item) == 0 {
            assert!(starting.inventory.add(gear.item, 1));
        }
        assert!({
            let portable_data = starting.data_mut();
            portable_data
                .inventory
                .equip_slot(gear.slot, Some(gear.item), portable_data.career)
        });
    }
    for slot in [Slot::Body, Slot::Hands, Slot::Feet] {
        let gear = world_core::progression_armor::catalog()
            .unwrap()
            .iter()
            .filter(|gear| world_core::loadout::allowed(starting.career, slot, gear.item))
            .max_by_key(|gear| gear.defense)
            .unwrap();
        if starting.inventory.count(gear.item) == 0 {
            assert!(starting.inventory.add(gear.item, 1));
        }
        assert!({
            let portable_data = starting.data_mut();
            portable_data
                .inventory
                .equip_slot(slot, Some(gear.item), portable_data.career)
        });
    }
    let initial_salves = 99u16;
    assert!({
        let portable_data = starting.data_mut();
        portable_data.inventory.add(
            Item::TrainingSalve,
            initial_salves.saturating_sub(portable_data.inventory.count(Item::TrainingSalve)),
        )
    });
    starting.validate().unwrap();
    let (entry, mut host, _) = seed_record(&path, starting.clone());
    enter(&mut host, &path);
    assert!(command(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    for _ in 0..300 {
        if host.state().pets.player().placed() {
            break;
        }
        step(&mut host, 1);
    }
    assert!(host.state().pets.player().placed());
    // The fight is close and its chances come from the clock: this start is one
    // that the scripted hero wins.
    step(&mut host, 30);
    engage(&mut host);
    assert!(command(
        &mut host,
        Command::PetOrder(world_core::pets::Command::Attack)
    ));
    for _ in 0..300 {
        let enemy = host
            .state()
            .npcs
            .iter()
            .find(|npc| npc.id == instance::MENTOR_ACTOR)
            .unwrap()
            .position;
        let delta = enemy - host.state().player.position;
        // The hero runs at the original client's 5.0 units/s (stage G2).
        if delta.length() <= APPROACH {
            command(
                &mut host,
                Command::Input {
                    movement: glam::Vec2::ZERO,
                    yaw: 0.,
                },
            );
            step(&mut host, 1);
            break;
        }
        command(
            &mut host,
            Command::Input {
                movement: glam::Vec2::Y,
                yaw: (-delta.x).atan2(-delta.z),
            },
        );
        step(&mut host, 1);
    }
    assert!(
        command(&mut host, Command::SetAutoAttack(true)),
        "ordinary melee admission: {:?}",
        host.state().auto_attack_blocker()
    );
    let _ = command(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Overdrive),
    );
    for _ in 0..36000 {
        if !host.state().puppetmaster_trial.progress.running() {
            break;
        }
        let enemy = host
            .state()
            .npcs
            .iter()
            .find(|npc| npc.id == instance::MENTOR_ACTOR)
            .unwrap()
            .position;
        let delta = enemy - host.state().player.position;
        let heading = host.state().player.heading;
        let faced =
            glam::Vec2::new(heading.sin(), heading.cos()).dot(delta.xz().normalize_or_zero()) > 0.8;
        command(
            &mut host,
            Command::Input {
                // A blow needs its enemy in front: step round to it.
                movement: if delta.length() > APPROACH || !faced {
                    glam::Vec2::Y
                } else {
                    glam::Vec2::ZERO
                },
                yaw: (-delta.x).atan2(-delta.z),
            },
        );
        if host.state().auto_attack.is_none() {
            command(&mut host, Command::SetAutoAttack(true));
        }
        // The owner's hardest move takes half the hero's HP at once.
        if host.state().health.hp < host.state().resource_caps().hp / 4 * 3
            && host.state().inventory.count(Item::TrainingSalve) > 0
        {
            command(&mut host, Command::UseSalve);
        }
        if host.state().tactical.amount() >= 1000 {
            command(
                &mut host,
                Command::UseWeaponSkill(world_core::weapon_skills::Id::RagingFists),
            );
        }
        step(&mut host, 1);
    }
    assert_eq!(
        host.state().puppetmaster_trial.progress.reason(),
        Reason::Victory,
        "actual battle: heroHP={} ownerHP={:?} playerPET={}/{} salves={} elapsed={}",
        host.state().health.hp,
        host.state().practice.map(|r| r.enemy_hp),
        host.state().pets.player().hp(),
        host.state().pets.player().mp(),
        host.state().inventory.count(Item::TrainingSalve),
        host.state().puppetmaster_trial.progress.elapsed()
    );
    assert!(host.state().health.hp > 0);
    assert!(
        host.state().practice.unwrap().enemy_hp
            <= world_core::puppetmaster_trial_runtime::OWNER_HP / 4
    );
    // The fight is cleared from the area a few seconds after its end: the hero
    // can still leave and save then.
    step(&mut host, 600);
    assert!(host.state().practice.is_none());
    let stars = host.state().stars;
    let circle = host
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(instance::CIRCLE_ACTORS[0])
        .unwrap()
        .home;
    walk(&mut host, circle, 2.2);
    assert!(travel_action(&mut host, Action::Exit));
    let target = host.pending_world_selection().unwrap();
    let source_store = SaveStore::new(&path, instance::RETURN_SCENE);
    host.service_travel_selected(station(), source_store.clone(), camera(), target)
        .unwrap();
    // The surviving automaton crosses normally; reporting uses the source's
    // existing quiet/no-active-PET rule, so dismiss it through the real command.
    if host.state().pets.player().present() {
        assert!(command(
            &mut host,
            Command::UsePuppetmasterAbility(Ability::Deactivate)
        ));
    }
    assert!(
        travel_action(&mut host, Action::Report),
        "actual returned report blocker: {:?}",
        host.state()
            .puppetmaster_trial_travel_blocker(Action::Report)
    );
    assert!(host.state().puppetmaster_trial.progress.completed());
    assert_eq!(
        world_core::job_content::rules_for(host.state().career)
            .unwrap()
            .level_cap(),
        75
    );
    assert_eq!(host.state().stars, stars);
    assert!(!travel_action(&mut host, Action::Report));
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    host.save(&source_store, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&path);
    let mut resumed = Host::new(station(), entry.gate(), source_store);
    resumed.continue_character(&mut entry).unwrap();
    assert!(resumed.state().puppetmaster_trial.progress.completed());
    assert_eq!(
        world_core::job_content::rules_for(resumed.state().career)
            .unwrap()
            .level_cap(),
        75
    );
    assert_eq!(resumed.state().stars, stars);
    assert!(!travel_action(&mut resumed, Action::Report));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_selected_travel_preparation_withdraw_and_real_deadline_continue_return() {
    use world_core::puppetmaster_trial::progress::{Phase, DEADLINE};
    for timeout in [false, true] {
        let path = root(if timeout {
            "preparing-timeout"
        } else {
            "preparing-withdraw"
        });
        let (mut entry, mut host, _) = seed(&path, false);
        let selected = enter(&mut host, &path);
        let hp = host.state().health.hp;
        if timeout {
            for _ in 0..DEADLINE {
                if !host.state().puppetmaster_trial.progress.running() {
                    break;
                }
                step(&mut host, 1);
            }
            assert_eq!(host.state().puppetmaster_trial.progress.elapsed(), DEADLINE);
            assert_eq!(
                host.state().puppetmaster_trial.progress.phase(),
                Phase::Lost
            );
            assert_eq!(
                host.state().puppetmaster_trial.progress.reason(),
                Reason::Timeout
            );
            assert!(host.state().practice.is_none());
            assert!(!host.state().pets.hostile().present());
            assert_eq!(host.state().health.hp, hp);
            assert!(command(
                &mut host,
                Command::SelectTarget(Some(instance::MENTOR_ACTOR))
            ));
            assert!(
                !command(&mut host, Command::Engage),
                "a timed-out paid attempt cannot start combat"
            );
            let store = SaveStore::new(&path, instance::SCENE);
            host.save(&store, camera()).unwrap();
            let terminal = host.checkpoint();
            drop(host);
            drop(entry);
            entry = CharacterEntry::load(&path);
            host = Host::new(room(true), entry.gate(), store)
                .with_world_selection(selected)
                .unwrap();
            host.continue_character(&mut entry).unwrap();
            assert_eq!(host.checkpoint(), terminal.clone());
        }
        let circle = host
            .state()
            .area
            .as_ref()
            .unwrap()
            .actor(instance::CIRCLE_ACTORS[0])
            .unwrap()
            .home;
        walk(&mut host, circle, 2.2);
        assert!(travel_action(&mut host, Action::Exit));
        assert_eq!(
            host.state().puppetmaster_trial.progress.reason(),
            if timeout {
                Reason::Timeout
            } else {
                Reason::Withdraw
            }
        );
        assert!(host.state().practice.is_none());
        assert!(!host.state().pets.hostile().present());
        let target = host.pending_world_selection().unwrap();
        host.service_travel_selected(
            station(),
            SaveStore::new(&path, instance::RETURN_SCENE),
            camera(),
            target,
        )
        .unwrap();
        assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
        assert_eq!(host.state().health.hp, hp);
        assert!(!host.state().puppetmaster_instance.active());
        assert!(!travel_action(&mut host, Action::Report));
        fs::remove_dir_all(path).unwrap();
    }
}
