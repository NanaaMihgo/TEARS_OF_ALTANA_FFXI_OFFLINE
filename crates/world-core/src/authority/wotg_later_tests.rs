//! re870: WotG missions 21-30 through the authority (`wotg_actions`,
//! `event_answer_actions`, `instance_actions`).
use super::*;
use crate::instance_battles::Kind;
use crate::wotg as w;

/// An authority in `zone` on a flat floor (half size `r`) around `at`, with
/// the Pure White Feather and a San d'Oria campaign character.
fn area(zone: u16, slot: u32, at: Vec3, r: f32) -> Authority {
    use crate::area::{Binding, Definition};
    let floor = CollisionWorld::new([
        [
            [at.x - r, at.y, at.z - r],
            [at.x + r, at.y, at.z + r],
            [at.x + r, at.y, at.z - r],
        ],
        [
            [at.x - r, at.y, at.z - r],
            [at.x - r, at.y, at.z + r],
            [at.x + r, at.y, at.z + r],
        ],
    ]);
    let scene = crate::warp_network::scene(zone).unwrap();
    let base = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: zone,
                entity_slot: slot,
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            at,
        )
        .unwrap(),
    );
    let mut a = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
    a.state
        .key_items
        .grant(crate::key_items::KeyItem::PureWhiteFeather);
    a.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    a
}

fn answer(a: &mut Authority, zone: u16, event: u16, played: bool, option: i32) -> bool {
    a.receive(
        &Request {
            sequence: a.next_sequence(),
            command: Command::EventAnswer {
                zone,
                event,
                played,
                option,
                frames: 600,
            },
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}

fn logged(a: &Authority, kind: crate::battle::Kind) -> bool {
    a.state.battle.entries().iter().any(|e| e.kind == kind)
}

/// re870: mission 21 in Southern San d'Oria [S]: the knights sign, a quiz
/// signs only when its answer passes, and Raustigne's 148 answered 1 gives
/// the reward and completes the mission.
#[test]
fn the_knights_sign_the_petition_and_raustigne_completes_proof_of_valor() {
    let z = w::SOUTHERN_SAN_DORIA_S;
    let mut a = area(z, 6800, Vec3::ZERO, 300.);
    let talk = super::wotg_actions::talk;
    let state = a.state.as_mut();
    // Off the mission the knights have nothing.
    assert!(!talk(state, w::AISSAVILLE));
    state.wotg = w::Progress::wings_seed(w::PROOF_OF_VALOR, 0).unwrap();
    assert!(talk(state, w::RAUSTIGNE));
    assert!(state.maw_event.is_none());
    for (actor, event, _) in w::SIGNERS {
        assert!(talk(state, actor));
        assert_eq!(state.maw_event.map(|m| (m.0, m.1)), Some((z, event)));
    }
    assert_eq!(state.wotg.signatures(), 10);
    // A quiz answered wrongly (the owned event leaves 0): nothing.
    assert!(talk(state, w::FAROUEL));
    assert!(answer(&mut a, z, 125, true, 0));
    assert_eq!(a.state.wotg.signatures(), 10);
    // Passed (1): its six.
    assert!(talk(a.state.as_mut(), w::FAROUEL));
    assert!(answer(&mut a, z, 125, true, 1));
    assert_eq!(a.state.wotg.signatures(), 16);
    assert!(logged(&a, crate::battle::Kind::WingsSignatures(16)));
    // Coucheutand takes a Gold Orcmask from the bag: fifteen.
    let state = a.state.as_mut();
    assert!(state.inventory.add(crate::inventory::Item::GoldOrcmask, 1));
    assert!(talk(state, w::COUCHEUTAND));
    assert_eq!(state.maw_event.map(|m| m.1), Some(136));
    assert_eq!(
        state.inventory.count(crate::inventory::Item::GoldOrcmask),
        0
    );
    assert_eq!(state.wotg.signatures(), 31);
    // Thirty-one: Raustigne's 148, declined, then answered 1: the Oxblood
    // Orb (30 or more) and mission 22 current.
    state.wotg.zoned();
    assert!(talk(state, w::RAUSTIGNE));
    assert_eq!(state.maw_event.map(|m| m.1), Some(w::PETITION_EVENT));
    assert!(answer(&mut a, z, w::PETITION_EVENT, true, 0));
    assert_eq!(a.state.wotg.mission(&a.state.key_items), w::PROOF_OF_VALOR);
    let state = a.state.as_mut();
    state.wotg.zoned();
    assert!(talk(state, w::RAUSTIGNE));
    assert!(answer(&mut a, z, w::PETITION_EVENT, true, 1));
    assert_eq!(
        a.state.inventory.count(crate::inventory::Item::OxbloodOrb),
        1
    );
    assert_eq!(
        a.state.wotg.mission(&a.state.key_items),
        w::A_SANGUINARY_PRELUDE
    );
    assert!(logged(
        &a,
        crate::battle::Kind::WingsMission(w::PROOF_OF_VALOR)
    ));
    assert!(crate::inventory::Item::OxbloodOrb.kept_beside());
}

/// re870: mission 23's Everbloom Hollow battle opens on the arrival with
/// the Aroma Bug (spent), its three Orcish Veterans defeated win it and the
/// way back into Beaucedine Glacier [S] follows.
#[test]
fn the_dancers_battle_spends_the_aroma_bug_and_leads_back_to_beaucedine() {
    let mut a = area(86, 6772, Vec3::new(0., -0.7, 25.), 60.);
    let mut p = w::Progress::wings_seed(w::DUNGEONS_AND_DANCERS, 0).unwrap();
    a.state.wotg = p;
    // Status 0 (before the eighth pawprint): no battle.
    assert!(!a.crystal_war_arrival(Some(84)));
    let keys = a.state.key_items;
    p.pawprints_on(&keys, 8, w::Halphas::default(), 1).unwrap();
    a.state.wotg = p;
    assert!(a.crystal_war_arrival(Some(84)));
    assert_eq!(a.state.instance_battle.unwrap().kind, Kind::Dancers);
    assert!(!a
        .state
        .wotg
        .mission_key_items(&keys)
        .contains(&w::AROMA_BUG));
    let ids: Vec<u32> = Kind::Dancers.spawns().map(|s| s.id).collect();
    assert_eq!(ids, [0x0105_6049, 0x0105_604a, 0x0105_604b]);
    for id in &ids {
        assert!(a.state.quest_spawn_present(*id));
    }
    for id in ids {
        assert!(super::crystal_war_actions::defeat(&mut a.state, id));
    }
    assert_eq!(a.state.wotg.status(), 2);
    let back = a.state.warp_request.unwrap();
    assert_eq!(back.key.index, crate::gate_passages::DANCERS_RETURN_INDEX);
    let p = crate::gate_passages::by_index(back.key.index).unwrap();
    assert_eq!(p.arrival.zone, w::BEAUCEDINE_GLACIER_S);
}

/// re870: mission 24's Ruhotz Silvermines battle (before Light in the
/// Darkness's own) with the Umbra Bug; and a lost battle's bug comes back
/// from the first pawprint the next day.
#[test]
fn the_distorter_battle_spends_the_umbra_bug_and_a_lost_one_waits_a_day() {
    let mut a = area(93, 6779, Vec3::new(-30., -0.6, 42.), 60.);
    a.state.wotg = w::Progress::wings_seed(w::DISTORTER_OF_TIME, 0).unwrap();
    assert!(a.crystal_war_arrival(Some(90)));
    assert_eq!(a.state.instance_battle.unwrap().kind, Kind::Distorter);
    assert_eq!(Kind::Distorter.spawns().count(), 3);
    // Lost: the bug is spent until the next day.
    a.state.health.hp = 0;
    super::instance_actions::tick(&mut a.state);
    assert!(a.state.instance_battle.unwrap().lost());
    let keys = a.state.key_items;
    let today = crate::crystal_war::vanadiel_day(a.state.clock);
    let mut p = a.state.wotg;
    assert!(p
        .pawprints_on(&keys, 1, w::Halphas::default(), today)
        .is_none());
    let s = p
        .pawprints_on(&keys, 1, w::Halphas::default(), today + 1)
        .unwrap();
    assert_eq!(s.event, w::UMBRA_AGAIN);
    assert!(p.bug_battle_wanted(&keys, w::DISTORTER_OF_TIME));
}

/// WotG mission 26 current with Bonds That Never Die complete.
fn heroes_ready(a: &mut Authority) {
    let mut p = w::Progress::wings_seed(w::FATE_IN_HAZE, 0).unwrap();
    let log = p
        .quests()
        .valor_seed(crate::crystal_war::BONDS_THAT_NEVER_DIE, 9)
        .unwrap();
    *p.quests_mut() = log;
    a.state.wotg = p;
}

/// re870: Songbirds in a Snowstorm's Compressed Snow calls the Orcish
/// Bloodletter into Beaucedine Glacier [S]; his defeat is `Prog` 7.
#[test]
fn the_compressed_snow_calls_the_orcish_bloodletter() {
    use crate::crystal_war as cw;
    let at = Vec3::new(46., 0.5, -368.);
    let mut a = area(w::BEAUCEDINE_GLACIER_S, 6836, at, 30.);
    heroes_ready(&mut a);
    let snow = 0x0108_8347;
    assert!(a.state.npcs.iter().any(|n| n.id == snow));
    let state = a.state.as_mut();
    let talk = super::crystal_war_actions::talk;
    // Off the quest: the snow has nothing.
    assert!(!talk(state, snow));
    // The steps before the snow (the log's own tests walk them).
    let held = cw::Held {
        mission_twenty_five_done: true,
        goliath_worm: true,
        flint_stone: true,
        ..cw::Held::default()
    };
    let mut l = state.wotg.quests();
    for actor in [cw::Actor::Rholont, cw::Actor::Daigraffeaux] {
        cw::talk_with(actor, &mut l, held).unwrap();
    }
    cw::arrive(&mut l, Some(80), w::BEAUCEDINE_GLACIER_S).unwrap();
    for actor in [
        cw::Actor::ColossalFootprint,
        cw::Actor::ColossalFootprint,
        cw::Actor::CharredFirewood,
    ] {
        cw::talk_with(actor, &mut l, held).unwrap();
    }
    assert_eq!(l.songbirds_progress(), 5);
    *state.wotg.quests_mut() = l;
    assert!(talk(state, snow));
    assert_eq!(state.maw_event.map(|m| m.1), Some(5));
    assert!(state.field_dormant(cw::ORCISH_BLOODLETTER));
    assert!(talk(state, snow));
    assert_eq!(state.maw_event.map(|m| m.1), Some(27));
    assert!(!state.field_dormant(cw::ORCISH_BLOODLETTER));
    a.summon_quest_spawns().unwrap();
    assert!(a.state.quest_spawn_present(cw::ORCISH_BLOODLETTER));
    assert!(super::crystal_war_actions::defeat(
        &mut a.state,
        cw::ORCISH_BLOODLETTER
    ));
    assert_eq!(a.state.wotg.quests().songbirds_progress(), 7);
    assert!(talk(a.state.as_mut(), snow));
    assert!(a
        .state
        .wotg
        .quests()
        .completed(cw::SONGBIRDS_IN_A_SNOWSTORM));
    assert_eq!(
        a.state.inventory.count(crate::inventory::Item::IcarusWing),
        1
    );
}

/// re870: Blood of Heroes' Ghoyu's Reverie battle opens on the arrival
/// with the vial (spent) and leads back into Xarcabard [S] once won.
#[test]
fn the_heroes_battle_spends_the_vial_and_leads_back_to_xarcabard() {
    use crate::crystal_war as cw;
    let mut a = area(129, 6809, Vec3::new(0., 10.1, -15.), 40.);
    heroes_ready(&mut a);
    let mut log = a.state.wotg.quests();
    let held = cw::Held {
        mission_twenty_five_done: true,
        ..cw::Held::default()
    };
    log.begin(cw::SONGBIRDS_IN_A_SNOWSTORM);
    log.complete(cw::SONGBIRDS_IN_A_SNOWSTORM);
    for actor in [
        cw::Actor::AnimalSpoor,
        cw::Actor::WheelRut,
        cw::Actor::AnimalSpoor,
        cw::Actor::ForbiddingPortal,
    ] {
        cw::talk_with(actor, &mut log, held).unwrap();
    }
    let portal = cw::talk_with(cw::Actor::ForbiddingPortal, &mut log, held).unwrap();
    assert_eq!(
        portal.passage,
        Some(crate::gate_passages::HEROES_PORTAL_INDEX)
    );
    *a.state.wotg.quests_mut() = log;
    assert!(a.crystal_war_arrival(Some(cw::XARCABARD_S)));
    assert_eq!(a.state.instance_battle.unwrap().kind, Kind::Heroes);
    assert!(!a
        .state
        .wotg
        .quests()
        .heroes_keys()
        .contains(&cw::PRISM_POWDER));
    let ids: Vec<u32> = Kind::Heroes.spawns().map(|s| s.id).collect();
    assert_eq!(ids, [0x0108_107b, 0x0108_107e, 0x0108_107f]);
    for id in ids {
        assert!(super::crystal_war_actions::defeat(&mut a.state, id));
    }
    assert_eq!(a.state.wotg.quests().heroes_progress(), 4);
    let back = a.state.warp_request.unwrap();
    assert_eq!(back.key.index, crate::gate_passages::HEROES_RETURN_INDEX);
    let p = crate::gate_passages::by_index(back.key.index).unwrap();
    assert_eq!(p.arrival.zone, cw::XARCABARD_S);
}

/// re870: the new markers stand on their spots and presentation draws them
/// as undrawn objects (session actors).
#[test]
fn the_new_markers_have_a_session_presentation() {
    use crate::session_actors::{presentation_kind, SessionKind};
    let cases: [(u16, u32, [f32; 3]); 6] = [
        (w::BATALLIA_DOWNS, w::WEATHERED_GRAVESTONE, w::GRAVESTONE_AT),
        (w::XARCABARD_S, w::RALLY_POINT_RED, w::RALLY_POINT_AT),
        (
            w::BEAUCEDINE_GLACIER_S,
            w::REGAL_PAWPRINTS_EIGHT.0,
            w::REGAL_PAWPRINTS_EIGHT.1,
        ),
        (
            w::BEAUCEDINE_GLACIER_S,
            0x0108_8347,
            [46.437, 0.762, -370.178],
        ),
        (w::XARCABARD_S, 0x0108_92de, [345.162, 0.743, -309.162]),
        // re905: an examinable spot (Backfilled Pit, engine frame).
        (w::XARCABARD_S, 0x0108_92c7, [-172.0, 2.818, -85.0]),
    ];
    for (zone, id, at) in cases {
        let a = area(zone, 6800, Vec3::from(at), 10.);
        assert!(a.state.npcs.iter().any(|n| n.id == id), "{id:#x} stands");
        assert_eq!(
            presentation_kind(a.state.area.as_deref(), id),
            Some(SessionKind::Object),
            "{id:#x}"
        );
    }
}

/// re905: Xarcabard [S]'s Zvahl Portcullis stands before its bars
/// and plays its owned event 29; the answer 1 ("Yes.") carries the
/// character to LandSandBoat's `setPos` in Castle Zvahl Baileys [S], 0
/// ("No.") withdraws the passage; without the Pure White Feather it stays
/// sealed and plays nothing.
#[test]
fn the_zvahl_portcullis_asks_then_leads_into_castle_zvahl_baileys_s() {
    use crate::gate_passages as gp;
    let at = Vec3::new(-420., 43.5, 20.);
    for (option, goes) in [(1, true), (0, false)] {
        let mut a = area(gp::XARCABARD_S, 6857, at, 40.);
        let state = a.state.as_mut();
        assert!(state.npcs.iter().any(|n| n.id == gp::ZVAHL_PORTCULLIS));
        assert!(super::soa_actions::gate_passage(
            state,
            gp::ZVAHL_PORTCULLIS
        ));
        assert_eq!(
            state.maw_event.map(|m| (m.0, m.1)),
            Some((gp::XARCABARD_S, gp::PORTCULLIS_EVENT))
        );
        let r = state.warp_request.unwrap();
        assert_eq!(r.key.index, gp::ZVAHL_PORTCULLIS_INDEX);
        let p = gp::by_index(r.key.index).unwrap();
        assert_eq!(p.arrival.zone, gp::CASTLE_ZVAHL_BAILEYS_S);
        assert!(answer(
            &mut a,
            gp::XARCABARD_S,
            gp::PORTCULLIS_EVENT,
            true,
            option
        ));
        assert_eq!(a.state.warp_request.is_some(), goes, "{option}");
    }
    let mut a = area(gp::XARCABARD_S, 6857, at, 40.);
    a.state.key_items = crate::key_items::KeyItems::default();
    let state = a.state.as_mut();
    assert!(super::soa_actions::gate_passage(
        state,
        gp::ZVAHL_PORTCULLIS
    ));
    assert!(state.warp_request.is_none() && state.maw_event.is_none());
    assert!(crate::shadowreign::scenes().contains(&(137, 29, [0; 8])));
}

/// WotG mission 37 in the Throne Room [S]: the arrival plays 8, the hall's
/// door leads into the arena (a same-area re-entry), where the Shadow
/// Lord's battle opens; his defeat puts the character back before the door
/// (LandSandBoat's `setPos`), whose arrival plays 10 and makes mission 38
/// current. An arrival in the hall with the door taken gives the door back.
#[test]
fn the_throne_room_door_leads_to_the_shadow_lord_and_his_defeat_completes_mission_37() {
    let z = w::THRONE_ROOM_S;
    let slot = 6720 + u32::from(z);
    let hall = |p: w::Progress| {
        let mut a = area(z, slot, Vec3::new(-105., 6.1, 0.), 30.);
        a.state.wotg = p;
        a
    };
    let mut a = hall(w::Progress::wings_seed(w::DARKNESS_DESCENDS, 0).unwrap());
    let keys = a.state.key_items;
    // The door is there and does nothing before the arrival's scene.
    assert!(a.state.npcs.iter().any(|n| n.id == w::THRONE_DOOR));
    assert!(!super::wotg_actions::talk(a.state.as_mut(), w::THRONE_DOOR));
    assert!(a.wings_arrival(Some(155)));
    assert_eq!(
        a.state.maw_event.map(|m| (m.0, m.1, m.3)),
        Some((z, w::DARKNESS_ARRIVAL, Some(w::DARKNESS_ARRIVAL_PARAMS)))
    );
    assert_eq!(a.state.wotg.status(), 1);
    assert!(!a.crystal_war_arrival(Some(155)));
    assert!(a.state.instance_battle.is_none());
    // The door: the re-entry into the arena.
    assert!(super::wotg_actions::talk(a.state.as_mut(), w::THRONE_DOOR));
    assert!(a.state.wotg.darkness_battle_entered(&keys));
    let request = a.state.reentry.unwrap();
    assert_eq!(request.zone(), z);
    let entered = a.state.wotg;
    // In the hall the mark is given back (the character left the arena).
    let mut left = hall(entered);
    assert!(!left.crystal_war_arrival(Some(155)));
    assert!(left.state.instance_battle.is_none());
    assert!(!left.state.wotg.darkness_battle_entered(&keys));
    // In the arena the battle opens and the Shadow Lord is called up.
    let entry = w::THRONE_ARENA_ENTRY.at;
    let mut arena = area(z, slot, Vec3::new(entry[0], -entry[1], entry[2]), 40.);
    arena.state.wotg = entered;
    assert!(arena.state.player.position.x < w::THRONE_ARENA_X);
    assert!(arena.crystal_war_arrival(Some(z)));
    assert_eq!(arena.state.instance_battle.unwrap().kind, Kind::Darkness);
    let ids: Vec<u32> = Kind::Darkness.spawns().map(|s| s.id).collect();
    assert_eq!(ids, [w::SHADOW_LORD_S]);
    assert!(arena.state.quest_spawn_present(w::SHADOW_LORD_S));
    // Lost (the character falls): the door leads in again.
    let mut lost = area(z, slot, Vec3::new(entry[0], -entry[1], entry[2]), 40.);
    lost.state.wotg = entered;
    assert!(lost.crystal_war_arrival(Some(z)));
    lost.state.health.hp = 0;
    super::instance_actions::tick(&mut lost.state);
    assert!(lost.state.instance_battle.unwrap().lost());
    assert!(!lost.state.wotg.darkness_battle_entered(&keys));
    assert_eq!(lost.state.wotg.status(), 1);
    assert!(lost.state.reentry.is_none());
    // Won: status 2 and the re-entry before the door.
    assert!(super::crystal_war_actions::defeat(
        &mut arena.state,
        w::SHADOW_LORD_S
    ));
    assert_eq!(arena.state.wotg.status(), 2);
    assert!(!arena.state.wotg.darkness_battle_entered(&keys));
    assert!(arena.state.instance_battle.unwrap().won());
    assert_eq!(arena.state.reentry.unwrap().zone(), z);
    assert!(arena.state.warp_request.is_none());
    // Back before the door: 10, and mission 38 is current.
    let mut back = hall(arena.state.wotg);
    assert!(back.wings_arrival(Some(z)));
    assert_eq!(
        back.state.maw_event.map(|m| (m.0, m.1, m.3)),
        Some((z, w::DARKNESS_DONE, Some(w::DARKNESS_DONE_PARAMS)))
    );
    assert_eq!(back.state.wotg.mission(&keys), w::ADIEU_LILISETTE);
    assert!(logged(
        &back,
        crate::battle::Kind::WingsMission(w::DARKNESS_DESCENDS)
    ));
    assert!(!super::wotg_actions::talk(
        back.state.as_mut(),
        w::THRONE_DOOR
    ));
}
