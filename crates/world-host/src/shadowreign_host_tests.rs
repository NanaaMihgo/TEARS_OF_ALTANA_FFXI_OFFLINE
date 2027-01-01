//! re750: the Shadowreign ([S]) areas are locked until the Cavernous Maw
//! unlock (`world_core::shadowreign`). Over the catalog's own Southern San
//! d'Oria <-> Southern San d'Oria [S] rows (re727): the walk west through the
//! present-day strip is refused without the Pure White Feather and open
//! with it; a character saved inside the [S] area without the feather is
//! carried back through the area's own return crossing to its present-day
//! arrival on Continue (the ordinary live-exit permit and `cross_world`),
//! and stays where it is with the feather.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;
use world_core::{
    area::{Binding, Definition},
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    key_items::KeyItem,
};

const PRESENT: u64 = 0x6ed946f79fedf682;
const PAST: u64 = 0x102861f8f31e73ca;
const ROWS: &str = "6ed946f79fedf682\t102861f8f31e73ca\tX\t-128\t-1\t-30.1\t-28.5\t-3\t1\t-93.33333587646484\t6\t74.66666412353516\t-1.3089969\t1.8325957\n102861f8f31e73ca\t6ed946f79fedf682\tX\t-89.333336\t1\t73.866664\t75.466664\t4.8\t7.2\t-124.5\t-1\t-29.3\t1.5707963\t-1.5707963";

fn floor(y: f32, x: [f32; 2], zs: [f32; 2]) -> CollisionWorld {
    CollisionWorld::new([
        [[x[0], y, zs[0]], [x[1], y, zs[1]], [x[1], y, zs[0]]],
        [[x[0], y, zs[0]], [x[0], y, zs[1]], [x[1], y, zs[1]]],
    ])
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn area(scene: u64, ordinal: u16, collision: CollisionWorld, spawn: Vec3) -> Authority {
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 6720 + u32::from(ordinal),
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            spawn,
        )
        .unwrap(),
    );
    Authority::new_area(collision, spawn.xz(), scene, definition).unwrap()
}
/// Southern San d'Oria's Westgate square (flat, y = -1) around the strip.
fn southern() -> Authority {
    area(
        PRESENT,
        230,
        floor(-1., [-140., -100.], [-50., -10.]),
        Vec3::new(-120., -1., -29.3),
    )
}
/// Southern San d'Oria [S] (flat, y = 6) around its return line.
fn past() -> Authority {
    area(
        PAST,
        80,
        floor(6., [-110., -80.], [60., 90.]),
        Vec3::new(-95., 6., 74.7),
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
    Arc::new(
        connections::Graph::parse(format!("FFXI_CONNECTIONS_V2\n{ROWS}\n").as_bytes()).unwrap(),
    )
}
fn root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-shadowreign-{tag}-{}-{}-{}",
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
/// Walk from `cp` in each direction for half a second: whether a crossing
/// was refused, and the exit the host issued, if any.
fn walk(
    host: &mut Host,
    cp: &world_core::authority::Checkpoint,
) -> (bool, Option<connections::Exit>) {
    let mut blocked = false;
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..30 {
            send(host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            if let Some(exit) = host.pending_exit() {
                return (blocked, Some(exit));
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
    (blocked, None)
}

#[test]
fn nobody_walks_into_the_past() {
    let root = root("walk");
    let routes = graph();
    assert!(!routes.pair_edge(PRESENT, PAST).unwrap().walked());
    assert!(!routes.pair_edge(PAST, PRESENT).unwrap().walked());
    let store = save::SaveStore::new(&root, PRESENT);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(southern(), entry.gate(), store, routes);
    entry
        .enter_with_starting_job("PastWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.position = Vec3::new(-127.4, -1., -29.3);
    let (blocked, exit) = walk(&mut host, &cp);
    assert!(!blocked && exit.is_none(), "nothing there");
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    let (_, exit) = walk(&mut host, &cp);
    assert_eq!(exit, None, "only a Cavernous Maw leads there");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_save_inside_the_locked_past_returns_to_the_present_arrival() {
    let root = root("save");
    let routes = graph();
    let back = routes.pair_edge(PAST, PRESENT).unwrap();
    let inside = save::SaveStore::new(&root, PAST);
    let outside = save::SaveStore::new(&root, PRESENT);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(past(), entry.gate(), inside.clone(), routes);
    entry
        .enter_with_starting_job("PastSaver".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    // A character standing in the [S] area from before the lock.
    host.save(&inside, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(past(), entry.gate(), inside.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(back), "carried back");
    host.cross_world(back, southern(), outside.clone(), camera())
        .unwrap();
    let s = host.state();
    assert_eq!(s.area.as_ref().unwrap().binding().area_ordinal, 230);
    assert_eq!(s.player.position.xz(), back.arrival_hint().0.xz());
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "home in the present");
    // The move is durable: Continue resumes in the present.
    host.save(&outside, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(southern(), entry.gate(), outside.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        230
    );
    drop(host);
    drop(entry);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_save_inside_the_past_with_the_feather_stays() {
    let root = root("stay");
    let inside = save::SaveStore::new(&root, PAST);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(past(), entry.gate(), inside.clone(), graph());
    entry
        .enter_with_starting_job("PastStayer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items.grant(KeyItem::PureWhiteFeather);
    host.restore(cp).unwrap();
    host.save(&inside, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(past(), entry.gate(), inside.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    assert!(host.state().key_items.has(KeyItem::PureWhiteFeather));
    for _ in 0..5 {
        host.advance(1. / 60.).unwrap();
    }
    assert_eq!(host.pending_exit(), None);
    drop(host);
    drop(entry);
    let _ = std::fs::remove_dir_all(root);
}

/// re752: a save154 (TEL1, re751) made inside the locked past is carried
/// back like a save153 one, and keeps its registrations in a journal136.
#[test]
fn a_save154_inside_the_locked_past_returns_with_its_warp_book() {
    use world_core::warp_network::{Key, Network};
    let root = root("save154");
    let routes = graph();
    let back = routes.pair_edge(PAST, PRESENT).unwrap();
    let inside = save::SaveStore::new(&root, PAST);
    let outside = save::SaveStore::new(&root, PRESENT);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(past(), entry.gate(), inside.clone(), routes);
    entry
        .enter_with_starting_job("PastBook".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.warp_book.register(Key {
        network: Network::HomePoint,
        index: 0,
    });
    host.restore(cp).unwrap();
    let book = host.state().warp_book;
    assert!(book.used());
    host.save(&inside, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(std::fs::read(&path).unwrap()[8..12], 136u32.to_le_bytes());
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(past(), entry.gate(), inside.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().warp_book, book);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), Some(back), "carried back");
    host.cross_world(back, southern(), outside.clone(), camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        230
    );
    host.save(&outside, camera()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap()[8..12], 136u32.to_le_bytes());
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(southern(), entry.gate(), outside.clone(), graph());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().warp_book, book);
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().area_ordinal,
        230
    );
    drop(host);
    drop(entry);
    let _ = std::fs::remove_dir_all(root);
}
