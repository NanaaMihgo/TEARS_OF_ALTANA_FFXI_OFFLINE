//! Host-level Treasures of Aht Urhgan 28D in the `toau-working-r4` shape:
//! the 28C catalog also carries Nashmau, Caedarva Mire, Aydeewa Subterrane
//! and the Alzadaal Undersea Ruins (the `toau_chapter_two` capability). A
//! real character takes the line unseeded from mission 1 through the
//! ordinary Interact and Input packets: missions 1 to 8 as in 28C, the
//! Undersea Scouting route into the Alzadaal Undersea Ruins (sealed before
//! mission 9 is due), missions 9 to 11, the Silver Sea ferry to Nashmau
//! (Royal Puppeteer's request), and every 28D walk in both directions. Both
//! host-only links refuse the walk; the ferry turns away a character
//! without a campaign. Saves select save149/journal131 and Continue cold
//! exactly; the same saves are refused unchanged by the r3 shape and
//! without the policy. (The new character is level 1, so the Great
//! Ameretat and Jazaraat fights are played by the world-core walk,
//! `toau_chapter_two_tests`, which reaches The Black Coffin stop unseeded.)
//!
//! The floors are analytical stand-ins: a flat patch at the authored height
//! around each spawn, arrival, resident and device and across each walking
//! plane of the authored rows (every height is the centre of its row's
//! window, as the authored floors are). Chateau d'Oraguille and Ru'Lude
//! Gardens hold Halver and the Audience Chamber door, and three test-only
//! rows join Whitegate, the Chateau and Ru'Lude as in the 28C host tests.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;
use world_core::{
    aht_urhgan_zones::{self as az, ChapterOnePassage, Ferry, Passage, RunicPortal},
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Checkpoint, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    key_items::KeyItem,
    mission_line as ml,
    norg::{Axis, Exit},
    toau_chapter_two::{self as ch2, Route},
    toau_missions as tm,
};

const RULUDE: u64 = world_core::cop_missions::RULUDE_SCENE;

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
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
/// Every authored or stand-in row: (source, destination, exit).
fn all_rows() -> Vec<(u64, u64, Exit)> {
    Ferry::ALL
        .map(|f| (f.source_scene(), f.destination_scene(), f.exit()))
        .into_iter()
        .chain(Passage::ALL.map(|p| (p.source_scene(), p.destination_scene(), p.exit())))
        .chain(ChapterOnePassage::ALL.map(|p| (p.source_scene(), p.destination_scene(), p.exit())))
        .chain(RunicPortal::ALL.map(|p| (p.source_scene(), p.destination_scene(), p.exit())))
        .chain(Route::ALL.map(|p| (p.source_scene(), p.destination_scene(), p.exit())))
        .chain(stand_ins())
        .collect()
}
/// The source-side point a step inside `e`'s plane, at its window's centre.
fn inside(e: Exit, depth: f32) -> Vec3 {
    let across = (e.lateral[0] + e.lateral[1]) / 2.;
    let along = e.plane - e.outward * depth;
    let y = (e.height[0] + e.height[1]) / 2.;
    match e.axis {
        Axis::X => Vec3::new(along, y, across),
        Axis::Z => Vec3::new(across, y, along),
    }
}
fn resident(r: world_core::norg::Resident) -> Actor {
    Actor {
        id: r.id,
        source_row: r.row,
        name: r.name.into(),
        home: r.home,
        radius: 0.3,
        height: 1.8,
        role: Role::Interactable,
    }
}
/// Each scene's binding, floor, spawn and population (residents only; the
/// field hostiles and Jazaraat are checked by the catalog and population
/// tests and fought in the world-core tests).
fn zone(scene: u64) -> (Binding, CollisionWorld, Vec3, Vec<Actor>) {
    let (area, source, spawn, actors): (u16, u64, Vec3, Vec<Actor>) =
        if let Some(z) = az::zone_by_scene(scene) {
            let mut actors = Vec::new();
            if z == az::AHT_URHGAN_WHITEGATE {
                actors.extend(az::WHITEGATE_RESIDENTS.map(resident));
            }
            actors.extend(
                az::chapter_one_residents(z.area)
                    .iter()
                    .map(|r| resident(*r)),
            );
            actors.extend(ch2::residents(z.area).iter().map(|r| resident(*r)));
            (z.area, z.entity_source, z.spawn, actors)
        } else if scene == tm::CHATEAU_SCENE {
            let h = tm::HALVER;
            (
                tm::CHATEAU_AREA,
                0x0233,
                Vec3::ZERO,
                vec![Actor {
                    id: h.id,
                    source_row: h.row,
                    name: h.name.into(),
                    home: h.home,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
            )
        } else {
            let d = tm::AUDIENCE_CHAMBER_DOOR;
            (
                world_core::cop_missions::RULUDE_AREA,
                0x0243,
                Vec3::new(0., -9., -30.),
                vec![Actor {
                    id: d.id,
                    source_row: d.row,
                    name: d.name.into(),
                    home: d.home,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
            )
        };
    let mut points = vec![(spawn, 6.)];
    points.extend(actors.iter().map(|a| (a.home, 4.)));
    points.extend(
        az::FERRY_DEVICES
            .iter()
            .chain(&az::RUNIC_PORTALS)
            .chain(&ch2::DEVICES)
            .filter(|d| d.scene == scene)
            .map(|d| (d.home, 6.)),
    );
    for (_, d, e) in all_rows() {
        if d == scene {
            points.push((e.arrival, 4.));
        }
    }
    // A plane's patch takes the height of the nearest spawn, actor, device
    // or arrival within 12 m (the 28C windows are not all centred on their
    // floor), else its window's centre.
    let fixed = points.clone();
    for (s, _, e) in all_rows() {
        if s == scene {
            let at = inside(e, 0.);
            let near = fixed
                .iter()
                .map(|(p, _)| *p)
                .filter(|p| p.xz().distance(at.xz()) < 12.)
                .min_by(|a, b| {
                    a.xz()
                        .distance(at.xz())
                        .total_cmp(&b.xz().distance(at.xz()))
                });
            points.push((near.map_or(at, |p| at.with_y(p.y)), 9.));
        }
    }
    let collision = CollisionWorld::new(points.iter().flat_map(|(p, r)| {
        let (x, y, z) = (p.x, p.y, p.z);
        [
            [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
            [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
        ]
    }));
    (
        Binding {
            scene,
            area_ordinal: area,
            entity_slot: 6720 + u32::from(area),
            entity_source: source,
            area_source: 92,
        },
        collision,
        spawn,
        actors,
    )
}
/// A zone in the r4 shape, or an earlier one: `ch1` false with `missions`
/// is r2, `toau` false is without the policy.
fn world(scene: u64, toau: bool, missions: bool, ch1: bool, ch2: bool) -> Authority {
    let (binding, collision, spawn, actors) = zone(scene);
    let area = Arc::new(Definition::new_with_spawn(binding, actors, spawn).unwrap());
    Authority::new_area(collision, Vec2::new(spawn.x, spawn.z), scene, area)
        .unwrap_or_else(|e| panic!("{scene:016x}: {e}"))
        .with_toau_content(toau)
        .unwrap()
        .with_toau_missions(missions)
        .unwrap()
        .with_toau_chapter_one(ch1)
        .unwrap()
        .with_toau_chapter_two(ch2)
        .unwrap()
}
fn r4(scene: u64) -> Authority {
    world(scene, true, true, true, true)
}
fn graph() -> Arc<connections::Graph> {
    let rows = all_rows()
        .into_iter()
        .map(|(s, d, e)| e.row(s, d))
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
        "ffxi-toau-ch2-{tag}-{}-{}-{}",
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
    let mut host = Host::with_connections(r4(scene), entry.gate(), store, graph());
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
/// Stand beside `id` on its own patch, talk and close.
fn speak_to(host: &mut Host, id: u32) {
    let at = npc(host, id);
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(-1.2, 0., 0.);
    host.restore(cp).unwrap();
    assert!(send(host, Command::Interact));
    send(host, Command::CloseDialogue);
}
/// Stand beside `device`, examine it, close the page and let the host
/// advance: the live exit it issues, if any.
fn examine(host: &mut Host, device: u32) -> Option<connections::Exit> {
    let at = npc(host, device);
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(1.2, 0., 0.);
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
fn at_plane(host: &Host, e: Exit) -> Vec3 {
    let at = inside(e, 1.5);
    let floor = host
        .state()
        .collision
        .ground(Vec2::new(at.x, at.z), at.y + 2.)
        .unwrap()
        .height;
    at.with_y(floor)
}
/// Walk out through `e` and cross into the r4 world of `destination`,
/// landing on its arrival.
fn walk_through(host: &mut Host, root: &std::path::Path, e: Exit, destination: u64) {
    let mut cp = host.checkpoint();
    cp.position = at_plane(host, e);
    let (exit, _) = walk(host, &cp);
    let exit = exit.unwrap_or_else(|| panic!("the walk crosses into {destination:016x}"));
    assert_eq!(exit.destination(), destination);
    let store = save::SaveStore::new(root, destination);
    host.cross_world(exit, r4(destination), store, camera())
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
/// Take host-only route `r` (or a 28C portal `exit`) at its device.
fn ride(host: &mut Host, root: &std::path::Path, device: u32, row: String, e: Exit, to: u64) {
    let exit = examine(host, device).expect("the device answers");
    assert_eq!(Some(exit), graph().typed_edge(&row));
    let store = save::SaveStore::new(root, to);
    host.cross_world(exit, r4(to), store, camera()).unwrap();
    let s = host.state();
    assert_eq!(s.area.as_ref().unwrap().binding().scene, to);
    assert!(
        (s.player.position - e.arrival).length() < 0.05,
        "lands on its arrival: {:?} vs {:?}",
        s.player.position,
        e.arrival
    );
    assert_eq!(s.teleport, None, "one way: nothing carries on");
}
fn ride_route(host: &mut Host, root: &std::path::Path, r: Route) {
    ride(
        host,
        root,
        ch2::device(r).unwrap().id,
        r.row(),
        r.exit(),
        r.destination_scene(),
    );
}
/// Walking host-only row `e` from a step inside its plane is refused.
fn refused_on_foot(host: &mut Host, e: Exit) {
    let before = host.checkpoint();
    let mut cp = before.clone();
    cp.position = at_plane(host, e);
    let (crossed, blocked) = walk(host, &cp);
    assert!(crossed.is_none() && blocked, "refused on foot");
    host.restore(before).unwrap();
    assert_eq!(host.state().teleport, None);
}
fn continues_cold(root: &std::path::Path, scene: u64, saved: &Checkpoint) {
    let files = tree(root);
    let store = save::SaveStore::new(root, scene);
    for round in 0..2 {
        let mut entry = CharacterEntry::load(root);
        let mut cold = Host::with_connections(r4(scene), entry.gate(), store.clone(), graph());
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
/// The save in `scene` is refused unchanged by the r3 shape, the r2 shape
/// and without the policy.
fn refused_by_earlier_shapes(root: &std::path::Path, scene: u64) {
    let files = tree(root);
    let store = save::SaveStore::new(root, scene);
    for (toau, missions, ch1) in [
        (true, true, true),
        (true, true, false),
        (false, false, false),
    ] {
        let mut entry = CharacterEntry::load(root);
        let mut host = Host::with_connections(
            world(scene, toau, missions, ch1, false),
            entry.gate(),
            store.clone(),
            graph(),
        );
        assert!(
            host.continue_character(&mut entry).is_err(),
            "toau={toau} missions={missions} ch1={ch1}"
        );
        drop(host);
        drop(entry);
        assert_eq!(tree(root), files);
    }
}
/// Save in the current scene, check save149/journal131, Continue it cold
/// twice and see every earlier shape refuse it.
fn save_and_check(host: &mut Host, root: &std::path::Path, journal: &std::path::Path) {
    let scene = host.state().area.as_ref().unwrap().binding().scene;
    let store = save::SaveStore::new(root, scene);
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(journal), 131);
    let saved = host.checkpoint();
    continues_cold(root, scene, &saved);
    refused_by_earlier_shapes(root, scene);
}

#[test]
fn the_line_walks_unseeded_through_the_undersea_route_and_the_silver_sea() {
    let root = root("walk");
    let wg = az::AHT_URHGAN_WHITEGATE.scene;
    let (mut host, entry, journal) = begin(&root, wg, Some(Campaign::SanDoria), "Scout");
    let undersea = ch2::device(Route::WhitegateToAlzadaal).unwrap().id;
    // The Undersea Scouting portal is sealed before mission 9 and never
    // walked; the Silver Sea ferry answers a campaign career at once.
    assert_eq!(examine(&mut host, undersea), None);
    assert!(pages(&host, undersea)[0].contains("sealed"));
    refused_on_foot(&mut host, Route::WhitegateToAlzadaal.exit());
    refused_on_foot(&mut host, Route::WhitegateToNashmau.exit());
    // Missions 1 to 8 as in 28C.
    speak_to(&mut host, tm::NAJA_SALAHEEM);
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
    speak_to(&mut host, tm::DASWIL);
    let back = RunicPortal::BhaflauToWhitegate;
    ride(
        &mut host,
        &root,
        az::portal_device(back).id,
        back.row(),
        back.exit(),
        wg,
    );
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    speak_to(&mut host, tm::RAILLEFAL);
    walk_through(&mut host, &root, stand_ins()[0].2, tm::CHATEAU_SCENE);
    speak_to(&mut host, tm::HALVER.id);
    walk_through(&mut host, &root, stand_ins()[1].2, RULUDE);
    speak_to(&mut host, tm::AUDIENCE_CHAMBER_DOOR.id);
    walk_through(&mut host, &root, stand_ins()[2].2, wg);
    speak_to(&mut host, tm::RAILLEFAL);
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert_eq!(host.state().aht.completed(), ml::UNDERSEA_SCOUTING);
    // In the r4 shape Naja points to the undersea route, which now answers.
    assert!(pages(&host, tm::NAJA_SALAHEEM).contains(&tm::UNDERSEA_HINT.to_owned()));
    refused_on_foot(&mut host, Route::WhitegateToAlzadaal.exit());
    ride_route(&mut host, &root, Route::WhitegateToAlzadaal);
    // Mission 9 at the Alzadaal speaker: the compass, once.
    speak_to(&mut host, tm::UNDERSEA_SPEAKER);
    speak_to(&mut host, tm::UNDERSEA_SPEAKER);
    assert_eq!(host.state().aht.completed(), ml::ASTRAL_WAVES);
    assert!(host.state().key_items.has(KeyItem::AstralCompass));
    save_and_check(&mut host, &root, &journal);
    refused_on_foot(&mut host, Route::AlzadaalToWhitegate.exit());
    ride_route(&mut host, &root, Route::AlzadaalToWhitegate);
    // Missions 10 and 11 at Naja; then the Silver Sea to Nashmau.
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    speak_to(&mut host, tm::NAJA_SALAHEEM);
    assert_eq!(host.state().aht.completed(), ml::ROYAL_PUPPETEER);
    ride_route(&mut host, &root, Route::WhitegateToNashmau);
    refused_on_foot(&mut host, Route::NashmauToWhitegate.exit());
    // Pyopyoroon asks for the acid and nothing advances without it.
    assert_eq!(pages(&host, tm::PYOPYOROON), vec![tm::ACID_REQUEST]);
    speak_to(&mut host, tm::PYOPYOROON);
    assert_eq!(host.state().aht.completed(), ml::ROYAL_PUPPETEER);
    save_and_check(&mut host, &root, &journal);
    // Every 28D walk, both ways: Nashmau -> Caedarva -> Alzadaal -> Bhaflau
    // -> Aydeewa -> Wajaom -> Aydeewa -> Bhaflau -> Alzadaal -> Caedarva ->
    // Nashmau. The Headstone stays shut without the vial.
    for r in [
        Route::NashmauToCaedarva,
        Route::CaedarvaToAlzadaal,
        Route::AlzadaalToBhaflau,
        Route::BhaflauToAydeewa,
        Route::AydeewaToWajaom,
        Route::WajaomToAydeewa,
        Route::AydeewaToBhaflau,
        Route::BhaflauToAlzadaal,
        Route::AlzadaalToCaedarva,
    ] {
        walk_through(&mut host, &root, r.exit(), r.destination_scene());
        if r.destination_scene() == tm::CAEDARVA_SCENE {
            assert!(pages(&host, tm::HEADSTONE)[0].contains("weathered"));
            speak_to(&mut host, tm::HEADSTONE);
            assert_eq!(host.state().aht_battlefields.active(), None);
        }
    }
    walk_through(
        &mut host,
        &root,
        Route::CaedarvaToNashmau.exit(),
        tm::NASHMAU_SCENE,
    );
    ride_route(&mut host, &root, Route::NashmauToWhitegate);
    assert_eq!(host.state().aht.completed(), ml::ROYAL_PUPPETEER);
    save_and_check(&mut host, &root, &journal);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_silver_sea_ferry_turns_away_a_character_without_a_campaign() {
    let root = root("ineligible");
    let (mut host, entry, _) = begin(&root, tm::NASHMAU_SCENE, None, "Drifter");
    let d = ch2::device(Route::NashmauToWhitegate).unwrap();
    assert_eq!(
        pages(&host, d.id),
        ch2::pages(Route::NashmauToWhitegate, true, false)
    );
    assert_eq!(examine(&mut host, d.id), None);
    assert_eq!(host.state().teleport, None);
    refused_on_foot(&mut host, Route::NashmauToWhitegate.exit());
    // Pyopyoroon turns the ineligible away too.
    speak_to(&mut host, tm::PYOPYOROON);
    assert_eq!(host.state().aht.completed(), 0);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(&root).unwrap();
    // An eligible request lapses once the player steps away.
    let root = self::root("lapse");
    let (mut host, entry, _) = begin(&root, tm::NASHMAU_SCENE, Some(Campaign::SanDoria), "Sailor");
    assert!(examine(&mut host, d.id).is_some());
    let mut away = host.checkpoint();
    away.position += Vec3::new(4., 0., 0.);
    host.restore(away).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    assert_eq!(host.state().teleport, None);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(&root).unwrap();
}
