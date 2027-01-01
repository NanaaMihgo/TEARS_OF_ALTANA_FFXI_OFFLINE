//! Read-only cached-terrain search with explicit authored or Original-player motor.
//! Historical authored actor rules remain default; --original-player selects
//! live player rules and fixed60 stepping. Neither mode changes a live host.
//! --probe-sloped-landings, before either mode, overrides only this diagnostic
//! collision world. Its marked traces are not current production-route proof.
//! A found route is replayed continuously. A failed bounded lattice search is
//! not proof of no route, intended voids, or complete retail collision semantics.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    io::Read,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use world_core::{
    authority::Authority,
    collision::{BodyObstacle, CollisionWorld, Player, Rules},
    falling::Motion,
};
const MAX_NODES: usize = 200_000;
// Match the ordinary authority's fixed walking tick. A 100ms shortcut can
// choose another floor across narrow edges that the live host cannot traverse.
const WALK_DT: f32 = 1. / 60.;
const MAX_EDGE_TICKS: usize = 256;
#[derive(Clone, Copy)]
enum Motor {
    Authored,
    Original,
}
impl Motor {
    fn original(self) -> bool {
        matches!(self, Self::Original)
    }
    fn stop(self) -> f32 {
        if self.original() {
            0.12
        } else {
            0.005
        }
    }
    fn replay_error(self) -> f32 {
        if self.original() {
            0.15
        } else {
            0.02
        }
    }
    fn tick(
        self,
        player: &mut Player,
        world: &CollisionWorld,
        input: Vec2,
        yaw: f32,
        dt: f32,
        bodies: &[BodyObstacle],
    ) {
        if self.original() {
            player.tick_with_rules(world, input, (yaw, 1.), dt, bodies, Rules::ORIGINAL)
        } else {
            player.tick_with_obstacles(world, input, yaw, dt, bodies)
        }
    }
}
#[derive(Clone, Copy)]
struct Node {
    position: Vec3,
    grid: (i32, i32),
    parent: Option<usize>,
    cost: u32,
}
/// No pose injection during an edge: each step uses the production motor and
/// grounded/falling collision. Unsupported/recovered/blocked edges reject.
fn walk(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    mut player: Player,
    target: Vec2,
    motor: Motor,
) -> Option<Player> {
    for _ in 0..MAX_EDGE_TICKS {
        let delta = target - player.position.xz();
        if delta.length() < motor.stop() && player.motion == Motion::Grounded {
            return Some(player);
        }
        let (input, yaw, dt) = if delta.length() < motor.stop() {
            (Vec2::ZERO, 0., WALK_DT)
        } else {
            (
                Vec2::Y,
                (-delta.x).atan2(-delta.y),
                if motor.original() {
                    WALK_DT
                } else {
                    WALK_DT.min(delta.length() / 4.)
                },
            )
        };
        let before = player.position;
        motor.tick(&mut player, world, input, yaw, dt, bodies);
        if player.motion == Motion::Recovering || !player.position.is_finite() {
            return None;
        }
        if player.motion == Motion::Grounded
            && player.position.distance_squared(before) < 1e-10
            && input != Vec2::ZERO
        {
            return None;
        }
    }
    None
}
/// The live waypoint follower can stop within 12cm of a candidate point.
/// Reject edges that require one exact starting line through a narrow seam.
/// These eight samples are a conservative search hint, not a motor relaxation
/// or a proof of every pose in the surrounding disk.
fn route_edge(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    position: Vec3,
    target: Vec2,
    motor: Motor,
) -> Option<Player> {
    let trace = std::env::var_os("FFXI_WALK_TRACE_EDGE").is_some();
    let result = walk(world, bodies, Player::new(position), target, motor);
    if result.is_none() && trace {
        eprintln!("edge direct walk failed from {position:?} to {target:?}");
    }
    let result = result?;
    for direction in [
        Vec2::X,
        Vec2::NEG_X,
        Vec2::Y,
        Vec2::NEG_Y,
        Vec2::new(1., 1.),
        Vec2::new(1., -1.),
        Vec2::new(-1., 1.),
        Vec2::new(-1., -1.),
    ] {
        let xz = position.xz() + direction.normalize() * 0.12;
        let ground = world.ground(xz, position.y + 0.2);
        if ground.is_none() && trace {
            eprintln!("edge variant lacks ground at {xz:?}");
        }
        let ground = ground?;
        let from = Vec3::new(xz.x, ground.height, xz.y);
        if (ground.height - position.y).abs() > 0.6
            || !world.can_stand(from, 0.3)
            || bodies.iter().any(|body| body.blocks(from))
        {
            if trace {
                eprintln!(
                    "edge variant invalid at {from:?}: rise={}, stand={}, body={}",
                    (ground.height - position.y).abs(),
                    world.can_stand(from, 0.3),
                    bodies.iter().any(|body| body.blocks(from))
                );
            }
            return None;
        }
        let variant = walk(world, bodies, Player::new(from), target, motor);
        if variant.is_none() && trace {
            eprintln!("edge variant walk failed from {from:?} to {target:?}");
        }
        let variant = variant?;
        if variant.position.distance(result.position) > motor.replay_error() {
            return None;
        }
    }
    Some(result)
}
fn key(grid: (i32, i32), position: Vec3) -> (i32, i32, i32) {
    (grid.0, grid.1, (position.y * 2.).round() as i32)
}
fn distance(position: Vec3, target: Vec3) -> u32 {
    (position.xz().distance(target.xz()) * 100.).round() as u32
}
/// Diagnostic origins must already be standing poses. Never snap an arbitrary
/// coordinate to another floor or change a playable authority's normal spawn.
fn validate_origin(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    position: Vec3,
) -> Result<Vec3, String> {
    if !position.is_finite() || position.abs().max_element() > 1_000_000. {
        return Err("Diagnostic origin must be finite and bounded".into());
    }
    if !world
        .ground(position.xz(), position.y + 0.02)
        .is_some_and(|hit| (hit.height - position.y).abs() < 0.02)
        || !world.can_stand(position, 0.3)
        || bodies.iter().any(|body| body.blocks(position))
    {
        return Err("Diagnostic origin must be a supported, unoccupied standing pose".into());
    }
    Ok(position)
}
fn search(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    start: Vec3,
    target: Vec3,
    step: f32,
    limit: usize,
    motor: Motor,
) -> (Vec<Node>, Option<usize>, usize, bool) {
    let began = Instant::now();
    let mut nodes = vec![Node {
        position: start,
        grid: (0, 0),
        parent: None,
        cost: 0,
    }];
    let mut known = HashMap::from([(key((0, 0), start), (0u32, 0usize))]);
    let mut open = BinaryHeap::from([(Reverse(distance(start, target)), 0usize)]);
    let mut visited: usize = 0;
    let probe_neighbors = std::env::var_os("FFXI_WALK_PROBE_NEIGHBORS").is_some();
    while let Some((_, index)) = open.pop() {
        let current = nodes[index];
        if known
            .get(&key(current.grid, current.position))
            .is_none_or(|(cost, _)| *cost != current.cost)
        {
            continue;
        }
        if probe_neighbors && visited == 0 {
            for (dx, dz) in [
                (-1, -1),
                (-1, 0),
                (-1, 1),
                (0, -1),
                (0, 1),
                (1, -1),
                (1, 0),
                (1, 1),
            ] {
                let xz = current.position.xz() + Vec2::new(dx as f32, dz as f32) * step;
                let support = world.ground(xz, current.position.y + step * 6. + 1.);
                let moved = route_edge(world, bodies, current.position, xz, motor);
                eprintln!(
                    "neighbor delta=({dx},{dz}) support={support:?} motor={:?}",
                    moved.map(|player| (player.position, player.motion))
                );
            }
        }
        visited += 1;
        if visited.is_multiple_of(2000) {
            eprintln!(
                "search visited={visited} nodes={} frontier={} elapsed={:.1}s expanded_goal_distance={:.1}m",
                nodes.len(),
                open.len(),
                began.elapsed().as_secs_f32(),
                current.position.distance(target)
            );
        }
        if current.position.xz().distance(target.xz()) <= step * 1.5
            && (current.position.y - target.y).abs() < 1.
        {
            if let Some(player) = route_edge(world, bodies, current.position, target.xz(), motor) {
                if (player.position.y - target.y).abs() < 1. {
                    if nodes.len() >= limit {
                        return (nodes, None, visited, true);
                    }
                    nodes.push(Node {
                        position: player.position,
                        grid: current.grid,
                        parent: Some(index),
                        cost: current.cost,
                    });
                    let end = nodes.len() - 1;
                    return (nodes, Some(end), visited, false);
                }
            }
        }
        if nodes.len() >= limit || began.elapsed() > Duration::from_secs(180) {
            return (nodes, None, visited, true);
        }
        for (dx, dz) in [
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ] {
            let grid = (current.grid.0 + dx, current.grid.1 + dz);
            let xz = start.xz() + Vec2::new(grid.0 as f32, grid.1 as f32) * step;
            // Cheap support prefilter; the actual motor chooses the reachable
            // floor, and only its returned pose supplies the visited key.
            let cost = current.cost
                + ((if dx != 0 && dz != 0 {
                    std::f32::consts::SQRT_2
                } else {
                    1.
                }) * step
                    * 100.)
                    .round() as u32;
            let ceiling = current.position.y + step * 6. + 1.;
            let Some(_) = world.ground(xz, ceiling) else {
                continue;
            };
            let Some(player) = route_edge(world, bodies, current.position, xz, motor) else {
                continue;
            };
            let k = key(grid, player.position);
            if known.get(&k).is_some_and(|(previous, _)| *previous <= cost) {
                continue;
            }
            if nodes.len() >= limit {
                return (nodes, None, visited, true);
            }
            let next = nodes.len();
            nodes.push(Node {
                position: player.position,
                grid,
                parent: Some(index),
                cost,
            });
            known.insert(k, (cost, next));
            open.push((Reverse(cost + distance(player.position, target)), next));
        }
    }
    (nodes, None, visited, false)
}
fn probe_collision(bundle: &ExplorationBundle, sloped: bool) -> CollisionWorld {
    let triangles = bundle
        .terrain
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position));
    if sloped {
        CollisionWorld::new_sloped_landings(triangles)
    } else {
        CollisionWorld::new(triangles)
    }
}
fn note_probe(sloped: bool) {
    if sloped {
        println!("diagnostic_collision_override=sloped_landing_rule2; no production scene admission or host route proof; never use this trace as current production collision evidence");
    }
}
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let sloped = args.first().is_some_and(|a| a == "--probe-sloped-landings");
    if sloped {
        args.remove(0);
    }
    if args.first().is_some_and(|a| a == "--replay-original") {
        return replay_main(&args[1..], sloped);
    }
    let motor = if args.first().is_some_and(|a| a == "--original-player") {
        args.remove(0);
        Motor::Original
    } else {
        Motor::Authored
    };
    let (args, origin) = if (10..=11).contains(&args.len()) && args[args.len() - 4] == "--from" {
        let at = args.len() - 4;
        let xyz = args[at + 1..]
            .iter()
            .map(|s| s.parse::<f32>().map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        (&args[..at], Some(Vec3::new(xyz[0], xyz[1], xyz[2])))
    } else {
        (args.as_slice(), None)
    };
    if !(6..=7).contains(&args.len()) {
        return Err("walk_route [--original-player] <bundle> <population> <end-x> <end-y> <end-z> <grid-step:0.5..8> [max-nodes:1..200000] [--from <x> <y> <z>]".into());
    }
    let n = |i: usize| args[i].parse::<f32>().map_err(|e| e.to_string());
    let target = Vec3::new(n(2)?, n(3)?, n(4)?);
    let step = n(5)?;
    let limit = args
        .get(6)
        .map(|s| s.parse::<usize>().map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or(MAX_NODES);
    if !target.is_finite()
        || target.abs().max_element() > 1_000_000.
        || !step.is_finite()
        || !(0.5..=8.).contains(&step)
        || !(1..=MAX_NODES).contains(&limit)
    {
        return Err("Invalid bounded route coordinates/step/search size".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let population = Arc::new(area::read(Path::new(&args[1]))?);
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let world = probe_collision(&bundle, sloped);
    let authority = Authority::new_area(world, center.xz(), bundle.zone, population)?;
    let state = authority.state();
    let normal_spawn = state.player.position;
    let bodies = state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .map(|n| BodyObstacle {
            feet: n.home,
            radius: n.radius,
            height: n.height,
        })
        .collect::<Vec<_>>();
    let start = match origin {
        Some(position) => validate_origin(&state.collision, &bodies, position)?,
        None => normal_spawn,
    };
    let origin_kind = if origin.is_some() {
        "diagnostic"
    } else {
        "normal_spawn"
    };
    note_probe(sloped);
    println!("scene={:016x} population={:016x} start={start:?} origin={origin_kind} normal_spawn={normal_spawn:?} target={target:?} grid_step={step} node_limit={limit}; source_reads=false; production walking/gravity, initial static NPC bodies; no playable spawn/save changes",bundle.zone,state.area.as_ref().unwrap().identity());
    println!("motor={} fixed_dt={} stop_radius={} replay_pose_error={}; original-player uses live5m/s/gravity/glue/analog without fractional final ticks; authored default remains historical4m/s",if motor.original(){"original_player_fixed60"}else{"authored_probe"},WALK_DT,motor.stop(),motor.replay_error());
    let (nodes, end, visited, limited) =
        search(&state.collision, &bodies, start, target, step, limit, motor);
    let closest = nodes
        .iter()
        .enumerate()
        .min_by(|a, b| {
            a.1.position
                .distance_squared(target)
                .total_cmp(&b.1.position.distance_squared(target))
        })
        .unwrap();
    println!("result={} visited={visited} nodes={} limited={limited} closest={:?} distance_to_target={:.3}",if end.is_some(){"candidate"}else{"not_found"},nodes.len(),closest.1.position,closest.1.position.distance(target));
    if end.is_none() {
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for node in &nodes {
            lo = lo.min(node.position);
            hi = hi.max(node.position);
        }
        println!("reachable_bounds={lo:?}..{hi:?}; diagnostic search component only");
        let mut nearest = nodes.iter().enumerate().collect::<Vec<_>>();
        nearest.sort_by(|a, b| {
            a.1.position
                .distance_squared(target)
                .total_cmp(&b.1.position.distance_squared(target))
        });
        for (rank, (index, node)) in nearest.into_iter().take(12).enumerate() {
            println!(
                "near_target rank={rank} node={index} point={:?} distance={:.3}",
                node.position,
                node.position.distance(target)
            );
        }
    }
    {
        let mut index = end.unwrap_or(closest.0);
        let mut path = Vec::new();
        loop {
            path.push(nodes[index].position);
            match nodes[index].parent {
                Some(p) => index = p,
                None => break,
            }
        }
        path.reverse();
        let reverse = std::env::var_os("FFXI_WALK_REVERSE").is_some();
        if reverse {
            path.reverse();
        }
        let replay_start = *path.first().ok_or("Empty replay route")?;
        let mut player = Player::new(replay_start);
        for point in path.iter().skip(1) {
            player = walk(&state.collision, &bodies, player, point.xz(), motor)
                .ok_or("Continuous route replay failed")?;
            if player.position.distance(*point) > motor.replay_error() {
                return Err("Continuous route replay changed floor/pose".into());
            }
        }
        let kind = if reverse && end.is_some() {
            "reverse_continuous_replay"
        } else if end.is_some() {
            "continuous_replay"
        } else {
            "continuous_prefix_replay"
        };
        println!("{kind}=PASS waypoints={} walked={:.3}m final={:?}; complete_route={}; NPC lifecycle/combat/host/native rendering remain separate checks",path.len(),player.distance_walked,player.position,end.is_some());
        println!("x,y,z");
        for p in path {
            println!("{:.9},{:.9},{:.9}", p.x, p.y, p.z);
        }
    }
    Ok(())
}

/// Explicit diagnostic input, not a saved player or inherited search proof.
/// Each waypoint is checked by continuous Original-player movement; only the
/// first standing pose is selected. Intermediate poses are never assigned.
const WAYPOINT_MAGIC: &str = "FFXI_WALK_WAYPOINTS_V1";
const MAX_WAYPOINT_BYTES: usize = 16 * 1024 * 1024;
fn decode_waypoints(bytes: &[u8], scene: u64, population: u64) -> Result<Vec<Vec3>, String> {
    if bytes.len() > MAX_WAYPOINT_BYTES {
        return Err("Diagnostic waypoints exceed16MiB".into());
    }
    let mut lines = std::str::from_utf8(bytes)
        .map_err(|_| "Diagnostic waypoints must be UTF-8")?
        .lines();
    if lines.next() != Some(WAYPOINT_MAGIC) {
        return Err("Expected explicitly framed diagnostic waypoints, not a search log".into());
    }
    let identities = lines.next().ok_or("Missing waypoint scene/population")?;
    let expected = format!("{scene:016x}\t{population:016x}");
    if identities != expected {
        return Err("Diagnostic waypoints belong to another scene/population".into());
    }
    if lines.next() != Some("x,y,z") {
        return Err("Missing waypoint coordinate header".into());
    }
    let mut points = Vec::new();
    for (index, line) in lines.enumerate() {
        if points.len() == MAX_NODES {
            return Err("Too many diagnostic waypoints".into());
        }
        let fields = line.split(',').collect::<Vec<_>>();
        if fields.len() != 3 {
            return Err(format!(
                "Waypoint {index} requires exactly three coordinates"
            ));
        }
        let mut xyz = [0.; 3];
        for (target, field) in xyz.iter_mut().zip(fields) {
            *target = field
                .parse::<f32>()
                .map_err(|_| format!("Invalid coordinate at waypoint {index}"))?;
        }
        let point = Vec3::from_array(xyz);
        if !point.is_finite() || point.abs().max_element() > 1_000_000. {
            return Err(format!("Unbounded coordinate at waypoint {index}"));
        }
        points.push(point);
    }
    if points.len() < 2 {
        return Err("Diagnostic replay needs at least two waypoints".into());
    }
    Ok(points)
}
fn replay_waypoints(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    points: &[Vec3],
) -> Result<(Player, Vec<Vec3>), String> {
    let first = *points.first().ok_or("Empty diagnostic replay")?;
    validate_origin(world, bodies, first)?;
    let mut player = Player::new(first);
    let mut actual = vec![first];
    for (index, point) in points.iter().enumerate().skip(1) {
        let before = player.position;
        player = walk(world, bodies, player, point.xz(), Motor::Original).ok_or_else(|| {
            format!("Continuous Original replay blocked at waypoint {index}: from {before:?} toward {point:?}; no intermediate pose assignment")
        })?;
        if player.position.distance(*point) > Motor::Original.replay_error() {
            return Err(format!(
                "Continuous Original replay changed floor/pose at waypoint {index}: expected {point:?}, actual {:?}",
                player.position
            ));
        }
        actual.push(player.position);
    }
    Ok((player, actual))
}
fn replay_main(args: &[String], sloped: bool) -> Result<(), String> {
    let reverse = match args.len() {
        3 => false,
        4 if args[3] == "--reverse" => true,
        _ => {
            return Err(
                "walk_route --replay-original BUNDLE POPULATION WAYPOINT_FILE [--reverse]".into(),
            )
        }
    };
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let population = Arc::new(area::read(Path::new(&args[1]))?);
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let world = probe_collision(&bundle, sloped);
    let authority = Authority::new_area(world, center.xz(), bundle.zone, population)?;
    let state = authority.state();
    let definition = state.area.as_ref().unwrap();
    let mut bytes = Vec::new();
    std::fs::File::open(&args[2])
        .map_err(|e| e.to_string())?
        .take(MAX_WAYPOINT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let mut points = decode_waypoints(&bytes, bundle.zone, definition.identity())?;
    if reverse {
        points.reverse();
    }
    let bodies = definition
        .actors()
        .iter()
        .map(|n| BodyObstacle {
            feet: n.home,
            radius: n.radius,
            height: n.height,
        })
        .collect::<Vec<_>>();
    note_probe(sloped);
    println!("scene={:016x} population={:016x} input=explicit_diagnostic_waypoints reverse={reverse} motor=original_player_fixed60; one supported diagnostic origin, no intermediate pose assignments; no playable spawn/save changes", bundle.zone, definition.identity());
    let (player, actual) = replay_waypoints(&state.collision, &bodies, &points)?;
    println!("continuous_waypoint_replay=PASS waypoints={} walked={:.3}m final={:?}; complete_route=true means all supplied waypoints reached, not native routing/host/NPC/campaign acceptance", actual.len(), player.distance_walked, player.position);
    println!("x,y,z");
    for p in actual {
        println!("{:.9},{:.9},{:.9}", p.x, p.y, p.z);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn floor(x0: f32, x1: f32) -> Vec<[[f32; 3]; 3]> {
        vec![
            [[x0, 0., -5.], [x1, 0., 5.], [x1, 0., -5.]],
            [[x0, 0., -5.], [x0, 0., 5.], [x1, 0., 5.]],
        ]
    }
    #[test]
    fn waypoint_input_binds_scene_population_and_rejects_logs_and_malformed_points() {
        let valid =
            b"FFXI_WALK_WAYPOINTS_V1\n000000000000002a\t0000000000000063\nx,y,z\n0,0,0\n2,0,0\n";
        assert_eq!(
            decode_waypoints(valid, 42, 99).unwrap(),
            [Vec3::ZERO, Vec3::X * 2.]
        );
        assert!(decode_waypoints(valid, 43, 99).is_err());
        assert!(decode_waypoints(valid, 42, 100).is_err());
        assert!(decode_waypoints(b"result=not_found\nx,y,z\n0,0,0\n2,0,0", 42, 99).is_err());
        let text = std::str::from_utf8(valid).unwrap();
        for last in ["NaN,0,0", "2,0", "2,0,0,4", "1000001,0,0"] {
            assert!(decode_waypoints(text.replace("2,0,0", last).as_bytes(), 42, 99).is_err());
        }
        assert!(decode_waypoints(text.replace("2,0,0\n", "").as_bytes(), 42, 99).is_err());
    }
    #[test]
    fn continuous_waypoints_retain_one_player_and_measure_both_directions() {
        let world = CollisionWorld::new(floor(-5., 5.));
        let points = [Vec3::ZERO, Vec3::X * 2., Vec3::X * 4.];
        let (forward, actual) = replay_waypoints(&world, &[], &points).unwrap();
        assert_eq!(actual.len(), 3);
        assert!(
            forward.distance_walked > 3.8,
            "must not reset distance at each waypoint"
        );
        assert!(forward.position.distance(points[2]) < 0.15);
        assert_eq!(actual.last(), Some(&forward.position));
        let reversed = actual.into_iter().rev().collect::<Vec<_>>();
        let (back, _) = replay_waypoints(&world, &[], &reversed).unwrap();
        assert!(back.distance_walked > 3.7);
        assert!(back.position.distance(Vec3::ZERO) < 0.15);
    }
    #[test]
    fn waypoint_replay_rejects_wrong_floor_and_never_assigns_a_pose_across_a_void() {
        let world = CollisionWorld::new(floor(-5., 5.));
        let error = replay_waypoints(&world, &[], &[Vec3::ZERO, Vec3::new(2., 1., 0.)])
            .err()
            .unwrap();
        assert!(
            error.contains("changed floor/pose at waypoint 1"),
            "{error}"
        );
        let broken = CollisionWorld::new(floor(-5., -1.).into_iter().chain(floor(1., 5.)));
        let error = replay_waypoints(
            &broken,
            &[],
            &[Vec3::new(-3., 0., 0.), Vec3::new(3., 0., 0.)],
        )
        .err()
        .unwrap();
        assert!(error.contains("blocked at waypoint 1"), "{error}");
        assert!(replay_waypoints(&world, &[], &[Vec3::Y, Vec3::X]).is_err());
    }
    #[test]
    fn original_player_mode_falls_at_drop_that_authored_motor_glues() {
        let mut triangles = vec![
            [[-5., 0., -5.], [5., 0., 0.], [5., 0., -5.]],
            [[-5., 0., -5.], [-5., 0., 0.], [5., 0., 0.]],
            [[-5., -0.75, 0.], [5., -0.75, 5.], [5., -0.75, 0.]],
            [[-5., -0.75, 0.], [-5., -0.75, 5.], [5., -0.75, 5.]],
        ];
        let world = CollisionWorld::new(triangles.drain(..));
        let mut original = Player::new(Vec3::new(0., 0., -0.04));
        let mut authored = original.clone();
        Motor::Original.tick(
            &mut original,
            &world,
            Vec2::Y,
            std::f32::consts::PI,
            WALK_DT,
            &[],
        );
        Motor::Authored.tick(
            &mut authored,
            &world,
            Vec2::Y,
            std::f32::consts::PI,
            WALK_DT,
            &[],
        );
        assert!(
            original.motion.airborne(),
            "live glue0.4 must not snap down0.75"
        );
        assert_eq!(authored.motion, Motion::Grounded);
        assert!(original.position.y > authored.position.y);
        assert!((original.position.z - (-0.04 + 5. / 60.)).abs() < 0.001);
        assert!((authored.position.z - (-0.04 + 4. / 60.)).abs() < 0.001);
    }
    #[test]
    fn finds_replayable_ground_and_does_not_bridge_a_void() {
        let world = CollisionWorld::new(floor(-5., 5.));
        let (nodes, end, _, limited) = search(
            &world,
            &[],
            Vec3::ZERO,
            Vec3::new(4., 0., 0.),
            1.,
            1000,
            Motor::Authored,
        );
        assert!(!limited);
        let end = end.unwrap();
        assert!(nodes[end].position.distance(Vec3::new(4., 0., 0.)) < 0.01);
        let world = CollisionWorld::new(floor(-5., -1.).into_iter().chain(floor(1., 5.)));
        assert!(search(
            &world,
            &[],
            Vec3::new(-3., 0., 0.),
            Vec3::new(3., 0., 0.),
            1.,
            1000,
            Motor::Authored
        )
        .1
        .is_none());
    }
    #[test]
    fn waypoint_margin_rejects_a_narrow_seam_and_keeps_long_grounded_edges() {
        let broad = CollisionWorld::new(floor(-10., 10.));
        assert!(route_edge(
            &broad,
            &[],
            Vec3::new(-4., 0., 0.),
            Vec2::new(4., 0.),
            Motor::Authored
        )
        .is_some());
        // A center-only replay would start successfully on this tiny island.
        // The live follower's stopping disk reaches unsupported terrain.
        let narrow = CollisionWorld::new(floor(-0.05, 10.));
        assert!(walk(
            &narrow,
            &[],
            Player::new(Vec3::ZERO),
            Vec2::X,
            Motor::Authored
        )
        .is_some());
        assert!(route_edge(&narrow, &[], Vec3::ZERO, Vec2::X, Motor::Authored).is_none());
    }
    #[test]
    fn diagnostic_origin_rejects_void_wrong_floor_and_occupied_pose_without_snapping() {
        let world = CollisionWorld::new(floor(-5., 5.));
        assert_eq!(validate_origin(&world, &[], Vec3::ZERO), Ok(Vec3::ZERO));
        for p in [Vec3::X * 6., Vec3::Y, Vec3::NEG_Y, Vec3::NAN] {
            assert!(validate_origin(&world, &[], p).is_err());
        }
        let body = BodyObstacle {
            feet: Vec3::ZERO,
            radius: 0.3,
            height: 1.8,
        };
        assert!(validate_origin(&world, &[body], Vec3::ZERO).is_err());
        assert_eq!(validate_origin(&world, &[body], Vec3::X), Ok(Vec3::X));
    }
}
