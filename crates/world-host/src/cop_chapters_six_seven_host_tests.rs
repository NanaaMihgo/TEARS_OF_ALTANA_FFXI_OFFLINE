//! Host-level Chains of Promathia chapters 6 and 7 (27I): in Sealion's Den's
//! extended population the Iron Gate opens The Warrior's Path (a same-zone
//! fight; Tenzen wakes where he stands), and a mid-fight save writes the
//! wide BCF3 ledger (index 17 open) in save148/journal130; two cold
//! Continues are exact and re-encode the same bytes, a catalog without
//! chapters 6 and 7 (the r10 shape) refuses the save without touching it,
//! and the time running out loses the fight. The completed line's stop at
//! 8-1 Continues exactly with all eighteen wins in BCF3.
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
    promathia_zones as pz,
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
fn policies(a: Authority, six_seven: bool) -> Authority {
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
        .with_cop_chapters_six_seven(six_seven)
        .unwrap()
}
/// Sealion's Den's extended population (27I): Prishe, the Airship Door and
/// the Iron Gate, the seven One to be Feared opponents and Tenzen.
fn den_actors() -> Vec<Actor> {
    let z = pz::SEALIONS_DEN;
    pz::chapter_four_residents(z.area)
        .chain(pz::late_residents(z.area))
        .map(|r| Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        })
        .chain(pz::late_foes(z.area).iter().map(|h| Actor {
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
/// The middle airship's deck: its side decks (y≈151.148) and its raised
/// centre strip (y≈151.348), as in the bake.
fn den_with(six_seven: bool) -> Authority {
    let z = pz::SEALIONS_DEN;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let area = Arc::new(Definition::new_with_spawn(binding, den_actors(), z.spawn).unwrap());
    policies(
        Authority::new_area(
            floors(&[
                (151.148, [-12., -2.6], [130., 175.]),
                (151.148, [2.6, 12.], [130., 175.]),
                (151.348, [-2.6, 2.6], [130., 175.]),
            ]),
            Vec2::new(z.spawn.x, z.spawn.z),
            z.scene,
            area,
        )
        .unwrap(),
        six_seven,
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
    Arc::new(connections::Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap())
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
/// Progress at 7-5 with every earlier battlefield won and every path
/// walked (each talk and fight is covered in world-core); with `complete`,
/// The Warrior's Path won too, which completes 7-5 (the stop at 8-1).
fn seeded(cp: &mut world_core::authority::Checkpoint, complete: bool) {
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    for i in 0..cm::WARRIORS_PATH_BATTLEFIELD {
        assert!(fields.enter(i));
        fields.resolve(Outcome::Won);
    }
    while progress.completed() < ml::THREE_PATHS {
        assert!(progress
            .complete(&mut keys, &fields.waive(cm::NUNYUNUWI_BATTLEFIELD))
            .unwrap());
    }
    assert!(progress
        .mark(ml::LOUVERANCE_BITS | ml::TENZEN_BITS | ml::ULMIA_BITS)
        .unwrap());
    while progress.completed() < ml::WARRIORS_PATH {
        assert!(progress
            .complete(
                &mut keys,
                &fields
                    .waive(cm::DALHAM_BATTLEFIELD)
                    .waive(cm::NUNYUNUWI_BATTLEFIELD)
            )
            .unwrap());
    }
    if complete {
        assert!(fields.enter(cm::WARRIORS_PATH_BATTLEFIELD));
        fields.resolve(Outcome::Won);
        assert!(progress
            .complete(
                &mut keys,
                &fields
                    .waive(cm::DALHAM_BATTLEFIELD)
                    .waive(cm::NUNYUNUWI_BATTLEFIELD)
            )
            .unwrap());
        assert_eq!(progress.completed(), ml::GARDEN_OF_ANTIQUITY);
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
}
fn begin(
    root: &std::path::Path,
    name: &str,
) -> (Host, CharacterEntry, save::SaveStore, std::path::PathBuf) {
    let den = save::SaveStore::new(root, pz::SEALIONS_DEN.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(den_with(true), entry.gate(), den.clone(), graph());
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
    (host, entry, den, journal)
}

#[test]
fn the_warriors_path_opens_in_sealions_den_and_continues_exactly_in_bcf3() {
    let root = root("warriors-path");
    let (mut host, entry, den, journal) = begin(&root, "DeckWalker");
    let tenzen = pz::TENZEN_FOES[0].id;
    let mut cp = host.checkpoint();
    seeded(&mut cp, false);
    cp.position = cm::WARRIORS_PATH_ENTRANCE.home + Vec3::new(0., 0., -1.2);
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(tenzen), "hidden until opened");
    // The Iron Gate opens The Warrior's Path; Tenzen wakes where he stands,
    // and no host passage is issued (a same-zone fight).
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::WARRIORS_PATH_BATTLEFIELD)
    );
    assert!(host.state().npc_visible(tenzen));
    for f in pz::FEARED_FOES {
        assert!(!host.state().npc_visible(f.id));
    }
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Mid-fight: save148 (journal130) with the wide BCF3 ledger, index 17
    // open; two cold Continues are exact and re-encode the same bytes.
    host.save(&den, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x1ffff
    );
    let packed = u32::from_le_bytes(fields[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, cm::WARRIORS_PATH_BATTLEFIELD as u32 + 1);
    assert_eq!((packed >> 18) & 0xff, 0);
    assert_eq!(saved.cop.completed(), ml::WARRIORS_PATH);
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::with_connections(den_with(true), entry.gate(), den.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert_eq!(host.checkpoint().cop_battlefields.encode().unwrap(), fields);
        assert!(host.state().npc_visible(tenzen));
    }
    // A catalog without chapters 6 and 7 (the r10 shape) refuses that save;
    // nothing on disk changes.
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse = Host::with_connections(den_with(false), entry.gate(), den.clone(), graph());
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    // The time running out loses it: Tenzen hides, the wins are kept and
    // the player stays on the deck.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(den_with(true), entry.gate(), den.clone(), graph());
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
    assert!(!host
        .state()
        .cop_battlefields
        .won(cm::WARRIORS_PATH_BATTLEFIELD));
    assert!(host
        .state()
        .cop_battlefields
        .won(cm::CRYPTONBERRY_BATTLEFIELD));
    assert!(!host.state().npc_visible(tenzen));
    assert_eq!(host.state().cop.completed(), ml::WARRIORS_PATH);
    assert_eq!(host.pending_exit(), None);
    drop(host);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_eight_one_stop_continues_exactly_and_needs_chapters_six_and_seven() {
    let root = root("eight-one");
    let (mut host, entry, den, journal) = begin(&root, "GateWatcher");
    let mut cp = host.checkpoint();
    seeded(&mut cp, true);
    cp.position = cm::WARRIORS_PATH_ENTRANCE.home + Vec3::new(0., 0., -1.2);
    host.restore(cp).unwrap();
    // The Iron Gate is quiet and names the stop; examining opens nothing.
    let gate = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == cm::WARRIORS_PATH_ENTRANCE.id)
        .unwrap()
        .pages
        .clone();
    assert_eq!(gate.last().unwrap(), cm::CHAPTER_EIGHT_NOTE);
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(host
        .state()
        .key_items
        .has(world_core::key_items::KeyItem::LightOfAltaieu));
    host.save(&den, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    assert_eq!(saved.cop.completed(), ml::GARDEN_OF_ANTIQUITY);
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x3ffff
    );
    assert_eq!(u32::from_le_bytes(fields[12..16].try_into().unwrap()), 0);
    drop(host);
    drop(entry);
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::with_connections(den_with(true), entry.gate(), den.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved);
        assert_eq!(host.checkpoint().cop_battlefields.encode().unwrap(), fields);
    }
    let files = std::fs::read(&journal).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut refuse = Host::with_connections(den_with(false), entry.gate(), den.clone(), graph());
    assert!(refuse.continue_character(&mut entry).is_err());
    drop(refuse);
    drop(entry);
    assert_eq!(std::fs::read(&journal).unwrap(), files);
    std::fs::remove_dir_all(root).unwrap();
}
