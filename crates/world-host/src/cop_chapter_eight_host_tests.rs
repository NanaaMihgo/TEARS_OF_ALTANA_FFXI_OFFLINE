//! Host-level Chains of Promathia chapter 8 (27J): in the Grand Palace of
//! Hu'Xzoi's entry hall the Cermet Portal (a population resident) opens A
//! Fate Decided (a same-zone fight; Ix'ghrah wakes where it stands), and a
//! mid-fight save writes the wide BCF3 ledger (index 21 open) in
//! save148/journal130; two cold Continues are exact and re-encode the same
//! bytes, a catalog without chapter 8 (the r11 shape) refuses the save
//! without touching it, and the time running out loses the fight. The walk
//! up the hall's north stair into The Garden of Ru'Hmet is sealed until 8-2
//! is complete, the walk back to Al'Taieu never is, and the 8-4 Dawn stop
//! Continues exactly with all 23 wins. From 27K, a line finished through
//! Dawn's authored outcome (all 24 wins) Continues exactly in the r13 shape
//! and is refused, untouched, without the Dawn policy.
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
    mission_line::{self as ml, Promathia},
    promathia_zones::{self as pz, ChapterEightPassage},
};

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
fn policies(a: Authority, eight: bool) -> Authority {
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
        .with_cop_three_paths(true)
        .unwrap()
        .with_cop_chapters_six_seven(true)
        .unwrap()
        .with_cop_chapter_eight(eight)
        .unwrap()
}
/// Hu'Xzoi's population (27J): the Cermet Portal, Ix'ghrah and the hall's
/// two field hostiles, at their authored homes.
fn palace_actors() -> Vec<Actor> {
    let z = pz::GRAND_PALACE_OF_HU_XZOI;
    pz::chapter_eight_residents(z.area)
        .map(|r| Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        })
        .chain(
            pz::field_hostiles(z.area)
                .iter()
                .chain(pz::battlefield_foes(z.area))
                .map(|h| Actor {
                    id: h.id,
                    source_row: h.row,
                    name: h.name.into(),
                    home: h.home,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }),
        )
        .collect()
}
/// The entry hall as in the bake: its long floor (y≈-0.625), the west arm
/// (y≈-0.5), the two lower arm ends (y≈-4.5) and the north stair (y≈3.88).
fn hall() -> CollisionWorld {
    floors(&[
        (-0.625, [-30., -10.], [-405., -234.]),
        (-0.5, [-60., -30.], [-325., -315.]),
        (-4.5, [45., 60.], [-325., -315.]),
        (-4.5, [-100., -85.], [-325., -315.]),
        (3.88, [-30., -10.], [-234., -200.]),
    ])
}
fn palace_with(eight: bool) -> Authority {
    let z = pz::GRAND_PALACE_OF_HU_XZOI;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let area = Arc::new(Definition::new_with_spawn(binding, palace_actors(), z.spawn).unwrap());
    policies(
        Authority::new_area(hall(), Vec2::new(z.spawn.x, z.spawn.z), z.scene, area).unwrap(),
        eight,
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
fn rows() -> String {
    ChapterEightPassage::touching(pz::GRAND_PALACE_OF_HU_XZOI.scene)
        .map(|p| p.row())
        .collect::<Vec<_>>()
        .join("\n")
}
fn graph() -> Arc<connections::Graph> {
    Arc::new(
        connections::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{}\n", rows()).as_bytes()).unwrap(),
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
/// Progress through `completed` steps with every battlefield of an earlier
/// step won and every path walked (each talk and fight is covered in
/// world-core).
fn seeded(cp: &mut world_core::authority::Checkpoint, completed: u8) {
    let (mut progress, mut keys) = (ml::PromathiaProgress::default(), cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    while progress.completed() < completed {
        let step = progress.completed();
        for (i, b) in world_core::battlefield::PROMATHIA.iter().enumerate() {
            // A pre-27L save: 7-4 completed without Dalham (a late
            // battlefield this r12/r13 shape cannot stage).
            // 27Q: Dawn's Empyreal Paradox fight is not in this shape.
            if b.step == step
                && i != cm::DALHAM_BATTLEFIELD
                && i != cm::NUNYUNUWI_BATTLEFIELD
                && i != cm::PARADOX_BATTLEFIELD
            {
                assert!(fields.enter(i));
                fields.resolve(Outcome::Won);
            }
        }
        if step == ml::THREE_PATHS {
            assert!(progress
                .mark(ml::LOUVERANCE_BITS | ml::TENZEN_BITS | ml::ULMIA_BITS)
                .unwrap());
        }
        assert!(progress
            .complete(
                &mut keys,
                &fields
                    .waive(cm::DALHAM_BATTLEFIELD)
                    .waive(cm::NUNYUNUWI_BATTLEFIELD)
                    .waive(cm::PARADOX_BATTLEFIELD)
            )
            .unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
}
fn begin(
    root: &std::path::Path,
    name: &str,
) -> (Host, CharacterEntry, save::SaveStore, std::path::PathBuf) {
    let palace = save::SaveStore::new(root, pz::GRAND_PALACE_OF_HU_XZOI.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(palace_with(true), entry.gate(), palace.clone(), graph());
    entry
        .enter_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    (host, entry, palace, journal)
}
/// Walk from `at` in each direction until a live exit is issued, or report
/// whether a crossing was refused.
fn walk(
    host: &mut Host,
    cp: &world_core::authority::Checkpoint,
) -> (Option<connections::Exit>, bool) {
    let mut blocked = false;
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..90 {
            send(host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            if let Some(exit) = host.pending_exit() {
                return (Some(exit), blocked);
            }
        }
        send(
            host,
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
    (None, blocked)
}

#[test]
fn a_fate_decided_opens_in_the_palace_hall_and_continues_exactly_in_bcf3() {
    let root = root("fate-decided");
    let (mut host, entry, palace, journal) = begin(&root, "HallWalker");
    let ghrah = pz::IXGHRAH_FOES[0].id;
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::A_FATE_DECIDED);
    cp.position = cm::IXGHRAH_ENTRANCE.home + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(ghrah), "hidden until opened");
    // The Cermet Portal opens A Fate Decided; Ix'ghrah wakes where it
    // stands, and no host passage is issued (a same-zone fight).
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::IXGHRAH_BATTLEFIELD)
    );
    assert!(host.state().npc_visible(ghrah));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Mid-fight: save148 (journal130) with the wide BCF3 ledger, index 21
    // open; two cold Continues are exact and re-encode the same bytes.
    host.save(&palace, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x1f_ffff
    );
    let packed = u32::from_le_bytes(fields[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, cm::IXGHRAH_BATTLEFIELD as u32 + 1);
    assert_eq!((packed >> 18) & 0xff, 0);
    assert_eq!(saved.cop.completed(), ml::A_FATE_DECIDED);
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host =
            Host::with_connections(palace_with(true), entry.gate(), palace.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert_eq!(host.checkpoint().cop_battlefields.encode().unwrap(), fields);
        assert!(host.state().npc_visible(ghrah));
    }
    // A catalog without chapter 8 (the r11 shape) refuses that save;
    // nothing on disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse =
        Host::with_connections(palace_with(false), entry.gate(), palace.clone(), graph());
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: Ix'ghrah hides, the wins are kept and
    // the player stays in the hall.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(palace_with(true), entry.gate(), palace.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    let packed = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    bytes[12..16]
        .copy_from_slice(&(packed & !(world_core::battlefield::WIDE_TICKS - 1) | 1).to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(!host.state().cop_battlefields.won(cm::IXGHRAH_BATTLEFIELD));
    assert!(host
        .state()
        .cop_battlefields
        .won(cm::RUAERN_BATTLEFIELDS[2]));
    assert!(!host.state().npc_visible(ghrah));
    assert_eq!(host.state().cop.completed(), ml::A_FATE_DECIDED);
    assert_eq!(host.pending_exit(), None);
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_stair_to_ru_hmet_opens_only_after_a_fate_decided_and_dawn_continues_exactly() {
    // The capability needs chapters 6 and 7 (and so every earlier one).
    let z = pz::GRAND_PALACE_OF_HU_XZOI;
    let bare = || {
        let binding = Binding {
            scene: z.scene,
            area_ordinal: z.area,
            entity_slot: z.entity_slot(),
            entity_source: z.entity_source,
            area_source: 92,
        };
        let area = Arc::new(Definition::new_with_spawn(binding, palace_actors(), z.spawn).unwrap());
        Authority::new_area(hall(), Vec2::new(z.spawn.x, z.spawn.z), z.scene, area)
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
    };
    assert!(bare()
        .with_cop_chapter_eight(true)
        .is_err_and(|e| e.contains("chapters 2 to 7")));
    assert!(bare().with_cop_chapter_eight(false).is_ok());
    let root = root("ru-hmet-stair");
    let (mut host, entry, palace, journal) = begin(&root, "StairWalker");
    let routes = graph();
    let up = routes
        .typed_edge(&ChapterEightPassage::PalaceToGarden.row())
        .unwrap();
    let back = routes
        .typed_edge(&ChapterEightPassage::PalaceToAltaieu.row())
        .unwrap();
    // At 8-2 the north stair refuses the walk into Ru'Hmet.
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::A_FATE_DECIDED);
    cp.position = Vec3::new(-20., 3.88, -221.5);
    let (crossed, blocked) = walk(&mut host, &cp);
    assert!(crossed.is_none() && blocked, "sealed before 8-2");
    assert!(host.state().player.position.z < -219.);
    // The way back to Al'Taieu is open at the same step.
    let mut south = cp.clone();
    south.position = Vec3::new(-20., -0.625, -394.5);
    assert_eq!(walk(&mut host, &south).0, Some(back));
    // Once 8-2 is complete the same walk is the live exit into Ru'Hmet.
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::WHEN_ANGELS_FALL);
    cp.position = Vec3::new(-20., 3.88, -221.5);
    assert_eq!(walk(&mut host, &cp).0, Some(up));
    // The 8-4 stop: every chapter 8 battlefield won, nothing open; the
    // Cermet Portal names the wait; two cold Continues are exact.
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::DAWN);
    cp.position = cm::IXGHRAH_ENTRANCE.home + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    let portal = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == cm::IXGHRAH_ENTRANCE.id)
        .unwrap()
        .pages
        .clone();
    assert_eq!(portal.last().unwrap(), cm::DAWN_NOTE);
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().cop_battlefields.active(), None);
    host.save(&palace, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    assert_eq!(saved.cop.completed(), ml::DAWN);
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x7f_ffff
    );
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host =
            Host::with_connections(palace_with(true), entry.gate(), palace.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
    }
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse =
        Host::with_connections(palace_with(false), entry.gate(), palace.clone(), graph());
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    std::fs::remove_dir_all(root).unwrap();
}

/// 27K: the r13 shape adds the Dawn policy (`with_cop_dawn`).
fn palace_dawn(dawn: bool) -> Authority {
    palace_with(true).with_cop_dawn(dawn).unwrap()
}

#[test]
fn a_finished_line_after_the_authored_dawn_continues_exactly_and_needs_the_dawn_policy() {
    let root = root("dawn-finished");
    let palace = save::SaveStore::new(&root, pz::GRAND_PALACE_OF_HU_XZOI.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(palace_dawn(true), entry.gate(), palace.clone(), graph());
    entry
        .enter_with_starting_job("DawnWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    // Every step through 8-4 complete (Dawn's authored record won, each
    // talk and fight covered in world-core); the Zilart record is untouched.
    let mut cp = host.checkpoint();
    let zilart = (cp.zilart, cp.battlefields);
    seeded(&mut cp, ml::DAWN + 1);
    assert!(cp.cop.finished());
    host.restore(cp).unwrap();
    host.save(&palace, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130, "no journal format change");
    let saved = host.checkpoint();
    assert_eq!((saved.zilart, saved.battlefields), zilart);
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0xff_ffff,
        "all 24 battlefields, Dawn's authored one included"
    );
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host =
            Host::with_connections(palace_dawn(true), entry.gate(), palace.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert_eq!(host.checkpoint().cop_battlefields.encode().unwrap(), fields);
        assert_eq!(
            host.checkpoint().cop.encode().unwrap(),
            saved.cop.encode().unwrap()
        );
    }
    // The r12 shape (no Dawn policy) and the r11 shape refuse it; nothing on
    // disk changes.
    let files = std::fs::read(&journal).unwrap();
    for shape in [palace_dawn(false), palace_with(false)] {
        let mut entry = CharacterEntry::load(&root);
        let mut refuse = Host::with_connections(shape, entry.gate(), palace.clone(), graph());
        assert!(refuse.continue_character(&mut entry).is_err());
    }
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    std::fs::remove_dir_all(root).unwrap();
}
