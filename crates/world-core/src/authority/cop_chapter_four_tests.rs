//! Chains of Promathia chapter 4 (27F) through the ordinary Interact and
//! combat commands, with no seeded completion: 1-1 to 3-5 as in 27E (every
//! speaker, every fight real), then 4-1 at the Safehold's Walnut Door, 4-2 The
//! Savage as a real fight against Ouryu in Monarch Linn (opened at Misareaux
//! Coast's Dilapidated Gate), 4-3 The Secrets of Worship as a real same-zone
//! fight against Old Professor Mariselle and her two pupils in the Sacrarium,
//! and 4-4 with Prishe in Sealion's Den; then the stop at 5-1. Losses
//! (knockout, time), wrong order, policy and catalog refusals and cold
//! restores (mid-Savage, mid-class) are covered too. Analytical fixtures on
//! the 27E pattern: synthetic areas bound to each scene, the speaker or
//! entrance at +2 X (a second one at -2 X, an object session actor at +4 Z),
//! the opponents from +10 Z, 8 m apart.
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, PROMATHIA};
use crate::cop_missions::CHAPTER_FIVE_ABSENT_NOTE as UNAVAILABLE_NOTE;
use crate::cop_missions::{
    Reach, CHAPTER_FOUR_ABSENT_NOTE, CID, DARKNESS_NAMED_BATTLEFIELD, DEN_PRISHE, DESPACHIAIRE,
    ESHANTARL, IVY_ENTRANCE, JUSTINIUS, LIOUMERE_ENTRANCE, MAW_ENTRANCE, MONBERAUX, PHERIMOCIEL,
    PRISHE, ROAD_FORKS_BATTLEFIELDS, SAFEHOLD_SCENE, SAVAGE_BATTLEFIELD, SAVAGE_ENTRANCE,
    SPIRE_ENTRANCES, WALNUT_DOOR, WORSHIP_BATTLEFIELD, WORSHIP_ENTRANCE,
};
use crate::practice::{Opponent, Outcome};
use crate::promathia_zones::{self as pz, LinnPassage, SavagePassage};

const SAVAGE: usize = SAVAGE_BATTLEFIELD;
const WORSHIP: usize = WORSHIP_BATTLEFIELD;
const OURYU: u32 = pz::SAVAGE_FOES[0].id;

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
    Sacrarium,
    Den,
}

/// A synthetic area for `at`: the speaker, resident or entrance at +2 X (a
/// second one at -2 X), an object session actor at +4 Z, battlefield
/// opponents from +10 Z, hidden until woken. The chapter 4 shape: Monarch
/// Linn holds the Mammets and Ouryu.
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
    let object = Vec3::new(0., 0., 4.);
    let foe = |z: &pz::Zone| -> Vec<Actor> {
        pz::arena_opponents(z.area)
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
            .chain(pz::chapter_four_residents(z.area))
            .map(|r| actor(r.id, r.row, r.name, near, Role::Interactable))
            .collect::<Vec<_>>();
        v.extend(foe(z));
        v
    };
    let s = |a: crate::cop_missions::SessionActor, at: Vec3| (a.id, a.name, at);
    let zoned = |z: pz::Zone| (z.scene, z.area, resident(&z), vec![]);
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
            vec![s(WALNUT_DOOR, object)],
        ),
        Place::Promyvion(i) => (
            pz::PROMYVIONS[i].scene,
            pz::PROMYVIONS[i].area,
            vec![],
            vec![s(SPIRE_ENTRANCES[i], near)],
        ),
        Place::Spire(i) => zoned(pz::SPIRE_ZONES[i]),
        Place::Phomiuna => zoned(pz::PHOMIUNA_AQUEDUCTS),
        Place::Misareaux => {
            let (scene, area, population, _) = zoned(pz::MISAREAUX_COAST);
            (scene, area, population, vec![s(SAVAGE_ENTRANCE, object)])
        }
        Place::Riverne => zoned(pz::RIVERNE_A01),
        Place::Linn => zoned(pz::MONARCH_LINN),
        Place::Metalworks => (CID.scene, CID.area, vec![], vec![s(CID, near)]),
        Place::Carpenters => zoned(pz::CARPENTERS_LANDING),
        Place::Attohwa => zoned(pz::ATTOHWA_CHASM),
        Place::LowerJeuno => (PRISHE.scene, PRISHE.area, vec![], vec![s(PRISHE, near)]),
        Place::Tahrongi => (
            MAW_ENTRANCE.scene,
            MAW_ENTRANCE.area,
            vec![],
            vec![s(MAW_ENTRANCE, near)],
        ),
        Place::Maw => zoned(pz::SHROUDED_MAW),
        Place::Sacrarium => zoned(pz::SACRARIUM),
        Place::Den => zoned(pz::SEALIONS_DEN),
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

fn fixture(cop: bool, chapter_four: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = true;
    h.state.cop_available = cop;
    h.state.cop_spires = true;
    h.state.cop_chapter_two = true;
    h.state.cop_chapter_three = true;
    h.state.cop_chapter_four = chapter_four;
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

/// Talk to the object session actor at +4 Z.
fn examine(h: &mut Authority) -> bool {
    h.state.player.position = Vec3::new(0., 0., 3.);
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

/// 1-1 to 3-5 unseeded, every fight real (the 27E walk).
fn through_three_five(chapter_four: bool) -> Authority {
    walked!("through_three_five", chapter_four, || {
        let mut h = fixture(true, chapter_four);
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
        assert!(
            !h.state.npc_visible(OURYU),
            "Ouryu sleeps through Ancient Vows"
        );
        for m in pz::LINN_FOES {
            fight(&mut h, m.id);
        }
        assert_eq!(h.state.cop.completed(), 8);
        // After Ancient Vows the host leads out to Riverne A01, not Misareaux.
        assert_eq!(
            pz::savage_transfer(area(&h), &h.state.cop_battlefields, 8),
            None
        );
        assert_eq!(
            pz::linn_transfer(area(&h), &h.state.cop_battlefields),
            Some(LinnPassage::LinnToRiverne)
        );
        place(&mut h, Place::Metalworks);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Rulude);
        assert!(talk_at(&mut h, -1.));
        for (at, entrance, index) in [
            (
                Place::Carpenters,
                IVY_ENTRANCE.id,
                ROAD_FORKS_BATTLEFIELDS[0],
            ),
            (
                Place::Attohwa,
                LIOUMERE_ENTRANCE.id,
                ROAD_FORKS_BATTLEFIELDS[1],
            ),
        ] {
            place(&mut h, at);
            assert!(pages(&h, entrance)[0].contains("Examine it to enter"));
            assert!(talk_at(&mut h, 1.));
            fight(&mut h, PROMATHIA[index].opponents[0].id);
        }
        place(&mut h, Place::LowerJeuno);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Tahrongi);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Maw);
        wake(&mut h);
        fight(
            &mut h,
            PROMATHIA[DARKNESS_NAMED_BATTLEFIELD].opponents[0].id,
        );
        assert_eq!(h.state.cop.completed(), pz::SHELTERING_DOUBT);
        h
    })
}

/// 4-1 at the Walnut Door.
fn through_four_one() -> Authority {
    walked!("through_four_one", || {
        let mut h = through_three_five(true);
        place(&mut h, Place::Safehold);
        assert!(examine(&mut h));
        assert_eq!(h.state.cop.completed(), pz::THE_SAVAGE);
        h
    })
}

/// The Dilapidated Gate opens The Savage; the host carries the player into
/// Monarch Linn, where Ouryu (and only he) is woken on arrival.
fn into_linn(h: &mut Authority) {
    place(h, Place::Misareaux);
    assert!(pages(h, SAVAGE_ENTRANCE.id)[0].contains("Examine it to enter"));
    assert!(examine(h));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(SAVAGE));
    let completed = h.state.cop.completed();
    assert_eq!(
        pz::savage_transfer(area(h), &h.state.cop_battlefields, completed),
        Some(SavagePassage::MisareauxToLinn)
    );
    place(h, Place::Linn);
    wake(h);
    assert!(h.state.npc_visible(OURYU));
    for m in pz::LINN_FOES {
        assert!(!h.state.npc_visible(m.id), "the Mammets stay down");
    }
    assert_eq!(
        pz::savage_transfer(area(h), &h.state.cop_battlefields, completed),
        None
    );
    assert_eq!(pz::linn_transfer(area(h), &h.state.cop_battlefields), None);
}

/// The classroom "???" opens The Secrets of Worship and wakes the class.
fn into_class(h: &mut Authority) {
    place(h, Place::Sacrarium);
    for f in pz::MARISELLE_FOES {
        assert!(!h.state.npc_visible(f.id), "hidden until opened");
    }
    assert!(pages(h, WORSHIP_ENTRANCE.id)[0].contains("Examine it to enter"));
    assert!(talk_at(h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(WORSHIP));
    for f in pz::MARISELLE_FOES {
        assert!(h.state.npc_visible(f.id), "woken in their classroom");
    }
}

#[test]
fn promathia_walkthrough_one_one_to_four_four_unseeded() {
    let mut h = through_three_five(true);
    assert_eq!(
        crate::cop_missions::status(h.state.cop, Reach::ALL),
        "Chains of Promathia: Sheltering Doubt."
    );
    // 4-1: the Walnut Door; repeat knocks grant nothing.
    place(&mut h, Place::Safehold);
    assert!(pages(&h, WALNUT_DOOR.id)[0].contains("raised voices"));
    assert!(examine(&mut h) && examine(&mut h));
    assert_eq!(h.state.cop.completed(), pz::THE_SAVAGE);
    assert!(pages(&h, WALNUT_DOOR.id)
        .iter()
        .any(|l| l.contains("Dilapidated Gate on Misareaux Coast")));
    assert_eq!(mission_logs(&h).last(), Some(&pz::SHELTERING_DOUBT));
    // 4-2: Ouryu is hidden until The Savage opens; mid-fight a cold Continue
    // is exact and finishes the fight.
    place(&mut h, Place::Linn);
    assert!(!h.state.npc_visible(OURYU));
    assert!(!send(&mut h, Command::SelectTarget(Some(OURYU))));
    into_linn(&mut h);
    let mid = h.checkpoint();
    let mut c = cold(&mid, Place::Linn);
    assert_eq!(c.checkpoint(), mid);
    assert!(c.state.npc_visible(OURYU));
    fight(&mut c, OURYU);
    assert_eq!(c.state.cop.completed(), pz::SECRETS_OF_WORSHIP);
    fight(&mut h, OURYU);
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert!(h.state.cop_battlefields.won(SAVAGE));
    assert_eq!(field_logs(&h).last(), Some(&(SAVAGE as u8, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&pz::THE_SAVAGE));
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
    assert!(line.contains("The Savage complete"), "{line}");
    // Out of the Linn, the host leads back to Misareaux.
    assert_eq!(
        pz::savage_transfer(area(&h), &h.state.cop_battlefields, h.state.cop.completed()),
        Some(SavagePassage::LinnToMisareaux)
    );
    place(&mut h, Place::Misareaux);
    assert!(pages(&h, SAVAGE_ENTRANCE.id)[0].contains("Sacrarium"));
    assert!(examine(&mut h));
    assert_eq!(h.state.cop_battlefields.active(), None, "never twice");
    // 4-3: the class wakes in place; a cold Continue with Mariselle down is
    // exact; the third defeat (any order) completes the step.
    into_class(&mut h);
    let [mariselle, first, second] = pz::MARISELLE_FOES.map(|f| f.id);
    fight(&mut h, mariselle);
    assert_eq!(h.state.cop.completed(), pz::SECRETS_OF_WORSHIP);
    assert!(h.state.cop_battlefields.active().is_some());
    let partial = h.checkpoint();
    let mut c = cold(&partial, Place::Sacrarium);
    assert_eq!(c.checkpoint(), partial);
    assert!(!c.state.npc_visible(mariselle) && c.state.npc_visible(second));
    fight(&mut c, second);
    fight(&mut c, first);
    assert_eq!(c.state.cop.completed(), 16);
    fight(&mut h, second);
    fight(&mut h, first);
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert!(h.state.cop_battlefields.won(WORSHIP));
    assert_eq!(mission_logs(&h).last(), Some(&pz::SECRETS_OF_WORSHIP));
    assert!(pages(&h, WORSHIP_ENTRANCE.id)[0].contains("Sealion's Den"));
    // 4-4: Prishe on the deck in Sealion's Den.
    place(&mut h, Place::Den);
    assert!(pages(&h, DEN_PRISHE.id)[0].contains("Sacrarium"));
    assert!(talk_at(&mut h, 1.) && talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 17);
    // Without the chapter 5 zones (this fixture is the r6 shape) the line
    // stops at 5-1 and says so with the 27F text; nothing opens twice.
    assert_eq!(
        h.state.cop.current().unwrap().name,
        "The Enduring Tumult of War"
    );
    let r6 = Reach {
        chapter_five: false,
        ..Reach::ALL
    };
    let status = crate::cop_missions::status(h.state.cop, r6);
    assert!(status.contains(UNAVAILABLE_NOTE), "{status}");
    assert_eq!(pages(&h, DEN_PRISHE.id).last().unwrap(), UNAVAILABLE_NOTE);
    place(&mut h, Place::Sacrarium);
    assert_eq!(
        pages(&h, WORSHIP_ENTRANCE.id).last().unwrap(),
        UNAVAILABLE_NOTE
    );
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(mission_logs(&h).last(), Some(&16));
    // Two cold Continues of the end state are identical and exact.
    let done = h.checkpoint();
    let first = cold(&done, Place::Sacrarium);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        cold(&first.checkpoint(), Place::Sacrarium).checkpoint(),
        done
    );
}

#[test]
fn the_savage_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = through_four_one();
    into_linn(&mut h);
    // On foot, the way out is refused while the fight is open.
    let out = SavagePassage::LinnToMisareaux;
    assert!(pz::savage_passage_blocker(
        out.source_scene(),
        out.destination_scene(),
        &h.state.cop_battlefields
    )
    .is_some());
    // Knocked out mid-fight: lost, the round stops, Ouryu hides again and
    // the host carries the player back to Misareaux.
    engage(&mut h, OURYU);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(SAVAGE));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert!(!h.state.npc_visible(OURYU));
    assert_eq!(field_logs(&h).last(), Some(&(SAVAGE as u8, Event::Fell)));
    assert_eq!(h.state.cop.completed(), pz::THE_SAVAGE);
    assert_eq!(
        pz::savage_transfer(area(&h), &h.state.cop_battlefields, pz::THE_SAVAGE),
        Some(out)
    );
    // Re-entered and timed out: lost again, with the gate named.
    rested(&mut h);
    place(&mut h, Place::Misareaux);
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
        Some(&(SAVAGE as u8, Event::TimedOut))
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
    assert!(line.contains("examine the Dilapidated Gate"), "{line}");
    // ...and opened once more, Ouryu must fall to win it.
    into_linn(&mut h);
    fight(&mut h, OURYU);
    assert!(h.state.cop_battlefields.won(SAVAGE));
    assert_eq!(h.state.cop.completed(), pz::SECRETS_OF_WORSHIP);
}

#[test]
fn the_secrets_of_worship_is_lost_in_the_sacrarium_and_retried() {
    let mut h = through_four_one();
    into_linn(&mut h);
    fight(&mut h, OURYU);
    into_class(&mut h);
    // No host transfer for a same-zone fight.
    assert_eq!(
        pz::savage_transfer(area(&h), &h.state.cop_battlefields, 15),
        None
    );
    // Knocked out by a pupil after Mariselle fell: lost, the whole class
    // hides, nothing is recorded.
    fight(&mut h, pz::MARISELLE_FOES[0].id);
    engage(&mut h, pz::MARISELLE_FOES[1].id);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(WORSHIP));
    for f in pz::MARISELLE_FOES {
        assert!(!h.state.npc_visible(f.id));
    }
    assert_eq!(field_logs(&h).last(), Some(&(WORSHIP as u8, Event::Fell)));
    assert_eq!(h.state.cop.completed(), pz::SECRETS_OF_WORSHIP);
    // Retried: all three rise again, and all three must fall.
    rested(&mut h);
    into_class(&mut h);
    for f in pz::MARISELLE_FOES {
        assert_eq!(h.state.cop.completed(), pz::SECRETS_OF_WORSHIP);
        fight(&mut h, f.id);
    }
    assert!(h.state.cop_battlefields.won(WORSHIP));
    assert_eq!(h.state.cop.completed(), 16);
}

#[test]
fn chapter_four_steps_open_only_in_order() {
    // At 3-5 not yet won: the door, the gate, the classroom and Prishe open
    // nothing.
    let mut h = through_three_five(true);
    let mut early = fixture(true, true);
    assert!(talk_at(&mut early, 1.));
    place(&mut early, Place::Safehold);
    assert!(pages(&early, WALNUT_DOOR.id)[0].contains("Voices murmur"));
    examine(&mut early);
    place(&mut early, Place::Misareaux);
    examine(&mut early);
    place(&mut early, Place::Sacrarium);
    talk_at(&mut early, 1.);
    place(&mut early, Place::Den);
    talk_at(&mut early, 1.);
    assert_eq!(early.state.cop.completed(), 1);
    assert_eq!(early.state.cop_battlefields, Default::default());
    // At 4-1: the gate is still barred, the class asleep, Prishe silent.
    place(&mut h, Place::Misareaux);
    assert!(pages(&h, SAVAGE_ENTRANCE.id)[0].contains("barred"));
    examine(&mut h);
    assert_eq!(h.state.cop_battlefields.active(), None);
    place(&mut h, Place::Sacrarium);
    assert!(pages(&h, WORSHIP_ENTRANCE.id)[0].contains("Nothing stirs"));
    talk_at(&mut h, 1.);
    assert!(!h.state.npc_visible(pz::MARISELLE_FOES[0].id));
    assert!(!send(
        &mut h,
        Command::SelectTarget(Some(pz::MARISELLE_FOES[0].id))
    ));
    place(&mut h, Place::Den);
    assert!(pages(&h, DEN_PRISHE.id)[0].contains("clouds"));
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop.completed(), pz::SHELTERING_DOUBT);
    // At 4-2: the classroom and Prishe still refuse; Ancient Vows' way in
    // never opens The Savage.
    let mut h = through_four_one();
    place(&mut h, Place::Sacrarium);
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop_battlefields.active(), None);
    place(&mut h, Place::Den);
    talk_at(&mut h, 1.);
    place(&mut h, Place::Riverne);
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(h.state.cop.completed(), pz::THE_SAVAGE);
    // The Savage open: the classroom refuses while it holds the player.
    into_linn(&mut h);
    place(&mut h, Place::Sacrarium);
    assert!(pages(&h, WORSHIP_ENTRANCE.id)[0].contains("Nothing stirs"));
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop_battlefields.active_index(), Some(SAVAGE));
    // At 4-3, Prishe before the class refuses.
    place(&mut h, Place::Linn);
    wake(&mut h);
    fight(&mut h, OURYU);
    place(&mut h, Place::Den);
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop.completed(), pz::SECRETS_OF_WORSHIP);
    assert_eq!(
        mission_logs(&h)
            .iter()
            .filter(|s| **s == pz::THE_SAVAGE)
            .count(),
        1
    );
}

#[test]
fn chapter_four_needs_the_policy_and_its_catalog() {
    // Policy off: no pages, nothing completes or opens, Ouryu never shows.
    let mut off = through_four_one();
    off.state.cop_available = false;
    place(&mut off, Place::Misareaux);
    assert!(pages(&off, SAVAGE_ENTRANCE.id).is_empty());
    examine(&mut off);
    assert_eq!(off.state.cop_battlefields.active(), None);
    place(&mut off, Place::Linn);
    assert!(!off.state.npc_visible(OURYU));
    place(&mut off, Place::Safehold);
    assert!(pages(&off, WALNUT_DOOR.id).is_empty());
    // Catalog without the chapter 4 zones (the r5 shape): the 27E stop at
    // 4-1, named by the Maw's entrance; forcing the door, the gate, the
    // classroom or Prishe in opens nothing.
    let mut r5 = through_three_five(false);
    let reach = Reach {
        chapter_four: false,
        ..Reach::ALL
    };
    assert!(crate::cop_missions::status(r5.state.cop, reach).contains(CHAPTER_FOUR_ABSENT_NOTE));
    place(&mut r5, Place::Tahrongi);
    assert_eq!(
        pages(&r5, MAW_ENTRANCE.id).last().unwrap(),
        CHAPTER_FOUR_ABSENT_NOTE
    );
    place(&mut r5, Place::Safehold);
    assert!(pages(&r5, WALNUT_DOOR.id).is_empty());
    examine(&mut r5);
    place(&mut r5, Place::Misareaux);
    examine(&mut r5);
    for (at, id) in [
        (Place::Sacrarium, WORSHIP_ENTRANCE.id),
        (Place::Den, DEN_PRISHE.id),
    ] {
        place(&mut r5, at);
        assert!(pages(&r5, id).is_empty(), "{at:?}");
        talk_at(&mut r5, 1.);
    }
    assert_eq!(r5.state.cop.completed(), pz::SHELTERING_DOUBT);
    assert_eq!(r5.state.cop_battlefields.active(), None);
    // Saves past 4-1, mid-Savage or mid-class need the chapter 4 catalog
    // (and the policy); refusals leave the authority unchanged.
    let at_savage = through_four_one();
    let mut savage = through_four_one();
    into_linn(&mut savage);
    let mut class = through_four_one();
    into_linn(&mut class);
    fight(&mut class, OURYU);
    into_class(&mut class);
    fight(&mut class, pz::MARISELLE_FOES[2].id);
    for (cp, at) in [
        (at_savage.checkpoint(), Place::Safehold),
        (savage.checkpoint(), Place::Linn),
        (class.checkpoint(), Place::Sacrarium),
    ] {
        for (cop, chapter_four) in [(true, false), (false, false)] {
            let mut refuse = fixture(cop, chapter_four);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // A save at 4-1 (no chapter 4 progress) still restores in the r5 shape.
    let r5_save = through_three_five(false).checkpoint();
    let mut again = fixture(true, false);
    place(&mut again, Place::Maw);
    again.restore(r5_save.clone()).unwrap();
    assert_eq!(again.checkpoint(), r5_save);
    // The builder needs the policy, the Spires and chapters 2 and 3, before
    // creation only.
    let fresh = || {
        let world = crate::collision::CollisionWorld::new([
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
        ]);
        let z = pz::SEALIONS_DEN;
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
            .with_cop_chapter_two(true)
            .unwrap()
    };
    assert!(fresh().with_cop_chapter_four(true).is_err());
    let on = fresh()
        .with_cop_chapter_three(true)
        .unwrap()
        .with_cop_chapter_four(true)
        .unwrap();
    assert!(on.state.cop_chapter_four);
    assert!(fixture(true, true).with_cop_chapter_four(true).is_err());
}
