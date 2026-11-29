//! Host-level Chains of Promathia 5-1 with Nunyunuwi (27O): in Pso'Xja's
//! extended shape the Stone Door (a session actor) opens Nunyunuwi's
//! battlefield (a same-zone fight; he wakes where he stands) and a mid-fight
//! save writes the wide BCF3 ledger (index 25 open) in save148/journal130.
//! Two cold Continues are exact and re-encode the same bytes; a catalog
//! without the extended shape (the r16 shape) refuses the save without
//! touching it; the time running out loses the fight. A save that
//! completed 5-1 at the r16 authored outcome Continues exactly in both
//! shapes, and one that won Nunyunuwi is refused by r16.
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
    promathia_zones::{self as pz, VahzlPassage},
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
/// The r16 shape (`psoxja` false: chapter 5, Pso'Xja's 27E population) or
/// the r17 shape (its extended population).
fn policies(a: Authority, psoxja: bool) -> Authority {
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
        .with_cop_psoxja(psoxja)
        .unwrap()
}
/// Pso'Xja's extended population (27O): the 27E field hostiles, the
/// gargoyles and Nunyunuwi, on one analytical floor (y = 0).
fn psoxja_actors() -> Vec<Actor> {
    let z = pz::PSOXJA;
    pz::field_hostiles(z.area)
        .iter()
        .chain(pz::psoxja_foes(z.area))
        .chain(pz::psoxja_opponents(z.area))
        .map(|h| Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home.with_y(0.),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect()
}
/// The hub level (y = 0) and the spawn chamber below it.
fn tower() -> CollisionWorld {
    let s = pz::PSOXJA.spawn;
    floors(&[
        (0., [-40., 40.], [20., 80.]),
        (s.y, [s.x - 6., s.x + 6.], [s.z - 6., s.z + 6.]),
    ])
}
fn psoxja_with(psoxja: bool) -> Authority {
    let z = pz::PSOXJA;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let area = Arc::new(Definition::new_with_spawn(binding, psoxja_actors(), z.spawn).unwrap());
    policies(
        Authority::new_area(tower(), Vec2::new(z.spawn.x, z.spawn.z), z.scene, area).unwrap(),
        psoxja,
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
fn graph() -> Arc<connections::Graph> {
    let rows = VahzlPassage::ALL.map(|p| p.row()).to_vec().join("\n");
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
/// Progress through `completed` steps (at most 5-1's) with every earlier
/// battlefield won; `nunyunuwi` says whether 5-1 was completed on his win
/// (r17) or at the authored outcome (r16 and earlier).
fn seeded(cp: &mut world_core::authority::Checkpoint, completed: u8, nunyunuwi: bool) {
    let (mut progress, mut keys) = (ml::PromathiaProgress::default(), cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    while progress.completed() < completed {
        let step = progress.completed();
        for (i, b) in world_core::battlefield::PROMATHIA.iter().enumerate() {
            if b.step == step && (nunyunuwi || i != cm::NUNYUNUWI_BATTLEFIELD) {
                assert!(fields.enter(i));
                fields.resolve(Outcome::Won);
            }
        }
        let view = if nunyunuwi {
            fields
        } else {
            fields.waive(cm::NUNYUNUWI_BATTLEFIELD)
        };
        assert!(progress.complete(&mut keys, &view).unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
}
fn begin(
    root: &std::path::Path,
    name: &str,
) -> (Host, CharacterEntry, save::SaveStore, std::path::PathBuf) {
    let store = save::SaveStore::new(root, pz::PSOXJA.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(psoxja_with(true), entry.gate(), store.clone(), graph());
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
    (host, entry, store, journal)
}
/// Two cold Continues of the saved character in the r17 shape are exact;
/// the r16 shape refuses (`refused`) or Continues it exactly, and a refusal
/// changes nothing on disk.
fn continues(
    root: &std::path::Path,
    store: &save::SaveStore,
    journal: &std::path::Path,
    saved: &world_core::authority::Checkpoint,
    refused: bool,
) {
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(root);
        let mut host =
            Host::with_connections(psoxja_with(true), entry.gate(), store.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), *saved);
        assert_eq!(
            host.checkpoint().cop_battlefields.encode().unwrap(),
            saved.cop_battlefields.encode().unwrap()
        );
    }
    let files = std::fs::read(journal).unwrap();
    let mut entry = CharacterEntry::load(root);
    let mut r16 = Host::with_connections(psoxja_with(false), entry.gate(), store.clone(), graph());
    let result = r16.continue_character(&mut entry);
    assert_eq!(result.is_err(), refused, "{result:?}");
    if !refused {
        assert_eq!(r16.checkpoint(), *saved);
    }
    drop(r16);
    drop(entry);
    if refused {
        assert_eq!(std::fs::read(journal).unwrap(), files);
    }
}
/// Stand beside the Stone Door (west of it, clear of the Vahzl plane).
fn at_door(cp: &mut world_core::authority::Checkpoint) {
    cp.position = cm::STONE_DOOR.home - Vec3::new(1.2, 0., 0.);
}

#[test]
fn nunyunuwi_opens_at_the_stone_door_and_continues_exactly_in_bcf3() {
    let root = root("nunyunuwi");
    let (mut host, entry, store, journal) = begin(&root, "DoorWalker");
    let nunyunuwi = pz::NUNYUNUWI_FOES[0].id;
    // At 5-1 (r17: Nunyunuwi due).
    let mut cp = host.checkpoint();
    seeded(&mut cp, pz::ENDURING_TUMULT, true);
    at_door(&mut cp);
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(nunyunuwi), "hidden until opened");
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::NUNYUNUWI_BATTLEFIELD)
    );
    assert_eq!(host.state().cop.completed(), pz::ENDURING_TUMULT);
    assert!(host.state().npc_visible(nunyunuwi));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Mid-fight save148/journal130: wide BCF3, index 25 open.
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    let packed = u32::from_le_bytes(fields[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, cm::NUNYUNUWI_BATTLEFIELD as u32 + 1);
    drop(host);
    drop(entry);
    continues(&root, &store, &journal, &saved, true);
    // The time running out loses it: Nunyunuwi hides, 5-1 stays open.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(psoxja_with(true), entry.gate(), store.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    assert!(host.state().npc_visible(nunyunuwi));
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    let packed = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    bytes[12..16]
        .copy_from_slice(&(packed & !(world_core::battlefield::WIDE_TICKS - 1) | 1).to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(!host.state().cop_battlefields.won(cm::NUNYUNUWI_BATTLEFIELD));
    assert!(!host.state().npc_visible(nunyunuwi));
    assert_eq!(host.state().cop.completed(), pz::ENDURING_TUMULT);
    // That save, back at 5-1 with no record, Continues in both shapes.
    host.save(&store, camera()).unwrap();
    let lost = host.checkpoint();
    drop(host);
    drop(entry);
    continues(&root, &store, &journal, &lost, false);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn saves_past_five_one_continue_in_both_shapes_unless_they_won_nunyunuwi() {
    // The capability needs chapter 5 (and so every earlier one).
    let z = pz::PSOXJA;
    let bare = || {
        let binding = Binding {
            scene: z.scene,
            area_ordinal: z.area,
            entity_slot: z.entity_slot(),
            entity_source: z.entity_source,
            area_source: 92,
        };
        let area = Arc::new(Definition::new_with_spawn(binding, psoxja_actors(), z.spawn).unwrap());
        Authority::new_area(tower(), Vec2::new(z.spawn.x, z.spawn.z), z.scene, area)
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
    };
    assert!(bare()
        .with_cop_psoxja(true)
        .is_err_and(|e| e.contains("chapter 5")));
    assert!(bare().with_cop_psoxja(false).is_ok());
    let root = root("psoxja-old");
    let (mut host, entry, store, journal) = begin(&root, "OldDoorWalker");
    // An r16 save past 5-1, completed at the authored outcome: exact in
    // r17 and r16. The door stands open and opens nothing.
    let mut cp = host.checkpoint();
    seeded(&mut cp, pz::DESIRES_OF_EMPTINESS, false);
    assert!(!cp.cop_battlefields.won(cm::NUNYUNUWI_BATTLEFIELD));
    at_door(&mut cp);
    host.restore(cp).unwrap();
    let pages = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == cm::STONE_DOOR.id)
        .unwrap()
        .pages
        .clone();
    assert!(pages[0].contains("stands open"), "{pages:?}");
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(!host.state().npc_visible(pz::NUNYUNUWI_FOES[0].id));
    host.save(&store, camera()).unwrap();
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    continues(&root, &store, &journal, &saved, false);
    // Past 5-1 on Nunyunuwi's win: exact in r17, refused by r16.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(psoxja_with(true), entry.gate(), store.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    seeded(&mut cp, pz::DESIRES_OF_EMPTINESS, true);
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let won = host.checkpoint();
    assert!(won.cop_battlefields.won(cm::NUNYUNUWI_BATTLEFIELD));
    drop(host);
    drop(entry);
    continues(&root, &store, &journal, &won, true);
    std::fs::remove_dir_all(root).unwrap();
}
