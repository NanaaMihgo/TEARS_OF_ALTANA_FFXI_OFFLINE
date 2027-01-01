//! Every key item a character holds, from every record that keeps one.
//!
//! Key items live in many places: the engine's own list
//! (`crate::key_items`), the quest ledger, each story's record, the guilds,
//! Dynamis, Abyssea, the battlefield passes, and the San d'Oria missions,
//! which keep them as a stage. [`all`] is the one place that gathers them;
//! the Key Items window shows nothing else. A new record that keeps key
//! items is added here and to this module's test.
use crate::authority::State;
use crate::nation_mission::Id as Mission;

/// One key item held: its number in the install's list where the engine
/// knows it (the install's name and text are then used), and the engine's
/// name for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: Option<u16>,
    pub name: String,
}

/// Every key item `s` holds. One that stands in two records may come twice:
/// the reader drops the second by its shown name.
pub fn all(s: &State) -> Vec<Held> {
    let mut out: Vec<Held> = Vec::new();
    let mut named = |names: Vec<&'static str>| {
        out.extend(names.into_iter().map(|n| Held {
            id: None,
            name: n.into(),
        }));
    };
    named(s.key_items.held().map(|k| k.label()).collect());
    named(s.nation_mission.appointment_keys());
    named(s.nation_mission.magicite_keys());
    named(s.nation_mission.infiltrate_keys());
    named(s.nation_mission.feiyin_keys());
    named(s.nation_mission.shadow_keys());
    named(s.royal_mission.keys());
    named(s.wotg.mission_key_items(&s.key_items));
    let war = s.wotg.quests();
    named(war.keys().map(|k| k.label()).collect());
    named(war.valor_keys());
    named(war.nation_keys());
    named(war.heroes_keys());
    named(s.soa.mission_key_items());
    named(
        crate::soa::Key::ALL
            .into_iter()
            .filter(|k| s.soa.has(*k))
            .map(|k| k.name())
            .collect(),
    );
    for (held, name) in [
        (s.rank_seven.has_tablet(), "Ancient San d'Orian tablet"),
        (s.kazham.has_pass(), "Airship pass for Kazham"),
        (war.mine_shaft_key(), "Mine Shaft Key"),
        (war.shelter_key(), "Number Eight Shelter Key"),
        (war.warmachine_body(), "Orcish Warmachine Body"),
        (s.soa.dinner_invitation(), "Dinner Invitation"),
        (s.dynamis.vial(), "Vial of Shrouded Sand"),
        (s.dynamis.hourglass(), "Prismatic Hourglass"),
    ] {
        if held {
            named(vec![name]);
        }
    }
    named(
        (1..=10)
            .filter(|b| s.dynamis.beaten(*b))
            .filter_map(crate::dynamis_spawns::win_key_item)
            .collect(),
    );
    for q in &crate::trust::QUESTS {
        match s.trust.status(q.nation) {
            crate::trust::Status::Available => {}
            crate::trust::Status::Accepted => named(vec![q.card]),
            crate::trust::Status::Completed => named(vec![q.permit]),
        }
    }
    let limit = &s.limit_break;
    // Each limit quest's key items are handed in as it ends; the Crimson
    // orb stays.
    if !limit.mountains.completed() {
        named(
            (0..3)
                .filter(|i| limit.mountains.has(*i))
                .map(|i| crate::limit_break::mountains::NAMES[i])
                .collect(),
        );
    }
    if !limit.crests.completed() {
        named(
            (0..3)
                .filter(|i| limit.crests.has(*i))
                .map(|i| crate::limit_break::crests::NAMES[i])
                .collect(),
        );
    }
    named(limit.crests.orb().into_iter().collect());
    if !limit.clouds.completed() {
        named(
            (0..4)
                .filter(|i| limit.clouds.has(*i))
                .map(|i| crate::limit_break::clouds::STONES[i])
                .collect(),
        );
    }
    named(
        (0..crate::znm::SEALS as u8)
            .filter(|n| s.side.znm.seal(*n))
            .map(|n| crate::znm::SEAL_NAMES[usize::from(n)])
            .collect(),
    );

    // Those with a number of their own.
    let mut numbered = |id: u16, name: String| out.push(Held { id: Some(id), name });
    for k in s.quest_log.keys() {
        numbered(k, crate::quest_log::key_item_name(k));
    }
    for k in s.acp.keys() {
        numbered(k, crate::acp::key_item_name(k).into());
    }
    for k in crate::crafting::guild_key_items() {
        if s.crafts.extra.has_key(k.id) {
            numbered(k.id, k.name.clone());
        }
    }
    for p in s.side.enm.passes() {
        numbered(p.key_item, p.name.into());
    }
    for (id, name) in san_doria(s) {
        numbered(id, name.into());
    }
    for id in s.finale.key_items() {
        numbered(id, finale_name(id).into());
    }
    let stones = s.abyssea.stones();
    if stones > 0 {
        // The client has one key item for each count held.
        numbered(
            TRAVERSER_STONE + u16::from(stones.min(6)) - 1,
            format!("{} ({stones})", crate::abyssea::stones_name(stones)),
        );
    }
    for (bit, id) in LUNAR_ABYSSITES {
        if s.abyssea.lunar_bits() & bit != 0 {
            numbered(id, "Lunar Abyssite".into());
        }
    }
    for a in s.abyssea.held_atma() {
        numbered(a.key_item, a.name.into());
    }
    out
}

/// The first of the six Traverser Stone key items (LandSandBoat's
/// `xi.ki.TRAVERSER_STONE1`).
const TRAVERSER_STONE: u16 = 1271;
/// The Lunar Abyssites by the record's bits.
const LUNAR_ABYSSITES: [(u8, u16); 3] = [
    (0b001, 1439),
    (0b010, crate::abyssea::LUNAR_ABYSSITE2),
    (0b100, crate::abyssea::LUNAR_ABYSSITE3),
];

/// The early San d'Oria missions keep their key items as a stage: what is
/// held at each (LandSandBoat's numbers and hand-overs).
fn san_doria(s: &State) -> Vec<(u16, &'static str)> {
    let m = s.nation_mission;
    let (stage, route) = (m.stage(), m.journey_route());
    match m.active() {
        // All three Orcs beaten, the children not freed yet.
        Some(Mission::SaveTheChildren) if stage & 28 == 28 && stage & 32 == 0 => {
            vec![(157, "Orcish hut key")]
        }
        Some(Mission::RescueDrill) if stage >= 5 => vec![(65, "Rescue training certificate")],
        Some(Mission::DavoiReport) if stage == 2 => vec![(103, "Lost document")],
        Some(Mission::DavoiReport) if stage >= 3 => {
            vec![(44, "Temple Knights' Davoi report")]
        }
        Some(Mission::JourneyAbroad) => match (stage, route) {
            (1, _) => vec![(5, "Letter to the consuls")],
            (3, 2) => vec![(32, "Shield offering")],
            (9..=13, 1) => vec![(34, "Dark key")],
            (14, _) => vec![(13, "Kindred crest")],
            (15, _) => vec![(29, "Kindred report")],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn finale_name(id: u16) -> &'static str {
    match id {
        288 => "Drops of Amnio",
        284 => "Crystal dowser",
        285..=287 => "Piece of a broken key",
        481 => "Figure of Leviathan",
        482 => "Figure of Garuda",
        _ => "Figure of Titan",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::journal::tests::state;

    fn names(change: impl FnOnce(&mut State)) -> Vec<String> {
        let mut s = state();
        change(&mut s);
        all(&s).into_iter().map(|h| h.name).collect()
    }

    /// One key item (at least) from every record that keeps any.
    #[test]
    fn every_record_that_keeps_key_items_is_read() {
        use crate::nation_mission as nm;
        assert_eq!(names(|_| {}), Vec::<String>::new());
        let has = |list: &[String], want: &[&str]| {
            for w in want {
                assert!(list.iter().any(|n| n == w), "{w} is not in {list:?}");
            }
        };
        // The engine's own list: every one of them.
        let own = crate::key_items::KeyItem::ALL;
        let list = names(|s| {
            for k in own {
                s.key_items.grant(k);
            }
        });
        for k in own {
            has(&list, &[k.label()]);
        }
        // The San d'Oria missions: lasting key items, then the stages.
        has(
            &names(|s| s.nation_mission = nm::Progress::with_every_access()),
            &[
                "Delkfutt key",
                "Crest of Davoi",
                "Airship pass",
                "Shadow fragment",
            ],
        );
        use nm::Id;
        for (id, stage, route, want) in [
            (Id::SaveTheChildren, 1 | 2 | 28, 0, "Orcish hut key"),
            (Id::RescueDrill, 5, 0, "Rescue training certificate"),
            (Id::DavoiReport, 2, 0, "Lost document"),
            (Id::DavoiReport, 3, 0, "Temple Knights' Davoi report"),
            (Id::JourneyAbroad, 1, 0, "Letter to the consuls"),
            (Id::JourneyAbroad, 3, 2, "Shield offering"),
            (Id::JourneyAbroad, 10, 1, "Dark key"),
            (Id::JourneyAbroad, 14, 1, "Kindred crest"),
            (Id::JourneyAbroad, 15, 2, "Kindred report"),
            (Id::InfiltrateDavoi, 2, 0, "Royal Knights' Davoi Report"),
            (Id::AppointmentToJeuno, 2, 0, "Letter to the Ambassador"),
            (Id::Magicite, 3, 0, "Silver bell"),
            (Id::RuinsOfFeiYin, 2, 0, "New Fei'Yin Seal"),
            (Id::RuinsOfFeiYin, 4, 0, "Burnt Seal"),
        ] {
            let list = names(|s| s.nation_mission = nm::Progress::at_stage(id, stage, route));
            has(&list, &[want]);
        }
        has(
            &names(|s| s.royal_mission = nm::royal::Progress::with_every_key()),
            &["Dreamrose", "Piece of paper", "Ancient San d'Orian book"],
        );
        has(
            &names(|s| s.rank_seven = nm::rank_seven::Progress::with_every_key()),
            &["Ancient San d'Orian tablet"],
        );
        let list = names(|s| s.finale = nm::finale::Progress::with_every_key());
        has(
            &list,
            &[
                "Drops of Amnio",
                "Crystal dowser",
                "Piece of a broken key",
                "Figure of Leviathan",
                "Figure of Garuda",
                "Figure of Titan",
            ],
        );
        assert_eq!(list.len(), 8);
        has(
            &names(|s| s.kazham = crate::kazham::Book::with_pass()),
            &["Airship pass for Kazham"],
        );
        // The level limit's quests.
        has(
            &names(|s| s.limit_break = crate::limit_break::carrying_fixture_progress()),
            &[
                "Round Frigicite",
                "Orcish crest",
                "Crimson orb",
                "Smiling stone",
            ],
        );
        // Handed in, all but the orb are gone.
        let list = names(|s| s.limit_break = crate::limit_break::completed_fixture_progress());
        assert_eq!(list, ["Crimson orb"]);
        // The quest ledger, what its quests lend included.
        let rhapsody = crate::rov::RHAPSODY_IN_WHITE;
        has(
            &names(|s| assert!(s.quest_log.give_key(rhapsody))),
            &["Rhapsody in White"],
        );
        // The expansions.
        has(
            &names(|s| s.acp = crate::acp::Record::with_every_key()),
            &["Seedspall Roseum", "Mark of Seed"],
        );
        has(
            &names(|s| {
                s.key_items
                    .grant(crate::key_items::KeyItem::PureWhiteFeather);
                s.wotg = crate::wotg::Progress::wings_seed(13, 0).unwrap();
            }),
            &[crate::wotg::HATCH_KEY],
        );
        use crate::crystal_war as cw;
        for (quest, n, want) in [
            (cw::PERILS_OF_THE_GRIFFON, 1, cw::WARMACHINE_BODY),
            (cw::IN_A_HAZE_OF_GLORY, 0, cw::SHELTER_KEY_NAME),
            (cw::LIGHT_IN_THE_DARKNESS, 3, cw::MINE_SHAFT_KEY),
        ] {
            let list = names(|s| s.wotg = crate::wotg::Progress::story_seed(quest, n).unwrap());
            has(&list, &[want]);
        }
        let war = |f: &dyn Fn(cw::Log) -> cw::Log| {
            names(|s| {
                s.wotg = crate::wotg::Progress::wings_seed(13, 0).unwrap();
                *s.wotg.quests_mut() = f(s.wotg.quests());
            })
        };
        let list = war(&|mut log| {
            for k in cw::Key::ALL {
                log.grant(k);
            }
            log
        });
        for k in cw::Key::ALL {
            has(&list, &[k.label()]);
        }
        has(
            &war(&|log| log.valor_seed(cw::THE_PRICE_OF_VALOR, 2).unwrap()),
            &["Biscuit a la Rholont"],
        );
        has(
            &war(&|log| log.nation_seed(cw::HONOR_UNDER_FIRE, 3).unwrap()),
            &[cw::FLARE_GRENADE],
        );
        has(
            &war(&|mut log| {
                log.begin(cw::SONGBIRDS_IN_A_SNOWSTORM);
                log.complete(cw::SONGBIRDS_IN_A_SNOWSTORM);
                log
            }),
            &[cw::LANCE_FISH],
        );
        let list = names(|s| {
            s.soa = crate::soa::Record::adoulin_seed(crate::soa::MEETING_OF_THE_MINDS).unwrap();
        });
        has(
            &list,
            &["Geomagnetron", "Pioneer's Badge", "Dinner Invitation"],
        );
        let list = names(|s| {
            s.soa =
                crate::soa::Record::adoulin_seed(*crate::soa::MISSIONS.last().unwrap()).unwrap();
        });
        has(&list, &["Box of Adoulinian Tomatoes"]);
        // Alter egos: the card while its quest runs, then the permit.
        for (status, pick) in [
            (crate::trust::Status::Accepted, 0),
            (crate::trust::Status::Completed, 1),
        ] {
            let list = names(|s| s.trust.quests = [status; 3]);
            for q in &crate::trust::QUESTS {
                has(&list, &[[q.card, q.permit][pick]]);
            }
        }
        // Dynamis, Abyssea, the guilds, the battlefields and the seals.
        let list = names(|s| {
            s.dynamis.unlock();
            s.dynamis.take_vial();
            s.dynamis.take_hourglass();
            s.dynamis.beat(1);
        });
        has(
            &list,
            &[
                "Vial of Shrouded Sand",
                "Prismatic Hourglass",
                "Hydra Corps Command Scepter",
            ],
        );
        let list = names(|s| {
            s.abyssea.journey_arrived();
            s.abyssea.journey_done();
            s.abyssea.gain_lunar();
            s.abyssea.gain_lunar_key(crate::abyssea::LUNAR_ABYSSITE3);
            s.abyssea.gain_atma(1);
        });
        has(&list, &["Traverser Stone (1)", "Lunar Abyssite"]);
        has(&list, &[crate::abyssea_atma::atma(1).unwrap().name]);
        let card = &crate::crafting::guild_key_items()[0];
        has(
            &names(|s| assert!(s.crafts.extra.grant_key(card.id))),
            &[&card.name],
        );
        has(
            &names(|s| assert!(s.side.enm.give(0))),
            &["Censer of Abandonment"],
        );
        has(&names(|s| s.side.znm.seals = 1), &["Maroon seal"]);
    }
}
