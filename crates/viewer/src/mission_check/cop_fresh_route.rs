//! Bounded, unseeded first leg of a future earned CoP route. A saved fresh
//! character and actual walking/crossing are evidence; an unreachable gate is
//! an explicit STOP, never a position or mission-state fallback.
use super::*;
mod holla_retry;
use std::{
    collections::{HashSet, VecDeque},
    path::Path,
};

fn catalog_destination(areas: &Areas, scene: u64) -> Option<(u16, String)> {
    areas.choices.iter().find_map(|choice| {
        let paths = choice.area_paths()?;
        let area = asset_cache::area::read(Path::new(&paths.population)).ok()?;
        (area.binding().scene == scene).then(|| (area.binding().area_ordinal, choice.name.clone()))
    })
}

#[test]
fn cop_fresh_first_leg_creates_and_walks_without_trusted_setup() {
    let Some(output) = std::env::var_os("FFXI_COP_FRESH_OUTPUT") else {
        return;
    };
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("actual catalog required");
    let connections =
        std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("actual connection graph required");
    let output = Path::new(&output);
    let parent = output.parent().unwrap().canonicalize().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(
        !parent.starts_with(repo),
        "private output must be outside repository"
    );
    std::fs::create_dir(output).expect("exclusive output required");
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE: fresh CoP first leg did not finish\n").unwrap();
    let graph = Arc::new(world_host::connections::Graph::read(Path::new(&connections)).unwrap());
    let mut areas = Areas {
        choices: crate::area_catalog::read(Path::new(&catalog)).unwrap(),
        by_zone: HashMap::new(),
        graph: graph.clone(),
        outfit: false,
    };
    let campaign = world_core::campaign::Campaign::SanDoria;
    let start = campaign.start();
    let zone = areas.zone(start.area_ordinal).unwrap();
    let scene = zone.scene;
    let authority = zone.content.authority(&zone.terrain, zone.scene).unwrap();
    let root = output.join("profile");
    std::fs::create_dir(&root).unwrap();
    let mut entry = world_host::identity::CharacterEntry::load(&root);
    let mut host = Host::with_connections(
        authority,
        entry.gate(),
        SaveStore::new(&root, scene),
        graph.clone(),
    );
    entry
        .create_with_nation(
            "FreshCop".into(),
            Appearance::Default,
            Appearance::Default.implied_look(),
            Some(world_core::jobs::Job::Warrior),
            campaign,
        )
        .unwrap();
    entry.enter(String::new()).unwrap();
    host.begin_campaign_character(&entry, Some(campaign))
        .unwrap();
    let baseline = host.checkpoint();
    let xp = baseline
        .career
        .progress(
            world_core::jobs::Job::Warrior,
            world_core::job_content::rules_for(baseline.career).unwrap(),
        )
        .unwrap();
    assert_eq!((xp.level, xp.total_xp), (1, 0));
    assert!(baseline.career.party().is_empty());
    assert_eq!(baseline.cop.completed(), 0);
    assert!(baseline.cop_battlefields.active().is_none());
    let camera = world_host::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    host.save(&SaveStore::new(&root, scene), camera).unwrap();
    drop(host);
    drop(entry);
    let (mut host, mut entry) = areas.continued(&root, start.area_ordinal).unwrap();
    assert_eq!(
        host.checkpoint(),
        baseline,
        "fresh private save must cold Continue exactly"
    );
    let goal = world_core::cop_missions::UPPER_JEUNO_SCENE;
    // Graph route is a hint, not proof that gates are open or walkable.
    let mut queue = VecDeque::from([(scene, Vec::<u64>::new())]);
    let mut visited = HashSet::from([scene]);
    let mut route = None;
    while let Some((here, path)) = queue.pop_front() {
        if here == goal {
            route = Some(path);
            break;
        }
        for edge in graph
            .edges()
            .iter()
            .filter(|e| e.source() == here && !e.local_portal())
        {
            if visited.insert(edge.destination()) {
                let mut next = path.clone();
                next.push(edge.destination());
                queue.push_back((edge.destination(), next));
            }
        }
    }
    let mut lines = vec![format!("catalog={catalog:?} connections={connections:?}"), format!("fresh WAR1 XP0 partyempty CoP0, normal campaign start scene={scene:016x}; exact disk Continue PASS"), "Scope: first bounded route leg only; no restored setup, free levels, gear, position, mission or combat state. Graph reachability is not a traversability or earned CoP claim. No native camera/attack acceptance.".into()];
    let Some(route) = route else {
        lines.push("STOP no directed catalog route to Upper Jeuno".into());
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    };
    let next = route[0];
    let exit = *graph
        .edges()
        .iter()
        .find(|e| e.source() == scene && e.destination() == next && !e.local_portal())
        .unwrap();
    let (plane, outward) = exit.map_hint();
    let goal_position = plane + outward * 0.8;
    lines.push(format!(
        "graph hint: {} crossings to Upper Jeuno; first {} at {goal_position:?}",
        route.len(),
        exit.destination_name()
    ));
    let mut waypoints = if let Some(path) = std::env::var_os("FFXI_COP_FRESH_FIRST_TRACE") {
        let bytes = std::fs::read(&path).expect("read Original-motor walking intent");
        let points =
            super::fresh_route::trace_points(&bytes).expect("bounded Original-motor trace");
        assert!(
            host.state().player.position.distance(points[0]) <= 0.25,
            "trace origin must match actual fresh host; no snapping"
        );
        lines.push(format!(
            "Original-motor standalone probe intent={path:?}; actual host replay required"
        ));
        points.into_iter().skip(1).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    waypoints.push(goal_position);
    let mut reached = false;
    for waypoint in waypoints {
        let mut arrived = false;
        for _ in 0..600 {
            if host.pending_exit() == Some(exit) {
                reached = true;
                break;
            }
            if host.pending_exit().is_some() || host.state().health.hp == 0 {
                break;
            }
            let delta = waypoint - host.state().player.position;
            if delta.length() <= 0.12
                && host.state().player.motion == world_core::falling::Motion::Grounded
            {
                arrived = true;
                break;
            }
            send(
                &mut host,
                Command::Input {
                    movement: Vec2::Y,
                    yaw: (-delta.x).atan2(-delta.z),
                },
            )
            .unwrap();
            host.advance(1. / 60.).unwrap();
        }
        if reached {
            break;
        }
        if !arrived {
            lines.push(format!("failed bounded waypoint {waypoint:?}"));
            break;
        }
    }
    if !reached {
        lines.push(format!("STOP actual player failed first directed crossing without setup; position={:?} pending={:?} HP={}", host.state().player.position, host.pending_exit(), host.state().health.hp));
        lines.push("The untouched fresh checkpoint remains available in profile; no later mission or combat milestone is claimed.".into());
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    }
    let Some((ordinal, destination_name)) = catalog_destination(&areas, next) else {
        lines.push(
            "STOP reached first permit but destination population missing; no synthetic crossing"
                .into(),
        );
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    };
    let destination = {
        let z = areas.zone(ordinal).unwrap();
        z.content.authority(&z.terrain, z.scene).unwrap()
    };
    host.cross_world(exit, destination, SaveStore::new(&root, next), camera)
        .unwrap();
    assert_eq!(host.state().career, baseline.career);
    assert_eq!(host.state().inventory, baseline.inventory);
    let crossed = host.checkpoint();
    host.save(&SaveStore::new(&root, next), camera).unwrap();
    drop(host);
    drop(entry);
    (host, entry) = areas.continued(&root, ordinal).unwrap();
    assert_eq!(
        host.checkpoint(),
        crossed,
        "actual crossing must cold Continue exactly"
    );
    lines.push(format!("PASS first ordinary crossing to {destination_name} (area {ordinal}), exact fresh disk Continue; CoP still {}. No later leg claimed.", host.state().cop.completed()));
    std::fs::write(&report, lines.join("\n") + "\n").unwrap();
    let mut current_scene = next;
    for (index, variable) in [
        "FFXI_COP_FRESH_SECOND_TRACE",
        "FFXI_COP_FRESH_THIRD_TRACE",
        "FFXI_COP_FRESH_FOURTH_TRACE",
        "FFXI_COP_FRESH_FIFTH_TRACE",
    ]
    .into_iter()
    .enumerate()
    {
        let Some(path) = std::env::var_os(variable) else {
            break;
        };
        let Some(&destination_scene) = route.get(index + 1) else {
            lines.push(format!("STOP no graph crossing for {variable}"));
            std::fs::write(&report, lines.join("\n") + "\n").unwrap();
            return;
        };
        let exit = *graph
            .edges()
            .iter()
            .find(|e| {
                e.source() == current_scene
                    && e.destination() == destination_scene
                    && !e.local_portal()
            })
            .expect("directed graph hint");
        let bytes = std::fs::read(&path).expect("read Original-motor walking intent");
        let points =
            super::fresh_route::trace_points(&bytes).expect("bounded Original-motor trace");
        assert!(
            host.state().player.position.distance(points[0]) <= 0.25,
            "trace origin must match actual cold host; no snapping"
        );
        lines.push(format!(
            "standalone Original-motor intent={path:?}; actual host replay required"
        ));
        let mut reached = false;
        for waypoint in points.into_iter().skip(1) {
            let mut arrived = false;
            for _ in 0..600 {
                if host.pending_exit() == Some(exit) {
                    reached = true;
                    break;
                }
                if host.pending_exit().is_some() || host.state().health.hp == 0 {
                    break;
                }
                let delta = waypoint - host.state().player.position;
                if delta.length() <= 0.12
                    && host.state().player.motion == world_core::falling::Motion::Grounded
                {
                    arrived = true;
                    break;
                }
                send(
                    &mut host,
                    Command::Input {
                        movement: Vec2::Y,
                        yaw: (-delta.x).atan2(-delta.z),
                    },
                )
                .unwrap();
                host.advance(1. / 60.).unwrap();
            }
            if reached {
                break;
            }
            if !arrived {
                lines.push(format!("STOP {variable} waypoint {waypoint:?}; actual={:?} pending={:?} HP={}. Previous saved crossing is preserved.",host.state().player.position,host.pending_exit(),host.state().health.hp));
                std::fs::write(&report, lines.join("\n") + "\n").unwrap();
                return;
            }
        }
        if !reached {
            lines.push(format!("STOP {variable} ended without its live crossing permit; actual={:?} pending={:?}. Previous saved crossing is preserved.",host.state().player.position,host.pending_exit()));
            std::fs::write(&report, lines.join("\n") + "\n").unwrap();
            return;
        }
        let (ordinal, destination_name) =
            catalog_destination(&areas, destination_scene).expect("destination population");
        let destination = {
            let z = areas.zone(ordinal).unwrap();
            z.content.authority(&z.terrain, z.scene).unwrap()
        };
        host.cross_world(
            exit,
            destination,
            SaveStore::new(&root, destination_scene),
            camera,
        )
        .unwrap();
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, destination_scene), camera)
            .unwrap();
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, ordinal).unwrap();
        assert_eq!(
            host.checkpoint(),
            saved,
            "actual crossing must cold Continue exactly"
        );
        assert_eq!(host.state().cop.completed(), 0);
        lines.push(format!("PASS ordinary crossing to {destination_name} (area {ordinal}), exact disk Continue; CoP0. No later leg claimed."));
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        current_scene = destination_scene;
    }
    if current_scene != goal {
        return;
    }
    let actor = world_core::cop_missions::MONBERAUX.id;
    if let Err(reason) = super::fresh_route::near(&mut host, actor, &graph) {
        lines.push(format!(
            "STOP ordinary Monberaux approach: {reason}; last arrival save preserved"
        ));
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    }
    let accepted = send(&mut host, Command::Interact).unwrap();
    if !accepted
        || host.state().cop.completed() != 1
        || !host
            .state()
            .key_items
            .has(world_core::key_items::KeyItem::MysteriousAmulet)
    {
        lines.push(format!("STOP Monberaux ordinary interaction accepted={accepted} CoP={} amulet={}; last arrival save preserved", host.state().cop.completed(), host.state().key_items.has(world_core::key_items::KeyItem::MysteriousAmulet)));
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    }
    send(&mut host, Command::CloseDialogue).unwrap();
    let saved = host.checkpoint();
    host.save(&SaveStore::new(&root, goal), camera).unwrap();
    drop(host);
    drop(entry);
    let (cold, _entry) = areas
        .continued(&root, world_core::cop_missions::UPPER_JEUNO_AREA)
        .unwrap();
    assert_eq!(
        cold.checkpoint(),
        saved,
        "ordinary CoP 1-1 must cold Continue exactly"
    );
    lines.push("PASS CoP 1-1: ordinary on-foot Monberaux interaction granted Mysterious Amulet and one mission step; exact disk Continue. Authored offline text/placement; no retail cutscene fidelity claim.".into());
    std::fs::write(&report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_one_one_continues_to_ordinary_one_two_without_setup() {
    let Some(output) = std::env::var_os("FFXI_COP_ONE_TWO_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_ONE_TWO_PROFILE").expect("saved CoP 1-1 profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("actual catalog required");
    let connections =
        std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("actual connections required");
    let output = Path::new(&output);
    let parent = output.parent().unwrap().canonicalize().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!parent.starts_with(repo));
    std::fs::create_dir(output).expect("exclusive private output");
    let root = output.join("profile-copy");
    let source = Path::new(&source);
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE CoP 1-2 continuation\n").unwrap();
    let graph = Arc::new(world_host::connections::Graph::read(Path::new(&connections)).unwrap());
    let mut areas = Areas {
        choices: crate::area_catalog::read(Path::new(&catalog)).unwrap(),
        by_zone: HashMap::new(),
        graph: graph.clone(),
        outfit: false,
    };
    let (mut host, mut entry) = areas
        .continued(&root, world_core::cop_missions::UPPER_JEUNO_AREA)
        .unwrap();
    assert_eq!(
        host.state().career.campaign(),
        Some(world_core::campaign::Campaign::SanDoria)
    );
    assert_eq!(host.state().cop.completed(), 1);
    assert!(host
        .state()
        .key_items
        .has(world_core::key_items::KeyItem::MysteriousAmulet));
    let before = host.checkpoint();
    let camera = world_host::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let scene = world_core::cop_missions::UPPER_JEUNO_SCENE;
    host.save(&SaveStore::new(&root, scene), camera).unwrap();
    drop(host);
    drop(entry);
    (host, entry) = areas
        .continued(&root, world_core::cop_missions::UPPER_JEUNO_AREA)
        .unwrap();
    assert_eq!(
        host.checkpoint(),
        before,
        "source-copy checkpoint must cold Continue exactly"
    );
    let goal = world_core::cop_missions::RULUDE_SCENE;
    let exit = *graph
        .edges()
        .iter()
        .find(|e| e.source() == scene && e.destination() == goal && !e.local_portal())
        .expect("Upper Jeuno to Ru'Lude typed connection");
    let mut lines = vec![format!("source={source:?}; source prior history independently unverified unless joined to preserved re170 proof/hashes"), format!("exact cold Continue: CoP1+Mysterious Amulet, position={:?}", host.state().player.position), "Scope: private bounded profile copy; no setup checkpoint, position, progression, gear or level changes. Original source is read only. Authored offline travel/dialogue, no retail event claim.".into()];
    let Some(path) = std::env::var_os("FFXI_COP_ONE_TWO_TRACE") else {
        lines.push("STOP no Original-motor movement intent supplied; no crossing or later progress claimed".into());
        for (name, bytes) in &originals {
            assert_eq!(
                &std::fs::read(source.join(name)).unwrap(),
                bytes,
                "source profile unchanged"
            );
        }
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    };
    let points = super::fresh_route::trace_points(&std::fs::read(&path).unwrap()).unwrap();
    assert!(
        host.state().player.position.distance(points[0]) <= 0.25,
        "actual host/trace origin mismatch; no snapping"
    );
    lines.push(format!(
        "standalone Original-motor intent={path:?}; live host replay required"
    ));
    let mut reached = false;
    for waypoint in points.into_iter().skip(1) {
        let mut arrived = false;
        for _ in 0..600 {
            if host.pending_exit() == Some(exit) {
                reached = true;
                break;
            }
            if host.pending_exit().is_some() || host.state().health.hp == 0 {
                break;
            }
            let delta = waypoint - host.state().player.position;
            if delta.length() <= 0.12
                && host.state().player.motion == world_core::falling::Motion::Grounded
            {
                arrived = true;
                break;
            }
            send(
                &mut host,
                Command::Input {
                    movement: Vec2::Y,
                    yaw: (-delta.x).atan2(-delta.z),
                },
            )
            .unwrap();
            host.advance(1. / 60.).unwrap();
        }
        if reached {
            break;
        }
        if !arrived {
            lines.push(format!(
                "STOP waypoint {waypoint:?}; actual={:?} pending={:?} HP={}",
                host.state().player.position,
                host.pending_exit(),
                host.state().health.hp
            ));
            for (name, bytes) in &originals {
                assert_eq!(&std::fs::read(source.join(name)).unwrap(), bytes);
            }
            std::fs::write(&report, lines.join("\n") + "\n").unwrap();
            return;
        }
    }
    if !reached {
        lines.push("STOP route ended without actual Ru'Lude crossing permit".into());
        for (name, bytes) in &originals {
            assert_eq!(&std::fs::read(source.join(name)).unwrap(), bytes);
        }
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    }
    let destination = {
        let z = areas.zone(world_core::cop_missions::RULUDE_AREA).unwrap();
        z.content.authority(&z.terrain, z.scene).unwrap()
    };
    host.cross_world(exit, destination, SaveStore::new(&root, goal), camera)
        .unwrap();
    let crossed = host.checkpoint();
    host.save(&SaveStore::new(&root, goal), camera).unwrap();
    drop(host);
    drop(entry);
    (host, entry) = areas
        .continued(&root, world_core::cop_missions::RULUDE_AREA)
        .unwrap();
    assert_eq!(host.checkpoint(), crossed);
    let approach = if let Some(path) = std::env::var_os("FFXI_COP_ONE_TWO_APPROACH_TRACE") {
        let points = super::fresh_route::trace_points(&std::fs::read(&path).unwrap()).unwrap();
        if host.state().player.position.distance(points[0]) > 0.25 {
            Err("approach trace does not start at actual cold host pose".to_owned())
        } else {
            lines.push(format!(
                "Ru'Lude standalone Original-motor intent={path:?}; actual host replay required"
            ));
            let mut failure = None;
            for waypoint in points.into_iter().skip(1) {
                let mut arrived = false;
                for _ in 0..600 {
                    if host.pending_exit().is_some() || host.state().health.hp == 0 {
                        break;
                    }
                    let delta = waypoint - host.state().player.position;
                    if delta.length() <= 0.12
                        && host.state().player.motion == world_core::falling::Motion::Grounded
                    {
                        arrived = true;
                        break;
                    }
                    send(
                        &mut host,
                        Command::Input {
                            movement: Vec2::Y,
                            yaw: (-delta.x).atan2(-delta.z),
                        },
                    )
                    .unwrap();
                    host.advance(1. / 60.).unwrap();
                }
                if !arrived {
                    failure = Some(format!(
                        "approach waypoint {waypoint:?}; actual={:?}, pending={:?}",
                        host.state().player.position,
                        host.pending_exit()
                    ));
                    break;
                }
            }
            if let Some(reason) = failure {
                Err(reason)
            } else {
                Ok(())
            }
        }
    } else {
        super::fresh_route::near(&mut host, world_core::cop_missions::PHERIMOCIEL.id, &graph)
    };
    if let Err(reason) = approach {
        lines.push(format!(
            "STOP ordinary Pherimociel approach: {reason}; Ru'Lude arrival saved"
        ));
        for (name, bytes) in &originals {
            assert_eq!(&std::fs::read(source.join(name)).unwrap(), bytes);
        }
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    }
    let accepted = send(&mut host, Command::Interact).unwrap();
    if !accepted || host.state().cop.completed() != 2 {
        lines.push(format!(
            "STOP Pherimociel interaction accepted={accepted} CoP={}; Ru'Lude arrival saved",
            host.state().cop.completed()
        ));
        for (name, bytes) in &originals {
            assert_eq!(&std::fs::read(source.join(name)).unwrap(), bytes);
        }
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
        return;
    }
    send(&mut host, Command::CloseDialogue).unwrap();
    let saved = host.checkpoint();
    host.save(&SaveStore::new(&root, goal), camera).unwrap();
    drop(host);
    drop(entry);
    let (cold, _entry) = areas
        .continued(&root, world_core::cop_missions::RULUDE_AREA)
        .unwrap();
    assert_eq!(cold.checkpoint(), saved);
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source profile unchanged"
        );
    }
    lines.push("PASS normal Upper Jeuno→Ru'Lude crossing, on-foot Pherimociel interaction completed CoP1-2, exact disk Continue, source bytes unchanged; no later step claimed".into());
    std::fs::write(&report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_one_two_ordinary_return_toward_holla_without_setup() {
    let earned_attempt = std::env::var_os("FFXI_COP_WAR12_HOLLA_OUTPUT");
    let Some(output) = earned_attempt
        .clone()
        .or_else(|| std::env::var_os("FFXI_COP_HOLLA_ROUTE_OUTPUT"))
    else {
        return;
    };
    let source = if earned_attempt.is_some() {
        std::env::var_os("FFXI_COP_WAR12_HOLLA_PROFILE")
    } else {
        std::env::var_os("FFXI_COP_HOLLA_ROUTE_PROFILE")
    }
    .expect("saved earned profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("actual catalog required");
    let connections =
        std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("actual connections required");
    let output = Path::new(&output);
    let parent = output.parent().unwrap().canonicalize().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!parent.starts_with(repo));
    std::fs::create_dir(output).expect("exclusive private output");
    let root = output.join("profile-copy");
    let source = Path::new(&source);
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE CoP Holla route\n").unwrap();
    let graph = Arc::new(world_host::connections::Graph::read(Path::new(&connections)).unwrap());
    let mut areas = Areas {
        choices: crate::area_catalog::read(Path::new(&catalog)).unwrap(),
        by_zone: HashMap::new(),
        graph: graph.clone(),
        outfit: false,
    };
    let start_area = if earned_attempt.is_some() {
        101
    } else {
        world_core::cop_missions::RULUDE_AREA
    };
    let (mut host, mut entry) = areas.continued(&root, start_area).unwrap();
    assert_eq!(
        host.state().career.campaign(),
        Some(world_core::campaign::Campaign::SanDoria)
    );
    assert_eq!(host.state().cop.completed(), 2);
    if earned_attempt.is_some() {
        let xp = host
            .state()
            .career
            .progress(
                world_core::jobs::Job::Warrior,
                world_core::job_content::rules_for(host.state().career).unwrap(),
            )
            .unwrap();
        assert_eq!(
            (xp.level, xp.total_xp),
            (12, 18842),
            "expected exact earned WAR12 source"
        );
    }
    assert!(host
        .state()
        .key_items
        .has(world_core::key_items::KeyItem::MysteriousAmulet));
    let mut lines = vec![format!("source={source:?}; prior history is independently unverified except where joined to preserved re170/re176 reports and hashes"), format!("cold Continue CoP2 with Mysterious Amulet at {:?}",host.state().player.position), "Scope: bounded private copy, ordinary host movement/crossing and saves only; no position/progression/gear/level grants. Authored geography; no retail or combat claim.".into()];
    let camera = world_host::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let segments = if earned_attempt.is_some() {
        vec![
            (
                "FFXI_COP_WAR12_EAST_TRACE",
                0x08ec3df35480439d,
                0xcf4bef0af0fb23d6,
            ),
            (
                "FFXI_COP_WAR12_WEST_TRACE",
                0xcf4bef0af0fb23d6,
                0x0665d6aeb5ff364f,
            ),
            (
                "FFXI_COP_WAR12_LATHEINE_TRACE",
                0x0665d6aeb5ff364f,
                world_core::zilart_zones::HOLLA.scene,
            ),
        ]
    } else {
        vec![
            (
                "FFXI_COP_RETURN_RULUDE_TRACE",
                world_core::cop_missions::RULUDE_SCENE,
                world_core::cop_missions::UPPER_JEUNO_SCENE,
            ),
            (
                "FFXI_COP_RETURN_UPPER_TRACE",
                world_core::cop_missions::UPPER_JEUNO_SCENE,
                0xa091a9722cc49366,
            ),
            (
                "FFXI_COP_RETURN_BATALLIA_TRACE",
                0xa091a9722cc49366,
                0xe6fb37a00ae36096,
            ),
            (
                "FFXI_COP_RETURN_JUGNER_TRACE",
                0xe6fb37a00ae36096,
                0x0665d6aeb5ff364f,
            ),
            (
                "FFXI_COP_RETURN_LATHEINE_TRACE",
                0x0665d6aeb5ff364f,
                world_core::zilart_zones::HOLLA.scene,
            ),
        ]
    };
    for (variable, scene, destination_scene) in segments {
        let Some(path) = std::env::var_os(variable) else {
            lines.push(format!(
                "STOP {variable} not supplied; last actual saved area retained"
            ));
            break;
        };
        assert_eq!(host.state().area.as_ref().unwrap().binding().scene, scene);
        let exit = *graph
            .edges()
            .iter()
            .find(|e| {
                e.source() == scene && e.destination() == destination_scene && !e.local_portal()
            })
            .expect("catalog directed crossing");
        let points = super::fresh_route::trace_points(&std::fs::read(&path).unwrap()).unwrap();
        assert!(
            host.state().player.position.distance(points[0]) <= 0.25,
            "trace origin differs from actual host; no snapping"
        );
        lines.push(format!(
            "standalone Original-player intent={path:?}; actual host must replay"
        ));
        let mut crossed = false;
        let mut failed = None;
        for waypoint in points.into_iter().skip(1) {
            let mut arrived = false;
            for _ in 0..600 {
                if host.pending_exit() == Some(exit) {
                    crossed = true;
                    break;
                }
                if host.pending_exit().is_some() || host.state().health.hp == 0 {
                    break;
                }
                let delta = waypoint - host.state().player.position;
                if delta.length() <= 0.12
                    && host.state().player.motion == world_core::falling::Motion::Grounded
                {
                    arrived = true;
                    break;
                }
                send(
                    &mut host,
                    Command::Input {
                        movement: Vec2::Y,
                        yaw: (-delta.x).atan2(-delta.z),
                    },
                )
                .unwrap();
                host.advance(1. / 60.).unwrap();
            }
            if crossed {
                break;
            }
            if !arrived {
                failed = Some(format!(
                    "waypoint {waypoint:?}, actual={:?}, pending={:?}, HP={}",
                    host.state().player.position,
                    host.pending_exit(),
                    host.state().health.hp
                ));
                break;
            }
        }
        if !crossed {
            lines.push(format!(
                "STOP {variable}: {}; previous saved area retained",
                failed.unwrap_or_else(|| "no live crossing permit".into())
            ));
            break;
        }
        let (ordinal, destination_name) =
            catalog_destination(&areas, destination_scene).expect("actual catalog destination");
        let destination = {
            let z = areas.zone(ordinal).unwrap();
            z.content.authority(&z.terrain, z.scene).unwrap()
        };
        host.cross_world(
            exit,
            destination,
            SaveStore::new(&root, destination_scene),
            camera,
        )
        .unwrap();
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, destination_scene), camera)
            .unwrap();
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, ordinal).unwrap();
        assert_eq!(
            host.checkpoint(),
            saved,
            "each crossing must cold Continue exactly"
        );
        assert_eq!(host.state().cop.completed(), 2);
        lines.push(format!("PASS ordinary crossing to {destination_name} (area {ordinal}), exact cold Continue, CoP2"));
        std::fs::write(&report, lines.join("\n") + "\n").unwrap();
    }
    if let Some(path) = std::env::var_os("FFXI_COP_HOLLA_FLUX_TRACE") {
        let holla = world_core::zilart_zones::HOLLA;
        if host.state().area.as_ref().unwrap().binding().scene != holla.scene {
            lines.push("STOP Memory Flux approach requires actual Holla arrival".into());
        } else {
            let points = super::fresh_route::trace_points(&std::fs::read(&path).unwrap()).unwrap();
            assert!(
                host.state().player.position.distance(points[0]) <= 0.25,
                "Flux trace origin differs from actual arrival"
            );
            let mut failure = None;
            for waypoint in points.into_iter().skip(1) {
                let mut arrived = false;
                for _ in 0..600 {
                    if host.pending_exit().is_some() || host.state().health.hp == 0 {
                        break;
                    }
                    let delta = waypoint - host.state().player.position;
                    if delta.length() <= 0.12
                        && host.state().player.motion == world_core::falling::Motion::Grounded
                    {
                        arrived = true;
                        break;
                    }
                    send(
                        &mut host,
                        Command::Input {
                            movement: Vec2::Y,
                            yaw: (-delta.x).atan2(-delta.z),
                        },
                    )
                    .unwrap();
                    host.advance(1. / 60.).unwrap();
                }
                if !arrived {
                    failure = Some(format!(
                        "Flux waypoint {waypoint:?}; actual={:?}, pending={:?}, HP={}",
                        host.state().player.position,
                        host.pending_exit(),
                        host.state().health.hp
                    ));
                    break;
                }
            }
            if let Some(reason) = failure {
                lines.push(format!("STOP {reason}; Holla arrival saved"));
            } else {
                let accepted = send(&mut host, Command::Interact).unwrap();
                if !accepted || host.state().cop_battlefields.active_index() != Some(0) {
                    lines.push(format!("STOP Memory Flux interaction accepted={accepted}, battlefield={:?}; Holla arrival saved", host.state().cop_battlefields.active_index()));
                } else {
                    send(&mut host, Command::CloseDialogue).unwrap();
                    host.advance(1. / 60.).unwrap();
                    let inward = graph
                        .typed_edge(&world_core::promathia_zones::ArenaPassage::HollaToSpire.row())
                        .expect("actual Holla passage");
                    if host.pending_exit() != Some(inward) {
                        lines.push(format!(
                            "STOP normal admitted passage absent: {:?}; Holla arrival saved",
                            host.pending_exit()
                        ));
                    } else {
                        let spire = world_core::promathia_zones::SPIRE_OF_HOLLA;
                        let destination = {
                            let z = areas.zone(spire.area).unwrap();
                            z.content.authority(&z.terrain, z.scene).unwrap()
                        };
                        host.cross_world(
                            inward,
                            destination,
                            SaveStore::new(&root, spire.scene),
                            camera,
                        )
                        .unwrap();
                        let wreaker = world_core::promathia_zones::HOLLA_SPIRE_FOES[0].id;
                        assert!(host.state().npc_visible(wreaker));
                        assert_eq!(host.state().cop.completed(), 2);
                        let saved = host.checkpoint();
                        host.save(&SaveStore::new(&root, spire.scene), camera)
                            .unwrap();
                        drop(host);
                        drop(entry);
                        (host, entry) = areas.continued(&root, spire.area).unwrap();
                        assert_eq!(
                            host.checkpoint(),
                            saved,
                            "Holla admission must cold Continue exactly"
                        );
                        if earned_attempt.is_some() {
                            let xp = host
                                .state()
                                .career
                                .progress(
                                    world_core::jobs::Job::Warrior,
                                    world_core::job_content::rules_for(host.state().career)
                                        .unwrap(),
                                )
                                .unwrap();
                            assert_eq!((xp.level, xp.total_xp), (12, 18842));
                            lines.push("PASS same earned WAR12/18842 XP character at admitted battlefield cold Continue; no win injected".into());
                        }
                        lines.push(format!("PASS ordinary Memory Flux interaction, admitted live host passage and visible Wreaker {wreaker:08x}; exact Spire of Holla cold Continue, CoP2. No combat, victory, or retail staging claim."));
                    }
                }
            }
        }
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source profile unchanged"
        );
    }
    drop(entry);
    lines.push("Source bytes unchanged; only the explicitly reported milestones are claimed. No Spire victory or later CoP step established.".into());
    std::fs::write(&report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_starter_practice_without_grants() {
    let Some(output) = std::env::var_os("FFXI_COP_PRACTICE_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_PRACTICE_PROFILE").expect("earned La Theine profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let trace = std::env::var_os("FFXI_COP_PRACTICE_TRACE").expect("actual motor intent required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned starter branch\n").unwrap();
    let mut lines = vec![format!("source={source:?}; prior earned history requires re170/re176/re181b provenance and hashes"), "Private profile copy; normal host movement, fights, earned rewards, recovery and saves only. No granted levels, gear, kills, position, resource refills or balancing changes.".into()];
    let run = (|| -> Result<(), String> {
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 102)?;
        if host.state().cop.completed() != 2
            || host.state().career.campaign() != Some(world_core::campaign::Campaign::SanDoria)
        {
            return Err("source is not the expected CoP2 San d'Oria character".into());
        }
        let points =
            super::fresh_route::trace_points(&std::fs::read(&trace).map_err(|e| e.to_string())?)?;
        if host.state().player.position.distance(points[0]) > 0.25 {
            return Err("trace origin differs from actual host; no snapping".into());
        }
        let source_scene = host
            .state()
            .area
            .as_ref()
            .ok_or("missing area")?
            .binding()
            .scene;
        let destination_scene = areas.zone(100)?.scene;
        let exit = *graph
            .edges()
            .iter()
            .find(|e| {
                e.source() == source_scene
                    && e.destination() == destination_scene
                    && !e.local_portal()
            })
            .ok_or("West Ronfaure crossing absent")?;
        let mut reached = false;
        for waypoint in points.into_iter().skip(1) {
            let mut arrived = false;
            for _ in 0..600 {
                if host.pending_exit() == Some(exit) {
                    reached = true;
                    break;
                }
                if host.pending_exit().is_some() || host.state().health.hp == 0 {
                    break;
                }
                let d = waypoint - host.state().player.position;
                if d.length() <= 0.12
                    && host.state().player.motion == world_core::falling::Motion::Grounded
                {
                    arrived = true;
                    break;
                }
                send(
                    &mut host,
                    Command::Input {
                        movement: Vec2::Y,
                        yaw: (-d.x).atan2(-d.z),
                    },
                )?;
                host.advance(1. / 60.)?;
            }
            if reached {
                break;
            }
            if !arrived {
                return Err(format!(
                    "walking stopped at {waypoint:?}, actual={:?}, pending={:?}, HP={}",
                    host.state().player.position,
                    host.pending_exit(),
                    host.state().health.hp
                ));
            }
        }
        if !reached {
            return Err("trace ended without live West Ronfaure crossing permit".into());
        }
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let destination = {
            let z = areas.zone(100)?;
            z.content.authority(&z.terrain, z.scene)?
        };
        host.cross_world(
            exit,
            destination,
            SaveStore::new(&root, destination_scene),
            camera,
        )?;
        let crossing = host.checkpoint();
        host.save(&SaveStore::new(&root, destination_scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, 100)?;
        if host.checkpoint() != crossing {
            return Err("West Ronfaure cold Continue mismatch".into());
        }
        lines.push("PASS normal crossing to West Ronfaure100, exact cold Continue".into());
        let def = host
            .state()
            .area_objective_def
            .as_ref()
            .ok_or("West Field Practice unavailable")?;
        let giver = def.giver();
        let targets = def.targets().to_vec();
        let required = def.required();
        if targets.is_empty()
            || required == 0
            || host.state().area_objective.phase() != world_core::area_objective::Phase::Available
        {
            return Err("Field Practice not initially available".into());
        }
        if let Some(path) = std::env::var_os("FFXI_COP_PRACTICE_MANUAL_TRACE") {
            let points = super::fresh_route::trace_points(
                &std::fs::read(&path).map_err(|e| e.to_string())?,
            )?;
            super::fresh_route::follow_trace(&mut host, &points)?;
            lines.push(format!(
                "PASS actual host replayed Field Manual approach intent={path:?}"
            ));
        }
        super::fresh_route::near(&mut host, giver, &graph)?;
        if !send(&mut host, Command::Interact)?
            || host.state().area_objective.phase() != world_core::area_objective::Phase::Active
        {
            return Err("ordinary Field Practice acceptance refused".into());
        }
        send(&mut host, Command::CloseDialogue)?;
        for number in 1..=required {
            let target = targets[usize::from(number - 1) % targets.len()];
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("normal target selection refused {target:08x}"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("normal engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won
                || outcome.lost
                || !outcome.defeated.contains(&target)
                || host.state().area_objective.kills() != number
            {
                return Err(format!(
                    "ordinary fight {number} did not win target {target:08x}; HP={}, kills={}",
                    host.state().health.hp,
                    host.state().area_objective.kills()
                ));
            }
            lines.push(format!(
                "PASS earned fight {number}: target={target:08x} seconds={:.1} HP={}",
                outcome.seconds,
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, destination_scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 100)?;
            if host.checkpoint() != saved {
                return Err(format!("fight {number} cold Continue mismatch"));
            }
        }
        super::fresh_route::near(&mut host, giver, &graph)?;
        if !send(&mut host, Command::Interact)?
            || host.state().area_objective.phase() != world_core::area_objective::Phase::Claimed
        {
            return Err("normal practice reward claim refused".into());
        }
        send(&mut host, Command::CloseDialogue)?;
        let claimed = host.checkpoint();
        let job = world_core::jobs::Job::Warrior;
        let xp = host.state().career.progress(
            job,
            world_core::job_content::rules_for(host.state().career)?,
        )?;
        host.save(&SaveStore::new(&root, destination_scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, 100)?;
        if host.checkpoint() != claimed {
            return Err("practice claim cold Continue mismatch".into());
        }
        let before_repeat = host.checkpoint();
        send(&mut host, Command::Interact)?;
        send(&mut host, Command::CloseDialogue)?;
        if host.checkpoint() != before_repeat {
            return Err("repeat claim changed durable state".into());
        }
        lines.push(format!("PASS normal Field Practice claim: WAR level{} total XP{}, {} required fights, exact cold Continue, repeat does not pay; CoP{}",xp.level,xp.total_xp,required,host.state().cop.completed()));
        drop(entry);
        Ok(())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source profile unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged. This is an early earned branch, not level70 or a Spire win."
            .into(),
    );
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_practice_profile_reaches_level_two_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_TWO_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_LEVEL_TWO_PROFILE").expect("earned practice profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level-two branch\n").unwrap();
    let mut lines = vec![format!("source={source:?}; prior history requires preserved re170/re176/re181b/re194 proof and hashes"), "Normal hostile selection/combat, rest/respawn and exact disk saves only; no setup, grants, refills, level changes or balancing mutations.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{area_objective::Phase, jobs::Job, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 100)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let first = progress(&host)?;
        if host.state().cop.completed() != 2
            || host.state().area_objective.phase() != Phase::Claimed
            || first.level != 1
            || first.total_xp != 295
        {
            return Err(format!(
                "unexpected earned source CoP{} practice{:?} level{} XP{}",
                host.state().cop.completed(),
                host.state().area_objective.phase(),
                first.level,
                first.total_xp
            ));
        }
        if !host
            .state()
            .career
            .party()
            .is_active(Member::SanDoriaHealer)
        {
            return Err("earned Field Practice healer is not active; no recruitment grant".into());
        }
        let target = *host
            .state()
            .area_objective_def
            .as_ref()
            .ok_or("practice definition absent")?
            .targets()
            .first()
            .ok_or("practice target absent")?;
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=8 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("ordinary selection refused {target:08x}"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "ordinary fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary fight{number}, target={target:08x}, HP{}, WAR level{} XP{}",
                host.state().health.hp,
                earned.level,
                earned.total_xp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 100)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before_xp = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before_xp {
                return Err("continued reward repeated".into());
            }
            if earned.level >= 2 {
                if host.state().cop.completed() != 2
                    || host.state().area_objective.phase() != Phase::Claimed
                {
                    return Err("earned mission/practice state changed".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with active healer, actual wins, normal recovery and cold Continue; no duplicate XP after60 ticks",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level2 not reached within eight normal fights".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source profile unchanged"
        );
    }
    lines.push("Source bytes unchanged; this does not establish level70, gear readiness or any Spire victory.".into());
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_level_two_home_recruitment_without_setup() {
    let Some(output) = std::env::var_os("FFXI_COP_RECRUIT_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_RECRUIT_PROFILE").expect("earned level2 profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let graph = Arc::new(world_host::connections::Graph::read(Path::new(&connections)).unwrap());
    let mut areas = Areas {
        choices: crate::area_catalog::read(Path::new(&catalog)).unwrap(),
        by_zone: HashMap::new(),
        graph,
        outfit: false,
    };
    let (mut host, mut entry) = areas.continued(&root, 100).unwrap();
    let xp = host
        .state()
        .career
        .progress(
            world_core::jobs::Job::Warrior,
            world_core::job_content::rules_for(host.state().career).unwrap(),
        )
        .unwrap();
    assert_eq!(
        (host.state().cop.completed(), xp.level, xp.total_xp),
        (2, 2, 595)
    );
    assert_eq!(
        host.state().area_objective.phase(),
        world_core::area_objective::Phase::Claimed
    );
    let healer = host
        .state()
        .career
        .party()
        .is_active(world_core::party::Member::SanDoriaHealer);
    let mut lines = vec![format!("source={source:?}; earned history depends on preserved re170/re176/re181b/re194/re196 proof and hashes"),format!("Cold Continue: CoP2 WAR2 XP595, Field Practice claimed, healer_active={healer}, position={:?}, HP{}; no host setup or grants.",host.state().player.position,host.state().health.hp)];
    let run = (|| -> Result<(), String> {
        let gate_path = std::env::var_os("FFXI_COP_RECRUIT_GATE_TRACE")
            .ok_or("homeward Original-motor intent not supplied")?;
        let points = super::fresh_route::trace_points(
            &std::fs::read(&gate_path).map_err(|e| e.to_string())?,
        )?;
        if host.state().player.position.distance(points[0]) > 0.25 {
            return Err("actual host pose does not match gate trace; no snapping".into());
        }
        let source_scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let city_scene = areas
            .zone(
                world_core::campaign::Campaign::SanDoria
                    .start()
                    .area_ordinal,
            )?
            .scene;
        let exit = *areas
            .graph
            .edges()
            .iter()
            .find(|e| {
                e.source() == source_scene && e.destination() == city_scene && !e.local_portal()
            })
            .ok_or("city crossing absent")?;
        let mut reached = false;
        for waypoint in points.into_iter().skip(1) {
            let mut arrived = false;
            for _ in 0..600 {
                if host.pending_exit() == Some(exit) {
                    reached = true;
                    break;
                }
                if host.pending_exit().is_some() || host.state().health.hp == 0 {
                    break;
                }
                let d = waypoint - host.state().player.position;
                if d.length() <= 0.12
                    && host.state().player.motion == world_core::falling::Motion::Grounded
                {
                    arrived = true;
                    break;
                }
                send(
                    &mut host,
                    Command::Input {
                        movement: Vec2::Y,
                        yaw: (-d.x).atan2(-d.z),
                    },
                )?;
                host.advance(1. / 60.)?;
            }
            if reached {
                break;
            }
            if !arrived {
                return Err(format!(
                    "gate waypoint {waypoint:?} blocked at {:?}",
                    host.state().player.position
                ));
            }
        }
        if !reached {
            return Err("normal city crossing permit not issued".into());
        }
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let city = {
            let z = areas.zone(
                world_core::campaign::Campaign::SanDoria
                    .start()
                    .area_ordinal,
            )?;
            z.content.authority(&z.terrain, z.scene)?
        };
        host.cross_world(exit, city, SaveStore::new(&root, city_scene), camera)?;
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, city_scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(
            &root,
            world_core::campaign::Campaign::SanDoria
                .start()
                .area_ordinal,
        )?;
        if host.checkpoint() != saved {
            return Err("city crossing cold Continue mismatch".into());
        }
        lines.push(
            "PASS normal West Ronfaure→Southern San d'Oria crossing and exact cold Continue".into(),
        );
        let home_path = std::env::var_os("FFXI_COP_RECRUIT_HOME_TRACE")
            .ok_or("home station Original-motor intent not supplied")?;
        let points = super::fresh_route::trace_points(
            &std::fs::read(&home_path).map_err(|e| e.to_string())?,
        )?;
        super::fresh_route::follow_trace(&mut host, &points)?;
        if !send(&mut host, Command::RecruitParty)? {
            return Err(format!(
                "ordinary home recruitment refused: {:?}",
                host.state().party_recruit_blocker()
            ));
        }
        for member in [
            world_core::party::Member::SanDoriaVanguard,
            world_core::party::Member::SanDoriaGuardian,
            world_core::party::Member::SanDoriaMage,
            world_core::party::Member::SanDoriaRanger,
        ] {
            if !send(&mut host, Command::InviteCompanion(member))? {
                return Err(format!("ordinary invitation refused: {member:?}"));
            }
        }
        if !host
            .state()
            .career
            .party()
            .is_active(world_core::party::Member::SanDoriaHealer)
        {
            return Err("earned healer lost during recruitment".into());
        }
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, city_scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(
            &root,
            world_core::campaign::Campaign::SanDoria
                .start()
                .area_ordinal,
        )?;
        if host.checkpoint() != saved {
            return Err("recruited roster cold Continue mismatch".into());
        }
        let xp = host.state().career.progress(
            world_core::jobs::Job::Warrior,
            world_core::job_content::rules_for(host.state().career)?,
        )?;
        if (host.state().cop.completed(), xp.level, xp.total_xp) != (2, 2, 595) {
            return Err("recruitment altered earned career/CoP".into());
        }
        lines.push(format!("PASS ordinary home roster recruitment and invitations; {} active companions including earned healer; exact cold Continue, WAR2 XP595 CoP2",host.state().career.party().members().count()));
        drop(entry);
        Ok(())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push("Source bytes unchanged; no free gear, level70 or Spire victory claimed.".into());
    std::fs::write(output.join("report.txt"), lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_full_party_reaches_level_three_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_THREE_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_LEVEL_THREE_PROFILE").expect("earned roster profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let trace =
        std::env::var_os("FFXI_COP_LEVEL_THREE_TRACE").expect("normal field gate intent required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level3 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201 proofs and hashes"),"Ordinary host movement, combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{jobs::Job, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let start = world_core::campaign::Campaign::SanDoria.start();
        let (mut host, mut entry) = areas.continued(&root, start.area_ordinal)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let xp = progress(&host)?;
        if (host.state().cop.completed(), xp.level, xp.total_xp) != (2, 2, 595)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR2 roster".into());
        }
        let points =
            super::fresh_route::trace_points(&std::fs::read(&trace).map_err(|e| e.to_string())?)?;
        if host.state().player.position.distance(points[0]) > 0.25 {
            return Err("field trace does not start at actual host position".into());
        }
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let field_scene = areas.zone(100)?.scene;
        let exit = *graph
            .edges()
            .iter()
            .find(|e| e.source() == scene && e.destination() == field_scene && !e.local_portal())
            .ok_or("West Ronfaure gate absent")?;
        let mut crossed = false;
        for waypoint in points.into_iter().skip(1) {
            let mut arrived = false;
            for _ in 0..600 {
                if host.pending_exit() == Some(exit) {
                    crossed = true;
                    break;
                }
                if host.pending_exit().is_some() || host.state().health.hp == 0 {
                    break;
                }
                let d = waypoint - host.state().player.position;
                if d.length() <= 0.12
                    && host.state().player.motion == world_core::falling::Motion::Grounded
                {
                    arrived = true;
                    break;
                }
                send(
                    &mut host,
                    Command::Input {
                        movement: Vec2::Y,
                        yaw: (-d.x).atan2(-d.z),
                    },
                )?;
                host.advance(1. / 60.)?;
            }
            if crossed {
                break;
            }
            if !arrived {
                return Err(format!(
                    "field gate waypoint {waypoint:?} blocked at {:?}",
                    host.state().player.position
                ));
            }
        }
        if !crossed {
            return Err("field gate produced no live crossing permit".into());
        }
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let destination = {
            let z = areas.zone(100)?;
            z.content.authority(&z.terrain, z.scene)?
        };
        host.cross_world(
            exit,
            destination,
            SaveStore::new(&root, field_scene),
            camera,
        )?;
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, field_scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, 100)?;
        if host.checkpoint() != saved {
            return Err("field crossing cold Continue mismatch".into());
        }
        lines.push("PASS ordinary return to West Ronfaure, exact cold Continue".into());
        let target = *host
            .state()
            .area_objective_def
            .as_ref()
            .ok_or("practice definition absent")?
            .targets()
            .first()
            .ok_or("practice target absent")?;
        if let Some(path) = std::env::var_os("FFXI_COP_LEVEL_THREE_TARGET_TRACE") {
            let points = super::fresh_route::trace_points(
                &std::fs::read(&path).map_err(|e| e.to_string())?,
            )?;
            super::fresh_route::follow_trace(&mut host, &points)?;
            lines.push(format!(
                "PASS actual host followed target approach intent={path:?}"
            ));
        }
        for number in 1..=16 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, field_scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 100)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 3 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during ordinary leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level3 not reached within16 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push("Source bytes unchanged; no free gear, level70 or Spire victory claimed.".into());
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_rabbit_loot_buys_starter_weapon() {
    let Some(output) = std::env::var_os("FFXI_COP_GEAR_OUTPUT") else {
        return;
    };
    let source = std::env::var_os("FFXI_COP_GEAR_PROFILE").expect("earned WAR3 profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE paid gear branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; prior earned history requires preserved re170/re176/re181b/re194/re196/re201/re205 proofs and hashes"),"Normal field merchant and owned inventory only. No granted materials, gil, equipment, position, levels or resources; authored prices and drops, not a retail merchant claim.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, entry) = areas.continued(&root, 100)?;
        let xp = host.state().career.progress(
            Job::Warrior,
            world_core::job_content::rules_for(host.state().career)?,
        )?;
        if (host.state().cop.completed(), xp.level, xp.total_xp) != (2, 3, 1295) {
            return Err("source is not the earned WAR3/CoP2 profile".into());
        }
        let hides = host.state().inventory.count(Item::RabbitHide);
        let swords = host.state().inventory.count(Item::BronzeSword);
        let equipped = host.state().inventory.equipped(Slot::Main);
        let gil = host.state().wallet.gil();
        lines.push(format!("cold source inventory: Rabbit Hide{hides}, Bronze Sword{swords}, main={equipped:?}, gil{gil}"));
        if hides < 2 {
            return Err("fewer than two owned Rabbit Hides; no materials or gil fabricated".into());
        }
        if swords > 0 {
            return Err("Bronze Sword already owned; no duplicate purchase assumed".into());
        }
        let actor = host
            .state()
            .area_objective_def
            .as_ref()
            .ok_or("field manual unavailable")?
            .giver();
        super::fresh_route::near(&mut host, actor, &graph)?;
        if !send(&mut host, Command::Interact)? || host.state().conversation.npc_id() != Some(actor)
        {
            return Err("ordinary supplier conversation refused".into());
        }
        if !send(&mut host, Command::OpenShop(actor))? {
            return Err(format!(
                "normal field merchant open refused: {:?}",
                host.state().shop_open_blocker(actor)
            ));
        }
        if !send(
            &mut host,
            Command::SellShop {
                actor,
                item: Item::RabbitHide,
                count: 2,
            },
        )? {
            return Err("normal sale of two owned hides refused".into());
        }
        let after_sale = host.state().wallet.gil();
        if host.state().inventory.count(Item::RabbitHide) != hides - 2
            || after_sale != gil.saturating_add(40)
        {
            return Err(format!("actual sale mismatch: gil{gil}->{after_sale}"));
        }
        if !send(
            &mut host,
            Command::BuyShop {
                actor,
                item: Item::BronzeSword,
                count: 1,
            },
        )? {
            return Err(format!(
                "normal Bronze Sword purchase refused with gil{after_sale}"
            ));
        }
        let after_buy = host.state().wallet.gil();
        if host.state().inventory.count(Item::BronzeSword) != 1
            || after_buy.checked_add(40) != Some(after_sale)
        {
            return Err("actual purchase/payment mismatch".into());
        }
        send(&mut host, Command::CloseShop)?;
        if !send(&mut host, Command::EquipWeapon(Some(Item::BronzeSword)))?
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
        {
            return Err("normal equipped Bronze Sword refused".into());
        }
        let saved = host.checkpoint();
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        host.save(&SaveStore::new(&root, scene), camera)?;
        drop(host);
        drop(entry);
        let (cold, _entry) = areas.continued(&root, 100)?;
        if cold.checkpoint() != saved {
            return Err("paid gear cold Continue mismatch".into());
        }
        lines.push(format!("PASS sold two earned hides, gil {gil}->{after_sale}; purchased Bronze Sword, gil {after_sale}->{after_buy}; equipped via host and exact cold Continue, WAR3 XP1295 CoP2"));
        Ok(())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push("Source bytes unchanged; no level70 or Spire victory claimed.".into());
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_sword_level_four_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_FOUR_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_LEVEL_FOUR_PROFILE").expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level4 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 100)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 3, 1295)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR3 paid-sword roster".into());
        }
        let target = *host
            .state()
            .area_objective_def
            .as_ref()
            .ok_or("practice definition absent")?
            .targets()
            .first()
            .ok_or("practice target absent")?;
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=40 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 100)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 4 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level4 not reached within40 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push("Source bytes unchanged; no level70 or Spire victory claimed.".into());
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_forest_hare_level_five_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_FIVE_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_LEVEL_FIVE_PROFILE").expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level5 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 100)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 4, 2255)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR4 paid-sword roster".into());
        }
        let target = 0x0106403d; // Authored level-5 Forest Hare in the same real area.
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=20 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 100)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 5 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level5 not reached within20 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push("Source bytes unchanged; no level70 or Spire victory claimed.".into());
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_forest_hare_level_six_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_SIX_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_LEVEL_SIX_PROFILE").expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level6 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211/re212 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 100)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 5, 3605)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR5 paid-sword roster".into());
        }
        let target = 0x0106403d; // Authored level-5 Forest Hare in the same real area.
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=20 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 100)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 6 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level6 not reached within20 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push("Source bytes unchanged; no level70 or Spire victory claimed.".into());
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_bomb_camp_source_diagnostic() {
    let Some(output) = std::env::var_os("FFXI_COP_BOMB_OUTPUT") else {
        return;
    };
    let source = std::env::var_os("FFXI_COP_BOMB_PROFILE").expect("earned WAR6 profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let graph = Arc::new(world_host::connections::Graph::read(Path::new(&connections)).unwrap());
    let mut areas = Areas {
        choices: crate::area_catalog::read(Path::new(&catalog)).unwrap(),
        by_zone: HashMap::new(),
        graph,
        outfit: false,
    };
    let mut lines=vec![format!("source={source:?}; earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211/re212/re215 proofs and hashes"),"Normal host movement/combat/rest and disk saves only; no setup or grants. Bomb values and self-destruct omission are authored policy, not retail fidelity.".into()];
    let run = (|| -> Result<(), String> {
        let (mut host, mut entry) = areas.continued(&root, 100)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                world_core::jobs::Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let xp = progress(&host)?;
        if (host.state().cop.completed(), xp.level, xp.total_xp) != (2, 6, 5109) {
            return Err("source is not the earned WAR6 profile".into());
        }
        lines.push(format!(
            "Cold Continue CoP2 WAR6 XP5109 position={:?}, HP{}, companions={}",
            host.state().player.position,
            host.state().health.hp,
            host.state().career.party().members().count()
        ));
        let trace = std::env::var_os("FFXI_COP_BOMB_GATE_TRACE")
            .ok_or("East gate movement intent not supplied")?;
        let points =
            super::fresh_route::trace_points(&std::fs::read(&trace).map_err(|e| e.to_string())?)?;
        if host.state().player.position.distance(points[0]) > 0.25 {
            return Err("gate trace differs from actual cold pose; no snapping".into());
        }
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let next = areas.zone(101)?.scene;
        let exit = *areas
            .graph
            .edges()
            .iter()
            .find(|e| e.source() == scene && e.destination() == next && !e.local_portal())
            .ok_or("East Ronfaure crossing absent")?;
        let mut crossed = false;
        for waypoint in points.into_iter().skip(1) {
            let mut arrived = false;
            for _ in 0..600 {
                if host.pending_exit() == Some(exit) {
                    crossed = true;
                    break;
                }
                if host.pending_exit().is_some() || host.state().health.hp == 0 {
                    break;
                }
                let d = waypoint - host.state().player.position;
                if d.length() <= 0.12
                    && host.state().player.motion == world_core::falling::Motion::Grounded
                {
                    arrived = true;
                    break;
                }
                send(
                    &mut host,
                    Command::Input {
                        movement: Vec2::Y,
                        yaw: (-d.x).atan2(-d.z),
                    },
                )?;
                host.advance(1. / 60.)?;
            }
            if crossed {
                break;
            }
            if !arrived {
                return Err(format!(
                    "East gate waypoint {waypoint:?} blocked at {:?}, HP{}",
                    host.state().player.position,
                    host.state().health.hp
                ));
            }
        }
        if !crossed {
            return Err("no live East Ronfaure permit".into());
        }
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        let destination = {
            let z = areas.zone(101)?;
            z.content.authority(&z.terrain, z.scene)?
        };
        host.cross_world(exit, destination, SaveStore::new(&root, next), camera)?;
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, next), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, 101)?;
        if host.checkpoint() != saved {
            return Err("East crossing cold Continue mismatch".into());
        }
        lines.push("PASS ordinary East Ronfaure crossing, exact cold Continue".into());
        let trace = std::env::var_os("FFXI_COP_BOMB_APPROACH_TRACE")
            .ok_or("Bomb approach intent not supplied")?;
        let points =
            super::fresh_route::trace_points(&std::fs::read(&trace).map_err(|e| e.to_string())?)?;
        super::fresh_route::follow_trace(&mut host, &points)?;
        let target = 0x010650bd;
        super::fresh_route::near(&mut host, target, &areas.graph)?;
        if !send(&mut host, Command::SelectTarget(Some(target)))? {
            return Err("normal Bomb selection refused".into());
        }
        if let Some(reason) = host.state().engage_blocker() {
            return Err(format!("normal Bomb engagement blocked: {reason}"));
        }
        let outcome = fight(&mut host, target, 240., |_| false)?;
        if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
            return Err(format!(
                "normal Bomb fight did not win; HP{}",
                host.state().health.hp
            ));
        }
        let earned = progress(&host)?;
        let hp = host.state().health.hp;
        super::fresh_route::rest_and_respawn(&mut host, target)?;
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, next), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, 101)?;
        if host.checkpoint() != saved {
            return Err("Bomb win cold Continue mismatch".into());
        }
        let before = progress(&host)?.total_xp;
        for _ in 0..60 {
            host.advance(1. / 60.)?;
        }
        if progress(&host)?.total_xp != before {
            return Err("Bomb reward repeated".into());
        }
        if host.state().cop.completed() != 2 {
            return Err("CoP changed during fight".into());
        }
        lines.push(format!("PASS actual level8 Bomb win via normal host combat: HP{hp}, WAR{} XP{}, seconds{:.1}, normal recovery, exact cold Continue/no repeated XP; CoP2",earned.level,earned.total_xp,outcome.seconds));
        drop(entry);
        Ok(())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged; no WAR70, native Bomb self-destruct or Spire victory claim."
            .into(),
    );
    std::fs::write(output.join("report.txt"), lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_bomb_level_seven_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_SEVEN_OUTPUT") else {
        return;
    };
    let source = std::env::var_os("FFXI_COP_LEVEL_SEVEN_PROFILE")
        .expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level7 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211/re212/re215/re218 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 101)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 6, 5494)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR6 paid-sword roster".into());
        }
        let target = 0x010650bd; // Authored level-8 Bomb in the same real area.
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=12 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 101)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 7 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level7 not reached within12 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged; no native Bomb self-destruct, level70 or Spire victory claimed."
            .into(),
    );
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_bomb_level_eight_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_EIGHT_OUTPUT") else {
        return;
    };
    let source = std::env::var_os("FFXI_COP_LEVEL_EIGHT_PROFILE")
        .expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level8 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211/re212/re215/re218/re222 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 101)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 7, 7034)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR7 paid-sword roster".into());
        }
        let target = 0x010650bd; // Authored level-8 Bomb in the same real area.
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=12 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 101)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 8 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level8 not reached within12 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged; no native Bomb self-destruct, level70 or Spire victory claimed."
            .into(),
    );
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_bomb_level_nine_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_NINE_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_LEVEL_NINE_PROFILE").expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level9 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211/re212/re215/re218/re222/re223 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 101)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 8, 9014)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR8 paid-sword roster".into());
        }
        let target = 0x010650bd; // Authored level-8 Bomb in the same real area.
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=12 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 101)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 9 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level9 not reached within12 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged; no native Bomb self-destruct, level70 or Spire victory claimed."
            .into(),
    );
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_bomb_level_ten_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_TEN_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_LEVEL_TEN_PROFILE").expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level10 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211/re212/re215/re218/re222/re223/re226 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 101)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 9, 11214)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR9 paid-sword roster".into());
        }
        let target = 0x010650bd; // Authored level-8 Bomb in the same real area.
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=20 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 101)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 10 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level10 not reached within20 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged; no native Bomb self-destruct, level70 or Spire victory claimed."
            .into(),
    );
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_bomb_level_eleven_normally() {
    let Some(output) = std::env::var_os("FFXI_COP_LEVEL_ELEVEN_OUTPUT") else {
        return;
    };
    let source = std::env::var_os("FFXI_COP_LEVEL_ELEVEN_PROFILE")
        .expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned level11 branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; earlier earned history requires preserved re170/re176/re181b/re194/re196/re201/re205/re209/re211/re212/re215/re218/re222/re223/re226/re229 proofs and hashes"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 101)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, 10, 13518)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected earned WAR10 paid-sword roster".into());
        }
        let target = 0x01065143; // Authored level-10 Bomb in the same real area.
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=16 {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 101)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= 11 {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err("level11 not reached within16 actual wins".into())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged; no native Bomb self-destruct, level70 or Spire victory claimed."
            .into(),
    );
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_bounded_earned_bomb_combat_driver() {
    let Some(output) = std::env::var_os("FFXI_COP_TRAIN_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_TRAIN_PROFILE").expect("earned paid-gear profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let expected_level: u8 = std::env::var("FFXI_COP_TRAIN_EXPECT_LEVEL")
        .expect("expected level")
        .parse()
        .expect("valid expected level");
    let expected_xp: u32 = std::env::var("FFXI_COP_TRAIN_EXPECT_XP")
        .expect("expected XP")
        .parse()
        .expect("valid expected XP");
    let goal: u8 = std::env::var("FFXI_COP_TRAIN_GOAL_LEVEL")
        .expect("goal level")
        .parse()
        .expect("valid goal level");
    let limit: u8 = std::env::var("FFXI_COP_TRAIN_MAX_WINS")
        .expect("fight bound")
        .parse()
        .expect("valid fight bound");
    let target = match std::env::var("FFXI_COP_TRAIN_TARGET").as_deref() {
        Ok("bomb8") => 0x010650bd,
        Ok("bomb9") => 0x010650f4,
        Ok("bomb10") => 0x01065143,
        _ => panic!("target must be registered bomb8, bomb9 or bomb10"),
    };
    assert!(
        (1..=49).contains(&expected_level)
            && goal == expected_level + 1
            && (1..=50).contains(&limit),
        "bounded one-level target and at most50 wins required"
    );
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE bounded earned combat branch\n").unwrap();
    let mut lines=vec![format!("source={source:?}; source history must be joined to prior archived reports/hashes; expected WAR{expected_level} XP{expected_xp}, goal WAR{goal}, target {target:08x}, bound {limit}"),"Ordinary paid sword, host combat, rest, respawn and disk saves only; no levels, gear, XP, resources or combat outcomes injected.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{inventory::Item, jobs::Job, loadout::Slot, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let (mut host, mut entry) = areas.continued(&root, 101)?;
        let progress = |host: &Host| {
            host.state().career.progress(
                Job::Warrior,
                world_core::job_content::rules_for(host.state().career)?,
            )
        };
        let initial = progress(&host)?;
        if (
            host.state().cop.completed(),
            initial.level,
            initial.total_xp,
        ) != (2, expected_level, expected_xp)
            || host.state().inventory.equipped(Slot::Main) != Some(Item::BronzeSword)
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source is not the expected CoP2 paid-sword roster/level/XP".into());
        }
        let scene = host
            .state()
            .area
            .as_ref()
            .ok_or("area absent")?
            .binding()
            .scene;
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        for number in 1..=limit {
            super::fresh_route::near(&mut host, target, &graph)?;
            if !send(&mut host, Command::SelectTarget(Some(target)))? {
                return Err(format!("target {target:08x} refused"));
            }
            if let Some(reason) = host.state().engage_blocker() {
                return Err(format!("ordinary engagement blocked: {reason}"));
            }
            let outcome = fight(&mut host, target, 240., |_| false)?;
            if !outcome.won || outcome.lost || !outcome.defeated.contains(&target) {
                return Err(format!(
                    "fight{number} not won, HP{}",
                    host.state().health.hp
                ));
            }
            let earned = progress(&host)?;
            lines.push(format!(
                "PASS ordinary sword fight{number}: WAR{} XP{} gil{} HP{}",
                earned.level,
                earned.total_xp,
                host.state().wallet.gil(),
                host.state().health.hp
            ));
            super::fresh_route::rest_and_respawn(&mut host, target)?;
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, 101)?;
            if host.checkpoint() != saved {
                return Err(format!("fight{number} cold Continue mismatch"));
            }
            let before = progress(&host)?.total_xp;
            for _ in 0..60 {
                host.advance(1. / 60.)?;
            }
            if progress(&host)?.total_xp != before {
                return Err("reward repeated after Continue".into());
            }
            if earned.level >= goal {
                if host.state().cop.completed() != 2 {
                    return Err("CoP changed during leveling".into());
                }
                lines.push(format!("PASS earned WAR{} XP{} with paid sword and party, normal recovery and exact Continues; no repeated XP",earned.level,earned.total_xp));
                drop(entry);
                return Ok(());
            }
        }
        Err(format!(
            "goal WAR{goal} not reached within{limit} actual wins"
        ))
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push(
        "Source bytes unchanged; no native Bomb self-destruct, level70 or Spire victory claimed."
            .into(),
    );
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}

#[test]
fn cop_earned_holla_attempt_source_diagnostic() {
    let Some(output) = std::env::var_os("FFXI_COP_ATTEMPT_OUTPUT") else {
        return;
    };
    let source =
        std::env::var_os("FFXI_COP_ATTEMPT_PROFILE").expect("earned WAR12 source required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let graph = Arc::new(world_host::connections::Graph::read(Path::new(&connections)).unwrap());
    let mut areas = Areas {
        choices: crate::area_catalog::read(Path::new(&catalog)).unwrap(),
        by_zone: HashMap::new(),
        graph,
        outfit: false,
    };
    let (host, _entry) = areas.continued(&root, 101).unwrap();
    let xp = host
        .state()
        .career
        .progress(
            world_core::jobs::Job::Warrior,
            world_core::job_content::rules_for(host.state().career).unwrap(),
        )
        .unwrap();
    assert_eq!(
        (host.state().cop.completed(), xp.level, xp.total_xp),
        (2, 12, 18842)
    );
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    std::fs::write(output.join("report.txt"),format!("source={source:?}; prior earned history requires preserved re170..re237 chain and hashes\nCold Continue CoP2 WAR12 XP18842 position={:?}, HP{}, active companions={}; no setup or grants.\nSTOP Holla route and encounter not yet attempted. Source unchanged.\n",host.state().player.position,host.state().health.hp,host.state().career.party().members().count())).unwrap();
}

#[test]
fn cop_earned_war12_holla_bounded_fight() {
    let Some(output) = std::env::var_os("FFXI_COP_WAR12_FIGHT_OUTPUT") else {
        return;
    };
    let source = std::env::var_os("FFXI_COP_WAR12_FIGHT_PROFILE")
        .expect("earned admitted WAR12 profile required");
    let catalog = std::env::var_os("FFXI_COP_FRESH_CATALOG").expect("catalog required");
    let connections = std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").expect("connections required");
    let output = Path::new(&output);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(repo));
    std::fs::create_dir(output).expect("exclusive output required");
    let source = Path::new(&source);
    let root = output.join("profile-copy");
    let originals = super::saved_battlefield::copy_profile(source, &root).unwrap();
    let report = output.join("report.txt");
    std::fs::write(&report, "INCOMPLETE earned Holla fight\n").unwrap();
    let mut lines=vec![format!("source={source:?}; history must be joined to preserved re170..re244 reports/hashes"),"Ordinary bounded host movement and combat from the admitted saved character. No position, resources, equipment, levels, defeats or results injected. Holla stats/placements are authored; headless, no retail event/combat/native camera claim.".into()];
    let run = (|| -> Result<(), String> {
        use world_core::{jobs::Job, party::Member};
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &connections,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(&catalog))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let spire = world_core::promathia_zones::SPIRE_OF_HOLLA;
        let (mut host, mut entry) = areas.continued(&root, spire.area)?;
        let xp = host.state().career.progress(
            Job::Warrior,
            world_core::job_content::rules_for(host.state().career)?,
        )?;
        if (
            host.state().cop.completed(),
            xp.level,
            xp.total_xp,
            host.state().cop_battlefields.active_index(),
        ) != (2, 12, 18842, Some(0))
            || host.state().career.party().members().count() != 5
            || !host
                .state()
                .career
                .party()
                .is_active(Member::SanDoriaHealer)
        {
            return Err("source does not match admitted earned WAR12 Holla party".into());
        }
        let target = world_core::promathia_zones::HOLLA_SPIRE_FOES[0].id;
        if !host.state().npc_visible(target) {
            return Err("admitted Wreaker not visible".into());
        }
        let arrival = host.checkpoint();
        let camera = world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        };
        host.save(&SaveStore::new(&root, spire.scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, spire.area)?;
        if host.checkpoint() != arrival {
            return Err("pre-fight cold Continue mismatch".into());
        }
        if let Some(path) = std::env::var_os("FFXI_COP_WAR12_OUTER_TRACE") {
            let points = super::fresh_route::trace_points(
                &std::fs::read(&path).map_err(|e| e.to_string())?,
            )?;
            super::fresh_route::follow_trace(&mut host, &points)?;
            let distance = host
                .state()
                .npcs
                .iter()
                .find(|n| n.id == target)
                .ok_or("Wreaker absent after outer approach")?
                .position
                .distance(host.state().player.position);
            let select_blocker = host.state().target_selection_blocker(Some(target));
            let selected = send(&mut host, Command::SelectTarget(Some(target)))?;
            let melee = host.state().engage_blocker();
            let ranged = host.state().fire_ranged_blocker();
            lines.push(format!("OBSERVED actual outer-ring approach intent={path:?}, position={:?}, distance={distance:.3}, selected={selected}, selection_blocker={select_blocker:?}, melee_blocker={melee:?}, ranged_blocker={ranged:?}. This diagnostic endpoint is not a completed Wreaker route.",host.state().player.position));
            let saved = host.checkpoint();
            host.save(&SaveStore::new(&root, spire.scene), camera)?;
            drop(host);
            drop(entry);
            (host, entry) = areas.continued(&root, spire.area)?;
            if host.checkpoint() != saved {
                return Err("outer-ring diagnostic cold Continue mismatch".into());
            }
            lines.push("PASS exact outer-ring disk Continue; STOP before combat, no encounter result claimed".into());
            drop(entry);
            return Ok(());
        }
        super::fresh_route::near(&mut host, target, &graph)?;
        if !send(&mut host, Command::SelectTarget(Some(target)))? {
            return Err("normal Wreaker selection refused".into());
        }
        if let Some(reason) = host.state().engage_blocker() {
            return Err(format!("normal Wreaker engagement blocked: {reason}"));
        }
        let outcome = fight(&mut host, target, 120., |_| false)?;
        std::fs::write(output.join("fight.log"), outcome.transcript.join("\n"))
            .map_err(|e| e.to_string())?;
        let observed_win = outcome.won && outcome.defeated.contains(&target);
        lines.push(format!("OBSERVED actual Wreaker fight: win={observed_win}, loss={}, seconds={:.1}, HP{}, target_hits={} damage={}, enemy_hits={} damage={}, remaining CoP={}, active battlefield={:?}",outcome.lost,outcome.seconds,host.state().health.hp,outcome.hits.0,outcome.hits.1,outcome.taken.0,outcome.taken.1,host.state().cop.completed(),host.state().cop_battlefields.active_index()));
        if !observed_win && !outcome.lost {
            return Err("fight ended without authoritative win/loss; no outcome inferred".into());
        }
        let saved = host.checkpoint();
        host.save(&SaveStore::new(&root, spire.scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, spire.area)?;
        if host.checkpoint() != saved {
            return Err("observed post-fight cold Continue mismatch".into());
        }
        lines.push(
            "PASS exact observed post-fight disk Continue; no retry, later Spire or retail claim"
                .into(),
        );
        drop(entry);
        Ok(())
    })();
    if let Err(reason) = run {
        lines.push(format!("STOP {reason}; no setup fallback"));
    }
    for (name, bytes) in &originals {
        assert_eq!(
            &std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    lines.push("Source bytes unchanged; only reported actual outcomes are claimed.".into());
    std::fs::write(report, lines.join("\n") + "\n").unwrap();
}
