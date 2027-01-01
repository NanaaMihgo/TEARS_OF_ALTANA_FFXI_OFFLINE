//! Chains of Promathia 1-3 The Mothercrystals (27C) as three real fights,
//! through the ordinary Interact and combat commands, with no seeded
//! completion: 1-1 and 1-2 by their speakers, each Spire entered at its
//! Promyvion's Memory Flux and won by defeating its boss in the Spire, the
//! Lights and the 1-3 completion on the last win, the host's way on to
//! Lufaise Meadows, then 2-1 and 2-2 in the Safehold and the stop at 2-3.
//! Losses (time, knockout), leaving the Spire, wrong order, policy and
//! catalog refusals and cold restores are covered too. Analytical fixtures
//! on the Zilart test pattern: synthetic areas bound to each scene, the
//! session actors placed as `with_cop_content`/`with_cop_spires` add them,
//! and the Spire's population exactly its boss.
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, PROMATHIA};
use crate::cop_missions::{
    CHAPTER_TWO_ABSENT_NOTE, DESPACHIAIRE, JUSTINIUS, MONBERAUX, PHERIMOCIEL, RULUDE_AREA,
    RULUDE_SCENE, SAFEHOLD_SCENE, SPIRE_ENTRANCES, UPPER_JEUNO_AREA, UPPER_JEUNO_SCENE,
};
use crate::key_items::KeyItem;
use crate::practice::{Opponent, Outcome};
use crate::promathia_zones::{self as pz, ArenaPassage};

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
    Lufaise,
}

/// A synthetic area for `at`: speakers or the Memory Flux at +2 X (session
/// actors outside the population where the policy adds them), the Safehold
/// residents at +2/-2 X, or the Spire's boss at +10 Z (hidden until woken).
fn place(h: &mut Authority, at: Place) {
    use crate::area::{Actor, Binding, Definition, Role};
    let actor = |id: u32, name: &str, home: Vec3, role| Actor {
        id,
        source_row: id & 0xfff,
        name: name.into(),
        home,
        radius: 0.3,
        height: 1.8,
        role,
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
                actor(
                    JUSTINIUS,
                    "Justinius",
                    Vec3::new(2., 0., 0.),
                    Role::Interactable,
                ),
                actor(
                    DESPACHIAIRE,
                    "Despachiaire",
                    Vec3::new(-2., 0., 0.),
                    Role::Interactable,
                ),
            ],
            None,
        ),
        Place::Promyvion(i) => (
            pz::PROMYVIONS[i].scene,
            pz::PROMYVIONS[i].area,
            vec![],
            h.state
                .cop_spires
                .then_some((SPIRE_ENTRANCES[i].id, "Memory Flux")),
        ),
        Place::Spire(i) => {
            let z = pz::SPIRE_ZONES[i];
            let f = pz::battlefield_foes(z.area)[0];
            (
                z.scene,
                z.area,
                vec![actor(f.id, f.name, Vec3::new(0., 0., 10.), Role::Hostile)],
                None,
            )
        }
        Place::Lufaise => (
            pz::LUFAISE_MEADOWS.scene,
            pz::LUFAISE_MEADOWS.area,
            vec![],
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
            position: Vec3::new(2., 0., 0.),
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

fn fixture(cop: bool, spires: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = true;
    h.state.cop_available = cop;
    h.state.cop_spires = spires;
    place(&mut h, Place::Jeuno);
    h
}

/// Stand at `x` (+1 by the speaker or flux, -1 by a second resident), talk,
/// then close.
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

/// The host's Spire passage for the current area and records.
fn transfer(h: &Authority) -> Option<ArenaPassage> {
    pz::battlefield_transfer(area(h), &h.state.cop_battlefields, h.state.cop.completed())
}

/// Follow the host's passage into Spire `i`: the open record travels with the
/// character, the Spire holds exactly its boss, woken on arrival.
fn arrive(h: &mut Authority, i: usize) {
    let inward = transfer(h).expect("the Memory Flux carries the player in");
    assert!(inward.inward() && inward.spire() == i);
    place(h, Place::Spire(i));
    let area = h.state.area.clone();
    let fields = h.state.cop_battlefields;
    assert!(crate::battlefield::wake_line_arena(
        area.as_deref(),
        &fields,
        &mut h.state.area_combat,
        &mut h.state.area_motion,
    )
    .unwrap());
    assert_eq!(transfer(h), None, "the open battlefield keeps the player");
}

/// Full HP between fights, as resting would give.
fn rested(h: &mut Authority) {
    let hp = crate::resources::caps(h.state.career).hp;
    h.state.health.hp = hp;
    if let Some(r) = h.state.practice.as_mut().filter(|r| r.active()) {
        r.player_hp = hp;
    }
}

/// Engage `id` through the ordinary combat round. The authored HP pool is
/// long, so the test leaves only the final blows to the round.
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
    assert!(!h.state.npc_visible(id), "a defeated boss leaves the field");
    h.state.player.position = Vec3::ZERO;
}

/// Enter Spire `i` at its Memory Flux, follow the host in, defeat its boss
/// and follow the host out; returns where the host carried the player.
fn spire(h: &mut Authority, i: usize) -> ArenaPassage {
    place(h, Place::Promyvion(i));
    assert!(pages(h, SPIRE_ENTRANCES[i].id)[0].contains("Examine it to enter"));
    assert!(talk_at(h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(i));
    arrive(h, i);
    let boss = PROMATHIA[i].opponents[0].id;
    fight(h, boss);
    assert!(h.state.cop_battlefields.won(i));
    assert_eq!(h.state.cop_battlefields.active(), None);
    let out = transfer(h).expect("a closed Spire lets the player go");
    assert!(!out.inward() && out.spire() == i);
    out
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

/// A cold restore of `cp` standing in `at`.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = fixture(true, true);
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// 1-1 with Monberaux, then 1-2 with Pherimociel.
fn through_one_two(spires: bool) -> Authority {
    walked!("through_one_two", spires, || {
        let mut h = fixture(true, spires);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Rulude);
        assert!(talk_at(&mut h, 1.));
        assert_eq!(h.state.cop.completed(), 2);
        h
    })
}

#[test]
fn promathia_walkthrough_one_one_to_two_two_through_the_spires_unseeded() {
    let mut h = through_one_two(true);
    assert_eq!(mission_logs(&h), vec![0, 1]);
    assert_eq!(
        crate::cop_missions::status(h.state.cop, crate::cop_missions::Reach::ALL),
        "Chains of Promathia: The Mothercrystals."
    );
    // Mea first: its boss is hidden until its Spire opens, then won for real.
    place(&mut h, Place::Spire(2));
    let delver = PROMATHIA[2].opponents[0].id;
    assert!(
        !h.state.npc_visible(delver),
        "hidden before its battlefield"
    );
    assert_eq!(spire(&mut h, 2), ArenaPassage::SpireToMea);
    assert_eq!(h.state.cop.completed(), 2, "one Spire is not 1-3");
    assert!(!h.state.key_items.has(KeyItem::LightOfMea));
    // A cold restore with one Spire won is exact.
    let cp = h.checkpoint();
    assert_eq!(cold(&cp, Place::Spire(2)).checkpoint(), cp);
    assert_eq!(spire(&mut h, 0), ArenaPassage::SpireToHolla);
    // Mid-fight in Dem: a cold Continue is exact and finishes the fight.
    place(&mut h, Place::Promyvion(1));
    assert!(talk_at(&mut h, 1.));
    arrive(&mut h, 1);
    let mid = h.checkpoint();
    assert_eq!(mid.cop_battlefields.active_index(), Some(1));
    let mut c = cold(&mid, Place::Spire(1));
    assert_eq!(c.checkpoint(), mid);
    let progenerator = PROMATHIA[1].opponents[0].id;
    assert!(c.state.npc_visible(progenerator));
    fight(&mut c, progenerator);
    // The third win completes 1-3 with the three Lights in the same commit,
    // and the host now carries the player on to Lufaise Meadows.
    assert_eq!(c.state.cop.completed(), 3);
    for k in [
        KeyItem::LightOfHolla,
        KeyItem::LightOfDem,
        KeyItem::LightOfMea,
    ] {
        assert!(c.state.key_items.has(k), "{k:?}");
    }
    assert_eq!(transfer(&c), Some(ArenaPassage::DemSpireToLufaise));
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
    assert!(
        line.contains("The Mothercrystals complete") && line.contains("Light of Holla"),
        "{line}"
    );
    assert_eq!(
        field_logs(&c),
        vec![(1, Event::Won)],
        "only this session's events"
    );
    assert_eq!(
        field_logs(&h),
        vec![
            (2, Event::Entered),
            (2, Event::Won),
            (0, Event::Entered),
            (0, Event::Won),
            (1, Event::Entered)
        ]
    );
    // The uninterrupted session wins the same way.
    fight(&mut h, progenerator);
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.key_items, c.state.key_items);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    // Arrival in Lufaise, then 2-1 and 2-2 in the Safehold, unseeded.
    let mut s = h;
    place(&mut s, Place::Lufaise);
    assert_eq!(transfer(&s), None);
    place(&mut s, Place::Safehold);
    assert!(pages(&s, JUSTINIUS)[0].contains("light of the Mothercrystals"));
    assert!(talk_at(&mut s, 1.));
    assert_eq!(s.state.cop.completed(), 4);
    assert!(talk_at(&mut s, -1.));
    assert_eq!(s.state.cop.completed(), 5);
    assert_eq!(mission_logs(&s), vec![0, 1, 2, 3, 4]);
    // Without the chapter 2 zones (the r3 shape) the line stops at 2-3
    // Distant Beliefs and says so.
    assert_eq!(s.state.cop.current().unwrap().name, "Distant Beliefs");
    assert_eq!(
        pages(&s, DESPACHIAIRE).last().unwrap(),
        CHAPTER_TWO_ABSENT_NOTE
    );
    assert!(talk_at(&mut s, -1.) && talk_at(&mut s, 1.));
    assert_eq!(s.state.cop.completed(), 5);
    // The Memory Flux is quiet afterwards and opens nothing.
    place(&mut s, Place::Promyvion(0));
    assert!(pages(&s, SPIRE_ENTRANCES[0].id)[0].contains("already yours"));
    assert!(talk_at(&mut s, 1.));
    assert_eq!(s.state.cop_battlefields.active(), None);
    // Two cold Continues of the end state are identical and exact.
    let done = s.checkpoint();
    let first = cold(&done, Place::Promyvion(0));
    assert_eq!(first.checkpoint(), done);
    assert_eq!(
        cold(&first.checkpoint(), Place::Promyvion(0)).checkpoint(),
        done
    );
}

#[test]
fn spire_fights_are_lost_by_time_or_knockout_and_leaving_keeps_the_timer() {
    let mut h = through_one_two(true);
    place(&mut h, Place::Promyvion(0));
    assert!(talk_at(&mut h, 1.));
    arrive(&mut h, 0);
    let wreaker = PROMATHIA[0].opponents[0].id;
    // On foot, the passages out are refused while the fight is open.
    for p in [
        ArenaPassage::SpireToHolla,
        ArenaPassage::HollaSpireToLufaise,
    ] {
        assert!(pz::arena_passage_blocker(
            p.source_scene(),
            p.destination_scene(),
            &h.state.cop_battlefields,
            h.state.cop.completed()
        )
        .is_some());
    }
    // Leaving by other means (a warp home) does not forfeit it: the timer
    // keeps running and the Memory Flux carries the player back in.
    let (_, before) = h.state.cop_battlefields.active().unwrap();
    place(&mut h, Place::Promyvion(0));
    h.advance(10. / 60.).unwrap();
    let (_, after) = h.state.cop_battlefields.active().unwrap();
    assert!(after < before);
    assert_eq!(transfer(&h), Some(ArenaPassage::HollaToSpire));
    arrive(&mut h, 0);
    // Knocked out mid-fight: lost, the round stops, nothing is granted.
    engage(&mut h, wreaker);
    let keys = h.state.key_items;
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(0));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert_eq!(h.state.key_items, keys);
    assert!(!h.state.npc_visible(wreaker), "hidden once it closes");
    assert_eq!(field_logs(&h).last(), Some(&(0, Event::Fell)));
    assert_eq!(transfer(&h), Some(ArenaPassage::SpireToHolla));
    // Re-entered and timed out: lost again.
    rested(&mut h);
    place(&mut h, Place::Promyvion(0));
    assert!(talk_at(&mut h, 1.));
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(0, Event::TimedOut)));
    assert_eq!(h.state.cop.completed(), 2);
    // ...and the Memory Flux opens it once more, to be won.
    assert!(pages(&h, SPIRE_ENTRANCES[0].id)[0].contains("Examine it to enter"));
    assert!(talk_at(&mut h, 1.));
    arrive(&mut h, 0);
    fight(&mut h, wreaker);
    assert!(h.state.cop_battlefields.won(0));
}

#[test]
fn spires_open_only_in_order_one_at_a_time_and_never_twice() {
    // Before 1-2 is done the Memory Flux opens nothing.
    let mut h = fixture(true, true);
    assert!(talk_at(&mut h, 1.));
    place(&mut h, Place::Promyvion(1));
    assert!(pages(&h, SPIRE_ENTRANCES[1].id)[0].contains("still and silent"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields, Default::default());
    // Justinius before the Lights: nothing.
    let mut h = through_one_two(true);
    place(&mut h, Place::Safehold);
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 2);
    // One Spire at a time: Holla open, Dem's flux refuses.
    place(&mut h, Place::Promyvion(0));
    assert!(talk_at(&mut h, 1.));
    place(&mut h, Place::Promyvion(1));
    assert!(pages(&h, SPIRE_ENTRANCES[1].id)[0].contains("Another Spire"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(0));
    assert_eq!(transfer(&h), None, "Dem's Promyvion does not lead to Holla");
    // The boss of an unopened Spire stays hidden and cannot be targeted.
    place(&mut h, Place::Spire(2));
    let delver = PROMATHIA[2].opponents[0].id;
    assert!(!h.state.npc_visible(delver));
    assert!(!send(&mut h, Command::SelectTarget(Some(delver))));
    // Holla won; its flux never opens it again.
    place(&mut h, Place::Promyvion(0));
    arrive(&mut h, 0);
    fight(&mut h, PROMATHIA[0].opponents[0].id);
    place(&mut h, Place::Promyvion(0));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(
        field_logs(&h)
            .iter()
            .filter(|e| **e == (0, Event::Entered))
            .count(),
        1
    );
    // A missing Light blocks 2-1: win the rest, drop one, Justinius refuses.
    for i in [1, 2] {
        spire(&mut h, i);
    }
    assert_eq!(h.state.cop.completed(), 3);
    assert!(h.state.key_items.take(KeyItem::LightOfDem));
    place(&mut h, Place::Safehold);
    assert!(pages(&h, JUSTINIUS)[0].contains("key item is missing"));
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop.completed(), 3);
}

#[test]
fn spires_need_the_policy_and_the_spire_catalog() {
    // Policy off: no flux pages, nothing opens, the boss never shows.
    let mut off = through_one_two(true);
    off.state.cop_available = false;
    place(&mut off, Place::Promyvion(0));
    assert!(pages(&off, SPIRE_ENTRANCES[0].id).is_empty());
    talk_at(&mut off, 1.);
    assert_eq!(off.state.cop_battlefields, Default::default());
    place(&mut off, Place::Spire(0));
    assert!(!off.state.npc_visible(PROMATHIA[0].opponents[0].id));
    // Catalog without the Spires (r2 shape): no entrance, the 27B stop.
    let mut r2 = through_one_two(false);
    place(&mut r2, Place::Promyvion(0));
    assert!(r2.state.npcs.iter().all(|n| n.id != SPIRE_ENTRANCES[0].id));
    assert!(
        crate::cop_missions::status(r2.state.cop, Default::default())
            .contains("not in this catalog")
    );
    // Forcing the flux identity in still opens nothing without the Spires.
    r2.state.npcs.push(Npc {
        id: SPIRE_ENTRANCES[0].id,
        name: "Memory Flux".into(),
        position: Vec3::new(2., 0., 0.),
        pages: vec!["?".into()],
    });
    assert!(talk_at(&mut r2, 1.));
    assert_eq!(r2.state.cop_battlefields, Default::default());
    // A save holding a Spire record needs the Spires and the policy.
    let mut h = through_one_two(true);
    spire(&mut h, 0);
    let cp = h.checkpoint();
    for (cop, spires) in [(true, false), (false, false)] {
        let mut refuse = fixture(cop, spires);
        let untouched = refuse.checkpoint();
        assert!(refuse.restore(cp.clone()).is_err());
        assert_eq!(refuse.checkpoint(), untouched);
    }
    // The builders: the Spires need the policy, and are pre-creation only.
    let fresh = || {
        let world = crate::collision::CollisionWorld::new([
            [[-90., 0., -30.], [-10., 0., 50.], [-10., 0., -30.]],
            [[-90., 0., -30.], [-90., 0., 50.], [-10., 0., 50.]],
        ]);
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene: pz::PROMYVIONS[2].scene,
                    area_ordinal: pz::PROMYVIONS[2].area,
                    entity_slot: 6740,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::new(-50., 0., 10.),
            )
            .unwrap(),
        );
        Authority::new_area(world, Vec2::new(-50., 10.), pz::PROMYVIONS[2].scene, area)
            .unwrap()
            .with_character_storage()
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
    };
    assert!(fresh().with_cop_spires(true).is_err());
    let on = fresh()
        .with_cop_content(true)
        .unwrap()
        .with_cop_spires(true)
        .unwrap();
    let flux = on
        .state
        .npcs
        .iter()
        .find(|n| n.id == SPIRE_ENTRANCES[2].id)
        .unwrap();
    assert_eq!(
        (flux.name.as_str(), flux.position),
        ("Memory Flux", SPIRE_ENTRANCES[2].home)
    );
    assert_eq!(
        crate::session_actors::presentation_kind(on.state.area.as_deref(), flux.id),
        Some(crate::session_actors::SessionKind::Object)
    );
    let without = fresh().with_cop_content(true).unwrap();
    assert!(without
        .state
        .npcs
        .iter()
        .all(|n| n.id != SPIRE_ENTRANCES[2].id || n.pages.is_empty()));
    assert_eq!(
        on.state.area.as_ref().unwrap().identity(),
        without.state.area.as_ref().unwrap().identity(),
        "the session entrance leaves the population identity unchanged"
    );
    assert!(fixture(true, true).with_cop_spires(true).is_err());
}

#[test]
fn the_three_spire_bosses_win_in_any_order_and_survive_cold_restores() {
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
        let mut h = through_one_two(true);
        for (n, i) in order.into_iter().enumerate() {
            let out = spire(&mut h, i);
            let cp = h.checkpoint();
            let c = cold(&cp, Place::Spire(i));
            assert_eq!(c.checkpoint(), cp);
            if n < 2 {
                assert!(!out.to_lufaise());
                assert_eq!(h.state.cop.completed(), 2);
                assert!(cp.cop_battlefields.consistent_with(2).is_ok());
            } else {
                assert!(out.to_lufaise(), "{order:?}");
                assert_eq!(h.state.cop.completed(), 3);
            }
        }
        assert_eq!(mission_logs(&h), vec![0, 1, 2]);
    }
}
