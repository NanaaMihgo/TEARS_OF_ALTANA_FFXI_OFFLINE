//! re814: WotG missions 6 and 7 through the host: La Vaule [S]'s arrival
//! event 1 from Jugner Forest [S], the Reinforced Gateway's 2, the
//! battlefield's menu 32000 and the entry into arena 1 (a same-area
//! re-entry that keeps the session battlefield, whose arrival calls
//! Galarhigg up), a save that dismisses (the save holds the released
//! population) and recalls him, the arena
//! gateway's 32003 and the way back out, and the win's zone-in 6 (any
//! arrival at status 2), which makes mission 8 current; Save/Continue as
//! save161 in journal143.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    authority::{Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    key_items::KeyItem,
    warp_network as wn, wotg,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn scene(area: u16) -> u64 {
    wn::scene(area).unwrap()
}
/// Flat 12 m floors at `centres`.
fn floors(centres: &[Vec3]) -> CollisionWorld {
    CollisionWorld::new(centres.iter().flat_map(|c| {
        let (x, y, z, r) = (c.x, c.y, c.z, 6.);
        [
            [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
            [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
        ]
    }))
}
fn area(zone: u16, centres: &[Vec3], spawn: Vec3) -> Authority {
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(zone),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            spawn,
        )
        .unwrap(),
    );
    Authority::new_area(floors(centres), Vec2::ZERO, scene(zone), definition).unwrap()
}
/// La Vaule [S] under its gateways, arena 1 and the battlefield's exits.
fn la_vaule() -> Authority {
    area(
        85,
        &[
            Vec3::new(-112., 0.832, -179.8),
            Vec3::new(-317., 120.832, 380.2),
            Vec3::new(-449.661, 116.5, 361.521),
            Vec3::new(-260.44, -0.134, -156.652),
        ],
        Vec3::new(-111., 0.832, -179.8),
    )
}
fn jugner() -> Authority {
    area(82, &[Vec3::ZERO], Vec3::ZERO)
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
fn stand_by(host: &mut Host, id: u32) {
    let at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .expect("the mission actor stands in its area")
        .position;
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(0.8, 0., 0.);
    host.restore(cp).unwrap();
}
fn examine(host: &mut Host) -> (u16, u16, Option<[i32; 8]>) {
    assert!(send(host, Command::Interact));
    let (zone, event, _, params) = host.state().maw_event.unwrap();
    assert!(send(host, Command::CloseDialogue));
    (zone, event, params)
}
/// The pending re-entry, taken into a fresh La Vaule [S].
fn reenter(host: &mut Host, store: &save::SaveStore) {
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(85)));
    host.service_travel(la_vaule(), store.clone(), camera())
        .unwrap();
}

#[test]
fn missions_six_and_seven_enter_la_vaule_s_and_its_battlefield() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-wotg7-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let jugner_s = save::SaveStore::new(&root, scene(82));
    let vaule_s = save::SaveStore::new(&root, scene(85));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(jugner(), entry.gate(), jugner_s.clone());
    entry
        .enter_with_starting_job("Butterfly".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // Mission 6 current (mission 5 done) with the feather.
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    let keys = cp.key_items;
    let mut p = wotg::Progress::verification_seed(4).unwrap();
    p.arrive(&keys, Some(80), 80).unwrap();
    p.arrive(&keys, Some(80), 81).unwrap();
    assert_eq!(p.mission(&keys), wotg::A_TIMESWEPT_BUTTERFLY);
    cp.wotg = p;
    host.restore(cp).unwrap();
    // Mission 6: La Vaule [S] from Jugner Forest [S] plays 1.
    host.travel(la_vaule(), vaule_s.clone(), camera()).unwrap();
    let s = host.state();
    assert_eq!(s.maw_event.map(|(z, e, _, _)| (z, e)), Some((85, 1)));
    assert_eq!(s.wotg.mission(&s.key_items), wotg::PURPLE_THE_NEW_BLACK);
    // Mission 7: the gateway's 2, then the battlefield's menu and entry.
    stand_by(&mut host, wotg::REINFORCED_GATEWAY);
    assert_eq!(
        examine(&mut host),
        (85, 2, Some(wotg::MISSION_SEVEN_GATEWAY_PARAMS))
    );
    assert_eq!(host.state().wotg.status(), 1);
    assert!(host.state().reentry.is_none());
    assert_eq!(
        examine(&mut host),
        (85, 32000, Some(wotg::BATTLEFIELD_MENU_PARAMS))
    );
    assert!(host.state().wings_field.is_some());
    reenter(&mut host, &vaule_s);
    let s = host.state();
    let at = s.player.position;
    assert!(
        (at - Vec3::new(-320., 120.832, 380.2)).length() < 0.6,
        "{at}"
    );
    // The battlefield crossed the re-entry and called Galarhigg up.
    assert!(s.wings_field.is_some());
    assert!(s.quest_spawn_present(wotg::GALARHIGG));
    assert!(s.npc_visible(wotg::GALARHIGG));
    let released = s.quest_base.clone().unwrap().identity();
    // A save holds the released population; the session's battlefield
    // calls him back.
    host.save(&vaule_s, camera()).unwrap();
    assert_eq!(
        host.state().quest_base.clone().unwrap().identity(),
        released
    );
    assert!(host.state().quest_spawn_present(wotg::GALARHIGG));
    assert!(host.state().wings_field.is_some());
    // The arena gateway leads out: 32003 and the way back to the
    // Reinforced Gateway; the battlefield closes, Galarhigg leaves.
    stand_by(&mut host, wotg::ARENA_GATEWAY);
    assert_eq!(examine(&mut host).1, 32003);
    reenter(&mut host, &vaule_s);
    let s = host.state();
    assert!((s.player.position - Vec3::new(-110., 0.832, -179.8)).length() < 0.6);
    assert!(s.wings_field.is_none());
    assert!(!s.quest_spawn_present(wotg::GALARHIGG));
    assert_eq!(s.wotg.status(), 1);
    // Status 2 (the win's 32001, `wotg_actions` tests): any arrival plays 6
    // and completes mission 7; mission 8 is current.
    let mut cp = host.checkpoint();
    cp.wotg = wotg::Progress::purple_seed(2).unwrap();
    host.restore(cp).unwrap();
    stand_by(&mut host, wotg::ARENA_GATEWAY);
    assert_eq!(examine(&mut host).1, 32003);
    reenter(&mut host, &vaule_s);
    let s = host.state();
    assert_eq!(s.maw_event.map(|(z, e, _, _)| (z, e)), Some((85, 6)));
    assert_eq!(
        s.wotg.mission(&s.key_items),
        wotg::IN_THE_NAME_OF_THE_FATHER
    );
    assert!(s.battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::WingsMission(wotg::PURPLE_THE_NEW_BLACK)
    )));
    // Save/Continue: mission 8 current in save161 of journal143.
    host.save(&vaule_s, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 143u32.to_le_bytes());
    let progress = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(la_vaule(), entry.gate(), vaule_s);
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, progress);
    assert!(host.state().wings_field.is_none());
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
