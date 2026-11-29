//! Host-level Chains of Promathia 7-4 with Dalham (27L): in Bibiki Bay the
//! "???" (a population resident) opens Dalham's battlefield (a same-zone
//! fight; Dalham wakes where he stands) once Boggelmann and the
//! Cryptonberries are won, and a mid-fight save writes the wide BCF3 ledger
//! (index 24 open) in save148/journal130. Two cold Continues are exact and
//! re-encode the same bytes; a catalog without Bibiki Bay (the r13 shape)
//! refuses the save without touching it; the time running out loses the
//! fight. The trail's dead end walks to Buburimu Peninsula. A line that
//! completed 7-4 without Dalham (an r13 save) Continues exactly in the r14
//! shape, finished or not.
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
    promathia_zones::{self as pz, BibikiPassage},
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
/// The r13 shape (`bibiki` false: the Dawn policy, no Bibiki Bay) or the
/// r14 shape.
fn policies(a: Authority, bibiki: bool) -> Authority {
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
        .with_cop_chapter_eight(true)
        .unwrap()
        .with_cop_dawn(true)
        .unwrap()
        .with_cop_bibiki(bibiki)
        .unwrap()
}
/// Bibiki Bay's population (27L): the "???" and Dalham at their homes.
fn bibiki_actors() -> Vec<Actor> {
    let z = pz::BIBIKI_BAY;
    pz::bibiki_residents(z.area)
        .map(|r| Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        })
        .chain(pz::battlefield_foes(z.area).iter().map(|h| Actor {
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
/// The mainland as in the bake: the spawn canyon (y≈28.17), the palm
/// basin (y=28) and the north-western trail (y≈44.5).
fn mainland() -> CollisionWorld {
    floors(&[
        (28.166666, [100., 135.], [220., 255.]),
        (28., [110., 175.], [430., 495.]),
        (44.5, [86., 104.], [900., 950.]),
    ])
}
fn bibiki_with(bibiki: bool) -> Authority {
    let z = pz::BIBIKI_BAY;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let area = Arc::new(Definition::new_with_spawn(binding, bibiki_actors(), z.spawn).unwrap());
    policies(
        Authority::new_area(mainland(), Vec2::new(z.spawn.x, z.spawn.z), z.scene, area).unwrap(),
        bibiki,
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
    let rows = BibikiPassage::ALL.map(|p| p.row()).to_vec().join("\n");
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
/// Progress through `completed` steps with every battlefield of an earlier
/// step won and every path walked; `dalham` says whether 7-4 was completed
/// with Dalham (r14) or without him (r13 and earlier).
fn seeded(cp: &mut world_core::authority::Checkpoint, completed: u8, dalham: bool) {
    let (mut progress, mut keys) = (ml::PromathiaProgress::default(), cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    while progress.completed() < completed {
        let step = progress.completed();
        for (i, b) in world_core::battlefield::PROMATHIA.iter().enumerate() {
            if b.step == step
                && (dalham || i != cm::DALHAM_BATTLEFIELD)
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
        // A pre-27O save: 5-1 completed at its authored outcome.
        let view = if dalham {
            fields
        } else {
            fields.waive(cm::DALHAM_BATTLEFIELD)
        }
        .waive(cm::NUNYUNUWI_BATTLEFIELD)
        .waive(cm::PARADOX_BATTLEFIELD);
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
    let bay = save::SaveStore::new(root, pz::BIBIKI_BAY.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(bibiki_with(true), entry.gate(), bay.clone(), graph());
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
    (host, entry, bay, journal)
}
/// Two cold Continues of the saved character in the r14 shape are exact;
/// the r13 shape refuses (`refused`) or Continues it exactly, and a refusal
/// changes nothing on disk.
fn continues(
    root: &std::path::Path,
    bay: &save::SaveStore,
    journal: &std::path::Path,
    saved: &world_core::authority::Checkpoint,
    refused: bool,
) {
    for _ in 0..2 {
        let mut entry = CharacterEntry::load(root);
        let mut host =
            Host::with_connections(bibiki_with(true), entry.gate(), bay.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), *saved);
        assert_eq!(
            host.checkpoint().cop_battlefields.encode().unwrap(),
            saved.cop_battlefields.encode().unwrap()
        );
    }
    let files = std::fs::read(journal).unwrap();
    let mut entry = CharacterEntry::load(root);
    let mut r13 = Host::with_connections(bibiki_with(false), entry.gate(), bay.clone(), graph());
    let result = r13.continue_character(&mut entry);
    assert_eq!(result.is_err(), refused, "{result:?}");
    if !refused {
        assert_eq!(r13.checkpoint(), *saved);
    }
    drop(r13);
    drop(entry);
    if refused {
        assert_eq!(std::fs::read(journal).unwrap(), files);
    }
}

#[test]
fn dalham_opens_in_bibiki_bay_and_continues_exactly_in_bcf3() {
    let root = root("dalham");
    let (mut host, entry, bay, journal) = begin(&root, "BayWalker");
    let dalham = pz::DALHAM_FOES[0].id;
    // At 7-4 with Boggelmann and the Cryptonberries won (r14: Dalham due).
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::CALM_BEFORE_THE_STORM, true);
    for i in [cm::BOGGELMANN_BATTLEFIELD, cm::CRYPTONBERRY_BATTLEFIELD] {
        assert!(cp.cop_battlefields.enter(i));
        cp.cop_battlefields.resolve(Outcome::Won);
    }
    cp.position = cm::DALHAM_ENTRANCE.home + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    assert!(!host.state().npc_visible(dalham), "hidden until opened");
    assert!(send(&mut host, Command::Interact));
    send(&mut host, Command::CloseDialogue);
    assert_eq!(
        host.state().cop_battlefields.active_index(),
        Some(cm::DALHAM_BATTLEFIELD)
    );
    assert!(host.state().npc_visible(dalham));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    // Mid-fight save148/journal130: wide BCF3, index 24 open.
    host.save(&bay, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    let packed = u32::from_le_bytes(fields[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, cm::DALHAM_BATTLEFIELD as u32 + 1);
    assert_eq!(saved.cop.completed(), ml::CALM_BEFORE_THE_STORM);
    drop(host);
    drop(entry);
    continues(&root, &bay, &journal, &saved, true);
    // The time running out loses it: Dalham hides, 7-4 stays open.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(bibiki_with(true), entry.gate(), bay.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    assert!(host.state().npc_visible(dalham));
    let mut cp = host.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    let packed = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    bytes[12..16]
        .copy_from_slice(&(packed & !(world_core::battlefield::WIDE_TICKS - 1) | 1).to_le_bytes());
    cp.cop_battlefields = Ledger::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().cop_battlefields.active(), None);
    assert!(!host.state().cop_battlefields.won(cm::DALHAM_BATTLEFIELD));
    assert!(host
        .state()
        .cop_battlefields
        .won(cm::BOGGELMANN_BATTLEFIELD));
    assert!(!host.state().npc_visible(dalham));
    assert_eq!(host.state().cop.completed(), ml::CALM_BEFORE_THE_STORM);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn old_saves_past_seven_four_continue_and_the_trail_walks_to_buburimu() {
    // The capability needs chapters 6 and 7 (and so every earlier one).
    let z = pz::BIBIKI_BAY;
    let bare = || {
        let binding = Binding {
            scene: z.scene,
            area_ordinal: z.area,
            entity_slot: z.entity_slot(),
            entity_source: z.entity_source,
            area_source: 92,
        };
        let area = Arc::new(Definition::new_with_spawn(binding, bibiki_actors(), z.spawn).unwrap());
        Authority::new_area(mainland(), Vec2::new(z.spawn.x, z.spawn.z), z.scene, area)
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
    };
    assert!(bare()
        .with_cop_bibiki(true)
        .is_err_and(|e| e.contains("chapters 1 to 7")));
    assert!(bare().with_cop_bibiki(false).is_ok());
    let root = root("bibiki-old");
    let (mut host, entry, bay, journal) = begin(&root, "OldWalker");
    // The trail's dead end is the live exit to Buburimu Peninsula.
    let out = graph()
        .typed_edge(&BibikiPassage::BibikiToBuburimu.row())
        .unwrap();
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(97., 44.5, 934.5);
    let mut issued = None;
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..90 {
            send(&mut host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            if let Some(exit) = host.pending_exit() {
                issued = Some(exit);
                break;
            }
        }
        if issued.is_some() {
            break;
        }
    }
    assert_eq!(issued, Some(out));
    // An r13 save past 7-4, completed without Dalham: exact in r14 and r13.
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::WARRIORS_PATH, false);
    assert!(!cp.cop_battlefields.won(cm::DALHAM_BATTLEFIELD));
    cp.position = cm::DALHAM_ENTRANCE.home + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    // Dalham is never asked for: the "???" is quiet and opens nothing.
    let pages = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == cm::DALHAM_ENTRANCE.id)
        .unwrap()
        .pages
        .clone();
    assert!(pages[0].contains("Dalham is gone"), "{pages:?}");
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    assert_eq!(host.state().cop_battlefields.active(), None);
    host.save(&bay, camera()).unwrap();
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    continues(&root, &bay, &journal, &saved, false);
    // The same line finished without Dalham (24 wins): exact in both.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(bibiki_with(true), entry.gate(), bay.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::DAWN + 1, false);
    host.restore(cp).unwrap();
    assert!(host.state().cop.finished());
    host.save(&bay, camera()).unwrap();
    let finished = host.checkpoint();
    assert_eq!(
        u32::from_le_bytes(
            finished.cop_battlefields.encode().unwrap()[8..12]
                .try_into()
                .unwrap()
        ),
        0xff_ffff
    );
    drop(host);
    drop(entry);
    continues(&root, &bay, &journal, &finished, false);
    // Finished with Dalham (all 25 wins): exact in r14, refused by r13.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(bibiki_with(true), entry.gate(), bay.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::DAWN + 1, true);
    host.restore(cp).unwrap();
    host.save(&bay, camera()).unwrap();
    let all = host.checkpoint();
    assert_eq!(
        u32::from_le_bytes(
            all.cop_battlefields.encode().unwrap()[8..12]
                .try_into()
                .unwrap()
        ),
        0x1ff_ffff
    );
    drop(host);
    drop(entry);
    continues(&root, &bay, &journal, &all, true);
    std::fs::remove_dir_all(root).unwrap();
}
