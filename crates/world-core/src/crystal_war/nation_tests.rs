//! re906: the Bastok route to WotG mission 26, Knot Quite There and Beans
//! Ahoy (LandSandBoat's quest scripts as the reference for every step).
use super::*;

fn played(a: &Option<Answer>) -> Option<u16> {
    a.as_ref().and_then(|a| a.event.map(|e| e.0))
}

/// Light in the Darkness complete on day `day` (Gentle Tiger's 27), and
/// every quest before it.
fn after_light(day: u32) -> Log {
    let mut log = Log::default();
    for q in [
        THE_FIGHTING_FOURTH,
        BETTER_PART_OF_VALOR,
        FIRES_OF_DISCONTENT,
        LIGHT_IN_THE_DARKNESS,
    ] {
        log.begin(q);
        log.complete(q);
    }
    log.set_bastok_wait(day);
    log.validate().unwrap();
    log
}

fn held(mission: u8, day: u32) -> Held {
    Held {
        day,
        nation: NationHeld {
            mission,
            mission_two_done: mission > crate::wotg::BACK_TO_THE_BEGINNING,
            ..NationHeld::default()
        },
        ..Held::default()
    }
}

fn talk_at(actor: Actor, log: &mut Log, h: Held) -> Option<u16> {
    let a = talk_with(actor, log, h);
    log.validate().unwrap();
    played(&a)
}

/// Every step round-trips through the nation entry's bytes (onto a log
/// that holds none of them, as CWQ1 and `.coalition` leave it).
fn round_trips(log: Log) {
    let older = log.recorded();
    assert!(!older.nation_used(), "CWQ1 never holds these: {older:?}");
    // `.coalition` (Light in the Darkness complete), then the nation entry.
    let older = match log.extension() {
        Some(e) => older.with_extension(e),
        None => older,
    };
    assert!(!older.nation_used());
    assert_eq!(older.with_nation_story(log.nation_story()), log);
}

#[test]
fn the_bastok_route_runs_from_burden_of_suspicion_to_what_price_loyalty() {
    use crate::wotg::{CROSSROADS_OF_TIME, FATE_IN_HAZE, IN_THE_NAME_OF_THE_FATHER};
    use Actor::*;
    let mut log = after_light(100);
    log.grant(Key::WarningLetter);
    // Burden of Suspicion waits for a zone and the next day.
    assert_eq!(talk_at(GentleTiger, &mut log, held(5, 101)), None);
    log.zoned();
    assert_eq!(talk_at(GentleTiger, &mut log, held(5, 100)), None);
    assert_eq!(talk_at(GentleTiger, &mut log, held(5, 101)), Some(30));
    assert!(log.accepted(BURDEN_OF_SUSPICION) && !log.has(Key::WarningLetter));
    round_trips(log);
    assert_eq!(talk_at(GentleTiger, &mut log, held(5, 101)), Some(31));
    assert_eq!(talk_at(Engelhart, &mut log, held(5, 101)), Some(32));
    assert_eq!(talk_at(Engelhart, &mut log, held(5, 101)), Some(33));
    assert_eq!(talk_at(GentleTiger, &mut log, held(5, 101)), Some(28));
    assert_eq!(talk_at(Sarcophagus, &mut log, held(5, 101)), Some(17));
    assert_eq!(talk_at(Engelhart, &mut log, held(5, 101)), Some(36));
    let a = talk_with(GentleTiger, &mut log, held(5, 101)).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.completed),
        (34, Some(BURDEN_OF_SUSPICION))
    );
    assert!(log.mission_four_met());
    round_trips(log);
    // Storm on the Horizon: Blatherix's Elixir, a day, the arrival.
    let a = talk_with(Blatherix, &mut log, held(5, 101)).unwrap();
    assert_eq!((a.event.unwrap().0, a.give), (37, Some((Item::Elixir, 1))));
    assert_eq!(talk_at(Blatherix, &mut log, held(5, 101)), Some(38));
    round_trips(log);
    // The zone clears the mark; the day must come too.
    assert!(arrive_in(&mut log, Some(NORTH_GUSTABERG_S), BASTOK_MARKETS_S, 5, 101).is_none());
    assert!(arrive_in(&mut log, Some(GRAUBERG_S), BASTOK_MARKETS_S, 5, 102).is_none());
    let a = arrive_in(&mut log, Some(NORTH_GUSTABERG_S), BASTOK_MARKETS_S, 5, 102).unwrap();
    assert_eq!(a.event.unwrap().0, 56);
    assert!(log.accepted(STORM_ON_THE_HORIZON));
    assert_eq!(talk_at(GentleTiger, &mut log, held(5, 102)), Some(57));
    assert_eq!(talk_at(GentleTiger, &mut log, held(5, 102)), Some(58));
    assert_eq!(talk_at(Monument, &mut log, held(5, 102)), Some(4));
    let a = talk_with(GraubergMarker, &mut log, held(5, 102)).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.give),
        (16, Some((Item::IcarusWing, 1)))
    );
    assert!(log.completed(STORM_ON_THE_HORIZON));
    // Fire in the Hole waits for WotG mission 8.
    let before = log;
    assert!(arrive_in(&mut log, Some(NORTH_GUSTABERG_S), BASTOK_MARKETS_S, 6, 102).is_none());
    assert_eq!(log, Log { ..before });
    let m8 = IN_THE_NAME_OF_THE_FATHER;
    let a = arrive_in(&mut log, Some(NORTH_GUSTABERG_S), BASTOK_MARKETS_S, m8, 102).unwrap();
    assert_eq!((a.event.unwrap().0, a.follow), (60, Some((77, None))));
    assert_eq!(log.nation_keys(), [SILVERMINE_KEY]);
    assert_eq!(talk_at(SolitaryAnt, &mut log, held(m8, 102)), Some(7));
    assert_eq!(talk_at(StonehousedAdit, &mut log, held(m8, 102)), Some(5));
    let a = talk_with(StonehousedAdit, &mut log, held(m8, 102)).unwrap();
    assert_eq!(a.passage, Some(crate::gate_passages::ADIT_INDEX));
    round_trips(log);
    // The instance spends the key; a lost one wants the Ant's key again.
    assert!(log.enter_fire_instance() && log.fire_entered());
    assert!(log.nation_keys().is_empty());
    let mut lost = log;
    assert_eq!(talk_at(SolitaryAnt, &mut lost, held(m8, 102)), Some(8));
    assert_eq!(
        (lost.bastok_prog(), lost.nation_keys()),
        (1, vec![SILVERMINE_KEY])
    );
    assert!(log.fire_instance_won() && !log.fire_entered());
    round_trips(log);
    assert_eq!(
        played(&arrive_in(
            &mut log,
            Some(RUHOTZ_SILVERMINES),
            NORTH_GUSTABERG_S,
            m8,
            102
        )),
        Some(6)
    );
    assert_eq!(
        played(&arrive_in(
            &mut log,
            Some(NORTH_GUSTABERG_S),
            BASTOK_MARKETS_S,
            m8,
            102
        )),
        Some(62)
    );
    assert_eq!(talk_at(GentleTiger, &mut log, held(m8, 102)), Some(63));
    let a = talk_with(GentleTiger, &mut log, held(m8, 102)).unwrap();
    assert_eq!(a.give, Some((Item::RepublicanSilverMedal, 1)));
    assert!(log.completed(FIRE_IN_THE_HOLE) && log.mission_eight_met());
    // Quelling the Storm waits for WotG mission 15.
    let m15 = CROSSROADS_OF_TIME;
    assert!(arrive_in(&mut log, Some(NORTH_GUSTABERG_S), BASTOK_MARKETS_S, m8, 103).is_none());
    assert_eq!(
        played(&arrive_in(
            &mut log,
            Some(NORTH_GUSTABERG_S),
            BASTOK_MARKETS_S,
            m15,
            103
        )),
        Some(179)
    );
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(180));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(186));
    assert_eq!(talk_at(Paul, &mut log, held(m15, 103)), Some(193));
    assert_eq!(talk_at(Paul, &mut log, held(m15, 103)), Some(196));
    assert_eq!(talk_at(Wilhelmina, &mut log, held(m15, 103)), Some(192));
    round_trips(log);
    assert_eq!(talk_at(Biggorf, &mut log, held(m15, 103)), Some(194));
    assert_eq!(log.bastok_prog(), 2);
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(181));
    assert_eq!(talk_at(Blatherix, &mut log, held(m15, 103)), Some(182));
    assert_eq!(talk_at(Blatherix, &mut log, held(m15, 103)), Some(188));
    let mut wares = held(m15, 103);
    wares.nation.mess_tin = true;
    wares.nation.mushpot = true;
    wares.nation.twinkle_powder = true;
    let a = talk_with(Blatherix, &mut log, wares).unwrap();
    assert_eq!(a.event.unwrap().0, 183);
    assert_eq!(a.take, Some((Item::GoblinMessTin, 1)));
    assert_eq!(
        a.take_satchel,
        [(GOBLIN_MUSHPOT, 1), (PINCH_OF_TWINKLE_POWDER, 1)]
    );
    assert_eq!(talk_at(Blatherix, &mut log, held(m15, 103)), Some(189));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(184));
    assert_eq!(
        talk_at(VunkerlQuestMarker, &mut log, held(m15, 103)),
        Some(113)
    );
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(191));
    let a = talk_with(Blatherix, &mut log, held(m15, 103)).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.give),
        (185, Some((Item::GoblinBelt, 1)))
    );
    // Honor Under Fire.
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(66));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(67));
    assert_eq!(
        talk_at(VunkerlQuestMarker, &mut log, held(m15, 103)),
        Some(114)
    );
    assert_eq!(talk_at(BeastmanEnsign, &mut log, held(m15, 103)), Some(115));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m15, 103)), Some(68));
    assert_eq!(log.nation_keys(), [FLARE_GRENADE]);
    assert_eq!(talk_at(BeastmanEnsign, &mut log, held(m15, 103)), Some(116));
    let a = talk_with(BeastmanEnsign, &mut log, held(m15, 103)).unwrap();
    assert_eq!(a.passage, Some(crate::gate_passages::ENSIGN_INDEX));
    assert!(log.enter_nation_instance(HONOR_UNDER_FIRE));
    round_trips(log);
    // A lost battle: Gentle Tiger's 70 gives the grenade again only once
    // the battle is left (entered still holds it spent).
    let mut lost = log;
    assert_eq!(talk_at(GentleTiger, &mut lost, held(m15, 103)), Some(69));
    assert!(log.nation_instance_won(HONOR_UNDER_FIRE));
    assert_eq!(
        played(&arrive_in(
            &mut log,
            Some(EVERBLOOM_HOLLOW),
            VUNKERL_INLET_S,
            m15,
            103
        )),
        Some(117)
    );
    let a = talk_with(GentleTiger, &mut log, held(m15, 103)).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.give_satchel),
        (71, Some((ELIXIR_TANK, 1)))
    );
    assert!(log.completed(HONOR_UNDER_FIRE));
    // Beneath the Mask waits for WotG mission 26, then goes to Beadeaux [S].
    let mut early = log;
    talk_with(GentleTiger, &mut early, held(m15, 103));
    assert!(!early.accepted(BENEATH_THE_MASK));
    let m26 = FATE_IN_HAZE;
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(345));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(351));
    round_trips(log);
    // Its arrival in Beadeaux [S] (beyond Pashhow Marshlands [S]).
    assert!(crate::warp_network::carried(BEADEAUX_S));
    assert_eq!(
        played(&arrive_in(&mut log, None, BEADEAUX_S, m26, 103)),
        Some(1)
    );
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(346));
    assert_eq!(talk_at(RedAxe, &mut log, held(m26, 103)), Some(42));
    assert_eq!(talk_at(RedAxe, &mut log, held(m26, 103)), Some(44));
    let mut wax = held(m26, 103);
    wax.nation.beeswax = true;
    wax.nation.red_dye = true;
    let a = talk_with(Leadavox, &mut log, wax).unwrap();
    assert_eq!(a.event.unwrap().0, 2);
    assert_eq!(log.nation_keys(), [WAX_SEAL]);
    assert_eq!(talk_at(RedAxe, &mut log, held(m26, 103)), Some(43));
    assert_eq!(talk_at(RedAxe, &mut log, held(m26, 103)), Some(45));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(347));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(353));
    let a = talk_with(Hoarfang, &mut log, held(m26, 103)).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.give),
        (7, Some((Item::SuperReraiser, 1)))
    );
    // What Price Loyalty.
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(348));
    assert_eq!(log.nation_keys(), [SACK_OF_VICTUALS]);
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(354));
    assert_eq!(talk_at(Roderich, &mut log, held(m26, 103)), Some(10));
    assert_eq!(talk_at(Roderich, &mut log, held(m26, 103)), Some(11));
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(349));
    assert_eq!(
        played(&arrive_in(&mut log, None, XARCABARD_S, m26, 103)),
        Some(8)
    );
    assert_eq!(log.nation_keys(), [COMMANDERS_ENDORSEMENT]);
    assert_eq!(talk_at(ForbiddingPortal, &mut log, held(m26, 103)), Some(9));
    let a = talk_with(ForbiddingPortal, &mut log, held(m26, 103)).unwrap();
    assert_eq!(a.passage, Some(crate::gate_passages::LOYALTY_PORTAL_INDEX));
    assert!(log.enter_nation_instance(WHAT_PRICE_LOYALTY));
    round_trips(log);
    let mut lost = log;
    lost.nation[1] &= !0x08;
    assert_eq!(talk_at(GentleTiger, &mut lost, held(m26, 103)), Some(357));
    assert!(log.nation_instance_won(WHAT_PRICE_LOYALTY));
    assert_eq!(
        played(&arrive_in(
            &mut log,
            Some(EVERBLOOM_HOLLOW),
            XARCABARD_S,
            m26,
            103
        )),
        Some(10)
    );
    let a = talk_with(GentleTiger, &mut log, held(m26, 103)).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.give),
        (350, Some((Item::FourthStaff, 1)))
    );
    assert!(log.completed(WHAT_PRICE_LOYALTY) && log.mission_twenty_six_met());
    assert_eq!(talk_at(GentleTiger, &mut log, held(m26, 103)), Some(356));
    round_trips(log);
}

#[test]
fn the_nation_entry_bytes_reject_what_no_step_leaves() {
    let mut log = after_light(100);
    log.zoned();
    let h = held(5, 101);
    talk_with(Actor::GentleTiger, &mut log, h).unwrap();
    let b = log.nation_story();
    // A second quest accepted, an unknown flag, a stray Knot `Prog`.
    for bad in [
        [b[0], b[1], b[2], b[3], 0x80, b[5], 0, 0],
        [b[0], b[1], b[2], 9, b[4], b[5], 0, 0],
        [b[0], b[1], b[2], b[3], b[4], 0x04, 0, 0],
        [b[0], b[1], b[2], b[3], b[4], 0x03, 0, 0],
    ] {
        assert_eq!(
            log.recorded().with_nation_story(bad),
            log.recorded(),
            "{bad:?}"
        );
    }
    // Not onto a log that already holds them.
    assert_eq!(log.with_nation_story(b), log);
    // An earlier build's seed: Fire in the Hole complete alone (CWQ1 holds
    // it), the route's prefix still to do.
    let mut seed = Log::default();
    seed.begin(FIRE_IN_THE_HOLE);
    seed.complete(FIRE_IN_THE_HOLE);
    seed.validate().unwrap();
    assert!(!seed.nation_used() && seed.mission_eight_met());
    assert_eq!(seed.bastok_current(), Some(BURDEN_OF_SUSPICION));
    assert_eq!(seed.recorded(), seed);
}

#[test]
fn knot_quite_there_and_beans_ahoy() {
    use Actor::*;
    let mut log = Log::with_completed(THE_TIGRESS_STIRS);
    log.begin(THE_TIGRESS_STRIKES);
    log.complete(THE_TIGRESS_STRIKES);
    // Knot Quite There waits for WotG mission 2.
    assert_eq!(talk_at(AcolyteHostelDoor, &mut log, held(1, 10)), None);
    assert_eq!(talk_at(AcolyteHostelDoor, &mut log, held(2, 10)), Some(151));
    assert_eq!(talk_at(AcolyteHostelDoor, &mut log, held(2, 10)), Some(152));
    assert_eq!(talk_at(BulwarkGate, &mut log, held(2, 10)), Some(105));
    assert_eq!(talk_at(BulwarkGate, &mut log, held(2, 10)), Some(107));
    let mut quipu = held(2, 10);
    quipu.nation.quipu = true;
    let a = talk_with(BulwarkGate, &mut log, quipu).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.take),
        (106, Some((Item::Item108KnotQuipu, 1)))
    );
    assert_eq!(talk_at(BulwarkGate, &mut log, held(2, 10)), Some(108));
    round_trips(log);
    assert!(arrive_in(&mut log, Some(JUGNER_FOREST_S), SOUTHERN_SAN_DORIA_S, 2, 10).is_none());
    assert_eq!(
        played(&arrive_in(
            &mut log,
            Some(EAST_RONFAURE_S),
            SOUTHERN_SAN_DORIA_S,
            2,
            10
        )),
        Some(62)
    );
    let a = talk_with(HouseDoor, &mut log, held(2, 10)).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.give_satchel),
        (63, Some((PLATINUM_BEASTCOIN, 1)))
    );
    assert!(log.completed(KNOT_QUITE_THERE));
    round_trips(log);
    // Beans Ahoy: the salt twice, a zone between; then once a week.
    assert_eq!(talk_at(Thierride, &mut log, held(2, 10)), Some(334));
    assert_eq!(talk_at(Thierride, &mut log, held(2, 10)), Some(335));
    let mut salt = held(2, 10);
    salt.nation.lufet_salt = true;
    let a = talk_with(Thierride, &mut log, salt).unwrap();
    assert_eq!(
        (a.event.unwrap().0, a.take),
        (337, Some((Item::LufetSalt, 1)))
    );
    assert_eq!(talk_at(Thierride, &mut log, salt), Some(335));
    round_trips(log);
    log.zoned();
    let a = talk_with(Thierride, &mut log, salt).unwrap();
    assert_eq!(a.event.unwrap().0, 340);
    assert_eq!(a.give, Some((Item::AnglersCassoulet, 1)));
    assert!(log.completed(BEANS_AHOY));
    round_trips(log);
    assert_eq!(
        talk_at(Thierride, &mut log, held(2, 10 + BEANS_WEEK - 1)),
        Some(341)
    );
    assert_eq!(
        talk_at(Thierride, &mut log, held(2, 10 + BEANS_WEEK)),
        Some(342)
    );
    assert_eq!(
        talk_at(Thierride, &mut log, held(2, 11 + BEANS_WEEK)),
        Some(341)
    );
}

#[test]
fn the_nation_scenes_are_unique_and_in_their_zones() {
    let s = nation_scenes();
    let mut seen = std::collections::BTreeSet::new();
    for (z, e, _) in &s {
        assert!(seen.insert((*z, *e)), "{z}/{e}");
    }
    // With Beneath the Mask's arrival in Beadeaux [S].
    assert_eq!(s.len(), 93);
    assert!(s.contains(&(BEADEAUX_S, 1, [0; 8])));
    // Every actor row in a served zone, the markers at LandSandBoat's
    // spots (y negated).
    for r in ROWS.iter().filter(|r| {
        matches!(
            r.actor,
            Actor::Sarcophagus | Actor::Monument | Actor::StonehousedAdit | Actor::BeastmanEnsign
        )
    }) {
        assert!(r.marker.is_some());
    }
    assert_eq!(
        talk_actor(SAUROMUGUE_CHAMPAIGN_S, BULWARK_GATE),
        Some(Actor::BulwarkGate)
    );
    assert_eq!(actor(SAUROMUGUE_CHAMPAIGN_S, BULWARK_GATE), None);
    assert_eq!(BULWARK_GATE, crate::wotg::BULWARK_GATE);
    for q in NATION_QUESTS {
        assert!(quest_name(q).is_some(), "{q}");
    }
}
