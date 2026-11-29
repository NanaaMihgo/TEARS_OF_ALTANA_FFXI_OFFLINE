//! Host-level Darkness Named (Chains of Promathia 3-5, 27E): examining the
//! Tahrongi Canyon entrance (a session actor added by the chapter 3
//! capability) opens the battlefield, the host carries the player into The
//! Shrouded Maw through the typed `promathia_zones::MawPassage` with the
//! ordinary live-exit crossing (`pending_exit` + `cross_world`), wakes
//! Diabolos on arrival, saves and Continues mid-fight exactly (save148/BCF2,
//! journal130), carries the player back after a loss, refuses the passage on
//! foot, and a catalog without the chapter 3 zones refuses the save.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    battlefield::{Ledger, Outcome},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    mission_line::Promathia,
    promathia_zones::{self as pz, MawPassage},
};

fn floor(y: f32, x: [f32; 2], zs: [f32; 2]) -> CollisionWorld {
    CollisionWorld::new([
        [[x[0], y, zs[0]], [x[1], y, zs[1]], [x[1], y, zs[0]]],
        [[x[0], y, zs[0]], [x[0], y, zs[1]], [x[1], y, zs[1]]],
    ])
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn binding(z: pz::Zone) -> Binding {
    Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    }
}
fn policies(a: Authority, chapter_three: bool) -> Authority {
    a.with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
        .unwrap()
        .with_cop_spires(true)
        .unwrap()
        .with_cop_chapter_two(true)
        .unwrap()
        .with_cop_chapter_three(chapter_three)
        .unwrap()
}
/// A Tahrongi Canyon plateau (flat, y=8) around the Maw's entrance; its
/// population is empty, the entrance is the capability's session actor.
fn tahrongi() -> Authority {
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: pz::TAHRONGI_SCENE,
                area_ordinal: pz::TAHRONGI_AREA,
                entity_slot: 6720 + u32::from(pz::TAHRONGI_AREA),
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            Vec3::new(-30., 8., -50.),
        )
        .unwrap(),
    );
    policies(
        Authority::new_area(
            floor(8., [-80., 0.], [-70., -10.]),
            Vec2::new(-30., -50.),
            pz::TAHRONGI_SCENE,
            area,
        )
        .unwrap(),
        true,
    )
}
fn maw() -> Authority {
    maw_with(true)
}
/// The Maw's lower hall (flat, y=-40) with Diabolos.
fn maw_with(chapter_three: bool) -> Authority {
    let zone = pz::SHROUDED_MAW;
    let d = pz::MAW_FOES[0];
    let area = Arc::new(
        Definition::new_with_spawn(
            binding(zone),
            vec![Actor {
                id: d.id,
                source_row: d.row,
                name: d.name.into(),
                home: d.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            Vec3::new(-20., -40., 0.),
        )
        .unwrap(),
    );
    policies(
        Authority::new_area(
            floor(-40., [-30., 40.], [-40., 40.]),
            Vec2::new(-20., 0.),
            zone.scene,
            area,
        )
        .unwrap(),
        chapter_three,
    )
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
fn graph(rows: &str) -> Arc<connections::Graph> {
    Arc::new(
        connections::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}\n").as_bytes()).unwrap(),
    )
}
fn journal_version(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"FFXIJRNL");
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}

#[test]
fn darkness_named_crosses_into_the_shrouded_maw_and_continues_exactly() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-cop-maw-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let rows = MawPassage::ALL.map(|p| p.row()).join("\n");
    let routes = graph(&rows);
    let inward = routes.typed_edge(&MawPassage::TahrongiToMaw.row()).unwrap();
    let outward = routes.typed_edge(&MawPassage::MawToTahrongi.row()).unwrap();
    let plateau = save::SaveStore::new(&root, pz::TAHRONGI_SCENE);
    let arena = save::SaveStore::new(&root, pz::SHROUDED_MAW.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(tahrongi(), entry.gate(), plateau.clone(), routes);
    entry
        .enter_with_starting_job("MawWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    // The capability placed the entrance on the plateau floor.
    let e = cm::MAW_ENTRANCE;
    assert!(host.state().npcs.iter().any(|n| n.id == e.id));
    // 1-1 to 3-4 complete with every earlier battlefield won (each step's own
    // talk or fight is covered in world-core).
    let mut cp = host.checkpoint();
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..6 {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    while progress.completed() < pz::DARKNESS_NAMED {
        assert!(progress.complete(&mut keys, &fields).unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
    cp.position = e.home + Vec3::new(0., 0., 1.5);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "nothing open");
    // The entrance opens Darkness Named; once the page closes the host
    // issues the typed passage as its live exit permit.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::DARKNESS_NAMED_BATTLEFIELD)
    );
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(inward));
    host.cross_world(inward, maw(), arena.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        pz::SHROUDED_MAW.area
    );
    assert_eq!(s.player.position, Vec3::new(5., -40., 25.));
    let diabolos = pz::MAW_FOES[0].id;
    assert!(s.npc_visible(diabolos), "woken on arrival");
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the open fight holds the player");
    // Mid-fight: saved in save148 (journal130); two cold Continues are exact.
    host.save(&arena, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::with_connections(maw(), entry.gate(), arena.clone(), graph(&rows));
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert!(host.state().npc_visible(diabolos));
    }
    // A catalog without the chapter 3 zones refuses that save; nothing on
    // disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse =
        Host::with_connections(maw_with(false), entry.gate(), arena.clone(), graph(&rows));
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: carried back to Tahrongi.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(maw(), entry.gate(), arena.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert_eq!(host.state().cop.completed(), pz::DARKNESS_NAMED);
    assert!(!host.state().npc_visible(diabolos));
    assert_eq!(host.pending_exit(), Some(outward));
    host.cross_world(outward, tahrongi(), plateau.clone(), camera())
        .unwrap();
    assert_eq!(host.state().player.position, Vec3::new(-28., 8., -38.));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Walking onto the inward passage on foot is refused.
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(-44.5, 8., -38.);
    let mut blocked = false;
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..30 {
            send(&mut host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            assert_eq!(host.pending_exit(), None);
        }
        send(
            &mut host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        );
        blocked |= host
            .state()
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, world_core::battle::Kind::PassageBlocked(_)));
    }
    assert!(blocked, "the Maw passage refuses a walk");
    assert!(host.state().player.position.x > -47.);
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}
