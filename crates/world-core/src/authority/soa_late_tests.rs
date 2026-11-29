//! re907: Seekers of Adoulin 3-4-0 to 3-5-3 through the authority: Masad's
//! dice game read back (the answer settles the missions, a won match plays
//! 153 and earns Boomy and Busty), Signs of a Struggle in Ceizak
//! Battlegrounds, and Eastern Adoulin's trigger areas 1 and 3.
use super::*;
use crate::soa::{self, chapter_three as c3, chapter_three_late as late};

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

fn answer(option: i32, played: bool) -> Command {
    Command::EventAnswer {
        zone: soa::WESTERN_ADOULIN,
        event: late::MASAD_GAME,
        played,
        option,
        frames: 6000,
    }
}

/// Masad's 134 on 3-4-0 (first parameter 0) waits for its answer: an
/// event that cannot play changes nothing; a lost match (2) completes 3-4-0
/// with To the Victor's `Status` 2 and the next match's first parameter
/// 2; a won match (0) completes 3-4-1, plays 153 and earns Boomy and Busty.
#[test]
fn masads_dice_game_is_settled_by_its_answer() {
    let mut host = adoulin_host(soa::WESTERN_ADOULIN, Vec3::new(-28., 0.65, -92.), 10.);
    let state = host.state.as_mut();
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(c3::THE_MAN_IN_BLACK)
        .unwrap();
    assert!(soa_actions::talk(state, soa::MASAD));
    let (zone, event, _, params) = state.maw_event.unwrap();
    assert_eq!(
        (zone, event, params),
        (
            soa::WESTERN_ADOULIN,
            late::MASAD_GAME,
            Some([0, 0, 0, 0, 0, 0, 0, 0])
        )
    );
    assert_eq!(state.soa.mission(), c3::THE_MAN_IN_BLACK);
    assert!(send(&mut host, answer(0, false)));
    assert_eq!(host.state.soa.mission(), c3::THE_MAN_IN_BLACK);
    // Lost.
    assert!(soa_actions::talk(host.state.as_mut(), soa::MASAD));
    assert!(send(&mut host, answer(2, true)));
    assert_eq!(
        (host.state.soa.mission(), host.state.soa.status()),
        (late::TO_THE_VICTOR, 2)
    );
    assert!(host
        .state()
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Seekers of Adoulin: The Man in Black complete."));
    // Again: its first parameter the Status; won.
    assert!(soa_actions::talk(host.state.as_mut(), soa::MASAD));
    let (_, _, serial, params) = host.state.maw_event.unwrap();
    assert_eq!(params.unwrap()[0], 2);
    assert!(send(&mut host, answer(0, true)));
    assert_eq!(host.state.soa.mission(), late::AN_EXTRAORDINARY_GENTLEMAN);
    let (zone, event, next, _) = host.state.maw_event.unwrap();
    assert_eq!((zone, event), (soa::WESTERN_ADOULIN, late::TEODOR_WON));
    assert!(next > serial);
    let shown = crate::titles::shown(&host.state.titles, &titles_done(&host.state));
    assert!(shown.has(897), "Boomy and Busty");
    assert!(host
        .state()
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Seekers of Adoulin: To the Victor complete."));
    // Masad has nothing more; Levil's 135 (256) completes 3-4-2.
    let state = host.state.as_mut();
    assert!(!soa_actions::talk(state, soa::MASAD));
    assert!(soa_actions::talk(state, soa::LEVIL));
    let (_, event, _, params) = state.maw_event.unwrap();
    assert_eq!((event, params.unwrap()[0]), (late::LEVIL_GENTLEMAN, 256));
    assert_eq!(state.soa.mission(), late::THE_ORDERS_TREASURES);
}

/// Signs of a Struggle answers in Ceizak Battlegrounds on 3-5-0 (21, the
/// Pristine Hair Ribbon) and keeps its own page otherwise.
#[test]
fn signs_of_a_struggle_completes_beauty_and_the_beast() {
    let [x, y, z] = late::SIGNS_SPOT;
    let mut host = adoulin_host(soa::CEIZAK_BATTLEGROUNDS, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    let signs = late::SIGNS_OF_A_STRUGGLE;
    assert!(state.npcs.iter().any(|n| n.id == signs));
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(late::AUGUSTS_HEIRLOOM)
        .unwrap();
    assert!(!soa_actions::talk(state, signs));
    state.soa = state
        .soa
        .mission_step_seed(late::BEAUTY_AND_THE_BEAST)
        .unwrap();
    assert!(soa_actions::talk(state, signs));
    let (zone, event, _, _) = state.maw_event.unwrap();
    assert_eq!(
        (zone, event),
        (soa::CEIZAK_BATTLEGROUNDS, late::SIGNS_STRUGGLE)
    );
    assert_eq!(state.soa.mission(), late::WILDCAT_WITH_A_GOLD_PELT);
    assert!(state
        .soa
        .mission_key_items()
        .contains(&late::PRISTINE_HAIR_RIBBON));
    assert!(state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Obtained key item: Pristine Hair Ribbon."));
}

/// Eastern Adoulin's trigger area 1 plays 1515 on 3-5-1 and trigger area
/// 3 (round Wegellion) 1517 on 3-5-3 (the Tintinnabulum); outside the cube
/// nothing plays.
#[test]
fn eastern_adoulins_trigger_areas_play_1515_and_1517() {
    let (gate, _) = soa::HEIRLOOM_AREA;
    let mut host = adoulin_host(
        soa::EASTERN_ADOULIN,
        Vec3::new(gate[0], gate[1], gate[2]),
        8.,
    );
    let state = host.state.as_mut();
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(late::WILDCAT_WITH_A_GOLD_PELT)
        .unwrap();
    state.player.position = Vec3::new(gate[0], gate[1], gate[2]);
    soa_actions::area_tick(state);
    assert_eq!(state.maw_event.map(|m| m.1), Some(late::WILDCAT_EVENT));
    assert_eq!(state.soa.mission(), late::IN_SEARCH_OF_ARCIELA);
    let (c, half) = late::LEADS_AREA;
    let mut host = adoulin_host(soa::EASTERN_ADOULIN, Vec3::new(c[0], c[1], c[2]), 8.);
    let state = host.state.as_mut();
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(late::LOOKING_FOR_LEADS)
        .unwrap();
    state.player.position = Vec3::new(c[0] + half + 0.5, c[1], c[2]);
    soa_actions::area_tick(state);
    assert!(state.maw_event.is_none());
    state.player.position = Vec3::new(c[0] + half - 0.5, c[1], c[2]);
    soa_actions::area_tick(state);
    assert_eq!(state.maw_event.map(|m| m.1), Some(late::LEADS_EVENT));
    assert_eq!(state.soa.mission(), late::DRIFTING_NORTHWEST);
    assert!(state.soa.mission_key_items().contains(&late::TINTINNABULUM));
    // 3-6-0 stops: nothing in Adoulin moves it on.
    soa_actions::area_tick(state);
    assert_eq!(state.soa.mission(), late::DRIFTING_NORTHWEST);
}

/// Masad placed as Western Adoulin's resident answers an ordinary
/// interact on 3-4-0 with the dice game.
#[test]
fn masad_answers_an_ordinary_interact() {
    let masad = Vec3::new(-28.182, 0.65, -91.991);
    let mut host = adoulin_host(soa::WESTERN_ADOULIN, masad, 10.);
    let state = host.state.as_mut();
    assert!(
        state.npcs.iter().any(|n| n.id == soa::MASAD),
        "{:?}",
        state
            .npcs
            .iter()
            .map(|n| n.name.clone())
            .collect::<Vec<_>>()
    );
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(c3::THE_MAN_IN_BLACK)
        .unwrap();
    state.player.position = masad + Vec3::new(0., 0., -2.6);
    // re907: he answers without a clear line (his gaming table).
    assert!(crate::interaction::set_in_wall(soa::MASAD));
    assert!(state.npc_visible(soa::MASAD));
    assert!(send(&mut host, Command::Interact));
    assert_eq!(
        host.state.maw_event.map(|m| (m.0, m.1)),
        Some((soa::WESTERN_ADOULIN, late::MASAD_GAME))
    );
}

/// re911: arriving in Kamihr Drifts on 3-6-0 plays its zone-in 29 (the
/// Tintinnabulum taken); Crawling Cave's 30 on 3-6-1 leaves a passage to
/// Ceizak Battlegrounds, whose zone-in 27 leaves one back; the zone-in 31
/// then completes 3-6-1 (the Aureate Ball of Fur).
#[test]
fn kamihr_drifts_zone_ins_and_the_crawling_cave_carry_3_6_1() {
    use crate::gate_passages as gp;
    let [x, y, z] = late::CRAWLING_SPOT;
    let mut host = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    assert!(state.npcs.iter().any(|n| n.id == late::CRAWLING_CAVE));
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(late::DRIFTING_NORTHWEST)
        .unwrap();
    assert!(host.soa_arrival(Some(273)));
    let state = host.state.as_mut();
    assert_eq!(
        state.maw_event.map(|m| (m.0, m.1)),
        Some((late::KAMIHR_DRIFTS, late::KAMIHR_ARRIVAL))
    );
    assert_eq!(state.soa.mission(), late::KUMHAU_THE_FLASHFROST_NAAKUAL);
    assert!(!state.soa.mission_key_items().contains(&late::TINTINNABULUM));
    assert!(state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Seekers of Adoulin: Drifting Northwest complete."));
    // Crawling Cave: 30 and the passage out.
    state.player.position = Vec3::new(x, -y, z);
    assert!(soa_actions::talk(state, late::CRAWLING_CAVE));
    assert_eq!(
        state.maw_event.map(|m| m.1),
        Some(late::CRAWLING_CAVE_EVENT)
    );
    let r = state.warp_request.unwrap();
    assert_eq!(
        (r.key.network, r.key.index),
        (
            crate::warp_network::Network::Waypoint,
            gp::KUMHAU_PASSAGE_INDEX
        )
    );
    assert_eq!(
        crate::warp_network::destination(r.key)
            .unwrap()
            .arrival
            .zone,
        soa::CEIZAK_BATTLEGROUNDS
    );
    assert_eq!(state.soa.status(), late::AWAY);
    // Ceizak Battlegrounds' 27, and the passage back.
    let record = state.soa;
    let mut ceizak = adoulin_host(soa::CEIZAK_BATTLEGROUNDS, Vec3::new(429.9, -0.4, 176.8), 5.);
    ceizak.state.as_mut().soa = record;
    assert!(ceizak.soa_arrival(Some(late::KAMIHR_DRIFTS)));
    let state = ceizak.state.as_mut();
    assert_eq!(state.maw_event.map(|m| m.1), Some(late::CEIZAK_KUMHAU));
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::KUMHAU_RETURN_INDEX)
    );
    assert_eq!(state.soa.status(), late::BACK);
    let record = state.soa;
    let mut back = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(-344., -40.7, -381.1), 5.);
    back.state.as_mut().soa = record;
    assert!(back.soa_arrival(Some(soa::CEIZAK_BATTLEGROUNDS)));
    let state = back.state.as_mut();
    assert_eq!(state.maw_event.map(|m| m.1), Some(late::KUMHAU_RETURN));
    assert_eq!(state.soa.mission(), late::SOUL_SIPHON);
    assert!(state
        .soa
        .mission_key_items()
        .contains(&late::AUREATE_BALL_OF_FUR));
}

/// re911: Hollowed Pathway's 32 on 3-6-2 waits for its answer: another
/// than 0 restores the record and withdraws the passage; 0 keeps the way
/// to Cirdas Caverns, whose zone-in 29 leads back; back in Kamihr Drifts
/// 3-6-2 completes with no event (3-6-3 current).
#[test]
fn the_hollowed_pathway_answer_carries_3_6_2() {
    use crate::gate_passages as gp;
    let [x, y, z] = late::HOLLOWED_SPOT;
    let mut host = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(late::SOUL_SIPHON)
        .unwrap();
    state.player.position = Vec3::new(x, -y, z);
    let pathway = |option: i32| Command::EventAnswer {
        zone: late::KAMIHR_DRIFTS,
        event: late::HOLLOWED_EVENT,
        played: true,
        option,
        frames: 600,
    };
    assert!(soa_actions::talk(state, late::HOLLOWED_PATHWAY));
    assert!(state.warp_request.is_some());
    assert!(send(&mut host, pathway(1)));
    assert!(host.state.warp_request.is_none());
    assert_eq!(
        (host.state.soa.mission(), host.state.soa.status()),
        (late::SOUL_SIPHON, 0)
    );
    let state = host.state.as_mut();
    assert!(soa_actions::talk(state, late::HOLLOWED_PATHWAY));
    assert!(send(&mut host, pathway(0)));
    let state = host.state.as_mut();
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::SIPHON_PASSAGE_INDEX)
    );
    assert_eq!(state.soa.status(), late::AWAY);
    let record = state.soa;
    let mut cirdas = adoulin_host(soa::CIRDAS_CAVERNS, Vec3::new(495.3, -29.9, 379.6), 5.);
    cirdas.state.as_mut().soa = record;
    assert!(cirdas.soa_arrival(Some(late::KAMIHR_DRIFTS)));
    let state = cirdas.state.as_mut();
    assert_eq!(state.maw_event.map(|m| m.1), Some(late::CIRDAS_SIPHON));
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::SIPHON_RETURN_INDEX)
    );
    let record = state.soa;
    let mut back = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(-210.2, -40.2, -447.3), 5.);
    back.state.as_mut().soa = record;
    assert!(back.soa_arrival(Some(soa::CIRDAS_CAVERNS)));
    let state = back.state.as_mut();
    assert!(state.maw_event.is_none());
    assert_eq!(state.soa.mission(), late::STONEWALLED);
    assert!(state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Seekers of Adoulin: Soul Siphon complete."));
}

/// 3-6-3 through the authority: the Hollowed Pathway carries the character
/// into Cirdas Caverns [U] (no event), whose battle opens on the arrival;
/// all five defeated, 1000 plays and the way leads to Cirdas Caverns, whose
/// zone-in 30 completes it and leads back to Kamihr Drifts. Without the
/// battle wanted the instance carries the character back out.
#[test]
fn the_stonewalled_battle_in_cirdas_caverns_u_completes_3_6_3() {
    use crate::gate_passages as gp;
    use crate::instance_battles::Kind;
    let [x, y, z] = late::HOLLOWED_SPOT;
    let mut host = adoulin_host(late::KAMIHR_DRIFTS, Vec3::new(x, -y, z), 10.);
    let state = host.state.as_mut();
    state.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(late::STONEWALLED)
        .unwrap();
    state.player.position = Vec3::new(x, -y, z);
    assert!(soa_actions::talk(state, late::HOLLOWED_PATHWAY));
    assert!(state.maw_event.is_none());
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::STONEWALL_ENTRY_INDEX)
    );
    let record = state.soa;
    let [ex, ey, ez] = gp::CIRDAS_U_ENTRY;
    let instance = |record| {
        let mut a = adoulin_host(late::CIRDAS_CAVERNS_U, Vec3::new(ex, -ey, ez), 40.);
        a.state.as_mut().soa = record;
        a
    };
    let mut cave = instance(record);
    assert!(cave.crystal_war_arrival(Some(late::KAMIHR_DRIFTS)));
    assert_eq!(cave.state.instance_battle.unwrap().kind, Kind::Stonewalled);
    let ids: Vec<u32> = Kind::Stonewalled.spawns().map(|s| s.id).collect();
    assert_eq!(ids.len(), 5);
    assert_eq!(ids[0], late::PRIMOGENIAL_MAROLITH);
    assert_eq!(Kind::Stonewalled.spawns().filter(|s| !s.troop).count(), 1);
    for id in &ids {
        assert!(cave.state.quest_spawn_present(*id));
    }
    for id in &ids[..4] {
        assert!(super::crystal_war_actions::defeat(&mut cave.state, *id));
    }
    assert_eq!(cave.state.soa.status(), 0);
    assert!(cave.state.warp_request.is_none());
    assert!(super::crystal_war_actions::defeat(&mut cave.state, ids[4]));
    assert_eq!(cave.state.soa.status(), late::STONEWALL_WON);
    assert_eq!(
        cave.state.maw_event.map(|m| (m.0, m.1)),
        Some((late::CIRDAS_CAVERNS_U, late::STONEWALL_COMPLETE))
    );
    assert_eq!(
        cave.state.warp_request.map(|r| r.key.index),
        Some(gp::STONEWALL_WON_INDEX)
    );
    let won = cave.state.soa;
    // Cirdas Caverns' zone-in 30 completes it and leads back.
    let [rx, ry, rz] = gp::STONEWALL_RETURN.0;
    let mut cirdas = adoulin_host(soa::CIRDAS_CAVERNS, Vec3::new(rx, -ry, rz), 5.);
    cirdas.state.as_mut().soa = won;
    assert!(cirdas.soa_arrival(Some(late::CIRDAS_CAVERNS_U)));
    let state = cirdas.state.as_mut();
    assert_eq!(
        state.maw_event.map(|m| (m.1, m.3)),
        Some((late::STONEWALL_RETURN, Some(late::STONEWALL_RETURN_PARAMS)))
    );
    assert_eq!(
        state.warp_request.map(|r| r.key.index),
        Some(gp::SIPHON_RETURN_INDEX)
    );
    assert_eq!(state.soa.mission(), late::SALVATION);
    assert!(state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Seekers of Adoulin: Stonewalled complete."));
    // The instance without its battle wanted carries the character out.
    let mut idle = instance(won);
    assert!(!idle.crystal_war_arrival(Some(late::KAMIHR_DRIFTS)));
    assert!(idle.state.instance_battle.is_none());
    assert_eq!(
        idle.state.warp_request.map(|r| r.key.index),
        Some(gp::STONEWALL_LOST_INDEX)
    );
    // The time limit: back to the Hollowed Pathway, which leads in again.
    let mut late_battle = instance(record);
    assert!(late_battle.crystal_war_arrival(Some(late::KAMIHR_DRIFTS)));
    for _ in 0..crate::instance_battles::LIMIT {
        super::instance_actions::tick(&mut late_battle.state);
    }
    assert!(late_battle.state.instance_battle.unwrap().lost());
    assert_eq!(
        late_battle.state.warp_request.map(|r| r.key.index),
        Some(gp::STONEWALL_LOST_INDEX)
    );
    assert!(late_battle.state.soa.stonewall_battle_wanted());
}
