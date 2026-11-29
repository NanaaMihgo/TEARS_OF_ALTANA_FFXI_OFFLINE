//! Host-level Treasures of Aht Urhgan ferry (28A): with the `toau.rules`
//! capability (the `toau-working-r1` shape) the two
//! `aht_urhgan_zones::Ferry` rows are host-only. Examining Dieh Yamilsiah in
//! Mhaura or Tazhaal in Whitegate (session actors) with a nation campaign
//! career leaves a one-way request; once the page closes the host issues
//! that typed row as its live exit permit and the ordinary crossing
//! (`pending_exit` + `cross_world`) lands the player on the other pier.
//! Walking either row is refused, a character without a campaign is turned
//! away, the Whitegate ↔ Al Zahbi link is an ordinary walk, a save after a
//! ferry ride Continues cold exactly, and without the policy Mhaura, its
//! saves and its journals are exactly what they were.
//!
//! The floors are analytical stand-ins at the sampled heights of the baked
//! bundles: Mhaura's dock platform (y=4) and gangway (y≈2.75), Whitegate's
//! south pier (y=0) and eastern plaza (y=2), Al Zahbi's western moat bridge
//! (y=-2).
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    aht_urhgan_zones::{self as az, Ferry, Passage},
    area::{Binding, Definition},
    authority::{Authority, Checkpoint, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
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
/// Each zone's binding, floor and spawn.
fn zone(scene: u64) -> (Binding, CollisionWorld, Vec3) {
    let binding = |area: u16, entity_source: u64| Binding {
        scene,
        area_ordinal: area,
        entity_slot: 6720 + u32::from(area),
        entity_source,
        area_source: 92,
    };
    match scene {
        s if s == az::MHAURA_SCENE => (
            binding(az::MHAURA_AREA, 0x6969),
            floors(&[(4., [-1., 20.], [14., 40.]), (2.75, [6., 10.], [4., 14.])]),
            Vec3::new(4., 4., 36.),
        ),
        s if s == az::AHT_URHGAN_WHITEGATE.scene => {
            let z = az::AHT_URHGAN_WHITEGATE;
            (
                binding(z.area, z.entity_source),
                floors(&[
                    (0., [-22., -2.], [-124., -104.]),
                    (0., [0., 20.], [-6., 6.]),
                    (2., [120., 150.], [-8., 8.]),
                ]),
                z.spawn,
            )
        }
        _ => {
            let z = az::AL_ZAHBI;
            (
                binding(z.area, z.entity_source),
                floors(&[
                    (-2., [-146., -120.], [44., 62.]),
                    (0., [-50., -30.], [-30., -10.]),
                ]),
                z.spawn,
            )
        }
    }
}
/// A zone of the ferry in the `toau-working-r1` shape (`toau`) or without
/// the policy. Every population is spawn-only, as staged.
fn world(scene: u64, toau: bool) -> Authority {
    let (binding, collision, spawn) = zone(scene);
    let area = Arc::new(Definition::new_with_spawn(binding, vec![], spawn).unwrap());
    Authority::new_area(collision, Vec2::new(spawn.x, spawn.z), scene, area)
        .unwrap()
        .with_toau_content(toau)
        .unwrap()
}
/// The four staged rows.
fn graph() -> Arc<connections::Graph> {
    let rows = Ferry::ALL
        .map(|f| f.row())
        .into_iter()
        .chain(Passage::ALL.map(|p| p.row()))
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
fn root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-toau-{tag}-{}-{}-{}",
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
/// A new character in `scene`'s zone, with or without the policy and a
/// campaign.
fn begin(
    root: &std::path::Path,
    scene: u64,
    toau: bool,
    campaign: Option<Campaign>,
    name: &str,
) -> (Host, CharacterEntry, std::path::PathBuf) {
    let store = save::SaveStore::new(root, scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(world(scene, toau), entry.gate(), store, graph());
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
/// Stand beside `f`'s device, examine it, close the page and let the host
/// advance: the live exit it issues, if any.
fn examine(host: &mut Host, f: Ferry) -> Option<connections::Exit> {
    let d = az::ferry_device(f);
    let device = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == d.id)
        .unwrap_or_else(|| panic!("{} added on its floor", d.name))
        .position;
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
fn at_plane(host: &Host, e: world_core::norg::Exit) -> Vec3 {
    let across = (e.lateral[0] + e.lateral[1]) / 2.;
    let along = e.plane - e.outward * 1.5;
    let y = (e.height[0] + e.height[1]) / 2.;
    let at = match e.axis {
        world_core::norg::Axis::X => Vec3::new(along, y, across),
        world_core::norg::Axis::Z => Vec3::new(across, y, along),
    };
    let floor = host
        .state()
        .collision
        .ground(Vec2::new(at.x, at.z), y + 1.)
        .unwrap()
        .height;
    at.with_y(floor)
}
/// Walking `f`'s row from a step inside its plane is refused.
fn refused_on_foot(host: &mut Host, f: Ferry) {
    let mut cp = host.checkpoint();
    cp.position = at_plane(host, f.exit());
    let before = host.checkpoint();
    let (crossed, blocked) = walk(host, &cp);
    assert!(crossed.is_none() && blocked, "{f:?} refused on foot");
    host.restore(before).unwrap();
    assert_eq!(host.state().teleport, None);
}
/// Cold Continues of the save in `scene`: exactly `saved`, never carried.
fn continues_cold(root: &std::path::Path, store: &save::SaveStore, scene: u64, saved: &Checkpoint) {
    for round in 0..2 {
        let mut entry = CharacterEntry::load(root);
        let mut cold =
            Host::with_connections(world(scene, true), entry.gate(), store.clone(), graph());
        cold.continue_character(&mut entry).unwrap();
        assert_eq!(&cold.checkpoint(), saved, "round {round}");
        assert_eq!(cold.state().teleport, None);
        cold.advance(1. / 60.).unwrap();
        assert_eq!(cold.pending_exit(), None, "a Continue never carries");
    }
}

#[test]
fn the_ferry_carries_both_ways_at_its_devices_and_refuses_the_walk() {
    // The capability puts each device on its floor; without floor it refuses.
    let (binding, _, spawn) = zone(az::MHAURA_SCENE);
    let bare = Authority::new_area(
        floors(&[(4., [0., 6.], [34., 40.])]),
        Vec2::new(spawn.x, spawn.z),
        az::MHAURA_SCENE,
        Arc::new(Definition::new_with_spawn(binding, vec![], spawn).unwrap()),
    )
    .unwrap();
    assert!(bare
        .with_toau_content(true)
        .is_err_and(|e| e.contains("no supported floor")));
    let root = root("ferry");
    let (mut host, entry, journal) = begin(
        &root,
        az::MHAURA_SCENE,
        true,
        Some(Campaign::SanDoria),
        "FerryRider",
    );
    let pages = |host: &Host, f: Ferry| {
        host.state()
            .npcs
            .iter()
            .find(|n| n.id == az::ferry_device(f).id)
            .unwrap()
            .pages
            .clone()
    };
    let mut scene = az::MHAURA_SCENE;
    for f in [Ferry::MhauraToWhitegate, Ferry::WhitegateToMhaura] {
        assert_eq!(scene, f.source_scene());
        assert_eq!(pages(&host, f), az::ferry_pages(f, true));
        // Walking the row is refused, the device carries.
        refused_on_foot(&mut host, f);
        let exit = examine(&mut host, f).unwrap_or_else(|| panic!("{f:?} answers"));
        assert_eq!(Some(exit), graph().typed_edge(&f.row()));
        assert_eq!(
            (exit.source(), exit.destination()),
            (f.source_scene(), f.destination_scene())
        );
        // The request lapses away from the device.
        let mut away = host.checkpoint();
        away.position += Vec3::new(0., 0., 4.);
        host.restore(away).unwrap();
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.pending_exit(), None);
        assert_eq!(host.state().teleport, None);
        let exit = examine(&mut host, f).unwrap();
        let store = save::SaveStore::new(&root, f.destination_scene());
        host.cross_world(
            exit,
            world(f.destination_scene(), true),
            store.clone(),
            camera(),
        )
        .unwrap();
        let s = host.state();
        assert_eq!(
            s.area.as_ref().unwrap().binding().scene,
            f.destination_scene()
        );
        assert!(
            (s.player.position - f.exit().arrival).length() < 0.05,
            "{f:?} lands on its arrival: {:?}",
            s.player.position
        );
        assert_eq!(s.teleport, None, "one way: nothing carries on");
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.pending_exit(), None);
        scene = f.destination_scene();
        // A save after the ride Continues cold exactly, twice.
        host.save(&store, camera()).unwrap();
        assert!(journal.is_file());
        let saved = host.checkpoint();
        continues_cold(&root, &store, scene, &saved);
        if scene == az::AHT_URHGAN_WHITEGATE.scene {
            // Whitegate's east plaza walks into Al Zahbi.
            let mut cp = host.checkpoint();
            cp.position = at_plane(&host, Passage::WhitegateToAlZahbi.exit());
            assert_eq!(
                walk(&mut host, &cp).0,
                graph().typed_edge(&Passage::WhitegateToAlZahbi.row())
            );
            host.restore(saved).unwrap();
        }
    }
    assert_eq!(scene, az::MHAURA_SCENE);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn al_zahbi_walks_back_to_whitegate_and_has_no_ferry() {
    let root = root("alzahbi");
    let (mut host, entry, _) = begin(
        &root,
        az::AL_ZAHBI.scene,
        true,
        Some(Campaign::SanDoria),
        "BridgeWalker",
    );
    assert!(host.state().npcs.is_empty(), "no device in Al Zahbi");
    let mut cp = host.checkpoint();
    cp.position = at_plane(&host, Passage::AlZahbiToWhitegate.exit());
    let exit = walk(&mut host, &cp).0.unwrap();
    assert_eq!(
        Some(exit),
        graph().typed_edge(&Passage::AlZahbiToWhitegate.row())
    );
    let store = save::SaveStore::new(&root, az::AHT_URHGAN_WHITEGATE.scene);
    host.cross_world(
        exit,
        world(az::AHT_URHGAN_WHITEGATE.scene, true),
        store.clone(),
        camera(),
    )
    .unwrap();
    assert!(
        (host.state().player.position - Passage::AlZahbiToWhitegate.exit().arrival).length() < 0.05
    );
    host.save(&store, camera()).unwrap();
    let saved = host.checkpoint();
    continues_cold(&root, &store, az::AHT_URHGAN_WHITEGATE.scene, &saved);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_a_campaign_career_boards_and_without_the_policy_nothing_does() {
    // No campaign: the device stands and turns the traveller away.
    let root = root("ineligible");
    let (mut host, entry, _) = begin(&root, az::MHAURA_SCENE, true, None, "NoNation");
    let d = az::ferry_device(Ferry::MhauraToWhitegate);
    assert_eq!(
        host.state()
            .npcs
            .iter()
            .find(|n| n.id == d.id)
            .unwrap()
            .pages,
        az::ferry_pages(Ferry::MhauraToWhitegate, false)
    );
    assert_eq!(examine(&mut host, Ferry::MhauraToWhitegate), None);
    assert_eq!(host.state().teleport, None);
    refused_on_foot(&mut host, Ferry::MhauraToWhitegate);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(&root).unwrap();
    // No policy: no device, nothing at its spot, and the row still refused
    // (it exists only in a catalog that also carries the policy).
    let root = self::root("policy-off");
    let (mut host, entry, _) = begin(
        &root,
        az::MHAURA_SCENE,
        false,
        Some(Campaign::SanDoria),
        "OldMhaura",
    );
    // Only the town's shopkeepers (re707: Tya Padolih) stand there.
    assert!(host
        .state()
        .npcs
        .iter()
        .all(|n| world_core::town_vendors::vendor_for(n.id).is_some()));
    let mut cp = host.checkpoint();
    cp.position = d.home + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    send(&mut host, Command::Interact);
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
    assert_eq!(host.state().teleport, None);
    refused_on_foot(&mut host, Ferry::MhauraToWhitegate);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn without_the_policy_mhaura_saves_and_journals_keep_their_exact_bytes() {
    // The same character and the same moves in Mhaura, with and without
    // the policy: the checkpoint, the save file and the journal are
    // byte-identical, and each Continues cold under the other shape.
    let mut out = Vec::new();
    for toau in [false, true] {
        let root = root(if toau { "bytes-on" } else { "bytes-off" });
        let (mut host, entry, journal) = begin(
            &root,
            az::MHAURA_SCENE,
            toau,
            Some(Campaign::SanDoria),
            "SameBytes",
        );
        let mut cp = host.checkpoint();
        cp.position = Vec3::new(4., 4., 20.);
        host.restore(cp).unwrap();
        for _ in 0..30 {
            send(
                &mut host,
                Command::Input {
                    movement: Vec2::Y,
                    yaw: 0.,
                },
            );
            host.advance(1. / 60.).unwrap();
        }
        let store = save::SaveStore::new(&root, az::MHAURA_SCENE);
        host.save(&store, camera()).unwrap();
        let saved = host.checkpoint();
        let mut files = Vec::new();
        let mut dirs = vec![root.clone()];
        while let Some(dir) = dirs.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    dirs.push(p);
                } else {
                    let name = p.strip_prefix(&root).unwrap().to_owned();
                    files.push((name, std::fs::read(&p).unwrap()));
                }
            }
        }
        files.sort();
        // The save and the journal are among them.
        assert!(files.len() >= 2, "{files:?}");
        assert!(files.iter().any(|(_, b)| b.starts_with(b"FFXIJRNL")));
        let journal_bytes = std::fs::read(&journal).unwrap();
        drop(host);
        drop(entry);
        // Continued cold in the other shape: exactly the same.
        let mut entry = CharacterEntry::load(&root);
        let mut cold = Host::with_connections(
            world(az::MHAURA_SCENE, !toau),
            entry.gate(),
            store.clone(),
            graph(),
        );
        cold.continue_character(&mut entry).unwrap();
        assert_eq!(cold.checkpoint(), saved, "toau={toau}");
        drop(cold);
        drop(entry);
        assert_eq!(std::fs::read(&journal).unwrap(), journal_bytes);
        out.push((saved, files, journal_bytes));
        std::fs::remove_dir_all(root).unwrap();
    }
    assert_eq!(out[0].0, out[1].0, "same checkpoint");
    assert_eq!(out[0].2, out[1].2, "same journal bytes");
    assert_eq!(out[0].1, out[1].1, "same save files");
}
