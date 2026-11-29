//! Rise of the Zilart's Apocalypse Nigh fought in Empyreal Paradox (27R)
//! through the ordinary Interact and combat commands with no seeded
//! completion: Chains of Promathia 1-1 to 8-4 Dawn (won against Promathia,
//! 27Q), then Zilart 1 to 18, then the Ru'Aun Pincerstone opens
//! `battlefield::ZILART[7]`, the host carries the player into Empyreal
//! Paradox's second arena (`zilart_paradox::NighPassage`), Kam'lanaut and
//! Eald'narche are woken on arrival, and their defeat completes Apocalypse
//! Nigh; The Last Verse then finishes the line. Also: the Pincerstone waiting
//! for Dawn, knockout and time losses, the 26S authored outcome kept valid for
//! old saves (won, or held open), policy-off and r19 refusals, and exact cold
//! Continues. Analytical fixtures, as `zilart_line_tests` and
//! `cop_paradox_tests`.
use super::cop_chapter_five_tests::Place;
use super::cop_paradox_tests::{at_dawn, catalog, into_paradox};
use super::test_walks::walked;
use super::zilart_line_tests::{
    at, complete, field_logs, fight, mission_logs, pages, rested, talk,
};
use super::*;
use crate::battlefield::{Event, Record};
use crate::zilart_missions::PINCERSTONE;
use crate::zilart_paradox::{self as zp, NighPassage, AUTHORED, FOUGHT, NIGH_FOES, STEP};

const S: usize = STEP as usize;
const KAM: u32 = NIGH_FOES[0].id;
const EALD: u32 = NIGH_FOES[1].id;

/// The r20 shape: the r19 catalog plus `zilart-paradox.rules` and the pair.
fn with_nigh(mut h: Authority) -> Authority {
    h.state.zilart_paradox = true;
    h.refresh_task_pages();
    h
}

/// Chains of Promathia walked unseeded to its end (Dawn won in Empyreal
/// Paradox), then Zilart 1 to 18 (`nigh`: in r20, else r19).
fn at_nigh(nigh: bool) -> Authority {
    walked!("at_nigh", nigh, || {
        let mut h = at_dawn(true);
        into_paradox(&mut h);
        super::cop_chapter_five_tests::fight(&mut h, crate::promathia_zones::DAWN_FOES[0].id);
        assert!(h.state.cop.finished());
        if nigh {
            h = with_nigh(h);
        }
        for step in 0..S {
            complete(&mut h, step);
        }
        assert_eq!(h.state.zilart.completed(), STEP);
        h
    })
}

/// Empyreal Paradox as the r20 catalog stages it: Promathia and the pair,
/// each 8 m apart along +Z (outside their mutual reach); the player at the
/// origin.
fn paradox(h: &mut Authority) {
    use crate::area::{Actor, Binding, Definition, Role};
    let z = crate::promathia_zones::EMPYREAL_PARADOX;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        ..h.state.area.as_ref().unwrap().binding()
    };
    let actors = crate::promathia_zones::DAWN_FOES
        .iter()
        .chain(&NIGH_FOES)
        .enumerate()
        .map(|(i, f)| Actor {
            id: f.id,
            source_row: f.row,
            name: f.name.into(),
            home: Vec3::new(0., 0., 10. + 8. * i as f32),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.practice = None;
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

/// The arena wake the host applies on arrival.
fn wake(h: &mut Authority) {
    let area = h.state.area.clone();
    let fields = h.state.battlefields;
    assert!(crate::battlefield::wake_arena(
        area.as_deref(),
        &fields,
        &mut h.state.area_combat,
        &mut h.state.area_motion,
    )
    .unwrap());
}

fn area(h: &Authority) -> u16 {
    h.state.area.as_ref().unwrap().binding().area_ordinal
}

/// The host's Nigh passage for the current area, standing on the second
/// arena's floor where the host would have set the player down.
fn transfer(h: &Authority) -> Option<NighPassage> {
    zp::transfer(area(h), zp::ARRIVAL, &h.state.battlefields)
}

/// The Pincerstone opens the fight; the host carries the player in, where
/// the pair is woken on arrival.
fn into_nigh(h: &mut Authority) {
    at(h, S);
    assert!(talk(h));
    assert_eq!(h.state.battlefields.active_index(), Some(FOUGHT));
    assert_eq!(field_logs(h).last(), Some(&(FOUGHT as u8, Event::Entered)));
    assert_eq!(transfer(h), Some(NighPassage::RuAunToParadox));
    paradox(h);
    wake(h);
    assert_eq!(transfer(h), None, "the open fight keeps the player");
    assert!(zp::holds(area(h), &h.state.battlefields));
    for id in [KAM, EALD] {
        assert!(h.state.npc_visible(id), "{id:#010x}");
    }
    assert!(!h.state.npc_visible(crate::promathia_zones::DAWN_FOES[0].id));
}

/// A fresh authority in the r20 shape (`nigh`) or the r19 shape, standing
/// in Empyreal Paradox (`None`) or at step `Some(step)`'s speaker.
fn shaped(at_step: Option<usize>, nigh: bool) -> Authority {
    let mut h = catalog(Place::Jeuno, true);
    if nigh {
        h = with_nigh(h);
    }
    match at_step {
        None => paradox(&mut h),
        Some(step) => at(&mut h, step),
    }
    h
}

/// A cold restore of `cp` (see [`shaped`]).
fn cold(cp: &Checkpoint, at_step: Option<usize>, nigh: bool) -> Authority {
    let mut h = shaped(at_step, nigh);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore: {e}"));
    h
}

fn bcf1(h: &Authority) -> [u8; crate::battlefield::RECORD_SIZE] {
    h.state.battlefields.encode().unwrap()
}

#[test]
fn zilart_walkthrough_to_the_last_verse_with_apocalypse_nigh_fought_in_empyreal_paradox() {
    let mut h = at_nigh(true);
    let cop = (h.state.cop, h.state.cop_battlefields);
    // The Pincerstone names the real fight, not an authored outcome.
    at(&mut h, S);
    let p = pages(&h, PINCERSTONE);
    assert!(
        p[0].contains("Examine it to enter") && p[1].contains("Kam'lanaut and Eald'narche"),
        "{p:?}"
    );
    assert!(p.iter().all(|l| !l.contains("authored")));
    // Before the fight opens, the pair is hidden and walking in is refused.
    let blocked = |h: &Authority, p: NighPassage| {
        zp::passage_blocker(
            p.source_scene(),
            p.destination_scene(),
            &h.state.battlefields,
        )
    };
    assert!(blocked(&h, NighPassage::RuAunToParadox).is_some());
    assert_eq!(blocked(&h, NighPassage::ParadoxToRuAun), None);
    into_nigh(&mut h);
    assert!(blocked(&h, NighPassage::ParadoxToRuAun).is_some());
    // Mid-fight, one opponent down: BCF1 holds index 7 open (byte 8 = 8),
    // Kam'lanaut's defeat bit and the six earlier wins; a cold Continue in the
    // arena is exact twice.
    fight(&mut h, KAM);
    assert_eq!(h.state.zilart.completed(), STEP, "one opponent stands");
    assert_eq!(h.state.battlefields.remaining(), vec!["Eald'narche"]);
    let mid = h.checkpoint();
    let b = bcf1(&h);
    assert_eq!(&b[..8], b"FFXIBCF1");
    assert_eq!((b[8], b[13]), (FOUGHT as u8 + 1, 0b01));
    assert_eq!(b[14..16], 0x3fu16.to_le_bytes());
    let mut c = cold(&mid, None, true);
    assert_eq!(c.checkpoint(), mid);
    assert_eq!(cold(&c.checkpoint(), None, true).checkpoint(), mid);
    wake(&mut c);
    assert!(!c.state.npc_visible(KAM) && c.state.npc_visible(EALD));
    // Eald'narche falls: Apocalypse Nigh completes, by combat.
    for x in [&mut h, &mut c] {
        fight(x, EALD);
        assert!(x.state.battlefields.won(FOUGHT));
        assert!(!x.state.battlefields.won(AUTHORED));
        assert_eq!(x.state.battlefields.active(), None);
        assert_eq!(x.state.zilart.completed(), STEP + 1);
    }
    assert_eq!(
        (h.state.zilart, h.state.battlefields),
        (c.state.zilart, c.state.battlefields)
    );
    assert_eq!(field_logs(&h).last(), Some(&(FOUGHT as u8, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&STEP));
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
        won.contains(
            "Empyreal Paradox: Apocalypse Nigh: victory. Every opponent was defeated in combat"
        ),
        "{won}"
    );
    // The slivers were consumed; out of the arena the host leads back to
    // the Pincerstone, and Promathia's arena is left to 27Q's passage.
    assert!(crate::mission_line::ZILART[S]
        .consumes
        .iter()
        .all(|k| !h.state.key_items.has(*k)));
    assert_eq!(transfer(&h), Some(NighPassage::ParadoxToRuAun));
    assert_eq!(
        zp::transfer(
            area(&h),
            crate::promathia_zones::EMPYREAL_PARADOX.spawn,
            &h.state.battlefields
        ),
        None
    );
    assert_eq!(blocked(&h, NighPassage::ParadoxToRuAun), None);
    at(&mut h, S);
    assert_eq!(
        pages(&h, PINCERSTONE),
        crate::zilart_missions::STAGES[S].dialogue
    );
    // Examining it again neither re-opens nor re-grants.
    let done = (h.state.zilart, h.state.key_items, h.state.battlefields);
    assert!(talk(&mut h));
    assert_eq!(
        (h.state.zilart, h.state.key_items, h.state.battlefields),
        done
    );
    // The Last Verse finishes the line.
    complete(&mut h, S + 1);
    assert!(h.state.zilart.finished());
    // The finished record: wins 0-5 and 7, nothing open; Chains of Promathia
    // untouched by the Zilart line.
    let finished = h.checkpoint();
    let b = bcf1(&h);
    assert_eq!(b[8..14], [0; 6]);
    assert_eq!(b[14..16], (0x3fu16 | 1 << FOUGHT).to_le_bytes());
    assert_eq!((finished.cop, finished.cop_battlefields), cop);
    let first = cold(&finished, Some(S + 1), true);
    assert_eq!(first.checkpoint(), finished);
    assert_eq!(bcf1(&first), b);
    assert_eq!(
        cold(&first.checkpoint(), Some(S + 1), true).checkpoint(),
        finished
    );
}

#[test]
fn the_pincerstone_waits_for_dawn_then_opens_the_fight() {
    // Zilart 1 to 18 with Chains of Promathia at 8-4 Dawn (not complete).
    let mut h = with_nigh(at_dawn(true));
    for step in 0..S {
        complete(&mut h, step);
    }
    at(&mut h, S);
    let p = pages(&h, PINCERSTONE);
    assert!(p[1].contains("8-4 Dawn is complete"), "{p:?}");
    let before = h.checkpoint();
    talk(&mut h);
    assert_eq!(h.checkpoint().battlefields, before.battlefields);
    assert_eq!(h.state.zilart.completed(), STEP);
    // Dawn won: the next examine opens the Empyreal Paradox fight.
    into_paradox(&mut h);
    super::cop_chapter_five_tests::fight(&mut h, crate::promathia_zones::DAWN_FOES[0].id);
    assert!(h.state.cop.finished());
    into_nigh(&mut h);
    for id in [KAM, EALD] {
        fight(&mut h, id);
    }
    assert_eq!(h.state.zilart.completed(), STEP + 1);
}

#[test]
fn the_fight_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = at_nigh(true);
    into_nigh(&mut h);
    // Knocked out: lost, the pair hides, and the host carries the player out.
    rested(&mut h);
    let home = h.state.area.as_ref().unwrap().actor(KAM).unwrap().home;
    h.state.player.position = home - Vec3::X * 1.2;
    assert!(h
        .request(Request {
            sequence: h.next_sequence(),
            command: Command::SelectTarget(Some(KAM)),
        })
        .unwrap());
    assert!(h
        .request(Request {
            sequence: h.next_sequence(),
            command: Command::Engage,
        })
        .unwrap());
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.battlefields.active(), None);
    assert!(!h.state.battlefields.won(FOUGHT));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    for id in [KAM, EALD] {
        assert!(!h.state.npc_visible(id));
    }
    assert_eq!(field_logs(&h).last(), Some(&(FOUGHT as u8, Event::Fell)));
    assert_eq!(h.state.zilart.completed(), STEP);
    assert_eq!(transfer(&h), Some(NighPassage::ParadoxToRuAun));
    // Timed out: lost again; nothing is granted or consumed.
    rested(&mut h);
    let keys = h.state.key_items;
    into_nigh(&mut h);
    let mut cp = h.checkpoint();
    let mut b = cp.battlefields.encode().unwrap();
    b[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.battlefields = Record::decode(&b).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(
        field_logs(&h).last(),
        Some(&(FOUGHT as u8, Event::TimedOut))
    );
    assert_eq!(h.state.battlefields.active(), None);
    assert_eq!(h.state.key_items, keys);
    // A lost fight never settles as an authored outcome: the next examine
    // enters again, a second examine does nothing, and only the pair's
    // defeat completes Apocalypse Nigh.
    rested(&mut h);
    into_nigh(&mut h);
    at(&mut h, S);
    talk(&mut h);
    assert_eq!(h.state.battlefields.active_index(), Some(FOUGHT));
    assert_eq!(h.state.zilart.completed(), STEP);
    paradox(&mut h);
    wake(&mut h);
    for id in [EALD, KAM] {
        fight(&mut h, id);
    }
    assert!(h.state.battlefields.won(FOUGHT) && h.state.zilart.completed() == STEP + 1);
}

#[test]
fn old_authored_apocalypse_nigh_saves_stay_valid_in_the_nigh_catalog() {
    // A save that won the 26S authored outcome (every earlier catalog)
    // Continues exactly in r20 and stays complete; nothing reopens.
    let mut r19 = at_nigh(false);
    at(&mut r19, S);
    assert!(pages(&r19, PINCERSTONE)[0].contains("Examine it to enter"));
    assert!(talk(&mut r19));
    assert_eq!(r19.state.battlefields.active_index(), Some(AUTHORED));
    let held = r19.checkpoint();
    assert!(talk(&mut r19));
    assert!(r19.state.battlefields.won(AUTHORED));
    complete(&mut r19, S + 1);
    let authored = r19.checkpoint();
    let mut h = cold(&authored, Some(S + 1), true);
    assert_eq!(h.checkpoint(), authored);
    assert_eq!(
        cold(&h.checkpoint(), Some(S + 1), true).checkpoint(),
        authored
    );
    assert!(h.state.zilart.finished());
    at(&mut h, S);
    assert_eq!(
        pages(&h, PINCERSTONE),
        vec!["The Pincerstone is inert.".to_owned()]
    );
    talk(&mut h);
    assert_eq!(h.state.battlefields.active(), None);
    assert_eq!(h.checkpoint().battlefields, authored.battlefields);
    // In the arena the pair stays hidden for that save, and the host leads
    // out of the second arena.
    paradox(&mut h);
    assert!(!h.state.npc_visible(KAM) && !h.state.npc_visible(EALD));
    assert_eq!(transfer(&h), Some(NighPassage::ParadoxToRuAun));
    // A save holding the authored record open is settled by the Pincerstone
    // in r20 as it would have been, not turned into the fight.
    let mut h = cold(&held, Some(S), true);
    assert_eq!(h.checkpoint(), held);
    assert!(pages(&h, PINCERSTONE)[0].contains("authored outcome"));
    assert_eq!(transfer(&h), None);
    assert!(talk(&mut h));
    assert!(h.state.battlefields.won(AUTHORED));
    assert!(!h.state.battlefields.won(FOUGHT));
    assert_eq!(h.state.zilart.completed(), STEP + 1);
    // A save at step 19 with nothing open (an r19 stop) is fought in r20.
    let mut stop = at_nigh(false);
    let mut h = cold(&stop.checkpoint(), Some(S - 1), true);
    into_nigh(&mut h);
    for id in [KAM, EALD] {
        fight(&mut h, id);
    }
    assert_eq!(h.state.zilart.completed(), STEP + 1);
    // And r19 itself keeps the authored outcome for it.
    at(&mut stop, S);
    assert!(talk(&mut stop));
    assert_eq!(stop.state.battlefields.active_index(), Some(AUTHORED));
}

#[test]
fn the_fight_needs_the_nigh_catalog_dawn_and_agreeing_records() {
    // Saves holding the fight (open or won) are refused, untouched, by the
    // r19 shape and by a catalog without the Zilart policy; each Continues
    // exactly in r20.
    let mut h = at_nigh(true);
    into_nigh(&mut h);
    let open_save = h.checkpoint();
    for id in [KAM, EALD] {
        fight(&mut h, id);
    }
    let done = h.checkpoint();
    for cp in [open_save.clone(), done.clone()] {
        let mut off = shaped(None, true);
        off.state.zilart_available = false;
        for mut refuse in [shaped(None, false), off] {
            let untouched = refuse.checkpoint();
            let error = refuse.restore(cp.clone()).unwrap_err();
            assert!(!error.is_empty());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, None, true).checkpoint(), cp);
    }
    let mut r19 = shaped(None, false);
    assert!(r19
        .restore(done.clone())
        .unwrap_err()
        .contains("zilart-paradox.rules"));
    // Tampered: past step 19 with both wins or neither; an open fight
    // before Dawn is complete.
    for wins in [0x3fu16 | 1 << AUTHORED | 1 << FOUGHT, 0x3f] {
        let mut bad = done.clone();
        let mut b = bad.battlefields.encode().unwrap();
        b[14..16].copy_from_slice(&wins.to_le_bytes());
        bad.battlefields = Record::decode(&b).unwrap();
        let mut refuse = shaped(None, true);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(bad).is_err());
        assert_eq!(refuse.checkpoint(), untouched);
    }
    let dawn = at_dawn(true).checkpoint();
    let mut early = open_save.clone();
    early.cop = dawn.cop;
    early.cop_battlefields = dawn.cop_battlefields;
    let mut refuse = shaped(None, true);
    let untouched = refuse.checkpoint();
    assert!(refuse.restore(early).is_err());
    assert_eq!(refuse.checkpoint(), untouched);
    // The builder needs the Zilart and Empyreal Paradox capabilities, before
    // creation only.
    assert!(super::cop_chapter_five_tests::fixture(true, true)
        .with_zilart_paradox(true)
        .is_err_and(|e| e.contains("before creation") || e.contains("Empyreal Paradox")));
}
