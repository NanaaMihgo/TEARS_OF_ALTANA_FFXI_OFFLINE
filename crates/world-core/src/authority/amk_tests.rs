//! A Moogle Kupo d'Etat in the authority: the line walked at its speakers,
//! each step's owned event named once in its own zone, the answers that
//! settle a step, the Cardian confrontation and the dig.
use super::*;
use crate::amk::{self as a, Log};
use crate::collision::CollisionWorld;

/// An area of `zone` on a wide flat floor.
fn host(zone: u16) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            Vec3::new(0., 0., 1.5),
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [
                [-1000., 0., -1000.],
                [1000., 0., 1000.],
                [1000., 0., -1000.],
            ],
            [
                [-1000., 0., -1000.],
                [-1000., 0., 1000.],
                [1000., 0., 1000.],
            ],
        ]),
        Vec2::new(0., 1.5),
        scene,
        area,
    )
    .unwrap()
}

/// The line's record, key items and gil carried into a new area of `zone`.
fn moved(from: &Authority, zone: u16) -> Authority {
    let mut h = host(zone);
    let s = h.state.as_mut();
    s.amk = from.state.amk;
    s.quest_log = from.state.quest_log;
    s.wallet = from.state.wallet;
    h
}

/// Talks to `actor`: the event it named on the maw channel (zone, event),
/// checking a fresh serial (it plays once).
fn talk_event(h: &mut Authority, actor: u32) -> Option<(u16, u16)> {
    let before = h.state.maw_event.map(|m| m.2);
    assert!(
        talk(h.state.as_mut(), actor),
        "{actor:#010x} did not answer"
    );
    let after = h.state.maw_event;
    if after.map(|m| m.2) == before {
        return None;
    }
    let (zone, event, serial, _) = after.unwrap();
    assert_eq!(serial, before.map_or(1, |s| s + 1));
    Some((zone, event))
}

fn moogle_lines(h: &Authority) -> Vec<Log> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Moogle(l) => Some(l),
            _ => None,
        })
        .collect()
}

/// Missions 3 to 9 at their speakers, each event once and in its zone;
/// the line then stops (missions 1 and 2, the Mog House, are walked on the
/// record in `amk::tests`).
#[test]
fn the_line_walks_its_speakers_to_the_stop() {
    let mut start = host(a::UPPER_JEUNO);
    {
        let s = start.state.as_mut();
        s.amk.moogle(true, 10, false).unwrap();
        s.amk.moogle(true, 10, true).unwrap();
        assert!(s.wallet.credit(6000));
    }
    let mut j = moved(&start, a::UPPER_JEUNO);
    assert_eq!(
        talk_event(&mut j, a::INCONSPICUOUS_DOOR),
        Some((244, 10178))
    );
    assert_eq!(
        talk_event(&mut j, a::INCONSPICUOUS_DOOR),
        Some((244, 10186))
    );
    for key in [
        a::STURDY_METAL_STRIP,
        a::PIECE_OF_RUGGED_TREE_BARK,
        a::SAVORY_LAMB_ROAST,
    ] {
        assert!(j.state.as_mut().quest_log.give_key(key));
        talk_event(&mut j, a::INCONSPICUOUS_DOOR).unwrap();
    }
    assert!(moogle_lines(&j).contains(&Log::Completed(a::WELCOME)));
    // Shantotto, in her own zone only.
    assert!(!talk(j.state.as_mut(), a::SHANTOTTO));
    let mut w = moved(&j, a::WINDURST_WALLS);
    assert_eq!(talk_event(&mut w, a::SHANTOTTO), Some((239, 506)));
    assert_eq!(talk_event(&mut w, a::SHANTOTTO), Some((239, 508)));
    // Outer Horutoto: the orbs open the confrontation; its last Cardian
    // wins the starfruit.
    let mut o = moved(&w, a::OUTER_HORUTOTO_RUINS);
    assert_eq!(talk_event(&mut o, a::PLANAR_QM), None);
    for orb in a::ORBS {
        o.state.as_mut().quest_log.give_key(orb);
    }
    assert_eq!(talk_event(&mut o, a::PLANAR_QM), Some((194, 100)));
    assert_eq!(o.state.amk_fight, Some(a::Fight::new(5)));
    o.summon_quest_spawns().unwrap();
    assert!(o.state.quest_spawn_present(a::CARDIAN_FIRST));
    assert!(!o.state.quest_spawn_present(a::CARDIAN_FIRST + 5));
    for i in 0..5 {
        assert!(crystal_war_actions::defeat(
            o.state.as_mut(),
            a::CARDIAN_FIRST + i
        ));
    }
    assert!(o.state.quest_log.has_key(a::RIPE_STARFRUIT));
    assert!(o.state.quest_log.has_key(a::PEACH_CORAL_KEY));
    o.settle_moogle_fight();
    assert!(o.state.amk_fight.is_none());
    assert!(!o.state.quest_spawn_present(a::CARDIAN_FIRST));
    // Shantotto's price, paid on the default answer.
    let mut w = moved(&o, a::WINDURST_WALLS);
    assert_eq!(talk_event(&mut w, a::SHANTOTTO), Some((239, 507)));
    assert!(event_answer_actions::answer(
        w.state.as_mut(),
        239,
        507,
        true,
        1,
        100
    ));
    assert_eq!((w.state.wallet.gil(), w.state.amk.status()), (1000, 1));
    assert_eq!(talk_event(&mut w, a::SHANTOTTO), Some((239, 509)));
    let mut j = moved(&w, a::UPPER_JEUNO);
    assert_eq!(
        talk_event(&mut j, a::INCONSPICUOUS_DOOR),
        Some((244, 10182))
    );
    assert_eq!(
        talk_event(&mut j, a::INCONSPICUOUS_DOOR),
        Some((244, 10189))
    );
    // Mission 7: the dig in the drawn zone, on a ride with Gysahl Greens.
    let site = j.state.amk.dig_site().unwrap();
    let mut d = moved(&j, site.0);
    assert!(!dig(d.state.as_mut()));
    d.state.as_mut().ride = Some(crate::chocobo::Ride { until: u64::MAX });
    assert!(!dig(d.state.as_mut()));
    assert!(d.state.as_mut().craft_give(a::GYSAHL_GREENS, 3));
    d.state.as_mut().amk_dig_spot = Some(0);
    let (x, z) = site.2[0];
    d.state.as_mut().player.position = Vec3::new(x + 1., 0., z);
    assert!(dig(d.state.as_mut()));
    assert_eq!(d.state.craft_held(a::GYSAHL_GREENS), 2);
    assert!(d.state.quest_log.has_key(a::MOLDY_WORM_EATEN_CHEST));
    // A second dig waits.
    assert!(!dig(d.state.as_mut()));
    let mut j = moved(&d, a::UPPER_JEUNO);
    assert_eq!(
        talk_event(&mut j, a::INCONSPICUOUS_DOOR),
        Some((244, 10183))
    );
    // Mission 8.
    let mut g = moved(&j, a::SEA_SERPENT_GROTTO);
    assert!(!talk(g.state.as_mut(), a::WATERFALL_BASIN));
    assert_eq!(talk_event(&mut g, a::SHADY_SCONCE), Some((176, 19)));
    assert_eq!(g.state.maw_event.unwrap().3.unwrap()[0], 176);
    assert_eq!(talk_event(&mut g, a::SHADY_SCONCE), Some((176, 22)));
    assert_eq!(talk_event(&mut g, a::WATERFALL_BASIN), Some((176, 20)));
    let mut j = moved(&g, a::UPPER_JEUNO);
    assert_eq!(
        talk_event(&mut j, a::INCONSPICUOUS_DOOR),
        Some((244, 10184))
    );
    // Mission 9.
    let mut q = moved(&j, a::QUICKSAND_CAVES);
    assert_eq!(talk_event(&mut q, a::GOBLIN_GEOLOGIST), Some((208, 100)));
    let set = *q.state.amk.marker_set().unwrap();
    for i in set {
        assert_eq!(talk_event(&mut q, a::MARKERS[usize::from(i) - 1].0), None);
    }
    assert_eq!(talk_event(&mut q, a::GOBLIN_GEOLOGIST), Some((208, 100)));
    assert!(q.state.quest_log.has_key(a::NAVARATNA_TALISMAN));
    let mut c = moved(&q, a::CHAMBER_OF_ORACLES);
    assert_eq!(talk_event(&mut c, a::SHIMMERING_CIRCLES[0]), Some((168, 5)));
    assert_eq!(c.state.amk.mission(), a::ROAR);
    assert!(moogle_lines(&c).contains(&Log::Completed(a::RESCUE)));
    // Missions 10 to 12: the circle and the door again, the festival.
    assert_eq!(talk_event(&mut c, a::SHIMMERING_CIRCLES[0]), Some((168, 6)));
    let mut j = moved(&c, a::UPPER_JEUNO);
    assert_eq!(
        talk_event(&mut j, a::INCONSPICUOUS_DOOR),
        Some((244, 10185))
    );
    let mut b = moved(&j, a::ZVAHL_BAILEYS);
    arrive(b.state.as_mut());
    assert_eq!(b.state.maw_event.map(|m| (m.0, m.1)), Some((161, 88)));
    assert_eq!(b.state.amk.mission(), a::CHALLENGE);
    // Mission 13: "No thanks" at the Lonely Evergreen asks again; the wrong
    // number keeps the chest shut.
    let mut g = moved(&b, a::BEAUCEDINE_GLACIER);
    let say = |h: &mut Authority, event: u16, option: i32| {
        super::super::event_answer_actions::answer(
            h.state.as_mut(),
            a::BEAUCEDINE_GLACIER,
            event,
            true,
            option,
            0,
        )
    };
    for (option, status) in [(2, 0), (1, 1)] {
        assert_eq!(talk_event(&mut g, a::LONELY_EVERGREEN), Some((111, 504)));
        assert!(say(&mut g, 504, option));
        assert_eq!(g.state.amk.status(), status);
    }
    assert_eq!(talk_event(&mut g, a::GOBLIN_GRENADIER), Some((111, 508)));
    for (option, held) in [(3, false), (4, false), (5, true)] {
        assert_eq!(talk_event(&mut g, a::GOBLIN_GRENADIER), Some((111, 507)));
        assert!(say(&mut g, 507, option));
        assert_eq!(g.state.quest_log.has_key(a::POCKET_MOGBOMB), held);
    }
}

/// Another answer to Shantotto's price gives back the gil and the
/// starfruit; another to the ???'s prompt gives back the orbs and ends the
/// confrontation.
#[test]
fn a_declined_answer_restores_what_the_talk_took() {
    let mut w = host(a::WINDURST_WALLS);
    {
        let s = w.state.as_mut();
        assert!(s.wallet.credit(5000));
        s.quest_log.give_key(a::RIPE_STARFRUIT);
    }
    // Mission 6, reached through the earlier steps on the record.
    let mut r = a::Record::default();
    let mut k = crate::quest_log::Ledger::default();
    r.moogle(true, 10, false);
    r.moogle(true, 10, true);
    r.door(&mut k, 0);
    for key in [
        a::STURDY_METAL_STRIP,
        a::PIECE_OF_RUGGED_TREE_BARK,
        a::SAVORY_LAMB_ROAST,
    ] {
        k.give_key(key);
        r.door(&mut k, 0);
    }
    r.shantotto(&mut k, 0);
    assert_eq!(r.mission(), a::ERRAND);
    w.state.as_mut().amk = r;
    let before = (w.state.amk, w.state.quest_log, w.state.wallet.gil());
    assert_eq!(talk_event(&mut w, a::SHANTOTTO), Some((239, 507)));
    assert_eq!(w.state.wallet.gil(), 0);
    assert!(event_answer_actions::answer(
        w.state.as_mut(),
        239,
        507,
        true,
        0,
        100
    ));
    assert_eq!(
        (w.state.amk, w.state.quest_log, w.state.wallet.gil()),
        before
    );
    assert!(moogle_lines(&w).is_empty());
    // The ???: a "No." (option 1) gives the orbs back.
    let mut o = moved(&w, a::OUTER_HORUTOTO_RUINS);
    o.state.as_mut().quest_log.spend_key(a::RIPE_STARFRUIT);
    o.state.as_mut().quest_log.give_key(a::ORB_OF_COINS);
    assert_eq!(talk_event(&mut o, a::PLANAR_QM), Some((194, 100)));
    assert!(!o.state.quest_log.has_key(a::ORB_OF_COINS));
    assert!(event_answer_actions::answer(
        o.state.as_mut(),
        194,
        100,
        true,
        1,
        3
    ));
    assert!(o.state.quest_log.has_key(a::ORB_OF_COINS));
    assert!(o.state.amk_fight.is_some_and(|f| f.ended));
    o.settle_moogle_fight();
    assert!(o.state.amk_fight.is_none());
}

/// The confrontation is lost when the character strays too far.
#[test]
fn straying_from_the_qm_loses_the_confrontation() {
    let mut o = host(a::OUTER_HORUTOTO_RUINS);
    let s = o.state.as_mut();
    s.amk_fight = Some(a::Fight::new(15));
    s.player.position = a::PLANAR_QM_AT;
    tick(s);
    assert!(s.amk_fight.is_some_and(|f| !f.ended));
    s.player.position = a::PLANAR_QM_AT + Vec3::new(a::FIGHT_REACH + 1., 0., 0.);
    tick(s);
    assert!(s.amk_fight.is_some_and(|f| f.ended));
    assert!(!cardian_up(s, a::CARDIAN_FIRST));
}

/// The Mog House moogle answers only inside a Mog House.
#[test]
fn the_moogle_answers_only_inside_a_mog_house() {
    let mut h = host(230);
    assert!(!moogle(h.state.as_mut()));
    assert!(h.state.amk.is_default());
}
