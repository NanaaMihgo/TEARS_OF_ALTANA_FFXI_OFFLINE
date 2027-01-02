//! Chains of Promathia 5-3 Three Paths, Louverance's path (27H), through the
//! ordinary Interact and combat commands with no seeded completion: 1-1 to
//! 5-2 as in 27G (every speaker, every fight real), then Louverance in Oldton
//! Movalpolos, the Moblin Showman's operating lever in Newton Movalpolos and
//! A Century of Hardship as a real fight in Mine Shaft #2716 (opened at
//! Oldton's Rusty Lever) against Movamuq, Chekochuk, Trikotrak, Swipostik and
//! Bugbby; then the stop at 5-3, which retail completes only with all three
//! paths. Losses (knockout, time), wrong order, policy and catalog refusals,
//! tampered path records and cold restores (mid-fight, at the stop) are
//! covered too. The analytical fixtures are the 27G ones
//! (`cop_chapter_five_tests`): Louverance and the Showman at +2 X, the Rusty
//! Lever at +4 Z, the Mine Shaft opponents from +10 Z, 8 m apart.
use super::cop_chapter_five_tests::{
    area, engage, examine, field_logs, fight, fixture, into_spire, mission_logs, pages, place,
    rested, talk_at, through_five_one, wake, Place,
};
use super::test_walks::walked;
use super::*;
use crate::battlefield::Event;
use crate::cop_missions::{
    Reach, CENTURY_BATTLEFIELD, CENTURY_ENTRANCE, LOUVERANCE, MOBLIN_SHOWMAN, PATHS_NOTE,
    THREE_PATHS, UNAVAILABLE_NOTE,
};
use crate::mission_line::{LOUVERANCE_LEVER, LOUVERANCE_MET, LOUVERANCE_PATH};
use crate::promathia_zones::{self as pz, ShaftPassage};

const CENTURY: usize = CENTURY_BATTLEFIELD;
pub(super) const FOES: [u32; 5] = [
    pz::CENTURY_FOES[0].id,
    pz::CENTURY_FOES[1].id,
    pz::CENTURY_FOES[2].id,
    pz::CENTURY_FOES[3].id,
    pz::CENTURY_FOES[4].id,
];

pub(super) fn path_logs(h: &Authority) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::PromathiaPath(bit) => Some(bit),
            _ => None,
        })
        .collect()
}

/// The r8 shape: every chapter and Louverance's path.
fn with_path(mut h: Authority) -> Authority {
    h.state.cop_louverance = true;
    h.refresh_task_pages();
    h
}

/// 1-1 to 5-2 unseeded (the 27G walk), in a catalog with Louverance's path.
fn at_three_paths() -> Authority {
    walked!("at_three_paths", || {
        let mut h = with_path(through_five_one());
        into_spire(&mut h);
        for f in pz::DESIRES_FOES {
            fight(&mut h, f.id);
        }
        assert_eq!(h.state.cop.completed(), THREE_PATHS);
        h
    })
}

/// A cold restore of `cp` standing in `at`, with the r8 catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = with_path(fixture(true, true));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// Louverance, then the Showman's lever.
pub(super) fn with_lever(h: &mut Authority) {
    place(h, Place::Oldton);
    assert!(talk_at(h, 1.));
    place(h, Place::Newton);
    assert!(talk_at(h, 1.));
    assert!(h.state.cop.has(LOUVERANCE_MET | LOUVERANCE_LEVER));
}

/// The Rusty Lever opens A Century of Hardship; the host carries the player
/// into Mine Shaft #2716, where all five opponents are woken on arrival.
pub(super) fn into_shaft(h: &mut Authority) {
    place(h, Place::Oldton);
    assert!(pages(h, CENTURY_ENTRANCE.id)[0].contains("Examine it to descend"));
    assert!(examine(h));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(CENTURY));
    assert_eq!(
        pz::shaft_transfer(area(h), h.state.player.position, &h.state.cop_battlefields),
        Some(ShaftPassage::OldtonToShaft)
    );
    place(h, Place::Shaft);
    wake(h);
    for id in FOES {
        assert!(h.state.npc_visible(id), "{id:#010x}");
    }
    assert_eq!(
        pz::shaft_transfer(area(h), h.state.player.position, &h.state.cop_battlefields),
        None
    );
}

#[test]
fn promathia_walkthrough_one_one_to_the_louverance_stop_unseeded() {
    let mut h = at_three_paths();
    assert_eq!(
        crate::cop_missions::status(h.state.cop, super::cop_actions::reach(&h.state)),
        "Chains of Promathia: Three Paths."
    );
    // The moblins are hidden until A Century of Hardship opens.
    place(&mut h, Place::Shaft);
    for id in FOES {
        assert!(!h.state.npc_visible(id));
    }
    // Louverance sets the path out (once); his bit is all that changes.
    place(&mut h, Place::Oldton);
    assert!(pages(&h, LOUVERANCE.id)[0].contains("light of Vahzl"));
    assert!(pages(&h, CENTURY_ENTRANCE.id)[0].contains("needs its operating lever"));
    let before = h.checkpoint();
    assert!(talk_at(&mut h, 1.) && talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.branches(), LOUVERANCE_MET);
    assert_eq!(h.state.cop.completed(), THREE_PATHS);
    assert_eq!(h.state.key_items, before.key_items);
    assert_eq!(h.state.cop_battlefields, before.cop_battlefields);
    assert_eq!(path_logs(&h), [LOUVERANCE_MET]);
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line();
    assert!(line.contains("Louverance sends you"), "{line}");
    assert!(pages(&h, LOUVERANCE.id)
        .iter()
        .any(|l| l.contains("Newton Movalpolos")));
    // The Moblin Showman hands over the operating lever.
    place(&mut h, Place::Newton);
    assert!(pages(&h, MOBLIN_SHOWMAN.id)[0].contains("Showman has"));
    assert!(talk_at(&mut h, 1.));
    assert!(!talk_at(&mut h, 1.) || h.state.cop.has(LOUVERANCE_LEVER));
    assert_eq!(h.state.cop.branches(), LOUVERANCE_MET | LOUVERANCE_LEVER);
    assert_eq!(path_logs(&h), [LOUVERANCE_MET, LOUVERANCE_LEVER]);
    // The COP1 record carries the bits; the ledger stays BCF2.
    let cop = h.state.cop.encode().unwrap();
    assert_eq!((cop[8], cop[9], cop[10]), (THREE_PATHS, 0b011, 0));
    // A Century of Hardship, five real defeats in any order.
    into_shaft(&mut h);
    for id in [FOES[4], FOES[0], FOES[2]] {
        fight(&mut h, id);
        assert!(!h.state.cop.has(LOUVERANCE_PATH));
    }
    // Mid-fight, a cold Continue is exact, twice, and keeps the defeats.
    let mid = h.checkpoint();
    let mut c = cold(&mid, Place::Shaft);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(cold(&c.checkpoint(), Place::Shaft).checkpoint(), mid);
    assert!(!c.state.npc_visible(FOES[4]) && c.state.npc_visible(FOES[1]));
    fight(&mut c, FOES[1]);
    fight(&mut c, FOES[3]);
    fight(&mut h, FOES[3]);
    fight(&mut h, FOES[1]);
    for x in [&h, &c] {
        assert!(x.state.cop_battlefields.won(CENTURY));
        assert!(x.state.cop.has(LOUVERANCE_PATH));
        assert_eq!(x.state.cop.completed(), THREE_PATHS, "5-3 stays open");
        assert_eq!(x.state.cop_battlefields.active(), None);
    }
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert_eq!(field_logs(&h).last(), Some(&(CENTURY as u8, Event::Won)));
    assert!(
        !mission_logs(&h).contains(&THREE_PATHS),
        "5-3 did not complete"
    );
    let fields = h.state.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF2");
    assert_eq!(
        u16::from_le_bytes([fields[14], fields[15]]),
        0b111_1111_1111
    );
    // Out of the shaft, the host leads back to the Rusty Lever.
    assert_eq!(
        pz::shaft_transfer(area(&h), h.state.player.position, &h.state.cop_battlefields),
        Some(ShaftPassage::ShaftToOldton)
    );
    // The line stops at 5-3 and says why; nothing opens twice.
    let status = crate::cop_missions::status(h.state.cop, super::cop_actions::reach(&h.state));
    assert!(status.contains("Three Paths (unavailable)"), "{status}");
    assert!(status.contains(PATHS_NOTE), "{status}");
    place(&mut h, Place::Oldton);
    assert_eq!(pages(&h, CENTURY_ENTRANCE.id).last().unwrap(), PATHS_NOTE);
    assert_eq!(pages(&h, LOUVERANCE.id).last().unwrap(), PATHS_NOTE);
    let end = h.checkpoint();
    examine(&mut h);
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop, end.cop);
    // Two cold Continues of the stop are identical and exact.
    let done = h.checkpoint();
    let first = cold(&done, Place::Oldton);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(cold(&first.checkpoint(), Place::Oldton).checkpoint(), done);
}

#[test]
fn a_century_of_hardship_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_three_paths();
    with_lever(&mut h);
    into_shaft(&mut h);
    // On foot, the way out is refused while the fight is open; the way in
    // is always refused on foot.
    let out = ShaftPassage::ShaftToOldton;
    let inward = ShaftPassage::OldtonToShaft;
    assert!(pz::shaft_passage_blocker(
        out.source_scene(),
        out.destination_scene(),
        &h.state.cop_battlefields
    )
    .is_some());
    assert!(pz::shaft_passage_blocker(
        inward.source_scene(),
        inward.destination_scene(),
        &h.state.cop_battlefields
    )
    .is_some());
    // Two moblins fall, then a knockout loses it: the round stops, every
    // opponent hides and the host carries the player back.
    fight(&mut h, FOES[0]);
    fight(&mut h, FOES[1]);
    engage(&mut h, FOES[2]);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(CENTURY));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    for id in FOES {
        assert!(!h.state.npc_visible(id));
    }
    assert_eq!(field_logs(&h).last(), Some(&(CENTURY as u8, Event::Fell)));
    assert!(!h.state.cop.has(LOUVERANCE_PATH));
    assert!(h.state.cop.has(LOUVERANCE_LEVER), "the lever is kept");
    assert_eq!(
        pz::shaft_transfer(area(&h), h.state.player.position, &h.state.cop_battlefields),
        Some(out)
    );
    assert_eq!(
        pz::shaft_passage_blocker(
            out.source_scene(),
            out.destination_scene(),
            &h.state.cop_battlefields
        ),
        None
    );
    // Re-entered and timed out: lost again, with the Rusty Lever named.
    rested(&mut h);
    place(&mut h, Place::Oldton);
    assert!(examine(&mut h));
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(CENTURY as u8, Event::TimedOut))
    );
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line();
    assert!(line.contains("examine the Rusty Lever"), "{line}");
    // ...and opened once more, all five rise again and all must fall.
    into_shaft(&mut h);
    for id in &FOES[..4] {
        fight(&mut h, *id);
        assert!(!h.state.cop_battlefields.won(CENTURY));
    }
    fight(&mut h, FOES[4]);
    assert!(h.state.cop_battlefields.won(CENTURY) && h.state.cop.has(LOUVERANCE_PATH));
    assert_eq!(h.state.cop.completed(), THREE_PATHS);
}

#[test]
fn louverance_steps_open_only_in_order() {
    // Before 5-3: everyone on the path waits; nothing is recorded.
    let mut early = with_path(through_five_one());
    for (at, id, x) in [
        (Place::Oldton, LOUVERANCE.id, 1.),
        (Place::Newton, MOBLIN_SHOWMAN.id, 1.),
    ] {
        place(&mut early, at);
        assert!(
            pages(&early, id)[0].contains("does not turn round")
                || pages(&early, id)[0].contains("ignores you")
        );
        talk_at(&mut early, x);
    }
    place(&mut early, Place::Oldton);
    assert!(pages(&early, CENTURY_ENTRANCE.id)[0].contains("seized fast"));
    examine(&mut early);
    assert_eq!(early.state.cop.branches(), 0);
    assert_eq!(early.state.cop_battlefields.active(), None);
    assert_eq!(early.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    // At 5-3: the Showman before Louverance hands over nothing; the Rusty
    // Lever without the lever opens nothing.
    let mut h = at_three_paths();
    place(&mut h, Place::Newton);
    assert!(pages(&h, MOBLIN_SHOWMAN.id)[0].contains("ignores you"));
    assert!(!talk_at(&mut h, 1.) || h.state.cop.branches() == 0);
    assert_eq!(h.state.cop.branches(), 0);
    place(&mut h, Place::Oldton);
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(talk_at(&mut h, 1.));
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None, "still no lever");
    assert_eq!(h.state.cop.branches(), LOUVERANCE_MET);
    // Forcing the battlefield open through the ledger is not a door: the
    // authority refuses the entrance without the lever bit.
    assert!(!super::cop_actions::talk(&mut h.state, CENTURY_ENTRANCE.id).unwrap());
    // With the lever, the moblins of an unopened fight stay hidden and the
    // shared victory path ignores them.
    place(&mut h, Place::Newton);
    assert!(talk_at(&mut h, 1.));
    place(&mut h, Place::Shaft);
    let before = h.state.cop_battlefields;
    for id in FOES {
        assert!(!h.state.npc_visible(id));
        super::cop_actions::defeat(&mut h.state, id).unwrap();
    }
    assert_eq!(h.state.cop_battlefields, before, "nothing recorded");
    // The Rusty Lever examined again mid-fight opens nothing new.
    into_shaft(&mut h);
    fight(&mut h, FOES[0]);
    let mid = h.state.cop_battlefields;
    place(&mut h, Place::Oldton);
    assert!(pages(&h, CENTURY_ENTRANCE.id)[0].contains("carries you down"));
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields, mid);
}

#[test]
fn louverance_needs_the_policy_its_catalog_and_agreeing_records() {
    // Policy off: no pages, nothing set or opened, the moblins never show.
    let mut off = at_three_paths();
    off.state.cop_available = false;
    place(&mut off, Place::Oldton);
    assert!(pages(&off, LOUVERANCE.id).is_empty());
    talk_at(&mut off, 1.);
    examine(&mut off);
    place(&mut off, Place::Shaft);
    for id in FOES {
        assert!(!off.state.npc_visible(id));
    }
    assert_eq!(off.state.cop.branches(), 0);
    assert_eq!(off.state.cop_battlefields.active(), None);
    // Catalog without Louverance's path (the r7 shape): the 27G stop at 5-3
    // with its text; Louverance and the lever open nothing.
    let mut r7 = through_five_one();
    into_spire(&mut r7);
    for f in pz::DESIRES_FOES {
        fight(&mut r7, f.id);
    }
    let reach = super::cop_actions::reach(&r7.state);
    assert!(!reach.louverance);
    let status = crate::cop_missions::status(r7.state.cop, reach);
    assert!(status.contains(UNAVAILABLE_NOTE), "{status}");
    place(&mut r7, Place::Oldton);
    assert!(pages(&r7, LOUVERANCE.id).is_empty());
    talk_at(&mut r7, 1.);
    examine(&mut r7);
    assert_eq!(r7.state.cop.branches(), 0);
    assert_eq!(r7.state.cop_battlefields.active(), None);
    // That r7-shaped save at 5-3 restores in both shapes.
    let r7_save = r7.checkpoint();
    let mut r7_again = fixture(true, true);
    place(&mut r7_again, Place::Oldton);
    r7_again.restore(r7_save.clone()).unwrap();
    assert_eq!(r7_again.checkpoint(), r7_save);
    assert_eq!(cold(&r7_save, Place::Oldton).checkpoint(), r7_save);
    // Saves with the path's bits, mid-fight or after it need the r8 catalog
    // and the policy; refusals leave the authority unchanged.
    let mut met = at_three_paths();
    place(&mut met, Place::Oldton);
    assert!(talk_at(&mut met, 1.));
    let mut mid = at_three_paths();
    with_lever(&mut mid);
    into_shaft(&mut mid);
    fight(&mut mid, FOES[0]);
    let mut won = at_three_paths();
    with_lever(&mut won);
    into_shaft(&mut won);
    for id in FOES {
        fight(&mut won, id);
    }
    for (cp, at) in [
        (met.checkpoint(), Place::Oldton),
        (mid.checkpoint(), Place::Shaft),
        (won.checkpoint(), Place::Shaft),
    ] {
        for (cop, chapter_five) in [(true, true), (true, false), (false, false)] {
            let mut refuse = fixture(cop, chapter_five);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // Tampered path records are refused: a win without the path bit, the
    // path bit without the win, the lever without Louverance, an open fight
    // without the lever, a bit before 5-3 or one for a path not in this
    // world.
    let done = won.checkpoint();
    let cop_with = |cp: &Checkpoint, f: &dyn Fn(&mut [u8; 16])| {
        let mut b = cp.cop.encode().unwrap();
        f(&mut b);
        crate::mission_line::PromathiaProgress::decode(&b)
    };
    let mut no_bit = done.clone();
    no_bit.cop = cop_with(&done, &|b| b[9] = 0b011).unwrap();
    let mut no_win = done.clone();
    no_win.cop_battlefields = mid.checkpoint().cop_battlefields;
    no_win
        .cop_battlefields
        .resolve(crate::battlefield::Outcome::Lost);
    let mut lever_only = met.checkpoint();
    lever_only.cop = cop_with(&lever_only, &|b| b[9] = 0b010).unwrap();
    let mut open_no_lever = mid.checkpoint();
    open_no_lever.cop = cop_with(&open_no_lever, &|b| b[9] = 0b001).unwrap();
    for bad in [no_bit, no_win, lever_only, open_no_lever] {
        let mut refuse = cold(&r7_save, Place::Oldton);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(bad).is_err());
        assert_eq!(refuse.checkpoint(), untouched);
    }
    assert!(cop_with(&done, &|b| b[8] = THREE_PATHS - 1).is_err());
    // From 27H2 Tenzen's bits decode, but an r8 catalog (no three paths)
    // refuses them on restore.
    let mut tenzen = done.clone();
    tenzen.cop = cop_with(&done, &|b| b[9] |= 1 << 3).unwrap();
    let mut refuse = cold(&r7_save, Place::Oldton);
    let untouched = refuse.checkpoint();
    assert!(refuse.restore(tenzen).is_err(), "Tenzen's path");
    assert_eq!(refuse.checkpoint(), untouched);
    assert!(cop_with(&done, &|b| b[10] |= 0x80).is_err(), "bit 15");
    assert!(
        cop_with(&done, &|b| b[8] = THREE_PATHS + 1).is_err(),
        "5-3 passed"
    );
    // The builder needs chapter 5, before creation only.
    assert!(fixture(true, false)
        .with_cop_louverance(true)
        .is_err_and(|e| e.contains("before creation") || e.contains("chapters 2 to 5")));
    // Every reach knows the path only through the capability.
    assert!(!Reach {
        louverance: false,
        ..Reach::ALL
    }
    .battlefield(CENTURY));
    assert!(Reach::ALL.battlefield(CENTURY));
}
