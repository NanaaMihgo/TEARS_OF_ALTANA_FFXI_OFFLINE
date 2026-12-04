//! Bounded grounded waypoint routing, independently authored from collision geometry.
//! Static graph edges are verified by the same walking physics as live actors.
use crate::collision::{BodyObstacle, CollisionWorld, Player};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{cmp::Reverse, collections::BinaryHeap, sync::Arc};

const CELL: f32 = 2.;
const LINK: f32 = 3.;

#[derive(Clone)]
pub struct Navigator {
    graph: Option<Arc<Graph>>,
    bodies: Vec<BodyObstacle>,
    world: Arc<CollisionWorld>,
    home: Vec3,
    radius: f32,
    room: Option<crate::battle_group::room::Room>,
    /// re834: a detour found round an obstacle (goal, remaining waypoints),
    /// or a failed search's goal and the ticks before it is tried again.
    detour: Option<(Vec3, Vec<Vec3>)>,
    detour_failed: Option<(Vec3, u16)>,
    /// re834: ticks the walker's straight step has been blocked.
    pub(crate) stalled: u16,
}

/// re834: the detour search's cell, reach and work bound.
const DETOUR_CELL: f32 = 1.5;
const DETOUR_REACH: i32 = 28;
const DETOUR_EXPANSIONS: usize = 600;

/// re834: a walkable way from `from` to (within a cell of) `to` round the
/// obstacles between them: a best-first search over a grid of cells laid
/// from `from`, each cell grounded on the collision floor near the level
/// of the cell it is reached from and each step checked with the walking
/// physics (so steps, slopes and drops are only those a walker takes).
/// Returns the waypoints after `from`, ending at `to`'s cell.
pub fn detour(
    world: &CollisionWorld,
    from: Vec3,
    to: Vec3,
    bodies: &[BodyObstacle],
) -> Option<Vec<Vec3>> {
    use std::collections::HashMap;
    let key_of = |p: Vec3| {
        let d = (p.xz() - from.xz()) / DETOUR_CELL;
        (d.x.round() as i32, d.y.round() as i32)
    };
    let centre = |k: (i32, i32)| from.xz() + Vec2::new(k.0 as f32, k.1 as f32) * DETOUR_CELL;
    let goal = key_of(to);
    if goal.0.abs() > DETOUR_REACH || goal.1.abs() > DETOUR_REACH {
        return None;
    }
    let h = |p: Vec3| p.xz().distance(to.xz()) + (p.y - to.y).abs();
    let mut feet: HashMap<(i32, i32), Vec3> = HashMap::new();
    let mut cost: HashMap<(i32, i32), f32> = HashMap::new();
    let mut back: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
    let mut open = BinaryHeap::new();
    feet.insert((0, 0), from);
    cost.insert((0, 0), 0.);
    open.push(Reverse((h(from).to_bits(), (0, 0))));
    let mut expansions = 0;
    let mut found = None;
    while let Some(Reverse((_, k))) = open.pop() {
        let here = feet[&k];
        let g = cost[&k];
        if here.xz().distance(to.xz()) <= DETOUR_CELL && (here.y - to.y).abs() < 1.5 {
            found = Some(k);
            break;
        }
        expansions += 1;
        if expansions > DETOUR_EXPANSIONS {
            break;
        }
        for (dx, dz) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let n = (k.0 + dx, k.1 + dz);
            if n.0.abs() > DETOUR_REACH || n.1.abs() > DETOUR_REACH {
                continue;
            }
            let xz = centre(n);
            let Some(ground) = world.ground(xz, here.y + 1.6) else {
                continue;
            };
            let at = Vec3::new(xz.x, ground.height, xz.y);
            let step = here.xz().distance(xz) + (at.y - here.y).abs() * 0.5;
            let candidate = g + step;
            if cost.get(&n).is_some_and(|c| *c <= candidate) {
                continue;
            }
            if !world.can_stand_with_clearance(at, 0.3, 0.5)
                || bodies.iter().any(|b| b.blocks(at))
                || !walkable_with_clearance(world, here, at, bodies, 0.5, None)
            {
                continue;
            }
            feet.insert(n, at);
            cost.insert(n, candidate);
            back.insert(n, k);
            open.push(Reverse(((candidate + h(at)).to_bits(), n)));
        }
    }
    let mut k = found.filter(|k| *k != (0, 0))?;
    let mut path = vec![feet[&k]];
    while let Some(p) = back.get(&k) {
        k = *p;
        if k != (0, 0) {
            path.push(feet[&k]);
        }
    }
    path.reverse();
    // End on the goal itself where the last cell walks to it.
    let last = *path.last().unwrap();
    if last.xz().distance(to.xz()) > 0.05
        && walkable_with_clearance(world, last, to, bodies, 0.5, None)
    {
        path.push(to);
    }
    // Drop the waypoints a straight walk already passes (fewer turns).
    let mut smooth = Vec::new();
    let mut at = from;
    let mut i = 0;
    while i < path.len() {
        let mut j = (i + 8).min(path.len() - 1);
        while j > i && !walkable_with_clearance(world, at, path[j], bodies, 0.5, None) {
            j -= 1;
        }
        smooth.push(path[j]);
        at = path[j];
        i = j + 1;
    }
    Some(smooth)
}

impl Navigator {
    pub fn new(world: Arc<CollisionWorld>, home: Vec3, bodies: Vec<BodyObstacle>) -> Self {
        Self::with_radius(world, home, bodies, 16.)
    }
    pub(crate) fn with_radius(
        world: Arc<CollisionWorld>,
        home: Vec3,
        bodies: Vec<BodyObstacle>,
        radius: f32,
    ) -> Self {
        assert!((16. ..=48.).contains(&radius));
        Self {
            graph: None,
            bodies,
            world,
            home,
            radius,
            room: None,
            detour: None,
            detour_failed: None,
            stalled: 0,
        }
    }
    /// re834: the next waypoint of a detour from `from` round the obstacles
    /// to `to` ([`detour`]), kept while `to` stays within 2.5 of the goal it
    /// was found for; a failed search waits two seconds before another.
    pub(crate) fn detour_waypoint(
        &mut self,
        from: Vec3,
        to: Vec3,
        bodies: &[BodyObstacle],
    ) -> Option<Vec3> {
        if let Some((goal, path)) = self.detour.as_mut() {
            if goal.distance(to) <= 2.5 {
                while path.len() > 1 && path[0].xz().distance(from.xz()) < 0.6 {
                    path.remove(0);
                }
                if path
                    .first()
                    .is_some_and(|p| p.xz().distance(from.xz()) >= 0.6)
                {
                    return path.first().copied();
                }
            }
            self.detour = None;
        }
        if let Some((goal, wait)) = self.detour_failed.as_mut() {
            if goal.distance(to) <= 2.5 && *wait > 0 {
                *wait -= 1;
                return None;
            }
            self.detour_failed = None;
        }
        match detour(&self.world, from, to, bodies) {
            Some(path) if !path.is_empty() => {
                let first = path[0];
                self.detour = Some((to, path));
                Some(first)
            }
            _ => {
                self.detour_failed = Some((to, 120));
                None
            }
        }
    }
    /// re834: whether a detour is being walked.
    pub(crate) fn detouring(&self) -> bool {
        self.detour.is_some()
    }
    /// Domain changes invalidate geometry caches. The underlying ordinary home
    /// graph remains unchanged for legacy encounters.
    pub(crate) fn set_room(&mut self, room: Option<crate::battle_group::room::Room>) {
        if self.room != room {
            self.room = room;
            self.graph = None;
        }
    }
    pub(crate) fn room_connected(
        &mut self,
        room: crate::battle_group::room::Room,
        entry: Vec3,
    ) -> bool {
        self.set_room(Some(room));
        room.homes().into_iter().all(|home| {
            self.waypoint(home, entry).is_some() && self.waypoint(entry, home).is_some()
        })
    }
    /// Pure routing result given geometry/current pose/target. Cache contains no AI timers or path progress.
    pub fn waypoint(&mut self, from: Vec3, target: Vec3) -> Option<Vec3> {
        let graph = self.graph.get_or_insert_with(|| {
            Arc::new(Graph::build(
                &self.world,
                self.home,
                &self.bodies,
                self.radius,
                self.room,
            ))
        });
        graph.waypoint(&self.world, from, target, &self.bodies)
    }
}

struct Graph {
    nodes: Vec<Option<Vec3>>,
    // Incoming edges allow distance-to-goal search with asymmetric step/drop rules.
    incoming: Vec<Vec<usize>>,
    clearance: f32,
    room: Option<crate::battle_group::room::Room>,
}
impl Graph {
    fn build(
        world: &CollisionWorld,
        home: Vec3,
        bodies: &[BodyObstacle],
        radius: f32,
        room: Option<crate::battle_group::room::Room>,
    ) -> Self {
        let (home, radius) = room.map_or((home, radius), |r| (r.center(), r.radius()));
        let clearance = if room.is_some() || radius > 16. {
            0.6
        } else {
            0.5
        };
        let half = (radius / CELL).ceil() as usize;
        let side = half * 2 + 1;
        // An upper surface outside the room must not hide supported combat
        // floor below it. Ordinary navigators retain their historical query.
        let ground_ceiling = room.map_or(home.y + 8., |r| r.floor_ceiling());
        let mut nodes = vec![None; side * side];
        for z in 0..side {
            for x in 0..side {
                let xz =
                    home.xz() + Vec2::new(x as f32 - half as f32, z as f32 - half as f32) * CELL;
                if xz.distance_squared(home.xz()) > radius * radius {
                    continue;
                }
                if let Some(ground) = world.ground(xz, ground_ceiling) {
                    let feet = Vec3::new(xz.x, ground.height, xz.y);
                    if room.is_none_or(|r| r.contains(feet))
                        && world.can_stand_with_clearance(feet, 0.3, clearance)
                        && !bodies.iter().any(|b| b.blocks(feet))
                    {
                        nodes[z * side + x] = Some(feet);
                    }
                }
            }
        }
        let mut incoming = vec![Vec::new(); nodes.len()];
        for (i, from) in nodes.iter().enumerate() {
            let Some(from) = from else { continue };
            for dz in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let (x, z) = ((i % side) as isize + dx, (i / side) as isize + dz);
                    if !(0..side as isize).contains(&x) || !(0..side as isize).contains(&z) {
                        continue;
                    }
                    let j = z as usize * side + x as usize;
                    if let Some(to) = nodes[j] {
                        if room.is_none_or(|r| r.contains_segment(*from, to))
                            && walkable_with_clearance(world, *from, to, bodies, clearance, room)
                        {
                            incoming[j].push(i);
                        }
                    }
                }
            }
        }
        Self {
            nodes,
            incoming,
            clearance,
            room,
        }
    }
    fn waypoint(
        &self,
        world: &CollisionWorld,
        from: Vec3,
        target: Vec3,
        bodies: &[BodyObstacle],
    ) -> Option<Vec3> {
        if self
            .room
            .is_some_and(|r| !r.contains(from) || !r.contains(target))
        {
            return None;
        }
        let mut goals: Vec<_> = self
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                p.filter(|p| p.xz().distance_squared(target.xz()) <= LINK * LINK)
                    .map(|p| (i, p, p.distance_squared(target)))
            })
            .collect();
        goals.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        let mut distances = vec![f32::INFINITY; self.nodes.len()];
        let mut next = vec![None; self.nodes.len()];
        // All costs are finite nonnegative floats, whose bit order matches numeric order.
        let mut queue = BinaryHeap::new();
        for (goal, point, _) in goals {
            if self.room.is_none_or(|r| r.contains_segment(point, target))
                && walkable_with_clearance(world, point, target, bodies, self.clearance, self.room)
            {
                let cost = point.xz().distance(target.xz());
                distances[goal] = cost;
                queue.push(Reverse((cost.to_bits(), goal)));
            }
        }
        while let Some(Reverse((bits, node))) = queue.pop() {
            let cost = f32::from_bits(bits);
            if cost != distances[node] {
                continue;
            }
            for &previous in &self.incoming[node] {
                let edge = self.nodes[node]
                    .unwrap()
                    .xz()
                    .distance(self.nodes[previous].unwrap().xz());
                let candidate = cost + edge;
                if candidate < distances[previous] {
                    distances[previous] = candidate;
                    next[previous] = Some(node);
                    queue.push(Reverse((candidate.to_bits(), previous)));
                }
            }
        }
        let mut candidates: Vec<_> = self
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let p = (*p)?;
                let distance = from.xz().distance(p.xz());
                (distance <= LINK && distances[i].is_finite()).then_some((
                    i,
                    p,
                    distance + distances[i],
                ))
            })
            .collect();
        candidates.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        let (node, point, _) = candidates.into_iter().find(|(_, p, _)| {
            self.room.is_none_or(|r| r.contains_segment(from, *p))
                && walkable_with_clearance(world, from, *p, bodies, self.clearance, self.room)
        })?;
        let forward = next[node].and_then(|i| self.nodes[i]).unwrap_or(target);
        // A goal connector must continue to the target instead of repeatedly returning to its graph node.
        // Other shortcuts are safe only after validating the actor's actual position.
        if self.room.is_none_or(|r| r.contains_segment(from, forward))
            && walkable_with_clearance(world, from, forward, bodies, self.clearance, self.room)
        {
            Some(forward)
        } else {
            Some(point)
        }
    }
}

/// The floor a walker reaches from a spot: the cells of a 2 m grid laid
/// from it, each grounded on the collision floor near the level of the
/// cell it is reached from (cells over one another are kept apart by
/// height), each step checked with the walking physics, with the walked
/// distance to each ([`Reach::distance_to`]). Built by [`Reach::from`].
pub struct Reach {
    nodes: Vec<(Vec3, f32)>,
    cells: std::collections::HashMap<(i32, i32), Vec<usize>>,
    origin: Vec2,
}

impl Reach {
    /// Fills the floor from `from` (feet on the floor) out to `limit`
    /// metres walked, or `budget` cells, whichever comes first.
    pub fn from(world: &CollisionWorld, from: Vec3, limit: f32, budget: usize) -> Self {
        Self::until(world, from, &[], limit, budget)
    }

    /// As [`Reach::from`], stopping early once every one of `goals` is
    /// reached ([`Reach::distance_to`]; checked every 256 cells taken),
    /// when there are any.
    pub fn until(
        world: &CollisionWorld,
        from: Vec3,
        goals: &[Vec3],
        limit: f32,
        budget: usize,
    ) -> Self {
        Self::around(world, from, &[], goals, limit, budget)
    }

    /// As [`Reach::until`], each step also meeting `bodies` as the walking
    /// physics meets them (a closed doorway's obstacles).
    pub fn around(
        world: &CollisionWorld,
        from: Vec3,
        bodies: &[BodyObstacle],
        goals: &[Vec3],
        limit: f32,
        budget: usize,
    ) -> Self {
        let mut reach = Self {
            nodes: vec![(from, 0.)],
            cells: std::collections::HashMap::from([((0, 0), vec![0])]),
            origin: from.xz(),
        };
        let mut open = BinaryHeap::from([Reverse((0f32.to_bits(), (0i32, 0i32), 0usize))]);
        let mut popped = 0usize;
        while let Some(Reverse((bits, k, i))) = open.pop() {
            let cost = f32::from_bits(bits);
            let here = reach.nodes[i].0;
            if cost > reach.nodes[i].1 || reach.nodes.len() >= budget {
                continue;
            }
            popped += 1;
            if !goals.is_empty()
                && popped.is_multiple_of(256)
                && goals.iter().all(|g| reach.distance_to(*g).is_some())
            {
                break;
            }
            for (dx, dz) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (1, -1),
                (-1, 1),
                (-1, -1),
            ] {
                let n = (k.0 + dx, k.1 + dz);
                let xz = reach.origin + Vec2::new(n.0 as f32, n.1 as f32) * CELL;
                let Some(ground) = world.ground(xz, here.y + 1.6) else {
                    continue;
                };
                let at = Vec3::new(xz.x, ground.height, xz.y);
                let candidate = cost + here.distance(at);
                if candidate > limit {
                    continue;
                }
                let known = reach.cells.get(&n).and_then(|v| {
                    v.iter()
                        .copied()
                        .find(|&j| (reach.nodes[j].0.y - at.y).abs() < 1.)
                });
                if known.is_some_and(|j| reach.nodes[j].1 <= candidate) {
                    continue;
                }
                if !world.can_stand(at, 0.3)
                    || bodies.iter().any(|b| b.blocks(at))
                    || !walkable_with_clearance(world, here, at, bodies, 0.5, None)
                {
                    continue;
                }
                let j = match known {
                    Some(j) => {
                        reach.nodes[j] = (at, candidate);
                        j
                    }
                    None => {
                        reach.nodes.push((at, candidate));
                        let j = reach.nodes.len() - 1;
                        reach.cells.entry(n).or_default().push(j);
                        j
                    }
                };
                open.push(Reverse((candidate.to_bits(), n, j)));
            }
        }
        reach
    }

    /// Each cell reached (its feet) with its walked distance, in the order
    /// reached.
    pub fn cells(&self) -> impl Iterator<Item = (Vec3, f32)> + '_ {
        self.nodes.iter().copied()
    }

    /// The cells reached.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Never empty: the spot it was filled from is its first cell.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The walked distance to `to`: the least, over the cells reached
    /// within 3 m across and 3 m up or down of it, of the cell's distance
    /// and the straight way on from it (a monster there is within reach).
    pub fn distance_to(&self, to: Vec3) -> Option<f32> {
        let d = (to.xz() - self.origin) / CELL;
        let (x, z) = (d.x.round() as i32, d.y.round() as i32);
        (x - 1..=x + 1)
            .flat_map(|i| (z - 1..=z + 1).map(move |j| (i, j)))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .map(|&i| self.nodes[i])
            .filter(|(p, _)| p.xz().distance(to.xz()) <= CELL * 1.5 && (p.y - to.y).abs() <= 3.)
            .map(|(p, c)| c + p.distance(to))
            .min_by(f32::total_cmp)
    }
}

#[cfg(test)]
fn walkable(world: &CollisionWorld, from: Vec3, to: Vec3, bodies: &[BodyObstacle]) -> bool {
    walkable_with_clearance(world, from, to, bodies, 0.5, None)
}
fn walkable_with_clearance(
    world: &CollisionWorld,
    from: Vec3,
    to: Vec3,
    bodies: &[BodyObstacle],
    clearance: f32,
    room: Option<crate::battle_group::room::Room>,
) -> bool {
    if room.is_some_and(|r| !r.contains_segment(from, to)) {
        return false;
    }
    let delta = to.xz() - from.xz();
    let distance = delta.length();
    if distance < 0.01 {
        return (to.y - from.y).abs() < 0.05;
    }
    [0.025, 2.8 / 60., 4. / 60.].into_iter().all(|stride| {
        let mut actor = Player::new(from);
        let budget = (distance / stride).ceil() as usize + 2;
        for _ in 0..budget {
            let delta = to.xz() - actor.position.xz();
            let remaining = delta.length();
            if remaining < 0.001 {
                return actor.position.distance(to) < 0.05;
            }
            let direction = delta / remaining;
            let step = remaining.min(stride);
            let expected = actor.position.xz() + direction * step;
            let before = actor.position;
            actor.tick_grounded_with_clearance(
                world,
                Vec2::new(delta.x, -delta.y),
                0.,
                step / 4.,
                bodies,
                clearance,
            );
            if actor.position.xz().distance(expected) > 0.0001
                || room.is_some_and(|r| !r.contains_segment(before, actor.position))
            {
                return false;
            }
        }
        actor.position.distance(to) < 0.05
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The floor walked from a spot: across its own floor, measured by the
    /// walk; not across a gap with no floor, nor over a wall; stopped early
    /// once the goals are reached.
    #[test]
    fn reach_fills_the_floor_a_walker_takes() {
        let quad = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| {
            [
                [[x0, y, z0], [x0, y, z1], [x1, y, z1]],
                [[x0, y, z0], [x1, y, z1], [x1, y, z0]],
            ]
        };
        // Two floors 4 m apart, a third beyond a wall 3 m high.
        let mut triangles: Vec<[[f32; 3]; 3]> = Vec::new();
        triangles.extend(quad(0., 0., 100., 20., 0.));
        triangles.extend(quad(104., 0., 124., 20., 0.));
        triangles.extend(quad(0., 20., 100., 40., 0.));
        triangles.push([[0., 0., 20.], [0., 3., 20.], [100., 3., 20.]]);
        triangles.push([[0., 0., 20.], [100., 3., 20.], [100., 0., 20.]]);
        let world = CollisionWorld::new(triangles);
        let from = Vec3::new(2., 0., 2.);
        let reach = Reach::from(&world, from, 1000., 10_000);
        assert!(!reach.is_empty() && reach.len() > 300);
        let across = reach.distance_to(Vec3::new(18., 0., 2.)).unwrap();
        assert!((16. ..17.).contains(&across), "{across}");
        assert!(reach.distance_to(Vec3::new(110., 0., 10.)).is_none());
        assert!(reach.distance_to(Vec3::new(10., 0., 30.)).is_none());
        // Stopped early: the goal reached, not the whole floor.
        let goal = Vec3::new(6., 0., 2.);
        let early = Reach::until(&world, from, &[goal], 1000., 10_000);
        assert!(early.distance_to(goal).is_some());
        assert!(early.len() < reach.len());
        assert!(early.cells().all(|(p, d)| d >= 0. && p.y == 0.));
    }

    #[test]
    fn saintly_navigation_detours_when_walk_physics_would_cross_the_floor_band() {
        use crate::battle_group::room;
        let area = room::fixture_area();
        let bounds = room::Room::load(room::SAINTLY, &area).unwrap();
        // Legal endpoints have a straight segment within the room. A low,
        // physically climbable strip briefly takes actual feet above its band.
        let world = Arc::new(CollisionWorld::new([
            [
                [-200., -54.1, -260.],
                [200., -54.1, 220.],
                [200., -54.1, -260.],
            ],
            [
                [-200., -54.1, -260.],
                [-200., -54.1, 220.],
                [200., -54.1, 220.],
            ],
            [
                [-144., -53.8, -222.],
                [-142., -53.8, -218.],
                [-142., -53.8, -222.],
            ],
            [
                [-144., -53.8, -222.],
                [-144., -53.8, -218.],
                [-142., -53.8, -218.],
            ],
        ]));
        let from = Vec3::new(-147., -54.1, -220.);
        let to = Vec3::new(-139., -54.1, -220.);
        assert!(bounds.contains_segment(from, to));
        assert!(walkable_with_clearance(&world, from, to, &[], 0.6, None));
        assert!(!walkable_with_clearance(
            &world,
            from,
            to,
            &[],
            0.6,
            Some(bounds)
        ));
        let mut nav = Navigator::new(world.clone(), from, vec![]);
        nav.set_room(Some(bounds));
        let mut actor = Player::new(from);
        for _ in 0..800 {
            if actor.position.distance(to) < 0.05 {
                return;
            }
            let waypoint = nav
                .waypoint(actor.position, to)
                .expect("a legal detour exists");
            let delta = (waypoint - actor.position).xz();
            let before = actor.position;
            actor.tick_grounded_with_clearance(
                &world,
                Vec2::new(delta.x, -delta.y),
                0.,
                delta.length().min(2.8 / 60.) / 4.,
                &[],
                0.6,
            );
            assert!(
                bounds.contains_segment(before, actor.position),
                "walk escaped to {:?}",
                actor.position
            );
        }
        panic!("floor-band detour stalled at {:?}", actor.position);
    }

    #[test]
    fn saintly_navigation_uses_lower_room_floor_beneath_an_excluded_upper_surface() {
        use crate::battle_group::room;
        let area = room::fixture_area();
        let bounds = room::Room::load(room::SAINTLY, &area).unwrap();
        let world = Arc::new(CollisionWorld::new([-56., -50.].into_iter().flat_map(
            |y| {
                [
                    [[-200., y, -260.], [200., y, 220.], [200., y, -260.]],
                    [[-200., y, -260.], [-200., y, 220.], [200., y, 220.]],
                ]
            },
        )));
        let home = area.actor(0x01092009).unwrap().home;
        assert!(world.can_stand(home, 0.3));
        assert_eq!(world.ground(home.xz(), home.y + 8.).unwrap().height, -50.);
        assert_eq!(
            world
                .ground(home.xz(), bounds.floor_ceiling())
                .unwrap()
                .height,
            -56.
        );
        let mut nav = Navigator::new(world, home, vec![]);
        // Legacy graph construction still selects the upper surface below its
        // original home+8 ceiling, and can navigate that supported surface.
        assert!(nav
            .waypoint(home.with_y(-50.), (home + Vec3::X * 5.).with_y(-50.))
            .is_some());
        assert!(nav
            .graph
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .flatten()
            .all(|p| p.y == -50.));
        let entry = Vec3::new(-141., -56., -204.);
        assert!(nav.room_connected(bounds, entry));
        assert!(nav
            .graph
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .flatten()
            .all(|p| p.y == -56.));
        assert!(nav.waypoint(home, entry).is_some());
        assert!(nav.waypoint(home, entry.with_y(-50.)).is_none());
    }

    #[test]
    fn saintly_navigation_rebuilds_domains_and_clips_goal_connectors() {
        use crate::battle_group::room;
        let area = room::fixture_area();
        let bounds = room::Room::load(room::SAINTLY, &area).unwrap();
        let world = Arc::new(room::fixture_world());
        let home = area.actor(0x01092009).unwrap().home;
        let legal = Vec3::new(-141., -56., -204.);
        let mut nav = Navigator::new(world, home, vec![]);
        assert!(nav.waypoint(home, legal).is_none());
        assert!(nav.room_connected(bounds, legal));
        assert!(nav.waypoint(home, legal).is_some());
        for outside in [
            Vec3::new(3., -56., 10.),
            Vec3::new(180., -56., 175.),
            legal + Vec3::Y * 6.,
        ] {
            assert!(nav.waypoint(home, outside).is_none());
        }
        // Both endpoints are inside different lobes; their straight connector
        // crosses outside the union. The graph must return a contained detour.
        let from = Vec3::new(-166., -56., -214.);
        let to = Vec3::new(-161., -56., -235.);
        assert!(bounds.contains(from) && bounds.contains(to));
        assert!(!bounds.contains_segment(from, to));
        let waypoint = nav.waypoint(from, to).unwrap();
        assert_ne!(waypoint, to);
        assert!(bounds.contains_segment(from, waypoint));
        nav.set_room(None);
        assert!(nav.waypoint(home, legal).is_none());
    }

    fn world(wall_end: f32) -> Arc<CollisionWorld> {
        Arc::new(CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
            [[0., 0., -wall_end], [0., 3., -wall_end], [0., 3., wall_end]],
            [[0., 0., -wall_end], [0., 3., wall_end], [0., 0., wall_end]],
        ]))
    }
    #[test]
    fn grounded_route_goes_around_wall_and_rebuilt_graph_matches_each_step() {
        let world = world(3.);
        let home = Vec3::new(-4., 0., 0.);
        let target = Vec3::new(4., 0., 0.);
        assert!(!walkable(&world, home, target, &[]));
        let mut nav = Navigator::new(world.clone(), home, vec![]);
        let mut actor = Player::new(home);
        let mut detour = false;
        for tick in 0..1200 {
            if actor.position.distance(target) < 0.2 {
                break;
            }
            let waypoint = nav.waypoint(actor.position, target).unwrap();
            if tick % 120 == 0 {
                let mut fresh = Navigator::new(world.clone(), home, vec![]);
                assert_eq!(fresh.waypoint(actor.position, target), Some(waypoint));
            }
            let delta = (waypoint - actor.position).xz();
            actor.tick(&world, Vec2::new(delta.x, -delta.y), 0., 1. / 60.);
            assert!(world.can_stand(actor.position, 0.3));
            detour |= actor.position.z.abs() > 3.3;
        }
        assert!(detour);
        assert!(
            actor.position.distance(target) < 0.2,
            "stalled at {:?}",
            actor.position
        );
    }
    #[test]
    fn final_goal_connector_does_not_bounce_back_to_boundary_node() {
        let world = world(3.);
        let home = Vec3::new(-4., 0., 0.);
        let target = Vec3::new(13., 0., 0.); // Beyond grid, reachable through its boundary connector.
        let mut nav = Navigator::new(world.clone(), home, vec![]);
        let mut actor = Player::new(Vec3::new(12., 0., 0.));
        for _ in 0..60 {
            let waypoint = nav.waypoint(actor.position, target).unwrap();
            let d = (waypoint - actor.position).xz();
            actor.tick(
                &world,
                Vec2::new(d.x, -d.y),
                0.,
                (1f32 / 60.).min(d.length() / 4.),
            );
        }
        assert!(actor.position.distance(target) < 0.01);
    }
    #[test]
    fn unsupported_gaps_and_asymmetric_steps_are_checked_with_walking_physics() {
        let floor = |left: f32, right: f32, y: f32| {
            [
                [[left, y, -20.], [right, y, 20.], [right, y, -20.]],
                [[left, y, -20.], [left, y, 20.], [right, y, 20.]],
            ]
        };
        let low = Vec3::NEG_X * 2.;
        let high = Vec3::new(2., 0.8, 0.);
        let steps = Arc::new(CollisionWorld::new(
            floor(-20., 0., 0.).into_iter().chain(floor(0., 20., 0.8)),
        ));
        assert!(!walkable(&steps, low, high, &[]));
        assert!(walkable(&steps, high, low, &[]));
        assert!(Navigator::new(steps.clone(), low, vec![])
            .waypoint(low, high)
            .is_none());
        assert!(Navigator::new(steps.clone(), high, vec![])
            .waypoint(high, low)
            .is_some());
        let gap = Arc::new(CollisionWorld::new(
            floor(-20., -0.5, 0.).into_iter().chain(floor(0.5, 20., 0.)),
        ));
        assert!(!walkable(&gap, low, Vec3::X * 2., &[]));
        assert!(Navigator::new(gap.clone(), low, vec![])
            .waypoint(low, Vec3::X * 2.)
            .is_none());
    }
    #[test]
    fn disconnected_wall_and_static_bodies_do_not_create_illegal_edges() {
        let world = world(20.);
        let home = Vec3::new(-4., 0., 0.);
        assert!(Navigator::new(world.clone(), home, vec![])
            .waypoint(home, Vec3::X * 4.)
            .is_none());
        let body = BodyObstacle {
            feet: home + Vec3::X,
            radius: 0.3,
            height: 1.8,
        };
        assert!(!walkable(&world, home, home + Vec3::X * 2., &[body]));
        assert!(Navigator::new(world.clone(), home, vec![])
            .waypoint(home, Vec3::X * 40.)
            .is_none());
    }

    /// re834: a detour round a 24 m wall (its ends farther than the 16 m
    /// graph reaches from the walker) walks round an end; every leg is
    /// walkable and the way ends at the goal; a goal inside a closed box
    /// has none.
    #[test]
    fn detour_walks_round_a_long_wall_and_refuses_a_closed_box() {
        let world = Arc::new(CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            [[0., 0., -12.], [0., 3., -12.], [0., 3., 12.]],
            [[0., 0., -12.], [0., 3., 12.], [0., 0., 12.]],
        ]));
        let (from, to) = (Vec3::new(-3., 0., 1.), Vec3::new(3., 0., 1.));
        assert!(!walkable(&world, from, to, &[]));
        let started = std::time::Instant::now();
        let path = detour(&world, from, to, &[]).expect("a way round");
        assert!(
            started.elapsed().as_secs_f32() < 5.,
            "{:?}",
            started.elapsed()
        );
        assert!(path.last().unwrap().distance(to) < 0.1, "{path:?}");
        assert!(
            path.iter().any(|p| p.z.abs() > 12.),
            "round an end: {path:?}"
        );
        let mut at = from;
        for p in &path {
            assert!(walkable(&world, at, *p, &[]), "{at} -> {p}");
            at = *p;
        }
        // The cached walk: waypoints in order, the same while the goal stays.
        let mut nav = Navigator::new(world.clone(), from, vec![]);
        let first = nav.detour_waypoint(from, to, &[]).unwrap();
        assert_eq!(first, path[0]);
        assert!(nav.detouring());
        assert_eq!(nav.detour_waypoint(from, to + Vec3::X, &[]), Some(first));
        // A goal walled in on every side.
        let boxed = Arc::new(CollisionWorld::new(
            [
                [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
                [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            ]
            .into_iter()
            .chain(
                [(-1f32, 0f32), (1., 0.), (0., -1.), (0., 1.)]
                    .into_iter()
                    .flat_map(|(dx, dz)| {
                        let c = Vec3::new(10. + dx * 2., 0., dz * 2.);
                        let side = Vec3::new(dz.abs() * 2., 0., dx.abs() * 2.);
                        let (a, b) = (c - side, c + side);
                        [
                            [[a.x, 0., a.z], [a.x, 3., a.z], [b.x, 3., b.z]],
                            [[a.x, 0., a.z], [b.x, 3., b.z], [b.x, 0., b.z]],
                        ]
                    }),
            ),
        ));
        assert!(detour(&boxed, Vec3::new(0., 0., 0.), Vec3::new(10., 0., 0.), &[]).is_none());
    }
}
