//! Host-level Ulmia's path (Chains of Promathia 5-3, 27H2): the player walks
//! from Attohwa Chasm into Boneyard Gully through the typed
//! `promathia_zones::UlmiaPassage` with the ordinary live-exit crossing
//! (`pending_exit` + `cross_world`), opens Head Wind at the Dark Miasma (a
//! same-zone fight: the three Shikaree wake where they stand, their pets
//! hidden until their masters call them), saves and
//! Continues mid-fight exactly (save148 with COP1 branch bits of all three
//! paths and a BCF2 ledger, journal130), loses it by time and walks back out;
//! a catalog without the three paths (the r8 shape) refuses the save. The
//! completed line's stop at 6-1 Continues exactly in Bearclaw Pinnacle.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    battlefield::{Ledger, Outcome},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    mission_line::{self as ml, Promathia},
    promathia_zones::{self as pz, UlmiaPassage},
};

/// Flat rectangles, one per (y, x range, z range).
fn floors(parts: &[(f32, [f32; 2], [f32; 2])]) -> CollisionWorld {
    CollisionWorld::new(parts.iter().flat_map(|(y, x, z)| {
        let y = *y;
        [
            [[x[0], y, z[0]], [x[1], y, z[1]], [x[1], y, z[0]]],
            [[x[0], y, z[0]], [x[0], y, z[1]], [x[1], y, z[1]]],
        ]
    }))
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
fn policies(a: Authority, three_paths: bool) -> Authority {
    a.with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
        .unwrap()
        .with_cop_spires(true)
        .unwrap()
        .with_cop_chapter_two(true)
        .unwrap()
        .with_cop_chapter_three(true)
        .unwrap()
        .with_cop_chapter_four(true)
        .unwrap()
        .with_cop_chapter_five(true)
        .unwrap()
        .with_cop_louverance(true)
        .unwrap()
        .with_cop_three_paths(three_paths)
        .unwrap()
}
/// A small floor patch at each actor's own height.
fn patches(zone: pz::Zone) -> Vec<(f32, [f32; 2], [f32; 2])> {
    actors(zone)
        .iter()
        .map(|a| {
            let h = a.home;
            (h.y, [h.x - 1.4, h.x + 1.4], [h.z - 1.4, h.z + 1.4])
        })
        .collect()
}
fn actors(zone: pz::Zone) -> Vec<Actor> {
    pz::ulmia_residents(zone.area)
        .map(|r| Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        })
        .chain(pz::battlefield_foes(zone.area).iter().map(|h| Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        }))
        .collect()
}
/// Attohwa Chasm's south floor (y≈3.1) around the Boneyard exit.
fn attohwa() -> Authority {
    let zone = pz::ATTOHWA_CHASM;
    let area = Arc::new(
        Definition::new_with_spawn(binding(zone), vec![], Vec3::new(-442., 3.1, -30.)).unwrap(),
    );
    policies(
        Authority::new_area(
            floors(&[(3.1, [-470., -410.], [-90., -10.])]),
            Vec2::new(-442., -30.),
            zone.scene,
            area,
        )
        .unwrap(),
        true,
    )
}
fn boneyard() -> Authority {
    boneyard_with(true)
}
/// Boneyard Gully's centre gully: the entry floor (y=0) with the spawn, the
/// arrival and the Dark Miasma; the hunters' floor (y≈-0.2) and the pets'
/// (y≈-0.7); the west tunnel (y=-3.5) of the way back.
fn boneyard_with(three_paths: bool) -> Authority {
    let zone = pz::BONEYARD_GULLY;
    let area =
        Arc::new(Definition::new_with_spawn(binding(zone), actors(zone), zone.spawn).unwrap());
    policies(
        Authority::new_area(
            floors(
                &[
                    (0., [-56., -38.6], [-52., -30.]),
                    (0., [-38.6, -35.4], [-42.6, -30.]),
                    (0., [-35.4, -30.], [-52., -30.]),
                    (0., [-38.6, -35.4], [-52., -45.4]),
                    (-3.5, [-96., -56.], [-63., -56.]),
                ]
                .into_iter()
                .chain(patches(zone).into_iter().filter(|(_, x, _)| x[0] > -20.))
                .chain([(0., [-38.4, -35.6], [-45.4, -42.6])])
                .collect::<Vec<_>>(),
            ),
            zone.spawn.xz(),
            zone.scene,
            area,
        )
        .unwrap(),
        three_paths,
    )
}
/// Bearclaw Pinnacle's first cavern (y≈-0.3) with the Wind Pillar and the
/// Snoll Tzar.
fn bearclaw_with(three_paths: bool) -> Authority {
    let zone = pz::BEARCLAW_PINNACLE;
    let area =
        Arc::new(Definition::new_with_spawn(binding(zone), actors(zone), zone.spawn).unwrap());
    policies(
        Authority::new_area(
            floors(
                &[(-0.12, [-232., -208.], [430., 462.])]
                    .into_iter()
                    .chain(patches(zone))
                    .collect::<Vec<_>>(),
            ),
            zone.spawn.xz(),
            zone.scene,
            area,
        )
        .unwrap(),
        three_paths,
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
fn root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-cop-{tag}-{}-{}-{}",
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
/// Progress at 5-3 with every earlier battlefield and A Century of Hardship
/// won, Louverance's and Tenzen's paths walked and Ulmia's three talks done
/// (each talk and fight is covered in world-core); with `complete`, Head
/// Wind and Flames for the Dead won too, which completes 5-3.
fn seeded(cp: &mut world_core::authority::Checkpoint, complete: bool) {
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..=cm::CENTURY_BATTLEFIELD {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    while progress.completed() < ml::THREE_PATHS {
        assert!(progress
            .complete(&mut keys, &fields.waive(cm::NUNYUNUWI_BATTLEFIELD))
            .unwrap());
    }
    assert!(progress
        .mark(ml::LOUVERANCE_BITS | ml::TENZEN_BITS | (ml::ULMIA_BITS & !ml::ULMIA_PATH))
        .unwrap());
    if complete {
        for i in [cm::HEAD_WIND_BATTLEFIELD, cm::FLAMES_BATTLEFIELD] {
            assert!(fields.enter(i));
            fields.resolve(Outcome::Won);
        }
        assert!(progress.mark(ml::ULMIA_PATH).unwrap());
        assert!(progress
            .complete(&mut keys, &fields.waive(cm::NUNYUNUWI_BATTLEFIELD))
            .unwrap());
        assert_eq!(progress.completed(), ml::FOR_WHOM_THE_VERSE);
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
}
/// From `cp`, walk each way in turn until the host issues a live exit.
fn walk_out(host: &mut Host, cp: &world_core::authority::Checkpoint) -> Option<connections::Exit> {
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..120 {
            send(host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            if let Some(exit) = host.pending_exit() {
                return Some(exit);
            }
        }
    }
    None
}

#[test]
fn head_wind_is_walked_into_from_attohwa_and_continues_exactly() {
    let root = root("head-wind");
    let rows = UlmiaPassage::ALL.map(|p| p.row()).join("\n");
    let routes = graph(&rows);
    let inward = routes
        .typed_edge(&UlmiaPassage::AttohwaToBoneyard.row())
        .unwrap();
    let outward = routes
        .typed_edge(&UlmiaPassage::BoneyardToAttohwa.row())
        .unwrap();
    let chasm = save::SaveStore::new(&root, pz::ATTOHWA_CHASM.scene);
    let gully = save::SaveStore::new(&root, pz::BONEYARD_GULLY.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(attohwa(), entry.gate(), chasm.clone(), routes);
    entry
        .enter_with_starting_job(
            "GullyWalker".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    // Walking south across Attohwa's plane is the live exit into the gully.
    let mut cp = host.checkpoint();
    seeded(&mut cp, false);
    cp.position = inward.source_approach_hint();
    assert_eq!(walk_out(&mut host, &cp), Some(inward));
    host.cross_world(inward, boneyard(), gully.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        pz::BONEYARD_GULLY.area
    );
    let arrival = UlmiaPassage::AttohwaToBoneyard.exit().arrival;
    assert_eq!(s.player.position.xz(), arrival.xz());
    let foes = pz::HEAD_WIND_FOES.map(|f| f.id);
    for id in foes {
        assert!(!s.npc_visible(id), "hidden until Head Wind opens");
    }
    // The Dark Miasma opens Head Wind; the three Shikaree wake where they
    // stand (their pets wait hidden for their masters' calls), and no host
    // passage is issued (a same-zone fight).
    let mut cp = host.checkpoint();
    cp.position = cm::HEAD_WIND_ENTRANCE.home + Vec3::new(0., 0., -1.2);
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::HEAD_WIND_BATTLEFIELD)
    );
    for (i, id) in foes.into_iter().enumerate() {
        assert_eq!(host.state().npc_visible(id), i < 3, "{id:#010x}");
    }
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Mid-fight: save148 (journal130), every path's bits in COP1, the
    // ledger still BCF2; two cold Continues are exact.
    host.save(&gully, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF2");
    assert_eq!(fields[8], cm::HEAD_WIND_BATTLEFIELD as u8 + 1);
    let cop = saved.cop.encode().unwrap();
    assert_eq!(
        u16::from_le_bytes([cop[9], cop[10]]),
        ml::LOUVERANCE_BITS | ml::TENZEN_BITS | (ml::ULMIA_BITS & !ml::ULMIA_PATH)
    );
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host =
            Host::with_connections(boneyard(), entry.gate(), gully.clone(), graph(&rows));
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        for (i, id) in foes.into_iter().enumerate() {
            assert_eq!(host.state().npc_visible(id), i < 3, "{id:#010x}");
        }
    }
    // A catalog without the three paths (the r8 shape) refuses that save;
    // nothing on disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse = Host::with_connections(
        boneyard_with(false),
        entry.gate(),
        gully.clone(),
        graph(&rows),
    );
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: everyone hides, Yoran-Oran's word is
    // kept, and the player stays in the gully.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(boneyard(), entry.gate(), gully.clone(), graph(&rows));
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(!host.state().cop_battlefields.won(cm::HEAD_WIND_BATTLEFIELD));
    assert!(host.state().cop.has(ml::ULMIA_YORAN));
    for id in foes {
        assert!(!host.state().npc_visible(id));
    }
    assert_eq!(host.pending_exit(), None);
    // The west tunnel is the live exit back to Attohwa Chasm.
    let mut cp = host.checkpoint();
    cp.position = outward.source_approach_hint();
    assert_eq!(walk_out(&mut host, &cp), Some(outward));
    host.cross_world(outward, attohwa(), chasm, camera())
        .unwrap();
    let back = UlmiaPassage::BoneyardToAttohwa.exit().arrival;
    assert_eq!(host.state().player.position.xz(), back.xz());
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_six_one_stop_continues_exactly_and_needs_the_three_paths() {
    let root = root("six-one");
    let rows = UlmiaPassage::ALL.map(|p| p.row()).join("\n");
    let pinnacle = save::SaveStore::new(&root, pz::BEARCLAW_PINNACLE.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(
        bearclaw_with(true),
        entry.gate(),
        pinnacle.clone(),
        graph(&rows),
    );
    entry
        .enter_with_starting_job(
            "PillarWalker".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    let mut cp = host.checkpoint();
    seeded(&mut cp, true);
    cp.position = cm::FLAMES_ENTRANCE.home + Vec3::new(0., 0., -1.2);
    host.restore(cp).unwrap();
    // The Wind Pillar is quiet and names the stop; examining opens nothing.
    let pillar = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == cm::FLAMES_ENTRANCE.id)
        .unwrap()
        .pages
        .clone();
    assert_eq!(pillar.last().unwrap(), cm::CHAPTER_SIX_NOTE);
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(!host.state().npc_visible(pz::FLAMES_FOES[0].id));
    host.save(&pinnacle, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    assert_eq!(saved.cop.completed(), ml::FOR_WHOM_THE_VERSE);
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF2");
    assert_eq!(u16::from_le_bytes([fields[14], fields[15]]), 0x1fff);
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::with_connections(
            bearclaw_with(true),
            entry.gate(),
            pinnacle.clone(),
            graph(&rows),
        );
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
    }
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse = Host::with_connections(
        bearclaw_with(false),
        entry.gate(),
        pinnacle.clone(),
        graph(&rows),
    );
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    std::fs::remove_dir_all(root).unwrap();
}
