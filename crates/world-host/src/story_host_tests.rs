//! re842: the opened story gates through the host's save: In a Haze of
//! Glory complete (WotG mission 8's gate), WotG mission 14 past status 0
//! and Seekers of Adoulin 2-3's `Timer` ride in `.coalition`'s story bytes;
//! the main file, `.missions` and the old readers' view stay what v117 and
//! v118 accept; Continue gives the progress back, and without the sidecar
//! the records read as those builds read them.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    campaign::Campaign,
    collision::CollisionWorld,
    crystal_war as cw,
    jobs::Job,
    key_items::KeyItem,
    soa, warp_network as wn, wotg,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn western_adoulin() -> Authority {
    let c = world_core::lsb_npcs::row(soa::BRENTON).unwrap().position;
    let (x, y, z, r) = (c.x, c.y, c.z, 6.);
    let floor = CollisionWorld::new([
        [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
        [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
    ]);
    let scene = wn::scene(256).unwrap();
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 256,
                entity_slot: 86235 + 256,
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            c + Vec3::new(3., 0., 3.),
        )
        .unwrap(),
    );
    Authority::new_area(floor, Vec2::ZERO, scene, definition).unwrap()
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-re842-{tag}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    fs::create_dir(&root).unwrap();
    root
}
/// `RE842_STORY_FIXTURE`: a copy of the save folder (for the v117 upgrade
/// tool's proof).
fn keep_fixture(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE842_STORY_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

/// In a Haze of Glory complete through its steps (the battle won).
fn haze_done() -> cw::Log {
    let mut log = cw::Log::story_seed(cw::IN_A_HAZE_OF_GLORY, 1).unwrap();
    assert!(log.enter_haze_instance() && log.haze_instance_won());
    cw::arrive(&mut log, Some(cw::GHOYUS_REVERIE), cw::GARLAIGE_CITADEL_S).unwrap();
    let night = cw::Held {
        mission_seven_done: true,
        hour: 20,
        ..cw::Held::default()
    };
    let a = cw::talk_with(cw::Actor::Rholont, &mut log, night).unwrap();
    assert_eq!(a.completed, Some(cw::IN_A_HAZE_OF_GLORY));
    log
}

#[test]
fn the_opened_story_gates_ride_beside_the_save_and_old_readers_see_their_records() {
    let root = temp_root("story");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // WotG mission 14 at status 3 (the battle won, 4 seen), its gate met
    // by In a Haze of Glory; SoA 2-3 with its `Timer`.
    let log = haze_done();
    assert!(log.mission_eight_met());
    let mut wings = wotg::Progress::wings_seed(wotg::A_NATION_ON_THE_BRINK, 3).unwrap();
    *wings.quests_mut() = log;
    let mut adoulin = soa::Record::adoulin_seed(soa::IN_THE_PRESENCE_OF_ROYALTY).unwrap();
    assert!(adoulin.yorcia_locus().is_some());
    assert!(adoulin.pellucid(500, &mut Vec::new()).is_some());
    assert_eq!(adoulin.mission(), soa::THE_TWIN_WORLD_TREES);
    assert_eq!(adoulin.mission_day(), 501);
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    cp.wotg = wings;
    cp.soa = adoulin;
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    // `.missions` holds mission 14 at status 0 (v118's last), 2-2 for SoA.
    let missions = crate::mission_progress::decode(
        &fs::read(crate::mission_progress::path(&path)).unwrap(),
        &bytes,
    )
    .unwrap();
    assert_eq!(missions.len(), 1);
    assert_eq!(
        missions[0].wotg,
        Some([wotg::A_NATION_ON_THE_BRINK, 0, 0, 0, 0, 0])
    );
    assert_eq!(missions[0].soa.unwrap()[0], soa::AN_AIMLESS_JOURNEY);
    // `.coalition` (version 2) holds the rest.
    let kept = crate::coalition_desk::decode(
        &fs::read(crate::coalition_desk::path(&path)).unwrap(),
        &bytes,
    )
    .unwrap();
    assert_eq!(kept.len(), 1);
    let story = kept[0].story.unwrap();
    assert_eq!(&story[..6], &log.extension().unwrap());
    assert_eq!(&story[6..8], &[wotg::A_NATION_ON_THE_BRINK, 3]);
    assert_eq!(u16::from_le_bytes([story[8], story[9]]), 501);
    keep_fixture(&root);
    let (w, s) = (host.state().wotg, host.state().soa);
    drop(host);
    drop(entry);
    // Continue: everything back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, w);
    assert_eq!(host.state().soa, s);
    assert!(host.state().wotg.quests().mission_eight_met());
    drop(host);
    drop(entry);
    // Without `.coalition`: what v118 reads (mission 14 at status 0, In a
    // Haze of Glory not begun, Perils of the Griffon accepted, SoA 2-2).
    fs::remove_file(crate::coalition_desk::path(&path)).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let v = host.state().wotg;
    let keys = host.state().key_items;
    assert_eq!(
        (v.mission(&keys), v.status()),
        (wotg::A_NATION_ON_THE_BRINK, 0)
    );
    assert_eq!(
        v.quests().status(cw::IN_A_HAZE_OF_GLORY),
        cw::Status::Available
    );
    assert!(v.quests().accepted(cw::PERILS_OF_THE_GRIFFON));
    assert_eq!(v.quests(), log.recorded());
    assert_eq!(host.state().soa.mission(), soa::AN_AIMLESS_JOURNEY);
    drop(host);
    drop(entry);
    // Without `.missions` too: WTG1 at mission 8, SOA1 at 1-6 (v116's view).
    fs::remove_file(crate::mission_progress::path(&path)).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store);
    host.continue_character(&mut entry).unwrap();
    let v = host.state().wotg;
    assert_eq!(v.mission(&keys), wotg::LAST_RECORDED);
    assert_eq!(host.state().soa.mission(), soa::LIFE_ON_THE_FRONTIER);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re842: Garlaige Citadel [S]'s Wooden Crates on In a Haze of Glory's
/// `Prog` 0: 32 plays and the crates lead on into Ghoyu's Reverie.
#[test]
fn the_wooden_crates_play_thirty_two_and_lead_into_ghoyus_reverie() {
    use world_core::authority::{Command, Request};
    use world_core::gate_passages as gp;
    let crates = gp::passage(gp::GARLAIGE_CITADEL_S, gp::WOODEN_CRATES).unwrap();
    let at = Vec3::new(crates.at[0], -crates.at[1], crates.at[2]);
    let scene = wn::scene(gp::GARLAIGE_CITADEL_S).unwrap();
    let (x, y, z, r) = (at.x, at.y, at.z, 6.);
    let floor = CollisionWorld::new([
        [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
        [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
    ]);
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: gp::GARLAIGE_CITADEL_S,
                entity_slot: 6720 + u32::from(gp::GARLAIGE_CITADEL_S),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            at + Vec3::new(3., 0., 3.),
        )
        .unwrap(),
    );
    let authority = Authority::new_area(floor, Vec2::ZERO, scene, definition).unwrap();
    let root = temp_root("crates");
    let store = save::SaveStore::new(&root, scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(authority, entry.gate(), store);
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    cp.wotg = wotg::Progress::story_seed(cw::IN_A_HAZE_OF_GLORY, 0).unwrap();
    cp.position = at + Vec3::new(0., 0., -1.3);
    host.restore(cp).unwrap();
    assert!(host.state().npcs.iter().any(|n| n.id == gp::WOODEN_CRATES));
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command: Command::Interact,
        }
        .encode()
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        host.state().maw_event.map(|(z, e, _, _)| (z, e)),
        Some((gp::GARLAIGE_CITADEL_S, 32))
    );
    assert_eq!(host.state().wotg.quests().haze_progress(), 1);
    let request = host.state().warp_request.expect("the passage");
    assert_eq!(
        wn::destination(request.key).unwrap().arrival.zone,
        gp::GHOYUS_REVERIE
    );
    // Through the passage: the battle opens on the arrival, the shelter key
    // is spent and its six monsters stand in Ghoyu's Reverie.
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command: Command::CloseDialogue,
        }
        .encode()
        .unwrap(),
    )
    .unwrap();
    host.advance(1. / 60.).unwrap();
    let ghoyu_scene = wn::scene(gp::GHOYUS_REVERIE).unwrap();
    assert_eq!(host.pending_service(), Some(ghoyu_scene));
    let (r, y) = (60., 10.);
    let ghoyu = Authority::new_area(
        CollisionWorld::new([
            [[-r, y, -r], [r, y, r], [r, y, -r]],
            [[-r, y, -r], [-r, y, r], [r, y, r]],
        ]),
        Vec2::ZERO,
        ghoyu_scene,
        Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: ghoyu_scene,
                    area_ordinal: gp::GHOYUS_REVERIE,
                    entity_slot: 6720 + u32::from(gp::GHOYUS_REVERIE),
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                Vec3::new(9.667, y, 8.667),
            )
            .unwrap(),
        ),
    )
    .unwrap();
    let store = save::SaveStore::new(&root, ghoyu_scene);
    host.service_travel(ghoyu, store, camera()).unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().area_ordinal,
        gp::GHOYUS_REVERIE
    );
    let battle = s.instance_battle.expect("the Ghoyu's Reverie battle");
    assert_eq!(battle.kind, world_core::instance_battles::Kind::Haze);
    assert!(!s.wotg.quests().shelter_key());
    assert_eq!(
        world_core::instance_battles::Kind::Haze
            .spawns()
            .filter(|m| s.quest_spawn_present(m.id))
            .count(),
        6
    );
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
