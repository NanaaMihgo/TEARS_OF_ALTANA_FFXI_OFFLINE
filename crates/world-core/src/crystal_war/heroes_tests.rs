//! re870: tests of Songbirds in a Snowstorm and Blood of Heroes (`super`).
use super::*;

fn ready() -> (Log, Held) {
    let log = crate::wotg::Progress::wings_seed(crate::wotg::FATE_IN_HAZE, 0)
        .unwrap()
        .quests()
        .valor_seed(BONDS_THAT_NEVER_DIE, 9)
        .unwrap();
    (
        log,
        Held {
            mission_twenty_five_done: true,
            ..Held::default()
        },
    )
}

/// re870: both quests from Rholont to the Wheel Rut, WotG mission 26's
/// gate met at the end, and their state through the wings entry's bytes.
#[test]
fn songbirds_and_blood_of_heroes_open_wotg_mission_twenty_six() {
    use Actor::*;
    let (mut log, held) = ready();
    // Before WotG mission 25 is complete: nothing.
    let early = Held::default();
    assert!(talk_with(ColossalFootprint, &mut log, early).is_none());
    let ev = |a: &Answer| a.event.map(|e| e.0);
    let a = talk_with(Rholont, &mut log, held).unwrap();
    assert_eq!(ev(&a), Some(113));
    assert_eq!(ev(&talk_with(Rholont, &mut log, held).unwrap()), Some(655));
    assert_eq!(ev(&talk_with(Rholont, &mut log, held).unwrap()), Some(49));
    assert_eq!(
        ev(&talk_with(Daigraffeaux, &mut log, held).unwrap()),
        Some(114)
    );
    assert!(log.accepted(SONGBIRDS_IN_A_SNOWSTORM));
    log.validate().unwrap();
    // The arrival in Beaucedine Glacier [S] (its update reply's values).
    let a = log.heroes_arrival(BEAUCEDINE_GLACIER_S).unwrap();
    assert_eq!(a.event, Some((1, Some(SONGBIRDS_ARRIVAL_PARAMS))));
    assert!(log.heroes_arrival(BEAUCEDINE_GLACIER_S).is_none());
    assert_eq!(
        ev(&talk_with(ColossalFootprint, &mut log, held).unwrap()),
        Some(2)
    );
    // The Rocky Perch's worm, then the footprint takes it (ENGINE: the
    // three key items) and plays 3.
    let a = talk_with(RockyPerch, &mut log, held).unwrap();
    assert_eq!((a.event, a.give), (None, Some((Item::GoliathWorm, 1))));
    let worm = Held {
        goliath_worm: true,
        ..held
    };
    assert!(talk_with(RockyPerch, &mut log, worm).is_none());
    let a = talk_with(ColossalFootprint, &mut log, worm).unwrap();
    assert_eq!(a.take, Some((Item::GoliathWorm, 1)));
    assert_eq!(a.event, Some((3, Some([136, 0, 0, 0, 0, 0, 0, 0]))));
    assert_eq!(
        log.heroes_keys(),
        [LANCE_FISH, PALADIN_LOBSTER, SCUTUM_CRAB]
    );
    // The firewood wants a Flint Stone.
    assert!(talk_with(CharredFirewood, &mut log, held).is_none());
    let flint = Held {
        flint_stone: true,
        ..held
    };
    let a = talk_with(CharredFirewood, &mut log, flint).unwrap();
    assert_eq!((ev(&a), a.take), (Some(4), Some((Item::FlintStone, 1))));
    assert_eq!(
        ev(&talk_with(CompressedSnow, &mut log, held).unwrap()),
        Some(5)
    );
    // 27 calls the Orcish Bloodletter; his defeat, then 6 completes it.
    assert!(!log.bloodletter_up());
    assert_eq!(
        ev(&talk_with(CompressedSnow, &mut log, held).unwrap()),
        Some(27)
    );
    assert!(log.bloodletter_up());
    log.validate().unwrap();
    let mut saved = log;
    assert!(log.bloodletter_defeated() && !log.bloodletter_defeated());
    let a = talk_with(CompressedSnow, &mut log, held).unwrap();
    assert_eq!(
        (ev(&a), a.give, a.completed),
        (
            Some(6),
            Some((Item::IcarusWing, 1)),
            Some(SONGBIRDS_IN_A_SNOWSTORM)
        )
    );
    // Blood of Heroes: the Animal Spoor, the Wheel Rut, the vial, the
    // Portal.
    assert!(!log.mission_twenty_six_met());
    assert_eq!(
        ev(&talk_with(AnimalSpoor, &mut log, held).unwrap()),
        Some(1)
    );
    assert_eq!(ev(&talk_with(WheelRut, &mut log, held).unwrap()), Some(2));
    assert_eq!(
        ev(&talk_with(AnimalSpoor, &mut log, held).unwrap()),
        Some(3)
    );
    assert_eq!(log.heroes_keys().last(), Some(&PRISM_POWDER));
    assert_eq!(
        ev(&talk_with(ForbiddingPortal, &mut log, held).unwrap()),
        Some(4)
    );
    let a = talk_with(ForbiddingPortal, &mut log, held).unwrap();
    assert_eq!(
        (a.event, a.passage),
        (None, Some(crate::gate_passages::HEROES_PORTAL_INDEX))
    );
    // The battle spends the vial; lost, the Spoor's 13 gives it again.
    assert!(log.enter_heroes_instance() && !log.enter_heroes_instance());
    assert!(log.heroes_entered());
    assert_eq!(
        ev(&talk_with(AnimalSpoor, &mut log, held).unwrap()),
        Some(13)
    );
    assert_eq!(
        ev(&talk_with(AnimalSpoor, &mut log, held).unwrap()),
        Some(15)
    );
    assert!(log.enter_heroes_instance() && log.heroes_instance_won());
    log.validate().unwrap();
    // The way back: 6, then the Wheel Rut's 7 completes it.
    assert_eq!(ev(&log.heroes_arrival(XARCABARD_S).unwrap()), Some(6));
    let a = talk_with(WheelRut, &mut log, held).unwrap();
    assert_eq!(
        (ev(&a), a.give, a.completed),
        (Some(7), Some((Item::RamStaff, 1)), Some(BLOOD_OF_HEROES))
    );
    assert!(log.mission_twenty_six_met());
    log.validate().unwrap();
    // Never in CWQ1 or `.coalition`; back from the wings entry's bytes.
    for l in [log, saved] {
        assert_eq!(l.recorded().later, 0);
        assert!(!l.recorded().completed(BLOOD_OF_HEROES));
        assert!(!l.recorded().accepted(SONGBIRDS_IN_A_SNOWSTORM));
        let base = Log {
            accepted: l.accepted & !(1 << SONGBIRDS_IN_A_SNOWSTORM),
            completed: l.completed & !(1 << SONGBIRDS_IN_A_SNOWSTORM | 1 << BLOOD_OF_HEROES),
            later: 0,
            ..l
        };
        assert_eq!(base.extension(), l.extension());
        assert_eq!(base.with_heroes_story(l.heroes_story()), l);
    }
    // A tampered byte is refused.
    saved.later = 0;
    let bad = [2 | (7 << 2), 1];
    assert_eq!(
        Log {
            later: 0,
            accepted: 0,
            ..saved
        }
        .with_heroes_story(bad)
        .heroes_story(),
        [0, 0]
    );
    assert_eq!(heroes_scenes().len(), 20);
}
