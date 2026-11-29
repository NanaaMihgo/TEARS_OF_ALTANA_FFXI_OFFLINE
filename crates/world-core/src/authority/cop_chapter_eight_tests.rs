//! Chains of Promathia chapter 8 (27J) through the ordinary Interact and
//! combat commands with no seeded completion: 1-1 to 7-5 as in 27I (every
//! fight real), then 8-1 Garden of Antiquity (three Ru'aern trios at
//! Al'Taieu's Rubious Crystals, any order), 8-2 A Fate Decided (Ix'ghrah at
//! Hu'Xzoi's Cermet Portal) and 8-3 When Angels Fall (the four Ix'zdei at
//! Ru'Hmet's Particle Gate), up to the stop at 8-4 Dawn. Losses (knockout,
//! time), wrong order, policy and r11-catalog refusals, tampered records and
//! cold restores of the wide BCF3 ledger are covered too. Analytical
//! fixtures: `cop_chapter_five_tests::place` (the chapter 8 entrances from
//! -6 X, opponents from +10 Z).
use super::cop_chapter_five_tests::{
    engage, field_logs, fight, fixture, pages, place, rested, Place,
};
use super::cop_chapters_six_seven_tests::{at_six_one, open, through_seven_five, use_at, with_six};
use super::cop_three_paths_tests::{status, with_paths};
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, Ledger, Outcome};
use crate::cop_missions::{
    CHAPTER_EIGHT_NOTE, DAWN, DAWN_NOTE, GARDEN_OF_ANTIQUITY, IXGHRAH_BATTLEFIELD,
    IXGHRAH_ENTRANCE, IXZDEI_BATTLEFIELD, IXZDEI_ENTRANCE, RUAERN_BATTLEFIELDS, RUBIOUS_CRYSTALS,
};
use crate::mission_line::{self as ml, Promathia};
use crate::promathia_zones as pz;

pub(super) const WEST: [u32; 3] = [
    pz::RUAERN_WEST[0].id,
    pz::RUAERN_WEST[1].id,
    pz::RUAERN_WEST[2].id,
];
pub(super) const SOUTH: [u32; 3] = [
    pz::RUAERN_SOUTH[0].id,
    pz::RUAERN_SOUTH[1].id,
    pz::RUAERN_SOUTH[2].id,
];
pub(super) const EAST: [u32; 3] = [
    pz::RUAERN_EAST[0].id,
    pz::RUAERN_EAST[1].id,
    pz::RUAERN_EAST[2].id,
];
const IXGHRAH: u32 = pz::IXGHRAH_FOES[0].id;
pub(super) const IXZDEI: [u32; 4] = [
    pz::IXZDEI_FOES[0].id,
    pz::IXZDEI_FOES[1].id,
    pz::IXZDEI_FOES[2].id,
    pz::IXZDEI_FOES[3].id,
];

/// The r12 shape: every earlier capability and chapter 8.
pub(super) fn with_eight(mut h: Authority) -> Authority {
    h.state.cop_chapter_eight = true;
    h.refresh_task_pages();
    h
}

/// 1-1 to 7-5 unseeded (the 27I walk) in the r12 catalog: the line waits at
/// 8-1, which is now played.
pub(super) fn at_eight_one() -> Authority {
    walked!("at_eight_one", || {
        let mut h = with_eight(at_six_one());
        through_seven_five(&mut h);
        h
    })
}

/// A cold restore of `cp` standing in `at`, with the r12 catalog.
pub(super) fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = with_eight(with_six(with_paths(fixture(true, true))));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// A fresh authority standing in `at` with the r11 catalog (no chapter 8).
fn r11(at: Place) -> Authority {
    let mut h = with_six(with_paths(fixture(true, true)));
    place(&mut h, at);
    h
}

pub(super) fn visible(h: &Authority, ids: &[u32]) -> Vec<bool> {
    ids.iter().map(|id| h.state.npc_visible(*id)).collect()
}

/// The wide record with the open battlefield's remaining time set to one
/// tick, so the next tick times it out.
pub(super) fn one_tick_left(h: &mut Authority) {
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF3");
    let packed = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    bytes[12..16]
        .copy_from_slice(&(packed & !(crate::battlefield::WIDE_TICKS - 1) | 1).to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
}

/// One Ru'aern trio: its crystal opens it and all three must fall.
pub(super) fn trio(h: &mut Authority, i: usize, ids: [u32; 3]) {
    open(
        h,
        Place::AlTaieu,
        RUBIOUS_CRYSTALS[i].id,
        RUAERN_BATTLEFIELDS[i],
    );
    assert_eq!(visible(h, &ids), [true; 3]);
    for id in ids {
        fight(h, id);
    }
    assert!(h.state.cop_battlefields.won(RUAERN_BATTLEFIELDS[i]));
}

/// The stop at 8-4 Dawn: named, nothing opens, exact on two cold Continues.
fn at_dawn(h: &mut Authority) {
    assert_eq!(h.state.cop.completed(), DAWN);
    let s = status(h);
    assert!(
        s.contains("Dawn (unavailable)") && s.contains(DAWN_NOTE),
        "{s}"
    );
    place(h, Place::RuHmet);
    assert_eq!(pages(h, IXZDEI_ENTRANCE.id).last().unwrap(), DAWN_NOTE);
    assert_eq!(visible(h, &IXZDEI), [false; 4]);
    let end = h.checkpoint();
    use_at(h, IXZDEI_ENTRANCE.id);
    place(h, Place::HuXzoi);
    use_at(h, IXGHRAH_ENTRANCE.id);
    place(h, Place::AlTaieu);
    for c in RUBIOUS_CRYSTALS {
        use_at(h, c.id);
    }
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop, end.cop);
    // Every one of the 23 battlefields won, in the wide layout.
    place(h, Place::RuHmet);
    let done = h.checkpoint();
    let fields = done.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x7f_ffff
    );
    assert_eq!(u32::from_le_bytes(fields[12..16].try_into().unwrap()), 0);
    let first = cold(&done, Place::RuHmet);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        first.checkpoint().cop_battlefields.encode().unwrap(),
        fields
    );
    assert_eq!(cold(&first.checkpoint(), Place::RuHmet).checkpoint(), done);
}

#[test]
fn promathia_walkthrough_one_one_to_eight_three_with_every_fight_real() {
    let mut h = at_eight_one();
    assert_eq!(status(&h), "Chains of Promathia: Garden of Antiquity.");
    // Every chapter 8 opponent is hidden until its battlefield opens.
    for (at, ids) in [
        (Place::AlTaieu, &pz::RUAERN_FOES.map(|f| f.id)[..]),
        (Place::HuXzoi, &[IXGHRAH][..]),
        (Place::RuHmet, &IXZDEI[..]),
    ] {
        place(&mut h, at);
        assert!(visible(&h, ids).iter().all(|v| !v), "{at:?}");
    }
    // 8-1: the east crystal first. Only its trio wakes.
    open(
        &mut h,
        Place::AlTaieu,
        RUBIOUS_CRYSTALS[2].id,
        RUAERN_BATTLEFIELDS[2],
    );
    assert_eq!(visible(&h, &EAST), [true; 3]);
    assert_eq!(visible(&h, &WEST), [false; 3]);
    assert_eq!(visible(&h, &SOUTH), [false; 3]);
    fight(&mut h, EAST[0]);
    fight(&mut h, EAST[1]);
    // Mid-fight (BCF3, index 20 open, two down): a cold Continue is exact.
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(&wide[..8], b"FFXIBCF3");
    assert_eq!(u32::from_le_bytes(wide[8..12].try_into().unwrap()), 0x3ffff);
    let packed = u32::from_le_bytes(wide[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, RUAERN_BATTLEFIELDS[2] as u32 + 1);
    assert_eq!((packed >> 18) & 0xff, 0b011);
    let mut c = cold(&mid, Place::AlTaieu);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(c.checkpoint().cop_battlefields.encode().unwrap(), wide);
    assert_eq!(visible(&c, &EAST), [false, false, true]);
    for x in [&mut h, &mut c] {
        fight(x, EAST[2]);
        assert!(x.state.cop_battlefields.won(RUAERN_BATTLEFIELDS[2]));
        assert_eq!(x.state.cop.completed(), GARDEN_OF_ANTIQUITY, "two remain");
        assert_eq!(
            field_logs(x).last(),
            Some(&(RUAERN_BATTLEFIELDS[2] as u8, Event::Won))
        );
    }
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert!(pages(&h, RUBIOUS_CRYSTALS[2].id)[0].contains("has dimmed"));
    // The palace's fight waits for 8-1.
    place(&mut h, Place::HuXzoi);
    assert!(pages(&h, IXGHRAH_ENTRANCE.id)[0].contains("dark and cold"));
    use_at(&mut h, IXGHRAH_ENTRANCE.id);
    assert_eq!(h.state.cop_battlefields.active(), None);
    // West, then south: the third trio completes 8-1.
    trio(&mut h, 0, WEST);
    assert_eq!(h.state.cop.completed(), GARDEN_OF_ANTIQUITY);
    trio(&mut h, 1, SOUTH);
    assert_eq!(h.state.cop.completed(), ml::A_FATE_DECIDED);
    assert_eq!(
        super::cop_chapter_five_tests::mission_logs(&h).last(),
        Some(&GARDEN_OF_ANTIQUITY)
    );
    // 8-2: the Cermet Portal wakes Ix'ghrah; a mid-fight cold Continue
    // shows it again.
    open(
        &mut h,
        Place::HuXzoi,
        IXGHRAH_ENTRANCE.id,
        IXGHRAH_BATTLEFIELD,
    );
    assert!(h.state.npc_visible(IXGHRAH));
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(
        u32::from_le_bytes(wide[12..16].try_into().unwrap()) >> 26,
        IXGHRAH_BATTLEFIELD as u32 + 1
    );
    let c = cold(&mid, Place::HuXzoi);
    assert_eq!(c.checkpoint(), mid);
    assert!(c.state.npc_visible(IXGHRAH));
    fight(&mut h, IXGHRAH);
    assert_eq!(h.state.cop.completed(), ml::WHEN_ANGELS_FALL);
    assert!(pages(&h, IXGHRAH_ENTRANCE.id)[0].contains("Ix'ghrah has fallen"));
    // 8-3: the Particle Gate wakes the four Ix'zdei; they fall in any order.
    open(
        &mut h,
        Place::RuHmet,
        IXZDEI_ENTRANCE.id,
        IXZDEI_BATTLEFIELD,
    );
    assert_eq!(visible(&h, &IXZDEI), [true; 4]);
    for id in [IXZDEI[3], IXZDEI[0], IXZDEI[2]] {
        fight(&mut h, id);
        assert_eq!(h.state.cop.completed(), ml::WHEN_ANGELS_FALL);
    }
    let mid = h.checkpoint();
    assert_eq!(cold(&mid, Place::RuHmet).checkpoint(), mid);
    fight(&mut h, IXZDEI[1]);
    assert_eq!(
        super::cop_chapter_five_tests::mission_logs(&h).last(),
        Some(&ml::WHEN_ANGELS_FALL)
    );
    at_dawn(&mut h);
}

#[test]
fn chapter_eight_fights_are_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_eight_one();
    // A Ru'aern trio: one down, then a knockout loses it; the retry wakes
    // all three again.
    open(
        &mut h,
        Place::AlTaieu,
        RUBIOUS_CRYSTALS[0].id,
        RUAERN_BATTLEFIELDS[0],
    );
    fight(&mut h, WEST[0]);
    engage(&mut h, WEST[1]);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert_eq!(visible(&h, &WEST), [false; 3]);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(RUAERN_BATTLEFIELDS[0] as u8, Event::Fell))
    );
    assert!(!h.state.cop_battlefields.won(RUAERN_BATTLEFIELDS[0]));
    rested(&mut h);
    open(
        &mut h,
        Place::AlTaieu,
        RUBIOUS_CRYSTALS[0].id,
        RUAERN_BATTLEFIELDS[0],
    );
    assert_eq!(visible(&h, &WEST), [true; 3]);
    // Then its time runs out, and the log names the crystal.
    one_tick_left(&mut h);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(RUAERN_BATTLEFIELDS[0] as u8, Event::TimedOut))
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
    assert!(line.contains("examine the Rubious Crystal"), "{line}");
    assert_eq!(visible(&h, &WEST), [false; 3]);
    // Won on the third attempt; the other trios too.
    trio(&mut h, 0, WEST);
    trio(&mut h, 2, EAST);
    trio(&mut h, 1, SOUTH);
    assert_eq!(h.state.cop.completed(), ml::A_FATE_DECIDED);
    // Ix'ghrah: a knockout, then a timeout, then the win.
    open(
        &mut h,
        Place::HuXzoi,
        IXGHRAH_ENTRANCE.id,
        IXGHRAH_BATTLEFIELD,
    );
    engage(&mut h, IXGHRAH);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(
        field_logs(&h).last(),
        Some(&(IXGHRAH_BATTLEFIELD as u8, Event::Fell))
    );
    assert!(!h.state.npc_visible(IXGHRAH));
    rested(&mut h);
    open(
        &mut h,
        Place::HuXzoi,
        IXGHRAH_ENTRANCE.id,
        IXGHRAH_BATTLEFIELD,
    );
    one_tick_left(&mut h);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(IXGHRAH_BATTLEFIELD as u8, Event::TimedOut))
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
    assert!(line.contains("examine the Cermet Portal"), "{line}");
    assert_eq!(h.state.cop.completed(), ml::A_FATE_DECIDED);
    open(
        &mut h,
        Place::HuXzoi,
        IXGHRAH_ENTRANCE.id,
        IXGHRAH_BATTLEFIELD,
    );
    fight(&mut h, IXGHRAH);
    assert_eq!(h.state.cop.completed(), ml::WHEN_ANGELS_FALL);
    // The Burning Circle: two Ix'zdei down, then a timeout; the retry
    // wakes all four again and the win stops at Dawn.
    open(
        &mut h,
        Place::RuHmet,
        IXZDEI_ENTRANCE.id,
        IXZDEI_BATTLEFIELD,
    );
    fight(&mut h, IXZDEI[0]);
    fight(&mut h, IXZDEI[1]);
    one_tick_left(&mut h);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(IXZDEI_BATTLEFIELD as u8, Event::TimedOut))
    );
    assert_eq!(visible(&h, &IXZDEI), [false; 4]);
    open(
        &mut h,
        Place::RuHmet,
        IXZDEI_ENTRANCE.id,
        IXZDEI_BATTLEFIELD,
    );
    assert_eq!(visible(&h, &IXZDEI), [true; 4]);
    for id in IXZDEI {
        fight(&mut h, id);
    }
    at_dawn(&mut h);
}

#[test]
fn chapter_eight_opens_only_in_order() {
    // At 1-1 nothing of chapter 8 opens or shows, even with the zones.
    let mut early = with_eight(with_six(with_paths(fixture(true, true))));
    for (at, entrance, ids) in [
        (Place::AlTaieu, RUBIOUS_CRYSTALS[1].id, &SOUTH[..]),
        (Place::HuXzoi, IXGHRAH_ENTRANCE.id, &[IXGHRAH][..]),
        (Place::RuHmet, IXZDEI_ENTRANCE.id, &IXZDEI[..]),
    ] {
        place(&mut early, at);
        assert!(!pages(&early, entrance)[0].contains("Examine it to enter"));
        use_at(&mut early, entrance);
        assert_eq!(early.state.cop_battlefields.active(), None, "{at:?}");
        assert!(visible(&early, ids).iter().all(|v| !v));
    }
    assert_eq!(early.state.cop.completed(), 0);
    let mut h = at_eight_one();
    // At 8-1 the Cermet Portal and the Particle Gate stay shut, and a hidden
    // opponent reported through the shared victory path changes nothing.
    for (at, entrance) in [
        (Place::HuXzoi, IXGHRAH_ENTRANCE.id),
        (Place::RuHmet, IXZDEI_ENTRANCE.id),
    ] {
        place(&mut h, at);
        use_at(&mut h, entrance);
        assert_eq!(h.state.cop_battlefields.active(), None, "{at:?}");
    }
    let before = h.checkpoint();
    place(&mut h, Place::HuXzoi);
    super::cop_actions::defeat(&mut h.state, IXGHRAH).unwrap();
    place(&mut h, Place::AlTaieu);
    super::cop_actions::defeat(&mut h.state, WEST[0]).unwrap();
    assert_eq!(h.state.cop_battlefields, before.cop_battlefields);
    assert_eq!(h.state.cop, before.cop);
    // While one crystal's trio is up, another crystal cannot open; the
    // other trios stay hidden and an out-of-trio defeat is ignored.
    open(
        &mut h,
        Place::AlTaieu,
        RUBIOUS_CRYSTALS[0].id,
        RUAERN_BATTLEFIELDS[0],
    );
    assert!(pages(&h, RUBIOUS_CRYSTALS[1].id)[0].contains("Another battlefield holds you"));
    use_at(&mut h, RUBIOUS_CRYSTALS[1].id);
    assert_eq!(
        h.state.cop_battlefields.active_index(),
        Some(RUAERN_BATTLEFIELDS[0])
    );
    super::cop_actions::defeat(&mut h.state, SOUTH[0]).unwrap();
    assert_eq!(
        h.state.cop_battlefields.active_index(),
        Some(RUAERN_BATTLEFIELDS[0])
    );
    assert_eq!(visible(&h, &SOUTH), [false; 3]);
    for id in WEST {
        fight(&mut h, id);
    }
    // A won crystal does not reopen.
    use_at(&mut h, RUBIOUS_CRYSTALS[0].id);
    assert_eq!(h.state.cop_battlefields.active(), None);
    trio(&mut h, 1, SOUTH);
    trio(&mut h, 2, EAST);
    // At 8-2 the crystals and the Particle Gate stay shut.
    assert_eq!(h.state.cop.completed(), ml::A_FATE_DECIDED);
    for c in RUBIOUS_CRYSTALS {
        use_at(&mut h, c.id);
    }
    place(&mut h, Place::RuHmet);
    use_at(&mut h, IXZDEI_ENTRANCE.id);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop.completed(), ml::A_FATE_DECIDED);
}

#[test]
fn chapter_eight_needs_the_policy_the_r12_catalog_and_agreeing_records() {
    // The r11 catalog: the line keeps the 27I stop at 8-1 with its text,
    // and no chapter 8 entrance speaks or opens.
    let mut old = with_six(at_six_one());
    through_seven_five(&mut old);
    let s = status(&old);
    assert!(
        s.contains("Garden of Antiquity (unavailable)") && s.contains(CHAPTER_EIGHT_NOTE),
        "{s}"
    );
    for (at, entrance) in [
        (Place::AlTaieu, RUBIOUS_CRYSTALS[0].id),
        (Place::HuXzoi, IXGHRAH_ENTRANCE.id),
        (Place::RuHmet, IXZDEI_ENTRANCE.id),
    ] {
        place(&mut old, at);
        assert!(pages(&old, entrance).is_empty(), "{at:?}");
        use_at(&mut old, entrance);
    }
    assert_eq!(old.state.cop_battlefields.active(), None);
    // That r11-shaped stop restores in both shapes; in r12 it is played.
    place(&mut old, Place::AlTaieu);
    let stop = old.checkpoint();
    let mut again = r11(Place::AlTaieu);
    again.restore(stop.clone()).unwrap();
    assert_eq!(again.checkpoint(), stop);
    let mut played = cold(&stop, Place::AlTaieu);
    assert_eq!(status(&played), "Chains of Promathia: Garden of Antiquity.");
    open(
        &mut played,
        Place::AlTaieu,
        RUBIOUS_CRYSTALS[0].id,
        RUAERN_BATTLEFIELDS[0],
    );
    // The builder needs chapters 6 and 7, before creation only.
    assert!(with_paths(fixture(true, true))
        .with_cop_chapter_eight(true)
        .is_err_and(|e| e.contains("before creation") || e.contains("chapters 2 to 7")));
    // Policy off: no pages, nothing opens, the opponents never show.
    let mut off = at_eight_one();
    off.state.cop_available = false;
    place(&mut off, Place::AlTaieu);
    assert!(pages(&off, RUBIOUS_CRYSTALS[0].id).is_empty());
    use_at(&mut off, RUBIOUS_CRYSTALS[0].id);
    assert_eq!(off.state.cop_battlefields.active(), None);
    // Saves mid-trio (BCF3), past 8-1 and at the stop need the r12 catalog
    // and the policy; refusals change nothing, and each restores in r12.
    let mid_trio = played.checkpoint();
    let mut eight = at_eight_one();
    for (i, ids) in [(0, WEST), (1, SOUTH), (2, EAST)] {
        trio(&mut eight, i, ids);
    }
    place(&mut eight, Place::HuXzoi);
    let past = eight.checkpoint();
    for (cp, at) in [
        (mid_trio.clone(), Place::AlTaieu),
        (past.clone(), Place::HuXzoi),
    ] {
        for mut refuse in [r11(at), fixture(true, true), fixture(false, false)] {
            place(&mut refuse, at);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err(), "{at:?}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // Tampered records are refused even in r12: Ix'ghrah won while 8-1 is
    // current, a trio open at 8-2, and progress past 8-1 with a trio unwon.
    let mut ghrah_won = mid_trio.clone();
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..RUAERN_BATTLEFIELDS[0] {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    let base = fields;
    assert!(fields.enter(IXGHRAH_BATTLEFIELD));
    fields.resolve(Outcome::Won);
    ghrah_won.cop_battlefields = fields;
    let mut trio_open = past.clone();
    let mut fields = past.cop_battlefields;
    let mut b = fields.encode().unwrap();
    b[10] &= !0x04;
    fields = Ledger::decode(&b).unwrap();
    trio_open.cop_battlefields = fields;
    let mut open_late = past.clone();
    let mut f = base;
    for i in RUAERN_BATTLEFIELDS {
        assert!(f.enter(i));
        f.resolve(Outcome::Won);
    }
    assert!(
        f.enter(IXZDEI_BATTLEFIELD),
        "the ledger itself allows any open"
    );
    open_late.cop_battlefields = f;
    for (bad, at) in [
        (ghrah_won, Place::AlTaieu),
        (trio_open, Place::HuXzoi),
        (open_late, Place::HuXzoi),
    ] {
        let mut refuse = with_eight(with_six(with_paths(fixture(true, true))));
        place(&mut refuse, at);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(bad).is_err(), "{at:?}");
        assert_eq!(refuse.checkpoint(), untouched);
    }
}
