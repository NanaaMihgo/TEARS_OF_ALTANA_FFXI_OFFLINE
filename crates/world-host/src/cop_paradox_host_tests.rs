//! Host-level Chains of Promathia 8-4 Dawn in Empyreal Paradox (27Q): a
//! mid-fight save in the arena writes the wide BCF3 ledger (index 26 open)
//! in save148/journal130; two cold Continues are exact and re-encode the
//! same bytes; the r18 shape (no `cop-paradox.rules`) refuses the save
//! without touching it; the time running out loses the fight and the host
//! then carries the player back to Ru'Hmet through the typed
//! `ParadoxPassage`. A finished line won in the arena is refused by r18,
//! and one finished at the 27K authored outcome Continues exactly in both
//! shapes.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::Authority,
    battlefield::{Ledger, Outcome},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    mission_line::{self as ml, Promathia},
    promathia_zones::{self as pz, ParadoxPassage},
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
/// The r18 shape (`paradox` false: chapter 8 with the Dawn policy) or the
/// r19 shape (with `cop-paradox.rules` and Empyreal Paradox).
fn policies(a: Authority, paradox: bool) -> Authority {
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
        .with_cop_paradox(paradox)
        .unwrap()
}
/// The first arena: Promathia at his authored home on one analytical floor
/// (y = 0) spanning the arena's 80 m square.
fn arena_with(paradox: bool) -> Authority {
    let z = pz::EMPYREAL_PARADOX;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let actors = pz::DAWN_FOES
        .iter()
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
    let floor = CollisionWorld::new([
        [[480., 0., 480.], [560., 0., 560.], [560., 0., 480.]],
        [[480., 0., 480.], [480., 0., 560.], [560., 0., 560.]],
    ]);
    let area = Arc::new(Definition::new_with_spawn(binding, actors, z.spawn).unwrap());
    policies(
        Authority::new_area(floor, Vec2::new(z.spawn.x, z.spawn.z), z.scene, area).unwrap(),
        paradox,
    )
}
fn graph() -> Arc<connections::Graph> {
    let rows = ParadoxPassage::ALL.map(|p| p.row()).to_vec().join("\n");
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
/// Progress through `completed` steps with every earlier battlefield won and
/// every path walked (each talk and fight is covered in world-core);
/// Dalham and Nunyunuwi are not in this shape. Dawn, if completed, is won at
/// `dawn` (the authored index 23 or the fight, 26).
fn seeded(cp: &mut world_core::authority::Checkpoint, completed: u8, dawn: usize) {
    let (mut progress, mut keys) = (ml::PromathiaProgress::default(), cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    while progress.completed() < completed {
        let step = progress.completed();
        for (i, b) in world_core::battlefield::PROMATHIA.iter().enumerate() {
            let skipped = [
                cm::DALHAM_BATTLEFIELD,
                cm::NUNYUNUWI_BATTLEFIELD,
                cm::DAWN_BATTLEFIELD,
                cm::PARADOX_BATTLEFIELD,
            ];
            if b.step == step && (i == dawn || !skipped.contains(&i)) {
                assert!(fields.enter(i));
                fields.resolve(Outcome::Won);
            }
        }
        if step == ml::THREE_PATHS {
            assert!(progress
                .mark(ml::LOUVERANCE_BITS | ml::TENZEN_BITS | ml::ULMIA_BITS)
                .unwrap());
        }
        let other = if dawn == cm::DAWN_BATTLEFIELD {
            cm::PARADOX_BATTLEFIELD
        } else {
            cm::DAWN_BATTLEFIELD
        };
        let view = fields
            .waive(cm::DALHAM_BATTLEFIELD)
            .waive(cm::NUNYUNUWI_BATTLEFIELD)
            .waive(other);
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
/// Two cold Continues in the r19 shape are exact; the r18 shape refuses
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
            host.checkpoint().cop_battlefields.encode().unwrap(),
            saved.cop_battlefields.encode().unwrap()
        );
    }
    let files = std::fs::read(journal).unwrap();
    let mut entry = CharacterEntry::load(root);
    let mut r18 = Host::with_connections(arena_with(false), entry.gate(), store.clone(), graph());
    let result = r18.continue_character(&mut entry);
    assert_eq!(result.is_err(), refused, "{result:?}");
    if !refused {
        assert_eq!(r18.checkpoint(), *saved);
    }
    drop(r18);
    drop(entry);
    if refused {
        assert_eq!(std::fs::read(journal).unwrap(), files);
    }
}

#[test]
fn the_dawn_fight_continues_exactly_in_bcf3_and_is_lost_on_time() {
    let root = root("paradox");
    let (mut host, entry, store, journal) = begin(&root, "DawnFighter");
    let promathia = pz::DAWN_FOES[0].id;
    // At Dawn, the fight open (the portal opened it; the host carried the
    // player here), standing at the arrival.
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::DAWN, cm::PARADOX_BATTLEFIELD);
    assert!(cp.cop_battlefields.enter(cm::PARADOX_BATTLEFIELD));
    cp.position = pz::EMPYREAL_PARADOX.spawn;
    host.restore(cp).unwrap();
    assert!(host.state().npc_visible(promathia));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the fight holds the player");
    // Mid-fight save148/journal130: wide BCF3, index 26 open.
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    let fields = saved.cop_battlefields.encode().unwrap();
    assert_eq!(&fields[..8], b"FFXIBCF3");
    let packed = u32::from_le_bytes(fields[12..16].try_into().unwrap());
    assert_eq!(packed >> 26, cm::PARADOX_BATTLEFIELD as u32 + 1);
    assert_eq!(
        u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        0x7f_ffff
    );
    drop(host);
    drop(entry);
    continues(&root, &store, &journal, &saved, true);
    // The time running out loses it: Promathia hides, Dawn stays open, and
    // the host carries the player back to Ru'Hmet.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(arena_with(true), entry.gate(), store.clone(), graph());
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
    assert!(!host.state().cop_battlefields.won(cm::PARADOX_BATTLEFIELD));
    assert!(!host.state().npc_visible(promathia));
    assert_eq!(host.state().cop.completed(), ml::DAWN);
    host.advance(1. / 60.).unwrap();
    let exit = host.pending_exit().expect("carried back to Ru'Hmet");
    assert_eq!(
        (exit.source(), exit.destination()),
        (pz::EMPYREAL_PARADOX.scene, pz::GARDEN_OF_RU_HMET.scene)
    );
    assert_eq!(
        exit.arrival_hint().0,
        ParadoxPassage::ParadoxToRuHmet.exit().arrival
    );
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn finished_lines_continue_in_r19_and_r18_refuses_only_the_fought_dawn() {
    // The capability needs the Dawn policy.
    let z = pz::EMPYREAL_PARADOX;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let bare = Authority::new_area(
        CollisionWorld::new([[[480., 0., 480.], [560., 0., 560.], [560., 0., 480.]]]),
        Vec2::new(z.spawn.x, z.spawn.z),
        z.scene,
        Arc::new(Definition::new_with_spawn(binding, vec![], z.spawn).unwrap()),
    )
    .unwrap()
    .with_zilart_content(true)
    .unwrap()
    .with_cop_content(true)
    .unwrap();
    assert!(bare
        .with_cop_paradox(true)
        .is_err_and(|e| e.contains("Dawn policy")));
    for (dawn, refused) in [
        (cm::DAWN_BATTLEFIELD, false),
        (cm::PARADOX_BATTLEFIELD, true),
    ] {
        let root = root("paradox-finished");
        let (mut host, entry, store, journal) = begin(&root, "DawnFinisher");
        let mut cp = host.checkpoint();
        let zilart = (cp.zilart, cp.battlefields);
        seeded(&mut cp, ml::DAWN + 1, dawn);
        assert!(cp.cop.finished());
        cp.position = pz::EMPYREAL_PARADOX.spawn + Vec3::Z;
        host.restore(cp).unwrap();
        assert!(!host.state().npc_visible(pz::DAWN_FOES[0].id));
        host.save(&store, camera()).unwrap();
        assert_eq!(journal_version(&journal), 130, "no journal format change");
        let saved = host.checkpoint();
        assert_eq!((saved.zilart, saved.battlefields), zilart);
        assert_eq!(
            u32::from_le_bytes(
                saved.cop_battlefields.encode().unwrap()[8..12]
                    .try_into()
                    .unwrap()
            ),
            0x7f_ffff | 1 << dawn
        );
        drop(host);
        drop(entry);
        continues(&root, &store, &journal, &saved, refused);
        std::fs::remove_dir_all(root).unwrap();
    }
}
