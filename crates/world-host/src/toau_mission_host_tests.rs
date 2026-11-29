//! Host-level Treasures of Aht Urhgan missions (28B) in the `toau-working-r2`
//! shape: Whitegate's population holds its mission residents (Naja Salaheem
//! and Raillefal at their authored homes) and the catalog carries
//! `toau.rules`. A real character walks to Naja and speaks through the
//! ordinary Interact packet; mission 1 completes once and the line stops at
//! Immortal Sentries. The natural save selects save149/journal131, two cold
//! Continues are identical, and a catalog without the mission capability
//! refuses it with every file unchanged. A character that never takes the
//! line keeps its older save and journal bytes whether or not the policy is
//! on, and a character without a campaign is turned away.
//!
//! The floor is an analytical stand-in at the sampled height (y=0) of
//! Whitegate's paved court around the spawn and both residents, and its
//! south pier (the 28A ferry device).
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
    key_items::KeyItem,
    toau_missions as tm,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn whitegate(toau: bool, missions: bool) -> Authority {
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
    Authority::new_area(
        CollisionWorld::new([
            [[0., 0., -12.], [30., 0., 18.], [30., 0., -12.]],
            [[0., 0., -12.], [0., 0., 18.], [30., 0., 18.]],
            // The south pier, where the 28A ferry device Tazhaal stands.
            [[-22., 0., -124.], [-2., 0., -104.], [-2., 0., -124.]],
            [[-22., 0., -124.], [-22., 0., -104.], [-2., 0., -104.]],
        ]),
        Vec2::new(z.spawn.x, z.spawn.z),
        z.scene,
        area,
    )
    .unwrap()
    .with_toau_content(toau)
    .unwrap()
    .with_toau_missions(missions)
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
fn root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-toau-missions-{tag}-{}-{}-{}",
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
fn begin(
    root: &std::path::Path,
    toau: bool,
    missions: bool,
    campaign: Option<Campaign>,
    name: &str,
) -> (Host, CharacterEntry, std::path::PathBuf) {
    let store = save::SaveStore::new(root, az::AHT_URHGAN_WHITEGATE.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::new(whitegate(toau, missions), entry.gate(), store);
    entry
        .enter_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, campaign).unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    (host, entry, journal)
}
fn speak_to(host: &mut Host, id: u32) {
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
    send(host, Command::CloseDialogue);
}

#[test]
fn mission_one_saves_save149_journal131_and_continues_cold_exactly() {
    let root = root("walk");
    let store = save::SaveStore::new(&root, az::AHT_URHGAN_WHITEGATE.scene);
    let (mut host, entry, journal) =
        begin(&root, true, true, Some(Campaign::SanDoria), "Mercenary");
    // A save before the line keeps an older format.
    host.save(&store, camera()).unwrap();
    assert!(journal_version(&journal) < 131);
    // Unseeded: walk to Naja and speak; mission 1 completes once.
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert_eq!(host.state().aht.completed(), 1);
    assert!(host.state().key_items.has(KeyItem::SuppliesPackage));
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    speak_to(&mut host, tm::RAILLEFAL);
    assert_eq!(host.state().aht.completed(), 1, "the stop holds");
    assert!(tm::waiting(host.state().aht, false));
    host.save(&store, camera()).unwrap();
    // journal131 is chosen only for a save149 record.
    assert_eq!(journal_version(&journal), 131);
    let saved = host.checkpoint();
    let files = tree(&root);
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(whitegate(true, true), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert_eq!(
            host.state()
                .npcs
                .iter()
                .find(|n| n.id == tm::NAJA_SALAHEEM)
                .unwrap()
                .pages
                .last()
                .unwrap(),
            tm::UNAVAILABLE_NOTE
        );
        drop(host);
        drop(entry);
        assert_eq!(tree(&root), files, "a cold Continue writes nothing");
    }
    // Without the mission capability (toau.rules only, or no policy) the
    // save is refused and nothing on disk changes.
    for (toau, missions) in [(true, false), (false, false)] {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(whitegate(toau, missions), entry.gate(), store.clone());
        assert!(host.continue_character(&mut entry).is_err());
        drop(host);
        drop(entry);
        assert_eq!(tree(&root), files);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_character_off_the_line_keeps_its_exact_bytes_with_or_without_the_policy() {
    let mut out = Vec::new();
    for (toau, missions) in [(false, false), (true, true)] {
        let root = root(if toau { "bytes-on" } else { "bytes-off" });
        let store = save::SaveStore::new(&root, az::AHT_URHGAN_WHITEGATE.scene);
        let (mut host, entry, journal) =
            begin(&root, toau, missions, Some(Campaign::SanDoria), "SameBytes");
        for _ in 0..30 {
            send(
                &mut host,
                Command::Input {
                    movement: Vec2::Y,
                    yaw: 0.,
                },
            );
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        assert!(journal_version(&journal) < 131);
        let saved = host.checkpoint();
        assert!(!saved.aht.used() && !saved.aht_battlefields.used());
        let files = tree(&root);
        drop(host);
        drop(entry);
        // Continued cold in the other shape: exactly the same, unwritten.
        let mut entry = CharacterEntry::load(&root);
        let mut cold = Host::new(whitegate(!toau, !missions), entry.gate(), store.clone());
        cold.continue_character(&mut entry).unwrap();
        assert_eq!(cold.checkpoint(), saved, "toau={toau}");
        drop(cold);
        drop(entry);
        assert_eq!(tree(&root), files);
        out.push((saved, files));
        std::fs::remove_dir_all(root).unwrap();
    }
    assert_eq!(out[0].0, out[1].0, "same checkpoint");
    assert_eq!(out[0].1, out[1].1, "same save and journal bytes");
}

#[test]
fn a_character_without_a_campaign_is_turned_away() {
    let root = root("ineligible");
    let (mut host, entry, _) = begin(&root, true, true, None, "NoNation");
    assert!(host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == tm::NAJA_SALAHEEM)
        .unwrap()
        .pages[0]
        .contains("sworn adventurer"));
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert_eq!(host.state().aht, Default::default());
    assert!(!host.state().key_items.used());
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}
