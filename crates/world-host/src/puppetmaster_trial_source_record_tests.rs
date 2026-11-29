//! Independent source-only evidence. Existing AF/skill/gear prerequisites below
//! are private fixture setup; analytical terrain does not prove native placement.
//! Positive source receipts use actual commands, combat and durable journal IO.
use super::puppetmaster_damage_record_tests::{
    at_level, capture, old132, rehash, send, station_world, step,
};
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PUPPETMASTER_TOOLKIT_SIZE, PUPPETMASTER_TRIAL_SIZE},
};
use std::{
    fs,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    artifact_chains::Piece,
    authority::{Authority, Command},
    inventory::Item,
    loadout::Slot,
    pets,
    puppetmaster::{Ability, Frame, Head},
    puppetmaster_rewards::Component,
    puppetmaster_trial::{self as ppq, acquisition},
    puppetmaster_trial_witness::{self as ppw, Action, Phase},
};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    loop {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "ffxi-pup-source-{label}-{}-{nanos}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&root) {
            Ok(()) => return root,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!(
                "Cannot create source-test directory {}: {error}",
                root.display()
            ),
        }
    }
}

pub(super) fn old134() -> Snapshot {
    let mut saved = old132();
    assert!(saved.puppetmaster_damage.adopt());
    assert!(saved.puppetmaster_toolkit.adopt());
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &134u32.to_le_bytes());
    saved
}

pub(super) fn prerequisites(mut saved: Snapshot, level: u8) -> Snapshot {
    saved = at_level(saved.clone(), level, true);
    assert_eq!(world_core::melee_skills::career_level(saved.career), level);
    assert_eq!(
        world_core::job_content::rules_for(saved.career)
            .unwrap()
            .level_cap(),
        70
    );
    saved.clock = world_core::clock::WorldClock::decode(100).unwrap();
    for (i, piece) in [Piece::Weapon, Piece::Legs, Piece::Head]
        .into_iter()
        .enumerate()
    {
        let row = world_core::puppetmaster_gear::step(piece);
        assert!(saved
            .puppetmaster_rewards
            .start_quest(piece, 10 + i as u64 * 2)
            .unwrap());
        assert!(saved
            .puppetmaster_rewards
            .record_victory(row.area, row.actor, 11 + i as u64 * 2)
            .unwrap());
        assert!(saved.puppetmaster_rewards.claim(piece).unwrap());
    }
    for component in [
        Component::ValoredgeKit,
        Component::SharpshotKit,
        Component::StormwakerKit,
    ] {
        saved
            .puppetmaster_rewards
            .acquire_component(component)
            .unwrap();
    }
    {
        let portable_data = saved.data_mut();
        portable_data.puppetmaster.configure(
            Head::Stormwaker,
            Frame::Stormwaker,
            portable_data.puppetmaster_rewards.owned_heads(),
            portable_data.puppetmaster_rewards.owned_frames(),
            false,
        )
    }
    .unwrap();
    for _ in 0..400 {
        for index in 0..3 {
            saved.puppetmaster.award_skill(index, level);
        }
    }
    assert!(saved.inventory.add(Item::Animator, 1));
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, Some(Item::Animator), portable_data.career)
    });
    // This predecessor legitimately retains cap70 after a withdrawn first Maat
    // attempt. Use PTK bare hands; level75 Terminal Cesti is not eligible.
    for _ in 0..16384 {
        if saved
            .tactical
            .skills
            .effective(saved.career, world_core::melee_skills::Skill::HandToHand)
            >= 225
        {
            break;
        }
        {
            let portable_data = saved.data_mut();
            portable_data.tactical.skills.train(
                portable_data.career,
                world_core::melee_skills::Skill::HandToHand,
                level,
            )
        };
    }
    // Match the legacy projections that actual numeric skill producers publish.
    saved.sword_study = world_core::sword_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::Sword)
            / 10,
    );
    saved.staff_study = world_core::staff_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::Staff)
            / 10,
    );
    saved.dagger_study = world_core::dagger_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::Dagger)
            / 10,
    );
    saved.hand_study = world_core::hand_study::Study::from_skill_projection(
        saved
            .tactical
            .skills
            .raw(world_core::melee_skills::Skill::HandToHand)
            / 10,
    );
    saved.validate().unwrap();
    saved
}

fn source_area() -> Arc<Definition> {
    Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: 0x274d398973d8dfb2,
                area_ordinal: 162,
                entity_slot: 6882,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: acquisition::SOURCE_ACTOR,
                source_row: 128,
                name: "Demon Knight".into(),
                home: glam::Vec3::new(4., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    )
}

pub(super) fn source_world() -> Authority {
    let area = source_area();
    world_core::enemies::builtin()
        .unwrap()
        .validate_area(&area)
        .unwrap();
    Authority::new_area(
        world_core::collision::CollisionWorld::new([
            [[-128., 0., -128.], [128., 0., 128.], [128., 0., -128.]],
            [[-128., 0., -128.], [-128., 0., 128.], [128., 0., 128.]],
        ]),
        glam::Vec2::ZERO,
        area.binding().scene,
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
}

pub(super) fn station_world_source() -> Authority {
    station_world(world_core::campaign::SOUTHERN_SAN_DORIA)
        .with_puppetmaster_trial_source_content(true)
        .unwrap()
}

pub(super) fn initial(saved: Snapshot, field: bool) -> Snapshot {
    let mut host = if field {
        source_world()
    } else {
        station_world_source()
    };
    let area = host.state().area.as_ref().unwrap().clone();
    let mut checkpoint = crate::checkpoint(&(saved.clone()));
    checkpoint.area_identity = area.identity();
    checkpoint.area_combat = world_core::area_combat::Population::new(&area);
    checkpoint.area_motion =
        world_core::area_motion::Motion::from_population(&area, &checkpoint.area_combat, None);
    checkpoint.steal_claims = if checkpoint.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    checkpoint.practice = None;
    checkpoint.position = glam::Vec3::ZERO;
    host.restore(checkpoint.clone()).unwrap();
    let mut camera = saved.clone();
    camera.zone = area.binding().scene;
    capture(&host, camera.clone())
}

fn restore(saved: Snapshot, field: bool) -> Authority {
    let mut host = if field {
        source_world()
    } else {
        station_world_source()
    };
    host.restore(crate::checkpoint(&(saved.clone()))).unwrap();
    assert_eq!(
        capture(&host, saved.clone()),
        saved.clone(),
        "reload cannot patch a paid checkpoint"
    );
    host
}

fn action(host: &mut Authority, value: Action) -> bool {
    send(host, Command::PuppetmasterTrialSource(value))
}

fn accepted() -> (Authority, Snapshot) {
    let saved = initial(prerequisites(old134(), 70), false);
    let mut host = restore(saved.clone(), false);
    assert!(action(&mut host, Action::Adopt));
    assert!(action(&mut host, Action::AcceptProof));
    let saved = capture(&host, saved.clone());
    assert_eq!(
        saved.puppetmaster_trial.proof.stage(),
        acquisition::Stage::Accepted
    );
    assert_eq!(saved.puppetmaster_witness.phase(), Phase::Idle);
    assert_eq!(saved.inventory.count(Item::PuppetmasterTestimony), 0);
    (host, saved.clone())
}

fn enter_source(home: Snapshot) -> (Journal, Authority, Snapshot) {
    let profile = Profile::new("WitnessJourney".into()).unwrap();
    let source = initial(home.clone(), true);
    let journal = Journal::new(&profile, home.clone()).unwrap();
    let arrival = journal.arrive(home.clone(), source.clone()).unwrap();
    let journal = journal
        .travel(home.clone(), arrival.clone())
        .unwrap()
        .first_commit();
    let mut host = restore(arrival.clone(), true);
    assert!(send(
        &mut host,
        Command::SelectTarget(Some(acquisition::SOURCE_ACTOR))
    ));
    assert!(send(&mut host, Command::Engage));
    // Engage has just enabled the master's auto-attack. Stop it before any
    // simulation tick/status or reload can independently turn it off.
    assert!(send(&mut host, Command::Disengage));
    assert!(host.state().practice.unwrap().active());
    assert_eq!(host.state().puppetmaster_witness.phase(), Phase::Captured);
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    for _ in 0..120 {
        if host.state().pets.player().placed() {
            break;
        }
        step(&mut host, 1);
    }
    assert!(
        host.state().pets.player().placed(),
        "Activate must receive actual runtime placement before Deploy"
    );
    assert!(send(&mut host, Command::PetOrder(pets::Command::Attack)));
    let mut paid = None;
    for _ in 0..1800 {
        step(&mut host, 1);
        if host.state().puppetmaster_toolkit.player.pending.is_some() {
            paid = Some(capture(&host, arrival));
            break;
        }
        assert!(
            host.state().health.hp > 0,
            "living source fixture before paid native spell"
        );
    }
    let paid = paid.expect("actual Stormwaker must admit a paid native spell");
    assert_eq!(paid.puppetmaster_witness.phase(), Phase::Captured);
    assert!(paid.practice.unwrap().active());
    assert!(paid.puppetmaster_toolkit.player.pending.unwrap().paid_mp > 0);
    (journal, host, paid)
}

fn finish(host: &mut Authority) {
    for _ in 0..24000 {
        if host.state().puppetmaster_trial.proof.stage() == acquisition::Stage::Ready {
            return;
        }
        assert!(
            host.state().health.hp > 0,
            "actual source battle must remain a living victory"
        );
        step(host, 1);
    }
    panic!("real source combat did not produce the current-cycle victory");
}

fn departure(host: &Authority, camera: Snapshot) -> Snapshot {
    crate::snapshot_checkpoint(
        &(host.pet_departure_checkpoint().unwrap()),
        camera.zone,
        crate::saved_camera(&(camera.clone())),
    )
}

#[test]
fn puppetmaster_trial_source_save135_preserves134_and_zero_absence_and_rejects_downgrade() {
    let saved = initial(prerequisites(old134(), 70), false);
    let before = saved.encode();
    let mut host = restore(saved.clone(), false);
    assert!(action(&mut host, Action::Adopt));
    let adopted = capture(&host, saved.clone());
    let bytes = adopted.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_TRIAL_SIZE);
    assert_eq!(&bytes[8..12], &135u32.to_le_bytes());
    assert_eq!(
        &bytes[12..PUPPETMASTER_TOOLKIT_SIZE - 8],
        &before[12..before.len() - 8]
    );
    assert_eq!(Snapshot::decode(&before).unwrap(), saved.clone());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), adopted.clone());
    let mut zero = before[..before.len() - 8].to_vec();
    zero.extend([0; ppq::RECORD_SIZE + ppw::RECORD_SIZE]);
    zero.extend([0; 8]);
    zero[8..12].copy_from_slice(&135u32.to_le_bytes());
    rehash(&mut zero);
    assert_eq!(Snapshot::decode(&zero).unwrap().encode(), before);
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(134)).is_err());
    let start = PUPPETMASTER_TOOLKIT_SIZE - 8;
    for offset in [start, start + ppq::RECORD_SIZE + 7, bytes.len() - 9] {
        let mut invalid = bytes.clone();
        invalid[offset] ^= 0x40;
        rehash(&mut invalid);
        assert!(Snapshot::decode(&invalid).is_err(), "offset{offset}");
    }
}

#[test]
fn puppetmaster_trial_source_actual_paid_midfight_journal_continue_victory_claim_and_second_continue(
) {
    let (_, home) = accepted();
    let (journal, mut original, paid) = enter_source(home.clone());
    // enter_source already exercised genuine Disengage immediately after
    // Engage; the paid checkpoint now retains that paused-master encounter.
    assert!(original.state().practice.unwrap().active());
    assert_eq!(
        original.state().puppetmaster_witness.phase(),
        Phase::Captured
    );
    assert_eq!(original.state().pets.player().order(), pets::Order::Attack);
    let paid = capture(&original, paid.clone());
    let profile = Profile::new("WitnessJourney".into()).unwrap();
    let root = temporary("witness-live");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let checkpointed = journal.checkpoint(paid.clone()).unwrap();
    store
        .commit(Some(journal.revision()), &checkpointed)
        .unwrap();
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active(), paid.clone());
    let mut resumed = restore(loaded.active(), true);
    let remaining = usize::from(paid.pets.player().pending().unwrap().remaining);
    step(&mut original, remaining);
    step(&mut resumed, remaining);
    assert_eq!(original.checkpoint(), resumed.checkpoint());
    // The saved stop cannot cancel the exact lifetime while the real
    // automaton/encounter keeps fighting after Continue.
    let origin = resumed.state().puppetmaster_witness.origin().unwrap();
    assert!(resumed.state().practice.unwrap().active());
    assert_eq!(
        resumed.state().puppetmaster_witness.phase(),
        Phase::Captured
    );
    assert_eq!(resumed.state().pets.player().order(), pets::Order::Attack);
    finish(&mut resumed);
    assert_eq!(
        resumed.state().puppetmaster_witness.phase(),
        Phase::Witnessed
    );
    let won = departure(&resumed, paid.clone());
    let journal = loaded.checkpoint(won.clone()).unwrap();
    store.commit(Some(loaded.revision()), &journal).unwrap();
    let returned = journal.arrive(won.clone(), home).unwrap();
    let journal = journal.travel(won.clone(), returned.clone()).unwrap();
    store
        .commit(Some(journal.revision() - 1), &journal)
        .unwrap();
    let mut station = restore(returned.clone(), false);
    assert!(send(
        &mut station,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    assert!(action(&mut station, Action::ClaimProof));
    let claimed = capture(&station, returned);
    assert_eq!(claimed.inventory.count(Item::PuppetmasterTestimony), 1);
    assert_eq!(
        claimed.puppetmaster_witness.origin().unwrap().serial,
        origin.serial
    );
    let journal = journal.checkpoint(claimed.clone()).unwrap();
    store
        .commit(Some(journal.revision() - 1), &journal)
        .unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), claimed.clone());
    let mut replay = restore(second.active(), false);
    assert!(!action(&mut replay, Action::ClaimProof));
    step(&mut replay, 180);
    assert_eq!(
        replay.state().inventory.count(Item::PuppetmasterTestimony),
        1
    );
    assert_eq!(
        replay.state().puppetmaster_trial,
        claimed.puppetmaster_trial
    );
    assert_eq!(
        replay.state().puppetmaster_witness,
        claimed.puppetmaster_witness
    );
    assert!(world_core::job_access::capabilities(world_core::jobs::Job::Puppetmaster).complete());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_trial_source_actual_retirement_cancels_capture_without_refunding_paid_mp() {
    let (_, home) = accepted();
    let (_, mut host, paid) = enter_source(home);
    let mp = paid.pets.player().mp();
    let live = host.checkpoint();
    let outgoing = host.pet_departure_checkpoint().unwrap();
    assert_eq!(outgoing.puppetmaster_witness.phase(), Phase::Idle);
    assert_eq!(
        outgoing.puppetmaster_trial.proof.stage(),
        acquisition::Stage::Accepted
    );
    assert_eq!(
        outgoing.puppetmaster_witness.next_serial(),
        live.puppetmaster_witness.next_serial()
    );
    assert_eq!(outgoing.pets.player().mp(), mp);
    host.preflight_restore(outgoing).unwrap();
    assert_eq!(
        host.checkpoint(),
        live.clone(),
        "outgoing cancellation must not alter live battle eligibility"
    );
    assert!(send(&mut host, Command::PetOrder(pets::Command::Follow)));
    send(&mut host, Command::SetAutoAttack(false));
    // Actual motion crosses the source's home leash; no out-of-range active
    // checkpoint is fabricated/restored.
    assert!(send(
        &mut host,
        Command::Input {
            movement: glam::Vec2::new(-1., 0.),
            yaw: 0.
        }
    ));
    for _ in 0..1800 {
        step(&mut host, 1);
        if host.state().practice.is_none_or(|r| !r.active()) {
            break;
        }
    }
    send(
        &mut host,
        Command::Input {
            movement: glam::Vec2::ZERO,
            yaw: 0.,
        },
    );
    assert!(host.state().practice.is_none_or(|r| !r.active()));
    assert_eq!(host.state().puppetmaster_witness.phase(), Phase::Idle);
    assert_eq!(
        host.state().puppetmaster_trial.proof.stage(),
        acquisition::Stage::Accepted
    );
    assert!(
        host.state().pets.player().mp() <= mp,
        "interruption cannot refund an admitted cast"
    );
    let saved = capture(&host, paid);
    let root = temporary("witness-interrupt");
    let store = SaveStore::new(&root, saved.zone);
    store.write(saved.clone()).unwrap();
    let mut resumed = restore(store.read().unwrap(), true);
    step(&mut resumed, 180);
    assert_eq!(
        resumed.state().puppetmaster_trial.proof.stage(),
        acquisition::Stage::Accepted
    );
    assert_ne!(
        resumed.state().puppetmaster_witness.phase(),
        Phase::Witnessed
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_trial_source_active_witness_rejects_forged_epoch_reference_clock_and_arena_progress(
) {
    let (_, home) = accepted();
    let (_, host, paid) = enter_source(home);
    let bytes = paid.encode();
    let mut legacy = paid.clone();
    legacy.puppetmaster_trial = Default::default();
    legacy.puppetmaster_witness = Default::default();
    legacy.validate().unwrap();
    let old = legacy.encode();
    assert_eq!(&old[8..12], &134u32.to_le_bytes());
    assert!(legacy.puppetmaster_toolkit.player.pending.is_some());
    assert_eq!(
        &bytes[12..PUPPETMASTER_TOOLKIT_SIZE - 8],
        &old[12..old.len() - 8],
        "nonempty native paid spell, live combat and all previous policy bytes remain exact"
    );
    let start = PUPPETMASTER_TOOLKIT_SIZE - 8 + ppq::RECORD_SIZE;
    for relative in [92, 100, 120, 144, 146, 511] {
        let mut invalid = bytes.clone();
        invalid[start + relative] ^= 0x40;
        rehash(&mut invalid);
        assert!(
            Snapshot::decode(&invalid).is_err(),
            "forged PPW byte{relative}"
        );
        assert_eq!(
            capture(&host, paid.clone()),
            paid,
            "rejection cannot alter original encounter"
        );
    }
    let mut future = bytes.clone();
    future[start + 128..start + 136].copy_from_slice(&u64::MAX.to_le_bytes());
    rehash(&mut future);
    assert!(
        Snapshot::decode(&future).is_err(),
        "future capture cannot match current simulation clock"
    );
    let mut arena = bytes;
    // PPQ Progress flags: accepted+inside, with no authenticated arena attempt.
    arena[PUPPETMASTER_TOOLKIT_SIZE - 8 + 192] |= 4;
    rehash(&mut arena);
    assert!(Snapshot::decode(&arena).is_err());
}

#[test]
fn puppetmaster_trial_source_claim_full_bag_retains_real_witnessed_proof_and_can_retry_once() {
    let (_, home) = accepted();
    let (journal, mut host, paid) = enter_source(home.clone());
    finish(&mut host);
    let won = departure(&host, paid);
    let returned = journal.arrive(won.clone(), home).unwrap();
    let mut station = restore(returned.clone(), false);
    assert!(send(
        &mut station,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    let quiet = capture(&station, returned);
    let mut stored = quiet.clone();
    let mut storage_bytes = [0; world_core::storage::RECORD_SIZE];
    storage_bytes[..4].copy_from_slice(b"STO1");
    storage_bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
    storage_bytes[8..12].copy_from_slice(&(Item::PuppetmasterTestimony as u32).to_le_bytes());
    storage_bytes[12..16].copy_from_slice(&1u32.to_le_bytes());
    stored.storage = world_core::storage::Storage::decode(&storage_bytes, stored.career).unwrap();
    stored.validate().unwrap();
    let mut duplicate_host = restore(stored.clone(), false);
    assert!(!action(&mut duplicate_host, Action::ClaimProof));
    assert_eq!(
        capture(&duplicate_host, stored.clone()),
        stored.clone(),
        "stored duplicate retains the real Ready proof"
    );
    let mut two = stored.clone();
    two.inventory = world_core::inventory::Bag::default();
    assert!(two.inventory.add(Item::PuppetmasterTestimony, 1));
    assert!(
        two.validate().is_err(),
        "bag and storage cannot contain two certificates"
    );
    let mut full = quiet.clone();
    let mut removable = None;
    for id in world_core::puppetmaster_gear::ATTACHMENT_IDS {
        if full.inventory.stacks[..full.inventory.capacity()]
            .iter()
            .all(|s| s.item.is_some())
        {
            break;
        }
        let item = Item::decode(u32::from(id)).unwrap();
        if full.inventory.count(item) == 0 {
            assert!(full.inventory.add(item, 1));
            removable = Some(item);
        }
    }
    assert_eq!(
        full.inventory
            .stacks
            .iter()
            .filter(|s| s.item.is_some())
            .count(),
        full.inventory.capacity()
    );
    assert!(!full.inventory.add(Item::PuppetmasterTestimony, 1));
    full.validate().unwrap();
    let mut station = restore(full.clone(), false);
    assert!(!action(&mut station, Action::ClaimProof));
    assert_eq!(capture(&station, full.clone()), full.clone());
    let mut room = full.clone();
    let removable = removable
        .expect("fixture must add at least one unlearned attachment to fill its actual capacity");
    assert!(room.inventory.remove(removable, 1));
    let mut station = restore(room.clone(), false);
    assert!(action(&mut station, Action::ClaimProof));
    assert!(!action(&mut station, Action::ClaimProof));
    assert_eq!(
        station.state().inventory.count(Item::PuppetmasterTestimony),
        1
    );
}

#[test]
fn puppetmaster_trial_source_new_cycle_cannot_poll_an_actual_old_won_archive_into_proof() {
    let (_, home) = accepted();
    let (journal, mut host, paid) = enter_source(home.clone());
    finish(&mut host);
    let won = departure(&host, paid);
    assert_eq!(
        won.practice.unwrap().outcome,
        world_core::practice::Outcome::Won
    );
    let journal = journal.checkpoint(won.clone()).unwrap();
    let returned = journal.arrive(won.clone(), home).unwrap();
    let journal = journal.travel(won.clone(), returned.clone()).unwrap();
    let mut station = restore(returned.clone(), false);
    assert!(send(
        &mut station,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    assert!(action(&mut station, Action::ClaimProof));
    let mut discarded = capture(&station, returned);
    // Explicit private inventory setup models a discarded certificate. The old
    // NPC victory and its archived Round remain the genuinely resolved battle.
    assert!(discarded.inventory.remove(Item::PuppetmasterTestimony, 1));
    let mut station = restore(discarded.clone(), false);
    assert!(action(&mut station, Action::AcceptProof));
    let next = capture(&station, discarded.clone());
    assert_eq!(next.puppetmaster_trial.proof.cycle(), 2);
    assert_eq!(next.puppetmaster_witness.phase(), Phase::Idle);
    let archived = journal
        .visited_worlds()
        .find(|s| s.zone == won.zone)
        .unwrap();
    assert!(
        archived
            .practice
            .is_some_and(|r| r.outcome == world_core::practice::Outcome::Won),
        "source archive retains the genuinely resolved old battle"
    );
    let arrival = journal.arrive(next.clone(), won.clone()).unwrap();
    let mut source = restore(arrival.clone(), true);
    assert!(
        source.state().practice.is_none(),
        "arrival intentionally clears the archived completed encounter"
    );
    step(&mut source, 180);
    assert_eq!(
        source.state().puppetmaster_trial.proof.stage(),
        acquisition::Stage::Accepted
    );
    assert_eq!(source.state().puppetmaster_witness.phase(), Phase::Idle);
    assert_eq!(
        source.state().inventory.count(Item::PuppetmasterTestimony),
        0
    );
    let snapshot = capture(&source, arrival);
    let mut rewound = snapshot.encode();
    let trial_start = PUPPETMASTER_TOOLKIT_SIZE - 8;
    let witness_start = trial_start + ppq::RECORD_SIZE;
    rewound[trial_start + 64 + 20..trial_start + 64 + 24].copy_from_slice(&1u32.to_le_bytes());
    rewound[witness_start + 32..witness_start + 36].copy_from_slice(&1u32.to_le_bytes());
    rehash(&mut rewound);
    assert!(
        Snapshot::decode(&rewound).is_err(),
        "Idle cannot reopen its already-resolved certificate cycle"
    );
}

#[test]
fn puppetmaster_trial_source_all_visited_adoption_has_exact_backup_and_stale_cas_is_atomic() {
    let home = initial(prerequisites(old134(), 70), false);
    let field = initial(home.clone(), true);
    let station = restore(home.clone(), false);
    let areas = [
        station.state().area.as_ref().unwrap().as_ref().clone(),
        source_area().as_ref().clone(),
    ];
    let profile = Profile::new("WitnessVisits".into()).unwrap();
    let first = Journal::new(&profile, home.clone()).unwrap();
    let arrival = first.arrive(home.clone(), field.clone()).unwrap();
    let away = first.travel(home.clone(), arrival.clone()).unwrap();
    let returned = away.arrive(arrival.clone(), home.clone()).unwrap();
    let journal = away
        .travel(arrival, returned.clone())
        .unwrap()
        .first_commit();
    let root = temporary("witness-adopt");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let original = fs::read(store.path()).unwrap();
    assert_eq!(&original[8..12], &118u32.to_le_bytes());
    assert!(store
        .adopt_puppetmaster_trial_source(journal.revision(), &areas[..1])
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original);
    assert_eq!(
        fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|e| e == "bak"))
            .count(),
        0,
        "failed all-visited audit cannot create a migration backup"
    );
    assert!(journal
        .adopt_puppetmaster_trial_source_from(returned.clone(), &areas[..1])
        .is_err());
    let candidate = journal
        .adopt_puppetmaster_trial_source_from(returned.clone(), &areas)
        .unwrap()
        .unwrap();
    let competing = journal.checkpoint(returned).unwrap();
    store.commit(Some(journal.revision()), &competing).unwrap();
    let latest_bytes = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(journal.revision()), &candidate).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), latest_bytes);
    assert!(store
        .adopt_puppetmaster_trial_source(journal.revision(), &areas)
        .is_err());
    let current = store.load().unwrap().unwrap();
    assert!(store
        .adopt_puppetmaster_trial_source(current.revision(), &areas)
        .unwrap());
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        current.revision(),
        save::fingerprint(&latest_bytes)
    ));
    assert_eq!(fs::read(&backup).unwrap(), latest_bytes);
    let adopted_bytes = fs::read(store.path()).unwrap();
    assert_eq!(&adopted_bytes[8..12], &119u32.to_le_bytes());
    let adopted = store.load().unwrap().unwrap();
    for (old, new) in current.visited_worlds().zip(adopted.visited_worlds()) {
        let mut expected = old;
        assert!(expected.puppetmaster_witness.adopt());
        assert_eq!(
            new, expected,
            "adoption cannot earn proof, alter costs or change old records"
        );
    }
    assert!(!store
        .adopt_puppetmaster_trial_source(adopted.revision(), &areas)
        .unwrap());
    assert_eq!(fs::read(store.path()).unwrap(), adopted_bytes);
    assert_eq!(
        fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|e| e == "bak"))
            .count(),
        1
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_trial_source_adoption_preserves_unqualified_archive_until_actual_arrival() {
    // This is historical progress fixture setup, not an earned AF walkthrough:
    // visit Keep before earning the source prerequisites, then earn them home.
    let older = initial(old134(), true);
    assert!(!older.puppetmaster_rewards.three_artifact_quests_complete());
    let old_home = initial(older.clone(), false);
    let profile = Profile::new("WitnessOlderVisit".into()).unwrap();
    let first = Journal::new(&profile, older.clone()).unwrap();
    let arrived_home = first.arrive(older.clone(), old_home.clone()).unwrap();
    let homeward = first.travel(older.clone(), arrived_home).unwrap();
    let qualified_home = initial(prerequisites(old134(), 70), false);
    let journal = homeward
        .checkpoint(qualified_home.clone())
        .unwrap()
        .first_commit();
    let station = restore(qualified_home.clone(), false);
    let areas = [
        station.state().area.as_ref().unwrap().as_ref().clone(),
        source_area().as_ref().clone(),
    ];
    let root = temporary("witness-older-visit");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    assert!(store
        .adopt_puppetmaster_trial_source(journal.revision(), &areas)
        .unwrap());
    let adopted = store.load().unwrap().unwrap();
    let archive = adopted
        .visited_worlds()
        .find(|s| s.zone == older.zone)
        .unwrap();
    assert_eq!(archive, older.clone());
    assert_eq!(archive.encode(), older.encode());
    assert!(!archive.puppetmaster_witness.adopted());
    assert!(adopted.active().puppetmaster_witness.adopted());

    let arrival = adopted.arrive(adopted.active(), archive).unwrap();
    assert!(arrival.puppetmaster_witness.adopted());
    assert_eq!(
        arrival.puppetmaster_trial,
        adopted.active().puppetmaster_trial
    );
    assert_eq!(
        arrival.puppetmaster_rewards,
        adopted.active().puppetmaster_rewards
    );
    assert_eq!(arrival.puppetmaster_witness.phase(), Phase::Idle);
    assert_eq!(arrival.inventory.count(Item::PuppetmasterTestimony), 0);
    let travelled = adopted.travel(adopted.active(), arrival.clone()).unwrap();
    store.commit(Some(adopted.revision()), &travelled).unwrap();
    let continued = store.load().unwrap().unwrap();
    assert_eq!(continued.active(), arrival);
    restore(continued.active(), true);
    assert_eq!(
        fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|e| e == "bak"))
            .count(),
        1,
        "revisiting an unqualified archive must not migrate the character twice"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn puppetmaster_trial_source_committed_same_serial_provenance_cannot_be_rewritten() {
    let (_, home) = accepted();
    let (_, mut host, paid) = enter_source(home);
    finish(&mut host);
    let won = departure(&host, paid);
    let origin = won.puppetmaster_witness.origin().unwrap();
    assert!(origin.resolution_tick > origin.capture_tick);
    let profile = Profile::new("WitnessImmutable".into()).unwrap();
    let root = temporary("witness-immutable");
    let store = Store::new(&root, &profile).unwrap();
    let journal = Journal::new(&profile, won.clone()).unwrap().first_commit();
    store.commit(None, &journal).unwrap();
    let original = fs::read(store.path()).unwrap();
    let start = PUPPETMASTER_TOOLKIT_SIZE - 8 + ppq::RECORD_SIZE;
    for (offset, value) in [
        (136, origin.resolution_tick - 1),
        (80, origin.population ^ 1),
    ] {
        let mut bytes = won.encode();
        bytes[start + offset..start + offset + 8].copy_from_slice(&value.to_le_bytes());
        rehash(&mut bytes);
        let rewritten = Snapshot::decode(&bytes).unwrap();
        assert_eq!(
            rewritten.puppetmaster_witness.origin().unwrap().serial,
            origin.serial
        );
        assert!(
            journal.checkpoint(rewritten.clone()).is_err(),
            "upsert cannot rewrite a committed origin at offset{offset}"
        );
        // A separate canonical candidate isolates Store's own historical guard.
        let fresh = Journal::new(&profile, rewritten.clone())
            .unwrap()
            .first_commit();
        let candidate = fresh.checkpoint(rewritten.clone()).unwrap();
        assert!(store.commit(Some(journal.revision()), &candidate).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
    }
    fs::remove_dir_all(root).unwrap();
}
