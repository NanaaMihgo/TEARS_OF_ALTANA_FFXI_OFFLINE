//! Shared-edge terrain candidate, followed by continuous production-motor proof.
//! Quantized adjacency is a search hint only, never authority for walking.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    path::Path,
    sync::Arc,
};
use world_core::{
    authority::Authority,
    collision::{BodyObstacle, CollisionWorld, Player},
    falling::Motion,
    navigation::Navigator,
};
type Key = [i64; 3];
fn key(p: Vec3) -> Key {
    p.to_array().map(|v| (f64::from(v) * 1000.).round() as i64)
}
#[derive(Clone)]
struct Face {
    p: [Vec3; 3],
    center: Vec3,
}
fn height(p: [Vec3; 3], q: Vec2) -> Option<f32> {
    let [a, b, c] = p.map(|p| p.xz());
    let det = (b - a).perp_dot(c - a);
    if det.abs() < 1e-8 {
        return None;
    }
    let u = (q - a).perp_dot(c - a) / det;
    let v = (b - a).perp_dot(q - a) / det;
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001)
        .then_some(p[0].y + u * (p[1].y - p[0].y) + v * (p[2].y - p[0].y))
}
struct Graph {
    faces: Vec<Face>,
    links: Vec<Vec<(usize, Vec3)>>,
    rejected_edges: usize,
    partial_links: usize,
    step_links: usize,
}
// A positive collinear overlap may be a T-junction. Point contacts and
// separated surfaces are not portals. The motor still has to cross it.
fn overlap(a: [Vec3; 2], b: [Vec3; 2]) -> Option<Vec3> {
    let edge = a[1] - a[0];
    let length = edge.length();
    if length <= 0.002 {
        return None;
    }
    let direction = edge / length;
    let offsets = b.map(|p| p - a[0]);
    let along = offsets.map(|p| p.dot(direction));
    if offsets
        .into_iter()
        .zip(along)
        .any(|(p, d)| (p - direction * d).length() > 0.002)
    {
        return None;
    }
    let lo = along[0].min(along[1]).max(0.);
    let hi = along[0].max(along[1]).min(length);
    (hi - lo > 0.002).then_some(a[0] + direction * ((lo + hi) * 0.5))
}
fn step_overlap(a: [Vec3; 2], b: [Vec3; 2]) -> Option<Vec3> {
    let flat = |p: Vec3| Vec3::new(p.x, 0., p.z);
    let portal = overlap(a.map(flat), b.map(flat))?;
    let edge_height = |p: [Vec3; 2]| {
        let edge = p[1].xz() - p[0].xz();
        let t = (portal.xz() - p[0].xz()).dot(edge) / edge.length_squared();
        p[0].y + t * (p[1].y - p[0].y)
    };
    let ya = edge_height(a);
    let yb = edge_height(b);
    // Search hint matching the authored step ceiling. Actual directional
    // traversal and body clearance remain production-motor decisions.
    ((ya - yb).abs() <= 0.6).then_some(Vec3::new(portal.x, ya.max(yb), portal.z))
}
impl Graph {
    #[cfg(test)]
    fn build(triangles: impl IntoIterator<Item = [Vec3; 3]>) -> Result<Self, String> {
        Self::build_with_slope_hint(triangles, 0.65)
    }
    fn build_with_slope_hint(
        triangles: impl IntoIterator<Item = [Vec3; 3]>,
        min_up: f32,
    ) -> Result<Self, String> {
        let mut faces = Vec::new();
        let mut known = HashMap::new();
        for p in triangles {
            if p.iter()
                .any(|p| !p.is_finite() || p.abs().max_element() > 1_000_000.)
            {
                return Err("Terrain positions exceed diagnostic bounds".into());
            }
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            // Candidate slope filter matches the current authored motor; actual
            // support/body clearance is checked during continuous replay.
            if n.y < min_up {
                continue;
            }
            let mut k = p.map(key);
            k.sort_unstable();
            if k[0] == k[1] || k[1] == k[2] || known.contains_key(&k) {
                continue;
            }
            if faces.len() == 2_000_000 {
                return Err("Surface graph exceeds two million faces".into());
            }
            known.insert(k, faces.len());
            faces.push(Face {
                p,
                center: (p[0] + p[1] + p[2]) / 3.,
            });
        }
        let mut edges: HashMap<[Key; 2], Vec<(usize, Vec3)>> = HashMap::new();
        let mut lines: HashMap<Key, Vec<usize>> = HashMap::new();
        let mut segments = Vec::new();
        for (i, f) in faces.iter().enumerate() {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let mut k = [key(f.p[a]), key(f.p[b])];
                let segment = segments.len();
                segments.push((i, [f.p[a], f.p[b]]));
                let mut direction = (f.p[b] - f.p[a]).xz().normalize_or_zero();
                if direction.x < 0. || (direction.x == 0. && direction.y < 0.) {
                    direction = -direction;
                }
                if direction != Vec2::ZERO {
                    let line = [
                        (f64::from(direction.x) * 10000.).round() as i64,
                        (f64::from(direction.y) * 10000.).round() as i64,
                        (f64::from(direction.perp_dot(f.p[a].xz())) * 100.).round() as i64,
                    ];
                    lines.entry(line).or_default().push(segment);
                }
                k.sort_unstable();
                edges
                    .entry(k)
                    .or_default()
                    .push((i, (f.p[a] + f.p[b]) * 0.5));
            }
        }
        let mut links = vec![Vec::new(); faces.len()];
        let mut rejected_edges = 0;
        for refs in edges.values() {
            if refs.len() > 32 {
                rejected_edges += 1;
                continue;
            }
            for (i, (a, p)) in refs.iter().enumerate() {
                for (b, q) in &refs[i + 1..] {
                    if p.distance(*q) > 0.002 {
                        continue;
                    }
                    links[*a].push((*b, *p));
                    links[*b].push((*a, *q));
                }
            }
        }
        let mut partial_links = 0;
        let mut step_links = 0;
        for (line, refs) in &mut lines {
            let direction = Vec2::new(line[0] as f32, line[1] as f32).normalize();
            let extent = |i: usize| {
                let [a, b] = segments[i].1.map(|p| p.xz().dot(direction));
                (a.min(b), a.max(b))
            };
            refs.sort_unstable_by(|a, b| extent(*a).0.total_cmp(&extent(*b).0).then(a.cmp(b)));
            let mut active = Vec::new();
            for &a in refs.iter() {
                let lo = extent(a).0;
                active.retain(|&b| extent(b).1 > lo + 0.002);
                if active.len() >= 256 {
                    rejected_edges += 1;
                    continue;
                }
                for &b in &active {
                    let (fa, pa) = segments[a];
                    let (fb, pb) = segments[b];
                    if fa == fb {
                        continue;
                    }
                    if let Some(portal) = overlap(pa, pb) {
                        links[fa].push((fb, portal));
                        links[fb].push((fa, portal));
                        partial_links += 2;
                    } else if let Some(portal) = step_overlap(pa, pb) {
                        links[fa].push((fb, portal));
                        links[fb].push((fa, portal));
                        step_links += 2;
                    }
                }
                active.push(a);
            }
        }
        for l in &mut links {
            l.sort_unstable_by_key(|(i, p)| (*i, p.to_array().map(f32::to_bits)));
            l.dedup_by_key(|(i, _)| *i);
        }
        Ok(Self {
            faces,
            links,
            rejected_edges,
            partial_links,
            step_links,
        })
    }
    fn containing(&self, p: Vec3) -> Vec<usize> {
        self.faces
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                height(f.p, p.xz())
                    .filter(|y| (y - p.y).abs() < 0.02)
                    .map(|_| i)
            })
            .collect()
    }
    fn describe_component(&self, origin: Vec3, target: Vec3, label: &str) {
        let mut pending = self.containing(origin);
        let mut seen = vec![false; self.faces.len()];
        let mut count = 0;
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        let mut closest = origin;
        let mut distance = f32::INFINITY;
        while let Some(i) = pending.pop() {
            if seen[i] {
                continue;
            }
            seen[i] = true;
            count += 1;
            let f = &self.faces[i];
            for p in f.p {
                min = min.min(p);
                max = max.max(p);
            }
            let d = f.center.distance_squared(target);
            if d < distance {
                distance = d;
                closest = f.center;
            }
            pending.extend(
                self.links[i]
                    .iter()
                    .filter_map(|(i, _)| (!seen[*i]).then_some(*i)),
            );
        }
        println!(
            "component={label} faces={count} bounds={min:?}..{max:?} nearest_face_center={closest:?} distance={:.3}m; geometric adjacency only",
            distance.sqrt()
        );
    }
    #[cfg(test)]
    fn route(&self, start: Vec3, target: Vec3) -> Option<(Vec<Vec3>, usize)> {
        self.route_avoiding(start, target, &HashSet::new())
    }
    fn route_avoiding(
        &self,
        start: Vec3,
        target: Vec3,
        blocked: &HashSet<usize>,
    ) -> Option<(Vec<Vec3>, usize)> {
        let seeds = self
            .containing(start)
            .into_iter()
            .filter(|i| !blocked.contains(i))
            .collect::<Vec<_>>();
        let goals = self
            .containing(target)
            .into_iter()
            .filter(|i| !blocked.contains(i))
            .collect::<Vec<_>>();
        let mut costs = vec![f32::INFINITY; self.faces.len()];
        let mut parents = vec![None; self.faces.len()];
        let mut open = BinaryHeap::new();
        for i in seeds {
            let cost = start.xz().distance(self.faces[i].center.xz());
            costs[i] = cost;
            open.push(Reverse((
                (cost + self.faces[i].center.xz().distance(target.xz())).to_bits(),
                i,
                cost.to_bits(),
            )));
        }
        let mut visited = 0;
        while let Some(Reverse((_, i, bits))) = open.pop() {
            let cost = f32::from_bits(bits);
            if costs[i] != cost {
                continue;
            }
            visited += 1;
            if goals.contains(&i) {
                let mut points = vec![target];
                let mut node = i;
                while let Some((previous, portal)) = parents[node] {
                    points.push(portal);
                    node = previous;
                }
                points.push(start);
                points.reverse();
                return Some((points, visited));
            }
            for &(next, portal) in &self.links[i] {
                if blocked.contains(&next) {
                    continue;
                }
                let candidate = cost
                    + self.faces[i]
                        .center
                        .xz()
                        .distance(self.faces[next].center.xz());
                if candidate < costs[next] {
                    costs[next] = candidate;
                    parents[next] = Some((i, portal));
                    open.push(Reverse((
                        (candidate + self.faces[next].center.xz().distance(target.xz())).to_bits(),
                        next,
                        candidate.to_bits(),
                    )));
                }
            }
        }
        None
    }
}
fn replay(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    points: &[Vec3],
) -> Result<Player, (String, Option<(Vec3, Vec3)>)> {
    if points.len() < 2
        || points.len() > 20_000
        || points
            .windows(2)
            .map(|p| p[0].xz().distance(p[1].xz()))
            .sum::<f32>()
            > 10_000.
    {
        return Err((
            "Candidate exceeds 20,000 points / ten kilometres".into(),
            None,
        ));
    }
    let mut player = Player::new(points[0]);
    let mut total_ticks = 0;
    for (i, p) in points.iter().enumerate().skip(1) {
        let budget = (player.position.xz().distance(p.xz()) * 15.).ceil() as usize + 600;
        let mut reached = false;
        for _ in 0..budget {
            total_ticks += 1;
            if total_ticks > 180_000 {
                return Err((
                    "Continuous replay exceeds 180,000 ticks; no completed route proof".into(),
                    None,
                ));
            }
            let d = p.xz() - player.position.xz();
            if d.length() < 0.005 && player.motion == Motion::Grounded {
                reached = true;
                break;
            }
            let before = player.position;
            let previous_motion = player.motion;
            let (input, yaw, dt) = if d.length() < 0.005 {
                (Vec2::ZERO, 0., 1. / 60.)
            } else {
                (
                    Vec2::Y,
                    (-d.x).atan2(-d.y),
                    (1f32 / 60.).min(d.length() / 4.),
                )
            };
            player.tick_with_obstacles(world, input, yaw, dt, bodies);
            if previous_motion == Motion::Grounded && player.motion.airborne() {
                println!(
                    "motor_fall point={i} before={before:?} after={:?} motion={:?} before_support={:?} after_support={:?} before_clearance={} after_clearance={}",
                    player.position,
                    player.motion,
                    world.ground(before.xz(), before.y + 0.6),
                    world.ground(player.position.xz(), before.y + 0.6),
                    world.can_stand(before, 0.3),
                    world.can_stand(player.position, 0.3)
                );
            }
            if player.motion == Motion::Recovering
                || !player.position.is_finite()
                || (player.motion == Motion::Grounded
                    && input != Vec2::ZERO
                    && before.distance_squared(player.position) < 1e-10)
            {
                break;
            }
        }
        if !reached || player.position.distance(*p) > 0.05 {
            return Err((
                format!(
                    "motor_block point={i}/{} from={:?} target={p:?} actual={:?} motion={:?}; geometric candidate is not a verified walking route",
                    points.len(),
                    points[i - 1],
                    player.position,
                    player.motion
                ),
                Some((points[i - 1], *p)),
            ));
        }
    }
    Ok(player)
}
/// Replays ordinary fixed-step movement using the game's collision navigator,
/// rather than following the diagnostic surface graph's triangle centers.
/// This is an alternate route check; it does not change production movement.
fn replay_navigator(
    world: Arc<CollisionWorld>,
    bodies: &[BodyObstacle],
    start: Vec3,
    target: Vec3,
) -> Result<(Player, Vec<Vec3>), String> {
    let mut player = Player::new(start);
    let mut navigator = None;
    let mut previous_route_target = None;
    let mut path = vec![start];
    let mut last_mark = start;
    for tick in 0..180_000 {
        let position = player.position;
        let delta = target.xz() - position.xz();
        if delta.length() <= 0.2 && player.motion == Motion::Grounded {
            path.push(position);
            return Ok((player, path));
        }
        if player.motion == Motion::Recovering || !position.is_finite() {
            return Err(format!(
                "navigation route became {:?} at {position:?}",
                player.motion
            ));
        }
        let route_target = if delta.length() > 12. {
            position + Vec3::new(delta.x, 0., delta.y).normalize() * 12.
        } else {
            target
        };
        if previous_route_target.is_none_or(|previous: Vec3| previous.distance(route_target) > 0.5)
        {
            navigator = Some(Navigator::new(world.clone(), position, bodies.to_vec()));
            previous_route_target = Some(route_target);
        }
        let waypoint = navigator
            .as_mut()
            .and_then(|navigator| navigator.waypoint(position, route_target))
            .unwrap_or(route_target);
        let direction = waypoint.xz() - position.xz();
        let input = if direction.length_squared() > 0.0001 {
            Vec2::Y
        } else {
            Vec2::ZERO
        };
        let yaw = if input == Vec2::ZERO {
            0.
        } else {
            (-direction.x).atan2(-direction.y)
        };
        let before = player.position;
        player.tick_with_obstacles(&world, input, yaw, 1. / 60., bodies);
        if player.position.distance(last_mark) >= 5. {
            path.push(player.position);
            last_mark = player.position;
        }
        if input != Vec2::ZERO && before.distance_squared(player.position) < 1e-10 {
            return Err(format!(
                "navigation made no progress at tick {tick}: {before:?}; waypoint={waypoint:?}; segment_target={route_target:?}"
            ));
        }
    }
    Err(format!(
        "navigation exceeded 180,000 fixed ticks at {:?}",
        player.position
    ))
}
fn block_stalled_corridor(
    graph: &Graph,
    blocked: &mut HashSet<usize>,
    from: Vec3,
    to: Vec3,
    radius: f32,
) -> usize {
    let a = from.xz();
    let delta = to.xz() - a;
    let len2 = delta.length_squared();
    let before = blocked.len();
    for (i, face) in graph.faces.iter().enumerate() {
        let t = if len2 < 1e-8 {
            0.
        } else {
            ((face.center.xz() - a).dot(delta) / len2).clamp(0., 1.)
        };
        let nearest = a + delta * t;
        if face.center.xz().distance(nearest) <= radius
            && (face.center.y - (from.y + (to.y - from.y) * t)).abs() <= 2.
        {
            blocked.insert(i);
        }
    }
    blocked.len() - before
}
fn standing_points(world: &CollisionWorld, bodies: &[BodyObstacle], points: &[Vec3]) -> Vec<Vec3> {
    let mut out = vec![points[0]];
    for &p in &points[1..points.len() - 1] {
        let Some(ground) = world.ground(p.xz(), p.y + 0.02) else {
            continue;
        };
        let feet = Vec3::new(p.x, ground.height, p.z);
        if world.can_stand(feet, 0.3) && !bodies.iter().any(|b| b.blocks(feet)) {
            out.push(feet);
        }
    }
    out.push(*points.last().unwrap());
    out
}
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|arg| arg == "--probe-ground") {
        args.remove(0);
        return probe_ground(&args);
    }
    let navigator_mode = if let Some(index) = args.iter().position(|arg| arg == "--navigator") {
        args.remove(index);
        true
    } else {
        false
    };
    let min_up = if args.len() >= 2 && args[args.len() - 2] == "--candidate-min-up" {
        let value = args
            .pop()
            .unwrap()
            .parse::<f32>()
            .map_err(|e| e.to_string())?;
        args.pop();
        if !value.is_finite() || !(0.01..=0.99).contains(&value) {
            return Err(
                "Candidate minimum up must be in 0.01..=0.99; motor slope remains unchanged".into(),
            );
        }
        value
    } else {
        0.65
    };
    if args.len() != 5 && !(args.len() == 9 && args[5] == "--from") {
        return Err(
                "surface_route <bundle> <population> <end-x> <end-y> <end-z> [--from <x> <y> <z>] [--candidate-min-up <0.01..=0.99>] [--navigator]"
                .into(),
        );
    }
    let n = |i: usize| args[i].parse::<f32>().map_err(|e| e.to_string());
    let requested_target = Vec3::new(n(2)?, n(3)?, n(4)?);
    let origin = if args.len() == 9 {
        Some(Vec3::new(n(6)?, n(7)?, n(8)?))
    } else {
        None
    };
    if [Some(requested_target), origin]
        .into_iter()
        .flatten()
        .any(|p| !p.is_finite() || p.abs().max_element() > 1_000_000.)
    {
        return Err("Coordinates must be finite and bounded".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let triangles: Vec<_> = bundle
        .terrain
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| Vec3::from(bundle.terrain.vertices[i as usize].position)))
        .collect();
    let world = CollisionWorld::new(triangles.iter().map(|t| t.map(|v| v.to_array())));
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let authority = Authority::new_area(
        world,
        center.xz(),
        bundle.zone,
        Arc::new(area::read(Path::new(&args[1]))?),
    )?;
    let state = authority.state();
    let start = origin.unwrap_or(state.player.position);
    let bodies: Vec<_> = state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .map(|a| BodyObstacle {
            feet: a.home,
            radius: a.radius,
            height: a.height,
        })
        .collect();
    for actor in state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .filter(|actor| actor.home.distance(start) < 12.0)
    {
        println!(
            "nearby_actor id={:08x} name={} home={:?} radius={} height={}",
            actor.id, actor.name, actor.home, actor.radius, actor.height
        );
    }
    if !state
        .collision
        .ground(start.xz(), start.y + 0.02)
        .is_some_and(|g| (g.height - start.y).abs() < 0.02)
        || !state.collision.can_stand(start, 0.3)
        || bodies.iter().any(|b| b.blocks(start))
    {
        return Err("Origin is not a supported unoccupied standing pose".into());
    }
    let ground = state
        .collision
        .ground(requested_target.xz(), requested_target.y + 1.)
        .filter(|g| (g.height - requested_target.y).abs() < 1.)
        .ok_or("Target has no support in its requested one-metre height band")?;
    let target = Vec3::new(requested_target.x, ground.height, requested_target.z);
    if navigator_mode {
        println!(
            "scene={:016x} population={:016x} start={start:?} target={target:?}; ordinary Navigator waypoints at 60Hz",
            bundle.zone,
            state.area.as_ref().unwrap().identity()
        );
        return match replay_navigator(state.collision.clone(), &bodies, start, target) {
            Ok((player, points)) => {
                println!(
                    "navigator_replay=PASS points={} walked={:.3}m final={:?}",
                    points.len(),
                    player.distance_walked,
                    player.position
                );
                println!("x,y,z");
                for point in points {
                    println!("{:.9},{:.9},{:.9}", point.x, point.y, point.z);
                }
                Ok(())
            }
            Err(reason) => {
                println!("navigator_replay=FAIL {reason}");
                Ok(())
            }
        };
    }
    let graph = Graph::build_with_slope_hint(triangles, min_up)?;
    println!(
        "scene={:016x} population={:016x} normal_spawn={:?} start={start:?} target={target:?} requested_target={requested_target:?}; cached terrain only; no playable pose/save/resource changes",
        bundle.zone,
        state.area.as_ref().unwrap().identity(),
        state.player.position
    );
    println!("candidate_min_up={min_up}; production motor slope/step/body policy unchanged");
    println!(
        "graph faces={} links={} partial_overlap_candidates={} step_overlap_candidates={} rejected_overcrowded_edges={} start_faces={} target_faces={}; millimetre quantization is candidate adjacency only",
        graph.faces.len(),
        graph.links.iter().map(Vec::len).sum::<usize>(),
        graph.partial_links,
        graph.step_links,
        graph.rejected_edges,
        graph.containing(start).len(),
        graph.containing(target).len()
    );
    let mut blocked = HashSet::new();
    let mut route_result = None;
    let mut last_failure = None;
    for attempt in 0..32 {
        let Some((candidate, visited)) = graph.route_avoiding(start, target, &blocked) else {
            break;
        };
        let points = standing_points(&state.collision, &bodies, &candidate);
        match replay(&state.collision, &bodies, &points) {
            Ok(player) => {
                route_result = Some((points, visited, player));
                break;
            }
            Err((failure, Some((from, to)))) => {
                let radius = 1.25 + (attempt / 4) as f32 * 0.75;
                let added = block_stalled_corridor(&graph, &mut blocked, from, to, radius);
                println!(
                    "route_retry={} radius={radius:.2} blocked_faces={} added_faces={added} {failure}",
                    attempt + 1,
                    blocked.len()
                );
                last_failure = Some(failure);
                if added == 0 {
                    break;
                }
            }
            Err((failure, None)) => {
                last_failure = Some(failure);
                break;
            }
        }
    }
    match route_result {
        Some((points, visited, player)) => {
            println!(
                "geometric_candidate=found points={} visited={visited} length={:.3}m",
                points.len(),
                points
                    .windows(2)
                    .map(|p| p[0].xz().distance(p[1].xz()))
                    .sum::<f32>()
            );
            println!(
                "continuous_replay=PASS walked={:.3}m final={:?}; {}/{} faces excluded around stalled corridors; initial static NPC bodies only; actual host/native lifecycle remains a separate gate",
                player.distance_walked,
                player.position,
                blocked.len(),
                graph.faces.len()
            );
            println!("x,y,z");
            for p in points {
                println!("{:.9},{:.9},{:.9}", p.x, p.y, p.z);
            }
        }
        None => {
            println!(
                "continuous_replay=FAIL {}",
                last_failure.unwrap_or_else(|| "no connected supported candidate route".into())
            );
            graph.describe_component(start, target, "start");
            graph.describe_component(target, start, "target");
        }
    }
    Ok(())
}

/// Find supported collision samples around a sourced POS candidate without
/// pretending that the nearest mesh point is a valid zone-line trigger. Every
/// candidate must still pass the production-motor route before use.
fn probe_ground(args: &[String]) -> Result<(), String> {
    if !(3..=5).contains(&args.len()) {
        return Err("surface_route --probe-ground <bundle> <x> <z> [radius [step]]".into());
    }
    let number = |index: usize| {
        args[index]
            .parse::<f32>()
            .map_err(|error| format!("Invalid probe coordinate: {error}"))
    };
    let (x, z) = (number(1)?, number(2)?);
    let radius = if args.len() >= 4 { number(3)? } else { 40. };
    let step = if args.len() >= 5 { number(4)? } else { 2. };
    if !x.is_finite()
        || !z.is_finite()
        || !radius.is_finite()
        || !(0.0..=500.0).contains(&radius)
        || !step.is_finite()
        || !(0.25..=100.0).contains(&step)
    {
        return Err("Ground probe values exceed their finite bounds.".into());
    }
    let cells = (2. * radius / step).ceil() as usize + 1;
    if cells.saturating_mul(cells) > 500_000 {
        return Err("Ground probe grid exceeds 500,000 samples.".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let world = CollisionWorld::new(bundle.terrain.indices.as_chunks::<3>().0.iter().map(
        |triangle| {
            triangle.map(|index| {
                Vec3::from(bundle.terrain.vertices[index as usize].position).to_array()
            })
        },
    ));
    let sample_y = bounds.max[1] + 1.;
    let mut samples = Vec::new();
    for ix in 0..cells {
        let sx = x - radius + ix as f32 * step;
        for iz in 0..cells {
            let sz = z - radius + iz as f32 * step;
            let offset = Vec2::new(sx - x, sz - z);
            if offset.length_squared() > radius * radius {
                continue;
            }
            let Some(ground) = world.ground(Vec2::new(sx, sz), sample_y) else {
                continue;
            };
            let feet = Vec3::new(sx, ground.height, sz);
            if !world.can_stand(feet, 0.3) {
                continue;
            }
            samples.push((offset.length_squared(), feet));
        }
    }
    samples.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!(
        "scene={:016x} requested=({x:.3},{z:.3}) radius={radius:.2} step={step:.2} supported_samples={}",
        bundle.zone,
        samples.len()
    );
    for (distance, feet) in samples.into_iter().take(12) {
        println!(
            "candidate={feet:?} horizontal_offset={:.3}m",
            distance.sqrt()
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn strip(x0: f32, x1: f32, y: f32) -> Vec<[Vec3; 3]> {
        vec![
            [
                Vec3::new(x0, y, -1.),
                Vec3::new(x1, y, 1.),
                Vec3::new(x1, y, -1.),
            ],
            [
                Vec3::new(x0, y, -1.),
                Vec3::new(x0, y, 1.),
                Vec3::new(x1, y, 1.),
            ],
        ]
    }
    #[test]
    fn fully_interior_t_junction_and_motor_rejection_of_a_steep_candidate() {
        let triangles = vec![
            [
                Vec3::new(-2., 0., -2.),
                Vec3::new(0., 0., 2.),
                Vec3::new(0., 0., -2.),
            ],
            [
                Vec3::new(0., 0., -1.),
                Vec3::new(0., 0., 1.),
                Vec3::new(2., 0., 0.),
            ],
        ];
        let graph = Graph::build(triangles.clone()).unwrap();
        let target = Vec3::X;
        let (points, _) = graph.route(Vec3::NEG_X, target).unwrap();
        let world = CollisionWorld::new(triangles.into_iter().map(|p| p.map(|v| v.to_array())));
        assert!(
            replay(&world, &[], &points)
                .unwrap()
                .position
                .distance(target)
                < 0.01
        );
        let mut slope = strip(-2., 2., 0.);
        for p in slope.iter_mut().flatten() {
            p.y = p.x * 2.;
        }
        assert!(Graph::build(slope.clone()).unwrap().faces.is_empty());
        assert!(!Graph::build_with_slope_hint(slope.clone(), 0.01)
            .unwrap()
            .faces
            .is_empty());
        let world = CollisionWorld::new(slope.into_iter().map(|p| p.map(|v| v.to_array())));
        assert!(replay(
            &world,
            &[],
            &[Vec3::new(-1., -2., 0.), Vec3::new(1., 2., 0.)]
        )
        .is_err());
    }
    #[test]
    fn partial_edges_join_but_point_contacts_and_offsets_do_not() {
        assert_eq!(
            overlap([Vec3::ZERO, Vec3::X * 4.], [Vec3::X, Vec3::X * 3.]),
            Some(Vec3::X * 2.)
        );
        assert!(overlap([Vec3::ZERO, Vec3::X * 4.], [Vec3::X * 4., Vec3::X * 5.]).is_none());
        assert!(overlap([Vec3::ZERO, Vec3::X], [Vec3::Y, Vec3::X + Vec3::Y]).is_none());
        assert!(overlap([Vec3::ZERO, Vec3::X], [Vec3::ZERO, Vec3::Z]).is_none());
        assert!(step_overlap(
            [Vec3::ZERO, Vec3::X],
            [Vec3::Y * 0.5, Vec3::X + Vec3::Y * 0.5]
        )
        .is_some());
        assert!(step_overlap([Vec3::ZERO, Vec3::X], [Vec3::Y, Vec3::X + Vec3::Y]).is_none());
        let triangles = vec![
            [
                Vec3::new(-2., 0., -1.),
                Vec3::new(0., 0., 1.),
                Vec3::new(0., 0., -1.),
            ],
            [Vec3::new(0., 0., -1.), Vec3::ZERO, Vec3::new(2., 0., -1.)],
            [Vec3::ZERO, Vec3::new(0., 0., 1.), Vec3::new(2., 0., -1.)],
        ];
        let graph = Graph::build(triangles.clone()).unwrap();
        let start = Vec3::new(-0.5, 0., -0.5);
        let target = Vec3::new(1., 0., -0.5);
        let (points, _) = graph.route(start, target).unwrap();
        let world = CollisionWorld::new(triangles.into_iter().map(|p| p.map(|v| v.to_array())));
        assert!(
            replay(&world, &[], &points)
                .unwrap()
                .position
                .distance(target)
                < 0.01
        );
    }
    #[test]
    fn shared_portals_replay_and_do_not_join_separate_floors_or_voids() {
        let triangles = strip(-2., 0., 0.)
            .into_iter()
            .chain(strip(0., 2., 0.))
            .collect::<Vec<_>>();
        let graph = Graph::build(triangles.clone()).unwrap();
        let start = Vec3::NEG_X;
        let target = Vec3::X;
        let (p, _) = graph.route(start, target).unwrap();
        let world = CollisionWorld::new(triangles.into_iter().map(|p| p.map(|v| v.to_array())));
        assert!(replay(&world, &[], &p).unwrap().position.distance(target) < 0.01);
        let gap = Graph::build(strip(-2., -0.1, 0.).into_iter().chain(strip(0.1, 2., 0.))).unwrap();
        assert!(gap.route(start, target).is_none());
        let levels = Graph::build(strip(-2., 0., 0.).into_iter().chain(strip(0., 2., 1.))).unwrap();
        assert!(levels.route(start, target + Vec3::Y).is_none());
    }
}
