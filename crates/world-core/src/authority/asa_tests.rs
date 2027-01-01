//! A Shantotto Ascension in the authority: the line walked from its
//! arrival scenes to the stop, each owned event named once in its own zone,
//! the Cloister primes called and defeated, the record on the checkpoint.
use super::*;
use crate::asa::{self as a, Log};
use crate::collision::CollisionWorld;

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

/// A Warrior at `level` (as the quest log's artifact tests build one).
fn career(level: u8) -> crate::jobs::Career {
    use crate::jobs::{Career, Job};
    let mut c =
        Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::Windurst)
            .unwrap();
    let curve = crate::campaign::progression().unwrap();
    let rules = crate::job_content::rules_for(c).unwrap();
    c.award(curve.threshold(level.min(15)).unwrap(), rules)
        .unwrap();
    c
}

/// The line's record, key items, gil and career carried into a new area
/// of `zone` (standing at `at`).
fn moved(from: &Authority, zone: u16, at: Vec3) -> Authority {
    let mut h = host(zone, at);
    let s = h.state.as_mut();
    s.asa = from.state.asa;
    s.quest_log = from.state.quest_log;
    s.wallet = from.state.wallet;
    s.career = from.state.career;
    h
}

/// Talks to `actor`: the event it named on the maw channel (zone, event),
/// checking a fresh serial (it plays once).
fn talk_event(h: &mut Authority, actor: u32) -> Option<(u16, u16)> {
    let before = h.state.maw_event.map(|m| m.2);
    assert!(
        asa_actions::talk(h.state.as_mut(), actor),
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
            crate::battle::Kind::Ascension(l) => Some(l),
            _ => None,
        })
        .collect()
}

/// Missions 1 to 4 from the arrival scenes to Trodden Snow's reward; the
/// line then stops at Enemy of the Empire (I).
#[test]
fn the_line_walks_from_windurst_to_the_stop() {
    // A Shantotto Ascension: level 10, walking in from Windurst Waters;
    // 510 plays, then 514 as it ends.
    let mut low = host(a::WINDURST_WALLS, Vec3::ZERO);
    low.state.as_mut().career = career(9);
    assert!(!low.asa_arrival(Some(a::WINDURST_WATERS), false));
    let mut walls = host(a::WINDURST_WALLS, Vec3::ZERO);
    walls.state.as_mut().career = career(10);
    assert!(!walls.asa_arrival(Some(a::PORT_WINDURST), false));
    assert!(walls.asa_arrival(Some(a::WINDURST_WATERS), false));
    let (zone, event, _, _) = walls.state.maw_event.unwrap();
    assert_eq!((zone, event), (239, 510));
    assert!(event_answer_actions::answer(
        walls.state.as_mut(),
        239,
        510,
        true,
        0,
        600
    ));
    let (zone, event, _, _) = walls.state.maw_event.unwrap();
    assert_eq!((zone, event), (239, 514));
    assert_eq!(walls.state.asa.mission(), a::BURGEONING_DREAD);
    assert!(lines(&walls).contains(&Log::Completed(a::ASCENSION)));
    // Once only.
    assert!(!walls.asa_arrival(Some(a::WINDURST_WOODS), false));

    // Burgeoning Dread: West Sarutabaruta from Port Windurst plays 63 with
    // the kit drawn.
    let mut west = moved(&walls, a::WEST_SARUTABARUTA, Vec3::ZERO);
    assert!(!west.asa_arrival(Some(a::WINDURST_WOODS), false));
    assert!(west.asa_arrival(Some(a::PORT_WINDURST), true));
    let (zone, event, _, params) = west.state.maw_event.unwrap();
    assert_eq!((zone, event), (115, 63));
    let kit = west.state.asa.kit().unwrap();
    assert_eq!(params.unwrap()[0], i32::from(kit));
    assert_eq!(west.state.asa.mission(), a::CURDLES_BLOOD);

    // That Which Curdles Blood: the three who know the recipe, each in
    // its own zone only.
    let mut port = moved(&west, a::PORT_WINDURST, Vec3::ZERO);
    assert!(!asa_actions::talk(port.state.as_mut(), a::FAULPIE));
    assert_eq!(talk_event(&mut port, a::KUROIDO_MOIDO), Some((240, 858)));
    let mut south = moved(&port, a::SOUTHERN_SAN_DORIA, Vec3::ZERO);
    assert_eq!(talk_event(&mut south, a::FAULPIE), Some((230, 944)));
    let mut mines = moved(&south, a::BASTOK_MINES, Vec3::ZERO);
    assert_eq!(talk_event(&mut mines, a::ABD_AL_RAZIQ), Some((234, 590)));
    assert_eq!(mines.state.maw_event.unwrap().3.unwrap()[0], i32::from(kit));

    // Trodden Snow stands on Qufim Island; it takes the named kit only.
    let mut qufim = moved(&mines, a::QUFIM_ISLAND, a::TRODDEN_SNOW_AT);
    assert!(qufim.state.npcs.iter().any(|n| n.id == a::TRODDEN_SNOW));
    assert!(!asa_actions::talk(qufim.state.as_mut(), a::TRODDEN_SNOW));
    let other = *a::KITS.iter().find(|k| **k != kit).unwrap();
    assert!(qufim.state.as_mut().craft_give(other, 1));
    assert!(!asa_actions::talk(qufim.state.as_mut(), a::TRODDEN_SNOW));
    assert!(qufim.state.as_mut().craft_give(kit, 1));
    assert_eq!(talk_event(&mut qufim, a::TRODDEN_SNOW), Some((126, 44)));
    assert_eq!(qufim.state.craft_held(kit), 0);
    assert_eq!(qufim.state.craft_held(other), 1);
    assert!(a::CLOISTERS
        .iter()
        .all(|c| qufim.state.quest_log.has_key(c.seal)));
    assert_eq!(qufim.state.asa.mission(), a::SUGAR_COATED_DIRECTIVE);

    // Sugar-Coated Directive: three Cloisters, each protocrystal refusing
    // its seal once, then calling its prime; after the prime's fall it
    // plays 2 and gives the counterseal.
    let mut record = qufim.state.asa;
    let mut keys = qufim.state.quest_log;
    for c in &a::CLOISTERS[..3] {
        // The protocrystal stands at its spot...
        let at_crystal = host(c.zone, c.at);
        assert!(at_crystal.state.npcs.iter().any(|n| n.id == c.protocrystal));
        // ... and the prime at the trial primes' spot (on a floor at its
        // height here).
        let spot = crate::quest_spawns::spawn(c.prime).unwrap().at;
        let mut h = host(c.zone, spot);
        {
            let s = h.state.as_mut();
            s.asa = record;
            s.quest_log = keys;
        }
        assert_eq!(talk_event(&mut h, c.protocrystal), None);
        assert_eq!(lines(&h).last(), Some(&Log::Refused(c.seal)));
        assert_eq!(talk_event(&mut h, c.protocrystal), None);
        assert_eq!(h.state.asa_called, Some(c.prime));
        // Called once: touching it again while it stands does nothing.
        assert!(!asa_actions::talk(h.state.as_mut(), c.protocrystal));
        // A pet that stands here goes on standing here, so a save still fits.
        let (scene, before) = {
            let a = h.state.area.as_ref().unwrap();
            (a.binding().scene, a.identity())
        };
        let jug = crate::beastmaster::JugId::CarrotBroth.definition().profile;
        let pet =
            crate::pets::Admission::called(crate::pets::Owner::Player, jug, 20, scene, before)
                .unwrap();
        h.state.pets.player_mut().admit(pet).unwrap();
        h.summon_quest_spawns().unwrap();
        assert!(h.state.quest_spawn_present(c.prime));
        let with = h.state.area.as_ref().unwrap().identity();
        assert_ne!(with, before);
        assert_eq!(h.state.pets.player().population(), with);
        h.dismiss_quest_spawns().unwrap();
        assert_eq!(h.state.pets.player().population(), before);
        h.state.pets.player_mut().retire();
        h.summon_quest_spawns().unwrap();
        asa_actions::defeated(h.state.as_mut(), c.prime);
        assert_eq!(h.state.asa_called, None);
        assert!(h.state.asa.won(asa_index(c)));
        assert_eq!(talk_event(&mut h, c.protocrystal), Some((c.zone, 2)));
        assert!(h.state.quest_log.has_key(c.counterseal));
        assert!(!h.state.quest_log.has_key(c.seal));
        assert!(!asa_actions::talk(h.state.as_mut(), c.protocrystal));
        record = h.state.asa;
        keys = h.state.quest_log;
    }
    // Another Cloister's prime does not answer this one's protocrystal.
    let c = a::CLOISTERS[3];
    let mut wrong = host(c.zone, c.at);
    wrong.state.as_mut().asa = record;
    assert!(!asa_actions::talk(
        wrong.state.as_mut(),
        a::CLOISTERS[0].protocrystal
    ));

    // Three counterseals at Trodden Snow: 45, 3,000 gil, the seals taken.
    let mut back = host(a::QUFIM_ISLAND, a::TRODDEN_SNOW_AT);
    {
        let s = back.state.as_mut();
        s.asa = record;
        s.quest_log = keys;
    }
    let gil = back.state.wallet.gil();
    assert_eq!(talk_event(&mut back, a::TRODDEN_SNOW), Some((126, 45)));
    assert_eq!(back.state.wallet.gil(), gil + 3_000);
    assert!(a::KEY_ITEMS
        .iter()
        .all(|k| !back.state.quest_log.has_key(*k)));
    assert_eq!(back.state.asa.mission(), a::ENEMY_OF_THE_EMPIRE_I);
    assert!(lines(&back).contains(&Log::Completed(a::SUGAR_COATED_DIRECTIVE)));
    assert!(!asa_actions::talk(back.state.as_mut(), a::TRODDEN_SNOW));

    // Enemy of the Empire (I): Andrause asks for three pictures and gives
    // the camera; each monster of the grotto counts as it is pictured.
    let mut norg = moved(&back, a::NORG, Vec3::ZERO);
    assert_eq!(talk_event(&mut norg, a::ANDRAUSE), Some((252, 237)));
    assert_eq!(norg.state.inventory.count(crate::znm::TRAPPER), 1);
    assert_eq!(
        norg.state.inventory.count(crate::znm::PLATE),
        crate::znm::PLATES
    );
    assert_eq!(talk_event(&mut norg, a::ANDRAUSE), Some((252, 238)));
    assert_eq!(norg.state.inventory.count(crate::znm::TRAPPER), 1);
    let tables = crate::lsb_mobs::tables().unwrap();
    for name in norg.state.asa.wanted().into_iter().flatten() {
        let own = name.replace(' ', "_");
        let id = crate::field_spawns::table()
            .unwrap()
            .iter()
            .find(|s| {
                s.lsb.and_then(|l| tables.spawn(l)).is_some_and(|p| {
                    p.zone == a::SEA_SERPENT_GROTTO && p.template.starts_with(own.as_str())
                })
            })
            .unwrap()
            .id;
        asa_actions::pictured(norg.state.as_mut(), id);
        assert!(lines(&norg).contains(&Log::Pictured(name)));
    }
    assert_eq!(norg.state.asa.wanted(), [None; 3]);
    assert_eq!(talk_event(&mut norg, a::ANDRAUSE), Some((252, 241)));
    assert!(norg.state.quest_log.has_key(a::BLACK_BOOK));
    assert_eq!(norg.state.asa.mission(), a::STOP);
    // The record rides the checkpoint.
    let checkpoint = back.checkpoint();
    assert_eq!(checkpoint.asa, back.state.asa);
}

fn asa_index(c: &a::Cloister) -> usize {
    a::CLOISTERS.iter().position(|x| x == c).unwrap()
}

/// A prime is up only while its protocrystal has called it and its fall
/// is wanted; a restore sends it away.
#[test]
fn a_prime_stands_only_while_called_and_wanted() {
    let c = a::CLOISTERS[0];
    let mut h = host(c.zone, c.at);
    // Not on the mission: the protocrystal is silent.
    assert!(!asa_actions::talk(h.state.as_mut(), c.protocrystal));
    let mut record = a::Record::default();
    let mut keys = crate::quest_log::Ledger::default();
    record
        .arrive(a::WINDURST_WALLS, Some(a::WINDURST_WOODS), 10, false, 0)
        .unwrap();
    record
        .arrive(a::WEST_SARUTABARUTA, Some(a::WINDURST_WATERS), 10, false, 0)
        .unwrap();
    record
        .talk(&mut keys, a::QUFIM_ISLAND, a::TRODDEN_SNOW, true)
        .unwrap();
    {
        let s = h.state.as_mut();
        s.asa = record;
        s.quest_log = keys;
    }
    assert!(!asa_actions::prime_up(&h.state, c.prime));
    assert!(asa_actions::talk(h.state.as_mut(), c.protocrystal));
    assert!(!asa_actions::prime_up(&h.state, c.prime));
    assert!(asa_actions::talk(h.state.as_mut(), c.protocrystal));
    assert!(asa_actions::prime_up(&h.state, c.prime));
    // Another monster's defeat changes nothing.
    asa_actions::defeated(h.state.as_mut(), a::CLOISTERS[1].prime);
    assert!(asa_actions::prime_up(&h.state, c.prime));
    let checkpoint = h.checkpoint();
    h.restore(checkpoint).unwrap();
    assert_eq!(h.state.asa_called, None);
    assert!(!asa_actions::prime_up(&h.state, c.prime));
}
