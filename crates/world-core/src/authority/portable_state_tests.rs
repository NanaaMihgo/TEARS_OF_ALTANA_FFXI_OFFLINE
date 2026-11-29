//! Portable handles must isolate every candidate write, including paid clocks
//! and exact body lives. These use the existing actual paid Foe prerequisite.
use super::*;

#[test]
fn portable_checkpoint_clone_shares_immutable_payload_and_detaches_on_write() {
    let (h, key) = bard_sleep_tests::sleeping();
    let original = h.checkpoint();
    let saved = original.clone();
    let mut candidate = original.clone();
    assert!(std::ptr::eq(original.data(), candidate.data()));
    assert!(original.bard_effects.sleep(key) > 0);
    let old_heading = original.heading;
    candidate.heading = old_heading + 0.25;
    assert!(!std::ptr::eq(original.data(), candidate.data()));
    assert_eq!(original, saved);
    assert_eq!(h.checkpoint(), saved);
    assert_eq!(candidate.heading, old_heading + 0.25);
    assert_eq!(candidate.bard_effects, original.bard_effects);
    assert_eq!(candidate.bard_runtime, original.bard_runtime);
    assert_eq!(candidate.pets, original.pets);
    assert_eq!(candidate.area_combat, original.area_combat);

    // Even the mutable payload accessor detaches before exposing any field.
    let mut second = original.clone();
    let data = second.data_mut();
    data.health.hp = data.health.hp.saturating_sub(1);
    assert_eq!(original, saved);
    assert_ne!(second.health, original.health);
    assert_eq!(second.bard_effects, original.bard_effects);
}

#[test]
fn portable_preflight_failure_and_successful_restore_keep_saved_paid_state_isolated() {
    let (mut live, key) = bard_sleep_tests::sleeping();
    let saved = live.checkpoint();
    let saved_value = saved.clone();
    let mut invalid = saved.clone();
    invalid.health.hp = u16::MAX;
    let invalid_value = invalid.clone();
    assert!(live.preflight_restore(invalid.clone()).is_err());
    assert_eq!(invalid, invalid_value);
    assert_eq!(saved, saved_value);
    assert_eq!(live.checkpoint(), saved_value);

    live.preflight_restore(saved.clone()).unwrap();
    assert_eq!(live.checkpoint(), saved_value);
    let mut cold = bard_sleep_tests::fixture(true);
    cold.restore(saved.clone()).unwrap();
    assert_eq!(cold.checkpoint(), saved_value);
    assert_eq!(
        cold.state.bard_effects.sleep(key),
        saved.bard_effects.sleep(key)
    );
    cold.advance(1. / 60.).unwrap();
    live.advance(1. / 60.).unwrap();
    assert_eq!(cold.checkpoint(), live.checkpoint());
    assert_ne!(cold.checkpoint(), saved_value);
    assert_eq!(saved, saved_value);
    assert_eq!(invalid, invalid_value);
}

#[test]
fn portable_mixed_history_is_carried_and_cannot_be_erased_by_predecessor_restore() {
    let (mut live, _) = bard_sleep_tests::sleeping();
    let predecessor = live.checkpoint();
    assert!(!predecessor.mixed.used());
    let rounds = live.state.combat_rounds();
    let area = live.state.area.as_ref().unwrap();
    let world = (area.binding().scene, area.identity());
    let legacy = crate::native_tp::Legacy {
        career: live.state.career,
        samurai: &live.state.samurai,
        dark_magic: &live.state.dark_magic,
    };
    let mut tp = crate::native_tp::Book::default();
    tp.adopt_checked(
        crate::native_tp::Context {
            world,
            owners: &rounds,
        },
        legacy,
    )
    .unwrap();
    live.state.mixed.tp = tp;
    let retained = live.checkpoint();
    assert!(retained.mixed.used());
    assert_eq!(retained.mixed, live.state.mixed);
    let mut candidate = retained.clone();
    candidate.mixed.tp.depart();
    assert!(candidate.mixed.used());
    assert_eq!(candidate.mixed.tp.world(), None);
    assert_eq!(retained.mixed.tp.world(), Some(world));
    assert_eq!(live.checkpoint(), retained);
    // Ordinary departure is now a staged settlement over a copy: the outgoing
    // record keeps used-empty history with explicit TP departure, and the
    // live authority is unchanged until the host publishes travel.
    let departed = live.pet_departure_checkpoint().unwrap();
    assert!(departed.mixed.used());
    assert_eq!(departed.mixed.tp.world(), None);
    assert_eq!(live.checkpoint(), retained);
    // Recovery still requires a defeated character.
    assert!(live.recovered_checkpoint().is_err());
    assert_eq!(live.checkpoint(), retained);

    // An earlier unused record can never erase live used history.
    assert!(live.preflight_restore(predecessor.clone()).is_err());
    assert!(live.restore(predecessor.clone()).is_err());
    assert_eq!(live.checkpoint(), retained);
    // Used history restores into its actual loaded area and advances exactly
    // like the live authority (core cold Continue).
    let mut cold = bard_sleep_tests::fixture(true);
    cold.preflight_restore(retained.clone()).unwrap();
    cold.restore(retained.clone()).unwrap();
    assert_eq!(cold.checkpoint(), retained);
    let mut twin = live.clone();
    cold.advance(1. / 60.).unwrap();
    twin.advance(1. / 60.).unwrap();
    assert_eq!(cold.checkpoint(), twin.checkpoint());
    assert_eq!(live.checkpoint(), retained);
    assert_eq!(retained.mixed.tp.world(), Some(world));
    let mut cold = bard_sleep_tests::fixture(true);
    cold.restore(predecessor.clone()).unwrap();
    assert_eq!(cold.checkpoint(), predecessor);
}

#[test]
fn portable_checked_pup_failure_rolls_back_command_and_frame_owners() {
    let (mut live, _) = bard_sleep_tests::sleeping();
    let world = {
        let area = live.state.area.as_ref().unwrap();
        (area.binding().scene, area.identity())
    };
    let absent = include_str!("../../content/campaign/enemies.txt")
        .lines()
        .find_map(|line| {
            let mut words = line.split_whitespace();
            (words.next()? == "spawn").then_some(())?;
            words.next()?;
            let id = u32::from_str_radix(words.next()?.strip_prefix("0x")?, 16).ok()?;
            live.state.round_for_actor(id).is_none().then_some(id)
        })
        .unwrap();
    crate::enemies::builtin().unwrap().actor(absent).unwrap();
    live.state.puppetmaster_feedback.adopt();
    live.state.puppetmaster_feedback.scene = world.0;
    live.state.puppetmaster_feedback.population = world.1;
    live.state
        .puppetmaster_feedback
        .allocate(crate::pets::Target::Enemy(absent))
        .unwrap();
    // Deliberately malformed allocator history forces a structural failure in
    // late reconciliation, after TogglePause has already changed the candidate.
    live.state.puppetmaster_feedback.next_epoch = 0;
    let before = live.checkpoint();
    let sequence = live.next_sequence();
    let accumulator = live.accumulator;
    let movement = live.movement;
    let yaw = live.yaw;
    let paused = live.state.paused;
    assert!(live
        .request(Request {
            sequence,
            command: Command::TogglePause
        })
        .is_err());
    assert_eq!(live.checkpoint(), before);
    assert_eq!(live.state.paused, paused);
    assert_eq!(live.next_sequence(), sequence);
    assert_eq!(live.accumulator, accumulator);
    assert_eq!(live.movement, movement);
    assert_eq!(live.yaw, yaw);
    assert!(live.advance(1. / 60.).is_err());
    assert_eq!(live.checkpoint(), before);
    assert_eq!(live.next_sequence(), sequence);
    assert_eq!(live.accumulator, accumulator);
    assert_eq!(live.movement, movement);
    assert_eq!(live.yaw, yaw);
}
