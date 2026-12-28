//! re906: WotG missions 31 and 32 (LandSandBoat's mission scripts as the
//! reference for every step) and the nation entry's WotG part.
use super::*;

fn keys() -> KeyItems {
    let mut k = KeyItems::default();
    k.grant(KeyItem::PureWhiteFeather);
    k
}

#[test]
fn prelude_to_a_storm_and_storms_crescendo_play_to_into_the_beasts_maw() {
    let keys = keys();
    let mut p = Progress::wings_seed(PRELUDE_TO_A_STORM, 0).unwrap();
    // Status 0 is what v127-v132 hold: no nation entry yet.
    assert_eq!(p.storm_story(), None);
    let red = p.storm_rally(&keys, RALLY_POINT_RED).unwrap();
    assert_eq!(red.page, storm_text::REQUIRED_TO_DELIVER);
    assert_eq!(p.storm_rally(&keys, SPELL_WORKED_SNOW), None);
    let s = p.storm_rally(&keys, RALLY_POINT_GREEN).unwrap();
    assert_eq!(
        (s.event, s.params),
        (PRELUDE_GREEN, Some(PRELUDE_GREEN_PARAMS))
    );
    assert!(p.mission_key_items(&keys).contains(&MAGELIGHT_FLARE));
    assert_eq!(
        p.storm_rally(&keys, RALLY_POINT_GREEN).unwrap().page,
        storm_text::HELP_FEDERATION_PREPARE
    );
    let s = p.storm_rally(&keys, SPELL_WORKED_SNOW).unwrap();
    assert_eq!(s.passage, Some(crate::gate_passages::PRELUDE_SNOW_INDEX));
    p.validate(&keys).unwrap();
    assert_eq!(p.storm_story(), Some([PRELUDE_TO_A_STORM, 1, 0, 0]));
    // The instance spends the flare; lost, the rally point gives another.
    assert!(p.storm_battle_wanted(&keys, PRELUDE_TO_A_STORM));
    p.spend_flare();
    assert!(p.storm_battle_entered(&keys, PRELUDE_TO_A_STORM));
    assert_eq!(p.storm_rally(&keys, SPELL_WORKED_SNOW), None);
    let mut lost = p;
    let s = lost.storm_rally(&keys, RALLY_POINT_GREEN).unwrap();
    assert_eq!(
        (s.event, s.params),
        (PRELUDE_FLARE_AGAIN, Some(PRELUDE_FLARE_PARAMS))
    );
    // Won with 24 minutes left: the top tier, the Vile Elixir +1.
    assert!(p.storm_battle_won(&keys, PRELUDE_TO_A_STORM, 24));
    assert_eq!((p.status, p.option), (2, 3));
    p.validate(&keys).unwrap();
    let s = p
        .arrive(
            &keys,
            Some(crate::gate_passages::GHOYUS_REVERIE),
            XARCABARD_S,
        )
        .unwrap();
    assert_eq!(s.event, PRELUDE_DONE);
    assert_eq!(s.give, Some(Item::VileElixirPlusOne));
    assert_eq!(s.completed, Some(PRELUDE_TO_A_STORM));
    assert_eq!(p.mission(&keys), STORMS_CRESCENDO);
    // Mission 32.
    assert_eq!(
        p.storm_rally(&keys, RALLY_POINT_GREEN).unwrap().page,
        storm_text::FEDERATION_COMPLETE
    );
    let s = p.storm_rally(&keys, RALLY_POINT_BLUE).unwrap();
    assert_eq!(s.event, CRESCENDO_BLUE);
    assert_eq!(s.params.unwrap()[1..4], [23, 1756, 400]);
    assert_eq!(p.mission_key_items(&keys).last(), Some(&ALCHEMICAL_FLARE));
    let s = p.storm_rally(&keys, EXCAVATED_SNOW).unwrap();
    assert_eq!(s.passage, Some(crate::gate_passages::CRESCENDO_SNOW_INDEX));
    p.spend_flare();
    let mut lost = p;
    let s = lost.storm_rally(&keys, RALLY_POINT_BLUE).unwrap();
    assert_eq!(s.event, CRESCENDO_FLARE_AGAIN);
    assert!(p.storm_battle_won(&keys, STORMS_CRESCENDO, 5));
    assert_eq!((p.status, p.option), (2, 0));
    assert_eq!(
        p.arrive(&keys, None, XARCABARD_S).unwrap().event,
        CRESCENDO_ARRIVAL
    );
    assert_eq!(
        p.storm_rally(&keys, RALLY_POINT_BLUE).unwrap().page,
        storm_text::COMPLETED_TASKS
    );
    let s = p.storm_rally(&keys, RALLY_POINT_RED).unwrap();
    assert_eq!(
        (s.event, s.reenter),
        (CRESCENDO_RED, Some(CRESCENDO_REENTRY))
    );
    let s = p.arrive(&keys, Some(XARCABARD_S), XARCABARD_S).unwrap();
    assert_eq!(
        (s.event, s.completed),
        (CRESCENDO_DONE, Some(STORMS_CRESCENDO))
    );
    // Mission 33 waits for Castle Zvahl Baileys [S].
    assert_eq!(p.mission(&keys), INTO_THE_BEASTS_MAW);
    let s = p.storm_rally(&keys, RALLY_POINT_RED).unwrap();
    assert!(s.page.starts_with(storm_text::JOIN_ALLIED_FORCE));
    assert_eq!(p.storm_rally(&keys, RALLY_POINT_GREEN), None);
    assert_eq!(
        mission_name(INTO_THE_BEASTS_MAW),
        Some("Into the Beast's Maw")
    );
    p.validate(&keys).unwrap();
}

#[test]
fn the_nation_entry_holds_what_the_wings_entry_cannot() {
    let keys = keys();
    let p = Progress::wings_seed(STORMS_CRESCENDO, 3).unwrap();
    p.validate(&keys).unwrap();
    // The wings entry holds Prelude to a Storm at status 0 (v127-v132),
    // the nation entry the rest.
    let wings = p.wings_story().unwrap();
    assert_eq!(wings[..10], [LAST_WINGS, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let n = p.nation_story().unwrap();
    assert_eq!(n[..4], [STORMS_CRESCENDO, 3, 0, 0]);
    let older = Progress::wings_seed(PROOF_OF_VALOR, 0)
        .unwrap()
        .with_wings_story(wings, &keys);
    assert_eq!(older.mission(&keys), PRELUDE_TO_A_STORM);
    let back = older.with_nation_story(n, &keys);
    assert_eq!(back, p);
    // Only onto Prelude to a Storm at status 0.
    let elsewhere = Progress::wings_seed(THE_BATTLE_OF_XARCABARD, 0).unwrap();
    assert_eq!(elsewhere.with_nation_story(n, &keys), elsewhere);
    // An unknown mission or status is refused.
    let mut bad = n;
    bad[0] = LAST_KNOWN + 1;
    assert_eq!(older.with_nation_story(bad, &keys), older);
    bad = n;
    bad[1] = 5;
    assert_eq!(older.with_nation_story(bad, &keys), older);
    // Prelude to a Storm past status 0 rides there too.
    let p = Progress::wings_seed(PRELUDE_TO_A_STORM, 1).unwrap();
    assert_eq!(p.storm_story(), Some([PRELUDE_TO_A_STORM, 1, 0, 0]));
    assert_eq!(p.wings_story().unwrap()[..2], [LAST_WINGS, 0]);
}

#[test]
fn the_storm_scenes_are_xarcabards() {
    let all = storm_scenes();
    // Missions 38 to 54's follow (`epilogue`).
    let s = &all[..19];
    assert_eq!(all[19..], epilogue_scenes());
    // re906: and missions 33-36's nine (Castle Zvahl Baileys [S], Xarcabard
    // [S], Sauromugue Champaign [S]).
    // And mission 37's two (the Throne Room [S]).
    assert!(s[..8].iter().all(|(z, _, _)| *z == XARCABARD_S));
    assert!(s[17..].iter().all(|(z, _, _)| *z == THRONE_ROOM_S));
    assert!(s[8..17].iter().all(|(z, _, _)| [
        CASTLE_ZVAHL_BAILEYS_S,
        XARCABARD_S,
        SAUROMUGUE_CHAMPAIGN_S
    ]
    .contains(z)));
    assert_eq!(PRELUDE_REWARDS.map(|i| i as u32), [4145, 4174, 4175]);
}

/// re906 (after re905): missions 33-36 in Castle Zvahl Baileys [S],
/// Xarcabard [S] and Sauromugue Champaign [S]; mission 37 is the Throne
/// Room [S]'s (`dusk`).
#[test]
fn into_the_beasts_maw_to_fall_of_the_hawk() {
    let keys = keys();
    let mut p = Progress::wings_seed(INTO_THE_BEASTS_MAW, 0).unwrap();
    let z = CASTLE_ZVAHL_BAILEYS_S;
    assert_eq!(p.storm_rally(&keys, PECULIAR_GLINT), None);
    assert_eq!(
        p.arrive(&keys, Some(XARCABARD_S), z).unwrap().event,
        MAW_ARRIVAL
    );
    let s = p.storm_rally(&keys, PECULIAR_GLINT).unwrap();
    assert_eq!(
        (s.event, s.params, s.reenter),
        (MAW_GLINT, Some(MAW_GLINT_PARAMS), Some(MAW_REENTRY))
    );
    let s = p.arrive(&keys, Some(z), z).unwrap();
    assert_eq!((s.event, s.reenter), (MAW_SECOND, Some(MAW_REENTRY)));
    let s = p.arrive(&keys, Some(z), z).unwrap();
    assert_eq!(s.event, MAW_FLARE);
    assert!(p.mission_key_items(&keys).contains(&DISTRESS_FLARE));
    p.validate(&keys).unwrap();
    assert_eq!(p.storm_rally(&keys, ORNATE_BLOCK), None, "flare held");
    let s = p.storm_rally(&keys, PECULIAR_GLINT).unwrap();
    assert_eq!(s.passage, Some(crate::gate_passages::MAW_GLINT_INDEX));
    assert!(p.storm_battle_wanted(&keys, INTO_THE_BEASTS_MAW));
    p.spend_flare();
    p.validate(&keys).unwrap();
    let mut lost = p;
    let s = lost.storm_rally(&keys, ORNATE_BLOCK).unwrap();
    assert_eq!(
        (s.event, s.params),
        (MAW_FLARE_AGAIN, Some(MAW_FLARE_AGAIN_PARAMS))
    );
    assert!(p.storm_battle_won(&keys, INTO_THE_BEASTS_MAW, 12));
    assert_eq!((p.status, p.option), (5, 0));
    assert_eq!(
        p.nation_story().unwrap()[..4],
        [INTO_THE_BEASTS_MAW, 5, 0, 0]
    );
    let s = p
        .arrive(&keys, Some(crate::gate_passages::GHOYUS_REVERIE), z)
        .unwrap();
    assert_eq!(
        (s.event, s.completed),
        (MAW_DONE, Some(INTO_THE_BEASTS_MAW))
    );
    // 34: Rally Point: Red's 24.
    let s = p.storm_rally(&keys, RALLY_POINT_RED).unwrap();
    assert_eq!(
        (s.event, s.params, s.completed),
        (
            HUNTER_RALLY,
            Some(HUNTER_RALLY_PARAMS),
            Some(THE_HUNTER_ENSNARED)
        )
    );
    // 35: the Bulwark Gate's 10.
    let s = p.bulwark_gate(&keys).unwrap();
    assert_eq!(
        (s.event, s.params, s.completed),
        (LION_GATE, Some(LION_GATE_PARAMS), Some(FLIGHT_OF_THE_LION))
    );
    // 36: any arrival in Castle Zvahl Baileys [S] plays 4.
    assert!(p.arrive(&keys, Some(XARCABARD_S), XARCABARD_S).is_none());
    let s = p.arrive(&keys, Some(XARCABARD_S), z).unwrap();
    assert_eq!(
        (s.event, s.completed),
        (HAWK_ARRIVAL, Some(FALL_OF_THE_HAWK))
    );
    // 37 is current, in the Throne Room [S] (`dusk`).
    assert_eq!(p.mission(&keys), DARKNESS_DESCENDS);
    assert_eq!(
        p.storm_rally(&keys, RALLY_POINT_RED).unwrap().page,
        dusk_text::THRONE_ROOM_AHEAD
    );
    assert_eq!(mission_name(DARKNESS_DESCENDS), Some("Darkness Descends"));
    p.validate(&keys).unwrap();
    // The nation entry holds it; v127-v133 see Prelude to a Storm.
    assert_eq!(p.wings_story().unwrap()[..2], [LAST_WINGS, 0]);
    assert_eq!(p.nation_story().unwrap()[..4], [DARKNESS_DESCENDS, 0, 0, 0]);
}
