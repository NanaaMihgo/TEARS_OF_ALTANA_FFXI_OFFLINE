//! Chains of Promathia 5-1 The Enduring Tumult of War with Nunyunuwi (27O)
//! through the ordinary Interact and combat commands, with no seeded
//! completion: with Pso'Xja's extended shape in the catalog (the
//! `cop-working-r17` shape) the Stone Door opens a real same-zone fight
//! against Nunyunuwi and his defeat completes 5-1; the line then runs on
//! through 5-2. Also: Nunyunuwi lost by knockout and by time, then won;
//! wrong order; a save that completed 5-1 at the r16 authored outcome
//! staying valid and going on; an r16 save still at 5-1 then needing the
//! fight; r16-catalog and policy-off refusals; tampered records; cold
//! Continues mid-fight and after it. Analytical fixtures:
//! `cop_chapter_five_tests::place` ([`Place::Psoxja`]: the Stone Door, an
//! object session actor, at +4 Z; Nunyunuwi at +10 Z).
use super::cop_chapter_eight_tests::{one_tick_left, visible};
use super::cop_chapter_five_tests::{
    engage, examine, field_logs, fight, fixture, into_spire, mission_logs, pages, place, rested,
    through_five_one, through_four_four, Place,
};
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::cop_missions::{NUNYUNUWI_BATTLEFIELD as TUMULT, STONE_DOOR};
use crate::promathia_zones::{self as pz, ENDURING_TUMULT};

const DOOR: u32 = STONE_DOOR.id;
const NUNYUNUWI: u32 = pz::NUNYUNUWI_FOES[0].id;

/// The r17 shape: the chapter 5 catalog plus Pso'Xja's extended shape.
fn r17(mut h: Authority) -> Authority {
    h.state.cop_psoxja = true;
    h.refresh_task_pages();
    h
}
/// A cold restore of `cp` standing in `at`, with the r17 catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = r17(fixture(true, true));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}
/// A cold restore of `cp` standing in `at`, with the r16 catalog (no
/// extended Pso'Xja).
fn cold_r16(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = fixture(true, true);
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold r16 restore in {at:?}: {e}"));
    h
}
/// A restore of `cp` (saved in `at`) that `h` standing there must refuse,
/// leaving it untouched.
fn refused(mut h: Authority, cp: &Checkpoint, at: Place) -> String {
    place(&mut h, at);
    let untouched = h.checkpoint();
    let error = h.restore(cp.clone()).unwrap_err();
    assert_eq!(h.checkpoint(), untouched);
    error
}
/// 1-1 to 4-4 unseeded in the r17 shape: the line is at 5-1.
fn at_tumult() -> Authority {
    let h = r17(through_four_four(true));
    assert_eq!(h.state.cop.completed(), ENDURING_TUMULT);
    h
}
/// Examine the Stone Door, which must open Nunyunuwi's battlefield.
fn open_door(h: &mut Authority) {
    place(h, Place::Psoxja);
    let offer = pages(h, DOOR);
    assert!(
        offer.iter().any(|l| l.contains("Examine it to enter")),
        "{offer:?}"
    );
    assert!(examine(h));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(TUMULT));
    assert_eq!(field_logs(h).last(), Some(&(TUMULT as u8, Event::Entered)));
    assert_eq!(visible(h, &[NUNYUNUWI]), [true]);
}

#[test]
fn nunyunuwi_is_a_real_fight_that_completes_five_one() {
    let mut h = at_tumult();
    assert!(super::cop_actions::reach(&h.state).psoxja());
    // The walk into Promyvion - Vahzl stays sealed until 5-1.
    let walk = pz::VahzlPassage::PsoxjaToVahzl;
    let blocked = |h: &Authority| {
        pz::vahzl_passage_blocker(
            walk.source_scene(),
            walk.destination_scene(),
            &h.state.cop_battlefields,
            h.state.cop.completed(),
        )
    };
    assert!(blocked(&h).is_some());
    // Nunyunuwi is hidden and untargetable until the door opens his fight.
    place(&mut h, Place::Psoxja);
    assert_eq!(visible(&h, &[NUNYUNUWI]), [false]);
    assert!(!super::cop_chapter_five_tests::send(
        &mut h,
        Command::SelectTarget(Some(NUNYUNUWI))
    ));
    assert!(pages(&h, DOOR)[0].contains("gouges"));
    open_door(&mut h);
    // The door's talk no longer completes 5-1 by itself.
    assert_eq!(h.state.cop.completed(), ENDURING_TUMULT);
    assert!(pages(&h, DOOR)[0].contains("Defeat it"));
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active_index(), Some(TUMULT));
    assert_eq!(h.state.cop.completed(), ENDURING_TUMULT);
    // Mid-fight the wide record holds index 25 open; it Continues cold
    // exactly to the same bytes, twice.
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(&wide[..8], b"FFXIBCF3");
    let packed = u32::from_le_bytes(wide[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, TUMULT as u32 + 1);
    let c = cold(&mid, Place::Psoxja);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(c.checkpoint().cop_battlefields.encode().unwrap(), wide);
    assert_eq!(cold(&c.checkpoint(), Place::Psoxja).checkpoint(), mid);
    assert!(c.state.npc_visible(NUNYUNUWI));
    // His defeat completes 5-1 and unseals the walk.
    fight(&mut h, NUNYUNUWI);
    assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    assert_eq!(field_logs(&h).last(), Some(&(TUMULT as u8, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&ENDURING_TUMULT));
    assert!(h.state.cop_battlefields.won(TUMULT));
    assert_eq!(blocked(&h), None);
    let after = pages(&h, DOOR);
    assert!(after[0].contains("stands open"));
    assert!(after.iter().any(|l| l.contains("Memory Flux")));
    // Nothing reopens; he stays gone.
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.npc_visible(NUNYUNUWI));
    // Just after the fight the save Continues cold exactly, twice.
    let won = h.checkpoint();
    assert_eq!(cold(&won, Place::Psoxja).checkpoint(), won);
    assert_eq!(
        cold(&cold(&won, Place::Psoxja).checkpoint(), Place::Psoxja).checkpoint(),
        won
    );
    // The r16 shape refuses it (it holds Nunyunuwi's win), untouched.
    let e = refused(fixture(true, true), &won, Place::Psoxja);
    assert!(e.contains("Pso'Xja"), "{e}");
    // 5-2 follows as before.
    into_spire(&mut h);
    for f in pz::DESIRES_FOES {
        fight(&mut h, f.id);
    }
    assert_eq!(h.state.cop.completed(), crate::mission_line::THREE_PATHS);
    let done = h.checkpoint();
    let wins = u32::from_le_bytes(
        done.cop_battlefields.encode().unwrap()[8..12]
            .try_into()
            .unwrap(),
    );
    assert_eq!(
        wins,
        0x3ff | (1 << TUMULT),
        "1-1 to 5-2, Nunyunuwi included"
    );
    assert_eq!(cold(&done, Place::VahzlSpire).checkpoint(), done);
}

#[test]
fn nunyunuwi_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_tumult();
    open_door(&mut h);
    // Knocked out: lost, Nunyunuwi hidden again, nothing recorded.
    engage(&mut h, NUNYUNUWI);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(TUMULT as u8, Event::Fell)));
    assert!(!h.state.cop_battlefields.won(TUMULT));
    assert!(!h.state.npc_visible(NUNYUNUWI));
    assert_eq!(h.state.cop.completed(), ENDURING_TUMULT);
    rested(&mut h);
    // Out of time: lost again.
    open_door(&mut h);
    one_tick_left(&mut h);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(TUMULT as u8, Event::TimedOut))
    );
    assert!(!h.state.cop_battlefields.won(TUMULT));
    assert!(!h.state.npc_visible(NUNYUNUWI));
    assert_eq!(h.state.cop.completed(), ENDURING_TUMULT);
    // After both losses the save is at 5-1 with no record and Continues
    // exactly in either shape.
    let lost = h.checkpoint();
    assert_eq!(cold(&lost, Place::Psoxja).checkpoint(), lost);
    assert_eq!(cold_r16(&lost, Place::Psoxja).checkpoint(), lost);
    // The retry wins and completes 5-1.
    open_door(&mut h);
    fight(&mut h, NUNYUNUWI);
    assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
}

#[test]
fn five_one_opens_only_in_order() {
    // Before 5-1 the door is shut, opens nothing, and Nunyunuwi's defeat
    // outside his battlefield does nothing.
    let mut early = r17(super::cop_chapter_five_tests::fixture(true, true));
    place(&mut early, Place::Psoxja);
    assert!(pages(&early, DOOR)[0].contains("does not move"));
    examine(&mut early);
    assert_eq!(early.state.cop_battlefields.active(), None);
    assert_eq!(early.state.cop.completed(), 0);
    super::cop_actions::defeat(&mut early.state, NUNYUNUWI).unwrap();
    assert!(!early.state.cop_battlefields.won(TUMULT));
    assert!(!early.state.npc_visible(NUNYUNUWI));
    // At 5-1 a defeat before the door opens records nothing either.
    let mut h = at_tumult();
    place(&mut h, Place::Psoxja);
    super::cop_actions::defeat(&mut h.state, NUNYUNUWI).unwrap();
    assert!(!h.state.cop_battlefields.won(TUMULT));
    assert_eq!(h.state.cop.completed(), ENDURING_TUMULT);
}

#[test]
fn a_save_that_completed_five_one_at_the_authored_outcome_stays_valid() {
    // The r16 walk: the door completes 5-1 at once (Nunyunuwi waived).
    let mut old = through_five_one();
    assert!(!old.state.cop_battlefields.won(TUMULT));
    place(&mut old, Place::Psoxja);
    let past = old.checkpoint();
    // r17 Continues it exactly, twice, and never asks for Nunyunuwi: the
    // door stands open, opens nothing, and he stays hidden.
    let mut h = cold(&past, Place::Psoxja);
    assert_eq!(h.checkpoint(), past);
    assert_eq!(cold(&h.checkpoint(), Place::Psoxja).checkpoint(), past);
    assert_eq!(cold_r16(&past, Place::Psoxja).checkpoint(), past);
    assert!(pages(&h, DOOR)[0].contains("stands open"));
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.npc_visible(NUNYUNUWI));
    // The line goes on through 5-2 without him, and that save is valid in
    // both shapes.
    into_spire(&mut h);
    for f in pz::DESIRES_FOES {
        fight(&mut h, f.id);
    }
    assert_eq!(h.state.cop.completed(), crate::mission_line::THREE_PATHS);
    let done = h.checkpoint();
    assert!(!done.cop_battlefields.won(TUMULT));
    assert_eq!(cold(&done, Place::VahzlSpire).checkpoint(), done);
    assert_eq!(cold_r16(&done, Place::VahzlSpire).checkpoint(), done);
    // An r16 save still at 5-1 continues in r17 and then needs the fight.
    let at = {
        let mut h = through_four_four(true);
        place(&mut h, Place::Psoxja);
        h.checkpoint()
    };
    let mut next = cold(&at, Place::Psoxja);
    assert_eq!(next.checkpoint(), at);
    open_door(&mut next);
    assert_eq!(next.state.cop.completed(), ENDURING_TUMULT);
    fight(&mut next, NUNYUNUWI);
    assert_eq!(next.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
}

#[test]
fn nunyunuwi_needs_the_extended_psoxja_the_policy_and_agreeing_records() {
    // The r16 catalog keeps the 27G stage: the door completes 5-1 and
    // Nunyunuwi (were he present) never shows.
    let mut r = through_four_four(true);
    place(&mut r, Place::Psoxja);
    assert!(!super::cop_actions::reach(&r.state).psoxja());
    assert!(!pages(&r, DOOR)
        .iter()
        .any(|l| l.contains("Examine it to enter")));
    assert!(examine(&mut r));
    assert_eq!(r.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    assert!(!r.state.npc_visible(NUNYUNUWI));
    assert_eq!(r.state.cop_battlefields.active(), None);
    // Saves only r17 can make: the fight open, and 5-1 won on it.
    let mut h = at_tumult();
    open_door(&mut h);
    let open_save = h.checkpoint();
    fight(&mut h, NUNYUNUWI);
    let won = h.checkpoint();
    for cp in [&open_save, &won] {
        let e = refused(fixture(true, true), cp, Place::Psoxja);
        assert!(e.contains("Pso'Xja"), "{e}");
        let mut off = r17(fixture(true, true));
        off.state.cop_available = false;
        refused(off, cp, Place::Psoxja);
        refused(fixture(false, false), cp, Place::Psoxja);
        assert_eq!(cold(cp, Place::Psoxja).checkpoint(), *cp);
    }
    // Nunyunuwi won with 5-1 still open is a mission that asks for more
    // after its fight (`crate::story_beats`); won before it is refused even
    // in r17.
    let mut early = {
        let mut h = at_tumult();
        place(&mut h, Place::Psoxja);
        h.checkpoint()
    };
    early.cop_battlefields = won.cop_battlefields;
    assert_eq!(early.cop.completed(), ENDURING_TUMULT);
    assert_eq!(cold(&early, Place::Psoxja).checkpoint(), early);
    let mut before = {
        let mut h = r17(fixture(true, true));
        place(&mut h, Place::Psoxja);
        h.checkpoint()
    };
    let mut b = won.cop_battlefields.encode().unwrap();
    b[8..12].copy_from_slice(&(1u32 << TUMULT).to_le_bytes());
    before.cop_battlefields = Ledger::decode(&b).unwrap();
    refused(r17(fixture(true, true)), &before, Place::Psoxja);
    // The builder needs chapter 5 and the policy, before creation.
    assert!(r17(fixture(true, true))
        .with_cop_psoxja(true)
        .is_err_and(|e| e.contains("before creation")));
    let build = |cop: bool, five: bool| {
        use crate::area::{Binding, Definition};
        let z = pz::PSOXJA;
        let world = crate::collision::CollisionWorld::new([
            [[-40., 0., 20.], [40., 0., 80.], [40., 0., 20.]],
            [[-40., 0., 20.], [-40., 0., 80.], [40., 0., 80.]],
        ]);
        let spawn = Vec3::new(-20., 0., 40.);
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: 6720 + u32::from(z.area),
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                spawn,
            )
            .unwrap(),
        );
        Authority::new_area(world, spawn.xz(), z.scene, area)
            .unwrap()
            .with_character_storage()
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(cop)
            .unwrap()
            .with_cop_spires(cop)
            .unwrap()
            .with_cop_chapter_two(cop)
            .unwrap()
            .with_cop_chapter_three(cop)
            .unwrap()
            .with_cop_chapter_four(cop)
            .unwrap()
            .with_cop_chapter_five(cop && five)
            .unwrap()
    };
    assert!(build(true, false)
        .with_cop_psoxja(true)
        .is_err_and(|e| e.contains("chapter 5")));
    assert!(build(false, false).with_cop_psoxja(true).is_err());
    let on = build(true, true).with_cop_psoxja(true).unwrap();
    assert!(on.state.cop_psoxja && super::cop_actions::reach(&on.state).psoxja());
    assert!(
        !build(true, true)
            .with_cop_psoxja(false)
            .unwrap()
            .state
            .cop_psoxja
    );
    // Policy off at 5-1: no pages, nothing opens.
    let mut off = at_tumult();
    off.state.cop_available = false;
    place(&mut off, Place::Psoxja);
    assert!(pages(&off, DOOR).is_empty());
    examine(&mut off);
    assert_eq!(off.state.cop_battlefields.active(), None);
    assert_eq!(off.state.cop.completed(), ENDURING_TUMULT);
}
