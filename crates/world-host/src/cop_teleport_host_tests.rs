//! Host-level Chains of Promathia chapter 8 teleports (27N): with the
//! `cop-teleports.rules` capability (the `cop-working-r16` shape) the six
//! `promathia_zones::ChapterEightPassage` rows are host-only. Examining a
//! device (a session actor) leaves a one-way request; once the page closes
//! the host issues that typed passage as its live exit permit, and the
//! ordinary crossing (`pending_exit` + `cross_world`) lands the player on the
//! row's arrival. Each way in is refused before its step (7-5, 8-1, 8-2),
//! walking any of the six is refused, a save after a teleport Continues cold
//! exactly, and a save made under the r15 walking links (standing at an old
//! walking passage) Continues cold exactly twice under r16, where the same
//! walk is then refused.
use crate::{connections, identity::Appearance, identity::CharacterEntry, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Binding, Definition},
    authority::{Authority, Checkpoint, Command, Request},
    battlefield::{Ledger, Outcome},
    campaign::Campaign,
    collision::CollisionWorld,
    cop_missions as cm,
    jobs::Job,
    mission_line::{self as ml, Promathia},
    promathia_zones::{self as pz, ChapterEightPassage as C},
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
/// Every capability through chapter 8 (the r12 shape and on), then the
/// teleport policy or not.
fn policies(a: Authority, teleports: bool) -> Result<Authority, String> {
    a.with_zilart_content(true)?
        .with_cop_content(true)?
        .with_cop_spires(true)?
        .with_cop_chapter_two(true)?
        .with_cop_chapter_three(true)?
        .with_cop_chapter_four(true)?
        .with_cop_chapter_five(true)?
        .with_cop_louverance(true)?
        .with_cop_three_paths(true)?
        .with_cop_chapters_six_seven(true)?
        .with_cop_chapter_eight(true)?
        .with_cop_teleports(teleports)
}
/// The ground each zone's devices, arrivals and walking planes stand on, as
/// sampled from the r15 bundles (`ground_points`): the Den's bow platform,
/// Al'Taieu's south island and causeway end, Hu'Xzoi's entry hall and north
/// stair, and Ru'Hmet's tower corridor.
fn ground(z: pz::Zone) -> (CollisionWorld, Vec3) {
    match z.area {
        a if a == pz::SEALIONS_DEN.area => (
            floors(&[(152.96, [-6., 6.], [176., 192.])]),
            Vec3::new(0., 152.96, 178.),
        ),
        a if a == pz::AL_TAIEU.area => (
            floors(&[
                (0., [-40., 10.], [-600., -550.]),
                (10., [-6., 6.], [-430., -398.]),
            ]),
            Vec3::new(0., 0., -560.),
        ),
        a if a == pz::GRAND_PALACE_OF_HU_XZOI.area => (
            floors(&[
                (-0.625, [-30., -10.], [-405., -234.]),
                (3.88, [-30., -10.], [-234., -200.]),
            ]),
            Vec3::new(-20., -0.625, -340.),
        ),
        _ => (
            floors(&[(0., [-430., -410.], [200., 240.])]),
            Vec3::new(-420., 0., 224.),
        ),
    }
}
fn zone_of(scene: u64) -> pz::Zone {
    [
        pz::SEALIONS_DEN,
        pz::AL_TAIEU,
        pz::GRAND_PALACE_OF_HU_XZOI,
        pz::GARDEN_OF_RU_HMET,
    ]
    .into_iter()
    .find(|z| z.scene == scene)
    .unwrap()
}
/// A chapter 8 zone (empty population: its residents are covered in 27J)
/// in the r16 (`teleports`) or r15 shape.
fn world(scene: u64, teleports: bool) -> Authority {
    let z = zone_of(scene);
    let (collision, spawn) = ground(z);
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let area = Arc::new(Definition::new_with_spawn(binding, vec![], spawn).unwrap());
    policies(
        Authority::new_area(collision, Vec2::new(spawn.x, spawn.z), z.scene, area).unwrap(),
        teleports,
    )
    .unwrap()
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
/// The six r15 rows, carried unchanged into r16.
fn graph() -> Arc<connections::Graph> {
    let rows = C::ALL.map(|p| p.row()).join("\n");
    Arc::new(
        connections::Graph::parse(format!("FFXI_CONNECTIONS_V1\n{rows}\n").as_bytes()).unwrap(),
    )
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
fn journal_version(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..8], b"FFXIJRNL");
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}
/// Progress through `completed` steps with every battlefield of an earlier
/// step won and every path walked (each talk and fight is covered in
/// world-core).
fn seeded(cp: &mut Checkpoint, completed: u8) {
    let (mut progress, mut keys) = (ml::PromathiaProgress::default(), cp.key_items);
    let mut fields = Ledger::<Promathia>::default();
    while progress.completed() < completed {
        let step = progress.completed();
        for (i, b) in world_core::battlefield::PROMATHIA.iter().enumerate() {
            // 27Q: Dawn's Empyreal Paradox fight is not in this shape.
            if b.step == step
                && i != cm::DALHAM_BATTLEFIELD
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
        assert!(progress
            .complete(
                &mut keys,
                &fields
                    .waive(cm::DALHAM_BATTLEFIELD)
                    .waive(cm::NUNYUNUWI_BATTLEFIELD)
                    .waive(cm::PARADOX_BATTLEFIELD)
            )
            .unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.cop_battlefields = fields;
}
/// A new character in `scene`'s zone, in the r16 or r15 shape.
fn begin(
    root: &std::path::Path,
    scene: u64,
    teleports: bool,
    name: &str,
) -> (Host, CharacterEntry, std::path::PathBuf) {
    let store = save::SaveStore::new(root, scene);
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(world(scene, teleports), entry.gate(), store, graph());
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
    (host, entry, journal)
}
/// Stand by `p`'s device at step `done`, examine it, close the page and let
/// the host advance: the live exit it issues, if any.
fn examine(host: &mut Host, p: C, done: u8) -> Option<connections::Exit> {
    let d = cm::teleport_device(p);
    let device = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == d.id)
        .unwrap_or_else(|| panic!("{} added on its floor", d.name))
        .position;
    let mut cp = host.checkpoint();
    seeded(&mut cp, done);
    cp.position = device + Vec3::new(1.2, 0., 0.);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None, "nothing before the examine");
    assert!(send(host, Command::Interact));
    // While the page is open the request waits.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.pending_exit(), None);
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
/// One and a half metres inside a passage's source plane, on its window's
/// centre line, on the host's floor.
fn at_plane(host: &Host, p: C) -> Vec3 {
    let e = p.exit();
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

#[test]
fn each_teleport_is_gated_carries_one_way_and_refuses_the_walk() {
    // The capability needs chapter 8 and puts each device on its floor.
    let z = pz::SEALIONS_DEN;
    let binding = Binding {
        scene: z.scene,
        area_ordinal: z.area,
        entity_slot: z.entity_slot(),
        entity_source: z.entity_source,
        area_source: 92,
    };
    let bare = || {
        Authority::new_area(
            floors(&[(152.96, [-6., 1.], [176., 192.])]),
            Vec2::new(0., 180.),
            z.scene,
            Arc::new(
                Definition::new_with_spawn(binding, vec![], Vec3::new(0., 152.96, 180.)).unwrap(),
            ),
        )
        .unwrap()
    };
    assert!(bare()
        .with_zilart_content(true)
        .unwrap()
        .with_cop_content(true)
        .unwrap()
        .with_cop_teleports(true)
        .is_err_and(|e| e.contains("chapters 1 to 8")));
    assert!(policies(bare(), true).is_err_and(|e| e.contains("no supported floor")));
    assert!(policies(bare(), false).is_ok());
    let root = root("teleports");
    let (mut host, entry, journal) = begin(&root, z.scene, true, "GateWalker");
    // Sueleen: refused at 7-5, then carries the player to Al'Taieu's south
    // island; nothing else in the Den issues an exit.
    let mut scene = z.scene;
    let route = [
        (C::DenToAltaieu, ml::WARRIORS_PATH, ml::GARDEN_OF_ANTIQUITY),
        (
            C::AltaieuToPalace,
            ml::GARDEN_OF_ANTIQUITY,
            ml::A_FATE_DECIDED,
        ),
        (C::PalaceToGarden, ml::A_FATE_DECIDED, ml::WHEN_ANGELS_FALL),
        (C::GardenToPalace, 0, ml::DAWN),
        (C::PalaceToAltaieu, 0, ml::DAWN),
        (C::AltaieuToDen, 0, ml::DAWN),
    ];
    for (p, early, done) in route {
        assert_eq!(scene, p.source_scene());
        if early != 0 {
            assert_eq!(examine(&mut host, p, early), None, "{p:?} sealed");
            assert_eq!(host.state().teleport, None);
            let d = cm::teleport_device(p);
            let pages = &host
                .state()
                .npcs
                .iter()
                .find(|n| n.id == d.id)
                .unwrap()
                .pages;
            assert_eq!(pages, &[cm::teleport_blocker(p, early).unwrap()]);
        }
        let exit = examine(&mut host, p, done).unwrap_or_else(|| panic!("{p:?} answers"));
        assert_eq!(Some(exit), graph().typed_edge(&p.row()));
        assert_eq!(
            (exit.source(), exit.destination()),
            (p.source_scene(), p.destination_scene())
        );
        // Walking every passage of this zone is refused, even when open.
        for q in C::touching(scene).filter(|q| q.source_scene() == scene) {
            let mut cp = host.checkpoint();
            cp.position = at_plane(&host, q);
            let before = host.checkpoint();
            let (crossed, blocked) = walk(&mut host, &cp);
            assert!(crossed.is_none() && blocked, "{q:?} refused on foot");
            host.restore(before).unwrap();
            // The examine is needed again after the walk test's restores.
            assert_eq!(host.state().teleport, None);
        }
        let exit = examine(&mut host, p, done).unwrap();
        let store = save::SaveStore::new(&root, p.destination_scene());
        host.cross_world(
            exit,
            world(p.destination_scene(), true),
            store.clone(),
            camera(),
        )
        .unwrap();
        let s = host.state();
        assert_eq!(
            s.area.as_ref().unwrap().binding().scene,
            p.destination_scene()
        );
        let arrival = p.exit().arrival;
        assert!(
            (s.player.position - arrival).length() < 0.05,
            "{p:?} lands on its arrival: {:?}",
            s.player.position
        );
        assert_eq!(s.teleport, None, "one way: nothing carries on");
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.pending_exit(), None);
        scene = p.destination_scene();
        // After the teleport: save148 (journal130), two cold Continues
        // exact in the r16 shape and valid in the r15 shape.
        host.save(&store, camera()).unwrap();
        assert_eq!(journal_version(&journal), 130);
        let saved = host.checkpoint();
        for teleports in [true, true, false] {
            let mut entry = CharacterEntry::load(&root);
            let mut cold = Host::with_connections(
                world(scene, teleports),
                entry.gate(),
                store.clone(),
                graph(),
            );
            cold.continue_character(&mut entry).unwrap();
            assert_eq!(cold.checkpoint(), saved, "{p:?} teleports={teleports}");
            cold.advance(1. / 60.).unwrap();
            assert_eq!(cold.pending_exit(), None, "a Continue never carries");
        }
    }
    assert_eq!(scene, z.scene);
    drop(host);
    drop(entry);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_r15_save_at_an_old_walking_passage_continues_cold_twice_under_r16() {
    // Saved under the r15 walking links in Al'Taieu, standing on the south
    // island a step inside the old walking way back to the Den.
    let z = pz::AL_TAIEU;
    let root = root("teleports-r15");
    let (mut host, entry, journal) = begin(&root, z.scene, false, "OldWalker");
    let store = save::SaveStore::new(&root, z.scene);
    assert!(
        host.state()
            .npcs
            .iter()
            .all(|n| cm::teleport_passage(z.scene, n.id).is_none()),
        "r15 has no devices"
    );
    let mut cp = host.checkpoint();
    seeded(&mut cp, ml::A_FATE_DECIDED);
    cp.position = at_plane(&host, C::AltaieuToDen);
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    assert_eq!(journal_version(&journal), 130);
    let saved = host.checkpoint();
    // In r15 that walk is the live exit to the Den.
    assert_eq!(
        walk(&mut host, &saved).0,
        graph().typed_edge(&C::AltaieuToDen.row())
    );
    drop(host);
    drop(entry);
    let files = std::fs::read(&journal).unwrap();
    // Under r16 it Continues cold exactly, twice; the devices stand; the
    // same walk is refused; the Updraft carries the player instead.
    for round in 0..2 {
        let mut entry = CharacterEntry::load(&root);
        let mut host =
            Host::with_connections(world(z.scene, true), entry.gate(), store.clone(), graph());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved, "round {round}");
        assert!(host
            .state()
            .npcs
            .iter()
            .any(|n| n.id == cm::teleport_device(C::AltaieuToDen).id));
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.pending_exit(), None);
        let (crossed, blocked) = walk(&mut host, &saved);
        assert!(crossed.is_none() && blocked, "refused on foot under r16");
        assert_eq!(
            examine(&mut host, C::AltaieuToDen, ml::A_FATE_DECIDED),
            graph().typed_edge(&C::AltaieuToDen.row())
        );
        drop(host);
        drop(entry);
        // Nothing was saved by these rounds.
        assert_eq!(std::fs::read(&journal).unwrap(), files);
    }
    std::fs::remove_dir_all(root).unwrap();
}
