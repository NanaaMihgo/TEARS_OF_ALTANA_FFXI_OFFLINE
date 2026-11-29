//! re870: tests of WotG missions 21-30 (`super`).
use super::*;

fn keys() -> KeyItems {
    let mut keys = KeyItems::default();
    keys.grant(KeyItem::PureWhiteFeather);
    keys
}
const EVERBLOOM_HOLLOW_ZONE: u16 = 86;
const RUHOTZ_SILVERMINES_ZONE: u16 = 93;

/// re870: the served steps of missions 21-30 are LandSandBoat's rows of
/// `content/lsb/wotg-steps.tsv`.
#[test]
fn wotg_steps_table_matches_the_served_constants() {
    let rows: Vec<Vec<&str>> = include_str!("../../content/lsb/wotg-steps.tsv")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| l.split('\t').collect())
        .collect();
    assert_eq!(rows.len(), 43);
    let id = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
    let ints = |s: &str| -> Vec<i32> {
        s.split(',')
            .map(|p| if p == "a" { 1 } else { p.parse().unwrap() })
            .collect()
    };
    let scenes = later_scenes();
    // re906: and the three trades' 133-135.
    assert_eq!(scenes.len(), 49);
    for r in &rows {
        assert_eq!(r.len(), 11, "{r:?}");
        assert_eq!(r[0], "wotg");
        let mission: u8 = r[1].parse().unwrap();
        let zone: u16 = r[2].parse().unwrap();
        let owned = (r[4] != "-").then(|| id(r[4]));
        let event: Option<u16> = (r[5] != "-").then(|| r[5].parse().unwrap());
        assert!(mission_name(mission).is_some());
        assert!((PROOF_OF_VALOR..PRELUDE_TO_A_STORM).contains(&mission));
        if r[8] != "-" {
            assert_eq!(r[8].parse::<u8>().unwrap(), mission + 1);
        }
        // Every event is a served scene with LandSandBoat's parameters.
        if let Some(e) = event {
            let s = scenes
                .iter()
                .find(|s| (s.0, s.1) == (zone, e))
                .unwrap_or_else(|| panic!("{r:?}"));
            if r[6] != "-" && r[6] != "item" && !r[6].contains("count") {
                let p = ints(r[6]);
                assert_eq!(s.2[..p.len()], p[..], "{r:?}");
            }
        }
        match (mission, r[3]) {
            (PROOF_OF_VALOR, name) => {
                let owned = owned.unwrap();
                assert!(
                    Progress::petition_actor(owned) || owned == RAUSTIGNE,
                    "{name}"
                );
                if let Some(s) = SIGNERS.iter().find(|s| s.0 == owned) {
                    assert_eq!(Some(s.1), event);
                    assert!(r[10].contains(&format!("bit {},", s.2)), "{r:?}");
                }
                if let Some(q) = QUIZZES.iter().find(|q| q.actor == owned) {
                    assert_eq!(Some(q.event), event);
                    assert!(r[10].contains(&format!("bit {};", q.bit)), "{r:?}");
                    let c: Vec<String> = q.replies.correct.iter().map(|c| c.to_string()).collect();
                    assert!(r[10].contains(&format!("correct {}", c.join(","))));
                    assert!(r[10].contains(&format!("reply at {}", q.replies.last)));
                }
            }
            (_, "Regal_Pawprints_8") => {
                assert_eq!(owned, Some(REGAL_PAWPRINTS_EIGHT.0));
                assert_eq!(Progress::pawprint_number(REGAL_PAWPRINTS_EIGHT.0), Some(8));
            }
            (_, "Regal_Pawprints_1") => assert_eq!(owned, Some(REGAL_PAWPRINTS[0].0)),
            (_, "Weathered_Gravestone") => assert_eq!(owned, Some(WEATHERED_GRAVESTONE)),
            (_, "Rally_Point_Red") => assert_eq!(owned, Some(RALLY_POINT_RED)),
            (_, "Halver") => assert_eq!(owned, Some(HALVER)),
            (_, "Raustigne") => assert_eq!(owned, Some(RAUSTIGNE)),
            (_, "Lion_Springs") => assert_eq!(owned, Some(LION_SPRINGS)),
            (_, "Bulwark_Gate") => assert_eq!(owned, Some(BULWARK_GATE)),
            (_, "zone-in" | "instance") => assert!(owned.is_none()),
            other => panic!("unserved row {other:?}"),
        }
    }
    // LandSandBoat's `setPos` points and rewards.
    assert_eq!(DANCERS_RETURN, ([-148.078, -61.320, -176.608], 32));
    assert_eq!(DISTORTER_RETURN, ([51.641, -41.230, 98.680], 0));
    assert_eq!(
        REWARDS.map(|(i, n)| (i as u32, n)),
        [(1711, 120), (747, 100), (2744, 81), (2705, 41), (2743, 30)]
    );
    assert_eq!(Item::Lilac as u32, 956);
    assert_eq!(quiz_replies(SOUTHERN_SAN_DORIA_S, 128).unwrap().last, 18);
    assert_eq!(quiz_replies(BEAUCEDINE_GLACIER_S, 128), None);
    assert_eq!(quiz_replies(SOUTHERN_SAN_DORIA_S, 148), None);
}

/// re870: mission 21's petition from nothing to Raustigne's reward.
#[test]
fn proof_of_valor_gathers_twenty_signatures() {
    let keys = keys();
    let mut p = Progress::wings_seed(PROOF_OF_VALOR, 0).unwrap();
    let none = |_: Item| false;
    assert_eq!(p.wings_story(), None);
    // Below twenty: Raustigne's two messages, once per zone.
    let s = p.raustigne(&keys).unwrap();
    assert_eq!(s.page, valor_text::MUST_GATHER);
    assert_eq!(s.log, [crate::battle::Kind::WingsPetition(0)]);
    assert!(p.raustigne(&keys).is_none());
    p.zoned();
    // The ten who sign once.
    for (n, (actor, event, _)) in SIGNERS.iter().copied().enumerate() {
        let s = p.petition_knight(&keys, actor, none).unwrap();
        assert_eq!((s.zone, s.event), (SOUTHERN_SAN_DORIA_S, event));
        assert_eq!(s.log, [crate::battle::Kind::WingsSignatures(n as u8 + 1)]);
        assert!(p.petition_knight(&keys, actor, none).is_none());
        p.validate(&keys).unwrap();
    }
    assert_eq!(p.signatures(), 10);
    // A quiz waits for its answer; a failed one signs nothing.
    let s = p.petition_knight(&keys, FAROUEL, none).unwrap();
    assert_eq!(s.event, 125);
    let a = s.answer.unwrap();
    assert_eq!(a, Answer::Signatures { bit: 10, count: 6 });
    assert!(p.settle(&keys, a, false, |_| true).log.is_empty());
    assert_eq!(p.signatures(), 10);
    assert_eq!(
        p.settle(&keys, a, true, |_| true).log,
        [crate::battle::Kind::WingsSignatures(16)]
    );
    assert!(p.petition_knight(&keys, FAROUEL, none).is_none());
    // Corseihaut's tally (ENGINE start 3): nine.
    let q = QUIZZES.iter().find(|q| q.actor == CORSEIHAUT).unwrap();
    assert_eq!(q.replies.award(), 9);
    // Coucheutand: his introduction, then the best Orcish item carried.
    let s = p.petition_knight(&keys, COUCHEUTAND, none).unwrap();
    assert_eq!(s.event, 132);
    assert_eq!(
        p.petition_knight(&keys, COUCHEUTAND, none).unwrap().event,
        142
    );
    let orc = |i: Item| matches!(i, Item::OrcHelmet | Item::OrcishAxe);
    let s = p.petition_knight(&keys, COUCHEUTAND, orc).unwrap();
    assert_eq!((s.event, s.take), (136, Some(Item::OrcHelmet)));
    assert_eq!(s.params.unwrap()[0], Item::OrcHelmet as i32);
    assert_eq!(p.signatures(), 26);
    assert!(p.petition_knight(&keys, COUCHEUTAND, orc).is_none());
    // The three trades the catalog cannot serve: their introductions.
    for (actor, first, again) in [
        (EUMIELLE, 131, 141),
        (HAUBERLIOND, 130, 140),
        (SABILIONT, 129, 139),
    ] {
        assert_eq!(p.petition_knight(&keys, actor, none).unwrap().event, first);
        assert_eq!(p.petition_knight(&keys, actor, none).unwrap().event, again);
    }
    // Rongelouts: 137, 143 once per zone; the Gnole Claw's 144 lost
    // leaves the RPS training (138) to win.
    assert_eq!(
        p.petition_knight(&keys, RONGELOUTS, none).unwrap().event,
        137
    );
    assert_eq!(
        p.petition_knight(&keys, RONGELOUTS, none).unwrap().event,
        143
    );
    assert!(p.petition_knight(&keys, RONGELOUTS, none).is_none());
    let claw = |i: Item| i == Item::GnoleClaw;
    let s = p.petition_knight(&keys, RONGELOUTS, claw).unwrap();
    assert_eq!(
        (s.event, s.take, s.answer),
        (CLAW_EVENT, Some(Item::GnoleClaw), Some(Answer::ClawTrade))
    );
    assert!(p
        .settle(&keys, Answer::ClawTrade, false, |_| true)
        .log
        .is_empty());
    let s = p.petition_knight(&keys, RONGELOUTS, none).unwrap();
    assert_eq!((s.event, s.params), (RPS_EVENT, Some(RPS_PARAMS)));
    p.settle(&keys, s.answer.unwrap(), true, |_| true);
    assert_eq!(p.signatures(), 61);
    p.validate(&keys).unwrap();
    // The progress rides in the wings entry; the deeper bytes hold Proof
    // of Valor at status 0 for v124/v125.
    let w = p.wings_story().unwrap();
    assert_eq!(p.deepest_story(), Some([PROOF_OF_VALOR, 0]));
    let v125 = Progress::wings_seed(PROOF_OF_VALOR, 0).unwrap();
    assert_eq!(v125.with_wings_story(w, &keys), p);
    assert_eq!(p.with_wings_story(w, &keys), p);
    let mut bad = w;
    bad[9] = 0x80;
    assert_eq!(v125.with_wings_story(bad, &keys), v125);
    // Twenty and more: 148; a declined petition waits for a zone.
    p.zoned();
    let s = p.raustigne(&keys).unwrap();
    assert_eq!(
        (s.event, s.answer),
        (PETITION_EVENT, Some(Answer::Petition))
    );
    assert_eq!(s.params.unwrap()[1], 61);
    p.settle(&keys, Answer::Petition, false, |_| true);
    assert!(p.raustigne(&keys).is_none());
    p.zoned();
    // A full bag keeps the mission; then the Square of Foulard (41+).
    let s = p.settle(&keys, Answer::Petition, true, |_| false);
    assert!(s.give.is_none() && s.completed.is_none());
    let s = p.settle(&keys, Answer::Petition, true, |_| true);
    assert_eq!(
        (s.give, s.completed),
        (Some(Item::SquareOfFoulard), Some(PROOF_OF_VALOR))
    );
    assert_eq!(
        (p.mission(&keys), p.signatures()),
        (A_SANGUINARY_PRELUDE, 0)
    );
    assert_eq!(Progress::petition_reward(29), None);
    assert_eq!(Progress::petition_reward(120), Some(Item::MolybdenumIngot));
    assert_eq!(Progress::petition_reward(81), Some(Item::AngelSkinOrb));
}

/// re870: missions 22-30 to Prelude to a Storm, and the layers.
#[test]
fn missions_twenty_two_to_thirty_ride_in_the_wings_entry() {
    let keys = keys();
    let none = Halphas::default();
    let mut p = Progress::wings_seed(A_SANGUINARY_PRELUDE, 0).unwrap();
    let s = p
        .arrive(&keys, Some(BEAUCEDINE_GLACIER_S), BEAUCEDINE_GLACIER_S)
        .unwrap();
    assert_eq!(
        (s.event, s.completed),
        (SANGUINARY_EVENT, Some(A_SANGUINARY_PRELUDE))
    );
    assert_eq!(p.mission_key_items(&keys).last(), Some(&AROMA_BUG));
    // 23: the eighth pawprint, then the battle with the bug.
    assert!(!p.bug_battle_wanted(&keys, DUNGEONS_AND_DANCERS));
    let s = p.pawprints_on(&keys, 8, none, 10).unwrap();
    assert_eq!(
        (s.event, s.params),
        (DANCERS_EVENT_PAWPRINT, Some(DANCERS_PAWPRINT_PARAMS))
    );
    assert!(p.bug_battle_wanted(&keys, DUNGEONS_AND_DANCERS));
    p.spend_bug(10);
    assert!(!p.mission_key_items(&keys).contains(&AROMA_BUG));
    assert!(p.bug_battle_entered(&keys, DUNGEONS_AND_DANCERS));
    // Lost: the first pawprint gives it again from the next day.
    assert!(p.pawprints_on(&keys, 1, none, 10).is_none());
    let s = p.pawprints_on(&keys, 1, none, 11).unwrap();
    assert_eq!((s.event, s.params), (AROMA_AGAIN, Some(AROMA_AGAIN_PARAMS)));
    assert!(p.bug_battle_wanted(&keys, DUNGEONS_AND_DANCERS));
    p.spend_bug(12);
    p.validate(&keys).unwrap();
    let w = p.wings_story().unwrap();
    assert_eq!(
        Progress::wings_seed(PROOF_OF_VALOR, 0)
            .unwrap()
            .with_wings_story(w, &keys),
        p
    );
    assert!(p.bug_battle_won(&keys, DUNGEONS_AND_DANCERS));
    assert_eq!(p.status(), 2);
    let s = p
        .arrive(&keys, Some(EVERBLOOM_HOLLOW_ZONE), BEAUCEDINE_GLACIER_S)
        .unwrap();
    assert_eq!(
        (s.event, s.completed),
        (DANCERS_DONE, Some(DUNGEONS_AND_DANCERS))
    );
    // 24: the Umbra Bug held at once.
    assert_eq!(p.mission_key_items(&keys).last(), Some(&UMBRA_BUG));
    assert!(p.bug_battle_wanted(&keys, DISTORTER_OF_TIME));
    p.spend_bug(20);
    assert!(p.bug_battle_won(&keys, DISTORTER_OF_TIME));
    let s = p
        .arrive(&keys, Some(RUHOTZ_SILVERMINES_ZONE), BEAUCEDINE_GLACIER_S)
        .unwrap();
    assert_eq!(
        (s.event, s.completed),
        (DISTORTER_DONE, Some(DISTORTER_OF_TIME))
    );
    // 25: Raustigne's 149.
    let s = p.raustigne(&keys).unwrap();
    assert_eq!(
        (s.event, s.completed),
        (WILL_EVENT, Some(THE_WILL_OF_THE_WORLD))
    );
    // 26 waits for its Crystal War gate.
    assert!(p.lion_springs(&keys).is_none());
    p.quests = p
        .quests
        .valor_seed(crate::crystal_war::BONDS_THAT_NEVER_DIE, 9)
        .unwrap();
    for q in [
        crate::crystal_war::SONGBIRDS_IN_A_SNOWSTORM,
        crate::crystal_war::BLOOD_OF_HEROES,
    ] {
        p.quests.begin(q);
        p.quests.complete(q);
    }
    let s = p.lion_springs(&keys).unwrap();
    assert_eq!((s.event, s.reenter), (FATE_DOOR, Some(QUEEN_REENTRY)));
    let s = p
        .arrive(&keys, Some(SOUTHERN_SAN_DORIA_S), SOUTHERN_SAN_DORIA_S)
        .unwrap();
    assert_eq!(
        (s.event, s.reenter, p.status()),
        (FATE_SECOND, Some(QUEEN_REENTRY), 2)
    );
    let s = p
        .arrive(&keys, Some(SOUTHERN_SAN_DORIA_S), SOUTHERN_SAN_DORIA_S)
        .unwrap();
    assert_eq!((s.event, s.completed), (FATE_DONE, Some(FATE_IN_HAZE)));
    // 27: the Bulwark Gate.
    let s = p.bulwark_gate(&keys).unwrap();
    assert_eq!(
        (s.event, s.params, s.completed),
        (SCENT_EVENT, Some(SCENT_PARAMS), Some(THE_SCENT_OF_BATTLE))
    );
    // 28: today's Southern San d'Oria from East Ronfaure, then Halver.
    assert!(p.halver(&keys).is_none());
    assert!(p.arrive(&keys, Some(100), SOUTHERN_SAN_DORIA).is_none());
    let s = p
        .arrive(&keys, Some(EAST_RONFAURE), SOUTHERN_SAN_DORIA)
        .unwrap();
    assert_eq!(s.event, ANOTHER_WORLD_ARRIVAL);
    assert!(p
        .arrive(&keys, Some(EAST_RONFAURE), SOUTHERN_SAN_DORIA)
        .is_none());
    let s = p.halver(&keys).unwrap();
    assert_eq!(
        (s.zone, s.event, s.completed),
        (CHATEAU_DORAGUILLE, HALVER_EVENT, Some(ANOTHER_WORLD))
    );
    // 29: the gravestone, then a Lilac.
    assert_eq!(p.gravestone(&keys, true).unwrap().event, GRAVESTONE_FIRST);
    assert!(p.gravestone(&keys, false).is_none());
    let s = p.gravestone(&keys, true).unwrap();
    assert_eq!(
        (s.event, s.take, s.completed),
        (GRAVESTONE_LILAC, Some(Item::Lilac), Some(A_HAWK_IN_REPOSE))
    );
    // 30: Xarcabard [S]'s arrival, then Rally Point: Red.
    assert!(p.rally_point(&keys).is_none());
    assert_eq!(
        p.arrive(&keys, Some(136), XARCABARD_S).unwrap().event,
        XARCABARD_ARRIVAL
    );
    assert!(p.arrive(&keys, Some(136), XARCABARD_S).is_none());
    let s = p.rally_point(&keys).unwrap();
    assert_eq!(
        (s.event, s.completed),
        (XARCABARD_RALLY, Some(THE_BATTLE_OF_XARCABARD))
    );
    assert_eq!(p.mission(&keys), PRELUDE_TO_A_STORM);
    assert_eq!(mission_name(PRELUDE_TO_A_STORM), Some("Prelude to a Storm"));
    p.validate(&keys).unwrap();
    // Every older layer's cap, and the wings entry back.
    assert_eq!(p.later_story(), Some([LAST_EXTRAS, 0]));
    assert_eq!(p.latest_story(), Some([LAST_LATER, 0]));
    assert_eq!(p.deepest_story(), Some([LAST_DEEPER, 0]));
    let v125 = Progress {
        mission: Some(LAST_DEEPER),
        status: 0,
        ..p
    };
    assert_eq!(v125.with_wings_story(p.wings_story().unwrap(), &keys), p);
    // Unknown missions and statuses are refused.
    let mut w = p.wings_story().unwrap();
    w[0] = LAST_KNOWN + 1;
    assert_eq!(v125.with_wings_story(w, &keys), v125);
    let mut w = p.wings_story().unwrap();
    w[1] = 1;
    assert_eq!(v125.with_wings_story(w, &keys), v125);
}
