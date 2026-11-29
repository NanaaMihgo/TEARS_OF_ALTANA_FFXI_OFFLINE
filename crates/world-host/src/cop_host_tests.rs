//! Host-level Chains of Promathia: a real character speaks to Monberaux (the
//! Upper Jeuno session speaker added by the policy) through the ordinary
//! Interact packet, the natural save selects save148, and two cold Continues
//! are identical. A catalog without the policy refuses that save unchanged,
//! and a policy-free save keeps its older format under the policy.
use crate::{identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    key_items::KeyItem,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
/// Upper Jeuno around Coumuna and Monberaux's authored place (flat, y=0).
fn upper_jeuno(cop: bool) -> Authority {
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: cm::UPPER_JEUNO_SCENE,
                area_ordinal: cm::UPPER_JEUNO_AREA,
                entity_slot: 6720 + u32::from(cm::UPPER_JEUNO_AREA),
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x010f404a,
                source_row: 74,
                name: "Coumuna".into(),
                home: Vec3::new(-95., 0., 178.),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            Vec3::new(-100., 0., 180.),
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-130., 0., 150.], [-60., 0., 200.], [-60., 0., 150.]],
            [[-130., 0., 150.], [-130., 0., 200.], [-60., 0., 200.]],
        ]),
        Vec2::new(-100., 180.),
        cm::UPPER_JEUNO_SCENE,
        area,
    )
    .unwrap()
    .with_zilart_content(true)
    .unwrap()
    .with_cop_content(cop)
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
/// The character journal's header version (the host saves through it).
fn journal_version(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"FFXIJRNL");
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}

#[test]
fn promathia_one_one_saves_save148_and_continues_cold_exactly() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-cop-host-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let store = save::SaveStore::new(&root, cm::UPPER_JEUNO_SCENE);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(upper_jeuno(true), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Promathian".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    let monberaux = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == cm::MONBERAUX.id)
        .unwrap()
        .position;
    assert_eq!(monberaux, cm::MONBERAUX.home);
    // A policy-free save first: its format stays pre-148.
    host.save(&store, camera()).unwrap();
    assert!(journal_version(&journal) < 130);
    let plain = host.checkpoint();
    // Walk up to Monberaux and speak: 1-1 completes once.
    let mut cp = host.checkpoint();
    cp.position = monberaux + Vec3::new(0., 0., 1.5);
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().cop.completed(), 1);
    assert!(host.state().key_items.has(KeyItem::MysteriousAmulet));
    send(&mut host, Command::CloseDialogue);
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().cop.completed(), 1);
    host.save(&store, camera()).unwrap();
    // journal130 is chosen only for a save148 record.
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let bytes = std::fs::read(&journal).unwrap();
    drop(host);
    drop(entry);
    // Two cold Continues under the policy are identical and exact.
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(upper_jeuno(true), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert_eq!(host.state().cop.completed(), 1);
        drop(host);
        drop(entry);
    }
    // Without the policy the save is refused and nothing on disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(upper_jeuno(false), entry.gate(), store.clone());
    assert!(host.continue_character(&mut entry).is_err());
    assert!(host.state().npcs.iter().all(|n| n.id != cm::MONBERAUX.id));
    drop(host);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    assert_eq!(files, bytes);
    // The policy-free checkpoint restores identically with the policy off.
    let mut off = upper_jeuno(false);
    off.restore(plain.clone()).unwrap();
    assert_eq!(off.checkpoint(), plain);
    std::fs::remove_dir_all(root).unwrap();
}
