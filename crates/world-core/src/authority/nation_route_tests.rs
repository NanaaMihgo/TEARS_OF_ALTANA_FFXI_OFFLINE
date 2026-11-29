//! re906: the Bastok route, Knot Quite There, Beans Ahoy, Proof of Valor's
//! three trades and WotG missions 31 and 32 through the authority
//! (`crystal_war_actions`, `wotg_actions`, `instance_actions`,
//! `event_answer_actions`).
use super::*;
use crate::crystal_war as cw;
use crate::instance_battles::Kind;
use crate::wotg as w;

/// An authority in `zone` on a flat floor (half size `r`) around `at`, with
/// the Pure White Feather and a Bastok campaign character.
fn area(zone: u16, at: Vec3, r: f32) -> Authority {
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
                entity_slot: 6720 + u32::from(zone),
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
        crate::campaign::Campaign::Bastok,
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

/// The route seeded at `quest`'s `Prog` `n` on top of WotG mission `m`.
fn seeded(a: &mut Authority, m: u8, quest: u8, n: u8) {
    let mut p = w::Progress::wings_seed(m, 0).unwrap();
    let log = p.quests().nation_seed(quest, n).unwrap();
    *p.quests_mut() = log;
    a.state.wotg = p;
}

/// Fire in the Hole: entering Bastok Markets [S] from North Gustaberg [S]
/// plays 60 and, as it ends, 77 (LandSandBoat's `startEvent`).
#[test]
fn fire_in_the_hole_plays_60_then_77() {
    let mut a = area(cw::BASTOK_MARKETS_S, Vec3::new(-200., -10., 0.), 20.);
    seeded(
        &mut a,
        w::IN_THE_NAME_OF_THE_FATHER,
        cw::FIRE_IN_THE_HOLE,
        9,
    );
    // The seed holds Fire in the Hole complete; do it again from Storm.
    let mut log = a.state.wotg.quests();
    log = cw::Log::from_bits(log.bits().0, log.bits().1 & !(1 << cw::FIRE_IN_THE_HOLE))
        .unwrap()
        .nation_seed(cw::FIRE_IN_THE_HOLE, 9)
        .unwrap();
    *a.state.wotg.quests_mut() = log;
    assert!(a.crystal_war_arrival(Some(cw::NORTH_GUSTABERG_S)));
    assert_eq!(a.state.maw_event.map(|m| (m.0, m.1)), Some((87, 60)));
    assert!(a.state.wotg.quests().accepted(cw::FIRE_IN_THE_HOLE));
    assert!(answer(&mut a, 87, 60, true, 0));
    assert_eq!(a.state.maw_event.map(|m| (m.0, m.1)), Some((87, 77)));
}

/// Fire in the Hole's Ruhotz Silvermines battle: the Stonehoused Adit
/// with the key carries the character in, the arrival spends the key and
/// opens the battle, its three Iron Quadav defeated win it and the way
/// back to the Adit follows.
#[test]
fn the_fire_battle_spends_the_silvermine_key_and_leads_back_to_the_adit() {
    let at = Vec3::new(-434.655, -32.4, 281.4);
    let mut a = area(cw::NORTH_GUSTABERG_S, at + Vec3::X, 20.);
    seeded(
        &mut a,
        w::IN_THE_NAME_OF_THE_FATHER,
        cw::STORM_ON_THE_HORIZON,
        9,
    );
    let mut log = a.state.wotg.quests();
    log = cw::Log::from_bits(log.bits().0, log.bits().1 & !(1 << cw::FIRE_IN_THE_HOLE))
        .unwrap()
        .nation_seed(cw::FIRE_IN_THE_HOLE, 1)
        .unwrap();
    *a.state.wotg.quests_mut() = log;
    assert!(a
        .state
        .npcs
        .iter()
        .any(|n| n.id == crate::gate_passages::STONEHOUSED_ADIT));
    assert!(super::crystal_war_actions::talk(
        &mut a.state,
        crate::gate_passages::STONEHOUSED_ADIT
    ));
    let req = a.state.warp_request.unwrap();
    assert_eq!(req.key.index, crate::gate_passages::ADIT_INDEX);
    let p = crate::gate_passages::by_index(req.key.index).unwrap();
    assert_eq!(p.arrival.zone, cw::RUHOTZ_SILVERMINES);
    // In the instance.
    let mut r = area(cw::RUHOTZ_SILVERMINES, Vec3::new(-30., -0.6, 42.), 60.);
    r.state.wotg = a.state.wotg;
    assert!(r.crystal_war_arrival(Some(cw::NORTH_GUSTABERG_S)));
    assert_eq!(r.state.instance_battle.unwrap().kind, Kind::Fire);
    assert!(r.state.wotg.quests().fire_entered());
    assert!(r.state.wotg.quests().nation_keys().is_empty());
    let ids: Vec<u32> = Kind::Fire.spawns().map(|s| s.id).collect();
    assert_eq!(ids, [0x0105_d043, 0x0105_d044, 0x0105_d045]);
    for id in &ids {
        assert!(r.state.quest_spawn_present(*id));
    }
    for id in ids {
        assert!(super::crystal_war_actions::defeat(&mut r.state, id));
    }
    assert_eq!(r.state.wotg.quests().bastok_prog(), 3);
    let back = r.state.warp_request.unwrap();
    assert_eq!(back.key.index, crate::gate_passages::FIRE_RETURN_INDEX);
    let p = crate::gate_passages::by_index(back.key.index).unwrap();
    assert_eq!(p.arrival.zone, cw::NORTH_GUSTABERG_S);
}

/// Honor Under Fire's and What Price Loyalty's Everbloom Hollow battles,
/// WotG missions 31 and 32's Ghoyu's Reverie battles: each opens on its
/// arrival with its key item (spent), its three foes win it, and the way
/// back is LandSandBoat's `setPos`.
#[test]
fn the_four_other_new_battles_open_win_and_lead_back() {
    let everbloom = || area(86, Vec3::new(0., -0.7, 25.), 60.);
    let ghoyu = || area(129, Vec3::new(0., 10., 0.), 60.);
    let cases: [(Kind, u16, u8, u8); 4] = [
        (Kind::Honor, 83, crate::gate_passages::HONOR_RETURN_INDEX, 0),
        (
            Kind::Loyalty,
            137,
            crate::gate_passages::LOYALTY_RETURN_INDEX,
            1,
        ),
        (
            Kind::Prelude,
            137,
            crate::gate_passages::PRELUDE_RETURN_INDEX,
            2,
        ),
        (
            Kind::Crescendo,
            137,
            crate::gate_passages::CRESCENDO_RETURN_INDEX,
            3,
        ),
    ];
    for (kind, back_zone, back_index, case) in cases {
        let mut a = if case < 2 { everbloom() } else { ghoyu() };
        match case {
            0 => seeded(&mut a, w::CROSSROADS_OF_TIME, cw::HONOR_UNDER_FIRE, 4),
            1 => seeded(&mut a, w::FATE_IN_HAZE, cw::WHAT_PRICE_LOYALTY, 4),
            2 => {
                a.state.wotg = w::Progress::wings_seed(w::PRELUDE_TO_A_STORM, 1).unwrap();
            }
            _ => {
                a.state.wotg = w::Progress::wings_seed(w::STORMS_CRESCENDO, 1).unwrap();
            }
        }
        assert!(a.crystal_war_arrival(Some(back_zone)), "{kind:?}");
        assert_eq!(a.state.instance_battle.unwrap().kind, kind);
        let ids: Vec<u32> = kind.spawns().map(|s| s.id).collect();
        assert_eq!(ids.len(), 3, "{kind:?}");
        for id in ids {
            assert!(a.state.quest_spawn_present(id), "{kind:?} {id:#x}");
            assert!(super::crystal_war_actions::defeat(&mut a.state, id));
        }
        let back = a.state.warp_request.unwrap();
        assert_eq!(back.key.index, back_index, "{kind:?}");
        let p = crate::gate_passages::by_index(back_index).unwrap();
        assert_eq!(p.arrival.zone, back_zone);
        let keys = a.state.key_items;
        match case {
            0 | 1 => assert_eq!(a.state.wotg.quests().bastok_prog(), 5),
            2 => {
                assert_eq!(a.state.wotg.status(), 2);
                // A quick win: the top tier (the Vile Elixir +1).
                assert_eq!(a.state.wotg.storm_story().unwrap()[2], 3);
            }
            _ => assert_eq!(a.state.wotg.status(), 2),
        }
        a.state.wotg.validate(&keys).unwrap();
    }
}

/// Quelling the Storm's trade takes the Goblin Mess Tin from the bag and
/// the Goblin Mushpot and Pinch of Twinkle Powder from the satchel;
/// Honor Under Fire's Elixir Tank goes into the satchel.
#[test]
fn the_satchel_trades_and_rewards() {
    let mut a = area(cw::BASTOK_MARKETS_S, Vec3::new(-300., -12., -40.), 20.);
    seeded(&mut a, w::CROSSROADS_OF_TIME, cw::QUELLING_THE_STORM, 4);
    let blatherix = cw::ROWS
        .iter()
        .find(|r| r.actor == cw::Actor::Blatherix)
        .unwrap()
        .id;
    // Without the wares: 188.
    assert!(super::crystal_war_actions::talk(&mut a.state, blatherix));
    assert_eq!(a.state.maw_event.map(|m| m.1), Some(188));
    let s = a.state.as_mut();
    assert!(s.inventory.add(crate::inventory::Item::GoblinMessTin, 1));
    assert!(s.crafts.satchel.add(cw::GOBLIN_MUSHPOT, 1));
    assert!(s.crafts.satchel.add(cw::PINCH_OF_TWINKLE_POWDER, 2));
    assert!(super::crystal_war_actions::talk(s, blatherix));
    assert_eq!(s.maw_event.map(|m| m.1), Some(183));
    assert_eq!(s.inventory.count(crate::inventory::Item::GoblinMessTin), 0);
    assert_eq!(s.crafts.satchel.count(cw::GOBLIN_MUSHPOT), 0);
    assert_eq!(s.crafts.satchel.count(cw::PINCH_OF_TWINKLE_POWDER), 1);
    assert_eq!(s.wotg.quests().bastok_prog(), 5);
    // Honor Under Fire complete: the Elixir Tank.
    seeded(&mut a, w::CROSSROADS_OF_TIME, cw::HONOR_UNDER_FIRE, 6);
    let tiger = cw::ROWS
        .iter()
        .find(|r| r.actor == cw::Actor::GentleTiger)
        .unwrap()
        .id;
    assert!(super::crystal_war_actions::talk(&mut a.state, tiger));
    assert_eq!(a.state.maw_event.map(|m| m.1), Some(71));
    assert_eq!(a.state.crafts.satchel.count(cw::ELIXIR_TANK), 1);
    assert!(a.state.wotg.quests().completed(cw::HONOR_UNDER_FIRE));
}

/// Proof of Valor's three trades: Eumielle's Angler's Cassoulet (12),
/// Hauberliond's two stacks of Crossbow Bolts (10) and Sabiliont's single
/// bunch of Gysahl Greens (5), each after its introduction.
#[test]
fn the_three_petition_trades_sign() {
    let mut a = area(w::SOUTHERN_SAN_DORIA_S, Vec3::new(0., -2., 0.), 300.);
    a.state.wotg = w::Progress::wings_seed(w::PROOF_OF_VALOR, 0).unwrap();
    let talk = super::wotg_actions::talk;
    let s = a.state.as_mut();
    assert!(s.inventory.add(crate::inventory::Item::AnglersCassoulet, 1));
    assert!(s.crafts.satchel.add(w::CROSSBOW_BOLT, 99));
    assert!(s.crafts.satchel.add(w::CROSSBOW_BOLT, 99));
    assert!(s.crafts.satchel.add(w::CROSSBOW_BOLT, 20));
    assert!(s.crafts.satchel.add(w::GYSAHL_GREENS, 3));
    // The introductions first (no trade before them).
    for (who, intro) in [
        (w::EUMIELLE, 131),
        (w::HAUBERLIOND, 130),
        (w::SABILIONT, 129),
    ] {
        assert!(talk(s, who));
        assert_eq!(s.maw_event.map(|m| m.1), Some(intro));
    }
    assert_eq!(s.wotg.signatures(), 0);
    assert!(talk(s, w::EUMIELLE));
    assert_eq!(s.maw_event.map(|m| m.1), Some(135));
    assert_eq!(
        s.inventory.count(crate::inventory::Item::AnglersCassoulet),
        0
    );
    assert_eq!(s.wotg.signatures(), 12);
    assert!(talk(s, w::HAUBERLIOND));
    assert_eq!(s.maw_event.map(|m| m.1), Some(134));
    assert_eq!(s.crafts.satchel.count(w::CROSSBOW_BOLT), 20);
    assert_eq!(s.wotg.signatures(), 22);
    assert!(talk(s, w::SABILIONT));
    assert_eq!(s.maw_event.map(|m| m.1), Some(133));
    assert_eq!(s.crafts.satchel.count(w::GYSAHL_GREENS), 2);
    assert_eq!(s.wotg.signatures(), 27);
    // Signed: no second trade.
    assert!(!talk(s, w::SABILIONT) || s.wotg.signatures() == 27);
}

/// The new markers stand on their spots and presentation draws them as
/// undrawn objects (session actors); the Bulwark Gate answers Knot Quite
/// There once no mission step does.
#[test]
fn the_new_markers_have_a_session_presentation() {
    use crate::session_actors::{presentation_kind, SessionKind};
    let cases: [(u16, u32, [f32; 3]); 12] = [
        (w::XARCABARD_S, w::RALLY_POINT_GREEN, w::RALLY_GREEN_AT),
        (w::XARCABARD_S, w::RALLY_POINT_BLUE, w::RALLY_BLUE_AT),
        (w::XARCABARD_S, w::SPELL_WORKED_SNOW, w::SPELL_WORKED_AT),
        (w::XARCABARD_S, w::EXCAVATED_SNOW, w::EXCAVATED_AT),
        (175, 0x010a_f2e2, [346.867, 32.407, -125.985]),
        (175, 0x010a_f2bc, [304.628, 27.5, 13.955]),
        (88, 0x0105_8372, [299.929, 62.8, 497.289]),
        (88, 0x0105_83aa, [-434.655, -32.4, 281.4]),
        (88, 0x0105_8335, [375.032, -0.865, 151.645]),
        (83, 0x0105_333a, [-356.528, 32.084, 286.333]),
        (83, 0x0105_3301, [241.0, 31.995, 242.999]),
        (136, 0x0108_82db, [-263.577, 39.622, -329.347]),
    ];
    for (zone, id, at) in cases {
        let a = area(zone, Vec3::from(at), 10.);
        assert!(a.state.npcs.iter().any(|n| n.id == id), "{id:#x} stands");
        assert_eq!(
            presentation_kind(a.state.area.as_deref(), id),
            Some(SessionKind::Object),
            "{id:#x}"
        );
    }
    // Knot Quite There at the Bulwark Gate (mission 27 not current).
    let mut a = area(98, Vec3::from(w::BULWARK_GATE_AT), 10.);
    seeded(&mut a, w::THE_SCENT_OF_BATTLE + 1, cw::KNOT_QUITE_THERE, 0);
    assert!(!super::wotg_actions::talk(&mut a.state, w::BULWARK_GATE));
    assert!(super::crystal_war_actions::talk(
        &mut a.state,
        w::BULWARK_GATE
    ));
    assert_eq!(a.state.maw_event.map(|m| (m.0, m.1)), Some((98, 105)));
}

/// re906 (after re905): WotG mission 33's Ghoyu's Reverie battle opens on
/// the arrival with the Distress Signal Flare (spent), its three Yagudo
/// Theologists win it and LandSandBoat's `setPos` back into Castle Zvahl
/// Baileys [S] follows; the Peculiar Glint and Ornate Block stand there as
/// undrawn objects answering within reach.
#[test]
fn the_maw_battle_and_the_baileys_markers() {
    let mut a = area(129, Vec3::new(0., 10., 0.), 60.);
    a.state.wotg = w::Progress::wings_seed(w::INTO_THE_BEASTS_MAW, 4).unwrap();
    assert!(a.crystal_war_arrival(Some(w::CASTLE_ZVAHL_BAILEYS_S)));
    assert_eq!(a.state.instance_battle.unwrap().kind, Kind::Maw);
    let ids: Vec<u32> = Kind::Maw.spawns().map(|s| s.id).collect();
    assert_eq!(ids, [0x0108_1032, 0x0108_1033, 0x0108_1034]);
    for id in ids {
        assert!(a.state.quest_spawn_present(id));
        assert!(super::crystal_war_actions::defeat(&mut a.state, id));
    }
    assert_eq!(a.state.wotg.status(), 5);
    let back = a.state.warp_request.unwrap();
    assert_eq!(back.key.index, crate::gate_passages::MAW_RETURN_INDEX);
    let p = crate::gate_passages::by_index(back.key.index).unwrap();
    assert_eq!(p.arrival.zone, w::CASTLE_ZVAHL_BAILEYS_S);
    use crate::session_actors::{presentation_kind, SessionKind};
    for (id, at) in [
        (w::PECULIAR_GLINT, w::PECULIAR_GLINT_AT),
        (w::ORNATE_BLOCK, w::ORNATE_BLOCK_AT),
    ] {
        let mut b = area(w::CASTLE_ZVAHL_BAILEYS_S, Vec3::from(at), 10.);
        assert!(b.state.npcs.iter().any(|n| n.id == id), "{id:#x} stands");
        assert_eq!(
            presentation_kind(b.state.area.as_deref(), id),
            Some(SessionKind::Object)
        );
        assert!(crate::interaction::set_in_wall(id));
        b.state.wotg = w::Progress::wings_seed(w::INTO_THE_BEASTS_MAW, 1).unwrap();
        if id == w::PECULIAR_GLINT {
            assert!(super::wotg_actions::talk(&mut b.state, id));
            assert_eq!(b.state.maw_event.map(|m| m.1), Some(w::MAW_GLINT));
        }
    }
}
