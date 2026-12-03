//! Chains of Promathia 5-3 Three Paths, all three paths (27H2), through the
//! ordinary Interact and combat commands with no seeded completion: 1-1 to
//! 5-2 as in 27G, then Louverance's path (27H), Tenzen's path (Carbuncle at
//! a La Theine "???", Pso'Xja's Avatar Gate past the gargoyles, Monberaux's
//! envelope, Pherimociel, the Batallia device, the Cermet Door's Disaster
//! Idol, the Avatar Gate again; the fights are authored outcomes) and
//! Ulmia's path (Hinaree, Chasalvige, Yoran-Oran, then Head Wind
//! in Boneyard Gully and Flames for the Dead in Bearclaw Pinnacle as real
//! fights), in two different orders; 5-3 completes with the last path and
//! the line stops at 6-1. Losses (knockout, time), each path's wrong order,
//! policy and r8-catalog refusals, tampered records and cold restores are
//! covered too. Analytical fixtures: `cop_chapter_five_tests::place` (a
//! speaker at +2 X, an object at +4 Z, opponents from +10 Z).
use super::cop_chapter_five_tests::{
    engage, examine, field_logs, fight, fixture, into_spire, mission_logs, pages, place, rested,
    talk_at, through_five_one, Place,
};
use super::cop_louverance_tests::{into_shaft, path_logs, with_lever, FOES as CENTURY};
use super::test_walks::walked;
use super::*;
use crate::battlefield::Event;
use crate::cop_missions::{
    Reach, ACACIA_ROCK, AVATAR_GATE, CARBUNCLE_ROCK, CERMET_DOOR, CHAPTER_SIX_NOTE, CHASALVIGE,
    FLAMES_BATTLEFIELD, FLAMES_ENTRANCE, FOR_WHOM_THE_VERSE, HEAD_WIND_BATTLEFIELD,
    HEAD_WIND_ENTRANCE, HINAREE, MONBERAUX, PATHS_NOTE, THREE_PATHS, YORAN_ORAN,
};
use crate::mission_line::{
    LOUVERANCE_BITS, LOUVERANCE_PATH, TENZEN_BITS, TENZEN_CARBUNCLE, TENZEN_DEVICE,
    TENZEN_ENVELOPE, TENZEN_IDOL, TENZEN_PATH, TENZEN_SPIRAL, ULMIA_BITS, ULMIA_CHASALVIGE,
    ULMIA_HINAREE, ULMIA_PATH, ULMIA_YORAN,
};
use crate::promathia_zones as pz;

const HEAD_WIND: usize = HEAD_WIND_BATTLEFIELD;
const FLAMES: usize = FLAMES_BATTLEFIELD;
/// Shikaree Z, Y and X: the opponents that must fall.
const SHIKAREE: [u32; 3] = [
    pz::HEAD_WIND_FOES[0].id,
    pz::HEAD_WIND_FOES[1].id,
    pz::HEAD_WIND_FOES[2].id,
];
/// Shikaree Z's Wyvern and Shikaree X's Rabbit: their masters' called pets
/// (`crate::monster_pets`), no condition of the win.
const PETS: [u32; 2] = [pz::HEAD_WIND_FOES[3].id, pz::HEAD_WIND_FOES[4].id];
const SNOLL_TZAR: u32 = pz::FLAMES_FOES[0].id;

/// The r9 shape: every chapter, Louverance's path and the other two.
pub(super) fn with_paths(mut h: Authority) -> Authority {
    h.state.cop_louverance = true;
    h.state.cop_three_paths = true;
    h.refresh_task_pages();
    h
}

/// 1-1 to 5-2 unseeded (the 27G walk), in the r9 catalog.
pub(super) fn at_three_paths() -> Authority {
    walked!("at_three_paths", || {
        let mut h = with_paths(through_five_one());
        into_spire(&mut h);
        for f in pz::DESIRES_FOES {
            fight(&mut h, f.id);
        }
        assert_eq!(h.state.cop.completed(), THREE_PATHS);
        h
    })
}

/// A cold restore of `cp` standing in `at`, with the r9 catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = with_paths(fixture(true, true));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// A cold restore of `cp` standing in `at`, with the r8 catalog (no
/// Tenzen's or Ulmia's path).
fn r8(at: Place) -> Authority {
    let mut h = fixture(true, true);
    h.state.cop_louverance = true;
    h.refresh_task_pages();
    place(&mut h, at);
    h
}

pub(super) fn status(h: &Authority) -> String {
    crate::cop_missions::status(h.state.cop, super::cop_actions::reach(&h.state))
}

/// One talk (or examine) that must set exactly `bit`.
fn step(h: &mut Authority, at: Place, bit: u16, object: bool) {
    place(h, at);
    let before = h.state.cop.branches();
    assert!(!h.state.cop.has(bit));
    if object {
        assert!(examine(h));
    } else {
        assert!(talk_at(h, 1.));
    }
    assert_eq!(h.state.cop.branches(), before | bit, "{at:?}");
    assert_eq!(path_logs(h).last(), Some(&bit));
}

pub(super) fn louverance_path(h: &mut Authority) {
    with_lever(h);
    into_shaft(h);
    for id in CENTURY {
        fight(h, id);
    }
    assert!(h.state.cop.has(LOUVERANCE_PATH));
}

/// Tenzen's path up to (`finish` false) or through the last Avatar Gate.
pub(super) fn tenzen_path(h: &mut Authority, finish: bool) {
    step(h, Place::LaTheine, TENZEN_CARBUNCLE, true);
    step(h, Place::AvatarGate, TENZEN_SPIRAL, true);
    step(h, Place::Jeuno, TENZEN_ENVELOPE, false);
    step(h, Place::Rulude, TENZEN_BRANDED_BIT, false);
    step(h, Place::Batallia, TENZEN_DEVICE, true);
    step(h, Place::LowerDelkfutt, TENZEN_IDOL, true);
    if finish {
        step(h, Place::AvatarGate, TENZEN_PATH, true);
    }
}
const TENZEN_BRANDED_BIT: u16 = crate::mission_line::TENZEN_BRANDED;

fn ulmia_talks(h: &mut Authority) {
    step(h, Place::SouthernSandoria, ULMIA_HINAREE, false);
    step(h, Place::NorthernSandoria, ULMIA_CHASALVIGE, false);
    step(h, Place::WindurstWalls, ULMIA_YORAN, false);
}

/// The Dark Miasma opens Head Wind; the three Shikaree are woken where
/// they stand, their pets hidden until called.
fn into_head_wind(h: &mut Authority) {
    place(h, Place::Boneyard);
    assert!(pages(h, HEAD_WIND_ENTRANCE.id)[0].contains("Examine it to enter"));
    assert!(examine(h));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(HEAD_WIND));
    for id in SHIKAREE {
        assert!(h.state.npc_visible(id), "{id:#010x}");
    }
    for id in PETS {
        assert!(!h.state.npc_visible(id), "{id:#010x}");
    }
}

fn into_flames(h: &mut Authority) {
    place(h, Place::Bearclaw);
    assert!(pages(h, FLAMES_ENTRANCE.id)[0].contains("Flames for the Dead"));
    assert!(examine(h));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(FLAMES));
    assert!(h.state.npc_visible(SNOLL_TZAR));
}

pub(super) fn ulmia_path(h: &mut Authority) {
    ulmia_talks(h);
    into_head_wind(h);
    for id in SHIKAREE {
        fight(h, id);
    }
    assert!(h.state.cop_battlefields.won(HEAD_WIND));
    into_flames(h);
    fight(h, SNOLL_TZAR);
    assert!(h.state.cop.has(ULMIA_PATH));
}

/// The stop at 6-1: named everywhere, exact on two cold Continues.
fn at_the_stop(h: &mut Authority, at: Place) {
    assert_eq!(h.state.cop.completed(), FOR_WHOM_THE_VERSE);
    assert_eq!(
        h.state.cop.branches(),
        LOUVERANCE_BITS | TENZEN_BITS | ULMIA_BITS
    );
    assert_eq!(
        mission_logs(h)
            .iter()
            .filter(|s| **s == THREE_PATHS)
            .count(),
        1
    );
    let s = status(h);
    assert!(
        s.contains("For Whom the Verse is Sung (unavailable)"),
        "{s}"
    );
    assert!(s.contains(CHAPTER_SIX_NOTE), "{s}");
    place(h, Place::Bearclaw);
    assert_eq!(
        pages(h, FLAMES_ENTRANCE.id).last().unwrap(),
        CHAPTER_SIX_NOTE
    );
    place(h, Place::AvatarGate);
    assert_eq!(pages(h, AVATAR_GATE.id).last().unwrap(), CHAPTER_SIX_NOTE);
    // Nothing opens or changes after the stop.
    let end = h.checkpoint();
    examine(h);
    place(h, Place::Boneyard);
    examine(h);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop, end.cop);
    // Two cold Continues of the stop are identical and exact; the ledger is
    // still BCF2 (thirteen battlefields).
    place(h, at);
    let done = h.checkpoint();
    let fields = done.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF2");
    assert_eq!(u16::from_le_bytes([fields[14], fields[15]]), 0x1fff);
    let first = cold(&done, at);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(cold(&first.checkpoint(), at).checkpoint(), done);
}

#[test]
fn promathia_walkthrough_one_one_to_six_one_louverance_ulmia_then_tenzen() {
    let mut h = at_three_paths();
    assert_eq!(status(&h), "Chains of Promathia: Three Paths.");
    // The hunters and the Snoll are hidden until their battlefields open.
    place(&mut h, Place::Boneyard);
    for id in SHIKAREE.into_iter().chain(PETS) {
        assert!(!h.state.npc_visible(id));
    }
    place(&mut h, Place::Bearclaw);
    assert!(!h.state.npc_visible(SNOLL_TZAR));
    louverance_path(&mut h);
    assert_eq!(h.state.cop.completed(), THREE_PATHS, "two paths to go");
    // With the other paths in the catalog nothing waits (unlike r8).
    assert_eq!(status(&h), "Chains of Promathia: Three Paths.");
    ulmia_talks(&mut h);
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
    assert!(line.contains("Yoran-Oran"), "{line}");
    // Head Wind: the three Shikaree's real defeats in any order win it.
    // Shikaree Z calls her Wyvern as she engages; its fall is no condition
    // of the win and records nothing. A cold Continue mid-fight is exact and
    // keeps the defeats.
    into_head_wind(&mut h);
    fight(&mut h, SHIKAREE[0]);
    assert!(h.state.npc_visible(PETS[0]), "Shikaree Z called her Wyvern");
    assert!(!h.state.npc_visible(PETS[1]));
    // Its defeat bits (BCF2 byte 13) and wins (bytes 14-15).
    let record = |h: &Authority| {
        let b = h.state.cop_battlefields.encode().unwrap();
        (b[8], b[13], b[14], b[15])
    };
    let before = record(&h);
    assert_eq!(before.1, 0b001);
    fight(&mut h, PETS[0]);
    assert_eq!(record(&h), before, "a pet's fall records nothing");
    assert!(!h.state.cop_battlefields.won(HEAD_WIND));
    let mid = h.checkpoint();
    let mut c = cold(&mid, Place::Boneyard);
    assert_eq!(c.checkpoint(), mid);
    assert!(!c.state.npc_visible(SHIKAREE[0]) && c.state.npc_visible(SHIKAREE[1]));
    assert!(!c.state.npc_visible(PETS[0]));
    for id in [SHIKAREE[2], SHIKAREE[1]] {
        fight(&mut c, id);
        fight(&mut h, id);
    }
    for x in [&h, &c] {
        assert!(x.state.cop_battlefields.won(HEAD_WIND));
        assert_eq!(x.state.cop_battlefields.active(), None);
        assert!(!x.state.cop.has(ULMIA_PATH));
        // Shikaree X's Rabbit, called as she engaged, left with the
        // battlefield.
        for id in PETS {
            assert!(!x.state.npc_visible(id));
        }
    }
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(field_logs(&h).last(), Some(&(HEAD_WIND as u8, Event::Won)));
    // Flames for the Dead walks Ulmia's path; 5-3 still waits for Tenzen.
    into_flames(&mut h);
    fight(&mut h, SNOLL_TZAR);
    assert!(h.state.cop_battlefields.won(FLAMES) && h.state.cop.has(ULMIA_PATH));
    assert_eq!(h.state.cop.completed(), THREE_PATHS);
    assert!(!mission_logs(&h).contains(&THREE_PATHS));
    // Tenzen's path: six talks, then the Avatar Gate completes 5-3.
    tenzen_path(&mut h, false);
    assert_eq!(h.state.cop.completed(), THREE_PATHS);
    step(&mut h, Place::AvatarGate, TENZEN_PATH, true);
    assert_eq!(mission_logs(&h).last(), Some(&THREE_PATHS));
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
    assert!(line.contains("Three Paths complete"), "{line}");
    at_the_stop(&mut h, Place::AvatarGate);
}

#[test]
fn three_paths_complete_in_another_order_with_the_flames_win() {
    // Tenzen's path first, then Louverance's, then Ulmia's: the Flames for
    // the Dead win completes 5-3 in the same commit.
    let mut h = at_three_paths();
    tenzen_path(&mut h, true);
    assert!(h.state.cop.has(TENZEN_BITS));
    assert_eq!(h.state.cop.completed(), THREE_PATHS);
    // A cold Continue between paths is exact.
    let between = h.checkpoint();
    assert_eq!(cold(&between, Place::AvatarGate).checkpoint(), between);
    louverance_path(&mut h);
    assert_eq!(h.state.cop.completed(), THREE_PATHS);
    ulmia_talks(&mut h);
    into_head_wind(&mut h);
    for id in SHIKAREE {
        fight(&mut h, id);
    }
    into_flames(&mut h);
    // Mid-fight with the Snoll Tzar, a cold Continue is exact.
    let mid = h.checkpoint();
    let mut c = cold(&mid, Place::Bearclaw);
    assert_eq!(c.checkpoint(), mid);
    fight(&mut c, SNOLL_TZAR);
    fight(&mut h, SNOLL_TZAR);
    for x in [&mut h, &mut c] {
        assert_eq!(x.state.cop.completed(), FOR_WHOM_THE_VERSE);
        assert_eq!(field_logs(x).last(), Some(&(FLAMES as u8, Event::Won)));
        assert_eq!(mission_logs(x).last(), Some(&THREE_PATHS));
    }
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    at_the_stop(&mut h, Place::Bearclaw);
}

#[test]
fn head_wind_and_flames_for_the_dead_are_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_three_paths();
    ulmia_talks(&mut h);
    // Head Wind: a hunter falls (her Wyvern called, fighting on), then a
    // knockout loses it; every opponent and pet hides and Yoran-Oran's word
    // is kept.
    into_head_wind(&mut h);
    fight(&mut h, SHIKAREE[0]);
    assert!(h.state.npc_visible(PETS[0]));
    engage(&mut h, SHIKAREE[1]);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(HEAD_WIND));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    for id in SHIKAREE.into_iter().chain(PETS) {
        assert!(!h.state.npc_visible(id));
        assert!(h.state.round_for_actor(id).is_none_or(|r| !r.active()));
    }
    assert_eq!(field_logs(&h).last(), Some(&(HEAD_WIND as u8, Event::Fell)));
    assert!(h.state.cop.has(ULMIA_YORAN));
    // The Wind Pillar still waits for Head Wind.
    place(&mut h, Place::Bearclaw);
    assert!(pages(&h, FLAMES_ENTRANCE.id)[0].contains("faced first"));
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None);
    // Retried and timed out: lost again, with the Dark Miasma named.
    rested(&mut h);
    place(&mut h, Place::Boneyard);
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
        Some(&(HEAD_WIND as u8, Event::TimedOut))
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
    assert!(line.contains("examine the Dark Miasma"), "{line}");
    // Opened once more, the three rise again and all must fall; the Wyvern
    // falls without winning it.
    into_head_wind(&mut h);
    fight(&mut h, SHIKAREE[0]);
    fight(&mut h, PETS[0]);
    fight(&mut h, SHIKAREE[1]);
    assert!(!h.state.cop_battlefields.won(HEAD_WIND));
    fight(&mut h, SHIKAREE[2]);
    assert!(h.state.cop_battlefields.won(HEAD_WIND));
    // Flames for the Dead: lost by knockout, then by time, then won.
    rested(&mut h);
    into_flames(&mut h);
    engage(&mut h, SNOLL_TZAR);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(field_logs(&h).last(), Some(&(FLAMES as u8, Event::Fell)));
    assert!(!h.state.npc_visible(SNOLL_TZAR));
    assert!(!h.state.cop.has(ULMIA_PATH));
    rested(&mut h);
    place(&mut h, Place::Bearclaw);
    assert!(examine(&mut h));
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(
        field_logs(&h).last(),
        Some(&(FLAMES as u8, Event::TimedOut))
    );
    into_flames(&mut h);
    fight(&mut h, SNOLL_TZAR);
    assert!(h.state.cop_battlefields.won(FLAMES) && h.state.cop.has(ULMIA_PATH));
    assert_eq!(
        h.state.cop.completed(),
        THREE_PATHS,
        "Louverance and Tenzen remain"
    );
}

#[test]
fn each_path_opens_only_in_order() {
    // Before 5-3 nobody on the two new paths records anything.
    let mut early = with_paths(through_five_one());
    for (at, object) in [
        (Place::LaTheine, true),
        (Place::AvatarGate, true),
        (Place::SouthernSandoria, false),
        (Place::WindurstWalls, false),
        (Place::Boneyard, true),
        (Place::Bearclaw, true),
    ] {
        place(&mut early, at);
        if object {
            examine(&mut early);
        } else {
            talk_at(&mut early, 1.);
        }
    }
    assert_eq!(early.state.cop.branches(), 0);
    assert_eq!(early.state.cop_battlefields.active(), None);
    assert_eq!(early.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    // Monberaux and Pherimociel keep their own stages before 5-3.
    place(&mut early, Place::Jeuno);
    assert!(pages(&early, MONBERAUX.id)[0].contains("Keep that amulet close"));
    let mut h = at_three_paths();
    // Tenzen's path out of order: each later talk records nothing.
    for (at, object) in [
        (Place::AvatarGate, true),
        (Place::Jeuno, false),
        (Place::Rulude, false),
        (Place::Batallia, true),
        (Place::LowerDelkfutt, true),
    ] {
        place(&mut h, at);
        if object {
            examine(&mut h);
        } else {
            talk_at(&mut h, 1.);
        }
        assert_eq!(h.state.cop.branches(), 0, "{at:?}");
    }
    place(&mut h, Place::AvatarGate);
    assert!(pages(&h, AVATAR_GATE.id)[0].contains("sealed Avatar Gate"));
    step(&mut h, Place::LaTheine, TENZEN_CARBUNCLE, true);
    // Carbuncle again, then the Cermet Door early: still nothing new.
    place(&mut h, Place::LaTheine);
    examine(&mut h);
    place(&mut h, Place::LowerDelkfutt);
    assert!(pages(&h, CERMET_DOOR.id)[0].contains("does not move"));
    examine(&mut h);
    assert_eq!(h.state.cop.branches(), TENZEN_CARBUNCLE);
    step(&mut h, Place::AvatarGate, TENZEN_SPIRAL, true);
    // The gate's second talk waits for the Disaster Idol.
    place(&mut h, Place::AvatarGate);
    examine(&mut h);
    assert_eq!(h.state.cop.branches(), TENZEN_CARBUNCLE | TENZEN_SPIRAL);
    // Ulmia's path out of order: Yoran-Oran and Chasalvige wait for their
    // turns; the Dark Miasma waits for Yoran-Oran, the Wind Pillar for the
    // Head Wind win.
    for at in [Place::NorthernSandoria, Place::WindurstWalls] {
        place(&mut h, at);
        talk_at(&mut h, 1.);
    }
    assert_eq!(h.state.cop.branches() & ULMIA_BITS, 0);
    step(&mut h, Place::SouthernSandoria, ULMIA_HINAREE, false);
    place(&mut h, Place::WindurstWalls);
    assert!(pages(&h, YORAN_ORAN.id)[0].contains("lost in thought"));
    talk_at(&mut h, 1.);
    assert!(!h.state.cop.has(ULMIA_YORAN));
    place(&mut h, Place::Boneyard);
    assert!(pages(&h, HEAD_WIND_ENTRANCE.id)[0].contains("calls to you yet"));
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None);
    // The authority refuses the entrance directly, too.
    assert!(!super::cop_actions::talk(&mut h.state, HEAD_WIND_ENTRANCE.id).unwrap());
    step(&mut h, Place::NorthernSandoria, ULMIA_CHASALVIGE, false);
    step(&mut h, Place::WindurstWalls, ULMIA_YORAN, false);
    place(&mut h, Place::Bearclaw);
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None, "Head Wind first");
    // The hidden opponents of an unopened fight are ignored by the shared
    // victory path.
    let before = h.state.cop_battlefields;
    assert!(!h.state.npc_visible(SNOLL_TZAR));
    super::cop_actions::defeat(&mut h.state, SNOLL_TZAR).unwrap();
    place(&mut h, Place::Boneyard);
    for id in SHIKAREE.into_iter().chain(PETS) {
        assert!(!h.state.npc_visible(id));
        super::cop_actions::defeat(&mut h.state, id).unwrap();
    }
    assert_eq!(h.state.cop_battlefields, before, "nothing recorded");
    // Mid-Head Wind, the Dark Miasma opens nothing new and the Rusty Lever,
    // the Wind Pillar and another battlefield stay shut.
    into_head_wind(&mut h);
    fight(&mut h, SHIKAREE[0]);
    let mid = h.state.cop_battlefields;
    examine(&mut h);
    assert!(pages(&h, HEAD_WIND_ENTRANCE.id)[0].contains("closes round you"));
    place(&mut h, Place::Bearclaw);
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields, mid);
    // Louverance's path is unchanged by the others (27H order).
    place(&mut h, Place::Oldton);
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields, mid);
    assert_eq!(h.state.cop.branches() & LOUVERANCE_BITS, 0);
}

#[test]
fn three_paths_need_the_policy_the_r9_catalog_and_agreeing_records() {
    // Policy off: no pages, nothing set or opened, the hunters never show.
    let mut off = at_three_paths();
    off.state.cop_available = false;
    for at in [Place::LaTheine, Place::SouthernSandoria] {
        place(&mut off, at);
        examine(&mut off);
        talk_at(&mut off, 1.);
    }
    place(&mut off, Place::Boneyard);
    assert!(pages(&off, HEAD_WIND_ENTRANCE.id).is_empty());
    examine(&mut off);
    for id in SHIKAREE.into_iter().chain(PETS) {
        assert!(!off.state.npc_visible(id));
    }
    assert_eq!(off.state.cop.branches(), 0);
    assert_eq!(off.state.cop_battlefields.active(), None);
    // The r8 catalog (no three paths): Louverance's path walked keeps its
    // 27H stop text; the new speakers and entrances say and open nothing.
    let mut old = with_paths(through_five_one());
    old.state.cop_three_paths = false;
    old.refresh_task_pages();
    into_spire(&mut old);
    for f in pz::DESIRES_FOES {
        fight(&mut old, f.id);
    }
    louverance_path(&mut old);
    let s = status(&old);
    assert!(
        s.contains("Three Paths (unavailable)") && s.contains(PATHS_NOTE),
        "{s}"
    );
    for (at, id, object) in [
        (Place::LaTheine, CARBUNCLE_ROCK.id, true),
        (Place::Batallia, ACACIA_ROCK.id, true),
        (Place::SouthernSandoria, HINAREE.id, false),
        (Place::NorthernSandoria, CHASALVIGE.id, false),
        (Place::WindurstWalls, YORAN_ORAN.id, false),
        (Place::Boneyard, HEAD_WIND_ENTRANCE.id, true),
    ] {
        place(&mut old, at);
        assert!(pages(&old, id).is_empty(), "{at:?}");
        if object {
            examine(&mut old);
        } else {
            talk_at(&mut old, 1.);
        }
    }
    // Monberaux and Pherimociel keep their after-texts in r8.
    place(&mut old, Place::Jeuno);
    assert!(!pages(&old, MONBERAUX.id)[0].contains("Tenzen"));
    talk_at(&mut old, 1.);
    place(&mut old, Place::Rulude);
    talk_at(&mut old, 1.);
    assert_eq!(old.state.cop.branches(), LOUVERANCE_BITS);
    assert_eq!(old.state.cop_battlefields.active(), None);
    // That r8-shaped save restores in both shapes.
    place(&mut old, Place::Oldton);
    let r8_save = old.checkpoint();
    let mut again = r8(Place::Oldton);
    again.restore(r8_save.clone()).unwrap();
    assert_eq!(again.checkpoint(), r8_save);
    assert_eq!(cold(&r8_save, Place::Oldton).checkpoint(), r8_save);
    // Saves with a Tenzen or Ulmia bit, mid-Head Wind, after it, or past
    // 5-3 need the r9 catalog and the policy; refusals change nothing.
    let mut carbuncle = at_three_paths();
    step(&mut carbuncle, Place::LaTheine, TENZEN_CARBUNCLE, true);
    let mut mid = at_three_paths();
    ulmia_talks(&mut mid);
    into_head_wind(&mut mid);
    fight(&mut mid, SHIKAREE[2]);
    let mut wind = at_three_paths();
    ulmia_talks(&mut wind);
    into_head_wind(&mut wind);
    for id in SHIKAREE {
        fight(&mut wind, id);
    }
    let mut done = at_three_paths();
    louverance_path(&mut done);
    tenzen_path(&mut done, true);
    ulmia_path(&mut done);
    assert_eq!(done.state.cop.completed(), FOR_WHOM_THE_VERSE);
    for (cp, at) in [
        (carbuncle.checkpoint(), Place::LaTheine),
        (mid.checkpoint(), Place::Boneyard),
        (wind.checkpoint(), Place::Boneyard),
        (done.checkpoint(), Place::Bearclaw),
    ] {
        for mut refuse in [r8(at), fixture(true, true), fixture(false, false)] {
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err(), "{at:?}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // Tampered records are refused even in r9: Ulmia's path bit without the
    // Flames win, the Flames win without Head Wind, an open Head Wind without
    // Yoran-Oran's word, and a talk's bit before the talks it needs.
    let base = wind.checkpoint();
    let cop_with = |cp: &Checkpoint, f: &dyn Fn(&mut [u8; 16])| {
        let mut b = cp.cop.encode().unwrap();
        f(&mut b);
        crate::mission_line::PromathiaProgress::decode(&b).unwrap()
    };
    let mut bit_no_win = base.clone();
    bit_no_win.cop = cop_with(&base, &|b| b[10] |= (ULMIA_PATH >> 8) as u8);
    let mut flames_no_wind = base.clone();
    let mut fields = crate::battlefield::Ledger::<crate::mission_line::Promathia>::default();
    for i in 0..=crate::cop_missions::DESIRES_BATTLEFIELD {
        assert!(fields.enter(i));
        fields.resolve(crate::battlefield::Outcome::Won);
    }
    assert!(fields.enter(FLAMES));
    flames_no_wind.cop_battlefields = fields;
    let mut open_no_word = mid.checkpoint();
    open_no_word.cop = cop_with(&open_no_word, &|b| b[10] &= !((ULMIA_YORAN >> 8) as u8));
    let mut out_of_order = carbuncle.checkpoint();
    out_of_order.cop = cop_with(&out_of_order, &|b| {
        b[9] &= !(TENZEN_CARBUNCLE as u8);
        b[9] |= TENZEN_SPIRAL as u8;
    });
    for (bad, good, at) in [
        (bit_no_win, wind.checkpoint(), Place::Boneyard),
        (flames_no_wind, wind.checkpoint(), Place::Boneyard),
        (open_no_word, mid.checkpoint(), Place::Boneyard),
        (out_of_order, carbuncle.checkpoint(), Place::LaTheine),
    ] {
        let mut refuse = with_paths(fixture(true, true));
        place(&mut refuse, at);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(bad).is_err(), "{at:?}");
        assert_eq!(refuse.checkpoint(), untouched);
        // The untampered save restores in the same authority.
        refuse.restore(good.clone()).unwrap();
        assert_eq!(refuse.checkpoint(), good);
    }
    // The builder needs Louverance's path, before creation only.
    assert!(fixture(true, true)
        .with_cop_three_paths(true)
        .is_err_and(|e| e.contains("Louverance's path") || e.contains("before creation")));
    // Every reach knows the new battlefields only through the capability.
    for i in [HEAD_WIND, FLAMES] {
        assert!(!Reach {
            three_paths: false,
            ..Reach::ALL
        }
        .battlefield(i));
        assert!(Reach::ALL.battlefield(i));
    }
}

/// Records saved while Head Wind's pets were opponents that had to fall
/// (before they were called pets) load unchanged: one with its three
/// Shikaree down and a pet standing is won at the first tick, as the last
/// Shikaree's fall wins it now; one with a pet's defeat recorded stays open
/// and needs only its Shikaree.
#[test]
fn head_wind_records_from_before_its_pets_were_called_load_and_settle() {
    let mut h = at_three_paths();
    ulmia_talks(&mut h);
    into_head_wind(&mut h);
    let open = h.checkpoint();
    let legacy = |mask: u8| {
        let mut cp = open.clone();
        let mut bytes = cp.cop_battlefields.encode().unwrap();
        assert_eq!(&bytes[..8], b"FFXIBCF2");
        bytes[13] = mask;
        cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
        cp
    };
    // The three Shikaree down, both pets standing (bits 3 and 4 clear).
    let settled = legacy(0b00111);
    let mut c = cold(&settled, Place::Boneyard);
    assert_eq!(c.checkpoint(), settled, "it loads unchanged");
    assert!(c.state.cop_battlefields.settled());
    rested(&mut c);
    c.advance(1. / 60. + 1e-4).unwrap();
    assert!(c.state.cop_battlefields.won(HEAD_WIND));
    assert_eq!(c.state.cop_battlefields.active(), None);
    assert_eq!(field_logs(&c).last(), Some(&(HEAD_WIND as u8, Event::Won)));
    assert!(!c.state.cop.has(ULMIA_PATH));
    assert_eq!(c.state.cop.completed(), THREE_PATHS);
    for id in SHIKAREE.into_iter().chain(PETS) {
        assert!(!c.state.npc_visible(id));
    }
    // The won record Continues exactly; Flames for the Dead opens after it.
    let won = c.checkpoint();
    assert_eq!(cold(&won, Place::Boneyard).checkpoint(), won);
    into_flames(&mut c);
    // Shikaree Z and her Wyvern down: open, Shikaree Y and X to fall.
    let partial = legacy(0b01001);
    let mut c = cold(&partial, Place::Boneyard);
    assert_eq!(c.checkpoint(), partial);
    assert!(!c.state.cop_battlefields.settled());
    rested(&mut c);
    c.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(c.state.cop_battlefields.active_index(), Some(HEAD_WIND));
    assert!(!c.state.npc_visible(SHIKAREE[0]) && !c.state.npc_visible(PETS[0]));
    assert!(c.state.npc_visible(SHIKAREE[1]) && c.state.npc_visible(SHIKAREE[2]));
    fight(&mut c, SHIKAREE[1]);
    fight(&mut c, SHIKAREE[2]);
    assert!(c.state.cop_battlefields.won(HEAD_WIND));
    // The new rule never writes such a record: a fresh fight's pets record
    // nothing, and its third Shikaree's fall closes it.
    let fields = c.state.cop_battlefields;
    fields.validate().unwrap();
}
