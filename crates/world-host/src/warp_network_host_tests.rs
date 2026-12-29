//! re751: Home Point registration, the set home point, a paid cross-zone
//! warp, Save/Continue of the TEL1 record (save154/journal136) and the defeat
//! return to the set home point, end to end through the host.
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
    warp_network::{self as wn, Choice, Key, Network},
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
fn authority(area: u16, centres: &[Vec3], spawn: Vec3) -> Authority {
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(area),
                area_ordinal: area,
                entity_slot: 6720 + u32::from(area),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            spawn,
        )
        .unwrap(),
    );
    Authority::new_area(floor(centres), Vec2::ZERO, scene(area), definition).unwrap()
}
fn hp(index: u8) -> &'static wn::Destination {
    wn::destination(Key {
        network: Network::HomePoint,
        index,
    })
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
/// Southern San d'Oria around its Home Point #1 (on the campaign home's
/// floor height, so the campaign home stays a valid spawn).
fn south() -> Authority {
    let site = wn::site_for(230, 0x010e_6087).unwrap().at.position;
    let home = Vec3::from(world_core::campaign::INITIAL_HOME);
    authority(230, &[site, home], home)
}
fn north() -> Authority {
    let site = hp(3).arrival.position;
    authority(231, &[site], site)
}

#[test]
fn home_points_register_set_home_warp_save_and_return_after_defeat() {
    world_core::owned_text::numbered();
    let root = std::env::temp_dir().join(format!(
        "ffxi-warp-network-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let south_store = save::SaveStore::new(&root, scene(230));
    let north_store = save::SaveStore::new(&root, scene(231));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(south(), entry.gate(), south_store.clone());
    entry
        .enter_with_starting_job("Wanderer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // The crystal stands in the area as a session actor.
    let crystal = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == 0x010e_6087)
        .unwrap()
        .position;
    let mut cp = host.checkpoint();
    cp.position = crystal + Vec3::new(1.2, 0., 0.);
    cp.wallet = cp.wallet.prepare();
    let mut money = cp.wallet.encode();
    money[16..20].copy_from_slice(&700u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&money).unwrap();
    host.restore(cp).unwrap();
    assert!(!host.state().warp_book.used());
    // Touching it registers it and opens its menu.
    assert!(send(&mut host, Command::Interact));
    assert!(host.state().warp_book.registered(Key {
        network: Network::HomePoint,
        index: 0
    }));
    let menu = host.state().warp_menu().unwrap();
    assert_eq!(menu.entries[0].choice, Choice::SetHome);
    assert!(menu.lines.iter().any(|l| *l == wn::say(wn::lines::HP_NONE)));
    // A warp to an unregistered Home Point is refused.
    let north_key = Key {
        network: Network::HomePoint,
        index: 3,
    };
    assert!(!send(&mut host, Command::Warp(Choice::Go(north_key))));
    assert!(send(&mut host, Command::Warp(Choice::SetHome)));
    assert_eq!(host.state().warp_book.home(), Some(0));
    assert!(!host.state().conversation.is_open());
    // Northern San d'Oria's Home Point #1 registered (as by touching it on an
    // earlier visit): the warp there is free (one San d'Oria group).
    let mut cp = host.checkpoint();
    assert!(cp.warp_book.register(north_key));
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    let menu = host.state().warp_menu().unwrap();
    let row = menu
        .entries
        .iter()
        .find(|e| e.choice == Choice::Go(north_key))
        .unwrap();
    assert_eq!((row.fee, row.blocker.as_deref()), (0, None));
    assert!(send(&mut host, Command::Warp(Choice::Go(north_key))));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(231)));
    host.service_travel(north(), north_store.clone(), camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        231
    );
    let arrival = hp(3).arrival.position;
    let expected = wn::warp_arrival(&host.state().collision, hp(3)).unwrap();
    assert!(host.state().player.position.distance(expected) < 0.05);
    assert!(expected.distance(arrival) <= 2.6);
    assert_eq!(host.state().wallet.gil(), 700);
    assert_eq!(host.state().warp_book.home(), Some(0));
    // Save/Continue keeps TEL1 in a save154 record inside a journal136.
    host.save(&north_store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes[8..12], 136u32.to_le_bytes());
    let book = host.state().warp_book;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(north(), entry.gate(), north_store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().warp_book, book);
    // Defeat: the return goes to the set home point in Southern San d'Oria.
    let mut cp = host.checkpoint();
    cp.health.hp = 0;
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Respawn));
    assert_eq!(host.pending_home(), Some(scene(230)));
    host.return_home(south(), south_store.clone(), camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        230
    );
    let expected = wn::warp_arrival(&host.state().collision, hp(0)).unwrap();
    assert!(host.state().player.position.distance(expected) < 0.05);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn without_a_set_home_point_the_defeat_return_keeps_the_campaign_home() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-warp-network-home-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let south_store = save::SaveStore::new(&root, scene(230));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(south(), entry.gate(), south_store.clone());
    entry
        .enter_with_starting_job("Homebody".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    assert_eq!(
        host.home_target(),
        Some(warp_network::HomeTarget::Campaign(
            Campaign::SanDoria.start()
        ))
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_past_gate_refuses_every_warp_into_an_s_area() {
    // Southern San d'Oria [S] Home Point #1 (menu index 68).
    let past = Key {
        network: Network::HomePoint,
        index: 68,
    };
    assert!(world_core::zone_access::is_past(hp(68).arrival.zone));
    let site = wn::site_for(230, 0x010e_6087).unwrap();
    let mut book = wn::Book::default();
    book.register(past);
    let gate = |zone| world_core::zone_access::entry_blocker(zone, south().state());
    let closed = |_: u8| false;
    let ctx = wn::Context {
        white: false,
        book,
        gil: 10_000,
        level: 75,
        gate: &gate,
        maw_open: &closed,
    };
    assert_eq!(
        wn::blocker(site, Choice::Go(past), &ctx).as_deref(),
        Some(world_core::zone_access::LOCKED)
    );
    // re752: the Pure White Feather (re750's unlock) opens the same gate.
    let mut keys = south().state().key_items;
    keys.grant(world_core::key_items::KeyItem::PureWhiteFeather);
    assert_eq!(
        world_core::zone_access::past_blocker(None, hp(68).arrival.zone, &keys),
        None
    );
}
