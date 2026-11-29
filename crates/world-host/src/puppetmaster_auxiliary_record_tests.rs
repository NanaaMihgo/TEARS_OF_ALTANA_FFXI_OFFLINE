//! PWA139/123 persistence and actual196/WS evidence. Eligibility, training and
//! initial resources are labelled analytical fixtures; travel uses the trusted
//! arrival adapter. No native road walk or human-earned acquisition is claimed.
use super::puppetmaster_damage_record_tests::{
    at_level, capture, old132, rehash, send, step, temporary,
};
use super::puppetmaster_stringing_record_tests::eligible137;
use super::puppetmaster_trial_source_record_tests::{initial, old134, station_world_source};
use crate::{
    identity::{CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_AUXILIARY_SIZE, PUPPETMASTER_STRINGING_SIZE},
    Host,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::{ChangeContext, Job},
    melee_skills::Skill,
    pets::Target,
    puppetmaster_auxiliary as pwa,
    puppetmaster_feedback::WsToken,
    puppetmaster_feedback_catalog as catalog,
    weapon_skills::Id,
};
const PRIEST: u32 = 0x0109719f;

fn root(label: &str) -> PathBuf {
    temporary(&format!(
        "aux-r4-{label}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
fn station() -> Authority {
    station_world_source()
        .with_puppetmaster_trial_runtime_content(true)
        .unwrap()
        .with_puppetmaster_auxiliary_content(true)
        .unwrap()
        .with_weapon_skill_content(true)
        .unwrap()
}
fn job_station() -> Authority {
    // Checked campaign job-station coordinates on a bounded analytical floor;
    // no native town geometry or walk from Endracion is claimed here.
    let scene = world_core::campaign::SOUTHERN_SAN_DORIA;
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            world_core::campaign::INITIAL_HOME.into(),
        )
        .unwrap(),
    );
    Authority::new_area(
        world_core::collision::CollisionWorld::new([
            [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
            [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
        ]),
        glam::Vec2::new(-110., -49.),
        scene,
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
    .with_puppetmaster_auxiliary_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
}
fn field() -> Authority {
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|a| a.area == 151)
        .unwrap()
        .scene;
    // Native actor/stat reference in a bounded analytical population/floor.
    let enemy = world_core::enemies::builtin()
        .unwrap()
        .actor(PRIEST)
        .unwrap();
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 151,
                entity_slot: 6871,
                entity_source: 31,
                area_source: 41,
            },
            vec![Actor {
                id: PRIEST,
                source_row: PRIEST & 0xfff,
                name: enemy.key.clone(),
                home: glam::Vec3::new(1.7, 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(
        world_core::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        glam::Vec2::ZERO,
        scene,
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
    .with_puppetmaster_auxiliary_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
}
fn restore(mut host: Authority, saved: Snapshot) -> Authority {
    let area = host.state().area.as_ref().unwrap().clone();
    let mut cp = crate::checkpoint(&(saved.clone()));
    if cp.area_identity != area.identity() {
        cp.area_identity = area.identity();
        cp.area_combat = world_core::area_combat::Population::new(&area);
        cp.area_motion =
            world_core::area_motion::Motion::from_population(&area, &cp.area_combat, None);
        cp.steal_claims = if cp.steal.enabled() {
            world_core::steal::Claims::new(&area)
        } else {
            Default::default()
        };
        cp.practice = None;
        cp.position = area.spawn().unwrap();
    }
    host.restore(cp.clone()).unwrap();
    host
}
fn backups(path: &Path) -> usize {
    fs::read_dir(path)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
        .count()
}
fn adopt(host: &mut Host) -> Result<bool, String> {
    let bytes = Request {
        sequence: host.next_sequence(),
        command: Command::AdoptPuppetmasterAuxiliary,
    }
    .encode()
    .unwrap();
    assert_eq!(bytes.len(), 32);
    assert_eq!(&bytes[20..32], &[0; 12]);
    assert_eq!(bytes[9], 196);
    host.receive(&bytes)
}
fn load(path: &Path, areas: Vec<Definition>) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(path);
    let graph = crate::connections::puppetmaster_auxiliary_test_graph(areas);
    let mut host = Host::with_connections(
        station(),
        entry.gate(),
        SaveStore::new(path, world_core::campaign::SOUTHERN_SAN_DORIA),
        Arc::new(graph),
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}

fn club_fixture() -> (Snapshot, Item) {
    let mut saved = eligible137();
    assert!(!saved.puppetmaster_stringing.used());
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    // Explicit trained support eligibility fixture. Use actual career earning
    // and roster restoration; the gated main PUP is not newly admitted here.
    let mut trainer = saved.career;
    assert!(trainer.change_main(Job::WhiteMage, context, rules).unwrap());
    trainer
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(37)
                .unwrap(),
            rules,
        )
        .unwrap();
    // Keep the trained frozen-WHM EXP as well as the separate PUP roster EXP.
    // The established fixture helper restores the already-earned gated main;
    // this is analytical eligibility, not a new PUP job-admission operation.
    saved.career = trainer;
    saved = at_level(saved.clone(), 75, true);
    if !saved.career.support().ready() {
        if !saved.career.support().used() {
            assert!(saved.career.accept_elder_memories().unwrap());
        }
        while let Some(item) = saved.career.support().requested() {
            if saved.inventory.count(item) == 0 {
                assert!(saved.inventory.add(item, 1));
            }
            assert_eq!(
                {
                    let portable_data = saved.data_mut();
                    portable_data
                        .career
                        .trade_elder_memories(&mut portable_data.inventory)
                },
                Some(item)
            );
        }
        assert!(saved.career.observe_support_zone());
    }
    if saved.career.support().selected() != Some(Job::WhiteMage) {
        assert!(saved
            .career
            .select_support(Some(Job::WhiteMage), context)
            .unwrap());
    }
    assert_eq!(
        saved.career.support_level_for_selected(rules).unwrap(),
        Some((Job::WhiteMage, 37))
    );
    {
        let portable_data = saved.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = saved.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_extension(portable_data.career, true)
    }
    .unwrap();
    for _ in 0..32768 {
        if {
            let saved = saved.data_mut();
            saved.tactical.skills.effective(saved.career, Skill::Club)
        } >= 100
        {
            break;
        }
        {
            let portable_data = saved.data_mut();
            portable_data
                .tactical
                .skills
                .train(portable_data.career, Skill::Club, 75)
        };
    }
    assert!(
        {
            let saved = saved.data_mut();
            saved.tactical.skills.effective(saved.career, Skill::Club)
        } >= 100
    );
    {
        let portable_data = saved.data_mut();
        portable_data.weapon_skills.adopt(
            portable_data.career,
            portable_data.party_battle.physical,
            portable_data.tactical.skills,
            true,
        )
    }
    .unwrap();
    let club = world_core::equipment::all_weapons()
        .find(|w| {
            let mut bag = saved.inventory;
            bag.weapon = Some(w.item);
            world_core::melee_skills::weapon(bag) == Skill::Club
                && world_core::equipment::allowed(saved.career, w.item)
        })
        .unwrap()
        .item;
    if saved.inventory.count(club) == 0 {
        assert!(saved.inventory.add(club, 1));
    }
    assert!(saved.puppetmaster_auxiliary.adopt());
    let caps = saved.resource_caps();
    assert!(caps.mp > 50);
    saved.magic.mana = 1;
    saved.health.hp = caps.hp - 19;
    saved.validate().unwrap();
    (saved.clone(), club)
}

fn fund_tp_after_actual_equip(host: &mut Authority) {
    // Actual weapon equip correctly clears TP. Seed finite external TP only
    // afterward, through the existing producer and trusted checkpoint restore.
    // This is eligibility setup, not a claim of ordinary TP farming.
    assert_eq!(host.state().tactical.amount(), 0);
    let mut checkpoint = host.checkpoint();
    while checkpoint.tactical.amount() < 1500 {
        checkpoint.tactical.normal_impact(true, 1, 480);
    }
    host.restore(checkpoint.clone()).unwrap();
}

#[test]
fn puppetmaster_auxiliary_save139_exact138_prefix_zero_absence_and_strict_codec() {
    let mut old = eligible137();
    assert!(old.puppetmaster_stringing.adopt());
    let before = old.encode();
    assert_eq!(&before[8..12], &138u32.to_le_bytes());
    let mut saved = old.clone();
    assert!(saved.puppetmaster_auxiliary.adopt());
    assert!(saved.puppetmaster_auxiliary.commit_use());
    let bytes = saved.encode();
    assert_eq!(&bytes[8..12], &139u32.to_le_bytes());
    assert_eq!(bytes.len(), PUPPETMASTER_AUXILIARY_SIZE);
    assert_eq!(
        &bytes[12..PUPPETMASTER_STRINGING_SIZE - 8],
        &before[12..before.len() - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    assert!(std::panic::catch_unwind(|| saved.encode_extended(138)).is_err());
    let mut empty = before[..before.len() - 8].to_vec();
    empty.extend([0; pwa::RECORD_SIZE]);
    empty.extend([0; 8]);
    empty[8..12].copy_from_slice(&139u32.to_le_bytes());
    rehash(&mut empty);
    assert_eq!(Snapshot::decode(&empty).unwrap(), old.clone());
    assert_eq!(Snapshot::decode(&empty).unwrap().encode(), before);
    let at = PUPPETMASTER_STRINGING_SIZE - 8;
    for offset in [0, 4, 8, 16, 17, 20, 63] {
        let mut bad = bytes.clone();
        bad[at + offset] ^= 0x40;
        rehash(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "PWA offset {offset}");
    }
    let mut invalid_timer = bytes.clone();
    invalid_timer[at + 18..at + 20].copy_from_slice(&61u16.to_le_bytes());
    rehash(&mut invalid_timer);
    assert!(Snapshot::decode(&invalid_timer).is_err());
    let mut tail = bytes;
    tail.push(0);
    assert!(Snapshot::decode(&tail).is_err());
    let mut independent = initial(old134(), false);
    let old134_bytes = independent.encode();
    assert!(independent.puppetmaster_auxiliary.adopt());
    assert!(!independent.puppetmaster_stringing.used());
    assert_eq!(&independent.encode()[8..12], &139u32.to_le_bytes());
    assert!(!Snapshot::decode(&independent.encode())
        .unwrap()
        .puppetmaster_stringing
        .used());
    independent.puppetmaster_auxiliary = Default::default();
    assert_eq!(independent.encode(), old134_bytes);
}

#[test]
fn puppetmaster_auxiliary_actual196_all_visited_backup_cas_no_grants_or_psr_dependency() {
    let path = root("adoption");
    let mut entry = CharacterEntry::load(&path);
    entry.create("AuxVisits".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let mut old = old132();
    old.puppetmaster_damage.adopt();
    old.zone = 42;
    let old_host = super::beastmaster_record_tests::source_authority(old.clone(), true);
    old = capture(&old_host, old.clone());
    let field_area = old_host.state().area.as_ref().unwrap().as_ref().clone();
    let station_area = station().state().area.as_ref().unwrap().as_ref().clone();
    let active = initial(old134(), false);
    assert_ne!(active.career.main(), Some(Job::Puppetmaster));
    let first = Journal::new(&profile, old.clone()).unwrap();
    let arrival = first.arrive(old.clone(), active.clone()).unwrap();
    let first = first.travel(old.clone(), arrival).unwrap();
    let original = first.checkpoint(active.clone()).unwrap().first_commit();
    let history = original.visited_worlds().collect::<Vec<_>>();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &original).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    // An explicit empty123 can carry complete139 records without adopting PWA
    // or PSR. Each inner record canonicalizes back to its exact old format.
    let mut empty123 = bytes[..48].to_vec();
    empty123[8..12].copy_from_slice(&123u32.to_le_bytes());
    for before in &history {
        empty123.extend(before.encode_extended(139));
    }
    empty123.extend(b"PIS1");
    empty123.extend(1u32.to_le_bytes());
    empty123.extend([0; 8]);
    empty123.extend([0; 8]);
    rehash(&mut empty123);
    fs::write(store.path(), &empty123).unwrap();
    let empty = store.load().unwrap().unwrap();
    assert_eq!(empty.active(), active.clone());
    for (before, after) in history.iter().zip(empty.visited_worlds()) {
        assert_eq!(before.encode(), after.encode());
        assert!(!after.puppetmaster_auxiliary.used());
        assert!(!after.puppetmaster_stringing.used());
    }
    fs::write(store.path(), &bytes).unwrap();
    let mut changed_binding = field_area.binding();
    changed_binding.area_source ^= 1;
    let changed = Definition::new_with_spawn(
        changed_binding,
        field_area.actors().to_vec(),
        field_area.spawn().unwrap(),
    )
    .unwrap();
    for areas in [
        vec![station_area.clone()],
        vec![station_area.clone(), changed],
        vec![station_area.clone(), field_area.clone(), field_area.clone()],
    ] {
        let (_entry, mut host) = load(&path, areas);
        let before = Box::new(host.checkpoint());
        assert!(adopt(&mut host).is_err());
        assert!(host.checkpoint() == *before);
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(backups(&path), 0);
    }
    let areas = vec![station_area, field_area];
    let (_entry, mut stale) = load(&path, areas.clone());
    let before = Box::new(stale.checkpoint());
    let competing = original.checkpoint(active.clone()).unwrap();
    store.commit(Some(original.revision()), &competing).unwrap();
    let latest = fs::read(store.path()).unwrap();
    assert!(adopt(&mut stale).is_err());
    assert!(stale.checkpoint() == *before);
    assert_eq!(fs::read(store.path()).unwrap(), latest);
    assert_eq!(backups(&path), 0);
    let (_entry, mut host) = load(&path, areas.clone());
    let mut expected = Box::new(host.checkpoint());
    expected.puppetmaster_auxiliary.adopt();
    assert!(adopt(&mut host).unwrap());
    assert!(host.checkpoint() == *expected);
    let upgraded = store.load().unwrap().unwrap();
    let upgraded_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&upgraded_bytes[8..12], &123u32.to_le_bytes());
    let trailer = 48 + 2 * PUPPETMASTER_AUXILIARY_SIZE;
    assert_eq!(&upgraded_bytes[trailer..trailer + 4], b"PIS1");
    assert_eq!(&upgraded_bytes[trailer + 8..trailer + 16], &[0; 8]);
    for offset in [0, 4, 8, 12] {
        let mut bad = upgraded_bytes.clone();
        bad[trailer + offset] ^= 0x40;
        rehash(&mut bad);
        fs::write(store.path(), bad).unwrap();
        assert!(store.load().is_err(), "journal123 trailer {offset}");
    }
    fs::write(store.path(), &upgraded_bytes).unwrap();
    for (before, after) in history.into_iter().zip(upgraded.visited_worlds()) {
        let mut expected = before.clone();
        if expected.puppetmaster_toolkit.adopted() && expected.puppetmaster_rewards.starter_earned()
        {
            expected.puppetmaster_auxiliary.adopt();
        }
        assert_eq!(after, expected.clone());
        assert!(!after.puppetmaster_stringing.used());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        competing.revision(),
        save::fingerprint(&latest)
    ));
    assert_eq!(fs::read(backup).unwrap(), latest);
    assert_eq!(backups(&path), 1);
    assert!(!adopt(&mut host).unwrap());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    let (_entry, cold) = load(&path, areas);
    assert!(cold.checkpoint() == host.checkpoint());
    let mut absent_entry = CharacterEntry::load(&path);
    let mut absent = Host::new(
        station_world_source()
            .with_puppetmaster_trial_runtime_content(true)
            .unwrap(),
        absent_entry.gate(),
        SaveStore::new(&path, active.zone),
    );
    assert!(absent.continue_character(&mut absent_entry).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), upgraded_bytes);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_auxiliary_actual_starlight_without_round_two_continues_pause_live_and_travel() {
    let path = root("self-mp");
    let (saved, club) = club_fixture();
    let mut host = restore(station(), saved.clone());
    assert!(send(&mut host, Command::EquipWeapon(Some(club))));
    fund_tp_after_actual_equip(&mut host);
    let mp = host.state().magic.mana;
    let tp = host.state().tactical.amount();
    assert_eq!(host.state().weapon_skill_blocker(Id::PupStarlight), None);
    assert!(send(&mut host, Command::UseWeaponSkill(Id::PupStarlight)));
    assert!(host.state().practice.is_none());
    assert!(!host.state().battle_group.active());
    assert!(host.state().magic.mana > mp);
    assert!(tp >= 1000);
    assert_eq!(host.state().tactical.amount(), 0);
    assert_eq!(host.state().puppetmaster_auxiliary.recovery(), 60);
    assert_eq!(
        host.state().weapon_skill_blocker(Id::PupStarlight),
        Some("Weapon skill recovery")
    );
    assert!(host
        .state()
        .puppetmaster_feedback
        .cells
        .iter()
        .all(|c| c.previous != Some(WsToken::Master(Id::PupStarlight))));
    let paid = Box::new(host.checkpoint());
    assert!(!send(&mut host, Command::AdoptPuppetmasterAuxiliary));
    assert!(
        host.checkpoint() == *paid,
        "re-adoption cannot reset recovery"
    );
    assert!(!send(&mut host, Command::UseWeaponSkill(Id::PupStarlight)));
    assert!(host.checkpoint() == *paid);
    assert!(send(&mut host, Command::TogglePause));
    step(&mut host, 120);
    assert!(host.checkpoint() == *paid);
    assert!(send(&mut host, Command::TogglePause));
    step(&mut host, 15);
    let first_saved = capture(&host, saved.clone());
    assert_eq!(first_saved.puppetmaster_auxiliary.recovery(), 45);
    let profile = Profile::new("AuxUtility".into()).unwrap();
    let journal = Journal::new(&profile, first_saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let legacy = SaveStore::new(&path, saved.zone);
    legacy.write(first_saved.clone()).unwrap();
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), first_saved.clone());
    assert_eq!(legacy.read().unwrap(), first_saved.clone());
    let mut resumed = restore(station(), first.active());
    assert!(resumed.checkpoint() == host.checkpoint());
    step(&mut host, 15);
    step(&mut resumed, 15);
    assert!(host.checkpoint() == resumed.checkpoint());
    let second_saved = capture(&host, first_saved.clone());
    assert_eq!(second_saved.puppetmaster_auxiliary.recovery(), 30);
    let candidate = first.checkpoint(second_saved.clone()).unwrap();
    store.commit(Some(first.revision()), &candidate).unwrap();
    legacy.write(second_saved.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), second_saved.clone());
    assert_eq!(legacy.read().unwrap(), second_saved.clone());
    assert_eq!(backups(&path), 0, "recovery decay is not a migration");
    let mut cold = restore(station(), second.active());
    assert!(cold.checkpoint() == host.checkpoint());
    let before = Box::new(cold.checkpoint());
    assert!(!send(&mut cold, Command::UseWeaponSkill(Id::PupStarlight)));
    assert!(cold.checkpoint() == *before);
    let destination = field();
    let scene = destination.state().area.as_ref().unwrap().binding().scene;
    let base = crate::snapshot(
        destination.state(),
        scene,
        crate::saved_camera(&(second_saved.clone())),
    );
    let arrival = second.arrive(second_saved.clone(), base.clone()).unwrap();
    assert_eq!(
        arrival.puppetmaster_auxiliary,
        second_saved.puppetmaster_auxiliary
    );
    assert_eq!(arrival.inventory, second_saved.inventory);
    assert_eq!(arrival.magic, second_saved.magic);
    assert_eq!(arrival.tactical, second_saved.tactical);
    let traveled = second
        .travel(second_saved.clone(), arrival.clone())
        .unwrap();
    store.commit(Some(second.revision()), &traveled).unwrap();
    let mut away = restore(field(), store.load().unwrap().unwrap().active());
    assert_eq!(away.state().puppetmaster_auxiliary.recovery(), 30);
    let money = away.state().wallet;
    let pool = away.state().magic.mana;
    step(&mut away, 29);
    assert_eq!(away.state().puppetmaster_auxiliary.recovery(), 1);
    step(&mut away, 1);
    assert_eq!(away.state().puppetmaster_auxiliary.recovery(), 0);
    assert_eq!(away.state().magic.mana, pool);
    assert_eq!(away.state().wallet, money);
    assert_eq!(away.state().tactical.amount(), 0);
    assert_eq!(backups(&path), 0);
    let mut stripped = arrival;
    stripped.puppetmaster_auxiliary = Default::default();
    assert!(traveled.checkpoint(stripped).is_err());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn puppetmaster_auxiliary_actual_starlight_cap0_still_pays_without_round_or_window() {
    let (mut saved, club) = club_fixture();
    assert!(saved
        .career
        .select_support(
            None,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            }
        )
        .unwrap());
    {
        let saved = saved.data_mut();
        saved.party_battle.reconcile_level(saved.career)
    };
    {
        let saved = saved.data_mut();
        saved
            .tactical
            .abilities
            .reconcile(saved.career, true, saved.party_battle)
    };
    let caps = saved.resource_caps();
    assert_eq!(caps.mp, 0);
    saved.magic.mana = 0;
    saved.health.hp = saved.health.hp.min(caps.hp);
    saved.validate().unwrap();
    let mut host = restore(station(), saved);
    assert!(send(&mut host, Command::EquipWeapon(Some(club))));
    fund_tp_after_actual_equip(&mut host);
    assert!(host.state().tactical.amount() >= 1000);
    let before = Box::new(host.checkpoint());
    assert!(send(&mut host, Command::UseWeaponSkill(Id::PupStarlight)));
    assert_eq!(host.state().magic.mana, 0);
    assert_eq!(host.state().health, before.health);
    assert_eq!(host.state().inventory, before.inventory);
    assert_eq!(host.state().wallet, before.wallet);
    assert_eq!(host.state().tactical.amount(), 0);
    assert_eq!(host.state().puppetmaster_auxiliary.recovery(), 60);
    assert!(host.state().practice.is_none());
    assert_eq!(
        host.state().puppetmaster_feedback,
        before.puppetmaster_feedback
    );
}

#[test]
fn puppetmaster_auxiliary_actual_utility_then_job_change_preserves_recovery_without_refill() {
    let (saved, club) = club_fixture();
    let mut host = restore(job_station(), saved.clone());
    assert!(send(&mut host, Command::EquipWeapon(Some(club))));
    fund_tp_after_actual_equip(&mut host);
    assert!(send(&mut host, Command::UseWeaponSkill(Id::PupStarlight)));
    assert_eq!(host.state().puppetmaster_auxiliary.recovery(), 60);
    let before = Box::new(host.checkpoint());
    assert_eq!(host.state().job_choice_blocker(Job::Warrior), None);
    assert!(send(&mut host, Command::SelectJob(Job::Warrior)));
    assert_eq!(host.state().career.main(), Some(Job::Warrior));
    assert_eq!(
        host.state().puppetmaster_auxiliary,
        before.puppetmaster_auxiliary
    );
    assert_eq!(host.state().tactical.amount(), 0);
    assert!(host.state().magic.mana <= before.magic.mana);
    assert!(host.state().health.hp <= before.health.hp);
    assert_eq!(host.state().wallet, before.wallet);
    assert_eq!(
        host.state().inventory.count(club),
        before.inventory.count(club)
    );
    let after = capture(&host, saved);
    after.validate().unwrap();
    let resumed = restore(job_station(), after.clone());
    assert!(resumed.checkpoint() == host.checkpoint());
}

#[test]
fn puppetmaster_auxiliary_actual_hp_window_requires_policy_and_mp_token_forgery_never_restores() {
    let (mut saved, club) = club_fixture();
    let native = field();
    saved.zone = native.state().area.as_ref().unwrap().binding().scene;
    let mut host = restore(native, saved.clone());
    assert!(send(&mut host, Command::EquipWeapon(Some(club))));
    fund_tp_after_actual_equip(&mut host);
    assert!(send(&mut host, Command::SelectTarget(Some(PRIEST))));
    assert!(send(&mut host, Command::Engage));
    assert!(send(
        &mut host,
        Command::UseWeaponSkill(Id::PupShiningStrike)
    ));
    let legitimate = capture(&host, saved);
    legitimate.validate().unwrap();
    let key = legitimate
        .puppetmaster_feedback
        .key(Target::Enemy(PRIEST))
        .unwrap();
    let cell = legitimate.puppetmaster_feedback.find(key).unwrap();
    assert_eq!(cell.previous, Some(WsToken::Master(Id::PupShiningStrike)));
    assert!(cell.close_remaining > 0);
    let original = Box::new(host.checkpoint());
    let mut unadopted = legitimate.clone();
    unadopted.puppetmaster_auxiliary = Default::default();
    assert!(unadopted.validate().is_err());
    assert!(host
        .restore(crate::checkpoint(&(unadopted.clone())))
        .is_err());
    assert!(host.checkpoint() == *original);
    let mut forged = legitimate.clone();
    let mp_token = WsToken::Master(Id::PupStarlight);
    let cell = forged.puppetmaster_feedback.find_mut(key).unwrap();
    cell.previous = Some(mp_token);
    cell.properties = catalog::properties(mp_token).unwrap();
    forged.puppetmaster_feedback.validate().unwrap();
    assert!(forged.puppetmaster_auxiliary.adopted());
    assert!(forged.validate().is_err());
    assert!(host.restore(crate::checkpoint(&(forged.clone()))).is_err());
    assert!(host.checkpoint() == *original);
    assert!(send(&mut host, Command::EquipWeapon(None)));
    let unequipped = capture(&host, legitimate.clone());
    unequipped.validate().unwrap();
    assert!(unequipped
        .puppetmaster_feedback
        .find(key)
        .is_some_and(|c| c.previous == Some(WsToken::Master(Id::PupShiningStrike))));
    restore(field(), unequipped.clone());
}

#[test]
fn puppetmaster_auxiliary_seeded_recovery_real_selected_entry_and_slot_continue_preserve_timer() {
    use super::puppetmaster_trial_selected_travel_tests as selected;
    use world_core::puppetmaster_trial_travel::Action as Travel;
    let path = root("selected-timer");
    let (old_entry, old_host, _) = selected::seed(&path, false);
    let profile = old_entry.view().profile.as_ref().unwrap().clone();
    let store = Store::new(&path, &profile).unwrap();
    let old = store.load().unwrap().unwrap();
    let mut saved = old.active();
    // Transport precondition only: seed an adopted30-tick remainder through the
    // actual Field API. The separate Starlight test proves real use/payment.
    assert!(saved.puppetmaster_auxiliary.adopt());
    assert!(saved.puppetmaster_auxiliary.commit_use());
    for _ in 0..30 {
        saved.puppetmaster_auxiliary.tick();
    }
    let candidate = old.checkpoint(saved.clone()).unwrap();
    store.commit(Some(old.revision()), &candidate).unwrap();
    drop(old_host);
    drop(old_entry);
    let camera = crate::saved_camera(&(saved.clone()));
    let mut entry = CharacterEntry::load(&path);
    let mut host = Host::new(station(), entry.gate(), SaveStore::new(&path, saved.zone));
    host.continue_character(&mut entry).unwrap();
    for action in [Travel::Invite, Travel::Enter] {
        let bytes = Request {
            sequence: host.next_sequence(),
            command: Command::PuppetmasterTrialTravel(action),
        }
        .encode()
        .unwrap();
        assert!(host.receive(&bytes).unwrap());
    }
    let selection = host.pending_world_selection().unwrap();
    let room = selected::room(true)
        .with_puppetmaster_auxiliary_content(true)
        .unwrap();
    let room_store = SaveStore::new(&path, selection.scene);
    host.service_travel_selected(room, room_store.clone(), camera, selection)
        .unwrap();
    assert_eq!(host.state().puppetmaster_auxiliary.recovery(), 30);
    assert!(host.state().puppetmaster_instance.active());
    let inside = store.load().unwrap().unwrap();
    assert_eq!(inside.active().puppetmaster_auxiliary.recovery(), 30);
    assert_eq!(backups(&path), 1);
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &123u32.to_le_bytes());
    let trailer = 48 + inside.world_count() * PUPPETMASTER_AUXILIARY_SIZE;
    assert_eq!(
        &bytes[trailer + 8..trailer + 12],
        &(PUPPETMASTER_AUXILIARY_SIZE as u32).to_le_bytes()
    );
    assert_eq!(
        &bytes[trailer + 16 + 8..trailer + 16 + 12],
        &139u32.to_le_bytes()
    );
    let expected = Box::new(host.checkpoint());
    let mut resumed_entry = CharacterEntry::load(&path);
    let room = selected::room(true)
        .with_puppetmaster_auxiliary_content(true)
        .unwrap();
    let mut resumed = Host::new(room, resumed_entry.gate(), room_store.clone())
        .with_world_selection(selection)
        .unwrap();
    resumed.continue_character(&mut resumed_entry).unwrap();
    assert!(resumed.checkpoint() == *expected);
    for _ in 0..15 {
        resumed.advance(1. / 60.).unwrap();
    }
    assert_eq!(resumed.state().puppetmaster_auxiliary.recovery(), 15);
    resumed.save(&room_store, camera).unwrap();
    let later = store.load().unwrap().unwrap();
    assert_eq!(later.active().puppetmaster_auxiliary.recovery(), 15);
    let mut stripped = later.active();
    stripped.puppetmaster_auxiliary = Default::default();
    assert!(later.checkpoint(stripped.clone()).is_err());
    let mut final_entry = CharacterEntry::load(&path);
    let room = selected::room(true)
        .with_puppetmaster_auxiliary_content(true)
        .unwrap();
    let mut final_host = Host::new(room, final_entry.gate(), room_store)
        .with_world_selection(selection)
        .unwrap();
    final_host.continue_character(&mut final_entry).unwrap();
    assert!(final_host.checkpoint() == resumed.checkpoint());
    assert_eq!(
        backups(&path),
        1,
        "instance save/Continue never remigrates adoption"
    );
    fs::remove_dir_all(path).unwrap();
}
