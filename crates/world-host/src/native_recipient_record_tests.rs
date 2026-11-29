//! Native141/125 is a receipt grammar, with the same complete140 payload.
//! Maat trials are actually admitted. SAM's50% source condition is an explicit
//! analytical eligibility fixture; no combat-to-threshold or PUP admission claim.
use super::puppetmaster_damage_record_tests::{rehash, send, step, temporary};
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_GEAR_EFFECTS_SIZE, WAVE_D_SAM_SIZE},
};
use std::{fs, path::PathBuf};
use world_core::{
    authority::{Authority, Command},
    jobs::Job,
    limit_break::stars::{self, world},
    native_recipient_packets::{self as native, Aim},
    pets::Recipient,
};
fn root(label: &str) -> PathBuf {
    temporary(&format!(
        "native-{label}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
fn arena(job: Job, saved: Option<Snapshot>) -> Box<Authority> {
    Box::new(match job {
        Job::Ranger => super::ranger_record_tests::arena_authority(saved),
        Job::Samurai => super::samurai_record_tests::arena_authority(saved),
        _ => panic!("native fixture job"),
    })
}
fn capture(host: &Authority) -> Snapshot {
    crate::snapshot_checkpoint(
        &(host.checkpoint()),
        world::for_job(host.state().career.main().unwrap()).scene,
        save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )
}
fn remaining(host: &Authority, aim: Aim) -> u16 {
    match aim {
        Aim::Ranged { .. } => host.state().maat.ranger_aim().unwrap().1,
        Aim::Samurai { .. } => host.state().maat.samurai_aim().unwrap().1,
    }
}
pub(super) fn paid(job: Job) -> (Box<Authority>, Snapshot, Aim) {
    let mut host = arena(job, None);
    let entry = Box::new(host.checkpoint());
    let trial = stars::trial(job);
    assert!(host.admit_stars_trial().unwrap());
    assert_eq!(
        host.state().inventory.count(trial.testimony),
        entry.inventory.count(trial.testimony) - 1
    );
    assert_eq!(host.state().health, entry.health);
    assert!(send(
        &mut host,
        Command::SelectTarget(Some(stars::maat_actor(job)))
    ));
    assert!(send(&mut host, Command::Engage));
    let aim = if job == Job::Samurai {
        // Isolated50% native-source eligibility after actual legal admission.
        // The following actual live tick, not this setup, admits and pays aim1.
        let mut cp = host.checkpoint();
        let round = cp.practice.as_mut().unwrap();
        assert_eq!(round.enemy_hp, trial.hp);
        round.enemy_hp = trial.hp / 2;
        host.restore(cp).unwrap();
        Aim::Samurai { strike: 1 }
    } else {
        Aim::Ranged { eagle_eye: false }
    };
    for _ in 0..600 {
        step(&mut host, 1);
        if host
            .state()
            .pets
            .cast_recipient(stars::maat_actor(job), aim.tag())
            .is_some()
        {
            break;
        }
    }
    assert_eq!(
        host.state()
            .pets
            .cast_recipient(stars::maat_actor(job), aim.tag()),
        Some(Recipient::Player)
    );
    assert!(remaining(&host, aim) > 14);
    if job == Job::Ranger {
        assert_eq!(host.state().maat.ranger_quiver(), 23);
        assert!(!host.state().maat.ranger_aim().unwrap().0);
    } else {
        assert_eq!(host.state().maat.samurai_tp(), 2000);
    }
    let saved = capture(&host);
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &141u32.to_le_bytes());
    (host, saved.clone(), aim)
}
fn paid_cost(host: &Authority, job: Job) -> u16 {
    if job == Job::Ranger {
        u16::from(host.state().maat.ranger_quiver())
    } else {
        host.state().maat.samurai_tp()
    }
}
fn releases(host: &Authority, aim: Aim) -> usize {
    host.state()
        .battle
        .entries()
        .iter()
        .filter(|entry| match (aim, entry.kind) {
            (
                Aim::Ranged { eagle_eye: a },
                world_core::battle::Kind::MaatAction(world_core::maat::Event::RangedShot {
                    eagle_eye: b,
                }),
            ) => a == b,
            (
                Aim::Samurai { strike: a },
                world_core::battle::Kind::MaatAction(world_core::maat::Event::SamuraiStrike {
                    strike: b,
                }),
            ) => a == b,
            _ => false,
        })
        .count()
}
fn backup_count(path: &std::path::Path) -> usize {
    fs::read_dir(path)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|v| v == "bak"))
        .count()
}
fn continue_twice(job: Job) {
    let path = root(if job == Job::Ranger {
        "ranger"
    } else {
        "samurai-source-condition"
    });
    let (mut host, first_saved, aim) = paid(job);
    let paid_cost = paid_cost(&host, job);
    let before = Box::new(host.checkpoint());
    assert!(send(&mut host, Command::TogglePause));
    step(&mut host, 90);
    assert!(host.checkpoint() == *before);
    assert!(send(&mut host, Command::TogglePause));
    let profile = Profile::new(
        if job == Job::Ranger {
            "NativeRanger"
        } else {
            "NativeSamurai"
        }
        .into(),
    )
    .unwrap();
    let journal = Journal::new(&profile, first_saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let disk = SaveStore::new(&path, first_saved.zone);
    disk.write(first_saved).unwrap();
    let original = fs::read(store.path()).unwrap();
    let backup_baseline = backup_count(&path);
    assert_eq!(&original[8..12], &125u32.to_le_bytes());
    assert_eq!(&original[48 + 8..48 + 12], &141u32.to_le_bytes());
    assert_eq!(
        &original[48 + PUPPETMASTER_GEAR_EFFECTS_SIZE..48 + PUPPETMASTER_GEAR_EFFECTS_SIZE + 4],
        b"PIS1"
    );
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), disk.read().unwrap());
    let mut resumed = arena(job, Some(first.active()));
    assert!(host.checkpoint() == resumed.checkpoint());
    step(&mut host, 7);
    step(&mut resumed, 7);
    assert!(host.checkpoint() == resumed.checkpoint());
    let second_saved = capture(&host);
    assert!(remaining(&host, aim) > 0);
    let next = first.checkpoint(second_saved.clone()).unwrap();
    store.commit(Some(first.revision()), &next).unwrap();
    disk.write(second_saved.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), disk.read().unwrap());
    assert_eq!(
        backup_count(&path),
        backup_baseline,
        "paid141 clock/Continue changes must not add an earned-policy backup"
    );
    let before_fallback = fs::read(store.path()).unwrap();
    let mut cold = arena(job, Some(second.active()));
    assert!(host.checkpoint() == cold.checkpoint());
    let ticks = remaining(&host, aim);
    for _ in 0..ticks {
        step(&mut host, 1);
        step(&mut cold, 1);
        assert!(host.checkpoint() == cold.checkpoint());
        assert_eq!(self::paid_cost(&host, job), paid_cost);
    }
    assert_eq!(releases(&cold, aim), 1);
    assert_eq!(
        host.state()
            .pets
            .cast_recipient(stars::maat_actor(job), aim.tag()),
        None
    );
    let completed = capture(&host);
    assert!(!native::uses_extended_receipts(completed.pets));
    assert!(u32::from_le_bytes(completed.encode()[8..12].try_into().unwrap()) < 141);
    let finished = second.checkpoint(completed.clone()).unwrap();
    store.commit(Some(second.revision()), &finished).unwrap();
    disk.write(completed.clone()).unwrap();
    assert!(u32::from_le_bytes(fs::read(store.path()).unwrap()[8..12].try_into().unwrap()) < 125);
    // Store::commit intentionally backs up any actual journal header change.
    // Leaving transient125 grammar therefore retains the exact paid predecessor;
    // this is the existing header-transition backup, not an earned-policy grant.
    let fallback_backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        second.revision(),
        save::fingerprint(&before_fallback)
    ));
    assert_eq!(fs::read(fallback_backup).unwrap(), before_fallback);
    let mut final_cold = arena(job, Some(disk.read().unwrap()));
    step(&mut final_cold, 1);
    assert_eq!(
        releases(&final_cold, aim),
        0,
        "Continue cannot replay the already resolved release"
    );
    assert_eq!(self::paid_cost(&final_cold, job), paid_cost);
    assert_eq!(
        backup_count(&path),
        backup_baseline + 1,
        "only the existing exact header-transition backup is added"
    );
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn puppetmaster_native_actual_ordinary_ranger_hero_aim_pause_two_cold_continues_paid_once() {
    continue_twice(Job::Ranger);
}
#[test]
fn puppetmaster_native_actual_admitted_samurai_seeded_half_hp_source_aim_two_cold_continues() {
    continue_twice(Job::Samurai);
}
#[test]
fn puppetmaster_native_save141_same140_extent_strict_grammar_and_legacy_queued_hero() {
    let (_host, saved, aim) = paid(Job::Ranger);
    let bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_GEAR_EFFECTS_SIZE);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved);
    assert!(std::panic::catch_unwind(|| saved.encode_extended(140)).is_err());
    let mut downgrade = bytes.clone();
    downgrade[8..12].copy_from_slice(&140u32.to_le_bytes());
    rehash(&mut downgrade);
    assert!(Snapshot::decode(&downgrade).is_err());
    // PCR1's first populated slot is the actual captured native Maat source.
    let at = WAVE_D_SAM_SIZE - 8 + 2 * world_core::pets::STATE_SIZE + 32;
    assert_eq!(
        &bytes[at..at + 4],
        &stars::maat_actor(Job::Ranger).to_le_bytes()
    );
    for (offset, value) in [(4, native::TAG_SAMURAI_ONE), (4, 0xf2ff), (6, 1000)] {
        let mut bad = bytes.clone();
        bad[at + offset..at + offset + 2].copy_from_slice(&value.to_le_bytes());
        rehash(&mut bad);
        assert!(
            Snapshot::decode(&bad).is_err(),
            "native receipt field{offset}/{value}"
        );
    }
    let mut wrong_source = bytes.clone();
    wrong_source[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
    rehash(&mut wrong_source);
    assert!(Snapshot::decode(&wrong_source).is_err());
    let mut legacy = saved.clone();
    assert!(legacy.pets.clear_cast(stars::maat_actor(Job::Ranger)));
    legacy.validate().unwrap();
    assert!(!native::uses_extended_receipts(legacy.pets));
    let old = legacy.encode_extended(140);
    let explicit = legacy.encode_extended(141);
    assert_eq!(&old[12..old.len() - 8], &explicit[12..explicit.len() - 8]);
    assert_eq!(
        Snapshot::decode(&explicit).unwrap().encode(),
        legacy.encode()
    );
    let mut modern = arena(Job::Ranger, Some(saved));
    let mut older = arena(Job::Ranger, Some(legacy));
    let ticks = remaining(&modern, aim);
    for _ in 0..ticks {
        assert!(
            older.state().pets.cast_bindings().next().is_none(),
            "legacy paid Hero aim must not acquire a retrospective recipient"
        );
        step(&mut modern, 1);
        step(&mut older, 1);
    }
    assert!(
        modern.checkpoint() == older.checkpoint(),
        "legacy implicit Hero and explicit Player retain identical existing outcome/cost/RNG"
    );
}
#[test]
fn puppetmaster_native_actual_paid_aim_source_stun_cancels_without_refund_or_hero_fallback() {
    for job in [Job::Ranger, Job::Samurai] {
        let (_source, saved, aim) = paid(job);
        let mut cp = crate::checkpoint(&(saved));
        let actor = stars::maat_actor(job);
        // Explicit real CTL status-producer setup, no hit/proc or HP result is
        // injected. The native live consumer must cancel its already paid aim.
        assert!(cp
            .battle_group
            .controls
            .apply(actor, world_core::spellbook::Spell::Stun, 1));
        let mut host = arena(job, Some(saved));
        host.restore(cp.clone()).unwrap();
        let hp = host.state().health.hp;
        let cost = paid_cost(&host, job);
        step(&mut host, 1);
        assert!(host.state().maat.ranger_aim().is_none());
        assert!(host.state().maat.samurai_aim().is_none());
        assert_eq!(host.state().pets.cast_recipient(actor, aim.tag()), None);
        assert_eq!(paid_cost(&host, job), cost);
        assert_eq!(host.state().health.hp, hp);
        assert_eq!(releases(&host, aim), 0);
        let stopped = capture(&host);
        stopped.validate().unwrap();
        let mut cold = arena(job, Some(Snapshot::decode(&stopped.encode()).unwrap()));
        step(&mut cold, usize::from(world_core::maat::RANGER_AIM));
        assert_eq!(releases(&cold, aim), 0);
        assert_eq!(paid_cost(&cold, job), cost);
    }
}

fn fountain_fixture(saved: Option<Snapshot>) -> Box<Authority> {
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        nation_mission::finale::{self, world as poses},
    };
    let floor = |x: f32| {
        if x <= 559. {
            poses::VALOR.y + (poses::HONOR.y - poses::VALOR.y) * (x - 544.) / 15.
        } else {
            poses::HONOR.y + (poses::FOUNTAIN.y - poses::HONOR.y) * (x - 559.) / 7.
        }
    };
    let mut triangles = vec![];
    for (left, right) in [(535., 559.), (559., 580.)] {
        let a = [left, floor(left), -955.];
        let b = [right, floor(right), -955.];
        let c = [right, floor(right), -925.];
        let d = [left, floor(left), -925.];
        triangles.extend([[a, c, b], [a, d, c]]);
    }
    let spawn = poses::FOUNTAIN + glam::Vec3::new(0., 0., 2.);
    // Actual native actor identities/staging on a bounded analytical sloped
    // floor. This verifies the canonical encounter, not native terrain/roadwalk.
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: poses::QUICKSAND,
                area_ordinal: 208,
                entity_slot: 6928,
                entity_source: 91,
                area_source: 92,
            },
            vec![
                Actor {
                    id: finale::FOUNTAIN,
                    source_row: 542,
                    name: "Fountain".into(),
                    home: poses::FOUNTAIN,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                },
                Actor {
                    id: finale::SEA_MONKS[0],
                    source_row: 1,
                    name: world_core::enemies::builtin()
                        .unwrap()
                        .actor(finale::SEA_MONKS[0])
                        .unwrap()
                        .key
                        .clone(),
                    home: poses::VALOR,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                },
                Actor {
                    id: finale::SEA_MONKS[1],
                    source_row: 2,
                    name: world_core::enemies::builtin()
                        .unwrap()
                        .actor(finale::SEA_MONKS[1])
                        .unwrap()
                        .key
                        .clone(),
                    home: poses::HONOR,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                },
            ],
            spawn,
        )
        .unwrap(),
    );
    let mut host = Authority::new_area(
        world_core::collision::CollisionWorld::new(triangles),
        glam::Vec2::new(spawn.x, spawn.z),
        poses::QUICKSAND,
        area.clone(),
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_steal_content(true)
    .unwrap()
    .with_special_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_item_use_content(true)
    .unwrap()
    .with_rank_seven_content(true)
    .unwrap()
    .with_fountain_content(true)
    .unwrap();
    if let Some(saved) = saved {
        host.restore(crate::checkpoint(&(saved))).unwrap();
        return Box::new(host);
    }
    let mut s = save::ordinary_ability_tests::fountain_book_sample();
    // Canonical completed predecessor receipts reused from the existing
    // rank-ten host sample. This is seeded prior mission eligibility, not a
    // claim that those quest routes or victories were performed by this test.
    let mut nation = [0; world_core::nation_mission::RECORD_SIZE
        + world_core::nation_mission::crystal_spring::EXTENSION_SIZE];
    nation[..8].copy_from_slice(b"FFXIMISS");
    nation[8..12].copy_from_slice(&11u32.to_le_bytes());
    nation[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
    nation[18..20].copy_from_slice(&12u16.to_le_bytes());
    nation[23] = 1;
    nation[26] = 1;
    nation[27..29].copy_from_slice(&1663u16.to_le_bytes());
    nation[29] = 7;
    nation[30] = 3;
    s.nation_mission = world_core::nation_mission::Progress::decode(&nation).unwrap();
    let mut royal = s.royal_mission.encode().unwrap();
    royal[16] = 3;
    royal[20] = 2;
    s.royal_mission = world_core::nation_mission::royal::Progress::decode(&royal).unwrap();
    let mut rank = s.rank_seven.encode().unwrap();
    rank[16] = 3;
    s.rank_seven = world_core::nation_mission::rank_seven::Progress::decode(&rank).unwrap();
    s.afflictions.clear(0);
    assert!({
        let portable_data = s.data_mut();
        portable_data
            .finale
            .accept(finale::Mission::ComingOfAge, portable_data.rank_seven)
    });
    let now = 1_700_000_000;
    assert!({
        let portable_data = s.data_mut();
        portable_data.finale.arrive(
            233,
            now,
            &mut portable_data.wallet,
            &mut portable_data.inventory,
            portable_data.storage,
        )
    });
    assert!({
        let portable_data = s.data_mut();
        portable_data.finale.visit(
            233,
            world_core::nation_mission::journey::HALVER,
            now,
            &mut portable_data.wallet,
            &mut portable_data.inventory,
        )
    });
    // Retire the source-local controller in its original Horlais visit, then
    // use the ordinary arrival projection. Secret Weapon's enabled controller
    // belongs to that saved population, never the new Quicksand destination.
    s.secret_weapon.retire();
    let profile = Profile::new("NativeFountainSetup".into()).unwrap();
    let source = Journal::new(&profile, s.clone()).unwrap();
    let destination = crate::snapshot(
        host.state(),
        poses::QUICKSAND,
        crate::saved_camera(&(s.clone())),
    );
    let arrival = source.arrive(s.clone(), destination.clone()).unwrap();
    assert!(s.secret_weapon.enabled());
    assert!(!arrival.secret_weapon.enabled());
    host.restore(crate::checkpoint(&(arrival))).unwrap();
    assert_eq!(
        host.state().battlefield_entry_blocker(),
        Some("Speak at the mission entrance first")
    );
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().battlefield_entry_blocker(), None);
    assert!(send(&mut host, Command::EnterBattlefield));
    assert!(host.state().fountain.active());
    // Isolate Honor's actual paid cast from Valor's melee with the real CTL
    // Sleep producer; no cast/target/MP/PCR/impact bytes are manufactured.
    let mut cp = host.checkpoint();
    assert!(cp.battle_group.controls.apply(
        finale::SEA_MONKS[0],
        world_core::spellbook::Spell::SleepII,
        1
    ));
    host.restore(cp.clone()).unwrap();
    Box::new(host)
}
fn fountain_capture(host: &Authority) -> Snapshot {
    crate::snapshot_checkpoint(
        &(host.checkpoint()),
        world_core::nation_mission::finale::world::QUICKSAND,
        save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )
}
#[test]
fn puppetmaster_native_actual_fountain_paid_hero_cast_grammar_two_disk_continues_no_mp_repayment() {
    use world_core::nation_mission::finale::{self, fountain};
    let path = root("fountain");
    let mut host = fountain_fixture(None);
    let full = host.state().fountain.mp();
    assert_eq!(full, fountain::HONOR_MP);
    for _ in 0..600 {
        step(&mut host, 1);
        if host.state().fountain.paid_cast().is_some() {
            break;
        }
    }
    let (spell, elapsed, _) = host
        .state()
        .fountain
        .paid_cast()
        .expect("actual Honor must admit a native paid cast");
    assert_eq!(spell, fountain::Spell::Silencega);
    assert!(elapsed < 240);
    let row = host
        .state()
        .pets
        .cast_bindings()
        .find(|r| r.caster == finale::SEA_MONKS[1])
        .expect("real paid Fountain PCR");
    assert_eq!(row.spell, 359);
    assert!(matches!(
        row.recipient,
        Recipient::Player | Recipient::Companion(_)
    ));
    assert_eq!(host.state().fountain.mp(), full - 32);
    let frozen = Box::new(host.checkpoint());
    assert!(send(&mut host, Command::TogglePause));
    step(&mut host, 90);
    assert!(host.checkpoint() == *frozen);
    assert!(send(&mut host, Command::TogglePause));
    let first_saved = fountain_capture(&host);
    first_saved.validate().unwrap();
    assert_eq!(&first_saved.encode()[8..12], &141u32.to_le_bytes());
    assert!(std::panic::catch_unwind(|| first_saved.encode_extended(140)).is_err());
    let profile = Profile::new("NativeFountain".into()).unwrap();
    let journal = Journal::new(&profile, first_saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let disk = SaveStore::new(&path, first_saved.zone);
    disk.write(first_saved.clone()).unwrap();
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), disk.read().unwrap());
    let mut resumed = fountain_fixture(Some(first.active()));
    assert!(resumed.checkpoint() == host.checkpoint());
    step(&mut host, 70);
    step(&mut resumed, 70);
    assert!(resumed.checkpoint() == host.checkpoint());
    assert_eq!(host.state().fountain.mp(), full - 32);
    let second_saved = fountain_capture(&host);
    let next = first.checkpoint(second_saved.clone()).unwrap();
    store.commit(Some(first.revision()), &next).unwrap();
    disk.write(second_saved.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), disk.read().unwrap());
    let mut cold = fountain_fixture(Some(second.active()));
    let elapsed = host.state().fountain.paid_cast().unwrap().1;
    for _ in elapsed..240 {
        step(&mut host, 1);
        step(&mut cold, 1);
        assert!(cold.checkpoint() == host.checkpoint());
        assert_eq!(host.state().fountain.mp(), full - 32);
    }
    assert!(host.state().fountain.paid_cast().is_none());
    assert!(host
        .state()
        .pets
        .cast_bindings()
        .all(|r| r.caster != finale::SEA_MONKS[1]));
    let resolves = |h: &Authority| {
        h.state()
            .battle
            .entries()
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    world_core::battle::Kind::Fountain(fountain::Event::Resolve(
                        fountain::Spell::Silencega,
                        _
                    ))
                )
            })
            .count()
    };
    assert_eq!(resolves(&cold), 1);
    let finished = fountain_capture(&host);
    finished.validate().unwrap();
    assert!(!native::uses_extended_receipts(finished.pets));
    let done = second.checkpoint(finished.clone()).unwrap();
    store.commit(Some(second.revision()), &done).unwrap();
    disk.write(finished.clone()).unwrap();
    let mut again = fountain_fixture(Some(disk.read().unwrap()));
    step(&mut again, 1);
    assert_eq!(resolves(&again), 0);
    assert_eq!(again.state().fountain.mp(), full - 32);
    fs::remove_dir_all(path).unwrap();
}
