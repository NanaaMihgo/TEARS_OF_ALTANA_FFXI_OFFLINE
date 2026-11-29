//! Host-level re706 client-line passages (`world_core::zone_line_passages`):
//! the client's other arena entrances (Pso'Xja → The Shrouded Maw, Newton
//! Movalpolos → Mine Shaft #2716, Ru'Aun Gardens → La'Loff Amphitheater) are
//! refused on foot exactly as their arena's existing passage is, whether the
//! link is crossed through its authored plane or through a bound client
//! trigger box, while an open walk (Yhoator Jungle → Den of Rancor) crosses.
use crate::{
    connections::{self, zone_lines::ZoneLine},
    identity::{Appearance, CharacterEntry},
    save, Host,
};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Binding, Definition},
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    zone_line_passages::Passage,
};

/// A flat floor (y = 0) of 40 m around the origin in `area`.
fn field(area: u16, scene: u64) -> Authority {
    let def = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: area,
                entity_slot: 6720 + u32::from(area),
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
        ]),
        Vec2::ZERO,
        scene,
        def,
    )
    .unwrap()
}
/// The passage and its reverse as walking rows: out across x = 10 (+X) and
/// back across x = -10 (-X), 10 m wide, arriving at the origin.
fn rows(p: Passage) -> String {
    let (s, d) = (p.source_scene(), p.destination_scene());
    format!(
        "FFXI_CONNECTIONS_V2\n{s:016x}\t{d:016x}\tX\t10\t1\t-5\t5\t-1\t1\t0\t0\t0\t0\t0\n{d:016x}\t{s:016x}\tX\t-10\t-1\t-5\t5\t-1\t1\t0\t0\t0\t0\t0\n"
    )
}
/// A client trigger box for the passage at x = 12 (2 m thick, 10 m wide),
/// clear of the authored plane's approach.
fn line(p: Passage) -> ZoneLine {
    ZoneLine {
        source: p.source_scene(),
        destination: p.destination_scene(),
        tag: *b"zt00",
        marker: *b"zt01",
        centre: Vec3::new(12., 1., 0.),
        yaw: 0.,
        scale: Vec3::new(2., 4., 10.),
        arrival: Vec3::ZERO,
        heading: 0.,
        zones: None,
    }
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
/// Walk from `start` in each direction for half a second; returns the
/// passage refusals seen and whether any live exit permit was issued.
fn walk(host: &mut Host, start: Vec3) -> (Vec<&'static str>, Option<connections::Exit>) {
    let mut cp = host.checkpoint();
    cp.position = start;
    let mut refused = Vec::new();
    let mut permit = None;
    for movement in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        host.restore(cp.clone()).unwrap();
        for _ in 0..40 {
            send(host, Command::Input { movement, yaw: 0. });
            host.advance(1. / 60.).unwrap();
            permit = permit.or(host.pending_exit());
            if permit.is_some() {
                return (refused, permit);
            }
        }
        send(
            host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        );
        for e in host.state().battle.entries() {
            if let world_core::battle::Kind::PassageBlocked(r) = e.kind {
                if !refused.contains(&r) {
                    refused.push(r);
                }
            }
        }
    }
    (refused, permit)
}
fn host(p: Passage, bound: bool, root: &std::path::Path) -> (Host, CharacterEntry) {
    let graph = connections::Graph::parse(rows(p).as_bytes()).unwrap();
    let graph = if bound {
        let (g, n) = graph.with_zone_lines(&[line(p)]).unwrap();
        assert_eq!(n, 1);
        g
    } else {
        graph
    };
    let store = save::SaveStore::new(root, p.source_scene());
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::with_connections(
        field(p.source_area(), p.source_scene()),
        entry.gate(),
        store,
        Arc::new(graph),
    );
    entry
        .enter_with_starting_job("LineWalker".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    (host, entry)
}

#[test]
fn client_arena_entrances_refuse_a_walk_and_open_walks_cross_through_plane_or_box() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-zone-line-passages-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for (p, refusal) in [
        (
            Passage::PsoxjaToMaw,
            Some("The Shrouded Maw opens only through its entrance; examine it to enter."),
        ),
        (
            Passage::NewtonToShaft,
            Some("Mine Shaft #2716 opens only through the Rusty Lever; examine it to enter."),
        ),
        (
            Passage::RuAunToLaLoff,
            Some("This battlefield opens only through its entrance; examine it to enter."),
        ),
        (Passage::YhoatorToRancor, None),
        (Passage::CarpentersToNorthern, None),
    ] {
        for bound in [false, true] {
            let dir = root.join(format!("{p:?}-{bound}"));
            std::fs::create_dir_all(&dir).unwrap();
            let (mut host, _entry) = host(p, bound, &dir);
            // Half a metre short of the plane, or of the box.
            let start = Vec3::new(if bound { 10.5 } else { 9.5 }, 0., 0.);
            let (refused, permit) = walk(&mut host, start);
            match refusal {
                Some(reason) => {
                    assert_eq!(permit, None, "{p:?} bound={bound}");
                    assert_eq!(refused, vec![reason], "{p:?} bound={bound}");
                    assert!(host.state().player.position.x < 13., "{p:?} stays");
                }
                None => {
                    let exit = permit.unwrap_or_else(|| panic!("{p:?} bound={bound} crosses"));
                    assert_eq!(
                        (exit.source(), exit.destination()),
                        (p.source_scene(), p.destination_scene())
                    );
                    assert!(refused.is_empty());
                }
            }
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}
