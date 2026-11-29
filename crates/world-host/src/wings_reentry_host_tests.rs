//! re813: WotG mission 4, "The Queen of the Dance", end to end through the
//! host, with its same-area re-entries (retail's `setPos` into the same
//! zone): the Lion Springs door of Southern San d'Oria [S] (68, 69),
//! Turlough in Upper Jeuno (10172, the Mayakov Show Ticket), the door again
//! (70 and a re-entry), the re-entry's arrival event 152 (another
//! re-entry) and the next one's 153 (complete); then mission 5's arrival
//! event 7 in East Ronfaure [S]. The re-entry is a fresh load of the same
//! area committed in one journal transaction, the population kept, the
//! arrival hooks run from the area itself; Save/Continue keeps the status.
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
/// A flat 24 m floor at `centre`'s height.
fn floor(centre: Vec3) -> CollisionWorld {
    let (x, y, z) = (centre.x, centre.y, centre.z);
    CollisionWorld::new([
        [
            [x - 12., y, z - 12.],
            [x + 12., y, z + 12.],
            [x + 12., y, z - 12.],
        ],
        [
            [x - 12., y, z - 12.],
            [x - 12., y, z + 12.],
            [x + 12., y, z + 12.],
        ],
    ])
}
/// An area of `zone` on a floor around `centre`, spawning at `spawn`.
fn area(zone: u16, centre: Vec3, spawn: Vec3) -> Authority {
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
    Authority::new_area(floor(centre), Vec2::ZERO, scene(zone), definition).unwrap()
}
/// Southern San d'Oria [S] around the Lion Springs door (and the re-entry
/// point beside it), spawning by the door.
fn southern() -> Authority {
    area(80, Vec3::new(98., 0., 105.), Vec3::new(96., 0., 106.))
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

#[test]
fn mission_four_re_enters_southern_san_doria_s_twice_and_mission_five_follows() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-wotg4-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let southern_s = save::SaveStore::new(&root, scene(80));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(southern(), entry.gate(), southern_s.clone());
    entry
        .enter_with_starting_job("QueenFan".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // Mission 4 current with the feather, its gate not yet met.
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    let mut seeded = wotg::Progress::verification_seed(0).unwrap();
    *seeded.quests_mut() =
        world_core::crystal_war::Log::with_completed(world_core::crystal_war::CLAWS_OF_THE_GRIFFON);
    cp.wotg = seeded;
    host.restore(cp).unwrap();
    stand_by(&mut host, wotg::LION_SPRINGS);
    // Retail's gate: the door does nothing yet.
    assert!(send(&mut host, Command::Interact));
    assert!(host.state().maw_event.is_none());
    assert!(send(&mut host, Command::CloseDialogue));
    let mut cp = host.checkpoint();
    cp.wotg = wotg::Progress::verification_seed(0).unwrap();
    host.restore(cp).unwrap();
    assert_eq!(
        examine(&mut host),
        (80, 68, Some(wotg::MISSION_FOUR_TRY_PARAMS))
    );
    assert_eq!(host.state().wotg.status(), 1);
    assert_eq!(examine(&mut host), (80, 69, None));
    assert!(host.state().reentry.is_none());
    // Upper Jeuno: Turlough's 10172 and the ticket.
    let turlough = world_core::lsb_npcs::row(wotg::TURLOUGH).unwrap().position;
    let jeuno_s = save::SaveStore::new(&root, scene(244));
    host.travel(area(244, turlough, turlough), jeuno_s.clone(), camera())
        .unwrap();
    stand_by(&mut host, wotg::TURLOUGH);
    assert_eq!(examine(&mut host), (244, 10172, None));
    let s = host.state();
    assert!(s.wotg.has_ticket(&s.key_items) && s.wotg.status() == 2);
    // Back to the door (no arrival event at status 2).
    host.travel(southern(), southern_s.clone(), camera())
        .unwrap();
    assert!(host.state().maw_event.is_none());
    stand_by(&mut host, wotg::LION_SPRINGS);
    assert_eq!(
        examine(&mut host),
        (80, 70, Some(wotg::MISSION_FOUR_ENTER_PARAMS))
    );
    let request = host.state().reentry.unwrap();
    assert_eq!(request.zone(), 80);
    assert_eq!(host.state().wotg.status(), 3);
    // The permit waits for nothing else: the next advance issues it, for
    // the area the character stands in.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(80)));
    // Another area is refused and the request stays live.
    let east_s = save::SaveStore::new(&root, scene(81));
    assert!(host
        .service_travel(area(81, Vec3::ZERO, Vec3::ZERO), east_s.clone(), camera())
        .is_err());
    assert_eq!(host.state().reentry, Some(request));
    // The re-entry: a fresh Southern San d'Oria [S], the character at
    // retail's setPos point, and the zone-in's 152 (another re-entry).
    host.service_travel(southern(), southern_s.clone(), camera())
        .unwrap();
    let s = host.state();
    let at = s.player.position;
    assert!(
        (at - Vec3::new(100.801, 0., 103.211)).length() < 0.6,
        "{at}"
    );
    let (zone, event, serial, params) = s.maw_event.unwrap();
    assert_eq!(
        (zone, event, serial, params),
        (80, 152, 1, Some(wotg::MISSION_FOUR_DANCE_PARAMS))
    );
    assert_eq!(s.wotg.status(), 4);
    assert!(s.reentry.is_some());
    assert_eq!(host.pending_service(), None);
    // The re-entry was committed: Continue now restores status 4 (the
    // request itself is never saved).
    host.save(&southern_s, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(southern(), entry.gate(), southern_s.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg.status(), 4);
    assert!(host.state().reentry.is_none());
    assert!(host.state().maw_event.is_none());
    // Retail's onZoneIn at status 4 plays 153 on any arrival; take it with
    // a re-entry from the door's 70 (LandSandBoat: status back to 3), then
    // its 152 and the next re-entry's 153.
    stand_by(&mut host, wotg::LION_SPRINGS);
    assert_eq!(examine(&mut host).1, 70);
    assert_eq!(host.state().wotg.status(), 3);
    host.advance(1. / 60.).unwrap();
    host.service_travel(southern(), southern_s.clone(), camera())
        .unwrap();
    assert_eq!(host.state().maw_event.unwrap().1, 152);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(80)));
    host.service_travel(southern(), southern_s.clone(), camera())
        .unwrap();
    let s = host.state();
    let (zone, event, _, params) = s.maw_event.unwrap();
    assert_eq!(
        (zone, event, params),
        (80, 153, Some(wotg::MISSION_FOUR_FINALE_PARAMS))
    );
    assert!(s.reentry.is_none());
    assert_eq!(s.wotg.mission(&s.key_items), wotg::WHILE_THE_CAT_IS_AWAY);
    assert!(!s.wotg.has_ticket(&s.key_items));
    assert!(s.battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::WingsMission(wotg::THE_QUEEN_OF_THE_DANCE)
    )));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), None);
    // Mission 5: East Ronfaure [S] from Southern San d'Oria [S].
    host.travel(area(81, Vec3::ZERO, Vec3::ZERO), east_s, camera())
        .unwrap();
    let s = host.state();
    let (zone, event, _, params) = s.maw_event.unwrap();
    assert_eq!(
        (zone, event, params.unwrap()[1], params.unwrap()[5]),
        (81, 7, 1, 7_733_257)
    );
    assert_eq!(s.wotg.mission(&s.key_items), wotg::A_TIMESWEPT_BUTTERFLY);
    // Save/Continue keeps mission 6 current (save161 in journal143: the
    // WTG1 and CWQ1 records keep their layout).
    let east_s = save::SaveStore::new(&root, scene(81));
    host.save(&east_s, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 143u32.to_le_bytes());
    let progress = host.state().wotg;
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(area(81, Vec3::ZERO, Vec3::ZERO), entry.gate(), east_s);
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, progress);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_re_entry_keeps_the_population_and_lapses_when_cancelled() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-reentry-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let southern_s = save::SaveStore::new(&root, scene(80));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(southern(), entry.gate(), southern_s.clone());
    entry
        .enter_with_starting_job("ReEntry".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    cp.wotg = wotg::Progress::verification_seed(2).unwrap();
    host.restore(cp).unwrap();
    stand_by(&mut host, wotg::LION_SPRINGS);
    let npcs = host.state().npcs.len();
    let population = host.checkpoint().area_combat;
    // Nothing is taken while the dialogue is open.
    assert!(send(&mut host, Command::Interact));
    assert!(host.state().reentry.is_some());
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), None);
    assert!(send(&mut host, Command::CloseDialogue));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_service(), Some(scene(80)));
    // A cancelled re-entry lapses; the door asks for it again.
    host.cancel_exit();
    assert!(host.state().reentry.is_none());
    assert_eq!(host.state().wotg.status(), 3);
    assert_eq!(examine(&mut host).1, 70);
    host.advance(1. / 60.).unwrap();
    host.service_travel(southern(), southern_s.clone(), camera())
        .unwrap();
    // The same area: its actors and the departure's population.
    assert_eq!(host.state().npcs.len(), npcs);
    assert_eq!(host.checkpoint().area_combat, population);
    assert_eq!(host.state().maw_event.unwrap().1, 152);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
