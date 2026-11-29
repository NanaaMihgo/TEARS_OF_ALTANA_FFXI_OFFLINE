//! Chains of Promathia 8-4 Dawn fought in Empyreal Paradox (27Q) through the
//! ordinary Interact command with no seeded completion: 1-1 to 8-3 as in
//! 27J, then the Ru'Hmet Cermet Portal opens `battlefield::PROMATHIA[26]`,
//! the host carries the player into the arena (`ParadoxPassage`), Promathia
//! is woken on arrival and his defeat completes Dawn and the line. Also:
//! knockout and time losses, the 27K authored outcome kept valid for old
//! saves (won, or held open), policy-off and r18 refusals, and exact cold
//! Continues. Analytical fixtures: `cop_chapter_five_tests::place`
//! (Promathia at +10 Z in [`Place::Paradox`]).
use super::cop_chapter_eight_tests::{at_eight_one, one_tick_left, visible, with_eight};
use super::cop_chapter_five_tests::{
    area, field_logs, fight, fixture, mission_logs, pages, place, rested, wake, Place,
};
use super::cop_chapters_six_seven_tests::{open, use_at, with_six};
use super::cop_dawn_tests::{settle, through_eight_three, with_dawn};
use super::cop_three_paths_tests::{status, with_paths};
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, Ledger};
use crate::cop_missions::{
    DAWN, DAWN_BATTLEFIELD, DAWN_ENTRANCE, DAWN_FOUGHT_LOG, PARADOX_BATTLEFIELD,
};
use crate::promathia_zones::{self as pz, ParadoxPassage};

const PORTAL: u32 = DAWN_ENTRANCE.id;
const PROMATHIA: u32 = pz::DAWN_FOES[0].id;
const PARADOX: usize = PARADOX_BATTLEFIELD;

/// The r19 shape: the r18 Dawn catalog plus `cop-paradox.rules` and
/// Empyreal Paradox.
fn with_paradox(mut h: Authority) -> Authority {
    h.state.cop_paradox = true;
    h.refresh_task_pages();
    h
}

/// A fresh authority standing in `at`: r19 (`paradox`) or r18.
pub(super) fn catalog(at: Place, paradox: bool) -> Authority {
    let mut h = with_dawn(with_eight(with_six(with_paths(fixture(true, true)))));
    if paradox {
        h = with_paradox(h);
    }
    place(&mut h, at);
    h
}

/// A cold restore of `cp` standing in `at`.
fn cold(cp: &Checkpoint, at: Place, paradox: bool) -> Authority {
    let mut h = catalog(at, paradox);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// 1-1 to 8-3 unseeded: the line is at 8-4 Dawn (`paradox`: in r19).
pub(super) fn at_dawn(paradox: bool) -> Authority {
    walked!("at_dawn", paradox, || {
        let mut h = with_dawn(at_eight_one());
        if paradox {
            h = with_paradox(h);
        }
        through_eight_three(&mut h);
        h
    })
}

fn last_line(h: &Authority) -> String {
    // re846: a title earned follows the line it is earned by.
    h.state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line()
}

/// The portal opens the fight; the host carries the player into the arena,
/// where Promathia is woken on arrival.
pub(super) fn into_paradox(h: &mut Authority) {
    open(h, Place::RuHmetDawn, PORTAL, PARADOX);
    assert_eq!(h.state.cop.completed(), DAWN);
    assert_eq!(
        pz::paradox_transfer(area(h), &h.state.cop_battlefields),
        Some(ParadoxPassage::RuHmetToParadox)
    );
    assert!(!h.state.cop_battlefields.won(DAWN_BATTLEFIELD));
    place(h, Place::Paradox);
    assert!(!h.state.npc_visible(PROMATHIA) || h.state.cop_battlefields.standing(PROMATHIA));
    wake(h);
    assert_eq!(visible(h, &[PROMATHIA]), [true]);
    assert_eq!(
        pz::paradox_transfer(area(h), &h.state.cop_battlefields),
        None
    );
}

#[test]
fn promathia_walkthrough_one_one_to_dawn_fought_in_empyreal_paradox() {
    let mut h = at_dawn(true);
    let zilart = h.checkpoint();
    assert_eq!(status(&h), "Chains of Promathia: Dawn.");
    // Before Dawn opens, Promathia is hidden and cannot be targeted.
    place(&mut h, Place::Paradox);
    assert!(!h.state.npc_visible(PROMATHIA));
    // The portal names the real fight, not an authored outcome.
    place(&mut h, Place::RuHmetDawn);
    let p = pages(&h, PORTAL);
    assert!(
        p[0].contains("Examine it to enter") && p[1].contains("Promathia waits"),
        "{p:?}"
    );
    assert!(p.iter().all(|l| !l.contains("authored")));
    // On foot, the way into the arena is refused; out of it, too, while open.
    let (inward, out) = (
        ParadoxPassage::RuHmetToParadox,
        ParadoxPassage::ParadoxToRuHmet,
    );
    let blocked = |h: &Authority, p: ParadoxPassage| {
        pz::paradox_passage_blocker(
            p.source_scene(),
            p.destination_scene(),
            &h.state.cop_battlefields,
        )
    };
    assert!(blocked(&h, inward).is_some());
    assert_eq!(blocked(&h, out), None);
    into_paradox(&mut h);
    assert!(blocked(&h, out).is_some());
    // Mid-fight: the wide record holds index 26 open with Promathia standing;
    // a cold Continue in the arena is exact twice.
    let mid = h.checkpoint();
    let wide = mid.cop_battlefields.encode().unwrap();
    assert_eq!(&wide[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(wide[12..16].try_into().unwrap()) >> 26,
        PARADOX as u32 + 1
    );
    let mut c = cold(&mid, Place::Paradox, true);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(
        cold(&c.checkpoint(), Place::Paradox, true).checkpoint(),
        mid
    );
    wake(&mut c);
    // Promathia falls: Dawn and the line complete, by combat.
    for x in [&mut h, &mut c] {
        fight(x, PROMATHIA);
        assert!(x.state.cop_battlefields.won(PARADOX));
        assert!(!x.state.cop_battlefields.won(DAWN_BATTLEFIELD));
        assert_eq!(x.state.cop_battlefields.active(), None);
        assert_eq!(x.state.cop.completed(), DAWN + 1);
        assert!(x.state.cop.finished());
    }
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    let log = last_line(&h);
    assert!(
        log.contains("Dawn complete") && log.contains(DAWN_FOUGHT_LOG),
        "{log}"
    );
    assert!(!log.contains("Authored"), "{log}");
    assert_eq!(field_logs(&h).last(), Some(&(PARADOX as u8, Event::Won)));
    assert!(
        mission_logs(&h).last() != Some(&DAWN),
        "no authored stage line"
    );
    let won = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .filter(|e| !e.kind.is_award())
        .nth(1)
        .unwrap()
        .kind
        .line();
    assert!(
        won.contains("Empyreal Paradox: Dawn: victory. Every opponent was defeated in combat"),
        "{won}"
    );
    // Out of the arena, the host leads back to the portal.
    assert_eq!(
        pz::paradox_transfer(area(&h), &h.state.cop_battlefields),
        Some(out)
    );
    assert_eq!(blocked(&h, out), None);
    assert_eq!(
        status(&h),
        "Chains of Promathia: every mission is complete."
    );
    // The finished record: 0-22 and 26 won (Dalham and Nunyunuwi are not in
    // this catalog), nothing open, no key item, the Zilart record untouched.
    let done = h.checkpoint();
    let fields = done.cop_battlefields.encode().unwrap();
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x7f_ffff | 1 << PARADOX
    );
    assert_eq!(u32::from_le_bytes(fields[12..16].try_into().unwrap()), 0);
    assert_eq!(done.key_items, zilart.key_items);
    assert_eq!(done.zilart, zilart.zilart);
    assert_eq!(done.battlefields, zilart.battlefields);
    place(&mut h, Place::RuHmetDawn);
    assert!(pages(&h, PORTAL)[0].contains("Promathia fell"));
    use_at(&mut h, PORTAL);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.checkpoint().cop, done.cop);
    // Cold Continue of the finished line: exact twice, same bytes, in the
    // arena and (carried back) at the portal.
    let back = h.checkpoint();
    for (at, cp) in [(Place::Paradox, &done), (Place::RuHmetDawn, &back)] {
        let first = cold(cp, at, true);
        assert_eq!(first.checkpoint(), *cp);
        assert_eq!(
            first.checkpoint().cop_battlefields.encode().unwrap(),
            fields
        );
        assert_eq!(cold(&first.checkpoint(), at, true).checkpoint(), *cp);
    }
}

#[test]
fn the_dawn_fight_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_dawn(true);
    into_paradox(&mut h);
    // Knocked out: lost, Promathia hides, and the host carries the player out.
    super::cop_chapter_five_tests::engage(&mut h, PROMATHIA);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(PARADOX));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert!(!h.state.npc_visible(PROMATHIA));
    assert_eq!(field_logs(&h).last(), Some(&(PARADOX as u8, Event::Fell)));
    assert_eq!(h.state.cop.completed(), DAWN);
    assert_eq!(
        pz::paradox_transfer(area(&h), &h.state.cop_battlefields),
        Some(ParadoxPassage::ParadoxToRuHmet)
    );
    // Timed out: lost again, with the Cermet Portal named.
    rested(&mut h);
    open(&mut h, Place::RuHmetDawn, PORTAL, PARADOX);
    one_tick_left(&mut h);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(PARADOX as u8, Event::TimedOut))
    );
    assert!(last_line(&h).contains("examine the Cermet Portal"));
    assert_eq!(h.state.cop.completed(), DAWN);
    // A lost fight never settles as an authored outcome: the next examine
    // enters again, and only Promathia's defeat completes Dawn.
    rested(&mut h);
    into_paradox(&mut h);
    place(&mut h, Place::RuHmetDawn);
    use_at(&mut h, PORTAL);
    assert_eq!(h.state.cop_battlefields.active_index(), Some(PARADOX));
    assert_eq!(h.state.cop.completed(), DAWN);
    place(&mut h, Place::Paradox);
    wake(&mut h);
    fight(&mut h, PROMATHIA);
    assert!(h.state.cop_battlefields.won(PARADOX) && h.state.cop.finished());
}

#[test]
fn old_authored_dawn_saves_stay_valid_in_the_paradox_catalog() {
    // A save that won the 27K authored outcome (r13-r18) Continues exactly in
    // r19 and stays finished; nothing reopens and Promathia stays hidden.
    let mut r18 = at_dawn(false);
    open(&mut r18, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    let held = r18.checkpoint();
    settle(&mut r18);
    let authored = r18.checkpoint();
    let mut h = cold(&authored, Place::RuHmetDawn, true);
    assert_eq!(h.checkpoint(), authored);
    assert_eq!(
        cold(&h.checkpoint(), Place::RuHmetDawn, true).checkpoint(),
        authored
    );
    assert!(h.state.cop.finished());
    assert!(pages(&h, PORTAL)[0].contains("an authored outcome"));
    use_at(&mut h, PORTAL);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.checkpoint().cop, authored.cop);
    // In the arena Promathia stays hidden for that save.
    place(&mut h, Place::Paradox);
    assert!(!h.state.npc_visible(PROMATHIA));
    assert_eq!(
        pz::paradox_transfer(area(&h), &h.state.cop_battlefields),
        Some(ParadoxPassage::ParadoxToRuHmet)
    );
    // A save holding the authored record open (r13-r18) is settled by the
    // portal in r19 as it would have been, not turned into the fight.
    let mut h = cold(&held, Place::RuHmetDawn, true);
    assert_eq!(h.checkpoint(), held);
    assert_eq!(
        h.state.cop_battlefields.active_index(),
        Some(DAWN_BATTLEFIELD)
    );
    assert_eq!(
        pz::paradox_transfer(area(&h), &h.state.cop_battlefields),
        None
    );
    settle(&mut h);
    assert_eq!(h.state.cop, authored.cop);
    assert_eq!(h.state.cop_battlefields, authored.cop_battlefields);
    // A save at Dawn with nothing open (an r18 stop) is fought in r19.
    let stop = at_dawn(false).checkpoint();
    let mut h = cold(&stop, Place::RuHmetDawn, true);
    into_paradox(&mut h);
    fight(&mut h, PROMATHIA);
    assert!(h.state.cop.finished());
}

#[test]
fn the_dawn_fight_needs_the_paradox_catalog_and_agreeing_records() {
    // Policy off (the r18 shape): the portal keeps the 27K authored outcome
    // and Promathia never opens.
    let mut r18 = at_dawn(false);
    place(&mut r18, Place::RuHmetDawn);
    assert!(pages(&r18, PORTAL)[1].contains("Its outcome is authored"));
    open(&mut r18, Place::RuHmetDawn, PORTAL, DAWN_BATTLEFIELD);
    assert_eq!(status(&r18), "Chains of Promathia: Dawn.");
    // Saves holding the fight (open or won) are refused, untouched, by the
    // r18 shape, by a catalog with the Promathia policy off and by earlier
    // ones; each Continues exactly in r19.
    let mut h = at_dawn(true);
    into_paradox(&mut h);
    let open_save = h.checkpoint();
    fight(&mut h, PROMATHIA);
    let done = h.checkpoint();
    for cp in [open_save, done.clone()] {
        let mut off = catalog(Place::RuHmetDawn, true);
        off.state.cop_available = false;
        for mut refuse in [
            catalog(Place::RuHmetDawn, false),
            off,
            fixture(true, true),
            fixture(false, false),
        ] {
            let untouched = refuse.checkpoint();
            let error = refuse.restore(cp.clone()).unwrap_err();
            assert!(!error.is_empty());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, Place::Paradox, true).checkpoint(), cp);
    }
    let mut r18 = catalog(Place::RuHmetDawn, false);
    assert!(r18
        .restore(done.clone())
        .unwrap_err()
        .contains("Empyreal Paradox"));
    // Tampered: finished with both Dawn wins, or with neither, is refused
    // even in r19.
    for wins in [
        0x7f_ffffu32 | 1 << DAWN_BATTLEFIELD | 1 << PARADOX,
        0x7f_ffff,
    ] {
        let mut bad = done.clone();
        let mut b = bad.cop_battlefields.encode().unwrap();
        b[8..12].copy_from_slice(&wins.to_le_bytes());
        bad.cop_battlefields = Ledger::decode(&b).unwrap();
        let mut refuse = catalog(Place::RuHmetDawn, true);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(bad).is_err());
        assert_eq!(refuse.checkpoint(), untouched);
    }
    // The builder needs the Dawn capability, before creation only.
    assert!(with_eight(with_six(with_paths(fixture(true, true))))
        .with_cop_paradox(true)
        .is_err_and(|e| e.contains("Dawn policy") || e.contains("before creation")));
    let mut off = with_dawn(with_eight(with_six(with_paths(fixture(true, true)))));
    off.state.cop_available = false;
    assert!(off.with_cop_paradox(true).is_err());
    // Policy off at Dawn: no pages, nothing opens.
    let mut off = at_dawn(true);
    off.state.cop_available = false;
    place(&mut off, Place::RuHmetDawn);
    assert!(pages(&off, PORTAL).is_empty());
    use_at(&mut off, PORTAL);
    assert_eq!(off.state.cop_battlefields.active(), None);
    assert_eq!(off.state.cop.completed(), DAWN);
}
