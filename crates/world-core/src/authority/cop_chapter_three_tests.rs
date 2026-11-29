//! Chains of Promathia chapter 3 (27E) through the ordinary Interact and
//! combat commands, with no seeded completion: 1-1 to 2-5 as in 27D (the
//! speakers, the three Spires, the Safehold, the Iron Gate, Ulmia and
//! Ancient Vows, all won for real), then 3-1 with Cid, 3-2 with Esha'ntarl,
//! 3-3 The Road Forks as two real same-zone fights (Overgrown Ivy in
//! Carpenters' Landing, Lioumere in Attohwa Chasm), 3-4 with Prishe and 3-5
//! Darkness Named as a real fight against Diabolos in The Shrouded Maw,
//! entered at the Tahrongi entrance; then the stop at 4-1. Losses (knockout,
//! time), wrong order, policy and catalog refusals and cold restores
//! (mid-fight, between the two Road Forks wins) are covered too. Analytical
//! fixtures on the 27D pattern: synthetic areas bound to each scene, the
//! speaker or entrance at +2 X (a second speaker at -2 X), the opponent at
//! +10 Z.
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, PROMATHIA};
use crate::cop_missions::{
    Reach, CHAPTER_THREE_ABSENT_NOTE, CID, DARKNESS_NAMED_BATTLEFIELD, DESPACHIAIRE, ESHANTARL,
    IRON_GATE, IVY_ENTRANCE, JUSTINIUS, LINN_ENTRANCE, LIOUMERE_ENTRANCE, MAW_ENTRANCE, MONBERAUX,
    PHERIMOCIEL, PRISHE, ROAD_FORKS_BATTLEFIELDS, SAFEHOLD_SCENE, SPIRE_ENTRANCES, ULMIA,
};
// The 27E stop at 4-1, kept by catalogs without the chapter 4 zones (27F).
use crate::cop_missions::CHAPTER_FOUR_ABSENT_NOTE as UNAVAILABLE_NOTE;
use crate::practice::{Opponent, Outcome};
use crate::promathia_zones::{self as pz, MawPassage};

const MAW: usize = DARKNESS_NAMED_BATTLEFIELD;
const IVY: usize = ROAD_FORKS_BATTLEFIELDS[0];
const LIOUMERE: usize = ROAD_FORKS_BATTLEFIELDS[1];

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Jeuno,
    Rulude,
    Safehold,
    Promyvion(usize),
    Spire(usize),
    Phomiuna,
    Misareaux,
    Riverne,
    Linn,
    Metalworks,
    Carpenters,
    Attohwa,
    LowerJeuno,
    Tahrongi,
    Maw,
}

/// A synthetic area for `at`: the speaker, resident or entrance at +2 X (a
/// second one at -2 X), a battlefield opponent at +10 Z (+8 Z apart for the
/// Mammets), hidden until woken.
fn place(h: &mut Authority, at: Place) {
    use crate::area::{Actor, Binding, Definition, Role};
    let actor = |id: u32, row: u32, name: &str, home: Vec3, role| Actor {
        id,
        source_row: row,
        name: name.into(),
        home,
        radius: 0.3,
        height: 1.8,
        role,
    };
    let near = Vec3::new(2., 0., 0.);
    let foe = |h: &pz::Zone| -> Vec<Actor> {
        pz::battlefield_foes(h.area)
            .iter()
            .enumerate()
            .map(|(i, f)| {
                actor(
                    f.id,
                    f.row,
                    f.name,
                    Vec3::new(0., 0., 10. + 8. * i as f32),
                    Role::Hostile,
                )
            })
            .collect()
    };
    let resident = |z: &pz::Zone| {
        let mut v = pz::chapter_two_residents(z.area)
            .chain(pz::chapter_three_residents(z.area))
            .map(|r| actor(r.id, r.row, r.name, near, Role::Interactable))
            .collect::<Vec<_>>();
        v.extend(foe(z));
        v
    };
    let s = |a: crate::cop_missions::SessionActor, at: Vec3| (a.id, a.name, at);
    let (scene, ordinal, population, session) = match at {
        Place::Jeuno => (
            MONBERAUX.scene,
            MONBERAUX.area,
            vec![],
            vec![s(MONBERAUX, near)],
        ),
        Place::Rulude => (
            PHERIMOCIEL.scene,
            PHERIMOCIEL.area,
            vec![],
            vec![s(PHERIMOCIEL, near), s(ESHANTARL, -near)],
        ),
        Place::Safehold => (
            SAFEHOLD_SCENE,
            pz::TAVNAZIAN_SAFEHOLD.area,
            vec![
                actor(JUSTINIUS, 9, "Justinius", near, Role::Interactable),
                actor(DESPACHIAIRE, 8, "Despachiaire", -near, Role::Interactable),
            ],
            vec![],
        ),
        Place::Promyvion(i) => (
            pz::PROMYVIONS[i].scene,
            pz::PROMYVIONS[i].area,
            vec![],
            vec![s(SPIRE_ENTRANCES[i], near)],
        ),
        Place::Spire(i) => {
            let z = pz::SPIRE_ZONES[i];
            (z.scene, z.area, foe(&z), vec![])
        }
        Place::Phomiuna => {
            let z = pz::PHOMIUNA_AQUEDUCTS;
            (z.scene, z.area, resident(&z), vec![])
        }
        Place::Misareaux => {
            let z = pz::MISAREAUX_COAST;
            (z.scene, z.area, resident(&z), vec![])
        }
        Place::Riverne => {
            let z = pz::RIVERNE_A01;
            (z.scene, z.area, resident(&z), vec![])
        }
        Place::Linn => {
            let z = pz::MONARCH_LINN;
            (z.scene, z.area, foe(&z), vec![])
        }
        Place::Metalworks => (CID.scene, CID.area, vec![], vec![s(CID, near)]),
        Place::Carpenters => {
            let z = pz::CARPENTERS_LANDING;
            (z.scene, z.area, resident(&z), vec![])
        }
        Place::Attohwa => {
            let z = pz::ATTOHWA_CHASM;
            (z.scene, z.area, resident(&z), vec![])
        }
        Place::LowerJeuno => (PRISHE.scene, PRISHE.area, vec![], vec![s(PRISHE, near)]),
        Place::Tahrongi => (
            MAW_ENTRANCE.scene,
            MAW_ENTRANCE.area,
            vec![],
            vec![s(MAW_ENTRANCE, near)],
        ),
        Place::Maw => {
            let z = pz::SHROUDED_MAW;
            (z.scene, z.area, foe(&z), vec![])
        }
    };
    let binding = Binding {
        scene,
        area_ordinal: ordinal,
        ..h.state.area.as_ref().unwrap().binding()
    };
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, population, Vec3::ZERO).unwrap());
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
    for (id, name, position) in session {
        h.state.npcs.push(Npc {
            id,
            name: name.into(),
            position,
            pages: Vec::new(),
        });
    }
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.practice = None;
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

fn fixture(cop: bool, chapter_three: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = true;
    h.state.cop_available = cop;
    h.state.cop_spires = true;
    h.state.cop_chapter_two = true;
    h.state.cop_chapter_three = chapter_three;
    place(&mut h, Place::Jeuno);
    h
}

/// Stand at `x` (+1 by the first speaker, -1 by a second one), talk, close.
fn talk_at(h: &mut Authority, x: f32) -> bool {
    h.state.player.position = Vec3::new(x, 0., 0.);
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    opened
}

fn pages(h: &Authority, id: u32) -> Vec<String> {
    h.state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .pages
        .clone()
}

fn area(h: &Authority) -> u16 {
    h.state.area.as_ref().unwrap().binding().area_ordinal
}

fn rested(h: &mut Authority) {
    let hp = crate::resources::caps(h.state.career).hp;
    h.state.health.hp = hp;
    if let Some(r) = h.state.practice.as_mut().filter(|r| r.active()) {
        r.player_hp = hp;
    }
}

fn engage(h: &mut Authority, id: u32) {
    rested(h);
    let home = h.state.area.as_ref().unwrap().actor(id).unwrap().home;
    h.state.player.position = home - Vec3::X * 1.2;
    assert!(h.state.npc_visible(id), "{id:#010x}");
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    assert_eq!(h.state.practice.unwrap().opponent, Opponent::Area(id));
}

/// Defeat `id`: the live round's own strike lands the last blow.
fn fight(h: &mut Authority, id: u32) {
    engage(h, id);
    h.state.practice.as_mut().unwrap().enemy_hp = 1;
    for _ in 0..60 * 60 * 10 {
        if h.state.practice.is_some_and(|r| !r.active()) {
            break;
        }
        rested(h);
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        h.state.practice.unwrap().outcome,
        Outcome::Won,
        "{id:#010x}"
    );
    assert!(
        !h.state.npc_visible(id),
        "a defeated opponent leaves the field"
    );
    h.state.player.position = Vec3::ZERO;
}

/// The arena wake the host applies on arrival.
fn wake(h: &mut Authority) {
    let area = h.state.area.clone();
    let fields = h.state.cop_battlefields;
    assert!(crate::battlefield::wake_line_arena(
        area.as_deref(),
        &fields,
        &mut h.state.area_combat,
        &mut h.state.area_motion,
    )
    .unwrap());
}

fn field_logs(h: &Authority) -> Vec<(u8, Event)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::PromathiaBattlefield { index, event } => Some((index, event)),
            _ => None,
        })
        .collect()
}

fn mission_logs(h: &Authority) -> Vec<u8> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::PromathiaMission(step) => Some(step),
            _ => None,
        })
        .collect()
}

/// A cold restore of `cp` standing in `at`, with the full catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = fixture(true, true);
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// 1-1 to 2-5 unseeded, every fight real (the 27D walk).
fn through_two_five(chapter_three: bool) -> Authority {
    walked!("through_two_five", chapter_three, || {
        let mut h = fixture(true, chapter_three);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Rulude);
        assert!(talk_at(&mut h, 1.));
        for i in [1, 0, 2] {
            place(&mut h, Place::Promyvion(i));
            assert!(talk_at(&mut h, 1.));
            place(&mut h, Place::Spire(i));
            wake(&mut h);
            fight(&mut h, PROMATHIA[i].opponents[0].id);
        }
        place(&mut h, Place::Safehold);
        assert!(talk_at(&mut h, 1.));
        assert!(talk_at(&mut h, -1.));
        place(&mut h, Place::Phomiuna);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Misareaux);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Riverne);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Linn);
        wake(&mut h);
        for m in pz::LINN_FOES {
            fight(&mut h, m.id);
        }
        assert_eq!(h.state.cop.completed(), 8);
        h
    })
}

/// 3-1 and 3-2 at their speakers.
fn through_three_two() -> Authority {
    walked!("through_three_two", || {
        let mut h = through_two_five(true);
        place(&mut h, Place::Metalworks);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Rulude);
        assert!(talk_at(&mut h, -1.));
        assert_eq!(h.state.cop.completed(), 10);
        h
    })
}

/// A Road Forks fight: its entrance opens it and wakes its NM in place.
fn fork(h: &mut Authority, at: Place, entrance: u32, foe: u32, index: usize) {
    place(h, at);
    assert!(!h.state.npc_visible(foe), "hidden until opened");
    assert!(pages(h, entrance)[0].contains("Examine it to enter"));
    assert!(talk_at(h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(index));
    assert!(h.state.npc_visible(foe), "woken in its own zone");
    fight(h, foe);
    assert!(h.state.cop_battlefields.won(index));
}

/// The Tahrongi entrance opens Darkness Named; the host carries the player
/// into the Maw, where Diabolos is woken on arrival.
fn into_maw(h: &mut Authority) {
    place(h, Place::Tahrongi);
    assert!(pages(h, MAW_ENTRANCE.id)[0].contains("Examine it to enter"));
    assert!(talk_at(h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(MAW));
    assert_eq!(
        pz::maw_transfer(area(h), &h.state.cop_battlefields),
        Some(MawPassage::TahrongiToMaw)
    );
    place(h, Place::Maw);
    wake(h);
    assert_eq!(pz::maw_transfer(area(h), &h.state.cop_battlefields), None);
}

const DIABOLOS: u32 = pz::MAW_FOES[0].id;
const IVY_ID: u32 = pz::IVY_FOES[0].id;
const LIOUMERE_ID: u32 = pz::LIOUMERE_FOES[0].id;

#[test]
fn promathia_walkthrough_one_one_to_three_five_unseeded() {
    let mut h = through_two_five(true);
    assert_eq!(
        crate::cop_missions::status(h.state.cop, Reach::ALL),
        "Chains of Promathia: The Call of the Wyrmking."
    );
    // 3-1: Cid in Metalworks; repeat talks grant nothing.
    place(&mut h, Place::Metalworks);
    assert!(pages(&h, CID.id)[0].contains("Back from Tavnazia"));
    assert!(talk_at(&mut h, 1.) && talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 9);
    assert!(pages(&h, CID.id)
        .last()
        .unwrap()
        .contains("Ru'Lude Gardens"));
    // 3-2: Esha'ntarl in Ru'Lude Gardens, beside Pherimociel.
    place(&mut h, Place::Rulude);
    assert!(pages(&h, ESHANTARL.id)[0].contains("Cid's messenger"));
    assert!(talk_at(&mut h, -1.));
    assert_eq!(h.state.cop.completed(), 10);
    assert_eq!(h.state.cop.current().unwrap().name, "The Road Forks");
    // 3-3: Lioumere first, then a cold Continue between the two wins is
    // exact, then Overgrown Ivy completes the step.
    fork(
        &mut h,
        Place::Attohwa,
        LIOUMERE_ENTRANCE.id,
        LIOUMERE_ID,
        LIOUMERE,
    );
    assert_eq!(h.state.cop.completed(), 10, "one fork is not the road");
    let between = h.checkpoint();
    let mut c = cold(&between, Place::Attohwa);
    assert_eq!(c.checkpoint(), between);
    fork(&mut c, Place::Carpenters, IVY_ENTRANCE.id, IVY_ID, IVY);
    assert_eq!(c.state.cop.completed(), 11);
    fork(&mut h, Place::Carpenters, IVY_ENTRANCE.id, IVY_ID, IVY);
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert_eq!(h.state.cop.completed(), 11);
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
    assert!(line.contains("The Road Forks complete"), "{line}");
    // 3-4: Prishe in Lower Jeuno names the Maw.
    place(&mut h, Place::LowerJeuno);
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 12);
    assert!(pages(&h, PRISHE.id).iter().any(|l| l.contains("Tahrongi")));
    // 3-5: Diabolos is hidden until Darkness Named opens; mid-fight a cold
    // Continue is exact and finishes the fight.
    place(&mut h, Place::Maw);
    assert!(!h.state.npc_visible(DIABOLOS));
    into_maw(&mut h);
    assert!(h.state.npc_visible(DIABOLOS));
    let mid = h.checkpoint();
    let mut c = cold(&mid, Place::Maw);
    assert_eq!(c.checkpoint(), mid);
    assert!(c.state.npc_visible(DIABOLOS));
    fight(&mut c, DIABOLOS);
    assert_eq!(c.state.cop.completed(), 13);
    fight(&mut h, DIABOLOS);
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.key_items, c.state.key_items);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert!(h.state.cop_battlefields.won(MAW));
    assert_eq!(field_logs(&h).last(), Some(&(MAW as u8, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&12));
    assert_eq!(
        pz::maw_transfer(area(&h), &h.state.cop_battlefields),
        Some(MawPassage::MawToTahrongi)
    );
    // The line stops at 4-1 and says so, at the entrance too; it never opens
    // twice.
    assert_eq!(h.state.cop.current().unwrap().name, "Sheltering Doubt");
    let r5 = Reach {
        chapter_four: false,
        chapter_five: false,
        ..Reach::ALL
    };
    let status = crate::cop_missions::status(h.state.cop, r5);
    assert!(status.contains(UNAVAILABLE_NOTE), "{status}");
    place(&mut h, Place::Tahrongi);
    assert_eq!(pages(&h, MAW_ENTRANCE.id).last().unwrap(), UNAVAILABLE_NOTE);
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop.completed(), 13);
    // Two cold Continues of the end state are identical and exact.
    let done = h.checkpoint();
    let first = cold(&done, Place::Tahrongi);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        cold(&first.checkpoint(), Place::Tahrongi).checkpoint(),
        done
    );
}

#[test]
fn darkness_named_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = through_three_two();
    fork(&mut h, Place::Carpenters, IVY_ENTRANCE.id, IVY_ID, IVY);
    fork(
        &mut h,
        Place::Attohwa,
        LIOUMERE_ENTRANCE.id,
        LIOUMERE_ID,
        LIOUMERE,
    );
    place(&mut h, Place::LowerJeuno);
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 12);
    into_maw(&mut h);
    // On foot, the way out is refused while the fight is open.
    let out = MawPassage::MawToTahrongi;
    assert!(pz::maw_passage_blocker(
        out.source_scene(),
        out.destination_scene(),
        &h.state.cop_battlefields
    )
    .is_some());
    // Knocked out mid-fight: lost, the round stops, Diabolos hides again and
    // the host carries the player back to Tahrongi.
    engage(&mut h, DIABOLOS);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(MAW));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert!(!h.state.npc_visible(DIABOLOS));
    assert_eq!(field_logs(&h).last(), Some(&(MAW as u8, Event::Fell)));
    assert_eq!(h.state.cop.completed(), 12);
    assert_eq!(
        pz::maw_transfer(area(&h), &h.state.cop_battlefields),
        Some(out)
    );
    // Re-entered and timed out: lost again, with the entrance named.
    rested(&mut h);
    place(&mut h, Place::Tahrongi);
    assert!(talk_at(&mut h, 1.));
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(MAW as u8, Event::TimedOut)));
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
    assert!(line.contains("examine the ???"), "{line}");
    // ...and opened once more, Diabolos must fall to win it.
    into_maw(&mut h);
    fight(&mut h, DIABOLOS);
    assert!(h.state.cop_battlefields.won(MAW));
    assert_eq!(h.state.cop.completed(), 13);
}

#[test]
fn a_road_forks_fight_is_lost_in_its_own_zone_and_retried() {
    let mut h = through_three_two();
    place(&mut h, Place::Carpenters);
    assert!(talk_at(&mut h, 1.));
    assert!(h.state.npc_visible(IVY_ID));
    // No host transfer for a same-zone fight.
    assert_eq!(pz::maw_transfer(area(&h), &h.state.cop_battlefields), None);
    assert_eq!(pz::linn_transfer(area(&h), &h.state.cop_battlefields), None);
    // The other fork's entrance refuses while this one is open.
    place(&mut h, Place::Attohwa);
    assert!(pages(&h, LIOUMERE_ENTRANCE.id)[0].contains("Another battlefield"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(IVY));
    assert!(!h.state.npc_visible(LIOUMERE_ID));
    // Knocked out by Overgrown Ivy: lost, it hides, nothing is recorded.
    place(&mut h, Place::Carpenters);
    let mut cp = h.checkpoint();
    cp.cop_battlefields = h.state.cop_battlefields;
    engage(&mut h, IVY_ID);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(IVY));
    assert!(!h.state.npc_visible(IVY_ID));
    assert_eq!(field_logs(&h).last(), Some(&(IVY as u8, Event::Fell)));
    assert_eq!(h.state.cop.completed(), 10);
    // Retried: the "???" opens it again and the win is recorded.
    rested(&mut h);
    fork(&mut h, Place::Carpenters, IVY_ENTRANCE.id, IVY_ID, IVY);
    assert_eq!(h.state.cop.completed(), 10);
    assert!(pages(&h, IVY_ENTRANCE.id)[0].contains("Overgrown Ivy is gone"));
    // A won fork never opens twice.
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None);
}

#[test]
fn chapter_three_steps_open_only_in_order() {
    // At 2-5 not yet won: Cid, Esha'ntarl, Prishe and every chapter 3
    // entrance open nothing.
    let mut h = fixture(true, true);
    assert!(talk_at(&mut h, 1.));
    for (at, x, id) in [
        (Place::Metalworks, 1., CID.id),
        (Place::Rulude, -1., ESHANTARL.id),
        (Place::LowerJeuno, 1., PRISHE.id),
        (Place::Carpenters, 1., IVY_ENTRANCE.id),
        (Place::Attohwa, 1., LIOUMERE_ENTRANCE.id),
        (Place::Tahrongi, 1., MAW_ENTRANCE.id),
    ] {
        place(&mut h, at);
        assert!(!pages(&h, id).is_empty(), "{at:?}");
        talk_at(&mut h, x);
        assert_eq!(h.state.cop.completed(), 1, "{at:?}");
    }
    assert_eq!(h.state.cop_battlefields, Default::default());
    // After 2-5: Esha'ntarl before Cid, the forks before 3-2, Prishe before
    // the forks and the Maw before Prishe all refuse.
    let mut h = through_two_five(true);
    place(&mut h, Place::Rulude);
    assert!(pages(&h, ESHANTARL.id)[0].contains("occupied"));
    talk_at(&mut h, -1.);
    assert_eq!(h.state.cop.completed(), 8);
    place(&mut h, Place::Carpenters);
    assert!(pages(&h, IVY_ENTRANCE.id)[0].contains("Nothing stirs yet"));
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.npc_visible(IVY_ID));
    assert!(!send(&mut h, Command::SelectTarget(Some(IVY_ID))));
    let mut h = through_three_two();
    place(&mut h, Place::LowerJeuno);
    talk_at(&mut h, 1.);
    place(&mut h, Place::Tahrongi);
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop.completed(), 10);
    assert_eq!(h.state.cop_battlefields.active(), None);
    place(&mut h, Place::Maw);
    assert!(!h.state.npc_visible(DIABOLOS));
    assert!(!send(&mut h, Command::SelectTarget(Some(DIABOLOS))));
    // Monarch Linn's Displacement never opens again once won.
    place(&mut h, Place::Riverne);
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(mission_logs(&h).iter().filter(|s| **s == 9).count(), 1);
    let _ = (IRON_GATE, ULMIA, LINN_ENTRANCE);
}

#[test]
fn chapter_three_needs_the_policy_and_its_catalog() {
    // Policy off: no pages, nothing completes or opens, Diabolos never shows.
    let mut off = through_three_two();
    off.state.cop_available = false;
    place(&mut off, Place::Carpenters);
    assert!(pages(&off, IVY_ENTRANCE.id).is_empty());
    talk_at(&mut off, 1.);
    assert_eq!(off.state.cop_battlefields.active(), None);
    assert!(!off.state.npc_visible(IVY_ID));
    place(&mut off, Place::Metalworks);
    assert!(pages(&off, CID.id).is_empty());
    place(&mut off, Place::Maw);
    assert!(!off.state.npc_visible(DIABOLOS));
    // Catalog without the chapter 3 zones (the r4 shape): the 27D stop at
    // 3-1, named by Ulmia's Displacement; forcing Cid or an entrance in
    // opens nothing.
    let mut r4 = through_two_five(false);
    let reach = Reach {
        chapter_three: false,
        chapter_four: false,
        chapter_five: false,
        ..Reach::ALL
    };
    assert!(crate::cop_missions::status(r4.state.cop, reach).contains(CHAPTER_THREE_ABSENT_NOTE));
    place(&mut r4, Place::Riverne);
    assert_eq!(
        pages(&r4, LINN_ENTRANCE.id).last().unwrap(),
        CHAPTER_THREE_ABSENT_NOTE
    );
    for (at, id) in [
        (Place::Metalworks, CID.id),
        (Place::Carpenters, IVY_ENTRANCE.id),
        (Place::Tahrongi, MAW_ENTRANCE.id),
    ] {
        place(&mut r4, at);
        assert!(pages(&r4, id).is_empty(), "{at:?}");
        talk_at(&mut r4, 1.);
    }
    assert_eq!(r4.state.cop.completed(), 8);
    assert_eq!(r4.state.cop_battlefields.active(), None);
    // Saves past 3-1, between the Road Forks wins, or mid-Darkness Named
    // need the chapter 3 catalog (and the policy); refusals leave the
    // authority unchanged.
    let at_forks = through_three_two();
    let mut half = through_three_two();
    fork(&mut half, Place::Carpenters, IVY_ENTRANCE.id, IVY_ID, IVY);
    let mut maw = through_three_two();
    fork(&mut maw, Place::Carpenters, IVY_ENTRANCE.id, IVY_ID, IVY);
    fork(
        &mut maw,
        Place::Attohwa,
        LIOUMERE_ENTRANCE.id,
        LIOUMERE_ID,
        LIOUMERE,
    );
    place(&mut maw, Place::LowerJeuno);
    assert!(talk_at(&mut maw, 1.));
    into_maw(&mut maw);
    for (cp, at) in [
        (at_forks.checkpoint(), Place::Rulude),
        (half.checkpoint(), Place::Carpenters),
        (maw.checkpoint(), Place::Maw),
    ] {
        for (cop, chapter_three) in [(true, false), (false, false)] {
            let mut refuse = fixture(cop, chapter_three);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // A save at 3-1 (no chapter 3 progress) still restores in the r4 shape.
    let r4_save = through_two_five(false).checkpoint();
    let mut again = fixture(true, false);
    place(&mut again, Place::Linn);
    again.restore(r4_save.clone()).unwrap();
    assert_eq!(again.checkpoint(), r4_save);
    // The builder needs the policy, the Spires and chapter 2, before
    // creation only.
    let fresh = || {
        let world = crate::collision::CollisionWorld::new([
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
        ]);
        let z = pz::PSOXJA;
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        Authority::new_area(world, Vec2::ZERO, z.scene, area)
            .unwrap()
            .with_character_storage()
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
            .with_cop_spires(true)
            .unwrap()
    };
    assert!(fresh().with_cop_chapter_three(true).is_err());
    let on = fresh()
        .with_cop_chapter_two(true)
        .unwrap()
        .with_cop_chapter_three(true)
        .unwrap();
    assert!(on.state.cop_chapter_three);
    assert!(fixture(true, true).with_cop_chapter_three(true).is_err());
}
