//! Chains of Promathia chapter 2 (27D) through the ordinary Interact and
//! combat commands, with no seeded completion: 1-1 and 1-2 by their
//! speakers, the three Spires won for real, 2-1 and 2-2 in the Safehold, 2-3
//! at Phomiuna's Iron Gate, 2-4 with Ulmia on Misareaux Coast, and 2-5
//! Ancient Vows as a real fight against three Mammet-19 Epsilon in Monarch
//! Linn, entered at Riverne A01's Spatial Displacement; then the stop at 3-1.
//! Losses (knockout, time), wrong order, policy and catalog refusals and cold
//! restores (mid-fight with a partial defeat mask) are covered too.
//! Analytical fixtures on the 27C pattern: synthetic areas bound to each
//! scene, the residents at +2 X, the Mammets 8 m apart along +Z.
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, PROMATHIA};
use crate::cop_missions::{
    Reach, ANCIENT_VOWS_BATTLEFIELD, CHAPTER_THREE_ABSENT_NOTE, CHAPTER_TWO_ABSENT_NOTE,
    DESPACHIAIRE, IRON_GATE, JUSTINIUS, LINN_ENTRANCE, MONBERAUX, PHERIMOCIEL, RULUDE_AREA,
    RULUDE_SCENE, SAFEHOLD_SCENE, SPIRE_ENTRANCES, ULMIA, UPPER_JEUNO_AREA, UPPER_JEUNO_SCENE,
};
use crate::practice::{Opponent, Outcome};
use crate::promathia_zones::{self as pz, LinnPassage};

const VOWS: usize = ANCIENT_VOWS_BATTLEFIELD;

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
}

/// A synthetic area for `at`: the speaker, resident or Memory Flux at +2 X
/// (a second Safehold resident at -2 X), a Spire's boss at +10 Z, or the
/// three Mammets 8 m apart along +Z from +10 (hidden until woken).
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
    let resident = |area: u16| {
        pz::chapter_two_residents(area)
            .map(|r| actor(r.id, r.row, r.name, near, Role::Interactable))
            .collect::<Vec<_>>()
    };
    let (scene, ordinal, population, session) = match at {
        Place::Jeuno => (
            UPPER_JEUNO_SCENE,
            UPPER_JEUNO_AREA,
            vec![],
            Some((MONBERAUX.id, MONBERAUX.name)),
        ),
        Place::Rulude => (
            RULUDE_SCENE,
            RULUDE_AREA,
            vec![],
            Some((PHERIMOCIEL.id, PHERIMOCIEL.name)),
        ),
        Place::Safehold => (
            SAFEHOLD_SCENE,
            pz::TAVNAZIAN_SAFEHOLD.area,
            vec![
                actor(JUSTINIUS, 9, "Justinius", near, Role::Interactable),
                actor(DESPACHIAIRE, 8, "Despachiaire", -near, Role::Interactable),
            ],
            None,
        ),
        Place::Promyvion(i) => (
            pz::PROMYVIONS[i].scene,
            pz::PROMYVIONS[i].area,
            vec![],
            Some((SPIRE_ENTRANCES[i].id, "Memory Flux")),
        ),
        Place::Spire(i) => {
            let z = pz::SPIRE_ZONES[i];
            let f = pz::battlefield_foes(z.area)[0];
            (
                z.scene,
                z.area,
                vec![actor(
                    f.id,
                    f.row,
                    f.name,
                    Vec3::new(0., 0., 10.),
                    Role::Hostile,
                )],
                None,
            )
        }
        Place::Phomiuna => (
            pz::PHOMIUNA_AQUEDUCTS.scene,
            pz::PHOMIUNA_AQUEDUCTS.area,
            resident(pz::PHOMIUNA_AQUEDUCTS.area),
            None,
        ),
        Place::Misareaux => (
            pz::MISAREAUX_COAST.scene,
            pz::MISAREAUX_COAST.area,
            resident(pz::MISAREAUX_COAST.area),
            None,
        ),
        Place::Riverne => (
            pz::RIVERNE_A01.scene,
            pz::RIVERNE_A01.area,
            resident(pz::RIVERNE_A01.area),
            None,
        ),
        Place::Linn => (
            pz::MONARCH_LINN.scene,
            pz::MONARCH_LINN.area,
            pz::LINN_FOES
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    actor(
                        m.id,
                        m.row,
                        m.name,
                        Vec3::new(0., 0., 10. + 8. * i as f32),
                        Role::Hostile,
                    )
                })
                .collect(),
            None,
        ),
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
    if let Some((id, name)) = session {
        h.state.npcs.push(Npc {
            id,
            name: name.into(),
            position: near,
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

fn fixture(cop: bool, chapter_two: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = true;
    h.state.cop_available = cop;
    h.state.cop_spires = true;
    h.state.cop_chapter_two = chapter_two;
    place(&mut h, Place::Jeuno);
    h
}

/// Stand at `x` (+1 by the speaker, -1 by a second resident), talk, close.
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
        "a defeated Mammet leaves the field"
    );
    h.state.player.position = Vec3::ZERO;
}

/// Spire `i`: entered at its Memory Flux, its boss defeated in the Spire.
fn spire(h: &mut Authority, i: usize) {
    place(h, Place::Promyvion(i));
    assert!(talk_at(h, 1.));
    place(h, Place::Spire(i));
    wake(h);
    fight(h, PROMATHIA[i].opponents[0].id);
    assert!(h.state.cop_battlefields.won(i));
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

/// The host's Monarch Linn passage for the current area and record.
fn transfer(h: &Authority) -> Option<LinnPassage> {
    pz::linn_transfer(area(h), &h.state.cop_battlefields)
}

/// Examine the Spatial Displacement and follow the host into Monarch Linn,
/// where the three Mammets are woken on arrival.
fn into_linn(h: &mut Authority) {
    place(h, Place::Riverne);
    assert!(pages(h, LINN_ENTRANCE.id)[0].contains("Examine it to enter"));
    assert!(talk_at(h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(VOWS));
    assert_eq!(transfer(h), Some(LinnPassage::RiverneToLinn));
    place(h, Place::Linn);
    wake(h);
    assert_eq!(transfer(h), None, "the open battlefield keeps the player");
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

/// 1-1 to 2-2 unseeded: the speakers, the three Spires and the Safehold.
fn through_two_two(chapter_two: bool) -> Authority {
    walked!("through_two_two", chapter_two, || {
        let mut h = fixture(true, chapter_two);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Rulude);
        assert!(talk_at(&mut h, 1.));
        for i in [2, 0, 1] {
            spire(&mut h, i);
        }
        assert_eq!(h.state.cop.completed(), 3);
        place(&mut h, Place::Safehold);
        assert!(talk_at(&mut h, 1.));
        assert!(talk_at(&mut h, -1.));
        assert_eq!(h.state.cop.completed(), 5);
        h
    })
}

/// 2-3 at the Iron Gate and 2-4 with Ulmia.
fn through_two_four() -> Authority {
    walked!("through_two_four", || {
        let mut h = through_two_two(true);
        place(&mut h, Place::Phomiuna);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Misareaux);
        assert!(talk_at(&mut h, 1.));
        assert_eq!(h.state.cop.completed(), 7);
        h
    })
}

#[test]
fn promathia_walkthrough_one_one_to_two_five_unseeded() {
    let mut h = through_two_two(true);
    // With the chapter 2 zones the line continues at 2-3, and Despachiaire
    // no longer names a stop.
    assert_eq!(
        crate::cop_missions::status(h.state.cop, Reach::ALL),
        "Chains of Promathia: Distant Beliefs."
    );
    assert!(!pages(&h, DESPACHIAIRE)
        .iter()
        .any(|l| l.contains("not in this")));
    // 2-3: the Iron Gate in Phomiuna Aqueducts.
    place(&mut h, Place::Phomiuna);
    assert!(pages(&h, IRON_GATE)[0].contains("Beyond the Iron Gate"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 6);
    assert!(pages(&h, IRON_GATE)
        .last()
        .unwrap()
        .contains("Misareaux Coast"));
    // Repeat talks repeat the text and grant nothing.
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 6);
    // 2-4: Ulmia on Misareaux Coast.
    place(&mut h, Place::Misareaux);
    assert!(pages(&h, ULMIA)[0].contains("Will you hear a song"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 7);
    assert!(pages(&h, ULMIA).last().unwrap().contains("Monarch Linn"));
    assert_eq!(h.state.cop.current().unwrap().name, "Ancient Vows");
    assert!(mission_logs(&h).ends_with(&[3, 4, 5, 6]));
    // A cold restore at 2-5 is exact.
    let cp = h.checkpoint();
    assert_eq!(cold(&cp, Place::Misareaux).checkpoint(), cp);
    // 2-5: the Mammets are hidden until Ancient Vows opens.
    place(&mut h, Place::Linn);
    let mammets = pz::LINN_FOES.map(|m| m.id);
    assert!(mammets.iter().all(|m| !h.state.npc_visible(*m)));
    into_linn(&mut h);
    assert!(mammets.iter().all(|m| h.state.npc_visible(*m)));
    // Two down in reverse order; one defeat does not win it.
    fight(&mut h, mammets[2]);
    assert_eq!(h.state.cop_battlefields.active_index(), Some(VOWS));
    assert_eq!(h.state.cop.completed(), 7);
    fight(&mut h, mammets[0]);
    // Mid-fight with two down: a cold Continue is exact, keeps the defeated
    // Mammets down and finishes the fight.
    let mid = h.checkpoint();
    let mut c = cold(&mid, Place::Linn);
    assert_eq!(c.checkpoint(), mid);
    assert!(!c.state.npc_visible(mammets[0]) && !c.state.npc_visible(mammets[2]));
    assert!(c.state.npc_visible(mammets[1]));
    fight(&mut c, mammets[1]);
    assert_eq!(c.state.cop.completed(), 8);
    assert!(c.state.cop_battlefields.won(VOWS));
    assert_eq!(transfer(&c), Some(LinnPassage::LinnToRiverne));
    let line = c
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line();
    assert!(line.contains("Ancient Vows complete"), "{line}");
    assert_eq!(field_logs(&c), vec![(VOWS as u8, Event::Won)]);
    // The uninterrupted session wins the same way.
    fight(&mut h, mammets[1]);
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.key_items, c.state.key_items);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    // (The bounded battle log has scrolled past the earlier steps.)
    assert_eq!(mission_logs(&h).last(), Some(&7));
    assert_eq!(mission_logs(&h).iter().filter(|s| **s == 7).count(), 1);
    assert_eq!(field_logs(&h).last(), Some(&(VOWS as u8, Event::Won)));
    // In this catalog shape (no chapter 3 zones, the r4 stage) the line
    // stops at 3-1 and says so, at the Spatial Displacement too.
    assert_eq!(
        h.state.cop.current().unwrap().name,
        "The Call of the Wyrmking"
    );
    let r4 = Reach {
        chapter_three: false,
        chapter_four: false,
        chapter_five: false,
        ..Reach::ALL
    };
    let status = crate::cop_missions::status(h.state.cop, r4);
    assert!(status.contains(CHAPTER_THREE_ABSENT_NOTE), "{status}");
    place(&mut h, Place::Riverne);
    assert_eq!(
        pages(&h, LINN_ENTRANCE.id).last().unwrap(),
        CHAPTER_THREE_ABSENT_NOTE
    );
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None, "never twice");
    place(&mut h, Place::Misareaux);
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 8);
    // Two cold Continues of the end state are identical and exact.
    let done = h.checkpoint();
    let first = cold(&done, Place::Misareaux);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        cold(&first.checkpoint(), Place::Misareaux).checkpoint(),
        done
    );
}

#[test]
fn ancient_vows_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = through_two_four();
    into_linn(&mut h);
    let mammets = pz::LINN_FOES.map(|m| m.id);
    fight(&mut h, mammets[0]);
    // On foot, the way out is refused while the fight is open.
    let out = LinnPassage::LinnToRiverne;
    assert!(pz::linn_passage_blocker(
        out.source_scene(),
        out.destination_scene(),
        &h.state.cop_battlefields
    )
    .is_some());
    // Knocked out mid-fight: lost, the round stops, the defeat mask clears
    // and the Mammets hide again.
    engage(&mut h, mammets[1]);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(VOWS));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert!(mammets.iter().all(|m| !h.state.npc_visible(*m)));
    assert_eq!(field_logs(&h).last(), Some(&(VOWS as u8, Event::Fell)));
    assert_eq!(h.state.cop.completed(), 7);
    assert_eq!(transfer(&h), Some(out), "carried back to Riverne A01");
    // Re-entered and timed out: lost again, with the entrance named.
    rested(&mut h);
    place(&mut h, Place::Riverne);
    assert!(talk_at(&mut h, 1.));
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(VOWS as u8, Event::TimedOut)));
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
    assert!(line.contains("Spatial Displacement"), "{line}");
    // ...and opened once more, all three must fall again to win it.
    into_linn(&mut h);
    assert!(mammets.iter().all(|m| h.state.npc_visible(*m)));
    for m in mammets {
        fight(&mut h, m);
    }
    assert!(h.state.cop_battlefields.won(VOWS));
    assert_eq!(h.state.cop.completed(), 8);
}

#[test]
fn chapter_two_steps_open_only_in_order() {
    // At 2-2 (not yet done): the Iron Gate, Ulmia and the Spatial
    // Displacement open nothing.
    let mut h = fixture(true, true);
    assert!(talk_at(&mut h, 1.));
    for (at, id) in [
        (Place::Phomiuna, IRON_GATE),
        (Place::Misareaux, ULMIA),
        (Place::Riverne, LINN_ENTRANCE.id),
    ] {
        place(&mut h, at);
        assert!(!pages(&h, id).is_empty());
        assert!(talk_at(&mut h, 1.));
        assert_eq!(h.state.cop.completed(), 1, "{at:?}");
    }
    assert_eq!(h.state.cop_battlefields, Default::default());
    // After 2-2: Ulmia before the Iron Gate, and the Displacement before
    // 2-4, refuse.
    let mut h = through_two_two(true);
    place(&mut h, Place::Misareaux);
    assert!(pages(&h, ULMIA)[0].contains("hums"));
    assert!(talk_at(&mut h, 1.));
    place(&mut h, Place::Riverne);
    assert!(pages(&h, LINN_ENTRANCE.id)[0].contains("nowhere you can follow"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 5);
    assert_eq!(h.state.cop_battlefields.active(), None);
    // The Mammets stay hidden and cannot be targeted before Ancient Vows.
    place(&mut h, Place::Linn);
    let m = pz::LINN_FOES[0].id;
    assert!(!h.state.npc_visible(m));
    assert!(!send(&mut h, Command::SelectTarget(Some(m))));
    // A Spire's Memory Flux never opens again once won.
    place(&mut h, Place::Promyvion(0));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None);
    // In order it proceeds; repeat talks never re-complete.
    place(&mut h, Place::Phomiuna);
    assert!(talk_at(&mut h, 1.) && talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 6);
    place(&mut h, Place::Misareaux);
    assert!(talk_at(&mut h, 1.) && talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 7);
    assert_eq!(mission_logs(&h).iter().filter(|s| **s == 6).count(), 1);
}

#[test]
fn chapter_two_needs_the_policy_and_its_catalog() {
    // Policy off: no pages, nothing completes or opens, Mammets never show.
    let mut off = through_two_four();
    off.state.cop_available = false;
    place(&mut off, Place::Riverne);
    assert!(pages(&off, LINN_ENTRANCE.id).is_empty());
    talk_at(&mut off, 1.);
    assert_eq!(off.state.cop_battlefields.active(), None);
    place(&mut off, Place::Linn);
    assert!(!off.state.npc_visible(pz::LINN_FOES[0].id));
    // Catalog without the chapter 2 zones (the r3 shape): the 27C stop at
    // 2-3; forcing the Iron Gate or the Displacement in opens nothing.
    let mut r3 = through_two_two(false);
    let reach = Reach {
        spires: true,
        chapter_two: false,
        chapter_three: false,
        chapter_four: false,
        chapter_five: false,
        louverance: false,
        three_paths: false,
        chapters_six_seven: false,
        chapter_eight: false,
        dawn: false,
        bibiki: false,
        teleports: false,
        psoxja: false,
        paradox: false,
    };
    assert!(crate::cop_missions::status(r3.state.cop, reach).contains(CHAPTER_TWO_ABSENT_NOTE));
    place(&mut r3, Place::Safehold);
    assert_eq!(
        pages(&r3, DESPACHIAIRE).last().unwrap(),
        CHAPTER_TWO_ABSENT_NOTE
    );
    place(&mut r3, Place::Phomiuna);
    assert!(pages(&r3, IRON_GATE).is_empty());
    talk_at(&mut r3, 1.);
    assert_eq!(r3.state.cop.completed(), 5);
    // Saves past 2-2, or holding an Ancient Vows record, need the chapter 2
    // catalog (and the policy); refusals leave the authority unchanged.
    let at_vows = through_two_four();
    let mut open = through_two_four();
    into_linn(&mut open);
    for (cp, at) in [
        (at_vows.checkpoint(), Place::Misareaux),
        (open.checkpoint(), Place::Linn),
    ] {
        for (cop, chapter_two) in [(true, false), (false, false)] {
            let mut refuse = fixture(cop, chapter_two);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // A save at 2-2 (no chapter 2 progress) still restores in the r3 shape.
    let r3_save = through_two_two(false).checkpoint();
    let mut r3_again = fixture(true, false);
    place(&mut r3_again, Place::Safehold);
    r3_again.restore(r3_save.clone()).unwrap();
    assert_eq!(r3_again.checkpoint(), r3_save);
    // The builder needs the policy and the Spires, before creation only.
    let fresh = || {
        let world = crate::collision::CollisionWorld::new([
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
        ]);
        let z = pz::MISAREAUX_COAST;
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
    };
    assert!(fresh().with_cop_chapter_two(true).is_err());
    assert!(fresh()
        .with_cop_content(true)
        .unwrap()
        .with_cop_chapter_two(true)
        .is_err());
    let on = fresh()
        .with_cop_content(true)
        .unwrap()
        .with_cop_spires(true)
        .unwrap()
        .with_cop_chapter_two(true)
        .unwrap();
    assert!(on.state.cop_chapter_two);
    assert!(fixture(true, true).with_cop_chapter_two(true).is_err());
}

/// Each talk that completes a step names its owned event once, in the
/// speaker's zone (`promathia_events::completed`); a repeat talk names
/// none; the Spires name none; Ancient Vows names Riverne A01's 30/100 on
/// entry and nothing on its win. The record, key items and battlefields are
/// those of the line's own walk.
#[test]
fn promathia_steps_play_their_owned_events_once() {
    use crate::promathia_events as pe;
    let seen = |h: &Authority| h.state.sandoria_event.map(|c| (c.zone, c.event, c.serial));
    let talk = |h: &mut Authority, at: Place, x: f32, step: u8| {
        place(h, at);
        let before = seen(h).map_or(0, |s| s.2);
        assert!(talk_at(h, x));
        assert_eq!(h.state.cop.completed(), step + 1);
        let who = pe::Who::of(h.state.career.campaign(), h.state.nation_mission);
        let c = pe::completed(step, who).unwrap();
        let (zone, event, serial) = seen(h).unwrap();
        assert_eq!((zone, event), (c.zone, c.event), "{step}");
        assert_eq!(zone, area(h), "{step}: in the speaker's zone");
        assert_eq!(serial, before + 1, "{step}");
        // A repeat talk completes nothing and names nothing.
        assert!(talk_at(h, x));
        assert_eq!(seen(h).unwrap().2, serial, "{step}");
    };
    let mut h = fixture(true, true);
    talk(&mut h, Place::Jeuno, 1., 0);
    talk(&mut h, Place::Rulude, 1., 1);
    let serial = seen(&h).unwrap().2;
    for i in [2, 0, 1] {
        spire(&mut h, i);
    }
    assert_eq!(h.state.cop.completed(), 3);
    assert_eq!(seen(&h).unwrap().2, serial, "the Spires name none");
    talk(&mut h, Place::Safehold, 1., 3);
    talk(&mut h, Place::Safehold, -1., 4);
    talk(&mut h, Place::Phomiuna, 1., 5);
    talk(&mut h, Place::Misareaux, 1., 6);
    // The same record as the line's own walk.
    let plain = through_two_four();
    assert_eq!(h.state.cop, plain.state.cop);
    assert_eq!(h.state.key_items, plain.state.key_items);
    assert_eq!(h.state.cop_battlefields, plain.state.cop_battlefields);
    let serial = seen(&h).unwrap().2;
    into_linn(&mut h);
    let (zone, event, entered) = seen(&h).unwrap();
    assert_eq!((zone, event), (pe::RIVERNE_A01, 100));
    assert_eq!(entered, serial + 1);
    for m in pz::LINN_FOES.map(|m| m.id) {
        fight(&mut h, m);
    }
    assert_eq!(h.state.cop.completed(), 8);
    assert_eq!(seen(&h).unwrap().2, entered, "the win names none");
    let cp = h.checkpoint();
    assert_eq!(cold(&cp, Place::Linn).checkpoint(), cp);
}
