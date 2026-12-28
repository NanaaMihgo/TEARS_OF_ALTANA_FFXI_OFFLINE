//! Rhapsodies of Vana'diel in the authority: the arrival scenes, the
//! speakers and markers, the answers that settle a step, the called
//! monsters, the trigger areas and the record on the checkpoint.
use super::*;
use crate::collision::CollisionWorld;
use crate::rov::{self as r, Log};

/// An area of `zone` on a wide flat floor at the height of `at` (engine
/// frame), the character standing beside it.
fn host(zone: u16, at: Vec3) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let spawn = at + Vec3::new(0., 0., 3.);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let (x, y, z) = (at.x, at.y, at.z);
    Authority::new_area(
        CollisionWorld::new([
            [
                [x - 300., y, z - 300.],
                [x + 300., y, z + 300.],
                [x + 300., y, z - 300.],
            ],
            [
                [x - 300., y, z - 300.],
                [x - 300., y, z + 300.],
                [x + 300., y, z + 300.],
            ],
        ]),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap()
}

/// A Warrior at `level`.
fn career(level: u8) -> crate::jobs::Career {
    use crate::jobs::{Career, Job};
    let mut c =
        Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
            .unwrap();
    let curve = crate::campaign::progression().unwrap();
    let rules = crate::job_content::rules_for(c).unwrap();
    c.award(curve.threshold(level.min(15)).unwrap(), rules)
        .unwrap();
    c
}

/// The line's record and key items, at `mission` on `path`.
fn at(zone: u16, spot: Vec3, mission: u8, path: u8) -> Authority {
    let mut h = host(zone, spot);
    h.state.as_mut().rov = r::Record::at(mission, path);
    h
}

/// Talks to `actor`: the event it named on the maw channel (zone, event),
/// checking a fresh serial.
fn talk_event(h: &mut Authority, actor: u32) -> Option<(u16, u16)> {
    let before = h.state.maw_event.map(|m| m.2);
    assert!(
        rov_actions::talk(h.state.as_mut(), actor),
        "{actor:#010x} did not answer"
    );
    let after = h.state.maw_event;
    if after.map(|m| m.2) == before {
        return None;
    }
    let (zone, event, serial, _) = after.unwrap();
    assert_eq!(serial, before.map_or(1, |s| s + 1));
    Some((zone, event))
}

fn lines(h: &Authority) -> Vec<Log> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Rhapsodies(l) => Some(l),
            _ => None,
        })
        .collect()
}

/// The first missions: the town arrival at level 3, Mhaura's arrival, Numi
/// Adaligo's offer settled by its answer, the dewdrops, Tonasav's passage to
/// Norg and the Oaken Door.
#[test]
fn the_opening_missions_walk_from_a_town_to_norg() {
    let mut low = host(230, Vec3::ZERO);
    low.state.as_mut().career = career(2);
    assert!(!low.rov_arrival(Some(231)));
    let mut town = host(230, Vec3::ZERO);
    town.state.as_mut().career = career(3);
    assert!(town.rov_arrival(Some(231)));
    assert_eq!(town.state.maw_event.map(|m| (m.0, m.1)), Some((230, 30035)));
    assert_eq!(town.state.rov.mission(), r::RESONANCE);
    assert!(lines(&town).contains(&Log::Completed(r::RHAPSODIES)));
    assert!(!town.rov_arrival(Some(231)));

    let mut mhaura = host(r::MHAURA, Vec3::ZERO);
    mhaura.state.as_mut().rov = town.state.rov;
    assert!(mhaura.rov_arrival(None));
    assert_eq!(mhaura.state.maw_event.map(|m| m.1), Some(368));
    assert_eq!(mhaura.state.rov.path(), 2);

    // Numi Adaligo's offer: another answer brings the step back.
    assert_eq!(talk_event(&mut mhaura, r::NUMI_ADALIGO), Some((249, 50)));
    assert_eq!(mhaura.state.rov.mission(), r::SET_FREE);
    assert!(event_answer_actions::answer(
        mhaura.state.as_mut(),
        249,
        50,
        true,
        0,
        300
    ));
    assert_eq!(mhaura.state.rov.mission(), r::EMISSARY);
    assert_eq!(talk_event(&mut mhaura, r::NUMI_ADALIGO), Some((249, 50)));
    assert!(event_answer_actions::answer(
        mhaura.state.as_mut(),
        249,
        50,
        true,
        1,
        300
    ));
    assert_eq!(mhaura.state.rov.mission(), r::SET_FREE);
    assert!(lines(&mhaura).contains(&Log::Completed(r::EMISSARY)));

    // Set Free: the hint without the dewdrops, the trade with three.
    assert_eq!(talk_event(&mut mhaura, r::EKOKOKO), Some((249, 373)));
    let s = mhaura.state.as_mut();
    assert!(s.craft_give(r::MANDRAGORA_DEWDROP, 3));
    assert_eq!(talk_event(&mut mhaura, r::EKOKOKO), Some((249, 370)));
    assert_eq!(mhaura.state.craft_held(r::MANDRAGORA_DEWDROP), 0);
    assert_eq!(mhaura.state.rov.mission(), r::THE_BEGINNING);
    // Support jobs are locked: Gilgamesh's letter.
    assert!(mhaura
        .state
        .quest_log
        .has_key(r::GILGAMESHS_INTRODUCTORY_LETTER));

    // The Beginning: Tonasav's answer 1 sends the character to Norg.
    assert_eq!(talk_event(&mut mhaura, r::TONASAV), Some((249, 371)));
    assert!(mhaura.state.warp_request.is_none());
    assert!(event_answer_actions::answer(
        mhaura.state.as_mut(),
        249,
        371,
        true,
        1,
        300
    ));
    let warp = mhaura.state.warp_request.unwrap();
    assert_eq!(
        crate::warp_network::destination(warp.key)
            .unwrap()
            .arrival
            .zone,
        r::NORG
    );
    assert_eq!(warp.fee, 0);

    // Norg's Oaken Door stands at its spot and plays 276.
    let mut norg = host(r::NORG, r::OAKEN_DOOR_AT);
    assert!(norg.state.npcs.iter().any(|n| n.id == r::OAKEN_DOOR));
    {
        let s = norg.state.as_mut();
        s.rov = mhaura.state.rov;
        s.quest_log = mhaura.state.quest_log;
    }
    assert_eq!(talk_event(&mut norg, r::HEILLAL), Some((252, 281)));
    assert_eq!(talk_event(&mut norg, r::OAKEN_DOOR), Some((252, 276)));
    assert!(norg.state.quest_log.has_key(r::REISENJIMA_SANCTORIUM_ORB));
    assert_eq!(norg.state.rov.mission(), r::FLAMES_OF_PRAYER);
    let checkpoint = norg.checkpoint();
    assert_eq!(checkpoint.rov, norg.state.rov);
}

/// The Lion's Roar: the Confluence calls Ophiotaurus once; his fall
/// completes the mission; a restore sends a called monster away.
#[test]
fn the_confluence_calls_ophiotaurus() {
    let mut h = at(
        r::QUFIM_ISLAND,
        r::UNDULATING_CONFLUENCE_AT,
        r::LIONS_ROAR,
        1,
    );
    assert!(h
        .state
        .npcs
        .iter()
        .any(|n| n.id == r::UNDULATING_CONFLUENCE));
    assert!(!rov_actions::up(&h.state, r::OPHIOTAURUS));
    assert_eq!(talk_event(&mut h, r::UNDULATING_CONFLUENCE), None);
    assert_eq!(h.state.rov_called, Some(r::OPHIOTAURUS));
    assert!(rov_actions::up(&h.state, r::OPHIOTAURUS));
    assert!(!rov_actions::talk(
        h.state.as_mut(),
        r::UNDULATING_CONFLUENCE
    ));
    let checkpoint = h.checkpoint();
    h.restore(checkpoint).unwrap();
    assert!(!rov_actions::up(&h.state, r::OPHIOTAURUS));
    assert!(rov_actions::talk(
        h.state.as_mut(),
        r::UNDULATING_CONFLUENCE
    ));
    // Another monster's fall changes nothing.
    rov_actions::defeated(h.state.as_mut(), r::SIREN);
    assert!(rov_actions::up(&h.state, r::OPHIOTAURUS));
    rov_actions::defeated(h.state.as_mut(), r::OPHIOTAURUS);
    assert_eq!(h.state.rov_called, None);
    assert_eq!(h.state.rov.mission(), r::EDDIES_OF_DESPAIR);
    assert!(lines(&h).contains(&Log::Completed(r::LIONS_ROAR)));
    // Eddies of Despair I: 64 carries the character to Escha - Zi'Tah
    // whatever the answer; its arrival there completes the mission.
    assert_eq!(
        talk_event(&mut h, r::UNDULATING_CONFLUENCE),
        Some((126, 64))
    );
    assert_eq!(h.state.rov.mission(), r::EDDIES_OF_DESPAIR);
    assert!(event_answer_actions::answer(
        h.state.as_mut(),
        126,
        64,
        true,
        0,
        300
    ));
    let warp = h.state.warp_request.unwrap();
    let d = crate::warp_network::destination(warp.key).unwrap();
    assert_eq!((d.arrival.zone, warp.fee), (r::ESCHA_ZITAH, 0));
    let mut escha = at(r::ESCHA_ZITAH, d.arrival.position, r::EDDIES_OF_DESPAIR, 2);
    assert!(escha.rov_arrival(Some(r::QUFIM_ISLAND)));
    assert_eq!(escha.state.maw_event.map(|m| (m.0, m.1)), Some((288, 1)));
    assert_eq!(escha.state.rov.mission(), r::LAND_AFTER_TIME);
}

/// Sacrifice: the Ornate Door's 27 carries the character to Grauberg [S]
/// on any answer; Somber Dreams' ??? calls Cetus as a quest monster, and
/// its conflux ??? carries the character into the Walk of Echoes on 99.
#[test]
fn the_walk_of_echoes_carries_the_line_on() {
    // Lilisette and Cait Sith are present from Wings of the Goddess's
    // seventh mission.
    let wings = crate::wotg::Progress::purple_seed(0).unwrap();
    let at = |zone, spot, m| {
        let mut h = at(zone, spot, m, 2);
        h.state.as_mut().wotg = wings;
        h
    };
    let mut h = at(r::WALK_OF_ECHOES, r::ORNATE_DOOR_AT, r::SACRIFICE);
    assert!(h.state.npcs.iter().any(|n| n.id == r::ORNATE_DOOR));
    assert_eq!(talk_event(&mut h, r::ORNATE_DOOR), Some((182, 27)));
    assert!(event_answer_actions::answer(
        h.state.as_mut(),
        182,
        27,
        true,
        0,
        300
    ));
    let warp = h.state.warp_request.unwrap();
    let d = crate::warp_network::destination(warp.key).unwrap();
    assert_eq!(d.arrival.zone, r::GRAUBERG_S);
    let mut g = at(r::GRAUBERG_S, d.arrival.position, r::SACRIFICE);
    g.state.as_mut().rov = h.state.rov;
    assert!(g.rov_arrival(Some(r::WALK_OF_ECHOES)));
    assert_eq!(g.state.maw_event.map(|m| m.1), Some(47));
    assert_eq!(g.state.rov.mission(), r::SOMBER_DREAMS);

    // Cetus, called by the ???, stands as a quest monster.
    let spot = crate::quest_spawns::spawn(r::CETUS).unwrap().at;
    let mut g = at(r::GRAUBERG_S, spot, r::SOMBER_DREAMS);
    assert!(g.state.npcs.iter().any(|n| n.id == r::QM_CETUS));
    assert_eq!(talk_event(&mut g, r::QM_CETUS), None);
    assert!(rov_actions::up(&g.state, r::CETUS));
    rov_actions::defeated(g.state.as_mut(), r::CETUS);
    assert!(lines(&g).contains(&Log::Fallen("Cetus")));
    assert_eq!(talk_event(&mut g, r::QM_CETUS), Some((89, 48)));
    assert_eq!(talk_event(&mut g, r::QM_CONFLUX), Some((89, 49)));
    assert!(event_answer_actions::answer(
        g.state.as_mut(),
        89,
        49,
        true,
        0,
        300
    ));
    assert!(g.state.warp_request.is_none());
    assert_eq!(talk_event(&mut g, r::QM_CONFLUX), Some((89, 49)));
    assert!(event_answer_actions::answer(
        g.state.as_mut(),
        89,
        49,
        true,
        99,
        300
    ));
    let warp = g.state.warp_request.unwrap();
    let d = crate::warp_network::destination(warp.key).unwrap();
    assert_eq!(d.arrival.zone, r::WALK_OF_ECHOES);
    let mut w = at(r::WALK_OF_ECHOES, d.arrival.position, r::SOMBER_DREAMS);
    w.state.as_mut().rov = g.state.rov;
    assert!(w.rov_arrival(Some(r::GRAUBERG_S)));
    assert_eq!(w.state.maw_event.map(|m| m.1), Some(28));
    assert_eq!(w.state.rov.mission(), r::OF_LIGHT_AND_DARKNESS);
    // Another answer brings the step back.
    assert!(event_answer_actions::answer(
        w.state.as_mut(),
        182,
        28,
        true,
        0,
        300
    ));
    assert_eq!(w.state.rov.mission(), r::SOMBER_DREAMS);
}

/// The Lost Avatar: Siren is called up and stands as a quest monster at
/// LandSandBoat's spot; after her fall the ??? plays 213.
#[test]
fn the_jungle_calls_siren() {
    let spot = crate::quest_spawns::spawn(r::SIREN).unwrap().at;
    let mut h = at(r::YUHTUNGA_JUNGLE, spot, r::LOST_AVATAR, 2);
    assert_eq!(talk_event(&mut h, r::JUNGLE_QM), None);
    h.summon_quest_spawns().unwrap();
    assert!(h.state.quest_spawn_present(r::SIREN));
    rov_actions::defeated(h.state.as_mut(), r::SIREN);
    assert!(!rov_actions::up(&h.state, r::SIREN));
    assert_eq!(talk_event(&mut h, r::JUNGLE_QM), Some((123, 213)));
    assert!(h.state.quest_log.has_key(r::RHAPSODY_IN_AZURE));
    assert_eq!(h.state.rov.mission(), r::VOLTO_OSCURO);
}

/// A telepoint plays The Path Untraveled's scene (14 on La Theine Plateau)
/// and then A Land After Time's (15).
#[test]
fn the_telepoints_answer() {
    let t = r::TELEPOINTS[1];
    let mut h = at(t.zone, t.at, r::PATH_UNTRAVELED, 1);
    assert!(h.state.npcs.iter().any(|n| n.id == t.id));
    assert_eq!(talk_event(&mut h, t.id), Some((102, 14)));
    assert_eq!(h.state.rov.mission(), r::HEAVENS_DOOR);
    let npc = h.state.npcs.iter().find(|n| n.id == t.id).unwrap();
    assert_eq!(npc.pages, vec![r::text::TELEPOINT.to_owned()]);
    let mut h = at(t.zone, t.at, r::LAND_AFTER_TIME, 1);
    assert_eq!(talk_event(&mut h, t.id), Some((102, 15)));
    assert!(h.state.quest_log.has_key(r::RHAPSODY_IN_UMBER));
    // No Trust progress yet: Lion II's cipher waits for a Trust giver.
    let lion = crate::inventory::Item::CipherLionII;
    assert_eq!(h.state.inventory.count(lion), 0);
    // With Trust progress, the completion hands it over.
    let mut h = at(t.zone, t.at, r::LAND_AFTER_TIME, 1);
    h.state.as_mut().trust.quests[0] = crate::trust::Status::Completed;
    assert_eq!(talk_event(&mut h, t.id), Some((102, 15)));
    assert_eq!(h.state.inventory.count(lion), 1);
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Obtained: Cipher: Lion II."));
}

/// Ru'Lude Gardens' trigger area: before Chains of Promathia's A Vessel
/// Without a Captain, 10245 plays once; Whitegate's teahouse area plays
/// 168 from the second event table on the mission channel.
#[test]
fn the_trigger_areas_play_once() {
    let mut h = at(
        r::RULUDE_GARDENS,
        Vec3::new(0., 0., 50.),
        r::CRASHING_WAVES,
        1,
    );
    h.state.as_mut().player.position = Vec3::new(0., 0., 10.);
    rov_actions::area_tick(h.state.as_mut());
    assert!(h.state.maw_event.is_none());
    h.state.as_mut().player.position = Vec3::new(0., 0., 50.);
    rov_actions::area_tick(h.state.as_mut());
    assert_eq!(h.state.maw_event.map(|m| (m.0, m.1)), Some((243, 10245)));
    let serial = h.state.maw_event.unwrap().2;
    rov_actions::area_tick(h.state.as_mut());
    assert_eq!(h.state.maw_event.unwrap().2, serial);
    assert_eq!(h.state.rov.mission(), r::CRASHING_WAVES);

    let mut w = at(
        r::AHT_URHGAN_WHITEGATE,
        Vec3::new(80., 0., -130.),
        r::TAKE_WING,
        1,
    );
    w.state.as_mut().player.position = Vec3::new(80., 0., -130.);
    rov_actions::area_tick(w.state.as_mut());
    let cue = w.state.sandoria_event.unwrap();
    assert_eq!((cue.zone, cue.table, cue.event), (50, Some(1000), 168));
    assert_eq!(w.state.rov.mission(), r::PRIME_NUMBER);
}

/// Cauterize at a maw's ???: Cait Sith must be present (Wings of the
/// Goddess past Back to the Beginning).
#[test]
fn cauterize_waits_for_cait_sith() {
    let m = r::MAWS[0];
    let mut h = at(m.zone, m.at, r::CAUTERIZE, 1);
    assert!(h.state.npcs.iter().any(|n| n.id == m.id));
    // Wings of the Goddess not begun: Cait Sith is away.
    assert_eq!(talk_event(&mut h, m.id), None);
    assert_eq!(h.state.rov.mission(), r::CAUTERIZE);
}

/// 1-5 to 1-8 by the player's own commands (select, speak): the Oaken
/// Door's two scenes, a telepoint's and the Confluence's, with the hint of
/// each step; the door is silent once it has nothing more.
#[test]
fn the_door_the_telepoint_and_the_confluence_answer_interact() {
    let t = r::TELEPOINTS[0];
    let mut rov = r::Record::at(r::THE_BEGINNING, 1);
    let mut keys = crate::quest_log::Ledger::default();
    for (zone, at, actor, hint, event, then) in [
        (
            r::NORG,
            r::OAKEN_DOOR_AT,
            r::OAKEN_DOOR,
            "Oaken Door",
            276,
            r::FLAMES_OF_PRAYER,
        ),
        (
            r::NORG,
            r::OAKEN_DOOR_AT,
            r::OAKEN_DOOR,
            "Oaken Door",
            277,
            r::PATH_UNTRAVELED,
        ),
        (
            t.zone,
            t.at,
            t.id,
            "Shattered Telepoint",
            t.untraveled,
            r::HEAVENS_DOOR,
        ),
        (
            r::QUFIM_ISLAND,
            r::UNDULATING_CONFLUENCE_AT,
            r::UNDULATING_CONFLUENCE,
            "Undulating Confluence",
            63,
            r::LIONS_ROAR,
        ),
    ] {
        let mut h = host(zone, at);
        h.state.career = career(10);
        (h.state.rov, h.state.quest_log) = (rov, keys);
        assert!(r::journal(rov).unwrap().1.contains(hint));
        let door = h.state.npcs.iter().find(|n| n.id == actor).unwrap();
        h.state.player.position = door.position + Vec3::new(0., 0., 1.5);
        for command in [Command::SelectTarget(Some(actor)), Command::Interact] {
            let request = Request {
                sequence: h.next_sequence(),
                command,
            };
            assert!(
                h.receive(&request.encode().unwrap()).unwrap(),
                "{command:?}"
            );
        }
        assert_eq!(h.state.maw_event.map(|m| (m.0, m.1)), Some((zone, event)));
        assert_eq!(h.state.rov.mission(), then);
        (rov, keys) = (h.state.rov, h.state.quest_log);
    }
    assert!(keys.has_key(r::REISENJIMA_SANCTORIUM_ORB) && keys.has_key(r::RHAPSODY_IN_WHITE));
}

/// Temporary Farewells to Wisdom of Our Forefathers: Misareaux Coast's ???
/// names the dish by its answer and takes it; the Oaken Door; the Temple of
/// Uggalepih's Granite Door ends the carried line.
#[test]
fn iroha_is_fed_and_the_granite_door_ends_the_line() {
    let mut h = at(
        r::MISAREAUX_COAST,
        r::COAST_QM_AT,
        r::TEMPORARY_FAREWELLS,
        1,
    );
    assert!(h.state.npcs.iter().any(|n| n.id == r::COAST_QM));
    assert_eq!(talk_event(&mut h, r::COAST_QM), Some((25, 15)));
    // "Not yet" (0) leaves Brushing Up; the second dish keeps it.
    for (option, mission) in [(0, r::BRUSHING_UP), (2, r::KEEP_ON_GIVING)] {
        assert_eq!(talk_event(&mut h, r::COAST_QM), Some((25, 16)));
        assert!(event_answer_actions::answer(
            h.state.as_mut(),
            25,
            16,
            true,
            option,
            300
        ));
        assert_eq!(h.state.rov.mission(), mission);
    }
    assert_eq!(h.state.rov.asks(), Some(r::DISHES[1]));
    // Another dish does not do.
    assert!(h.state.as_mut().craft_give(r::DISHES[0].0, 1));
    assert_eq!(talk_event(&mut h, r::COAST_QM), Some((25, 19)));
    assert!(h.state.as_mut().craft_give(r::DISHES[1].0, 1));
    assert_eq!(talk_event(&mut h, r::COAST_QM), Some((25, 17)));
    assert_eq!(h.state.craft_held(r::DISHES[1].0), 0);
    assert_eq!(h.state.craft_held(r::DISHES[0].0), 1);
    assert_eq!(h.state.rov.mission(), r::PAST_IMPERFECT);
    let checkpoint = h.checkpoint();
    assert_eq!(checkpoint.rov, h.state.rov);

    // The temple's door stands at its spot; without the Zilart mission it
    // only says so.
    let mut t = at(
        r::TEMPLE_OF_UGGALEPIH,
        r::GRANITE_DOOR_AT,
        r::THE_CURSED_TEMPLE,
        1,
    );
    assert!(t.state.npcs.iter().any(|n| n.id == r::GRANITE_DOOR));
    assert_eq!(talk_event(&mut t, r::GRANITE_DOOR), None);
    t.state.as_mut().rov = r::Record::at(r::WISDOM_OF_OUR_FOREFATHERS, 1);
    assert_eq!(talk_event(&mut t, r::GRANITE_DOOR), Some((159, 94)));
    assert_eq!(t.state.rov.mission(), r::STOP);
    assert!(!rov_actions::talk(t.state.as_mut(), r::GRANITE_DOOR));
}
