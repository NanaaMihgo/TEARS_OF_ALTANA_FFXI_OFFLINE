//! Host-level Treasures of Aht Urhgan 28C in the `toau-working-r3` shape:
//! the mission catalog also carries Wajaom Woodlands and Bhaflau Thickets
//! (the `toau_chapter_one` capability). A real character takes the line
//! unseeded from mission 1 to the Undersea Scouting stop through the
//! ordinary Interact and Input packets: on foot from Whitegate through Al
//! Zahbi to the Mamool Ja Staging Point in Bhaflau, home by the staging
//! point's Runic Portal, to Halver in Chateau d'Oraguille and the Audience
//! Chamber door in Ru'Lude Gardens, and back to Whitegate. The Runic Portals
//! answer only after Immortal Sentries and only to a campaign career, and
//! walking either portal row is always refused. Saves select
//! save149/journal131 and Continue cold exactly; the same saves are refused
//! unchanged by the r2 shape (missions without the 28C zones) and without
//! the policy.
//!
//! The floors are analytical stand-ins at the sampled heights of the baked
//! bundles (Whitegate's court and eastern square y=0, its south pier y=0;
//! Al Zahbi's rampart walks y=6; Wajaom's trail y≈15.5; Bhaflau's tunnel
//! y=4, its staging point hollow y=8 and its northern plateau slope).
//! Chateau d'Oraguille and Ru'Lude Gardens are flat stand-ins holding Halver
//! and the Audience Chamber door as their populations do, and the three
//! rows joining Whitegate, the Chateau and Ru'Lude are test-only stand-ins
//! for the existing 84-area route (the Mhaura ferry and the walk east);
//! every other row is the authored one. The field hostiles are checked by
//! the catalog and population tests, not placed here.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    aht_urhgan_zones::{self as az, ChapterOnePassage, Ferry, Passage, RunicPortal},
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Checkpoint, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    key_items::KeyItem,
    norg::{Axis, Exit},
    toau_missions as tm,
};

const RULUDE: u64 = world_core::cop_missions::RULUDE_SCENE;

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
fn resident(r: world_core::norg::Resident, y: f32) -> Actor {
    Actor {
        id: r.id,
        source_row: r.row,
        name: r.name.into(),
        home: r.home.with_y(y),
        radius: 0.3,
        height: 1.8,
        role: Role::Interactable,
    }
}
/// Test-only stand-in rows for the existing route between Whitegate, the
/// Chateau and Ru'Lude Gardens (not authored passages).
fn stand_ins() -> [(u64, u64, Exit); 3] {
    let e = |plane, lateral, height, arrival| Exit {
        axis: Axis::X,
        plane,
        outward: 1.,
        lateral,
        height,
        arrival,
        heading: 0.,
        yaw: 0.,
    };
    [
        (
            az::AHT_URHGAN_WHITEGATE.scene,
            tm::CHATEAU_SCENE,
            e(28., [-12., -8.], [-1., 1.], Vec3::new(0., 0., 0.)),
        ),
        (
            tm::CHATEAU_SCENE,
            RULUDE,
            e(13., [-4., 0.], [-1., 1.], Vec3::new(0., -9., -30.)),
        ),
        (
            RULUDE,
            az::AHT_URHGAN_WHITEGATE.scene,
            e(3., [-44., -40.], [-10., -8.], Vec3::new(10., 0., 0.)),
        ),
    ]
}
/// Each scene's binding, floor, spawn and population.
fn zone(scene: u64) -> (Binding, CollisionWorld, Vec3, Vec<Actor>) {
    let binding = |area: u16, entity_source: u64| Binding {
        scene,
        area_ordinal: area,
        entity_slot: 6720 + u32::from(area),
        entity_source,
        area_source: 92,
    };
    let slope = |x: [f32; 2]| {
        // Bhaflau's northern plateau rises from y≈23.6 at z=40 to 26 at z=52.
        let y = |z: f32| 23.62 + (z - 40.) * (26. - 23.62) / 12.;
        [
            [
                [x[0], y(30.), 30.],
                [x[1], y(60.), 60.],
                [x[1], y(30.), 30.],
            ],
            [
                [x[0], y(30.), 30.],
                [x[0], y(60.), 60.],
                [x[1], y(60.), 60.],
            ],
        ]
    };
    match scene {
        s if s == az::AHT_URHGAN_WHITEGATE.scene => {
            let z = az::AHT_URHGAN_WHITEGATE;
            (
                binding(z.area, z.entity_source),
                floors(&[
                    (0., [-22., -2.], [-124., -104.]),
                    (0., [0., 30.], [-14., 18.]),
                    (0., [98., 120.], [0., 24.]),
                    (2., [120., 150.], [-8., 8.]),
                ]),
                z.spawn,
                az::WHITEGATE_RESIDENTS
                    .iter()
                    .map(|r| resident(*r, 0.))
                    .collect(),
            )
        }
        s if s == az::AL_ZAHBI.scene => {
            let z = az::AL_ZAHBI;
            (
                binding(z.area, z.entity_source),
                floors(&[
                    (-2., [-146., -120.], [44., 62.]),
                    (0., [-50., -30.], [-30., -10.]),
                    (6., [28., 70.], [128., 152.]),
                    (6., [-60., -36.], [-152., -128.]),
                ]),
                z.spawn,
                vec![],
            )
        }
        s if s == az::WAJAOM_WOODLANDS.scene => {
            let z = az::WAJAOM_WOODLANDS;
            (
                binding(z.area, z.entity_source),
                floors(&[
                    (15.5, [-45., -25.], [-120., -90.]),
                    (15.5, [-5., 5.], [-70., -55.]),
                    (15.75, [-10., 15.], [-35., -5.]),
                ]),
                z.spawn,
                vec![],
            )
        }
        s if s == az::BHAFLAU_THICKETS.scene => {
            let z = az::BHAFLAU_THICKETS;
            let mut tris = vec![];
            for (y, x, zz) in [
                (4., [-110., -78.], [-440., -414.]),
                (8., [-212., -185.], [-812., -785.]),
                // The level ground between the tents, where Daswil stands.
                (11.5, [-218., -212.], [-791., -785.]),
                // The spawn's knoll on the plateau (y≈26.17).
                (26.166666, [8., 20.], [41., 48.]),
            ] {
                tris.push([[x[0], y, zz[0]], [x[1], y, zz[1]], [x[1], y, zz[0]]]);
                tris.push([[x[0], y, zz[0]], [x[0], y, zz[1]], [x[1], y, zz[1]]]);
            }
            tris.extend(slope([-45., 20.]));
            (
                binding(z.area, z.entity_source),
                CollisionWorld::new(tris),
                z.spawn,
                az::BHAFLAU_RESIDENTS
                    .iter()
                    .map(|r| resident(*r, 11.5))
                    .collect(),
            )
        }
        s if s == tm::CHATEAU_SCENE => (
            binding(tm::CHATEAU_AREA, 0x0233),
            floors(&[(0., [-5., 15.], [-5., 15.])]),
            Vec3::ZERO,
            vec![Actor {
                id: tm::HALVER.id,
                source_row: tm::HALVER.row,
                name: "Halver".into(),
                home: tm::HALVER.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
        ),
        _ => (
            binding(world_core::cop_missions::RULUDE_AREA, 0x0243),
            floors(&[(-9., [-40., 5.], [-60., -25.])]),
            Vec3::new(0., -9., -30.),
            // The 84-area Ru'Lude population holds the Audience Chamber door.
            vec![Actor {
                id: tm::AUDIENCE_CHAMBER_DOOR.id,
                source_row: tm::AUDIENCE_CHAMBER_DOOR.row,
                name: "Door:Audience Chamber".into(),
                home: tm::AUDIENCE_CHAMBER_DOOR.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
        ),
    }
}
/// A zone in the r3 shape (`chapter_one`), the r2 shape (missions only) or
/// without the policy (`toau` false).
fn world(scene: u64, toau: bool, missions: bool, chapter_one: bool) -> Authority {
    let (binding, collision, spawn, actors) = zone(scene);
    let area = Arc::new(Definition::new_with_spawn(binding, actors, spawn).unwrap());
    Authority::new_area(collision, Vec2::new(spawn.x, spawn.z), scene, area)
        .unwrap_or_else(|e| panic!("{scene:016x}: {e}"))
        .with_toau_content(toau)
        .unwrap()
        .with_toau_missions(missions)
        .unwrap()
        .with_toau_chapter_one(chapter_one)
        .unwrap()
}
fn r3(scene: u64) -> Authority {
    world(scene, true, true, true)
}
/// The authored rows of the r3 stage plus the three test stand-ins.
fn graph() -> Arc<connections::Graph> {
    let rows = Ferry::ALL
        .map(|f| f.row())
        .into_iter()
        .chain(Passage::ALL.map(|p| p.row()))
        .chain(ChapterOnePassage::ALL.map(|p| p.row()))
        .chain(RunicPortal::ALL.map(|p| p.row()))
        .chain(stand_ins().map(|(s, d, e)| e.row(s, d)))
        .collect::<Vec<_>>()
        .join("\n");
    Arc::new(
        connections::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}\n").as_bytes()).unwrap(),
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
fn journal_version(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"FFXIJRNL");
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}
fn root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-toau-ch1-{tag}-{}-{}-{}",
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
fn tree(root: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else {
                files.push((
                    p.strip_prefix(root).unwrap().to_owned(),
                    std::fs::read(&p).unwrap(),
                ));
            }
        }
    }
    files.sort();
    files
}
fn begin(
    root: &std::path::Path,
    scene: u64,
    campaign: Option<Campaign>,
    name: &str,
) -> (Host, CharacterEntry, std::path::PathBuf) {
    let store = save::SaveStore::new(root, scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(r3(scene), entry.gate(), store, graph());
    entry
        .enter_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, campaign).unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    (host, entry, journal)
}
fn npc(host: &Host, id: u32) -> Vec3 {
    host.state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap_or_else(|| panic!("{id:#010x} stands in this area"))
        .position
}
fn pages(host: &Host, id: u32) -> Vec<String> {
    host.state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .pages
        .clone()
}
fn speak_to(host: &mut Host, id: u32) {
    let at = npc(host, id);
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(-1.2, 0., 0.);
    host.restore(cp).unwrap();
    assert!(send(host, Command::Interact));
    send(host, Command::CloseDialogue);
}
/// Stand beside portal `p`'s device, examine it, close the page and let the
/// host advance: the live exit it issues, if any.
fn examine(host: &mut Host, p: RunicPortal) -> Option<connections::Exit> {
    let device = npc(host, az::portal_device(p).id);
    let mut cp = host.checkpoint();
    cp.position = device + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "nothing before the examine");
    assert!(send(host, Command::Interact));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "the request waits for the page");
    send(host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    host.pending_exit()
}
/// Walk from `cp`'s position in each direction for a second and a half:
/// the live exit issued, if any, and whether a crossing was refused.
fn walk(host: &mut Host, cp: &Checkpoint) -> (Option<connections::Exit>, bool) {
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
/// One and a half metres inside an exit's source plane, on its window's
/// centre line, on the host's floor.
fn at_plane(host: &Host, e: Exit) -> Vec3 {
    let across = (e.lateral[0] + e.lateral[1]) / 2.;
    let along = e.plane - e.outward * 1.5;
    let y = (e.height[0] + e.height[1]) / 2.;
    let at = match e.axis {
        Axis::X => Vec3::new(along, y, across),
        Axis::Z => Vec3::new(across, y, along),
    };
    let floor = host
        .state()
        .collision
        .ground(Vec2::new(at.x, at.z), y + 2.)
        .unwrap()
        .height;
    at.with_y(floor)
}
/// Walk out through `e` (from a step inside its plane) and cross into the
/// r3 world of its destination, landing on its arrival.
fn walk_through(host: &mut Host, root: &std::path::Path, e: Exit, destination: u64) {
    let mut cp = host.checkpoint();
    cp.position = at_plane(host, e);
    let (exit, _) = walk(host, &cp);
    let exit = exit.expect("the walk crosses");
    assert_eq!(exit.destination(), destination);
    let store = save::SaveStore::new(root, destination);
    host.cross_world(exit, r3(destination), store, camera())
        .unwrap();
    assert_eq!(
        host.state().area.as_ref().unwrap().binding().scene,
        destination
    );
    assert!(
        (host.state().player.position - e.arrival).length() < 0.05,
        "lands on its arrival: {:?} vs {:?}",
        host.state().player.position,
        e.arrival
    );
}
/// Take portal `p` at its device into the r3 world of its destination.
fn ride(host: &mut Host, root: &std::path::Path, p: RunicPortal) {
    let exit = examine(host, p).unwrap_or_else(|| panic!("{p:?} answers"));
    assert_eq!(Some(exit), graph().typed_edge(&p.row()));
    let store = save::SaveStore::new(root, p.destination_scene());
    host.cross_world(exit, r3(p.destination_scene()), store, camera())
        .unwrap();
    let s = host.state();
    assert_eq!(
        s.area.as_ref().unwrap().binding().scene,
        p.destination_scene()
    );
    assert!((s.player.position - p.exit().arrival).length() < 0.05);
    assert_eq!(s.teleport, None, "one way: nothing carries on");
}
/// Walking portal `p`'s row from a step inside its plane is refused.
fn refused_on_foot(host: &mut Host, p: RunicPortal) {
    let before = host.checkpoint();
    let mut cp = before.clone();
    cp.position = at_plane(host, p.exit());
    let (crossed, blocked) = walk(host, &cp);
    assert!(crossed.is_none() && blocked, "{p:?} refused on foot");
    host.restore(before).unwrap();
    assert_eq!(host.state().teleport, None);
}
/// Cold Continues of the save in `scene`: exactly `saved`, never carried,
/// and nothing written.
fn continues_cold(root: &std::path::Path, scene: u64, saved: &Checkpoint) {
    let files = tree(root);
    let store = save::SaveStore::new(root, scene);
    for round in 0..2 {
        let mut entry = CharacterEntry::load(root);
        let mut cold = Host::with_connections(r3(scene), entry.gate(), store.clone(), graph());
        cold.continue_character(&mut entry).unwrap();
        assert_eq!(&cold.checkpoint(), saved, "round {round}");
        assert_eq!(cold.state().teleport, None);
        cold.advance(1. / 60.).unwrap();
        assert_eq!(cold.pending_exit(), None, "a Continue never carries");
        drop(cold);
        drop(entry);
        assert_eq!(tree(root), files, "a cold Continue writes nothing");
    }
}
/// The save in `scene` is refused unchanged by the r2 shape (missions
/// without the 28C zones) and without the policy.
fn refused_by_earlier_shapes(root: &std::path::Path, scene: u64) {
    let files = tree(root);
    let store = save::SaveStore::new(root, scene);
    for (toau, missions) in [(true, true), (true, false), (false, false)] {
        let mut entry = CharacterEntry::load(root);
        let mut host = Host::with_connections(
            world(scene, toau, missions, false),
            entry.gate(),
            store.clone(),
            graph(),
        );
        assert!(
            host.continue_character(&mut entry).is_err(),
            "toau={toau} missions={missions}"
        );
        drop(host);
        drop(entry);
        assert_eq!(tree(root), files);
    }
}

#[test]
fn the_line_walks_unseeded_from_mission_one_to_the_undersea_scouting_stop() {
    let root = root("walk");
    let wg = az::AHT_URHGAN_WHITEGATE.scene;
    let (mut host, entry, journal) = begin(&root, wg, Some(Campaign::SanDoria), "Sentinel");
    // Mission 1 at Naja; the welcome now points to the staging point.
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert_eq!(host.state().aht.completed(), 1);
    assert_eq!(
        pages(&host, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::STAGING_POINT_HINT
    );
    // Whitegate's portal is sealed before the delivery and never walked.
    assert_eq!(examine(&mut host, RunicPortal::WhitegateToBhaflau), None);
    assert!(pages(&host, az::RUNIC_PORTALS[0].id)[0].contains("sealed"));
    refused_on_foot(&mut host, RunicPortal::WhitegateToBhaflau);
    // On foot: Whitegate -> Al Zahbi -> Bhaflau's southern reaches.
    walk_through(
        &mut host,
        &root,
        Passage::WhitegateToAlZahbi.exit(),
        az::AL_ZAHBI.scene,
    );
    walk_through(
        &mut host,
        &root,
        ChapterOnePassage::AlZahbiToBhaflau.exit(),
        az::BHAFLAU_THICKETS.scene,
    );
    // The staging point's portal is sealed until Daswil has the package.
    assert_eq!(examine(&mut host, RunicPortal::BhaflauToWhitegate), None);
    refused_on_foot(&mut host, RunicPortal::BhaflauToWhitegate);
    // Mission 2 at Daswil: the package for the badge, once.
    speak_to(&mut host, tm::DASWIL);
    assert_eq!(host.state().aht.completed(), 2);
    let keys = host.state().key_items;
    assert!(!keys.has(KeyItem::SuppliesPackage) && keys.has(KeyItem::PscWildcatBadge));
    speak_to(&mut host, tm::DASWIL);
    assert_eq!(host.state().aht.completed(), 2);
    // A save at the staging point: save149/journal131, cold-exact, and
    // refused by the r2 shape and without the policy.
    let store = save::SaveStore::new(&root, az::BHAFLAU_THICKETS.scene);
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(&journal), 131);
    let saved = host.checkpoint();
    continues_cold(&root, az::BHAFLAU_THICKETS.scene, &saved);
    // The portal still refuses the walk and now carries home.
    refused_on_foot(&mut host, RunicPortal::BhaflauToWhitegate);
    ride(&mut host, &root, RunicPortal::BhaflauToWhitegate);
    // Missions 3 and 4 in Whitegate.
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    speak_to(&mut host, tm::RAILLEFAL);
    assert_eq!(host.state().aht.completed(), 4);
    assert!(host.state().key_items.has(KeyItem::RaillefalsLetter));
    // Whitegate's portal answers both ways now, and still refuses the walk.
    refused_on_foot(&mut host, RunicPortal::WhitegateToBhaflau);
    ride(&mut host, &root, RunicPortal::WhitegateToBhaflau);
    ride(&mut host, &root, RunicPortal::BhaflauToWhitegate);
    // Mission 5 at Halver (held by the Chateau population, not added twice).
    walk_through(&mut host, &root, stand_ins()[0].2, tm::CHATEAU_SCENE);
    assert_eq!(
        host.state()
            .npcs
            .iter()
            .filter(|n| n.id == tm::HALVER.id)
            .count(),
        1
    );
    assert!(pages(&host, tm::HALVER.id)[0].contains("eastern seal"));
    speak_to(&mut host, tm::HALVER.id);
    assert_eq!(host.state().aht.completed(), 5);
    assert!(!host.state().key_items.has(KeyItem::RaillefalsLetter));
    // Mission 6 at the Audience Chamber door in Ru'Lude Gardens.
    walk_through(&mut host, &root, stand_ins()[1].2, RULUDE);
    assert!(pages(&host, tm::AUDIENCE_CHAMBER_DOOR.id)[0].contains("ajar"));
    speak_to(&mut host, tm::AUDIENCE_CHAMBER_DOOR.id);
    assert_eq!(host.state().aht.completed(), 6);
    // Missions 7 and 8 back in Whitegate; then the stop holds.
    walk_through(&mut host, &root, stand_ins()[2].2, wg);
    speak_to(&mut host, tm::RAILLEFAL);
    assert!(host.state().key_items.has(KeyItem::RaillefalsNote));
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert_eq!(host.state().aht.completed(), 8);
    for id in [tm::NAJA_SALAHEEM, tm::RAILLEFAL] {
        speak_to(&mut host, id);
    }
    assert_eq!(host.state().aht.completed(), 8, "the stop holds");
    assert!(tm::waiting(host.state().aht, true));
    assert_eq!(
        pages(&host, tm::NAJA_SALAHEEM).last().unwrap(),
        tm::UNDERSEA_NOTE
    );
    // The final save: save149/journal131, cold-exact twice, and refused
    // unchanged by every earlier shape.
    let store = save::SaveStore::new(&root, wg);
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(&journal), 131);
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    continues_cold(&root, wg, &saved);
    refused_by_earlier_shapes(&root, wg);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_staging_point_save_is_refused_by_the_r2_shape_and_without_the_policy() {
    let root = root("refusals");
    let (mut host, entry, _) = begin(
        &root,
        az::BHAFLAU_THICKETS.scene,
        Some(Campaign::SanDoria),
        "Courier",
    );
    // The authority refuses the capability without the missions.
    let (binding, collision, spawn, actors) = zone(az::BHAFLAU_THICKETS.scene);
    let bare = Authority::new_area(
        collision,
        Vec2::new(spawn.x, spawn.z),
        binding.scene,
        Arc::new(Definition::new_with_spawn(binding, actors, spawn).unwrap()),
    )
    .unwrap()
    .with_toau_content(true)
    .unwrap();
    assert!(bare.with_toau_chapter_one(true).is_err());
    // Mission 1 cannot be taken here, so the save at mission 2 is built by
    // the line's own completion through the authority's restore.
    let mut cp = host.checkpoint();
    while cp.aht.completed() < 2 {
        let (mut p, mut k) = (cp.aht, cp.key_items);
        assert!(p.complete(&mut k, &cp.aht_battlefields).unwrap());
        (cp.aht, cp.key_items) = (p, k);
    }
    host.restore(cp).unwrap();
    let store = save::SaveStore::new(&root, az::BHAFLAU_THICKETS.scene);
    host.save(&store, camera()).unwrap();
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    continues_cold(&root, az::BHAFLAU_THICKETS.scene, &saved);
    // Beyond Immortal Sentries is refused by r2 (no staging point there),
    // and every Aht Urhgan record is refused without the policy.
    refused_by_earlier_shapes(&root, az::BHAFLAU_THICKETS.scene);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_portals_answer_only_a_campaign_career_and_lapse_away_from_the_device() {
    let root = root("ineligible");
    let (mut host, entry, _) = begin(&root, az::BHAFLAU_THICKETS.scene, None, "NoNation");
    // Even past the delivery, a character without a campaign is turned away.
    let mut cp = host.checkpoint();
    while cp.aht.completed() < 2 {
        let (mut p, mut k) = (cp.aht, cp.key_items);
        assert!(p.complete(&mut k, &cp.aht_battlefields).unwrap());
        (cp.aht, cp.key_items) = (p, k);
    }
    host.restore(cp).unwrap();
    let d = az::RUNIC_PORTALS[1];
    assert_eq!(
        pages(&host, d.id),
        az::portal_pages(RunicPortal::BhaflauToWhitegate, true, false)
    );
    assert_eq!(examine(&mut host, RunicPortal::BhaflauToWhitegate), None);
    assert_eq!(host.state().teleport, None);
    refused_on_foot(&mut host, RunicPortal::BhaflauToWhitegate);
    // Daswil turns the ineligible away too.
    speak_to(&mut host, tm::DASWIL);
    assert_eq!(host.state().aht.completed(), 2);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(&root).unwrap();
    // An eligible request lapses once the player steps away.
    let root = self::root("lapse");
    let (mut host, entry, _) = begin(
        &root,
        az::BHAFLAU_THICKETS.scene,
        Some(Campaign::SanDoria),
        "Wanderer",
    );
    let mut cp = host.checkpoint();
    while cp.aht.completed() < 2 {
        let (mut p, mut k) = (cp.aht, cp.key_items);
        assert!(p.complete(&mut k, &cp.aht_battlefields).unwrap());
        (cp.aht, cp.key_items) = (p, k);
    }
    host.restore(cp).unwrap();
    assert!(examine(&mut host, RunicPortal::BhaflauToWhitegate).is_some());
    let mut away = host.checkpoint();
    away.position += Vec3::new(4., 0., 0.);
    host.restore(away).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    assert_eq!(host.state().teleport, None);
    // Wajaom's two walks lead on to Al Zahbi and to Bhaflau's plateau.
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(&root).unwrap();
    let root = self::root("wajaom");
    let (mut host, entry, _) = begin(
        &root,
        az::WAJAOM_WOODLANDS.scene,
        Some(Campaign::SanDoria),
        "Trailwalker",
    );
    assert!(host.state().npcs.is_empty(), "no device in Wajaom");
    let start = host.checkpoint();
    walk_through(
        &mut host,
        &root,
        ChapterOnePassage::WajaomToBhaflau.exit(),
        az::BHAFLAU_THICKETS.scene,
    );
    walk_through(
        &mut host,
        &root,
        ChapterOnePassage::BhaflauToWajaom.exit(),
        az::WAJAOM_WOODLANDS.scene,
    );
    walk_through(
        &mut host,
        &root,
        ChapterOnePassage::WajaomToAlZahbi.exit(),
        az::AL_ZAHBI.scene,
    );
    walk_through(
        &mut host,
        &root,
        ChapterOnePassage::AlZahbiToWajaom.exit(),
        az::WAJAOM_WOODLANDS.scene,
    );
    assert_ne!(host.checkpoint().position, start.position);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}
