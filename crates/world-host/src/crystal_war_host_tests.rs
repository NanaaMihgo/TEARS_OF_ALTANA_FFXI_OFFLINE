//! re802: the Windurst Crystal War quests end to end through the host:
//! Snake on the Plains at Miah Riyuh and the Sealed Entrances, The Tigress
//! Stirs at Dhea Prandoleh, the ??? and the Acolyte Hostel door, then Save/
//! Continue as a save161 in a journal143, and WotG mission 2 still waiting
//! until The Tigress Strikes is done.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    authority::{Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    crystal_war::{self as cw, Actor, Key},
    jobs::Job,
    key_items::KeyItem,
    warp_network as wn,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn floor(centres: &[Vec3]) -> CollisionWorld {
    CollisionWorld::new(centres.iter().flat_map(|c| {
        let (x, y, z) = (c.x, c.y, c.z);
        [
            [
                [x - 10., y, z - 10.],
                [x + 10., y, z + 10.],
                [x + 10., y, z - 10.],
            ],
            [
                [x - 10., y, z - 10.],
                [x - 10., y, z + 10.],
                [x + 10., y, z + 10.],
            ],
        ]
    }))
}
/// The spot of `actor` (a marker's own, a resident's `lsb_npcs` row).
fn spot(actor: Actor) -> Vec3 {
    let row = cw::ROWS.iter().find(|r| r.actor == actor).unwrap();
    row.marker
        .map(Vec3::from)
        .unwrap_or_else(|| resident_spot(row.id))
}
fn resident_spot(id: u32) -> Vec3 {
    world_core::lsb_npcs::row(id).unwrap().position
}
/// An area of `zone` with floor under each of `actors`.
fn area(zone: u16, actors: &[Actor]) -> Authority {
    let spots: Vec<Vec3> = actors.iter().map(|a| spot(*a)).collect();
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: wn::scene(zone).unwrap(),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            spots[0] + Vec3::new(1.5, 0., 0.),
        )
        .unwrap(),
    );
    Authority::new_area(
        floor(&spots),
        Vec2::ZERO,
        wn::scene(zone).unwrap(),
        definition,
    )
    .unwrap()
}
fn send(host: &mut Host, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
/// Stand by `actor` and speak to it; the owned event it plays, if any.
fn speak(host: &mut Host, actor: Actor) -> Option<u16> {
    let row = cw::ROWS.iter().find(|r| r.actor == actor).unwrap();
    let at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == row.id)
        .unwrap_or_else(|| panic!("{actor:?} stands in its area"))
        .position;
    let mut cp = host.checkpoint();
    // re806: stand 1.2 m from it on the side farthest from the other
    // actors (the Metalworks' residents crowd Iron Eater).
    let others: Vec<Vec3> = host
        .state()
        .npcs
        .iter()
        .filter(|n| n.id != row.id)
        .map(|n| n.position)
        .collect();
    let side = (0..8)
        .map(|k| {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            Vec3::new(a.cos() * 1.2, 0., a.sin() * 1.2)
        })
        .max_by(|a, b| {
            let room = |o: &Vec3| {
                others
                    .iter()
                    .map(|p| p.distance(at + *o))
                    .fold(f32::MAX, f32::min)
            };
            room(a).total_cmp(&room(b))
        })
        .unwrap();
    cp.position = at + side;
    host.restore(cp).unwrap();
    let before = host.state().maw_event.map(|(_, _, s, _)| s);
    assert!(send(host, Command::Interact), "{actor:?}");
    let e = host
        .state()
        .maw_event
        .filter(|(_, _, s, _)| Some(*s) != before)
        .map(|(_, e, _, _)| e);
    assert!(send(host, Command::CloseDialogue));
    host.advance(1. / 60.).unwrap();
    e
}

#[test]
fn the_windurst_quests_run_on_their_owned_events_and_survive_save_and_continue() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-crystal-war-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let waters = [
        Actor::MiahRiyuh,
        Actor::DheaPrandoleh,
        Actor::AcolyteHostelDoor,
    ];
    let saruta = [
        Actor::SealedEntrance(0),
        Actor::SealedEntrance(1),
        Actor::SealedEntrance(2),
        Actor::StarfruitMarker,
    ];
    let waters_store = save::SaveStore::new(&root, wn::scene(94).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(area(94, &waters), entry.gate(), waters_store.clone());
    entry
        .enter_with_starting_job(
            "CobraRecruit".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // The feather (the [S] areas' unlock); Kalsu-Kalasu's letter in
    // Crawlers' Nest [S] (event 1, then 2).
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    host.restore(cp).unwrap();
    let nest = save::SaveStore::new(&root, wn::scene(171).unwrap());
    host.travel(area(171, &[Actor::KalsuKalasu]), nest, camera())
        .unwrap();
    assert_eq!(speak(&mut host, Actor::KalsuKalasu), Some(1));
    assert!(host
        .state()
        .wotg
        .quests()
        .has(Key::GreenRecommendationLetter));
    assert_eq!(speak(&mut host, Actor::KalsuKalasu), Some(2));
    host.travel(area(94, &waters), waters_store.clone(), camera())
        .unwrap();
    // Snake on the Plains: Miah Riyuh's owned event 103.
    assert_eq!(speak(&mut host, Actor::MiahRiyuh), Some(103));
    let log = host.state().wotg.quests();
    assert!(log.accepted(cw::SNAKE_ON_THE_PLAINS) && log.has(Key::ZonpaZippasAllPurposePutty));
    assert_eq!(speak(&mut host, Actor::MiahRiyuh), Some(104));
    // Dhea Prandoleh waits for a first nation quest: her own talk.
    assert_ne!(speak(&mut host, Actor::DheaPrandoleh), Some(128));
    // The three Sealed Entrances of West Sarutabaruta [S] and the ???.
    let saruta_store = save::SaveStore::new(&root, wn::scene(95).unwrap());
    host.travel(area(95, &saruta), saruta_store, camera())
        .unwrap();
    for bit in 0..3 {
        assert_eq!(speak(&mut host, Actor::SealedEntrance(bit)), None);
    }
    assert_eq!(host.state().wotg.quests().sealed_doors(), 0b111);
    assert!(!host
        .state()
        .wotg
        .quests()
        .has(Key::ZonpaZippasAllPurposePutty));
    // Back in Windurst Waters [S]: Miah Riyuh completes the quest (106).
    host.travel(area(94, &waters), waters_store.clone(), camera())
        .unwrap();
    assert_eq!(speak(&mut host, Actor::MiahRiyuh), Some(106));
    let log = host.state().wotg.quests();
    assert!(log.completed(cw::SNAKE_ON_THE_PLAINS));
    assert_eq!(log.allegiance(), cw::ALLEGIANCE_WINDURST);
    // The Tigress Stirs: Dhea Prandoleh (128), the ??? (the starfruit),
    // the Acolyte Hostel door (129).
    assert_eq!(speak(&mut host, Actor::DheaPrandoleh), Some(128));
    assert_eq!(speak(&mut host, Actor::AcolyteHostelDoor), None);
    let saruta_store = save::SaveStore::new(&root, wn::scene(95).unwrap());
    host.travel(area(95, &saruta), saruta_store, camera())
        .unwrap();
    assert_eq!(speak(&mut host, Actor::StarfruitMarker), None);
    assert!(host.state().wotg.quests().has(Key::SmallStarfruit));
    host.travel(area(94, &waters), waters_store.clone(), camera())
        .unwrap();
    assert_eq!(speak(&mut host, Actor::AcolyteHostelDoor), Some(129));
    assert!(host.state().wotg.quests().completed(cw::THE_TIGRESS_STIRS));
    // The Tigress Strikes begins (133); WotG mission 2 still waits.
    assert_eq!(speak(&mut host, Actor::DheaPrandoleh), Some(133));
    let s = host.state();
    assert!(s.wotg.quests().accepted(cw::THE_TIGRESS_STRIKES));
    assert!(!s.wotg.mission_two_ready(&s.key_items));
    // Save/Continue: a save161 inside a journal143.
    host.save(&waters_store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 143u32.to_le_bytes());
    let wotg = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(area(94, &waters), entry.gate(), waters_store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, wotg);
    assert_eq!(speak(&mut host, Actor::DheaPrandoleh), Some(135));
    // Fort Karugo-Narugo [S]: Rotih Moalghett (101), the ??? (102), the
    // ??? calls the War Lynx, its defeat (the fixture: the fight itself is
    // the field spawn's), the ??? (103); Dhea Prandoleh completes it (134).
    let fort = save::SaveStore::new(&root, wn::scene(96).unwrap());
    host.travel(
        area(96, &[Actor::RotihMoalghett, Actor::LynxMarker]),
        fort,
        camera(),
    )
    .unwrap();
    assert_eq!(speak(&mut host, Actor::RotihMoalghett), Some(101));
    assert_eq!(speak(&mut host, Actor::LynxMarker), Some(102));
    assert_eq!(speak(&mut host, Actor::LynxMarker), None);
    assert!(host.state().wotg.quests().lynx_up());
    let mut cp = host.checkpoint();
    assert!(cp.wotg.quests_mut().lynx_defeated());
    host.restore(cp).unwrap();
    assert_eq!(speak(&mut host, Actor::LynxMarker), Some(103));
    host.travel(area(94, &waters), waters_store.clone(), camera())
        .unwrap();
    assert_eq!(speak(&mut host, Actor::DheaPrandoleh), Some(134));
    let s = host.state();
    assert!(s.wotg.quests().completed(cw::THE_TIGRESS_STRIKES));
    // Retail's gate is met: WotG mission 2 can complete at a mission maw.
    assert!(s.wotg.mission_two_ready(&s.key_items));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-crystal-war-{tag}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    fs::create_dir(&root).unwrap();
    root
}

/// A feathered San d'Oria character standing in `first` (area `zone`).
fn feathered(root: &std::path::Path, first: Authority, zone: u16) -> (Host, CharacterEntry) {
    let store = save::SaveStore::new(root, wn::scene(zone).unwrap());
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::new(first, entry.gate(), store);
    entry
        .enter_with_starting_job(
            "GriffonRecruit".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    host.restore(cp).unwrap();
    (host, entry)
}

fn go(host: &mut Host, root: &std::path::Path, zone: u16, actors: &[Actor]) {
    let store = save::SaveStore::new(root, wn::scene(zone).unwrap());
    host.travel(placed_area(zone, actors), store, camera())
        .unwrap();
}

/// [`area`] with floor where each actor actually stands (a mission NPC
/// such as Iron Eater keeps its engine placement, not its resident row).
fn placed_area(zone: u16, actors: &[Actor]) -> Authority {
    let first = area(zone, actors);
    let spots: Vec<Vec3> = actors
        .iter()
        .map(|a| {
            let id = cw::ROWS.iter().find(|r| r.actor == *a).unwrap().id;
            first
                .state()
                .npcs
                .iter()
                .find(|n| n.id == id)
                .map_or_else(|| spot(*a), |n| n.position)
        })
        .collect();
    if spots == actors.iter().map(|a| spot(*a)).collect::<Vec<_>>() {
        return first;
    }
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: wn::scene(zone).unwrap(),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            spots[0] + Vec3::new(1.5, 0., 0.),
        )
        .unwrap(),
    );
    let mut all = spots.clone();
    all.extend(actors.iter().map(|a| spot(*a)));
    Authority::new_area(
        floor(&all),
        Vec2::ZERO,
        wn::scene(zone).unwrap(),
        definition,
    )
    .unwrap()
}

fn plumes(host: &Host) -> u16 {
    host.state()
        .inventory
        .count(world_core::inventory::Item::PlumeDor)
}

/// re806: the San d'Oria chain through the host: Randecque's letter in
/// Garlaige Citadel [S], Steamed Rams at Mainchelite and the three ??? of
/// East Ronfaure [S], Gifts of the Griffon (Louxiard, a zone, Rholont's
/// seven plumes, the seven trades), Save/Continue, the next Vana'diel day,
/// Claws of the Griffon (Rholont, Jugner Forest [S] entered from East
/// Ronfaure [S], its ???, the Orc's defeat as a fixture), mission 2's gate.
#[test]
fn the_san_doria_quests_run_on_their_owned_events_and_open_mission_two() {
    let root = temp_root("san");
    let city = [
        Actor::Mainchelite,
        Actor::Louxiard,
        Actor::Rholont,
        Actor::PlumeTrader(0),
        Actor::PlumeTrader(2),
        Actor::PlumeTrader(3),
        Actor::PlumeTrader(4),
        Actor::PlumeTrader(5),
        Actor::PlumeTrader(6),
        // re807: Boy and the Beast's and the Military Scrip's.
        Actor::Raustigne,
        Actor::Wyatt,
    ];
    let ronfaure = [
        Actor::RonfaureMarker(0),
        Actor::RonfaureMarker(1),
        Actor::RonfaureMarker(2),
    ];
    let jugner = [Actor::JugnerMarker, Actor::WrathMarker];
    let (mut host, entry) = feathered(&root, area(164, &[Actor::Randecque]), 164);
    assert_eq!(speak(&mut host, Actor::Randecque), Some(1));
    assert!(host.state().wotg.quests().has(Key::RedRecommendationLetter));
    go(&mut host, &root, 80, &city);
    assert_eq!(speak(&mut host, Actor::Mainchelite), Some(7));
    assert!(host.state().wotg.quests().accepted(cw::STEAMED_RAMS));
    go(&mut host, &root, 81, &ronfaure);
    for (i, e) in [(0, 1), (1, 2), (2, 3)] {
        assert_eq!(speak(&mut host, Actor::RonfaureMarker(i)), Some(e));
    }
    go(&mut host, &root, 80, &city);
    assert_eq!(speak(&mut host, Actor::Mainchelite), Some(12));
    let log = host.state().wotg.quests();
    assert!(log.completed(cw::STEAMED_RAMS));
    assert_eq!(log.allegiance(), cw::ALLEGIANCE_SAN_DORIA);
    // Gifts of the Griffon: Louxiard 21; 22 only after a zone.
    assert_eq!(speak(&mut host, Actor::Louxiard), Some(21));
    assert_ne!(speak(&mut host, Actor::Louxiard), Some(22));
    go(&mut host, &root, 81, &ronfaure);
    go(&mut host, &root, 80, &city);
    assert_eq!(speak(&mut host, Actor::Louxiard), Some(22));
    assert_eq!(speak(&mut host, Actor::Rholont), Some(23));
    assert_eq!(plumes(&host), cw::PLUMES);
    for (who, e) in [
        (Actor::PlumeTrader(0), 25),
        (Actor::Louxiard, 26),
        (Actor::PlumeTrader(2), 27),
        (Actor::PlumeTrader(3), 28),
        (Actor::PlumeTrader(4), 29),
        (Actor::PlumeTrader(5), 30),
        (Actor::PlumeTrader(6), 31),
    ] {
        assert_eq!(speak(&mut host, who), Some(e));
    }
    assert_eq!(plumes(&host), 0);
    assert_eq!(speak(&mut host, Actor::Rholont), Some(24));
    // re807: Gifts of the Griffon's reward.
    assert_eq!(
        host.state()
            .inventory
            .count(world_core::inventory::Item::Deathstone),
        1
    );
    assert!(host
        .state()
        .wotg
        .quests()
        .completed(cw::GIFTS_OF_THE_GRIFFON));
    // Claws of the Griffon waits for the next Vana'diel day.
    assert_ne!(speak(&mut host, Actor::Rholont), Some(47));
    // Save/Continue: still a save161 inside a journal143.
    let store = save::SaveStore::new(&root, wn::scene(80).unwrap());
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 143u32.to_le_bytes());
    let wotg = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(area(80, &city), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, wotg);
    let mut cp = host.checkpoint();
    let day = cw::vanadiel_day(cp.clock);
    cp.clock = world_core::clock::WorldClock::decode(
        u64::from(day + 1) * world_core::clock::TICKS_PER_MINUTE * 1440 + 60,
    )
    .unwrap();
    host.restore(cp).unwrap();
    assert_eq!(speak(&mut host, Actor::Rholont), Some(47));
    go(&mut host, &root, 81, &ronfaure);
    go(&mut host, &root, 80, &city);
    assert_eq!(speak(&mut host, Actor::Rholont), Some(48));
    // Jugner Forest [S] from East Ronfaure [S]: the arrival event 200.
    go(&mut host, &root, 81, &ronfaure);
    go(&mut host, &root, 82, &jugner);
    assert_eq!(
        host.state().maw_event.map(|(z, e, _, _)| (z, e)),
        Some((82, 200))
    );
    assert_eq!(host.state().wotg.quests().claws_progress(), 2);
    assert_eq!(speak(&mut host, Actor::JugnerMarker), Some(201));
    assert_eq!(speak(&mut host, Actor::JugnerMarker), Some(202));
    assert!(host.state().wotg.quests().dradzad_up());
    // re807: the Orc joins the live population (not the saved one).
    const DRADZAD: u32 = cw::FINGERFILCHER_DRADZAD;
    let released = host.state().quest_base.clone().unwrap().identity();
    assert!(host.state().quest_spawn_present(DRADZAD));
    assert!(host.state().npc_visible(DRADZAD));
    // A save dismisses him (retail: logout); the save holds the released
    // population and Continue restores it; the ??? calls him again.
    let jugner_store = save::SaveStore::new(&root, wn::scene(82).unwrap());
    host.save(&jugner_store, camera()).unwrap();
    assert!(!host.state().quest_spawn_present(DRADZAD));
    assert_eq!(host.state().area.as_ref().unwrap().identity(), released);
    assert!(!host.state().wotg.quests().dradzad_up());
    assert_eq!(host.state().wotg.quests().claws_progress(), 3);
    let wotg = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(placed_area(82, &jugner), entry.gate(), jugner_store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, wotg);
    assert_eq!(host.checkpoint().area_identity, released);
    assert_eq!(speak(&mut host, Actor::JugnerMarker), Some(202));
    assert!(host.state().quest_spawn_present(DRADZAD));
    // His defeat (a fixture: a level 65 notorious monster) counts; he is
    // no longer up and the ??? completes the quest with its Angelstone.
    let mut cp = host.checkpoint();
    assert!(cp.wotg.quests_mut().dradzad_defeated());
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(DRADZAD));
    assert_eq!(speak(&mut host, Actor::JugnerMarker), Some(203));
    let s = host.state();
    assert!(s.wotg.quests().completed(cw::CLAWS_OF_THE_GRIFFON));
    assert!(s.wotg.mission_two_ready(&s.key_items));
    assert_eq!(
        s.inventory.count(world_core::inventory::Item::Angelstone),
        1
    );
    // Leaving dismisses him; the next area's save is an ordinary one.
    go(&mut host, &root, 81, &ronfaure);
    assert!(host.state().quest_base.is_none());
    // re807: Boy and the Beast waits for mission 2 (retail's requirement).
    go(&mut host, &root, 80, &city);
    assert_ne!(speak(&mut host, Actor::Raustigne), Some(55));
    let mut cp = host.checkpoint();
    let keys = cp.key_items;
    assert!(cp
        .wotg
        .complete(world_core::wotg::BACK_TO_THE_BEGINNING, &keys));
    host.restore(cp).unwrap();
    assert_eq!(speak(&mut host, Actor::Raustigne), Some(55));
    assert_eq!(speak(&mut host, Actor::Rholont), Some(56));
    let vunkerl = [Actor::VunkerlMarker, Actor::LeafyPatch];
    go(&mut host, &root, 83, &vunkerl);
    assert_eq!(speak(&mut host, Actor::VunkerlMarker), Some(105));
    assert_eq!(speak(&mut host, Actor::LeafyPatch), Some(107));
    assert_eq!(speak(&mut host, Actor::VunkerlMarker), Some(108));
    assert!(host.state().wotg.quests().completed(cw::BOY_AND_THE_BEAST));
    // Wrath of the Griffon: Rholont, the ??? of Jugner Forest [S] and its
    // Orc, Cobraclaw Buchzvotch, called into the live population.
    go(&mut host, &root, 80, &city);
    assert_eq!(speak(&mut host, Actor::Rholont), Some(59));
    go(&mut host, &root, 82, &jugner);
    assert_eq!(speak(&mut host, Actor::WrathMarker), Some(204));
    assert_eq!(speak(&mut host, Actor::WrathMarker), Some(205));
    const COBRACLAW: u32 = cw::COBRACLAW_BUCHZVOTCH;
    assert!(host.state().quest_spawn_present(COBRACLAW));
    assert!(host.state().npc_visible(COBRACLAW));
    let mut cp = host.checkpoint();
    assert!(cp.wotg.quests_mut().cobraclaw_defeated());
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(COBRACLAW));
    assert_eq!(speak(&mut host, Actor::WrathMarker), Some(206));
    go(&mut host, &root, 80, &city);
    assert_eq!(speak(&mut host, Actor::Rholont), Some(60));
    let s = host.state();
    assert!(s.wotg.quests().completed(cw::WRATH_OF_THE_GRIFFON));
    assert!(s.wotg.quests().has(Key::MilitaryScrip));
    // Mission 4's gate is met (mission 4 is current once mission 3 is
    // done; here mission 3 is current).
    assert!(s.wotg.quests().mission_four_met());
    let gil = s.wallet.gil();
    assert_eq!(speak(&mut host, Actor::Wyatt), Some(66));
    assert_eq!(host.state().wallet.gil(), gil + cw::SCRIP_GIL);
    assert!(!host.state().wotg.quests().has(Key::MilitaryScrip));
    // Save/Continue: still a save161 inside a journal143.
    let store = save::SaveStore::new(&root, wn::scene(80).unwrap());
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 143u32.to_le_bytes());
    let wotg = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(placed_area(80, &city), entry.gate(), store);
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, wotg);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re806: the Bastok chain through the host: Turbulent Storm's letter in
/// The Eldieme Necropolis [S], The Fighting Fourth (Adelbrecht, Gebhardt,
/// Roderich, the Barricade), Better Part of Valor (North Gustaberg [S]
/// entered from Bastok Markets [S], Engelhart, the ???, Leadavox and a
/// Gnole Claw fixture), Fires of Discontent (Pagdako, Iron Eater in the
/// Metalworks, the ??? of Grauberg [S], Gentle Tiger), mission 2's gate,
/// Save/Continue.
#[test]
fn the_bastok_quests_run_on_their_owned_events_and_open_mission_two() {
    let root = temp_root("bastok");
    let markets = [
        Actor::Adelbrecht,
        Actor::Engelhart,
        Actor::Pagdako,
        Actor::GentleTiger,
    ];
    let gustaberg = [
        Actor::Gebhardt,
        Actor::Roderich,
        Actor::Barricade,
        Actor::GustabergMarker,
    ];
    let (mut host, entry) = feathered(&root, area(175, &[Actor::TurbulentStorm]), 175);
    assert_eq!(speak(&mut host, Actor::TurbulentStorm), Some(7));
    go(&mut host, &root, 87, &markets);
    assert_eq!(speak(&mut host, Actor::Adelbrecht), Some(139));
    assert!(host.state().wotg.quests().accepted(cw::THE_FIGHTING_FOURTH));
    // No first nation quest yet: entering North Gustaberg [S] starts
    // nothing.
    go(&mut host, &root, 88, &gustaberg);
    assert!(!host
        .state()
        .wotg
        .quests()
        .accepted(cw::BETTER_PART_OF_VALOR));
    assert_eq!(speak(&mut host, Actor::Gebhardt), Some(102));
    assert_eq!(speak(&mut host, Actor::Roderich), Some(104));
    assert_eq!(speak(&mut host, Actor::Barricade), Some(106));
    go(&mut host, &root, 87, &markets);
    assert_eq!(speak(&mut host, Actor::Adelbrecht), Some(143));
    assert_eq!(
        host.state().wotg.quests().allegiance(),
        cw::ALLEGIANCE_BASTOK
    );
    // Better Part of Valor: North Gustaberg [S] from Bastok Markets [S].
    go(&mut host, &root, 88, &gustaberg);
    assert_eq!(
        host.state().maw_event.map(|(z, e, _, _)| (z, e)),
        Some((88, 1))
    );
    assert!(host.state().wotg.quests().has(Key::ClumpOfAnimalHair));
    go(&mut host, &root, 87, &markets);
    assert_eq!(speak(&mut host, Actor::Engelhart), Some(116));
    go(&mut host, &root, 88, &gustaberg);
    assert_eq!(speak(&mut host, Actor::GustabergMarker), Some(3));
    go(&mut host, &root, 83, &[Actor::Leadavox]);
    assert_eq!(speak(&mut host, Actor::Leadavox), Some(101));
    assert_eq!(speak(&mut host, Actor::Leadavox), Some(102));
    // The Gnole Claw (a fixture standing for the Auction House purchase:
    // field monsters drop nothing yet).
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(world_core::inventory::Item::GnoleClaw, 1));
    host.restore(cp).unwrap();
    assert_eq!(speak(&mut host, Actor::Leadavox), Some(103));
    assert!(host.state().wotg.quests().has(Key::Xhifhut));
    go(&mut host, &root, 87, &markets);
    let gil = host.state().wallet.gil();
    assert_eq!(speak(&mut host, Actor::Engelhart), Some(118));
    assert_eq!(host.state().wallet.gil(), gil + cw::VALOR_GIL);
    // Fires of Discontent.
    assert_eq!(speak(&mut host, Actor::Engelhart), Some(120));
    assert_eq!(speak(&mut host, Actor::Pagdako), Some(122));
    go(&mut host, &root, 237, &[Actor::IronEater]);
    assert_eq!(speak(&mut host, Actor::IronEater), Some(956));
    go(&mut host, &root, 87, &markets);
    assert_eq!(speak(&mut host, Actor::Engelhart), Some(124));
    go(&mut host, &root, 89, &[Actor::GraubergMarker]);
    assert_eq!(speak(&mut host, Actor::GraubergMarker), Some(11));
    go(&mut host, &root, 87, &markets);
    assert_eq!(speak(&mut host, Actor::Engelhart), Some(126));
    assert_eq!(speak(&mut host, Actor::GentleTiger), Some(160));
    let s = host.state();
    assert!(!s.wotg.mission_two_ready(&s.key_items));
    assert_eq!(speak(&mut host, Actor::Engelhart), Some(164));
    let s = host.state();
    assert!(s.wotg.quests().completed(cw::FIRES_OF_DISCONTENT));
    assert!(s.wotg.mission_two_ready(&s.key_items));
    // Save/Continue as a save161 in a journal143.
    let store = save::SaveStore::new(&root, wn::scene(87).unwrap());
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 143u32.to_le_bytes());
    let wotg = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(area(87, &markets), entry.gate(), store);
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, wotg);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re833: Steamed Rams declined (Mainchelite's 7 answered 1) keeps
/// LandSandBoat's `Option` through zoning and Save/Continue: the next talk
/// plays 8. The answer lives in the `.answers` sidecar, never in the
/// journal; without the sidecar (a save another build rewrote) the
/// character loads with the first offer again.
#[test]
fn a_declined_steamed_rams_offer_is_kept_beside_the_save() {
    let root = temp_root("rams-declined");
    let city = [Actor::Mainchelite];
    let (mut host, entry) = feathered(&root, area(164, &[Actor::Randecque]), 164);
    assert_eq!(speak(&mut host, Actor::Randecque), Some(1));
    go(&mut host, &root, 80, &city);
    // Speak, then answer "No." (1).
    let before = host.state().maw_event.map(|(_, _, s, _)| s);
    let row = cw::ROWS
        .iter()
        .find(|r| r.actor == Actor::Mainchelite)
        .unwrap();
    let at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == row.id)
        .unwrap()
        .position;
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    let (zone, event, serial, _) = host.state().maw_event.unwrap();
    assert!(Some(serial) != before && (zone, event) == (80, 7));
    assert!(send(
        &mut host,
        Command::EventAnswer {
            zone,
            event,
            played: true,
            option: 1,
            frames: 0,
        }
    ));
    assert!(send(&mut host, Command::CloseDialogue));
    host.advance(1. / 60.).unwrap();
    let log = host.state().wotg.quests();
    assert!(log.rams_declined() && log.has(Key::RedRecommendationLetter));
    assert!(!log.accepted(cw::STEAMED_RAMS));
    // Zoning out and back keeps it.
    go(&mut host, &root, 164, &[Actor::Randecque]);
    go(&mut host, &root, 80, &city);
    assert!(host.state().wotg.quests().rams_declined());
    // Save/Continue: the journal plus its answers sidecar.
    let store = save::SaveStore::new(&root, wn::scene(80).unwrap());
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let side = crate::quest_answers::path(&path);
    let bytes = fs::read(&path).unwrap();
    let kept = crate::quest_answers::decode(&fs::read(&side).unwrap(), &bytes).unwrap();
    assert!(kept.iter().all(|(_, b)| *b == cw::RAMS_DECLINED) && !kept.is_empty());
    if let Some(keep) = std::env::var_os("RE833_ANSWERS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(&root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
    let wotg = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(placed_area(80, &city), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, wotg);
    assert_eq!(speak(&mut host, Actor::Mainchelite), Some(8));
    drop(host);
    drop(entry);
    // Without the sidecar: the first offer again, nothing refused.
    fs::remove_file(&side).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(placed_area(80, &city), entry.gate(), store);
    host.continue_character(&mut entry).unwrap();
    assert!(!host.state().wotg.quests().rams_declined());
    assert_eq!(speak(&mut host, Actor::Mainchelite), Some(7));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// rc22 testers' report ("Saved world population identity has changed"): a
/// monster an event called up stays behind when the character is carried off
/// (here a defeat's return home), and the area it stands in stays open.
#[test]
fn a_defeat_beside_a_called_monster_returns_home() {
    let root = temp_root("called");
    let jugner = [Actor::JugnerMarker, Actor::WrathMarker];
    let (mut host, entry) = feathered(&root, area(82, &jugner), 82);
    let store = save::SaveStore::new(&root, wn::scene(82).unwrap());
    let mut cp = host.checkpoint();
    *cp.wotg.quests_mut() = cw::Log::verification_seed(cw::CLAWS_OF_THE_GRIFFON, 2).unwrap();
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    while !host.state().quest_spawn_present(cw::FINGERFILCHER_DRADZAD) {
        speak(&mut host, Actor::JugnerMarker);
    }
    let released = host.state().quest_base.clone().unwrap().identity();
    let mut cp = host.checkpoint();
    cp.health.hp = 0;
    host.restore(cp).unwrap();
    assert!(host.state().quest_base.is_some());
    assert!(send(&mut host, Command::Respawn));
    let home = Vec3::from(world_core::campaign::INITIAL_HOME);
    let south = Authority::new_area(
        floor(&[home]),
        Vec2::ZERO,
        wn::scene(230).unwrap(),
        Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: wn::scene(230).unwrap(),
                    area_ordinal: 230,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                home,
            )
            .unwrap(),
        ),
    )
    .unwrap();
    let south_store = save::SaveStore::new(&root, wn::scene(230).unwrap());
    host.return_home(south, south_store, camera()).unwrap();
    assert!(host.state().health.hp > 0);
    // Back where it stood: the area's own population, without it.
    host.travel(area(82, &jugner), store, camera()).unwrap();
    assert_eq!(host.state().area.as_ref().unwrap().identity(), released);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
