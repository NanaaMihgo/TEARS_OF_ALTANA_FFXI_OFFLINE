//! Host-level Rise of the Zilart Apocalypse Nigh in Empyreal Paradox (27R):
//! a mid-fight save on the second arena writes BCF1 with index 7 open (the
//! unchanged layout) in save148/journal130; two cold Continues are exact and
//! re-encode the same bytes; the r19 shape (no `zilart-paradox.rules`)
//! refuses the save without touching it. While the fight is open the host
//! takes no passage (27Q's way back to Ru'Hmet included); once the time runs
//! out it carries the player back to Ru'Aun Gardens through the typed
//! `NighPassage`. A line finished at the 26S authored outcome Continues
//! exactly in both shapes; one finished in the arena is refused by r19.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::Authority,
    battlefield::{Ledger, Outcome, Record},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    mission_line::{self as ml, Promathia},
    promathia_zones::{self as pz, ParadoxPassage},
    zilart_paradox::{self as zp, NighPassage, AUTHORED, FOUGHT, NIGH_FOES, STEP},
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
/// The r19 shape (`nigh` false) or the r20 shape (with
/// `zilart-paradox.rules` and the pair).
fn policies(a: Authority, nigh: bool) -> Authority {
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
        .with_cop_paradox(true)
        .unwrap()
        .with_zilart_paradox(nigh)
        .unwrap()
}
/// Empyreal Paradox as r20 stages it, on two analytical floors: the first
/// arena (y = 0) and the second (y = 120), each its 80 m square.
fn arena_with(nigh: bool) -> Authority {
    let z = pz::EMPYREAL_PARADOX;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 93,
    };
    let actors = pz::DAWN_FOES
        .iter()
        .chain(&NIGH_FOES)
        .map(|h| Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let square = |x0: f32, z0: f32, y: f32| {
        [
            [[x0, y, z0], [x0 + 80., y, z0 + 80.], [x0 + 80., y, z0]],
            [[x0, y, z0], [x0, y, z0 + 80.], [x0 + 80., y, z0 + 80.]],
        ]
    };
    let [a, b] = square(480., 480., 0.);
    let [c, d] = square(-560., 480., 120.);
    let floor = CollisionWorld::new([a, b, c, d]);
    let area = Arc::new(Definition::new_with_spawn(binding, actors, z.spawn).unwrap());
    policies(
        Authority::new_area(floor, Vec2::new(z.spawn.x, z.spawn.z), z.scene, area).unwrap(),
        nigh,
    )
}
fn graph() -> Arc<connections::Graph> {
    let rows = NighPassage::ALL
        .map(|p| p.row())
        .into_iter()
        .chain(ParadoxPassage::ALL.map(|p| p.row()))
        .collect::<Vec<_>>()
        .join("\n");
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
        "ffxi-zilart-{tag}-{}-{}-{}",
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
/// Chains of Promathia finished with Dawn won in Empyreal Paradox, and Zilart
/// through `completed` steps with every earlier battlefield won, step 19 at
/// `nigh` (each talk and fight is covered in world-core).
fn seeded(cp: &mut world_core::authority::Checkpoint, completed: u8, nigh: usize) {
    let (mut progress, mut keys) = (ml::PromathiaProgress::default(), cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    let skipped = [
        cm::DALHAM_BATTLEFIELD,
        cm::NUNYUNUWI_BATTLEFIELD,
        cm::DAWN_BATTLEFIELD,
    ];
    while !progress.finished() {
        let step = progress.completed();
        for (i, b) in world_core::battlefield::PROMATHIA.iter().enumerate() {
            if b.step == step && !skipped.contains(&i) {
                assert!(fields.enter(i));
                fields.resolve(Outcome::Won);
            }
        }
        if step == ml::THREE_PATHS {
            assert!(progress
                .mark(ml::LOUVERANCE_BITS | ml::TENZEN_BITS | ml::ULMIA_BITS)
                .unwrap());
        }
        let view = skipped.iter().fold(fields, |v, i| v.waive(*i));
        assert!(progress.complete(&mut keys, &view).unwrap());
    }
    let mut zilart = ml::Progress::default();
    let mut record = Record::default();
    while zilart.completed() < completed {
        let step = zilart.completed();
        for (i, b) in world_core::battlefield::ZILART.iter().enumerate() {
            if b.step == step && (step != STEP || i == nigh) {
                assert!(record.enter(i));
                record.resolve(Outcome::Won);
            }
        }
        assert!(zilart.complete(&mut keys, &record).unwrap());
    }
    cp.cop = progress;
    cp.cop_battlefields = fields;
    cp.zilart = zilart;
    cp.battlefields = record;
    cp.key_items = keys;
}
fn begin(
    root: &std::path::Path,
    name: &str,
) -> (Host, CharacterEntry, save::SaveStore, std::path::PathBuf) {
    let store = save::SaveStore::new(root, pz::EMPYREAL_PARADOX.scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(arena_with(true), entry.gate(), store.clone(), graph());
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
/// Two cold Continues in the r20 shape are exact; the r19 shape refuses
/// (`refused`) or Continues it exactly, and a refusal changes nothing on
/// disk.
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
            Host::with_connections(arena_with(true), entry.gate(), store.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), *saved);
        assert_eq!(
            host.checkpoint().battlefields.encode().unwrap(),
            saved.battlefields.encode().unwrap()
        );
    }
    let files = std::fs::read(journal).unwrap();
    let mut entry = CharacterEntry::load(root);
    let mut r19 = Host::with_connections(arena_with(false), entry.gate(), store.clone(), graph());
    let result = r19.continue_character(&mut entry);
    assert_eq!(result.is_err(), refused, "{result:?}");
    if !refused {
        assert_eq!(r19.checkpoint(), *saved);
    }
    drop(r19);
    drop(entry);
    if refused {
        assert_eq!(std::fs::read(journal).unwrap(), files);
    }
}

#[test]
fn the_nigh_fight_continues_exactly_in_bcf1_and_is_lost_on_time() {
    let root = root("nigh");
    let (mut host, entry, store, journal) = begin(&root, "NighFighter");
    // At step 19, the fight open (the Pincerstone opened it; the host carried
    // the player here), standing at the arrival on the second arena.
    let mut cp = host.checkpoint();
    seeded(&mut cp, STEP, FOUGHT);
    assert!(cp.cop.finished());
    assert!(cp.battlefields.enter(FOUGHT));
    cp.position = zp::ARRIVAL;
    host.restore(cp).unwrap();
    for h in NIGH_FOES {
        assert!(host.state().npc_visible(h.id), "{}", h.name);
    }
    assert!(!host.state().npc_visible(pz::DAWN_FOES[0].id));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the fight holds the player");
    // Mid-fight save148/journal130: BCF1, index 7 open, wins 0-5.
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF1");
    assert_eq!(fields[8], FOUGHT as u8 + 1);
    assert_eq!(fields[14..16], 0x3fu16.to_le_bytes());
    drop(host);
    drop(entry);
    continues(&root, &store, &journal, &saved, true);
    // The time running out loses it: the pair hides, step 19 stays open, and
    // the host carries the player back to Ru'Aun Gardens, not to Ru'Hmet.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(arena_with(true), entry.gate(), store.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    let mut cp = host.checkpoint();
    let mut bytes = cp.battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.battlefields = Record::decode(&bytes).unwrap();
    host.restore(cp).unwrap();
    host.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(host.state().battlefields.active(), None);
    assert!(!host.state().battlefields.won(FOUGHT));
    assert!(!host.state().npc_visible(NIGH_FOES[0].id));
    assert_eq!(host.state().zilart.completed(), STEP);
    host.advance(1. / 60.).unwrap();
    let exit = host.pending_exit().expect("carried back to Ru'Aun Gardens");
    assert_eq!(
        (exit.source(), exit.destination()),
        (
            pz::EMPYREAL_PARADOX.scene,
            world_core::zilart_zones::RU_AUN_GARDENS.scene
        )
    );
    assert_eq!(
        exit.arrival_hint().0,
        NighPassage::ParadoxToRuAun.exit().arrival
    );
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn finished_lines_continue_and_r19_refuses_only_the_fought_nigh() {
    for (nigh, refused) in [(AUTHORED, false), (FOUGHT, true)] {
        let root = root("nigh-finished");
        let (mut host, entry, store, journal) = begin(&root, "NighFinisher");
        let mut cp = host.checkpoint();
        seeded(&mut cp, STEP + 2, nigh);
        assert!(cp.zilart.finished());
        // Standing on Promathia's arena: 27Q's way out applies there.
        cp.position = pz::EMPYREAL_PARADOX.spawn + Vec3::Z;
        host.restore(cp).unwrap();
        for h in NIGH_FOES {
            assert!(!host.state().npc_visible(h.id));
        }
        host.save(&store, camera()).unwrap();
        assert_eq!(journal_version(&journal), 130, "no journal format change");
        let saved = host.checkpoint();
        let b = saved.battlefields.encode().unwrap();
        assert_eq!(&b[..8], b"FFXIBCF1");
        assert_eq!(b[14..16], (0x3fu16 | 1 << nigh).to_le_bytes());
        host.advance(1. / 60.).unwrap();
        let exit = host.pending_exit().expect("27Q's way back to Ru'Hmet");
        assert_eq!(exit.destination(), pz::GARDEN_OF_RU_HMET.scene);
        drop(host);
        drop(entry);
        continues(&root, &store, &journal, &saved, refused);
        std::fs::remove_dir_all(root).unwrap();
    }
}
