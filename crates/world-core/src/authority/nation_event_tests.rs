//! Gate N1: the owned-event mission hooks on a real authority state (the
//! defeat and arrival objectives, cues, pending outcomes and pages).
use super::*;
use crate::nation_events as ne;
use crate::other_nations::{Nation, Performed};

const QUADAV: u32 = 0x0108_f010;

fn host(zone: u16) -> Authority {
    host_named(zone, "Copper Quadav")
}

fn host_named(zone: u16, name: &str) -> Authority {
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
            vec![crate::area::Actor {
                id: QUADAV,
                source_row: 16,
                name: name.into(),
                home: Vec3::new(8., 0., 8.),
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
            Vec3::new(0., 0., 1.5),
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
            [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
        ]),
        Vec2::new(0., 1.5),
        scene,
        area,
    )
    .unwrap()
}

/// A Bastok servant with `steps` steps of rank 1 done.
fn bastok(steps: usize) -> crate::other_nations::State {
    let mut s = crate::other_nations::State::default();
    s.adopt(Nation::Bastok).unwrap();
    for _ in 0..steps {
        assert!(s.perform_step(Nation::Bastok).is_some());
    }
    s
}

#[test]
fn fetichism_counts_the_parts_in_the_bag_and_the_guard_takes_them() {
    let part = |id| crate::inventory::Item::decode(id).unwrap();
    let mut h = host_named(143, "Young Quadav");
    h.state.other_nations = bastok(8);
    // A defeat alone gives nothing.
    assert!(!nation_event_actions::defeat(&mut h.state, QUADAV));
    let stage = |h: &Authority| h.state.other_nations.progress(Nation::Bastok).stage();
    for (n, id) in [608, 606, 609, 607].into_iter().enumerate() {
        assert!(h.state.inventory.add(part(id), 1));
        nation_event_actions::settle_parts(&mut h.state);
        assert_eq!(stage(&h), 8 + n as u8);
    }
    // A part dropped again is missing again, and the guard does not pay.
    assert!(h.state.inventory.remove(part(609), 1));
    h.state.wallet = h.state.wallet.prepare();
    nation_event_actions::talk(&mut h.state, ne::CLEADES.id);
    assert_eq!(stage(&h), 10);
    assert_eq!(h.state.other_nations.progress(Nation::Bastok).rank(), 0);
    assert!(h.state.inventory.add(part(609), 1));
    assert!(nation_event_actions::talk(&mut h.state, ne::CLEADES.id));
    assert_eq!(h.state.other_nations.progress(Nation::Bastok).rank(), 1);
    assert!((606..=609).all(|id| h.state.inventory.count(part(id)) == 0));
    // The kills an older build counted are no parts.
    h.state.other_nations = bastok(12);
    nation_event_actions::settle_parts(&mut h.state);
    assert_eq!(stage(&h), 7);
}

#[test]
fn a_geyser_of_the_wadi_throws_the_player_and_takes_the_survey() {
    use crate::geysers::GEYSERS;
    let mut h = host(191);
    h.state.other_nations = bastok(5);
    assert!(
        !nation_event_actions::arrive(&mut h.state),
        "not on arrival"
    );
    let stage = |h: &Authority| h.state.other_nations.progress(Nation::Bastok).stage();
    let before = stage(&h);
    nation_event_actions::geyser(&mut h.state);
    assert_eq!(stage(&h), before, "nor beside one");
    let throw = |h: &mut Authority| {
        h.state.player.position = (GEYSERS[0].low + GEYSERS[0].high) * 0.5;
        h.state.player.motion = crate::falling::Motion::Grounded;
        for _ in 0..GEYSERS[0].ticks {
            nation_event_actions::geyser(&mut h.state);
            // A save made in the air is a valid fall.
            let p = h.state.player;
            p.motion.validate(p.position).unwrap();
        }
        assert!(h.state.geyser.is_none());
        assert!(h.state.player.position.distance(GEYSERS[0].landing) < 1e-3);
    };
    throw(&mut h);
    assert_eq!(stage(&h), before + 1);
    assert!(h
        .state
        .key_items
        .has(crate::key_items::KeyItem::RedAcidityTester));
    // It throws anybody, any time; the reading is taken once.
    throw(&mut h);
    assert_eq!(stage(&h), before + 1);
}

#[test]
fn guard_talk_waits_for_the_event_outcome_and_the_last_talk_pays() {
    let mut h = host(235);
    h.state.other_nations = bastok(0);
    assert!(nation_event_actions::talk(&mut h.state, ne::CLEADES.id));
    assert!(h.state.mission_pending.is_some());
    assert!(!h.state.other_nations.progress(Nation::Bastok).active());
    // "No, maybe later." (0x1001 = 1) changes nothing and clears the wait.
    assert!(!nation_event_actions::result(&mut h.state, true, 1));
    assert!(h.state.mission_pending.is_none());
    assert!(nation_event_actions::talk(&mut h.state, ne::CLEADES.id));
    assert!(nation_event_actions::result(&mut h.state, true, 0));
    assert!(h.state.other_nations.progress(Nation::Bastok).active());
    // A result with nothing pending is refused.
    assert!(!nation_event_actions::result(&mut h.state, true, 0));
    // Not played (no event cache): the accepting outcome.
    h.state.other_nations = bastok(3);
    assert!(nation_event_actions::talk(&mut h.state, ne::CLEADES.id));
    assert!(nation_event_actions::result(&mut h.state, false, 0));
    assert_eq!(h.state.other_nations.progress(Nation::Bastok).stage(), 3);
    // The rank-up talk completes rank 1 and pays its row once.
    h.state.other_nations = bastok(12);
    for id in 606..=609 {
        let part = crate::inventory::Item::decode(id).unwrap();
        assert!(h.state.inventory.add(part, 1));
    }
    h.state.wallet = h.state.wallet.prepare();
    let gil = h.state.wallet.gil();
    assert!(nation_event_actions::talk(&mut h.state, ne::CLEADES.id));
    let p = h.state.other_nations.progress(Nation::Bastok);
    assert_eq!((p.rank(), p.active()), (1, false));
    let row = crate::other_nations::mission(Nation::Bastok, 1).unwrap();
    assert_eq!(h.state.wallet.gil(), gil + row.gil);
    // Gate N2: rank 2 is owned-event too: the guard's menu offers 2-1.
    assert!(nation_event_actions::talk(&mut h.state, ne::CLEADES.id));
    let pending = h.state.mission_pending.expect("the menu waits");
    assert_eq!((pending.rank, pending.event), (2, 1001));
    assert_eq!(
        h.state
            .other_nations
            .available(Nation::Bastok)
            .unwrap()
            .rank,
        2
    );
}

/// Testers, rc29: the guard of the Bastok Mines hands out 3-2, and Davyad, in
/// the same area, had nothing to say until the guard was spoken to again.
#[test]
fn the_next_person_of_the_same_area_answers_as_the_guards_scene_ends() {
    let mut h = host_named(234, "Goraow");
    let (line, before) = (1..=10)
        .find_map(|rank| {
            let line = ne::line(Nation::Bastok, rank)?;
            let at = line.steps.iter().position(|s| {
                s.mission == "3-2"
                    && matches!(s.trigger, ne::Trigger::Talk(t)
                        if t.iter().any(|t| t.npc.id == ne::DAVYAD.id))
            })?;
            Some((line, at - 1))
        })
        .unwrap();
    let mut s = crate::other_nations::State::default();
    s.adopt(Nation::Bastok).unwrap();
    loop {
        let p = s.progress(Nation::Bastok);
        if p.rank() + 1 == line.rank && ne::next_step(line, p.active(), p.stage()) == Some(before) {
            break;
        }
        assert!(s.perform_step(Nation::Bastok).is_some());
    }
    h.state.other_nations = s;
    h.refresh_task_pages();
    let speaks = |h: &Authority| {
        let davyad = h.state.npcs.iter().find(|n| n.id == ne::DAVYAD.id);
        !davyad.unwrap().pages.is_empty()
    };
    assert!(!speaks(&h), "nothing to say yet");
    let step = line.step(before).unwrap();
    let guard = step.trigger.events().iter().find(|t| t.npc.zone == 234);
    assert!(nation_event_actions::talk(
        &mut h.state,
        guard.unwrap().npc.id
    ));
    let work = match step.outcome {
        ne::Outcome::Equals(work) => work,
        _ => 0,
    };
    assert!(send(
        &mut h,
        Command::MissionEventResult { played: true, work }
    ));
    assert!(speaks(&h), "he answers at once");
}

#[test]
fn mission_npcs_are_placed_and_talkable_only_with_a_cue() {
    let mut h = host(237);
    let ids: Vec<u32> = ne::area_npcs(237).iter().map(|n| n.id).collect();
    for id in &ids {
        assert!(h.state.npcs.iter().any(|n| n.id == *id), "{id:#x} placed");
    }
    let pages = |h: &Authority, id: u32| {
        h.state
            .npcs
            .iter()
            .find(|n| n.id == id)
            .unwrap()
            .pages
            .clone()
    };
    // A character serving no nation: none of them speaks.
    h.refresh_task_pages();
    assert!(pages(&h, ne::CID.id).is_empty());
    h.state.other_nations = bastok(4);
    h.refresh_task_pages();
    assert!(pages(&h, ne::CID.id)[0].contains("Cid"));
    assert!(
        !pages(&h, ne::MALDUC.id).is_empty(),
        "the guard answers 'busy'"
    );
    // The Windurst line never speaks to a Bastok servant.
    assert!(ne::talk_cue(Nation::Windurst, 1, false, 0, ne::CID.id).is_none());
    let mut s = bastok(0);
    assert_eq!(s.perform_step(Nation::Windurst), None);
    assert_eq!(s.perform_step(Nation::Bastok), Some(Performed::Accepted));
}

#[test]
fn mission_steps_hand_over_and_take_back_real_key_items() {
    use crate::key_items::KeyItem;
    // Makarim hands over the Zeruhn Report (1-1 step 1)...
    let mut h = host(172);
    h.state.other_nations = bastok(1);
    assert!(nation_event_actions::talk(&mut h.state, ne::MAKARIM.id));
    assert!(h.state.key_items.has(KeyItem::ZeruhnReport));
    assert!(!h.state.key_items.zilart_used() && h.state.key_items.nation_used());
    // ...and Naji takes it back (step 2).
    let carried = (h.state.other_nations, h.state.key_items);
    let mut naji = host(237);
    (naji.state.other_nations, naji.state.key_items) = carried;
    assert!(nation_event_actions::talk(&mut naji.state, ne::NAJI.id));
    assert!(!naji.state.key_items.has(KeyItem::ZeruhnReport));
    // A save from before N2 (the step done, no key held) still advances.
    let mut old = host(237);
    old.state.other_nations = bastok(2);
    assert!(nation_event_actions::talk(&mut old.state, ne::NAJI.id));
    assert!(!old.state.key_items.used());
    assert_eq!(old.state.other_nations.progress(Nation::Bastok).stage(), 2);
}

fn send(server: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: server.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    server.receive(&bytes).unwrap()
}

/// Gate N3: Qu'Bia Arena with the Burning Circle and the Archlich's
/// formation (owned ids), for a Bastok rank-5 character.
fn qubia(steps: usize) -> Authority {
    use crate::nation_mission::feiyin;
    let mut actors = vec![crate::area::Actor {
        id: feiyin::CIRCLE,
        source_row: 582,
        name: "Burning Circle".into(),
        role: crate::area::Role::Interactable,
        home: Vec3::new(0., 0., 2.),
        radius: 0.3,
        height: 1.8,
    }];
    for (i, id) in feiyin::ENEMIES.into_iter().enumerate() {
        actors.push(crate::area::Actor {
            id,
            source_row: i as u32 + 1,
            name: "Skeleton fixture".into(),
            role: crate::area::Role::Hostile,
            home: Vec3::new(2. + (i % 3) as f32 * 2., 0., -((i / 3) as f32) * 3.),
            radius: 0.3,
            height: 1.8,
        });
    }
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene: feiyin::QUBIA,
                area_ordinal: 206,
                entity_slot: 6926,
                entity_source: 91,
                area_source: 92,
            },
            actors,
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        feiyin::QUBIA,
        area,
    )
    .unwrap();
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::Bastok,
    )
    .unwrap();
    h.state.magic.clamp_to_cap(0);
    h.state.other_nations = bastok(steps);
    nation_event_actions::refresh_pages(&mut h.state);
    h
}

#[test]
fn a_bastok_rank_five_enters_the_shared_rank_five_battlefield() {
    // Ranks 1-4 (13 + 20 + 33 + 9 steps) and rank 5's accept, briefing and
    // Zeid: the next step is The Rank 5 Mission.
    let before = 13 + 20 + 33 + 9;
    let mut early = qubia(before + 2);
    assert!(nation_event_actions::battlefield(&early.state).is_none());
    assert!(!send(&mut early, Command::EnterBattlefield));
    let mut h = qubia(before + 3);
    assert_eq!(
        nation_event_actions::battlefield(&h.state),
        Some((ne::RANK_FIVE_FORMATION, ne::BURNING_CIRCLE.id))
    );
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(ne::BURNING_CIRCLE.id));
    let sandoria = h.state.nation_mission;
    assert!(enter(&mut h));
    assert!(h.state.battle_group.active());
    assert_eq!(
        h.state.nation_mission, sandoria,
        "San d'Oria's record is untouched"
    );
    // A save in the battlefield restores (the formation is the step's).
    let saved = h.checkpoint();
    let mut fresh = qubia(before + 3);
    fresh.restore(saved.clone()).unwrap();
    assert_eq!(fresh.checkpoint(), saved);
    // An attendant does not complete the step; the Archlich does.
    let stage = h.state.other_nations.progress(Nation::Bastok).stage();
    assert!(!nation_event_actions::defeat(&mut h.state, 0x010c_e002));
    assert!(nation_event_actions::defeat(&mut h.state, ne::ARCHLICH));
    assert_eq!(
        h.state.other_nations.progress(Nation::Bastok).stage(),
        stage + 1
    );
    // Outside a formation the boss's defeat is no battlefield victory.
    let mut outside = qubia(before + 3);
    assert!(!nation_event_actions::defeat(
        &mut outside.state,
        ne::ARCHLICH
    ));
}

/// Enter the battlefield, and begin its fight where it waits.
fn enter(h: &mut Authority) -> bool {
    let entered = send(h, Command::EnterBattlefield);
    arena_actions::begin(&mut h.state).unwrap();
    entered
}

fn encounter_progress(e: &ne::Encounter, stage: u8) -> crate::other_nations::State {
    let mut progress = crate::other_nations::State::default();
    progress.adopt(e.nation).unwrap();
    for _ in 0..600 {
        if progress
            .line()
            .is_some_and(|(l, p)| l.rank == e.rank && p.active() && p.stage() == stage)
        {
            return progress;
        }
        assert!(progress.perform_step(e.nation).is_some());
    }
    panic!("encounter progress unreachable");
}

/// Source-independent arena: retains every built-in formation sharing this
/// scene, with separated bodies on a flat supported floor. The bounded Saintly
/// policy uses its analytical room fixture instead of scattering its roster at
/// the entrance. Stats remain real; geometry is synthetic unit-test setup.
fn admitted_encounter(e: &ne::Encounter, stage: u8) -> Authority {
    use crate::area::{Actor, Binding, Definition, Role};
    let catalog = crate::battle_group::builtin().unwrap();
    let f = catalog.current(e.formation).unwrap();
    let (area, collision) = if f.room_policy == crate::battle_group::room::SAINTLY {
        (
            std::sync::Arc::new(crate::battle_group::room::fixture_area()),
            crate::battle_group::room::fixture_world(),
        )
    } else {
        let base = e.entrance.home.map(Vec3::from).unwrap_or(Vec3::ZERO);
        let mut actors: Vec<Actor> = Vec::new();
        for id in 1..=21 {
            let Ok(other) = catalog.current(id) else {
                continue;
            };
            if other.scene != f.scene {
                continue;
            }
            for (id, role) in std::iter::once((other.trigger, Role::Interactable))
                .chain(other.members.iter().map(|id| (*id, Role::Hostile)))
            {
                if actors.iter().any(|a| a.id == id) {
                    continue;
                }
                let i = actors.len();
                let home = if id == e.entrance.id {
                    base
                } else {
                    base + Vec3::new(4. + (i % 4) as f32 * 2.5, 0., -8. - (i / 4) as f32 * 3.)
                };
                actors.push(Actor {
                    id,
                    source_row: id & 1023,
                    name: format!("Fixture {id}"),
                    home,
                    radius: 0.3,
                    height: 1.8,
                    role,
                });
            }
        }
        let spawn = base + Vec3::Z * 2.;
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: f.scene,
                    area_ordinal: f.area,
                    entity_slot: 6720 + u32::from(f.area),
                    entity_source: 91,
                    area_source: 92,
                },
                actors,
                spawn,
            )
            .unwrap(),
        );
        let collision = CollisionWorld::new(
            [
                [[-80., 0., -80.], [80., 0., 80.], [80., 0., -80.]],
                [[-80., 0., -80.], [-80., 0., 80.], [80., 0., 80.]],
            ]
            .map(|triangle| triangle.map(|p| (Vec3::from(p) + base).to_array())),
        );
        (area, collision)
    };
    let mut h = Authority::new_area(collision, area.spawn().unwrap().xz(), f.scene, area).unwrap();
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        match e.nation {
            Nation::Bastok => crate::campaign::Campaign::Bastok,
            Nation::Windurst => crate::campaign::Campaign::Windurst,
        },
    )
    .unwrap();
    h.state.magic.clamp_to_cap(0);
    h.state.other_nations = encounter_progress(e, stage);
    nation_event_actions::refresh_pages(&mut h.state);
    h
}

#[test]
fn nation_battlefields_room_search_finds_supported_floor_between_cardinal_offsets() {
    let e = ne::ENCOUNTERS.iter().find(|e| e.formation == 16).unwrap();
    let mut h = admitted_encounter(e, e.first_stage);
    let catalog = crate::battle_group::builtin().unwrap();
    let formation = catalog.current(16).unwrap();
    let area = h.state.area.as_ref().unwrap();
    let primary = area.actor(formation.members[0]).unwrap().home;
    let destination = primary + Vec3::Z * 6.;
    let spawn = area.spawn().unwrap();
    // Only the return pad and the six-unit arrival pad have real floor. The
    // old eight/ten-unit offsets miss both, as can happen in narrow rooms.
    let triangles = [spawn, destination].into_iter().flat_map(|p| {
        let a = (p + Vec3::new(-0.8, 0., -0.8)).to_array();
        let b = (p + Vec3::new(0.8, 0., -0.8)).to_array();
        let c = (p + Vec3::new(0.8, 0., 0.8)).to_array();
        let d = (p + Vec3::new(-0.8, 0., 0.8)).to_array();
        [[a, c, b], [a, d, c]]
    });
    h.state.collision = std::sync::Arc::new(CollisionWorld::new(triangles));
    let found = h.state.battlefield_destination(formation).unwrap();
    assert!(found.distance(destination) < 0.1);
    assert!(h.state.collision.can_stand(found, 0.3));
    // A missing return floor still refuses admission; a nearby arrival floor
    // must never bypass the safe exit requirement.
    h.state.collision = std::sync::Arc::new(CollisionWorld::new([[
        (destination + Vec3::new(-1., 0., -1.)).to_array(),
        (destination + Vec3::new(1., 0., 1.)).to_array(),
        (destination + Vec3::new(1., 0., -1.)).to_array(),
    ]]));
    assert!(h.state.battlefield_destination(formation).is_none());
}

#[test]
fn nation_battlefields_saintly_fixture_honors_room_mapping_and_return_floor_safety() {
    use crate::battle_group::room;
    let encounter = ne::ENCOUNTERS.iter().find(|e| e.formation == 17).unwrap();
    let mut host = admitted_encounter(encounter, encounter.first_stage);
    let area = host.state.area.as_ref().unwrap().clone();
    let definition = crate::battle_group::builtin().unwrap().current(17).unwrap();
    let room = room::Room::load(definition.room_policy, &area).unwrap();
    let destination = host.state.battlefield_destination(definition).unwrap();
    assert!(room.contains(destination));
    assert!(host.state.collision.can_stand(destination, 0.3));
    assert!(host.state.battlefield_room_connected());

    // Merely supplying the same IDs on a flat floor does not authorize a new
    // room mapping. This reproduces the obsolete entrance-scattered fixture.
    let mut actors = area.actors().to_vec();
    for actor in actors.iter_mut().filter(|a| room::Room::member(a.id)) {
        actor.home = area.spawn().unwrap() + Vec3::X * (4. + (actor.id & 3) as f32 * 2.5);
    }
    let remapped = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(area.binding(), actors, area.spawn().unwrap())
            .unwrap(),
    );
    assert!(room::Room::load(definition.room_policy, &remapped).is_err());
    assert!(crate::battle_group::builtin()
        .unwrap()
        .validate_area(&remapped)
        .is_err());
    let mut rejected = Authority::new_area(
        room::fixture_world(),
        remapped.spawn().unwrap().xz(),
        definition.scene,
        remapped,
    )
    .unwrap();
    rejected.state.career = host.state.career;
    rejected.state.magic.clamp_to_cap(0);
    rejected.state.other_nations = host.state.other_nations;
    nation_event_actions::refresh_pages(&mut rejected.state);
    assert!(send(&mut rejected, Command::Interact));
    assert_eq!(
        rejected.state.battlefield_entry_blocker(),
        Some("Battlefield room or return placement unavailable")
    );
    let unchanged = rejected.checkpoint();
    assert!(!send(&mut rejected, Command::EnterBattlefield));
    assert_eq!(
        rejected.checkpoint(),
        unchanged,
        "invalid mapping must fail before admission mutates state"
    );

    // The arena floor alone cannot waive a safe entrance/return placement.
    assert!(send(&mut host, Command::Interact));
    host.state.collision = std::sync::Arc::new(CollisionWorld::new([
        [
            [-200., -56., -260.],
            [-100., -56., -180.],
            [-100., -56., -260.],
        ],
        [
            [-200., -56., -260.],
            [-200., -56., -180.],
            [-100., -56., -180.],
        ],
    ]));
    assert!(host.state.collision.can_stand(destination, 0.3));
    assert!(host.state.battlefield_return_pose().is_none());
    assert_eq!(
        host.state.battlefield_entry_blocker(),
        Some("Battlefield room or return placement unavailable")
    );
    let unchanged = host.checkpoint();
    assert!(!send(&mut host, Command::EnterBattlefield));
    assert_eq!(
        host.checkpoint(),
        unchanged,
        "missing return floor must fail atomically"
    );
}

#[test]
fn nation_battlefields_all_six_require_earned_admission_and_isolate_opponents() {
    for e in ne::ENCOUNTERS {
        let mut h = admitted_encounter(&e, e.first_stage);
        let f = crate::battle_group::builtin()
            .unwrap()
            .current(e.formation)
            .unwrap();
        assert_eq!(h.state.battlefield_formation_id(), e.formation);
        for id in &f.members {
            assert!(
                !h.state.npc_visible(*id),
                "{} before admission",
                e.formation
            );
            assert!(!send(&mut h, Command::SelectTarget(Some(*id))));
            assert!(
                !h.trusted_mission_defeat(*id),
                "an isolated kill is not a victory"
            );
        }
        assert!(
            !send(&mut h, Command::EnterBattlefield),
            "must speak at the entrance"
        );
        assert!(send(&mut h, Command::Interact), "{} interact", e.formation);
        assert_eq!(h.state.conversation.npc_id(), Some(e.entrance.id));
        assert_eq!(
            h.state.battlefield_entry_blocker(),
            None,
            "{} entry",
            e.formation
        );
        let old_nation = h.state.nation_mission;
        assert!(enter(&mut h));
        assert_eq!(h.state.nation_mission, old_nation);
        assert_eq!(
            h.state.battle_group.living(h.state.practice),
            f.members.len()
        );
        for id in &f.members {
            assert!(h.state.npc_visible(*id));
        }
        assert!(
            !send(&mut h, Command::EnterBattlefield),
            "no overlapping admission"
        );
        let saved = h.checkpoint();
        assert!(h.travel_within_area(h.state.spawn, 0.).is_err());
        assert_eq!(h.checkpoint(), saved, "active attempt cannot travel");
        let mut fresh = admitted_encounter(&e, e.first_stage);
        fresh.restore(saved.clone()).unwrap();
        assert_eq!(fresh.checkpoint(), saved, "{} Continue", e.formation);
        let mut wrong = saved.clone();
        wrong.other_nations = Default::default();
        assert!(
            fresh.preflight_restore(wrong).is_err(),
            "attempt requires mission ownership"
        );
        assert_eq!(fresh.checkpoint(), saved, "failed restore is atomic");
    }
}

#[test]
fn nation_battlefields_only_complete_linked_victory_advances_once_and_imports_partial_stages() {
    for e in ne::ENCOUNTERS {
        for stage in e.first_stage..=e.last_stage {
            let mut h = admitted_encounter(&e, stage);
            assert!(send(&mut h, Command::Interact));
            assert!(enter(&mut h));
            let wallet = h.state.wallet;
            let partial = h.state.other_nations;
            assert!(!nation_event_actions::finish_battlefield(&mut h.state));
            let mut rounds = h.state.battle_group.rounds(h.state.practice);
            for round in rounds.iter_mut().flatten().skip(1) {
                round.finish(crate::practice::Outcome::Won);
                h.state.battle_group.update_enemy(*round);
            }
            // Even if every attendant is down, the primary still has to win.
            assert!(!nation_event_actions::finish_battlefield(&mut h.state));
            assert_eq!(h.state.other_nations, partial);
            h.state
                .practice
                .as_mut()
                .unwrap()
                .finish(crate::practice::Outcome::Won);
            assert!(nation_event_actions::finish_battlefield(&mut h.state));
            assert_eq!(
                h.state.other_nations.progress(e.nation).stage(),
                e.last_stage + 1
            );
            assert!(!nation_event_actions::finish_battlefield(&mut h.state));
            assert_eq!(
                h.state.wallet, wallet,
                "battle victory itself pays no repeated rank reward"
            );
            let primary = h.state.practice.as_mut().unwrap();
            h.state
                .battle_group
                .advance_target(primary, &mut h.state.poison);
            assert!(!h.state.battle_group.active());
            let f = crate::battle_group::builtin()
                .unwrap()
                .current(e.formation)
                .unwrap();
            assert!(
                f.members.iter().all(|id| !h.state.npc_visible(*id)),
                "hide after attempt"
            );
        }
    }
}

#[test]
fn nation_battlefields_loss_timeout_leave_objectives_unchanged_and_allow_retry() {
    for e in ne::ENCOUNTERS {
        let mut h = admitted_encounter(&e, e.first_stage);
        assert!(send(&mut h, Command::Interact));
        assert!(enter(&mut h));
        let progress = h.state.other_nations;
        let saved = h.checkpoint();
        let mut fresh = admitted_encounter(&e, e.first_stage);
        fresh.restore(saved).unwrap();
        assert_eq!(fresh.state.battle_group.remaining_ticks(), Some(54000));
        while !fresh.state.battle_group.tick_deadline() {}
        fresh
            .state
            .practice
            .as_mut()
            .unwrap()
            .finish(crate::practice::Outcome::Stopped);
        fresh
            .state
            .battle_group
            .synchronize(
                fresh.state.practice.as_mut().unwrap(),
                fresh.state.career,
                fresh.state.health.hp,
            )
            .unwrap();
        assert!(!nation_event_actions::finish_battlefield(&mut fresh.state));
        fresh.state.battle_group.advance_target(
            fresh.state.practice.as_mut().unwrap(),
            &mut fresh.state.poison,
        );
        assert_eq!(fresh.state.other_nations, progress);
        assert!(!fresh.state.battle_group.active());
        let spawn = fresh.state.area.as_ref().unwrap().spawn().unwrap();
        fresh.state.player = Player::new(spawn);
        fresh.state.practice = None;
        nation_event_actions::refresh_pages(&mut fresh.state);
        assert!(send(&mut fresh, Command::Interact));
        assert!(enter(&mut fresh), "earned retry {}", e.formation);
        assert_eq!(fresh.state.battle_group.remaining_ticks(), Some(54000));
        assert_eq!(fresh.state.other_nations, progress);
        assert_eq!(
            fresh.state.battle_group.living(fresh.state.practice),
            crate::battle_group::builtin()
                .unwrap()
                .current(e.formation)
                .unwrap()
                .members
                .len()
        );
    }
}

#[test]
fn nation_battlefields_optional_population_requires_all_members_except_published_n5_fountain() {
    let catalog = crate::battle_group::builtin().unwrap();
    for e in ne::ENCOUNTERS {
        let h = admitted_encounter(&e, e.first_stage);
        let original = h.state.area.as_ref().unwrap();
        let f = catalog.current(e.formation).unwrap();
        for missing in &f.members {
            let actors = original
                .actors()
                .iter()
                .filter(|a| a.id != *missing)
                .cloned()
                .collect();
            let changed = crate::area::Definition::new_with_spawn(
                original.binding(),
                actors,
                original.spawn().unwrap(),
            )
            .unwrap();
            let result = catalog.validate_area(&changed);
            if e.formation == 21 && *missing == 0x010a_a001 {
                assert!(
                    result.is_ok(),
                    "published N5 aces-only Fountain stays valid"
                );
            } else if f.members.len() > 1 {
                assert!(
                    result.is_err(),
                    "formation {} missing {missing:#x} must reject",
                    e.formation
                );
            }
        }
    }
    let e = &ne::ENCOUNTERS[5];
    let h = admitted_encounter(e, e.first_stage);
    let original = h.state.area.as_ref().unwrap();
    let mut actors: Vec<_> = original
        .actors()
        .iter()
        .filter(|a| a.id != 0x010a_a001)
        .cloned()
        .collect();
    actors
        .iter_mut()
        .find(|a| a.id == 0x010a_a004)
        .unwrap()
        .role = crate::area::Role::Interactable;
    let malformed = crate::area::Definition::new_with_spawn(
        original.binding(),
        actors,
        original.spawn().unwrap(),
    )
    .unwrap();
    assert!(
        catalog.validate_area(&malformed).is_err(),
        "N5 exception still validates every ace's hostile role"
    );
}

#[test]
fn nation_battlefields_lost_attempt_does_not_advance_and_failed_retry_does_not_spend() {
    for e in ne::ENCOUNTERS {
        let mut h = admitted_encounter(&e, e.first_stage);
        assert!(send(&mut h, Command::Interact));
        assert!(enter(&mut h));
        let progress = h.state.other_nations;
        h.state.health.hp = 0;
        h.state
            .battle_group
            .synchronize(h.state.practice.as_mut().unwrap(), h.state.career, 0)
            .unwrap();
        assert!(!nation_event_actions::finish_battlefield(&mut h.state));
        let primary = h.state.practice.as_mut().unwrap();
        assert_eq!(primary.outcome, crate::practice::Outcome::Lost);
        h.state
            .battle_group
            .advance_target(primary, &mut h.state.poison);
        assert_eq!(h.state.other_nations, progress);
        let before = (h.state.wallet, h.state.key_items, h.state.other_nations);
        assert!(
            !send(&mut h, Command::EnterBattlefield),
            "KO cannot readmit"
        );
        assert_eq!(
            (h.state.wallet, h.state.key_items, h.state.other_nations),
            before
        );
    }
}

/// The area of `e`'s battle as the public recipe builds it: the way in and the
/// opponents its plan holds, on a floor at the entry and one at the battle.
/// The opponents the host calls up (`quest_spawns`) are not in it.
fn released_encounter(e: &ne::Encounter, stage: u8) -> Authority {
    use crate::area::{Actor, Binding, Definition, Role};
    let f = crate::battle_group::builtin()
        .unwrap()
        .current(e.formation)
        .unwrap();
    // The entry and the battle's floor, as the plans and LandSandBoat's spots
    // put them (Quicksand Caves' statue stands beside its battle).
    let (entry, battle) = match f.area {
        208 => (Vec3::new(-470.1, 0., 619.9), Vec3::new(-470., 0., 620.)),
        165 => (Vec3::new(2., 0., 18.), Vec3::new(-455., 167., -240.)),
        170 => (Vec3::new(-260., -4., -325.), Vec3::new(360., -47.4, -380.)),
        zone => panic!("{zone}"),
    };
    let actor = |id: u32, home: Vec3, role| Actor {
        id,
        source_row: id & 0xfff,
        name: format!("Fixture {id}"),
        home,
        radius: 0.3,
        height: 1.8,
        role,
    };
    let mut actors = vec![actor(e.entrance.id, entry, Role::Interactable)];
    for (i, id) in f.members.iter().enumerate() {
        if crate::quest_spawns::spawn(*id).is_none() {
            let home = Vec3::new(335. + 2. * i as f32, battle.y, -347.);
            actors.push(actor(*id, home, Role::Hostile));
        }
    }
    let spawn = entry + Vec3::Z * 2.;
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: f.scene,
                area_ordinal: f.area,
                entity_slot: 6720 + u32::from(f.area),
                entity_source: 91,
                area_source: 92,
            },
            actors,
            spawn,
        )
        .unwrap(),
    );
    let floors: Vec<Vec3> = if f.area == 208 {
        vec![battle]
    } else {
        vec![entry, battle]
    };
    let collision = CollisionWorld::new(floors.into_iter().flat_map(|base| {
        [
            [[-80., 0., -80.], [80., 0., 80.], [80., 0., -80.]],
            [[-80., 0., -80.], [-80., 0., 80.], [80., 0., 80.]],
        ]
        .map(|t| t.map(|p| (Vec3::from(p) + base).to_array()))
    }));
    let mut h = Authority::new_area(collision, spawn.xz(), f.scene, area).unwrap();
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        match e.nation {
            Nation::Bastok => crate::campaign::Campaign::Bastok,
            Nation::Windurst => crate::campaign::Campaign::Windurst,
        },
    )
    .unwrap();
    h.state.magic.clamp_to_cap(0);
    h.state.other_nations = encounter_progress(e, stage);
    nation_event_actions::refresh_pages(&mut h.state);
    h
}

/// The host's look for wanted monsters, once a second.
fn look(h: &mut Authority) {
    while !h.state.clock.ticks().is_multiple_of(60) {
        h.state.clock.tick();
    }
    h.state.conversation.close();
    h.settle_hunts();
}

/// Bastok 8-1's three Antica, 9-2's two duels and Windurst 9-2's Fenrir Prime:
/// no released area holds them, so the host calls them up while the mission's
/// next step fights them, and the whole battle carries the step out.
#[test]
fn nation_battles_opponents_come_up_for_their_step_and_its_victory_counts() {
    let mut walked = 0;
    for e in ne::ENCOUNTERS {
        let f = crate::battle_group::builtin()
            .unwrap()
            .current(e.formation)
            .unwrap();
        let called: Vec<u32> = f
            .members
            .iter()
            .copied()
            .filter(|id| crate::quest_spawns::spawn(*id).is_some())
            .collect();
        if called.is_empty() {
            // Windurst 6-1 and 6-2: the areas' plans hold them.
            assert!(matches!(e.formation, 16 | 17));
            continue;
        }
        walked += 1;
        let what = &f.key;
        let present = |h: &Authority| {
            called
                .iter()
                .filter(|id| h.state.quest_spawn_present(**id))
                .count()
        };
        // Not wanted yet: nobody is called.
        let mut early = released_encounter(&e, e.first_stage - 1);
        look(&mut early);
        assert_eq!(present(&early), 0, "{what}");
        for stage in e.first_stage..=e.last_stage {
            let mut h = released_encounter(&e, stage);
            let released = h.state.area.clone().unwrap();
            look(&mut h);
            assert_eq!(present(&h), called.len(), "{what} {stage}");
            // Unseen, and out of reach, until the battle is entered.
            for id in &f.members {
                assert!(!h.state.npc_visible(*id), "{what} {id:#010x}");
                assert!(!h.trusted_mission_defeat(*id));
            }
            // A save before it: they leave and come back.
            h.dismiss_quest_spawns().unwrap();
            assert_eq!(h.state.area.as_ref(), Some(&released));
            look(&mut h);
            assert!(send(&mut h, Command::Interact), "{what}");
            assert_eq!(h.state.battlefield_entry_blocker(), None, "{what}");
            assert!(enter(&mut h), "{what}");
            assert_eq!(
                h.state.battle_group.living(h.state.practice),
                f.members.len()
            );
            for id in &f.members {
                assert!(h.state.npc_visible(*id), "{what} {id:#010x}");
            }
            // No save and no ordinary departure in the middle of it, not
            // even with one of those called already down.
            assert!(h.dismiss_quest_spawns().is_err());
            let mut rounds = h.state.battle_group.rounds(h.state.practice);
            for round in rounds.iter_mut().flatten().skip(1) {
                round.finish(crate::practice::Outcome::Won);
                h.state.battle_group.update_enemy(*round);
            }
            assert!(h.dismiss_quest_spawns().is_err());
            h.state
                .practice
                .as_mut()
                .unwrap()
                .finish(crate::practice::Outcome::Won);
            assert!(nation_event_actions::finish_battlefield(&mut h.state));
            assert_eq!(
                h.state.other_nations.progress(e.nation).stage(),
                e.last_stage + 1,
                "{what}"
            );
            let primary = h.state.practice.as_mut().unwrap();
            h.state
                .battle_group
                .advance_target(primary, &mut h.state.poison);
            assert!(!h.state.battle_group.active());
            for id in &f.members {
                assert!(!h.state.npc_visible(*id), "{what} {id:#010x}");
            }
            h.dismiss_quest_spawns().unwrap();
            assert_eq!(h.state.area.as_ref(), Some(&released));
            look(&mut h);
            let again = nation_event_actions::battlefield(&h.state);
            assert!(again.is_none_or(|(next, _)| next != e.formation));
            assert_eq!(present(&h), 0, "{what}: done");
        }
    }
    assert_eq!(walked, 4);
}

/// A lost battle leaves the step as it was: the opponents are there again.
#[test]
fn nation_battles_called_opponents_return_after_a_loss_or_a_warp() {
    for e in ne::ENCOUNTERS.iter().filter(|e| e.formation >= 18) {
        for warped in [false, true] {
            let mut h = released_encounter(e, e.first_stage);
            look(&mut h);
            let progress = h.state.other_nations;
            assert!(send(&mut h, Command::Interact), "{}", e.formation);
            assert!(enter(&mut h), "{} {warped}", e.formation);
            if warped {
                // A Warp out of the middle of it: everyone called leaves, the
                // released opponents walk home, and the departure is a valid
                // checkpoint.
                h.abandon_quest_spawns().unwrap();
                assert!(h.state.quest_base.is_none());
                let left = h.settled_departure_checkpoint().unwrap();
                assert!(left.practice.is_none_or(|r| !r.active()));
            } else {
                // Lost: the next tick settles every round of the group.
                h.state
                    .practice
                    .as_mut()
                    .unwrap()
                    .finish(crate::practice::Outcome::Stopped);
                h.advance(1. / 60.).unwrap();
                h.dismiss_quest_spawns().unwrap();
            }
            let area = h.state.area.clone().unwrap();
            h.state
                .area_motion
                .validate(area.identity(), &h.state.area_combat, h.state.practice)
                .unwrap();
            assert!(!h.state.battle_group.active());
            assert_eq!(h.state.other_nations, progress);
            look(&mut h);
            let f = crate::battle_group::builtin()
                .unwrap()
                .current(e.formation)
                .unwrap();
            let missing = |h: &Authority| {
                let area = h.state.area.as_ref().unwrap();
                f.members.iter().any(|id| area.actor(*id).is_none())
            };
            if missing(&h) {
                panic!("{}: {:?}", f.key, h.summon_quest_spawns());
            }
        }
    }
}

/// Windurst 8-1: the Orc that carries the Curse Wand is Davoi's own notorious
/// Dirtyhanded Gochakzuk, who stands there by himself; his defeat is the step.
#[test]
fn vains_orc_is_davois_own_and_his_defeat_counts() {
    const ORC: u32 = 0x0109_51a9;
    let spawn = crate::field_spawns::spawn(ORC).unwrap();
    assert_eq!((spawn.zone, spawn.name.as_str()), (149, ne::DAVOI_ORC));
    assert_eq!(
        spawn.condition,
        crate::field_spawns::Condition::Notorious,
        "up by himself"
    );
    let drops = crate::field_drops::source(ORC).unwrap();
    assert_eq!(drops.template, "Dirtyhanded_Gochakzuk");
    let line = ne::line(Nation::Windurst, 8).unwrap();
    let step = (0..)
        .find(|i| {
            matches!(
                line.step(*i).unwrap().trigger,
                ne::Trigger::Defeat { zone: 149, .. }
            )
        })
        .unwrap();
    let stage = step as u8 - 1;
    let defeat = |name| ne::defeat(Nation::Windurst, 8, true, stage, 149, name);
    assert_eq!(defeat("Dirtyhanded Gochakzuk"), Some(step));
    assert_eq!(defeat("Purpleflash Brukdok"), None);
}

/// A Bastok character at `stage` of rank 2 (rank 1 done).
fn bastok_two(zone: u16, stage: u8) -> Authority {
    let mut h = host(zone);
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::Bastok,
    )
    .unwrap();
    h.state.magic.clamp_to_cap(0);
    h.state.other_nations = bastok(13);
    for _ in 0..=stage {
        h.state
            .other_nations
            .perform_step(Nation::Bastok)
            .expect("a step of rank 2");
    }
    assert_eq!(stage_of(&h), stage);
    h
}

fn stage_of(h: &Authority) -> u8 {
    h.state.other_nations.progress(Nation::Bastok).stage()
}

fn offer(h: &mut Authority, item: u16) {
    let mut slots = TradeOffer::default();
    slots[0] = (item, 1);
    h.state.trade_offer = Some(slots);
}

#[test]
fn the_faded_crystal_is_made_at_a_telepoint_and_cid_takes_it() {
    const FADED: u16 = 613;
    let mut h = bastok_two(108, 1);
    // Being in the Konschtat Highlands does nothing by itself.
    assert!(!nation_event_actions::arrive(&mut h.state));
    nation_event_actions::settle_parts(&mut h.state);
    assert_eq!(stage_of(&h), 1);
    // Anything else traded to the Telepoint is kept.
    let telepoint = ne::TELEPOINTS[0].id;
    assert!(h.state.fish_give(4362, 1));
    offer(&mut h, 4362);
    assert!(nation_event_actions::talk(&mut h.state, telepoint));
    assert_eq!((h.state.fish_held(4362), h.state.fish_held(FADED)), (1, 0));
    // One crystal of any element becomes the Faded Crystal.
    assert!(h.state.fish_give(4100, 2));
    offer(&mut h, 4100);
    assert!(nation_event_actions::talk(&mut h.state, telepoint));
    assert_eq!((h.state.fish_held(4100), h.state.fish_held(FADED)), (1, 1));
    assert_eq!(stage_of(&h), 2);
    // Cid takes it and speaks his own event.
    let carried = h.state.clone();
    let mut cid = host(237);
    let npcs = std::mem::take(&mut cid.state.npcs);
    let area = cid.state.area.clone();
    cid.state = carried;
    (cid.state.npcs, cid.state.area) = (npcs, area);
    cid.state.trade_offer = None;
    assert!(nation_event_actions::talk(&mut cid.state, ne::CID.id));
    assert_eq!(cid.state.fish_held(FADED), 0);
    assert_eq!(stage_of(&cid), 3);
    assert!(cid.state.battle.entries().iter().any(|r| matches!(
        r.kind,
        crate::battle::Kind::MissionCue { npc, advances: true, .. } if npc == ne::CID.id
    )));
}

#[test]
fn a_save_that_skipped_the_crystal_or_egg_goes_back_for_it() {
    // rc19 set the stage on arrival or a kill, without the item.
    for (stage, back) in [(2, 1), (6, 5)] {
        let mut h = bastok_two(237, stage);
        nation_event_actions::settle_parts(&mut h.state);
        assert_eq!(stage_of(&h), back);
    }
}

#[test]
fn any_lizard_egg_already_held_completes_the_geological_survey() {
    let mut h = bastok_two(237, 5);
    assert!(h.state.fish_give(4362, 1));
    // A wrong trade is not taken.
    assert!(h.state.fish_give(4100, 1));
    offer(&mut h, 4100);
    nation_event_actions::talk(&mut h.state, ne::ALOIS.id);
    assert_eq!((h.state.fish_held(4362), h.state.fish_held(4100)), (1, 1));
    offer(&mut h, 4362);
    assert!(nation_event_actions::talk(&mut h.state, ne::ALOIS.id));
    assert_eq!(h.state.fish_held(4362), 0);
    assert_eq!(stage_of(&h), 7);
}

#[test]
fn the_emissary_starts_with_either_consul() {
    // Windurst first, from Port Windurst.
    let mut h = bastok_two(240, 9);
    rank_point_actions::settle(&mut h.state);
    assert!(nation_event_actions::talk(&mut h.state, ne::MELEK.id));
    assert_eq!(stage_of(&h), 40);
    // The record keeps the fork's stage and walks to rank 3.
    let saved = crate::other_nations::State::decode(&h.state.other_nations.encode()).unwrap();
    assert_eq!(saved, h.state.other_nations);
    let mut s = saved;
    for _ in 0..10 {
        assert_eq!(s.perform_step(Nation::Bastok), Some(Performed::Advanced));
    }
    assert!(matches!(
        s.perform_step(Nation::Bastok),
        Some(Performed::Completed(_))
    ));
    assert_eq!(s.progress(Nation::Bastok).rank(), 2);
    // San d'Oria first still walks its own line.
    let mut h = bastok_two(231, 9);
    assert!(nation_event_actions::talk(&mut h.state, ne::HELAKU.id));
    assert_eq!(stage_of(&h), 10);
}

#[test]
fn rank_points_hold_an_unaccepted_mission_and_crystals_open_it() {
    use crate::rank_points as rp;
    // 2-1 waits; a new character comes with an empty bar.
    let mut h = bastok_two(237, 0);
    h.state.other_nations = bastok(13);
    h.state.conquest.set_rank(0, 3);
    assert!(nation_event_actions::talk(&mut h.state, ne::MALDUC.id));
    assert!(h.state.mission_pending.is_none(), "held back");
    let page = |h: &Authority| {
        let npc = h.state.npcs.iter().find(|n| n.id == ne::MALDUC.id);
        npc.unwrap().pages[0].clone()
    };
    assert!(page(&h).contains("672"), "{}", page(&h));
    // Three fire crystals are enough; the menu asks for no more.
    assert!(h.state.fish_give(4096, 9));
    let rows = h.state.donation_rows();
    assert_eq!(rows.len(), 2);
    rank_point_actions::choose(&mut h.state, rows[0].0);
    assert_eq!((h.state.rank_bar(), h.state.fish_held(4096)), (999, 6));
    assert!(nation_event_actions::talk(&mut h.state, ne::MALDUC.id));
    assert!(h.state.mission_pending.is_some());
    // A trade counts too; the overflow becomes conquest points.
    h.state.conquest.set_rank(rp::CAP - 100, 3);
    let points = h.state.conquest.points(1);
    offer(&mut h, 4096);
    assert!(rank_point_actions::trade(&mut h.state));
    assert_eq!(h.state.rank_bar(), rp::CAP);
    assert_eq!(h.state.conquest.points(1), points + 233);
    // A full bar takes none.
    offer(&mut h, 4096);
    assert!(rank_point_actions::trade(&mut h.state));
    assert_eq!(h.state.fish_held(4096), 5);
}

#[test]
fn an_older_save_gets_a_fair_bar_and_keeps_its_mission() {
    use crate::rank_points as rp;
    // Mid 2-2 (accepted): no bar yet, never asked for one.
    let mut h = bastok_two(237, 6);
    assert!(h.state.fish_give(4362, 1));
    assert_eq!(h.state.conquest.rank(), None);
    rank_point_actions::settle(&mut h.state);
    assert_eq!(h.state.rank_bar(), rp::fair_start(1, 4));
    // 2-3 opens too once 2-2 (under way at the upgrade) is done.
    assert!(rp::completed(h.state.rank_bar(), 1, 4) >= rp::need(5));
    h.state.conquest.set_rank(0, 4);
    assert!(nation_event_actions::talk(&mut h.state, ne::ALOIS.id));
    assert_eq!(stage_of(&h), 7);
    // Completing the rank empties the bar.
    h.state.conquest.set_rank(3_300, 5);
    h.state.other_nations = bastok(13 + 20);
    rank_point_actions::settle(&mut h.state);
    assert_eq!(h.state.conquest.rank(), Some((0, 6)));
}

/// Windurst 2-3 with Bastok first: Grohm's pickaxes, the real refinery and
/// Horlais Peak's battlefield.
#[test]
fn the_three_kingdoms_bastok_first_refines_sand_and_fights_at_horlais() {
    use crate::nation_mission::journey::{LID, LOWER_LEVER, SEAM, UPPER_LEVER};
    let windurst = |zone: u16, choices: &[usize]| {
        let mut h = host(zone);
        let mut s = crate::other_nations::State::default();
        s.adopt(Nation::Windurst).unwrap();
        while s.progress(Nation::Windurst).rank() < 1 {
            assert!(s.perform_step(Nation::Windurst).is_some());
        }
        for _ in 0..17 {
            assert!(s.perform_step(Nation::Windurst).is_some());
        }
        for step in choices {
            assert!(s.perform_choice(Nation::Windurst, *step).is_some());
        }
        h.state.other_nations = s;
        h
    };
    let stage = |h: &Authority| h.state.other_nations.progress(Nation::Windurst).stage();
    let mut h = windurst(237, &[40, 41]);
    assert!(nation_event_actions::talk(&mut h.state, ne::GROHM.id));
    assert_eq!((stage(&h), h.state.fish_held(605)), (42, 5));
    let mut h = windurst(143, &[40, 41, 42]);
    assert!(h.state.fish_give(605, 1));
    // Out of order the machine does nothing.
    nation_event_actions::talk(&mut h.state, LOWER_LEVER);
    assert_eq!(h.state.fish_held(599), 0);
    for id in [SEAM, LID, UPPER_LEVER, LOWER_LEVER] {
        assert!(nation_event_actions::talk(&mut h.state, id));
    }
    assert_eq!(
        (
            h.state.fish_held(605),
            h.state.fish_held(597),
            h.state.fish_held(599)
        ),
        (0, 0, 1)
    );
    assert_eq!(stage(&h), 43);
    // Only Horlais Peak's own fight counts, and only there.
    let to_fight = [40, 41, 42, 43, 44, 45, 46];
    let mut away = windurst(143, &to_fight);
    assert!(!nation_event_actions::fight_won(
        &mut away.state,
        ne::HORLAIS_KEY
    ));
    let mut h = windurst(139, &to_fight);
    assert!(!nation_event_actions::fight_won(&mut h.state, "another"));
    assert!(nation_event_actions::fight_won(
        &mut h.state,
        ne::HORLAIS_KEY
    ));
    assert_eq!(stage(&h), 47);
}

/// The battlefields shared with San d'Oria's missions are recognised in a
/// save by the served nation's step.
#[test]
fn a_shared_battlefield_belongs_to_the_step_that_enters_it() {
    let at = |stage| bastok_two(237, stage).state.other_nations;
    assert_eq!(ne::step_formation(at(15)), Some(3));
    assert_eq!(ne::step_formation(at(9)), None);
    assert_eq!(ne::step_formation(Default::default()), None);
}
