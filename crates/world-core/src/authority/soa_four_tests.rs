//! Seekers of Adoulin 3-6-4 to 4-3-1 through the authority: the Crawling
//! Cave's 33 read back, Port Storage's trade of the Manticore Hair, the
//! Alpine Trail up to Mount Kamihr and back (Knower of Untruths), and Woh
//! Gates' Darkened Crevice.
use super::*;
use crate::gate_passages as gp;
use crate::soa::{self, chapter_four as four, chapter_three_late as late};

/// An authority in `zone` on a flat floor round `c` (engine frame), a San
/// d'Oria warrior.
fn adoulin_host(zone: u16, c: Vec3, r: f32) -> Authority {
    use crate::area::{Binding, Definition};
    let floor = CollisionWorld::new([
        [
            [c.x - r, c.y, c.z - r],
            [c.x + r, c.y, c.z + r],
            [c.x + r, c.y, c.z - r],
        ],
        [
            [c.x - r, c.y, c.z - r],
            [c.x - r, c.y, c.z + r],
            [c.x + r, c.y, c.z + r],
        ],
    ]);
    let scene = crate::warp_network::scene(zone).unwrap();
    let base = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 86235 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            c,
        )
        .unwrap(),
    );
    let mut host = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
    host.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    host
}

fn send(h: &mut Authority, c: Command) -> bool {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}

fn answer(zone: u16, event: u16, option: i32) -> Command {
    Command::EventAnswer {
        zone,
        event,
        played: true,
        option,
        frames: 600,
    }
}

fn seeded(m: u8) -> soa::Record {
    soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(m)
        .unwrap()
}

fn logged(state: &State, line: &str) -> bool {
    state.battle.entries().iter().any(|e| e.kind.line() == line)
}

/// The Crawling Cave's 33 on 3-6-4 waits for its answer: another than 3
/// restores the record; 3 completes it (the Soul Siphon taken).
#[test]
fn the_crawling_cave_answer_completes_salvation() {
    let [x, y, z] = late::CRAWLING_SPOT;
    let mut host = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    state.soa = seeded(late::SALVATION);
    state.player.position = Vec3::new(x, -y, z);
    assert!(soa_actions::talk(state, late::CRAWLING_CAVE));
    assert_eq!(
        state.maw_event.map(|m| (m.0, m.1)),
        Some((late::KAMIHR_DRIFTS, four::SALVATION_EVENT))
    );
    assert!(state.warp_request.is_none());
    assert!(send(
        &mut host,
        answer(late::KAMIHR_DRIFTS, four::SALVATION_EVENT, 1)
    ));
    assert_eq!(host.state.soa.mission(), late::SALVATION);
    assert!(host
        .state
        .soa
        .mission_key_items()
        .contains(&late::SOUL_SIPHON_KEY));
    assert!(soa_actions::talk(host.state.as_mut(), late::CRAWLING_CAVE));
    assert!(send(
        &mut host,
        answer(late::KAMIHR_DRIFTS, four::SALVATION_EVENT, 3)
    ));
    assert_eq!(host.state.soa.mission(), four::GLIMMER_OF_PORTENT);
    assert!(!host
        .state
        .soa
        .mission_key_items()
        .contains(&late::SOUL_SIPHON_KEY));
    assert!(logged(
        &host.state,
        "Seekers of Adoulin: Salvation complete."
    ));
}

/// Kipligg's 155 completes 4-1; Port Storage's 156 asks for the hair and
/// takes four locks for 167 (fewer: its page); Kipligg's 157 completes
/// 4-1-3.
#[test]
fn port_storage_takes_the_manticore_hair() {
    use crate::inventory::Item;
    let [x, y, z] = four::PORT_STORAGE_SPOT;
    let mut host = adoulin_host(soa::WESTERN_ADOULIN, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    assert!(state.npcs.iter().any(|n| n.id == four::PORT_STORAGE));
    state.soa = seeded(four::INTO_THE_FIRE);
    state.player.position = Vec3::new(x, -y, z);
    assert!(soa_actions::talk(state, four::KIPLIGG));
    assert_eq!(
        state.maw_event.map(|m| (m.1, m.3)),
        Some((four::KIPLIGG_FIRE, Some(four::KIPLIGG_FIRE_PARAMS)))
    );
    assert_eq!(state.soa.mission(), four::MELVIEN_DE_MALECROIX);
    assert!(soa_actions::talk(state, four::PORT_STORAGE));
    assert_eq!(
        state.maw_event.map(|m| (m.1, m.3)),
        Some((
            four::PORT_STORAGE_MELVIEN,
            Some(four::PORT_STORAGE_MELVIEN_PARAMS)
        ))
    );
    assert_eq!(state.soa.mission(), four::COURIER_CATASTROPHE);
    // Three locks: the page, nothing taken.
    assert!(state.inventory.add(Item::ManticoreHair, 3));
    let serial = state.maw_event.unwrap().2;
    assert!(soa_actions::talk(state, four::PORT_STORAGE));
    assert_eq!(state.maw_event.unwrap().2, serial);
    let page = &state
        .npcs
        .iter()
        .find(|n| n.id == four::PORT_STORAGE)
        .unwrap()
        .pages[0];
    assert_eq!(page, four::text::PROCURING);
    assert_eq!(state.inventory.count(Item::ManticoreHair), 3);
    // Five: four taken for 167.
    assert!(state.inventory.add(Item::ManticoreHair, 2));
    assert!(soa_actions::talk(state, four::PORT_STORAGE));
    assert_eq!(
        state.maw_event.map(|m| m.1),
        Some(four::PORT_STORAGE_DELIVERY)
    );
    assert_eq!(state.inventory.count(Item::ManticoreHair), 1);
    assert_eq!(state.soa.mission(), four::DONE_AND_DELIVERED);
    assert!(soa_actions::talk(state, four::KIPLIGG));
    assert_eq!(state.maw_event.map(|m| m.1), Some(four::KIPLIGG_DELIVERED));
    assert_eq!(state.soa.mission(), four::MINISTERIAL_WHISPERS);
    assert!(logged(
        state,
        "Seekers of Adoulin: Courier Catastrophe complete."
    ));
}

/// The Alpine Trail's 44 on 4-2 waits for its answer: another than 1
/// restores the record and withdraws the passage; 1 keeps the way up to
/// Mount Kamihr, whose zone-in 1 leads back; back in Kamihr Drifts 4-2
/// completes with no event and earns Knower of Untruths.
#[test]
fn the_alpine_trail_carries_lighting_the_way() {
    let [x, y, z] = four::ALPINE_SPOT;
    let mut host = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    assert!(state.npcs.iter().any(|n| n.id == four::ALPINE_TRAIL));
    state.soa = seeded(four::LIGHTING_THE_WAY);
    state.player.position = Vec3::new(x, -y, z);
    assert!(soa_actions::talk(state, four::ALPINE_TRAIL));
    assert_eq!(state.maw_event.map(|m| m.1), Some(four::ALPINE_LIGHTING));
    assert!(state.warp_request.is_some());
    assert!(send(
        &mut host,
        answer(late::KAMIHR_DRIFTS, four::ALPINE_LIGHTING, 2)
    ));
    assert!(host.state.warp_request.is_none());
    assert_eq!(
        (host.state.soa.mission(), host.state.soa.status()),
        (four::LIGHTING_THE_WAY, 0)
    );
    assert!(soa_actions::talk(host.state.as_mut(), four::ALPINE_TRAIL));
    assert!(send(
        &mut host,
        answer(late::KAMIHR_DRIFTS, four::ALPINE_LIGHTING, 1)
    ));
    let state = host.state.as_mut();
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::SUMMIT_PASSAGE_INDEX)
    );
    assert_eq!(state.soa.status(), four::AWAY);
    let record = state.soa;
    let [sx, sy, sz] = gp::SUMMIT_ARRIVAL.0;
    let mut summit = adoulin_host(four::MOUNT_KAMIHR, Vec3::new(sx, -sy, sz), 5.);
    summit.state.as_mut().soa = record;
    assert!(summit.soa_arrival(Some(late::KAMIHR_DRIFTS)));
    let state = summit.state.as_mut();
    assert_eq!(
        state.maw_event.map(|m| (m.0, m.1)),
        Some((four::MOUNT_KAMIHR, four::SUMMIT_LIGHTING))
    );
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::SUMMIT_RETURN_INDEX)
    );
    assert_eq!(state.soa.status(), four::BACK);
    let record = state.soa;
    let [bx, by, bz] = gp::SUMMIT_BACK.0;
    let mut back = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(bx, -by, bz), 5.);
    back.state.as_mut().soa = record;
    assert!(back.soa_arrival(Some(four::MOUNT_KAMIHR)));
    let state = back.state.as_mut();
    assert!(state.maw_event.is_none());
    assert_eq!(state.soa.mission(), four::SAJJAKA);
    assert!(logged(
        state,
        "Seekers of Adoulin: Lighting the Way complete."
    ));
    let shown = crate::titles::shown(&state.titles, &titles_done(state));
    assert!(shown.has(902), "Knower of Untruths");
    // The summit with nothing to do leads straight back down.
    let mut stray = adoulin_host(four::MOUNT_KAMIHR, Vec3::new(sx, -sy, sz), 5.);
    stray.state.as_mut().soa = state.soa;
    assert!(stray.soa_arrival(Some(late::KAMIHR_DRIFTS)));
    assert!(stray.state.maw_event.is_none());
    assert_eq!(
        stray.state.warp_request.map(|r| r.key.index),
        Some(gp::SUMMIT_RETURN_INDEX)
    );
}

/// Woh Gates' zone-in 7 completes 4-2-3; its Darkened Crevice's 8
/// completes 4-2-4 (the Tuft of Golden Fur); 4-3 is current.
#[test]
fn woh_gates_carries_a_vow_of_truth_and_darrcuiln() {
    let [x, y, z] = four::CREVICE_SPOT;
    let mut host = adoulin_host(four::WOH_GATES, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    assert!(state.npcs.iter().any(|n| n.id == four::DARKENED_CREVICE));
    state.soa = seeded(four::A_VOW_OF_TRUTH);
    state.player.position = Vec3::new(x, -y, z);
    assert!(!soa_actions::talk(state, four::DARKENED_CREVICE));
    assert!(host.soa_arrival(Some(late::KAMIHR_DRIFTS)));
    let state = host.state.as_mut();
    assert_eq!(state.maw_event.map(|m| m.1), Some(four::WOH_VOW));
    assert_eq!(state.soa.mission(), four::DARRCUILN);
    assert!(soa_actions::talk(state, four::DARKENED_CREVICE));
    assert_eq!(state.maw_event.map(|m| m.1), Some(four::CREVICE_DARRCUILN));
    assert_eq!(state.soa.mission(), four::THE_GATES);
    assert!(state
        .soa
        .mission_key_items()
        .contains(&four::TUFT_OF_GOLDEN_FUR));
}

/// 4-3 and 4-3-1: the Darkened Crevice leads into Cirdas Caverns [U], where
/// Balamor's Adumbration stands and nobody is carried back out before its
/// fall; the fall leads to Woh Gates, whose zone-in 9 completes 4-3, and the
/// Alpine Trail leads on to Mount Kamihr.
#[test]
fn the_gates_is_fought_in_cirdas_caverns_u_and_morimar_follows() {
    let [x, y, z] = four::CREVICE_SPOT;
    let point = |name| crate::level99_areas::scene_point(name).unwrap();
    let mut host = adoulin_host(four::WOH_GATES, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    state.soa = seeded(four::THE_GATES);
    state.player.position = Vec3::new(x, -y, z);
    assert!(soa_actions::talk(state, four::DARKENED_CREVICE));
    assert!(state.maw_event.is_none());
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(point(four::GATES_IN))
    );
    let inside = state.soa;
    assert!(inside.gates_battle_wanted());

    let spot = crate::level99_areas::scene_spot(point(four::GATES_IN)).unwrap();
    assert_eq!(spot.zone, gp::CIRDAS_CAVERNS_U);
    let foe = crate::quest_spawns::spawn(four::ADUMBRATION).unwrap();
    // The character arrives at the way in, away from the foe.
    let way_in = Vec3::new(spot.position.x, foe.at.y, spot.position.z);
    let mut cave = adoulin_host(gp::CIRDAS_CAVERNS_U, way_in, 40.);
    cave.state.as_mut().soa = inside;
    cave.crystal_war_arrival(Some(four::WOH_GATES));
    cave.resume_instance_battle();
    assert!(cave.state.warp_request.is_none(), "not carried back out");
    assert!(cave.state.instance_battle.is_none());
    while !cave.state.clock.ticks().is_multiple_of(60) {
        cave.state.as_mut().clock.tick();
    }
    cave.settle_hunts();
    assert!(cave.state.quest_spawn_present(four::ADUMBRATION));
    let state = cave.state.as_mut();
    soa_actions::gates_defeated(state, four::ADUMBRATION + 1);
    assert!(state.warp_request.is_none());
    soa_actions::gates_defeated(state, four::ADUMBRATION);
    assert_eq!(state.soa.status(), four::GATES_WON);
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(point(four::GATES_OUT))
    );
    let won = state.soa;

    let mut woh = adoulin_host(four::WOH_GATES, Vec3::new(x, -y, z), 10.);
    woh.state.as_mut().soa = won;
    assert!(woh.soa_arrival(Some(gp::CIRDAS_CAVERNS_U)));
    assert_eq!(woh.state.maw_event.map(|m| m.1), Some(four::WOH_GATES_WON));
    assert_eq!(woh.state.soa.mission(), four::MORIMAR);

    let [x, y, z] = four::ALPINE_SPOT;
    let mut drifts = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(x, -y, z), 10.);
    let state = drifts.state.as_mut();
    state.soa = woh.state.soa;
    state.player.position = Vec3::new(x, -y, z);
    assert!(soa_actions::talk(state, four::ALPINE_TRAIL));
    assert_eq!(state.maw_event.map(|m| m.1), Some(four::ALPINE_MORIMAR));
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::SUMMIT_PASSAGE_INDEX)
    );
}
