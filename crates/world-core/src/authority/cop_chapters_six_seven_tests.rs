//! Chains of Promathia chapters 6 and 7 (27I) through the ordinary Interact
//! and combat commands with no seeded completion: 1-1 to 5-3 as in 27H2
//! (every fight real, all three paths walked), then 6-1 at the Marble Bridge
//! door, 6-2 A Place to Return against the three Warders, 6-3 at Mathilde,
//! 6-4 One to be Feared (five Mammets, then Omega, then Ultima), 7-1 at the
//! Walnut Door, 7-2 at the Marble Bridge door, 7-3 at Cid, 7-4 Calm Before
//! the Storm (the Cryptonberries, then Boggelmann) and 7-5 The Warrior's Path
//! against Tenzen, up to the stop at 8-1. Losses (knockout, time), wrong
//! order, policy and r10-catalog refusals, tampered records and cold
//! restores (including the wide BCF3 ledger) are covered too. Analytical
//! fixtures: `cop_chapter_five_tests::place` (a speaker at +2 X, an object
//! at +4 Z, the chapter 6 and 7 entrances from -6 X, opponents from +10 Z).
use super::cop_chapter_five_tests::{
    engage, field_logs, fight, fixture, mission_logs, pages, place, rested, talk_at, Place,
};
use super::cop_three_paths_tests::{
    at_three_paths, louverance_path, status, tenzen_path, ulmia_path, with_paths,
};
use super::test_walks::walked;
use super::*;
use crate::battlefield::Event;
use crate::cop_missions::{
    Reach, BOGGELMANN_BATTLEFIELD, BOGGELMANN_ENTRANCE, CHAPTER_EIGHT_NOTE, CHAPTER_SIX_NOTE, CID,
    CRYPTONBERRY_BATTLEFIELD, CRYPTONBERRY_ENTRANCE, FEARED_BATTLEFIELD, FEARED_ENTRANCE,
    FOR_WHOM_THE_VERSE, GARDEN_OF_ANTIQUITY, MARBLE_BRIDGE_DOOR, MATHILDES_SON, WALNUT_DOOR,
    WARDERS_BATTLEFIELD, WARDERS_ENTRANCE, WARRIORS_PATH_BATTLEFIELD, WARRIORS_PATH_ENTRANCE,
};
use crate::key_items::KeyItem;
use crate::mission_line as ml;
use crate::promathia_zones as pz;

const MAMMETS: [u32; 5] = [
    pz::FEARED_FOES[0].id,
    pz::FEARED_FOES[1].id,
    pz::FEARED_FOES[2].id,
    pz::FEARED_FOES[3].id,
    pz::FEARED_FOES[4].id,
];
const OMEGA: u32 = pz::FEARED_FOES[5].id;
const ULTIMA: u32 = pz::FEARED_FOES[6].id;
const TENZEN: u32 = pz::TENZEN_FOES[0].id;
const BOGGELMANN: u32 = pz::BOGGELMANN_FOES[0].id;
const WARDERS: [u32; 3] = [
    pz::WARDER_FOES[0].id,
    pz::WARDER_FOES[1].id,
    pz::WARDER_FOES[2].id,
];
const CRYPTONBERRIES: [u32; 4] = [
    pz::CRYPTONBERRY_FOES[0].id,
    pz::CRYPTONBERRY_FOES[1].id,
    pz::CRYPTONBERRY_FOES[2].id,
    pz::CRYPTONBERRY_FOES[3].id,
];

/// The r11 shape: every earlier capability and chapters 6 and 7.
pub(super) fn with_six(mut h: Authority) -> Authority {
    h.state.cop_chapters_six_seven = true;
    h.refresh_task_pages();
    h
}

/// 1-1 to 5-3 unseeded (the 27H2 walk), in the r11 catalog: the line waits
/// at 6-1 with nothing staged yet.
pub(super) fn at_six_one() -> Authority {
    walked!("at_six_one", || {
        let mut h = with_six(at_three_paths());
        louverance_path(&mut h);
        tenzen_path(&mut h, true);
        ulmia_path(&mut h);
        assert_eq!(h.state.cop.completed(), FOR_WHOM_THE_VERSE);
        h
    })
}

/// A cold restore of `cp` standing in `at`, with the r11 catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = with_six(with_paths(fixture(true, true)));
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// A fresh authority standing in `at` with the r10 catalog (no chapters 6
/// and 7).
fn r10(at: Place) -> Authority {
    let mut h = with_paths(fixture(true, true));
    place(&mut h, at);
    h
}

/// Stand 1 m from `id` (an entrance or speaker of the loaded area) and
/// examine it.
pub(super) fn use_at(h: &mut Authority, id: u32) -> bool {
    let at = h.state.npcs.iter().find(|n| n.id == id).unwrap().position;
    h.state.player.position = at + Vec3::X;
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    h.state.player.position = Vec3::ZERO;
    opened
}

fn send(h: &mut Authority, command: Command) -> bool {
    super::cop_chapter_five_tests::send(h, command)
}

/// Examine an entrance, which must open battlefield `index`.
pub(super) fn open(h: &mut Authority, at: Place, entrance: u32, index: usize) {
    place(h, at);
    assert!(
        pages(h, entrance)[0].contains("Examine it to enter"),
        "{:?}",
        pages(h, entrance)
    );
    assert!(use_at(h, entrance));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(index));
    assert_eq!(field_logs(h).last(), Some(&(index as u8, Event::Entered)));
}

/// One talk that must complete exactly `step`.
fn stage(h: &mut Authority, at: Place, id: u32, step: u8, object: bool) {
    place(h, at);
    assert_eq!(h.state.cop.completed(), step);
    if object {
        assert!(use_at(h, id));
    } else {
        assert!(talk_at(h, 1.));
    }
    assert_eq!(h.state.cop.completed(), step + 1, "{at:?}");
    assert_eq!(mission_logs(h).last(), Some(&step));
}

/// The Warders: all three fall, which completes 6-2.
fn place_to_return(h: &mut Authority) {
    open(
        h,
        Place::Misareaux,
        WARDERS_ENTRANCE.id,
        WARDERS_BATTLEFIELD,
    );
    for id in WARDERS {
        assert!(h.state.npc_visible(id), "{id:#010x}");
    }
    assert!(!h.state.npc_visible(BOGGELMANN), "not this fight's");
    for id in [WARDERS[2], WARDERS[0]] {
        fight(h, id);
        assert_eq!(h.state.cop.completed(), ml::A_PLACE_TO_RETURN);
    }
    fight(h, WARDERS[1]);
    assert_eq!(h.state.cop.completed(), ml::MORE_QUESTIONS);
    assert_eq!(mission_logs(h).last(), Some(&ml::A_PLACE_TO_RETURN));
}

/// What One to be Feared shows: the visibility of its seven, in order.
fn shown(h: &Authority) -> Vec<bool> {
    pz::FEARED_FOES
        .iter()
        .map(|f| h.state.npc_visible(f.id))
        .collect()
}

/// 6-1 to 6-3, then the Airship Door opens One to be Feared.
pub(super) fn into_feared(h: &mut Authority) {
    stage(
        h,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        FOR_WHOM_THE_VERSE,
        true,
    );
    place_to_return(h);
    stage(
        h,
        Place::Selbina,
        MATHILDES_SON.id,
        ml::MORE_QUESTIONS,
        false,
    );
    open(h, Place::Den, FEARED_ENTRANCE.id, FEARED_BATTLEFIELD);
    assert_eq!(shown(h), [true, true, true, true, true, false, false]);
}

/// One to be Feared, every wave, then 7-1 to 7-3.
pub(super) fn feared_to_seven_three(h: &mut Authority) {
    for id in MAMMETS {
        fight(h, id);
    }
    fight(h, OMEGA);
    fight(h, ULTIMA);
    assert_eq!(h.state.cop.completed(), ml::CHAINS_AND_BONDS);
    stage(
        h,
        Place::Safehold,
        WALNUT_DOOR.id,
        ml::CHAINS_AND_BONDS,
        true,
    );
    stage(
        h,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        ml::FLAMES_IN_THE_DARKNESS,
        true,
    );
    stage(h, Place::Metalworks, CID.id, ml::FIRE_IN_THE_EYES, false);
}

/// The stop at 8-1: named, exact on two cold Continues, ledger wide.
fn at_the_stop(h: &mut Authority, at: Place) {
    assert_eq!(h.state.cop.completed(), GARDEN_OF_ANTIQUITY);
    assert!(h.state.key_items.has(KeyItem::LightOfAltaieu));
    let s = status(h);
    assert!(s.contains("Garden of Antiquity (unavailable)"), "{s}");
    assert!(s.contains(CHAPTER_EIGHT_NOTE), "{s}");
    place(h, Place::Den);
    assert_eq!(
        pages(h, WARRIORS_PATH_ENTRANCE.id).last().unwrap(),
        CHAPTER_EIGHT_NOTE
    );
    assert!(!h.state.npc_visible(TENZEN));
    // Nothing opens or changes after the stop.
    let end = h.checkpoint();
    for id in [WARRIORS_PATH_ENTRANCE.id, FEARED_ENTRANCE.id] {
        use_at(h, id);
    }
    place(h, Place::MarbleBridge);
    use_at(h, MARBLE_BRIDGE_DOOR.id);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop, end.cop);
    // Two cold Continues of the stop are identical and exact; the ledger is
    // the wide BCF3 layout with all eighteen wins.
    place(h, at);
    let done = h.checkpoint();
    let fields = done.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x3ffff
    );
    assert_eq!(u32::from_le_bytes(fields[12..16].try_into().unwrap()), 0);
    let first = cold(&done, at);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        first.checkpoint().cop_battlefields.encode().unwrap(),
        fields
    );
    assert_eq!(cold(&first.checkpoint(), at).checkpoint(), done);
}

/// 1-1 to 7-5 unseeded with every fight real (the 27I walk without its
/// checks), for the chapter 8 walk (27J): the line then waits at 8-1.
pub(super) fn through_seven_five(h: &mut Authority) {
    into_feared(h);
    feared_to_seven_three(h);
    open(
        h,
        Place::Carpenters,
        CRYPTONBERRY_ENTRANCE.id,
        CRYPTONBERRY_BATTLEFIELD,
    );
    for id in CRYPTONBERRIES {
        fight(h, id);
    }
    open(
        h,
        Place::Misareaux,
        BOGGELMANN_ENTRANCE.id,
        BOGGELMANN_BATTLEFIELD,
    );
    fight(h, BOGGELMANN);
    open(
        h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    fight(h, TENZEN);
    assert_eq!(h.state.cop.completed(), GARDEN_OF_ANTIQUITY);
}

#[test]
fn promathia_walkthrough_one_one_to_seven_five_with_every_fight_real() {
    let mut h = at_six_one();
    assert_eq!(
        status(&h),
        "Chains of Promathia: For Whom the Verse is Sung."
    );
    // The chapters' opponents are hidden until their battlefields open.
    for (at, ids) in [
        (Place::Misareaux, &[WARDERS[0], BOGGELMANN][..]),
        (Place::Carpenters, &CRYPTONBERRIES[..]),
        (Place::Den, &[MAMMETS[0], OMEGA, ULTIMA, TENZEN][..]),
    ] {
        place(&mut h, at);
        for id in ids {
            assert!(!h.state.npc_visible(*id), "{at:?} {id:#010x}");
        }
    }
    into_feared(&mut h);
    // Mammets fall in any order; Omega waits for the fifth.
    for id in [MAMMETS[3], MAMMETS[0], MAMMETS[4], MAMMETS[1]] {
        fight(&mut h, id);
        assert!(!h.state.npc_visible(OMEGA));
    }
    // Mid-fight (BCF2, index 14): a cold Continue is exact and shows the
    // same wave.
    let mid = h.checkpoint();
    let fields = mid.cop_battlefields.encode().unwrap();
    assert_eq!((&fields[..8], fields[8]), (&b"FFXIBCF2"[..], 15));
    let mut c = cold(&mid, Place::Den);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(shown(&c), [false, false, true, false, false, false, false]);
    for x in [&mut h, &mut c] {
        fight(x, MAMMETS[2]);
        assert_eq!(shown(x), [false, false, false, false, false, true, false]);
        fight(x, OMEGA);
        assert_eq!(shown(x), [false, false, false, false, false, false, true]);
        fight(x, ULTIMA);
        assert_eq!(x.state.cop.completed(), ml::CHAINS_AND_BONDS);
        assert_eq!(
            field_logs(x).last(),
            Some(&(FEARED_BATTLEFIELD as u8, Event::Won))
        );
    }
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    // 7-1 to 7-3: the Walnut Door, the Marble Bridge door and Cid speak a
    // second time, for their chapter 7 stages.
    place(&mut h, Place::Safehold);
    assert!(pages(&h, WALNUT_DOOR.id)[0].contains("a harp falls silent"));
    stage(
        &mut h,
        Place::Safehold,
        WALNUT_DOOR.id,
        ml::CHAINS_AND_BONDS,
        true,
    );
    stage(
        &mut h,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        ml::FLAMES_IN_THE_DARKNESS,
        true,
    );
    assert!(pages(&h, MARBLE_BRIDGE_DOOR.id)
        .iter()
        .any(|l| l.contains("Tenzen")));
    stage(
        &mut h,
        Place::Metalworks,
        CID.id,
        ml::FIRE_IN_THE_EYES,
        false,
    );
    // 7-4: the Cryptonberries first. Their battlefield (index 16) is the
    // first the ledger writes wide; a mid-fight cold Continue writes,
    // reads and re-encodes the BCF3 record exactly.
    open(
        &mut h,
        Place::Carpenters,
        CRYPTONBERRY_ENTRANCE.id,
        CRYPTONBERRY_BATTLEFIELD,
    );
    for id in CRYPTONBERRIES {
        assert!(h.state.npc_visible(id));
    }
    fight(&mut h, CRYPTONBERRIES[0]);
    fight(&mut h, CRYPTONBERRIES[2]);
    // As a save does, the called pets (the Assassin's elemental) leave
    // first (`crate::monster_pets`).
    h.dismiss_quest_spawns().unwrap();
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(&wide[..8], b"FFXIBCF3");
    assert_eq!(u32::from_le_bytes(wide[8..12].try_into().unwrap()), 0x7fff);
    let packed = u32::from_le_bytes(wide[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, CRYPTONBERRY_BATTLEFIELD as u32 + 1);
    assert_eq!((packed >> 18) & 0xff, 0b0101);
    let mut c = cold(&mid, Place::Carpenters);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(c.checkpoint().cop_battlefields.encode().unwrap(), wide);
    assert!(!c.state.npc_visible(CRYPTONBERRIES[2]) && c.state.npc_visible(CRYPTONBERRIES[1]));
    for x in [&mut h, &mut c] {
        fight(x, CRYPTONBERRIES[1]);
        fight(x, CRYPTONBERRIES[3]);
        assert!(x.state.cop_battlefields.won(CRYPTONBERRY_BATTLEFIELD));
        assert_eq!(
            x.state.cop.completed(),
            ml::CALM_BEFORE_THE_STORM,
            "Boggelmann remains"
        );
    }
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    // A cold Continue between the two 7-4 wins keeps the wide record.
    h.dismiss_quest_spawns().unwrap();
    let between = h.checkpoint();
    assert_eq!(cold(&between, Place::Carpenters).checkpoint(), between);
    // Then Boggelmann (index 15): the second win completes 7-4.
    open(
        &mut h,
        Place::Misareaux,
        BOGGELMANN_ENTRANCE.id,
        BOGGELMANN_BATTLEFIELD,
    );
    assert!(!h.state.npc_visible(WARDERS[0]), "the Warders are gone");
    fight(&mut h, BOGGELMANN);
    assert_eq!(h.state.cop.completed(), ml::WARRIORS_PATH);
    assert_eq!(mission_logs(&h).last(), Some(&ml::CALM_BEFORE_THE_STORM));
    // 7-5: the Iron Gate opens The Warrior's Path; mid-fight the wide
    // record carries the open index 17; Tenzen's defeat completes 7-5 with
    // the Light of Al'Taieu.
    open(
        &mut h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    assert!(h.state.npc_visible(TENZEN));
    for id in MAMMETS.iter().chain([&OMEGA, &ULTIMA]) {
        assert!(!h.state.npc_visible(*id));
    }
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(&wide[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(wide[12..16].try_into().unwrap()) >> 26,
        WARRIORS_PATH_BATTLEFIELD as u32 + 1
    );
    assert_eq!(cold(&mid, Place::Den).checkpoint(), mid);
    assert!(!h.state.key_items.has(KeyItem::LightOfAltaieu));
    fight(&mut h, TENZEN);
    assert_eq!(mission_logs(&h).last(), Some(&ml::WARRIORS_PATH));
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
    assert!(
        line.contains("Key item obtained: Light of Al'Taieu"),
        "{line}"
    );
    at_the_stop(&mut h, Place::Den);
}

#[test]
fn one_to_be_feared_and_the_warriors_path_are_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_six_one();
    into_feared(&mut h);
    // Every Mammet down, then a knockout against Omega loses the fight:
    // everyone hides, and the retry starts from the first wave.
    for id in MAMMETS {
        fight(&mut h, id);
    }
    engage(&mut h, OMEGA);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert_eq!(shown(&h), [false; 7]);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(FEARED_BATTLEFIELD as u8, Event::Fell))
    );
    assert_eq!(h.state.cop.completed(), ml::ONE_TO_BE_FEARED);
    rested(&mut h);
    open(&mut h, Place::Den, FEARED_ENTRANCE.id, FEARED_BATTLEFIELD);
    assert_eq!(shown(&h), [true, true, true, true, true, false, false]);
    // Then the time runs out (forty-five minutes): lost again, and the log
    // names the Airship Door.
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    assert_eq!(
        u32::from_le_bytes(bytes[9..13].try_into().unwrap()),
        45 * 60 * 60
    );
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(
        field_logs(&h).last(),
        Some(&(FEARED_BATTLEFIELD as u8, Event::TimedOut))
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
    assert!(line.contains("examine the Airship Door"), "{line}");
    // Won on the third attempt.
    open(&mut h, Place::Den, FEARED_ENTRANCE.id, FEARED_BATTLEFIELD);
    feared_to_seven_three(&mut h);
    // 7-4 in the other order: Boggelmann first, then the Cryptonberries.
    open(
        &mut h,
        Place::Misareaux,
        BOGGELMANN_ENTRANCE.id,
        BOGGELMANN_BATTLEFIELD,
    );
    fight(&mut h, BOGGELMANN);
    assert_eq!(h.state.cop.completed(), ml::CALM_BEFORE_THE_STORM);
    assert!(h.state.cop_battlefields.narrow(), "index 15 is narrow");
    open(
        &mut h,
        Place::Carpenters,
        CRYPTONBERRY_ENTRANCE.id,
        CRYPTONBERRY_BATTLEFIELD,
    );
    for id in CRYPTONBERRIES {
        fight(&mut h, id);
    }
    assert_eq!(h.state.cop.completed(), ml::WARRIORS_PATH);
    // The Warrior's Path: lost by knockout, then by time (in the wide
    // record), then won.
    open(
        &mut h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    engage(&mut h, TENZEN);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(
        field_logs(&h).last(),
        Some(&(WARRIORS_PATH_BATTLEFIELD as u8, Event::Fell))
    );
    assert!(!h.state.npc_visible(TENZEN));
    assert!(!h.state.key_items.has(KeyItem::LightOfAltaieu));
    rested(&mut h);
    open(
        &mut h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    assert_eq!(&bytes[..8], b"FFXIBCF3");
    let packed = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    bytes[12..16]
        .copy_from_slice(&(packed & !(crate::battlefield::WIDE_TICKS - 1) | 1).to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(
        field_logs(&h).last(),
        Some(&(WARRIORS_PATH_BATTLEFIELD as u8, Event::TimedOut))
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
    assert!(line.contains("examine the Iron Gate"), "{line}");
    open(
        &mut h,
        Place::Den,
        WARRIORS_PATH_ENTRANCE.id,
        WARRIORS_PATH_BATTLEFIELD,
    );
    fight(&mut h, TENZEN);
    at_the_stop(&mut h, Place::Den);
}

#[test]
fn chapters_six_and_seven_open_only_in_order() {
    // Before 6-1 nobody records or opens anything (the line is at 5-3).
    let mut early = with_six(at_three_paths());
    for (at, id) in [
        (Place::MarbleBridge, MARBLE_BRIDGE_DOOR.id),
        (Place::Misareaux, WARDERS_ENTRANCE.id),
        (Place::Den, FEARED_ENTRANCE.id),
        (Place::Den, WARRIORS_PATH_ENTRANCE.id),
        (Place::Carpenters, CRYPTONBERRY_ENTRANCE.id),
    ] {
        place(&mut early, at);
        use_at(&mut early, id);
    }
    place(&mut early, Place::Selbina);
    talk_at(&mut early, 1.);
    assert_eq!(early.state.cop.completed(), ml::THREE_PATHS);
    assert_eq!(early.state.cop_battlefields.active(), None);
    place(&mut early, Place::MarbleBridge);
    assert!(pages(&early, MARBLE_BRIDGE_DOOR.id)[0].contains("is shut"));
    // At 6-1: Mathilde, the Airship Door, the Iron Gate, the Storage
    // Compartment and the Carpenters' "???" wait their turns; the Warders'
    // gate is dormant until 6-1 is done.
    let mut h = at_six_one();
    place(&mut h, Place::Selbina);
    assert!(
        pages(&h, MATHILDES_SON.id)[0].contains("carrying cloth"),
        "{:?}",
        pages(&h, MATHILDES_SON.id)
    );
    talk_at(&mut h, 1.);
    for (at, id) in [
        (Place::Misareaux, WARDERS_ENTRANCE.id),
        (Place::Misareaux, BOGGELMANN_ENTRANCE.id),
        (Place::Den, FEARED_ENTRANCE.id),
        (Place::Den, WARRIORS_PATH_ENTRANCE.id),
        (Place::Carpenters, CRYPTONBERRY_ENTRANCE.id),
    ] {
        place(&mut h, at);
        assert!(!pages(&h, id)[0].contains("Examine it"), "{at:?}");
        use_at(&mut h, id);
        assert_eq!(h.state.cop_battlefields.active(), None, "{at:?}");
    }
    // Cid keeps his 3-1 after-text; the Walnut Door its 4-1 one.
    place(&mut h, Place::Metalworks);
    assert!(pages(&h, CID.id)[0].contains("schematics again"));
    talk_at(&mut h, 1.);
    place(&mut h, Place::Safehold);
    use_at(&mut h, WALNUT_DOOR.id);
    assert_eq!(h.state.cop.completed(), FOR_WHOM_THE_VERSE);
    // The authority refuses a later entrance directly, too.
    assert!(!super::cop_actions::talk(&mut h.state, FEARED_ENTRANCE.id).unwrap());
    stage(
        &mut h,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        FOR_WHOM_THE_VERSE,
        true,
    );
    // The Marble Bridge door does not complete 7-2 early.
    use_at(&mut h, MARBLE_BRIDGE_DOOR.id);
    assert_eq!(h.state.cop.completed(), ml::A_PLACE_TO_RETURN);
    // Hidden opponents of an unopened fight are ignored by the shared
    // victory path.
    place(&mut h, Place::Den);
    let before = h.state.cop_battlefields;
    for id in MAMMETS.iter().chain([&OMEGA, &ULTIMA, &TENZEN]) {
        assert!(!h.state.npc_visible(*id));
        super::cop_actions::defeat(&mut h.state, *id).unwrap();
    }
    assert_eq!(h.state.cop_battlefields, before, "nothing recorded");
    // Mid-Warders, no other entrance opens, and a Warder defeat outside
    // the open fight records nothing.
    open(
        &mut h,
        Place::Misareaux,
        WARDERS_ENTRANCE.id,
        WARDERS_BATTLEFIELD,
    );
    fight(&mut h, WARDERS[0]);
    let mid = h.state.cop_battlefields;
    assert!(pages(&h, WARDERS_ENTRANCE.id)[0].contains("risen round the gate"));
    use_at(&mut h, WARDERS_ENTRANCE.id);
    use_at(&mut h, BOGGELMANN_ENTRANCE.id);
    assert!(!h.state.npc_visible(BOGGELMANN));
    super::cop_actions::defeat(&mut h.state, BOGGELMANN).unwrap();
    assert_eq!(h.state.cop_battlefields, mid);
    fight(&mut h, WARDERS[1]);
    fight(&mut h, WARDERS[2]);
    assert_eq!(h.state.cop.completed(), ml::MORE_QUESTIONS);
    // One to be Feared out of turn: Omega and Ultima hide behind the
    // Mammets, and their defeats outside their wave record nothing.
    stage(
        &mut h,
        Place::Selbina,
        MATHILDES_SON.id,
        ml::MORE_QUESTIONS,
        false,
    );
    open(&mut h, Place::Den, FEARED_ENTRANCE.id, FEARED_BATTLEFIELD);
    let open_fields = h.state.cop_battlefields;
    for id in [OMEGA, ULTIMA, TENZEN] {
        assert!(!h.state.npc_visible(id));
        super::cop_actions::defeat(&mut h.state, id).unwrap();
    }
    assert_eq!(h.state.cop_battlefields, open_fields);
    // The Iron Gate stays shut while the Airship Door's fight is open.
    use_at(&mut h, WARRIORS_PATH_ENTRANCE.id);
    assert_eq!(
        h.state.cop_battlefields.active_index(),
        Some(FEARED_BATTLEFIELD)
    );
    feared_to_seven_three(&mut h);
    // At 7-4 the Iron Gate waits for both fields.
    place(&mut h, Place::Den);
    assert!(pages(&h, WARRIORS_PATH_ENTRANCE.id)[0].contains("is shut"));
    use_at(&mut h, WARRIORS_PATH_ENTRANCE.id);
    assert_eq!(h.state.cop_battlefields.active(), None);
}

#[test]
fn chapters_six_and_seven_need_the_policy_the_r11_catalog_and_agreeing_records() {
    // The r10 catalog: the line keeps the 27H2 stop at 6-1 with its text,
    // the Marble Bridge door and Mathilde say nothing, and no entrance
    // opens.
    let mut old = at_three_paths();
    louverance_path(&mut old);
    tenzen_path(&mut old, true);
    ulmia_path(&mut old);
    let s = status(&old);
    assert!(
        s.contains("For Whom the Verse is Sung (unavailable)") && s.contains(CHAPTER_SIX_NOTE),
        "{s}"
    );
    place(&mut old, Place::MarbleBridge);
    assert!(pages(&old, MARBLE_BRIDGE_DOOR.id).is_empty());
    use_at(&mut old, MARBLE_BRIDGE_DOOR.id);
    place(&mut old, Place::Selbina);
    assert!(pages(&old, MATHILDES_SON.id).is_empty());
    talk_at(&mut old, 1.);
    for (at, id) in [
        (Place::Misareaux, WARDERS_ENTRANCE.id),
        (Place::Den, FEARED_ENTRANCE.id),
        (Place::Carpenters, CRYPTONBERRY_ENTRANCE.id),
    ] {
        place(&mut old, at);
        assert!(pages(&old, id).is_empty(), "{at:?}");
        use_at(&mut old, id);
    }
    assert_eq!(old.state.cop.completed(), FOR_WHOM_THE_VERSE);
    assert_eq!(old.state.cop_battlefields.active(), None);
    // That r10-shaped save restores in both shapes; in r11 it is played.
    place(&mut old, Place::Den);
    let r10_save = old.checkpoint();
    let mut again = r10(Place::Den);
    again.restore(r10_save.clone()).unwrap();
    assert_eq!(again.checkpoint(), r10_save);
    let mut played = cold(&r10_save, Place::Den);
    assert_eq!(played.checkpoint(), r10_save);
    assert_eq!(
        status(&played),
        "Chains of Promathia: For Whom the Verse is Sung."
    );
    place(&mut played, Place::MarbleBridge);
    assert!(use_at(&mut played, MARBLE_BRIDGE_DOOR.id));
    assert_eq!(played.state.cop.completed(), ml::A_PLACE_TO_RETURN);
    // Policy off: no pages, nothing opens, the opponents never show.
    let mut off = at_six_one();
    off.state.cop_available = false;
    place(&mut off, Place::Den);
    assert!(pages(&off, FEARED_ENTRANCE.id).is_empty());
    use_at(&mut off, FEARED_ENTRANCE.id);
    for id in MAMMETS {
        assert!(!off.state.npc_visible(id));
    }
    // Saves past 6-1, mid-Warders, mid-Cryptonberries (BCF3) and at the
    // stop need the r11 catalog and the policy; refusals change nothing,
    // and each restores exactly in r11.
    let mut six_two = at_six_one();
    stage(
        &mut six_two,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        FOR_WHOM_THE_VERSE,
        true,
    );
    let mut warders = at_six_one();
    stage(
        &mut warders,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        FOR_WHOM_THE_VERSE,
        true,
    );
    open(
        &mut warders,
        Place::Misareaux,
        WARDERS_ENTRANCE.id,
        WARDERS_BATTLEFIELD,
    );
    fight(&mut warders, WARDERS[0]);
    let mut crypt = at_six_one();
    into_feared(&mut crypt);
    feared_to_seven_three(&mut crypt);
    open(
        &mut crypt,
        Place::Carpenters,
        CRYPTONBERRY_ENTRANCE.id,
        CRYPTONBERRY_BATTLEFIELD,
    );
    fight(&mut crypt, CRYPTONBERRIES[3]);
    crypt.dismiss_quest_spawns().unwrap();
    let crypt_cp = crypt.checkpoint();
    assert_eq!(
        &crypt_cp.cop_battlefields.encode().unwrap()[..8],
        b"FFXIBCF3"
    );
    for (cp, at) in [
        (six_two.checkpoint(), Place::MarbleBridge),
        (warders.checkpoint(), Place::Misareaux),
        (crypt_cp.clone(), Place::Carpenters),
    ] {
        for mut refuse in [r10(at), fixture(true, true), fixture(false, false)] {
            place(&mut refuse, at);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err(), "{at:?}");
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // Tampered records are refused even in r11: The Warrior's Path won
    // while 7-4 is current, a 7-4 win at 6-1, and the Cryptonberries open
    // at 7-3.
    let wide_with = |cp: &Checkpoint, f: &dyn Fn(&mut [u8; 16])| {
        let mut b = cp.cop_battlefields.encode().unwrap();
        f(&mut b);
        crate::battlefield::Ledger::<crate::mission_line::Promathia>::decode(&b)
    };
    let mut path_won = crypt_cp.clone();
    path_won.cop_battlefields = wide_with(&crypt_cp, &|b| {
        b[10] |= 0x02;
    })
    .unwrap();
    let mut early_win = six_two.checkpoint();
    let mut fields = early_win.cop_battlefields;
    assert!(fields.enter(BOGGELMANN_BATTLEFIELD));
    fields.resolve(crate::battlefield::Outcome::Won);
    early_win.cop_battlefields = fields;
    let mut early_open = crypt_cp.clone();
    early_open.cop = {
        let mut b = crypt_cp.cop.encode().unwrap();
        b[8] = ml::FIRE_IN_THE_EYES;
        crate::mission_line::PromathiaProgress::decode(&b).unwrap()
    };
    for (bad, at) in [
        (path_won, Place::Carpenters),
        (early_win, Place::MarbleBridge),
        (early_open, Place::Carpenters),
    ] {
        let mut refuse = with_six(with_paths(fixture(true, true)));
        place(&mut refuse, at);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(bad).is_err(), "{at:?}");
        assert_eq!(refuse.checkpoint(), untouched);
    }
    // The builder needs the three paths, before creation only.
    assert!(fixture(true, true)
        .with_cop_chapters_six_seven(true)
        .is_err_and(|e| e.contains("three paths") || e.contains("before creation")));
    // Every reach knows the new battlefields only through the capability
    // (and every earlier one).
    for i in WARDERS_BATTLEFIELD..=WARRIORS_PATH_BATTLEFIELD {
        assert!(!Reach {
            chapters_six_seven: false,
            ..Reach::ALL
        }
        .battlefield(i));
        assert!(!Reach {
            three_paths: false,
            ..Reach::ALL
        }
        .battlefield(i));
        assert!(Reach::ALL.battlefield(i));
    }
}

/// Chapters 6 and 7 name their owned events: the Marble Bridge door, the
/// Warders' win, Mathilde, One to be Feared on entry and on its win, the
/// Walnut Door, the door again and Cid; each in the zone the step is played
/// in. The record is the line's own.
#[test]
fn chapters_six_and_seven_play_their_owned_events() {
    use crate::promathia_events as pe;
    let last = |h: &Authority| {
        let c = h.state.sandoria_event.unwrap();
        assert_eq!(
            c.zone,
            h.state.area.as_ref().unwrap().binding().area_ordinal,
            "played in its own zone"
        );
        (c.zone, c.event)
    };
    let mut h = at_six_one();
    stage(
        &mut h,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        FOR_WHOM_THE_VERSE,
        true,
    );
    assert_eq!(last(&h), (pe::UPPER_JEUNO, 10011));
    place_to_return(&mut h);
    assert_eq!(last(&h), (pe::MISAREAUX, 10));
    stage(
        &mut h,
        Place::Selbina,
        MATHILDES_SON.id,
        ml::MORE_QUESTIONS,
        false,
    );
    assert_eq!(last(&h), (pe::SELBINA, 10005));
    open(&mut h, Place::Den, FEARED_ENTRANCE.id, FEARED_BATTLEFIELD);
    assert_eq!(last(&h), (pe::SEALIONS_DEN, 31));
    let entered = h.state.sandoria_event.unwrap().serial;
    for id in MAMMETS {
        fight(&mut h, id);
    }
    fight(&mut h, OMEGA);
    assert_eq!(
        h.state.sandoria_event.unwrap().serial,
        entered,
        "a defeat that does not win names nothing"
    );
    fight(&mut h, ULTIMA);
    assert_eq!(last(&h), (pe::SEALIONS_DEN, 33));
    stage(
        &mut h,
        Place::Safehold,
        WALNUT_DOOR.id,
        ml::CHAINS_AND_BONDS,
        true,
    );
    assert_eq!(last(&h), (pe::SAFEHOLD, 115));
    stage(
        &mut h,
        Place::MarbleBridge,
        MARBLE_BRIDGE_DOOR.id,
        ml::FLAMES_IN_THE_DARKNESS,
        true,
    );
    assert_eq!(last(&h), (pe::UPPER_JEUNO, 10012));
    stage(
        &mut h,
        Place::Metalworks,
        CID.id,
        ml::FIRE_IN_THE_EYES,
        false,
    );
    assert_eq!(last(&h), (pe::METALWORKS, 890));
    // The same record as the line's own walk.
    let mut plain = at_six_one();
    into_feared(&mut plain);
    feared_to_seven_three(&mut plain);
    assert_eq!(h.state.cop, plain.state.cop);
    assert_eq!(h.state.key_items, plain.state.key_items);
    assert_eq!(h.state.cop_battlefields, plain.state.cop_battlefields);
}
