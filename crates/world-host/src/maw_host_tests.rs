//! re797: WotG mission 1 at a Cavernous Maw, end to end through the host.
//! Examining Batallia Downs' maw without the Pure White Feather completes
//! "Cavernous Maws", grants the feather and carries the character (once the
//! dialogue closes) to one of the three maws' [S] twins, registering it;
//! Save/Continue keeps the WTG1 record (save159/journal141); the [S] maw
//! then carries the character back, and re750's stand-in maws grant nothing.
//! re800: the [S] maw first plays WotG mission 2 (its owned event 701,
//! registering the pair), then offers the passage; mission 3 is Southern
//! San d'Oria [S]'s arrival event from East Ronfaure [S]. re802: mission 2
//! waits for a completed second Crystal War nation quest (a fixture here).
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    authority::{Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    key_items::KeyItem,
    shadowreign as sr,
    warp_network::{self as wn, Key, Network},
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn scene(area: u16) -> u64 {
    wn::scene(area).unwrap()
}
/// Flat 20 m floors at the height of each centre.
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
/// An area of `zone` around its maw (and its maw's arrival), spawning at
/// the maw.
fn around_maw(zone: u16) -> Authority {
    let m = sr::maw(zone).unwrap();
    let twin = sr::maws()
        .iter()
        .find(|t| t.bit == m.bit && t.side != m.side)
        .unwrap();
    let arrival = twin.destination.position;
    let spawn = arrival.with_y(m.position.y);
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(zone),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            spawn,
        )
        .unwrap(),
    );
    Authority::new_area(floor(&[m.position]), Vec2::ZERO, scene(zone), definition).unwrap()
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
fn stand_by_maw(host: &mut Host, zone: u16) {
    let m = sr::maw(zone).unwrap();
    let maw = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == m.id)
        .expect("the maw stands in its area")
        .position;
    let mut cp = host.checkpoint();
    cp.position = maw + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
}

#[test]
fn mission_one_at_the_batallia_maw_unlocks_the_past_and_carries_the_character_there() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-maws-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let batallia = save::SaveStore::new(&root, scene(105));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(around_maw(105), entry.gate(), batallia.clone());
    entry
        .enter_with_starting_job("MawWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    stand_by_maw(&mut host, 105);
    assert!(!host.state().key_items.has(KeyItem::PureWhiteFeather));
    // Examining the maw: mission 1, its owned event 500 with the maw's bit.
    assert!(send(&mut host, Command::Interact));
    let s = host.state();
    assert!(s.key_items.has(KeyItem::PureWhiteFeather));
    assert_eq!(
        s.wotg.mission(&s.key_items),
        world_core::wotg::BACK_TO_THE_BEGINNING
    );
    let (zone, event, _, params) = s.maw_event.unwrap();
    assert_eq!((zone, event, params.unwrap()[0]), (105, 500, 0));
    assert!(s.battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::WingsMission(world_core::wotg::CAVERNOUS_MAWS)
    )));
    let request = s.warp_request.unwrap();
    assert_eq!(request.key.network, Network::Maw);
    let d = wn::destination(request.key).unwrap();
    let to = sr::maws()
        .iter()
        .find(|m| m.zone == d.arrival.zone)
        .unwrap();
    assert!(sr::MISSION_BITS.contains(&to.bit) && s.wotg.registered(to.bit));
    assert_eq!(s.wotg.maws().count_ones(), 1);
    // The passage waits for the dialogue to close.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), None);
    assert!(send(&mut host, Command::CloseDialogue));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(d.arrival.zone)));
    let past = save::SaveStore::new(&root, scene(d.arrival.zone));
    host.service_travel(around_maw(d.arrival.zone), past.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        d.arrival.zone
    );
    assert!(s.player.position.distance(d.arrival.position) < 2.6);
    // Save/Continue: WTG1 in a save159 inside a journal141.
    host.save(&past, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 141u32.to_le_bytes());
    let wotg = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(around_maw(d.arrival.zone), entry.gate(), past.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, wotg);
    // re802: retail's gate: without a completed second nation quest the
    // registered [S] maw only offers its passage; mission 2 stays current.
    stand_by_maw(&mut host, d.arrival.zone);
    assert!(send(&mut host, Command::Interact));
    let s = host.state();
    assert_eq!(s.maw_event.unwrap().1, to.warp);
    assert_eq!(
        s.wotg.mission(&s.key_items),
        world_core::wotg::BACK_TO_THE_BEGINNING
    );
    // re833: the warp event's answer: 0 stays (the passage is withdrawn).
    assert!(s.warp_request.is_some());
    assert!(send(
        &mut host,
        Command::EventAnswer {
            zone: d.arrival.zone,
            event: to.warp,
            played: true,
            option: 0,
            frames: 0,
        }
    ));
    // The event was the whole dialogue: it closed with the answer.
    assert!(host.state().warp_request.is_none() && !host.state().conversation.is_open());
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), None);
    // The fixture: Claws of the Griffon complete.
    let mut cp = host.checkpoint();
    *cp.wotg.quests_mut() =
        world_core::crystal_war::Log::with_completed(world_core::crystal_war::CLAWS_OF_THE_GRIFFON);
    host.restore(cp).unwrap();
    // re800: the [S] maw now first plays WotG mission 2 ("Back to the
    // Beginning", its owned event 701 with the maw's bit and 1), carrying
    // no one; mission 3 becomes current.
    assert!(send(&mut host, Command::Interact));
    let s = host.state();
    let (zone, event, _, params) = s.maw_event.unwrap();
    assert_eq!(
        (zone, event, params.unwrap()),
        (d.arrival.zone, 701, sr::mission_two_params(to.bit))
    );
    assert_eq!(s.wotg.mission(&s.key_items), world_core::wotg::CAIT_SITH);
    // No warp is under way (the registered maw's menu may offer its passage).
    assert!(s.warp_request.is_none());
    assert!(s.battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::WingsMission(world_core::wotg::BACK_TO_THE_BEGINNING)
    )));
    assert!(send(&mut host, Command::CloseDialogue));
    host.advance(1. / 60.).unwrap();
    // The [S] maw (registered) then offers the passage back to today's zone:
    // re833: its warp event's answer 1 takes it (no menu row needed).
    assert!(send(&mut host, Command::Interact));
    let back = host.state().warp_request.unwrap().key;
    assert_eq!(back.network, Network::Maw);
    let home = wn::destination(back).unwrap().arrival.zone;
    assert_eq!(Some(home), sr::present_of(d.arrival.zone));
    let (zone, event, _, _) = host.state().maw_event.unwrap();
    assert!(send(
        &mut host,
        Command::EventAnswer {
            zone,
            event,
            played: true,
            option: sr::PASSAGE_GOES,
            frames: 0,
        }
    ));
    assert_eq!(host.state().warp_request.map(|r| r.key), Some(back));
    // The passage leaves as the event ends (no dialogue left to close).
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(home)));
    let present = save::SaveStore::new(&root, scene(home));
    host.service_travel(around_maw(home), present, camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        home
    );
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re800: a plain area of `zone` (a floor around the origin).
fn plain(zone: u16) -> Authority {
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(zone),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(floor(&[Vec3::ZERO]), Vec2::ZERO, scene(zone), definition).unwrap()
}

#[test]
fn mission_three_plays_on_arriving_in_southern_san_doria_s_from_east_ronfaure_s() {
    use world_core::wotg;
    let root = std::env::temp_dir().join(format!(
        "ffxi-wotg3-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let jugner_s = save::SaveStore::new(&root, scene(82));
    let mut host = Host::new(plain(82), entry.gate(), jugner_s);
    entry
        .enter_with_starting_job("CaitFinder".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // Mission 3 current: the feather and mission 2 done (re802: through a
    // completed nation quest, the fixture The Tigress Strikes).
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    let keys = cp.key_items;
    assert!(!cp.wotg.complete(wotg::BACK_TO_THE_BEGINNING, &keys));
    *cp.wotg.quests_mut() =
        world_core::crystal_war::Log::with_completed(world_core::crystal_war::THE_TIGRESS_STRIKES);
    assert!(cp.wotg.complete(wotg::BACK_TO_THE_BEGINNING, &keys));
    host.restore(cp).unwrap();
    // From Jugner Forest [S]: nothing.
    let southern_s = save::SaveStore::new(&root, scene(80));
    host.travel(plain(80), southern_s.clone(), camera())
        .unwrap();
    let s = host.state();
    assert!(s.maw_event.is_none());
    assert_eq!(s.wotg.mission(&s.key_items), wotg::CAIT_SITH);
    // Out to East Ronfaure [S] and back in: the owned arrival event 67.
    let east_s = save::SaveStore::new(&root, scene(81));
    host.travel(plain(81), east_s, camera()).unwrap();
    assert!(host.state().maw_event.is_none());
    host.travel(plain(80), southern_s.clone(), camera())
        .unwrap();
    let s = host.state();
    let (zone, event, _, params) = s.maw_event.unwrap();
    assert_eq!((zone, event, params), (80, 67, None));
    assert_eq!(s.wotg.mission(&s.key_items), wotg::THE_QUEEN_OF_THE_DANCE);
    assert!(s.battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::WingsMission(wotg::CAIT_SITH)
    )));
    // Save/Continue keeps mission 4 current and the quest log (re802: a
    // save161 with CWQ1 inside a journal143).
    host.save(&southern_s, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 143u32.to_le_bytes());
    let progress = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(plain(80), entry.gate(), southern_s);
    host.continue_character(&mut entry).unwrap();
    // re802: WTG1 keeps the mission and maws, CWQ1 the quest log.
    assert_eq!(host.state().wotg, progress);
    assert!(host.state().maw_event.is_none());
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stand_in_maws_grant_nothing_and_a_past_maw_registers_when_used() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-maws-stand-in-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let pashhow = save::SaveStore::new(&root, scene(109));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(around_maw(109), entry.gate(), pashhow);
    entry
        .enter_with_starting_job("MawSkeptic".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // re750's unlock is gone: Pashhow's maw does nothing without the feather.
    stand_by_maw(&mut host, 109);
    send(&mut host, Command::Interact);
    let s = host.state();
    assert!(!s.key_items.has(KeyItem::PureWhiteFeather));
    assert!(s.maw_event.is_none() && s.warp_request.is_none() && s.warp_menu().is_none());
    // With the feather, its [S] twin offers the passage and registers the
    // pair when it is taken.
    let pashhow_s = save::SaveStore::new(&root, scene(90));
    let mut host = Host::new(around_maw(90), entry.gate(), pashhow_s);
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    host.restore(cp).unwrap();
    stand_by_maw(&mut host, 90);
    assert!(send(&mut host, Command::Interact));
    let (_, event, _, _) = host.state().maw_event.unwrap();
    assert_eq!(event, 100, "Pashhow Marshlands [S]'s add event");
    // re833: the add event's answer: 0 neither registers nor goes.
    let answer = |option| Command::EventAnswer {
        zone: 90,
        event: 100,
        played: true,
        option,
        frames: 0,
    };
    assert!(host.state().wotg.registered(4) && host.state().warp_request.is_some());
    assert!(send(&mut host, answer(0)));
    assert!(!host.state().wotg.registered(4) && host.state().warp_request.is_none());
    // Examined again, answered 1: registered, the passage under way.
    assert!(send(&mut host, Command::Interact));
    let key = host.state().warp_request.unwrap().key;
    assert_eq!(key.network, Network::Maw);
    assert!(send(&mut host, answer(sr::PASSAGE_GOES)));
    assert!(host.state().wotg.registered(4));
    assert_eq!(host.state().warp_request.map(|r| r.key), Some(key));
    assert_eq!(
        wn::destination(Key {
            network: Network::Maw,
            index: key.index
        })
        .unwrap()
        .arrival
        .zone,
        109
    );
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
