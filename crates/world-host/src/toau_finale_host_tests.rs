//! Host-level Treasures of Aht Urhgan finale (28I) in the `toau-working-r10`
//! shape: the 28H capabilities and the exact `toau-finale.rules` policy. A
//! real campaign character whose record stands at the Ragnarok stop (the
//! 28H line, seeded through the ordinary record replay because the new
//! character cannot fight the 28H battlefields; the world-core walk,
//! `toau_finale_tests`, plays them unseeded) plays the finale through the
//! ordinary Interact and ring-choice packets: Ragnarok and Eternal Mercenary
//! at Naja Salaheem, Imperial Coronation and The Empress Crowned at the
//! Imperial Whitegate. The finished line saves as save149/journal131 (no
//! format change), Continues cold exactly twice with the ring, the Imperial
//! Standard and the Glory Crown, and is refused unchanged by the r9 shape
//! and without the missions.
//!
//! The floor is an analytical stand-in: Whitegate's court at y=0 around the
//! residents, and a patch at the authored height under each Whitegate
//! session actor (28A-28H).
use crate::{identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    aht_urhgan_zones::{self as az, WHITEGATE_RESIDENTS},
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    mission_line as ml, toau_missions as tm,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> [[[f32; 3]; 3]; 2] {
    [
        [[x0, y, z0], [x1, y, z1], [x1, y, z0]],
        [[x0, y, z0], [x0, y, z1], [x1, y, z1]],
    ]
}
/// The r10 shape (`finale`) or the r9 shape; `missions` off drops every
/// mission capability (`toau.rules` only).
fn whitegate(missions: bool, finale: bool) -> Authority {
    let z = az::AHT_URHGAN_WHITEGATE;
    let actors = WHITEGATE_RESIDENTS
        .iter()
        .map(|r| Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        })
        .collect();
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: z.scene,
                area_ordinal: z.area,
                entity_slot: z.entity_slot(),
                entity_source: z.entity_source,
                area_source: 92,
            },
            actors,
            z.spawn,
        )
        .unwrap(),
    );
    // The court, then a patch under every Whitegate session actor.
    let mut floor = vec![quad(-12., 30., -12., 25., 0.)];
    for a in az::FERRY_DEVICES
        .iter()
        .chain(&az::RUNIC_PORTALS)
        .chain(&tm::SESSION_SPEAKERS)
        .chain(&world_core::toau_chapter_two::DEVICES)
        .chain(&world_core::toau_chapter_three::SESSION_SPEAKERS)
        .chain(&world_core::toau_chapter_four::SESSION_SPEAKERS)
        .chain(&world_core::toau_chapter_five::DEVICES)
        .chain(&world_core::toau_chapter_six::DEVICES)
        .chain(&world_core::toau_chapter_six::SESSION_SPEAKERS)
        .filter(|a| a.scene == z.scene)
    {
        let h = a.home;
        floor.push(quad(h.x - 3., h.x + 3., h.z - 3., h.z + 3., h.y));
    }
    Authority::new_area(
        CollisionWorld::new(floor.into_iter().flatten()),
        Vec2::new(z.spawn.x, z.spawn.z),
        z.scene,
        area,
    )
    .unwrap()
    .with_toau_content(true)
    .unwrap()
    .with_toau_missions(missions)
    .unwrap()
    .with_toau_chapter_one(missions)
    .unwrap()
    .with_toau_chapter_two(missions)
    .unwrap()
    .with_toau_chapter_three(missions)
    .unwrap()
    .with_toau_chapter_four(missions)
    .unwrap()
    .with_toau_chapter_five(missions)
    .unwrap()
    .with_toau_chapter_six(missions)
    .unwrap()
    .with_toau_finale(finale)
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
fn journal_version(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"FFXIJRNL");
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}
fn root() -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-toau-finale-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    std::fs::create_dir(&root).unwrap();
    root
}
fn tree(root: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else {
                files.push((
                    p.strip_prefix(root).unwrap().to_owned(),
                    std::fs::read(&p).unwrap(),
                ));
            }
        }
    }
    files.sort();
    files
}
/// Stand beside `id` and open its dialogue (left open).
fn open(host: &mut Host, id: u32) {
    let at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .position;
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(-1.2, 0., 0.);
    host.restore(cp).unwrap();
    assert!(send(host, Command::Interact));
}
fn speak_to(host: &mut Host, id: u32) {
    open(host, id);
    send(host, Command::CloseDialogue);
}

#[test]
fn the_finale_finishes_the_line_saves_save149_and_continues_cold_exactly() {
    let root = root();
    let store = save::SaveStore::new(&root, az::AHT_URHGAN_WHITEGATE.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(whitegate(true, true), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Champion".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    // The 28H record at the Ragnarok stop: every fight won, exactly the
    // replayed key items.
    let mut cp = host.checkpoint();
    for i in 0..world_core::battlefield::AHT_URHGAN.len() {
        assert!(cp.aht_battlefields.enter(i));
        cp.aht_battlefields
            .resolve(world_core::battlefield::Outcome::Won);
    }
    while cp.aht.completed() < ml::RAGNAROK {
        let (mut p, mut k) = (cp.aht, cp.key_items);
        // Jody's acid is Royal Puppeteer's field drop, as in the replay.
        if p.completed() == ml::ROYAL_PUPPETEER {
            k.grant(world_core::key_items::KeyItem::JodysAcid);
        }
        assert!(p.complete(&mut k, &cp.aht_battlefields).unwrap());
        (cp.aht, cp.key_items) = (p, k);
    }
    assert_eq!(
        cp.key_items.aht_urhgan_only(),
        tm::expected_keys(ml::RAGNAROK).unwrap()
    );
    host.restore(cp).unwrap();
    // The finale through the ordinary packets.
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert_eq!(host.state().aht.completed(), ml::IMPERIAL_CORONATION);
    speak_to(&mut host, tm::IMPERIAL_WHITEGATE);
    assert_eq!(host.state().aht.completed(), ml::THE_EMPRESS_CROWNED);
    open(&mut host, tm::IMPERIAL_WHITEGATE);
    assert!(host.state().aht_ring_dialogue());
    assert!(send(&mut host, Command::ChooseAhtUrhganRing(tm::RINGS[0])));
    assert!(!send(&mut host, Command::ChooseAhtUrhganRing(tm::RINGS[1])));
    send(&mut host, Command::CloseDialogue);
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert!(host.state().aht.finished());
    for item in [tm::RINGS[0], tm::STANDARD, tm::CROWN] {
        assert_eq!(host.state().inventory.count(item), 1, "{item:?}");
    }
    assert_eq!(host.state().inventory.count(tm::RINGS[1]), 0);
    // No format change: save149 and journal131, as every Aht Urhgan save.
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(&journal), 131);
    assert_eq!(crate::save::AHT_URHGAN_SAVE_VERSION, 149);
    let saved = host.checkpoint();
    let files = tree(&root);
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(whitegate(true, true), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert!(host.state().aht.finished());
        drop(host);
        drop(entry);
        assert_eq!(tree(&root), files, "a cold Continue writes nothing");
    }
    // The r9 shape and a catalog without the missions refuse it, unchanged.
    for (missions, finale) in [(true, false), (false, false)] {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(whitegate(missions, finale), entry.gate(), store.clone());
        assert!(host.continue_character(&mut entry).is_err());
        drop(host);
        drop(entry);
        assert_eq!(tree(&root), files);
    }
    std::fs::remove_dir_all(root).unwrap();
}
