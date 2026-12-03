//! Chains of Promathia 7-4 Calm Before the Storm with Dalham (27L) through
//! the ordinary Interact and combat commands with no seeded completion: with
//! Bibiki Bay in the catalog (the `cop-working-r14` shape) 7-4 needs
//! Boggelmann, the Cryptonberries and Dalham, any order, and the line still
//! runs from 1-1 to the finished Dawn. Also: Dalham lost by knockout and by
//! time, then won; wrong order; a save that completed 7-4 without Dalham
//! (r13 and earlier) staying valid and finishing the line; r13-catalog and
//! policy-off refusals; cold Continues mid-fight, mid-7-4 and finished.
//! Analytical fixtures: `cop_chapter_five_tests::place` ([`Place::Bibiki`]:
//! the "???" at -6 X, Dalham at +10 Z).
use super::cop_chapter_eight_tests::{one_tick_left, visible, with_eight};
use super::cop_chapter_five_tests::{
    field_logs, fight, fixture, mission_logs, pages, place, rested, Place,
};
use super::cop_chapters_six_seven_tests::{
    at_six_one, feared_to_seven_three, into_feared, open, use_at, with_six,
};
use super::cop_dawn_tests::{settle, through_eight_three, with_dawn};
use super::cop_three_paths_tests::{status, with_paths};
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::cop_missions::{
    BOGGELMANN_BATTLEFIELD, BOGGELMANN_ENTRANCE, CID, CID_BIBIKI_LINE, CRYPTONBERRY_BATTLEFIELD,
    CRYPTONBERRY_ENTRANCE, DALHAM_BATTLEFIELD, DALHAM_ENTRANCE, DAWN, WARRIORS_PATH_BATTLEFIELD,
    WARRIORS_PATH_ENTRANCE,
};
use crate::mission_line::{self as ml, CALM_BEFORE_THE_STORM as CALM};
use crate::promathia_zones as pz;

const ENTRANCE: u32 = DALHAM_ENTRANCE.id;
const DALHAM: u32 = pz::DALHAM_FOES[0].id;
const BOGGELMANN: u32 = pz::BOGGELMANN_FOES[0].id;
const TENZEN: u32 = pz::TENZEN_FOES[0].id;
const CRYPTONBERRIES: [u32; 4] = [
    pz::CRYPTONBERRY_FOES[0].id,
    pz::CRYPTONBERRY_FOES[1].id,
    pz::CRYPTONBERRY_FOES[2].id,
    pz::CRYPTONBERRY_FOES[3].id,
];

/// The r13 shape: every capability up to the Dawn policy, no Bibiki Bay.
fn r13(h: Authority) -> Authority {
    with_dawn(with_eight(with_six(h)))
}
/// The r14 shape: r13 plus Bibiki Bay.
pub(super) fn r14(h: Authority) -> Authority {
    let mut h = r13(h);
    h.state.cop_bibiki = true;
    h.refresh_task_pages();
    h
}
/// A cold restore of `cp` standing in `at`, with the r14 catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = r14(with_paths(fixture(true, true)));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}
/// A cold restore of `cp` standing in `at`, with the r13 catalog.
fn cold_r13(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = r13(with_paths(fixture(true, true)));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold r13 restore in {at:?}: {e}"));
    h
}
/// 1-1 to 7-3 unseeded (the 27I walk) in `shape`: the line is at 7-4.
pub(super) fn at_calm(shape: fn(Authority) -> Authority) -> Authority {
    walked!("at_calm", shape as usize, || {
        let mut h = shape(at_six_one());
        into_feared(&mut h);
        feared_to_seven_three(&mut h);
        assert_eq!(h.state.cop.completed(), CALM);
        h
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Fight {
    Dalham,
    Boggelmann,
    Cryptonberries,
}
/// Open one 7-4 fight at its entrance and win it.
pub(super) fn win(h: &mut Authority, f: Fight) {
    match f {
        Fight::Dalham => {
            open(h, Place::Bibiki, ENTRANCE, DALHAM_BATTLEFIELD);
            assert_eq!(visible(h, &[DALHAM]), [true]);
            fight(h, DALHAM);
            assert!(!h.state.npc_visible(DALHAM));
        }
        Fight::Boggelmann => {
            open(
                h,
                Place::Misareaux,
                BOGGELMANN_ENTRANCE.id,
                BOGGELMANN_BATTLEFIELD,
            );
            fight(h, BOGGELMANN);
        }
        Fight::Cryptonberries => {
            open(
                h,
                Place::Carpenters,
                CRYPTONBERRY_ENTRANCE.id,
                CRYPTONBERRY_BATTLEFIELD,
            );
            for id in CRYPTONBERRIES {
                fight(h, id);
            }
        }
    }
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

/// The checkpoint of `h` standing in `at` (restores must stand there too).
fn save(h: &mut Authority, at: Place) -> Checkpoint {
    place(h, at);
    h.checkpoint()
}

#[test]
fn promathia_walkthrough_one_one_to_the_finished_line_with_dalham_real() {
    let mut h = at_calm(r14);
    // Cid names Dalham and the way to Bibiki Bay where it is in the catalog.
    place(&mut h, Place::Metalworks);
    assert_eq!(pages(&h, CID.id).last().unwrap(), CID_BIBIKI_LINE);
    assert_eq!(status(&h), "Chains of Promathia: Calm Before the Storm.");
    // Dalham is hidden until his "???" opens the battlefield.
    place(&mut h, Place::Bibiki);
    assert_eq!(visible(&h, &[DALHAM]), [false]);
    assert!(pages(&h, ENTRANCE)[0].contains("against Dalham"));
    // The two 27I fights no longer complete 7-4 on their own (the fights'
    // lines may scroll the 64-line log past 7-3's entry).
    assert_eq!(mission_logs(&h).last(), Some(&ml::FIRE_IN_THE_EYES));
    win(&mut h, Fight::Cryptonberries);
    win(&mut h, Fight::Boggelmann);
    assert_eq!(h.state.cop.completed(), CALM);
    assert!(!mission_logs(&h).contains(&CALM));
    assert!(status(&h).contains("Calm Before the Storm."));
    // That mid-7-4 save Continues cold exactly, twice.
    place(&mut h, Place::Bibiki);
    let mid = h.checkpoint();
    assert_eq!(cold(&mid, Place::Bibiki).checkpoint(), mid);
    assert_eq!(
        cold(&cold(&mid, Place::Bibiki).checkpoint(), Place::Bibiki).checkpoint(),
        mid
    );
    // The third win completes 7-4.
    win(&mut h, Fight::Dalham);
    assert_eq!(h.state.cop.completed(), ml::WARRIORS_PATH);
    assert_eq!(mission_logs(&h).last(), Some(&CALM));
    assert_eq!(
        field_logs(&h).last(),
        Some(&(DALHAM_BATTLEFIELD as u8, Event::Won))
    );
    assert!(pages(&h, ENTRANCE)[0].contains("Dalham is gone"));
    // Nothing reopens.
    use_at(&mut h, ENTRANCE);
    assert_eq!(h.state.cop_battlefields.active(), None);
    // 7-5, chapter 8 and Dawn: the line finishes.
    open(
        &mut h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    fight(&mut h, TENZEN);
    assert_eq!(h.state.cop.completed(), ml::GARDEN_OF_ANTIQUITY);
    through_eight_three(&mut h);
    assert_eq!(h.state.cop.completed(), DAWN);
    open(
        &mut h,
        Place::RuHmetDawn,
        crate::cop_missions::DAWN_ENTRANCE.id,
        crate::cop_missions::DAWN_BATTLEFIELD,
    );
    settle(&mut h);
    assert!(h.state.cop.finished());
    // All 25 battlefields won; the finished line Continues cold exactly.
    let done = h.checkpoint();
    let fields = done.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x1ff_ffff
    );
    let first = cold(&done, Place::RuHmetDawn);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        first.checkpoint().cop_battlefields.encode().unwrap(),
        fields
    );
    assert_eq!(cold(&first.checkpoint(), Place::RuHmet).checkpoint(), done);
    // The r13 shape refuses it (it holds Dalham's win), untouched.
    let e = refused(
        r13(with_paths(fixture(true, true))),
        &done,
        Place::RuHmetDawn,
    );
    assert!(e.contains("Bibiki Bay"), "{e}");
}

#[test]
fn calm_before_the_storm_needs_all_three_fights_in_any_order() {
    let base = save(&mut at_calm(r14), Place::Bibiki);
    for order in [
        [Fight::Dalham, Fight::Boggelmann, Fight::Cryptonberries],
        [Fight::Boggelmann, Fight::Dalham, Fight::Cryptonberries],
        [Fight::Cryptonberries, Fight::Boggelmann, Fight::Dalham],
    ] {
        let mut h = cold(&base, Place::Bibiki);
        for (i, f) in order.into_iter().enumerate() {
            win(&mut h, f);
            let expected = if i == 2 { ml::WARRIORS_PATH } else { CALM };
            assert_eq!(h.state.cop.completed(), expected, "{order:?} after {f:?}");
            // Every partial state is consistent and Continues cold exactly.
            let cp = save(&mut h, Place::Bibiki);
            assert_eq!(cold(&cp, Place::Bibiki).checkpoint(), cp, "{order:?}");
        }
        assert!([
            BOGGELMANN_BATTLEFIELD,
            CRYPTONBERRY_BATTLEFIELD,
            DALHAM_BATTLEFIELD
        ]
        .iter()
        .all(|i| h.state.cop_battlefields.won(*i)));
    }
    // Wrong order: before 7-4 the "???" is dormant and opens nothing; while
    // another 7-4 fight is open it refuses; Dalham's defeat outside his
    // battlefield does nothing.
    let mut early = at_six_one();
    early = r14(early);
    place(&mut early, Place::Bibiki);
    assert!(!pages(&early, ENTRANCE)[0].contains("Examine it to enter"));
    use_at(&mut early, ENTRANCE);
    assert_eq!(early.state.cop_battlefields.active(), None);
    super::cop_actions::defeat(&mut early.state, DALHAM).unwrap();
    assert!(!early.state.cop_battlefields.won(DALHAM_BATTLEFIELD));
    let mut busy = cold(&base, Place::Bibiki);
    open(
        &mut busy,
        Place::Misareaux,
        BOGGELMANN_ENTRANCE.id,
        BOGGELMANN_BATTLEFIELD,
    );
    place(&mut busy, Place::Bibiki);
    assert!(pages(&busy, ENTRANCE)[0].contains("Another battlefield"));
    use_at(&mut busy, ENTRANCE);
    assert_eq!(
        busy.state.cop_battlefields.active_index(),
        Some(BOGGELMANN_BATTLEFIELD)
    );
    assert!(!busy.state.npc_visible(DALHAM));
}

#[test]
fn dalham_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_calm(r14);
    open(&mut h, Place::Bibiki, ENTRANCE, DALHAM_BATTLEFIELD);
    // Mid-fight the wide record holds index 24 open; it Continues cold
    // exactly to the same bytes.
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(&wide[..8], b"FFXIBCF3");
    let packed = u32::from_le_bytes(wide[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, DALHAM_BATTLEFIELD as u32 + 1);
    let c = cold(&mid, Place::Bibiki);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(c.checkpoint().cop_battlefields.encode().unwrap(), wide);
    assert!(c.state.npc_visible(DALHAM));
    // Knocked out: lost, Dalham hidden again, nothing recorded.
    super::cop_chapter_five_tests::engage(&mut h, DALHAM);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(DALHAM_BATTLEFIELD as u8, Event::Fell))
    );
    assert!(!h.state.cop_battlefields.won(DALHAM_BATTLEFIELD));
    assert!(!h.state.npc_visible(DALHAM));
    rested(&mut h);
    // Out of time: lost again.
    open(&mut h, Place::Bibiki, ENTRANCE, DALHAM_BATTLEFIELD);
    one_tick_left(&mut h);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(DALHAM_BATTLEFIELD as u8, Event::TimedOut))
    );
    assert!(!h.state.cop_battlefields.won(DALHAM_BATTLEFIELD));
    assert_eq!(h.state.cop.completed(), CALM);
    // The retry wins; 7-4 still waits for the other two.
    win(&mut h, Fight::Dalham);
    assert!(h.state.cop_battlefields.won(DALHAM_BATTLEFIELD));
    assert_eq!(h.state.cop.completed(), CALM);
    win(&mut h, Fight::Boggelmann);
    assert_eq!(h.state.cop.completed(), CALM);
    win(&mut h, Fight::Cryptonberries);
    assert_eq!(h.state.cop.completed(), ml::WARRIORS_PATH);
}

#[test]
fn a_save_that_completed_seven_four_without_dalham_stays_valid() {
    // The r13 walk: 7-4 completes on its two 27I wins (Dalham waived).
    let mut old = at_calm(r13);
    place(&mut old, Place::Metalworks);
    assert_ne!(pages(&old, CID.id).last().unwrap(), CID_BIBIKI_LINE);
    win(&mut old, Fight::Boggelmann);
    assert_eq!(old.state.cop.completed(), CALM);
    let one = old.checkpoint();
    win(&mut old, Fight::Cryptonberries);
    assert_eq!(old.state.cop.completed(), ml::WARRIORS_PATH);
    assert!(!old.state.cop_battlefields.won(DALHAM_BATTLEFIELD));
    place(&mut old, Place::Den);
    let past = old.checkpoint();
    // r14 Continues it exactly, twice, and never asks for Dalham: his "???"
    // is quiet and opens nothing, and the line finishes without him.
    let mut h = cold(&past, Place::Den);
    assert_eq!(h.checkpoint(), past);
    assert_eq!(cold(&h.checkpoint(), Place::Den).checkpoint(), past);
    assert_eq!(cold_r13(&past, Place::Den).checkpoint(), past);
    place(&mut h, Place::Bibiki);
    assert!(pages(&h, ENTRANCE)[0].contains("Dalham is gone"));
    use_at(&mut h, ENTRANCE);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.npc_visible(DALHAM));
    open(
        &mut h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    fight(&mut h, TENZEN);
    through_eight_three(&mut h);
    open(
        &mut h,
        Place::RuHmetDawn,
        crate::cop_missions::DAWN_ENTRANCE.id,
        crate::cop_missions::DAWN_BATTLEFIELD,
    );
    settle(&mut h);
    assert!(h.state.cop.finished());
    let done = h.checkpoint();
    assert!(!done.cop_battlefields.won(DALHAM_BATTLEFIELD));
    assert_eq!(
        u32::from_le_bytes(
            done.cop_battlefields.encode().unwrap()[8..12]
                .try_into()
                .unwrap()
        ),
        0xff_ffff
    );
    // Finished without Dalham: valid and exact in both shapes.
    assert_eq!(cold(&done, Place::RuHmetDawn).checkpoint(), done);
    assert_eq!(cold_r13(&done, Place::RuHmet).checkpoint(), done);
    // An r13 save in the middle of 7-4 (Boggelmann only) continues in r14
    // and then needs the other two fights, Dalham included.
    let mut mid = cold(&one, Place::Misareaux);
    assert_eq!(mid.checkpoint(), one);
    win(&mut mid, Fight::Cryptonberries);
    assert_eq!(mid.state.cop.completed(), CALM);
    win(&mut mid, Fight::Dalham);
    assert_eq!(mid.state.cop.completed(), ml::WARRIORS_PATH);
}

#[test]
fn dalham_needs_bibiki_bay_the_policy_and_agreeing_records() {
    // The r13 catalog keeps the 27I rule and text; the "???" (were it
    // present) neither speaks nor opens.
    let mut r = at_calm(r13);
    place(&mut r, Place::Bibiki);
    assert!(pages(&r, ENTRANCE).is_empty());
    use_at(&mut r, ENTRANCE);
    assert_eq!(r.state.cop_battlefields.active(), None);
    assert!(!r.state.npc_visible(DALHAM));
    // Saves only r14 can make: Dalham open, Dalham won mid-7-4, both 27I
    // wins with 7-4 open, and 7-4 complete with Dalham's win.
    let mut h = at_calm(r14);
    open(&mut h, Place::Bibiki, ENTRANCE, DALHAM_BATTLEFIELD);
    let open_save = h.checkpoint();
    fight(&mut h, DALHAM);
    let dalham_won = h.checkpoint();
    let mut both = cold(&save(&mut at_calm(r14), Place::Bibiki), Place::Bibiki);
    win(&mut both, Fight::Boggelmann);
    win(&mut both, Fight::Cryptonberries);
    let both_won = save(&mut both, Place::Bibiki);
    win(&mut h, Fight::Boggelmann);
    win(&mut h, Fight::Cryptonberries);
    let complete = save(&mut h, Place::Bibiki);
    assert_eq!(complete.cop.completed(), ml::WARRIORS_PATH);
    for cp in [&open_save, &dalham_won, &both_won, &complete] {
        let e = refused(r13(with_paths(fixture(true, true))), cp, Place::Bibiki);
        assert!(e.contains("Bibiki Bay"), "{e}");
        let mut off = r14(with_paths(fixture(true, true)));
        off.state.cop_available = false;
        refused(off, cp, Place::Bibiki);
        refused(fixture(false, false), cp, Place::Bibiki);
        assert_eq!(cold(cp, Place::Bibiki).checkpoint(), *cp);
    }
    // Tampered: Dalham won before 7-4, or with 7-4 complete but the 27I
    // wins missing, is refused even in r14.
    let mut early = save(&mut r14(at_six_one()), Place::Bibiki);
    let mut b = complete.cop_battlefields.encode().unwrap();
    b[8..12].copy_from_slice(&(((1u32 << 13) - 1) | (1 << DALHAM_BATTLEFIELD)).to_le_bytes());
    early.cop_battlefields = Ledger::decode(&b).unwrap();
    refused(r14(with_paths(fixture(true, true))), &early, Place::Bibiki);
    let mut short = complete.clone();
    let mut b = complete.cop_battlefields.encode().unwrap();
    let wins = u32::from_le_bytes(b[8..12].try_into().unwrap()) & !(1 << BOGGELMANN_BATTLEFIELD);
    b[8..12].copy_from_slice(&wins.to_le_bytes());
    short.cop_battlefields = Ledger::decode(&b).unwrap();
    refused(r14(with_paths(fixture(true, true))), &short, Place::Bibiki);
    // The builder needs chapters 6 and 7 and the policy, before creation.
    assert!(with_six(with_paths(fixture(true, true)))
        .with_cop_bibiki(true)
        .is_err_and(|e| e.contains("before creation")));
    let build = |cop: bool| {
        use crate::area::{Binding, Definition};
        let z = pz::BIBIKI_BAY;
        let world = crate::collision::CollisionWorld::new([
            [[100., 28., 220.], [140., 28., 260.], [140., 28., 220.]],
            [[100., 28., 220.], [100., 28., 260.], [140., 28., 260.]],
        ]);
        let spawn = Vec3::new(116., 28., 236.);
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
    };
    assert!(build(true)
        .with_cop_bibiki(true)
        .is_err_and(|e| e.contains("chapters 1 to 7")));
    let six = |cop: bool| {
        build(cop)
            .with_cop_spires(cop)
            .unwrap()
            .with_cop_chapter_two(cop)
            .unwrap()
            .with_cop_chapter_three(cop)
            .unwrap()
            .with_cop_chapter_four(cop)
            .unwrap()
            .with_cop_chapter_five(cop)
            .unwrap()
            .with_cop_louverance(cop)
            .unwrap()
            .with_cop_three_paths(cop)
            .unwrap()
            .with_cop_chapters_six_seven(cop)
            .unwrap()
    };
    assert!(six(false).with_cop_bibiki(true).is_err());
    let on = six(true).with_cop_bibiki(true).unwrap();
    assert!(on.state.cop_bibiki && super::cop_actions::reach(&on.state).bibiki());
    assert!(!six(true).with_cop_bibiki(false).unwrap().state.cop_bibiki);
    // Policy off at 7-4: no pages, nothing opens.
    let mut off = at_calm(r14);
    off.state.cop_available = false;
    place(&mut off, Place::Bibiki);
    assert!(pages(&off, ENTRANCE).is_empty());
    use_at(&mut off, ENTRANCE);
    assert_eq!(off.state.cop_battlefields.active(), None);
}
