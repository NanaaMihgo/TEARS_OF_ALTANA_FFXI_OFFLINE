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
    /// The search for a detour under way ([`DETOUR_WORK`]).
    search: Option<Arc<Search>>,
    /// re834: ticks the walker's straight step has been blocked.
    pub(crate) stalled: u16,
    /// Ticks a pursuer has not moved at all.
    pub(crate) held: u16,
    /// Ticks it has got no farther than a few steps from one place
    /// ([`Self::gets_nowhere`]), and that place.
    pub(crate) lost: u16,
    lost_at: Vec3,
    /// An alter ego on its way through an object: where it went in and the
    /// far side it comes out at (`trust_movement::far_side`).
    pub(crate) through: Option<(Vec3, Vec3)>,
    /// Ticks the walker has been on its way home (`area_motion`).
    pub(crate) returning: u16,
    /// The world clock this tick (`area_motion` times a pursuer's looks by
    /// it, so a restored fight goes on exactly); none outside a session.
    pub(crate) clock: Option<u64>,
}

/// re834: the detour search's cell, reach and work bound.
const DETOUR_CELL: f32 = 1.5;
const DETOUR_REACH: i32 = 28;
const DETOUR_EXPANSIONS: usize = 600;

/// ENGINE: the work ([`Search::go_on`]) all the walkers of one kind may
/// put into their searches in one tick. A whole search takes many times as
/// long as a tick has, above all where there is no way; spread like this it
/// is over within a second and never holds the world up.
pub(crate) const DETOUR_WORK: usize = 12;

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
    let mut work = usize::MAX;
    Search::new(from, to, bodies.to_vec())
        .go_on(world, &mut work)
        .expect("a search without a limit ends")
}

type Key = (i32, i32);
/// [`detour`]'s search, which can be left and gone on with.
#[derive(Clone)]
struct Search {
    from: Vec3,
    to: Vec3,
    bodies: Vec<BodyObstacle>,
    /// Each cell's floor, the way walked to it and the cell before it.
    cells: std::collections::HashMap<Key, (Vec3, f32, Option<Key>)>,
    open: BinaryHeap<Reverse<(u32, Key)>>,
    expansions: usize,
    /// The way found, and how much of it has been straightened.
    path: Option<Vec<Vec3>>,
    next: usize,
    smooth: Vec<Vec3>,
}

impl Search {
    fn new(from: Vec3, to: Vec3, bodies: Vec<BodyObstacle>) -> Self {
        let mut search = Self {
            from,
            to,
            bodies,
            cells: Default::default(),
            open: Default::default(),
            expansions: 0,
            path: None,
            next: 0,
            smooth: Vec::new(),
        };
        let goal = search.key_of(to);
        if goal.0.abs() <= DETOUR_REACH && goal.1.abs() <= DETOUR_REACH {
            search.cells.insert((0, 0), (from, 0., None));
            search
                .open
                .push(Reverse((search.left(from).to_bits(), (0, 0))));
        }
        search
    }
    fn key_of(&self, p: Vec3) -> Key {
        let d = (p.xz() - self.from.xz()) / DETOUR_CELL;
        (d.x.round() as i32, d.y.round() as i32)
    }
    fn left(&self, p: Vec3) -> f32 {
        p.xz().distance(self.to.xz()) + (p.y - self.to.y).abs()
    }
    /// Search on while `work` lasts (one for a cell, one for a waypoint
    /// straightened): the way or that there is none, or `None` for not done.
    fn go_on(&mut self, world: &CollisionWorld, work: &mut usize) -> Option<Option<Vec<Vec3>>> {
        while *work > 0 {
            *work -= 1;
            if self.path.is_some() {
                if self.straighten(world) {
                    return Some(Some(std::mem::take(&mut self.smooth)));
                }
                continue;
            }
            let Some(Reverse((_, k))) = self.open.pop() else {
                return Some(None);
            };
            let (here, g, _) = self.cells[&k];
            if here.xz().distance(self.to.xz()) <= DETOUR_CELL && (here.y - self.to.y).abs() < 1.5 {
                if k == (0, 0) {
                    return Some(None);
                }
                self.path = Some(self.way_to(world, k));
                continue;
            }
            self.expansions += 1;
            if self.expansions > DETOUR_EXPANSIONS {
                return Some(None);
            }
            self.expand(world, k, here, g);
        }
        None
    }
    fn expand(&mut self, world: &CollisionWorld, k: Key, here: Vec3, g: f32) {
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
            let xz = self.from.xz() + Vec2::new(n.0 as f32, n.1 as f32) * DETOUR_CELL;
            let Some(ground) = world.ground(xz, here.y + 1.6) else {
                continue;
            };
            let at = Vec3::new(xz.x, ground.height, xz.y);
            let step = here.xz().distance(xz) + (at.y - here.y).abs() * 0.5;
            let candidate = g + step;
            if self.cells.get(&n).is_some_and(|c| c.1 <= candidate) {
                continue;
            }
            if !world.can_stand_with_clearance(at, 0.3, 0.5)
                || self.bodies.iter().any(|b| b.blocks(at))
                || !walkable_with_clearance(world, here, at, &self.bodies, 0.5, None)
            {
                continue;
            }
            self.cells.insert(n, (at, candidate, Some(k)));
            self.open
                .push(Reverse(((candidate + self.left(at)).to_bits(), n)));
        }
    }
    /// The cells walked to `k`, and the goal itself where `k` walks to it.
    fn way_to(&self, world: &CollisionWorld, k: Key) -> Vec<Vec3> {
        let mut path = Vec::new();
        let mut at = Some(k);
        while let Some((feet, _, back)) = at.filter(|k| *k != (0, 0)).map(|k| self.cells[&k]) {
            path.push(feet);
            at = back;
        }
        path.reverse();
        let last = path[path.len() - 1];
        if last.xz().distance(self.to.xz()) > 0.05
            && walkable_with_clearance(world, last, self.to, &self.bodies, 0.5, None)
        {
            path.push(self.to);
        }
        path
    }
    /// Drop the waypoints a straight walk from the last kept one already
    /// passes (fewer turns); true at the end of the way.
    fn straighten(&mut self, world: &CollisionWorld) -> bool {
        let path = self.path.as_deref().unwrap_or_default();
        let i = self.next;
        if i >= path.len() {
            return true;
        }
        let at = self.smooth.last().copied().unwrap_or(self.from);
        let mut j = (i + 8).min(path.len() - 1);
        while j > i && !walkable_with_clearance(world, at, path[j], &self.bodies, 0.5, None) {
            j -= 1;
        }
        self.smooth.push(path[j]);
        self.next = j + 1;
        self.next >= path.len()
    }
}

impl Navigator {
    /// ENGINE-AUTHORED: a pursuer out of its target's reach stands at `at`
    /// this tick. Shuffling about in one place gets it nowhere: along an edge
    /// a body may slide to and fro for ever.
    pub(crate) fn gets_nowhere(&mut self, at: Vec3) {
        const STEPS: f32 = 4.;
        if self.lost_at.distance(at) > STEPS {
            (self.lost, self.lost_at) = (0, at);
        } else {
            self.lost = self.lost.saturating_add(1);
        }
    }
    /// It is where it wants to be.
    pub(crate) fn arrives(&mut self) {
        (self.stalled, self.held, self.lost) = (0, 0, 0);
    }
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
            search: None,
            stalled: 0,
            held: 0,
            lost: 0,
            lost_at: home,
            through: None,
            returning: 0,
            clock: None,
        }
    }
    /// re834: the next waypoint of a detour from `from` round the obstacles
    /// to `to` ([`detour`]), found for a goal within 2.5 of `to`. While `to`
    /// moves on, the walker keeps to the way it has until the next one is
    /// found: `work` is what is left of the tick's [`DETOUR_WORK`]. After a
    /// failed search it waits two seconds before another, or half a second
    /// where `to` has moved on.
    pub(crate) fn detour_waypoint(
        &mut self,
        from: Vec3,
        to: Vec3,
        bodies: &[BodyObstacle],
        work: &mut usize,
    ) -> Option<Vec3> {
        const NEAR: f32 = 2.5;
        const FAR: f32 = 12.;
        const WAIT: u16 = 120;
        const WAIT_MOVED: u16 = 30;
        let mut onward = None;
        if let Some((goal, path)) = self.detour.as_mut() {
            while path.len() > 1 && path[0].xz().distance(from.xz()) < 0.6 {
                path.remove(0);
            }
            onward = path
                .first()
                .copied()
                .filter(|p| p.xz().distance(from.xz()) >= 0.6);
            if onward.is_none() {
                self.detour = None;
            } else if goal.distance(to) <= NEAR {
                self.search = None;
                return onward;
            }
        }
        if let Some((goal, wait)) = self.detour_failed.as_mut() {
            *wait = wait.saturating_sub(1);
            if *wait > WAIT - WAIT_MOVED || goal.distance(to) <= NEAR && *wait > 0 {
                return onward;
            }
            self.detour_failed = None;
        }
        // One left lying while the walker or its goal went elsewhere.
        if self
            .search
            .as_ref()
            .is_some_and(|s| s.from.distance(from) > FAR || s.to.distance(to) > FAR)
        {
            self.search = None;
        }
        let search = self
            .search
            .get_or_insert_with(|| Arc::new(Search::new(from, to, bodies.to_vec())));
        if *work == 0 {
            return onward;
        }
        let Some(found) = Arc::make_mut(search).go_on(&self.world, work) else {
            return onward;
        };
        let (began, goal) = (search.from, search.to);
        self.search = None;
        let Some(mut path) = found.filter(|p| !p.is_empty()) else {
            self.detour = None;
            self.detour_failed = Some((goal, WAIT));
            return None;
        };
        // It may have walked on meanwhile: back to where the way begins,
        // unless it can join the way from here.
        if from.xz().distance(began.xz()) > 0.1
            && !walkable_with_clearance(&self.world, from, path[0], bodies, 0.5, None)
        {
            path.insert(0, began);
        }
        let first = path[0];
        self.detour = Some((goal, path));
        Some(first)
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
    // Incoming edges allow distance-to-goal search with asymmetric step/drop
    // rules. Each node's are walked when a search first comes to it: a
    // companion on the move leaves most of its graph unasked.
    incoming: Vec<std::sync::OnceLock<Vec<usize>>>,
    side: usize,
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
        let incoming = vec![std::sync::OnceLock::new(); nodes.len()];
        Self {
            nodes,
            incoming,
            side,
            clearance,
            room,
        }
    }
    /// The nodes one walks to node `j` from, in order.
    fn incoming(&self, world: &CollisionWorld, bodies: &[BodyObstacle], j: usize) -> &[usize] {
        self.incoming[j].get_or_init(|| {
            let Some(to) = self.nodes[j] else {
                return Vec::new();
            };
            let side = self.side as isize;
            let (x, z) = ((j % self.side) as isize, (j / self.side) as isize);
            let mut found = Vec::new();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let (x, z) = (x + dx, z + dz);
                    if (dx == 0 && dz == 0) || !(0..side).contains(&x) || !(0..side).contains(&z) {
                        continue;
                    }
                    let i = (z * side + x) as usize;
                    let Some(from) = self.nodes[i] else { continue };
                    if self.room.is_none_or(|r| r.contains_segment(from, to))
                        && walkable_with_clearance(
                            world,
                            from,
                            to,
                            bodies,
                            self.clearance,
                            self.room,
                        )
                    {
                        found.push(i);
                    }
                }
            }
            found
        })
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
        // The walker's own nodes, best first by the whole way over each; the
        // first it can walk to is taken. The search from the goal goes no
        // further than it takes to know that one: a node not come to yet is
        // at least as far as the queue's nearest.
        let mut starts: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
        let (node, point) = 'found: loop {
            let ahead = queue.peek().map(|Reverse((bits, _))| f32::from_bits(*bits));
            while let Some(Reverse((bits, i))) = starts.peek().copied() {
                if ahead.is_some_and(|a| f32::from_bits(bits) >= a) {
                    break;
                }
                starts.pop();
                let p = self.nodes[i].unwrap();
                if self.room.is_none_or(|r| r.contains_segment(from, p))
                    && walkable_with_clearance(world, from, p, bodies, self.clearance, self.room)
                {
                    break 'found (i, p);
                }
            }
            let Reverse((bits, node)) = queue.pop()?;
            let cost = f32::from_bits(bits);
            if cost != distances[node] {
                continue;
            }
            let here = self.nodes[node].unwrap();
            let distance = from.xz().distance(here.xz());
            if distance <= LINK {
                starts.push(Reverse(((distance + cost).to_bits(), node)));
            }
            for &previous in self.incoming(world, bodies, node) {
                let edge = here.xz().distance(self.nodes[previous].unwrap().xz());
                let candidate = cost + edge;
                if candidate < distances[previous] {
                    distances[previous] = candidate;
                    next[previous] = Some(node);
                    queue.push(Reverse((candidate.to_bits(), previous)));
                }
            }
        };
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
    /// Each node's predecessor on its walked way (the first node's is
    /// itself).
    back: Vec<usize>,
    /// Each node reached by the player's body run (a drop, which may not
    /// be walked back).
    ran: Vec<bool>,
    cells: std::collections::HashMap<(i32, i32), Vec<usize>>,
    origin: Vec2,
    /// The grid's cell, metres across.
    size: f32,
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
        Self::fill(world, from, bodies, goals, (limit, budget), None, None)
    }

    /// The floor the character reaches from `from` by its own movement,
    /// on a grid `cell` metres across. A step to the next cell is the
    /// straight walking-physics step where that takes it; where the step
    /// rises [`CLIMB_FROM`] or more, the player's body
    /// (`collision::Rules::ORIGINAL`, at the original running speed,
    /// meeting `bodies`) must also arrive; where the straight step fails
    /// and the floor beyond lies [`DROP_FROM`] or more below (or, over a
    /// gap with no floor, the floor a cell or two further on), the
    /// player's body is run toward it, and where it falls and lands it reaches its
    /// landing (a drop, taken one way; its distances count each drop
    /// [`DROP_COST`] more). Finer than [`Reach::around`]'s 2 m
    /// grid, it finds the ways through strewn rubble that the character
    /// takes. Monsters and companions do not drop (their walking never
    /// leaves the floor): this is the character's reach.
    pub fn by_player(
        world: &CollisionWorld,
        from: Vec3,
        bodies: &[BodyObstacle],
        goals: &[Vec3],
        cell: f32,
        (limit, budget): (f32, usize),
    ) -> Self {
        Self::fill(
            world,
            from,
            bodies,
            goals,
            (limit, budget),
            Some(cell),
            None,
        )
    }

    /// [`Reach::by_player`] filled toward `to` alone: the cells nearer the
    /// straight line to it are taken first, so the fill stops sooner. Its
    /// way to `to` is still the shortest, but the other cells' distances
    /// are not their least and the fill holds only part of the reach.
    pub fn by_player_toward(
        world: &CollisionWorld,
        from: Vec3,
        to: Vec3,
        bodies: &[BodyObstacle],
        cell: f32,
        (limit, budget): (f32, usize),
    ) -> Self {
        Self::fill(
            world,
            from,
            bodies,
            &[to],
            (limit, budget),
            Some(cell),
            Some(to),
        )
    }

    /// The fill: [`CELL`] grid steps of the walking physics, or with
    /// `player` (its grid's cell) [`Reach::by_player`]'s steps; with
    /// `toward`, each cell is taken in the order of its distance plus the
    /// straight distance across on to `toward` (which never exceeds the
    /// way's).
    #[allow(clippy::too_many_arguments)]
    fn fill(
        world: &CollisionWorld,
        from: Vec3,
        bodies: &[BodyObstacle],
        goals: &[Vec3],
        (limit, budget): (f32, usize),
        player: Option<f32>,
        toward: Option<Vec3>,
    ) -> Self {
        let size = player.unwrap_or(CELL);
        let key = |at: Vec3, cost: f32| cost + toward.map_or(0., |t| at.xz().distance(t.xz()));
        let mut reach = Self {
            nodes: vec![(from, 0.)],
            back: vec![0],
            ran: vec![false],
            cells: std::collections::HashMap::from([((0, 0), vec![0])]),
            origin: from.xz(),
            size,
        };
        let first = key(from, 0.).to_bits();
        let mut open = BinaryHeap::from([Reverse((first, 0f32.to_bits(), (0i32, 0i32), 0usize))]);
        let mut popped = 0usize;
        while let Some(Reverse((_, bits, k, i))) = open.pop() {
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
                let mut n = (k.0 + dx, k.1 + dz);
                let xz = reach.origin + Vec2::new(n.0 as f32, n.1 as f32) * size;
                // No floor there (a gap, or a face too steep to stand on):
                // only the player's body, run off the edge, may go on.
                let ground = world.ground(xz, here.y + 1.6);
                if ground.is_none() && player.is_none() {
                    continue;
                }
                let floor = ground.map_or(f32::NEG_INFINITY, |g| g.height);
                let mut at = Vec3::new(xz.x, floor.max(here.y - 2. * DROP_FROM), xz.y);
                let mut ran = false;
                let mut candidate = cost + here.distance(at);
                if candidate > limit {
                    continue;
                }
                let known = |n: (i32, i32), at: Vec3| {
                    reach.cells.get(&n).and_then(|v| {
                        v.iter()
                            .copied()
                            .find(|&j| (reach.nodes[j].0.y - at.y).abs() < 1.)
                    })
                };
                if known(n, at).is_some_and(|j| reach.nodes[j].1 <= candidate) {
                    continue;
                }
                let straight = ground.is_some()
                    && world.can_stand(at, 0.3)
                    && !bodies.iter().any(|b| b.blocks(at))
                    && match player {
                        Some(_) => character_walks(world, here, at, bodies),
                        None => walkable_with_clearance(world, here, at, bodies, 0.5, None),
                    };
                if !straight {
                    // The character's step where the straight walking-physics
                    // step fails: the player's body run.
                    // Where the floor beyond lies DROP_FROM or more below;
                    // over a gap, the floor a cell or two further on and
                    // at most GAP_DROP below, with nothing across the way
                    // at the body's height (not a wall's far side).
                    let toward = match ground {
                        _ if player.is_none() => None,
                        Some(_) => (floor <= here.y - DROP_FROM).then_some(xz),
                        None => (2..=3)
                            .map(|k| here.xz() + (xz - here.xz()) * k as f32)
                            .find(|&on| {
                                world
                                    .ground(on, here.y - DROP_FROM)
                                    .is_some_and(|g| g.height >= here.y - GAP_DROP)
                            })
                            .filter(|on| {
                                let up = Vec3::Y;
                                let end = Vec3::new(on.x, here.y, on.y) + up;
                                world.segment_hit(here + up, end).is_none()
                            }),
                    };
                    let Some(end) = toward.and_then(|on| player_step(world, here, on, bodies))
                    else {
                        continue;
                    };
                    let d = (end.xz() - reach.origin) / size;
                    n = (d.x.round() as i32, d.y.round() as i32);
                    at = end;
                    ran = true;
                    candidate = cost + here.distance(at) + DROP_COST;
                    if candidate > limit
                        || known(n, at).is_some_and(|j| reach.nodes[j].1 <= candidate)
                    {
                        continue;
                    }
                }
                let j = match known(n, at) {
                    Some(j) => {
                        reach.nodes[j] = (at, candidate);
                        reach.back[j] = i;
                        reach.ran[j] = ran;
                        j
                    }
                    None => {
                        reach.nodes.push((at, candidate));
                        reach.back.push(i);
                        reach.ran.push(ran);
                        let j = reach.nodes.len() - 1;
                        reach.cells.entry(n).or_default().push(j);
                        j
                    }
                };
                open.push(Reverse((
                    key(at, candidate).to_bits(),
                    candidate.to_bits(),
                    n,
                    j,
                )));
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
        self.nearest(to).map(|(i, d)| self.nodes[i].1 + d)
    }

    /// The cell [`Reach::distance_to`] measures `to` from, and the
    /// straight way on from it.
    fn nearest(&self, to: Vec3) -> Option<(usize, f32)> {
        let d = (to.xz() - self.origin) / self.size;
        let (x, z) = (d.x.round() as i32, d.y.round() as i32);
        // The cells within 3 m across (one each way on the 2 m grid).
        let r = (CELL * 1.5 / self.size - 0.5).ceil() as i32;
        (x - r..=x + r)
            .flat_map(|i| (z - r..=z + r).map(move |j| (i, j)))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .map(|&i| (i, self.nodes[i].0))
            .filter(|(_, p)| p.xz().distance(to.xz()) <= CELL * 1.5 && (p.y - to.y).abs() <= 3.)
            .map(|(i, p)| (i, p.distance(to)))
            .min_by(|a, b| (self.nodes[a.0].1 + a.1).total_cmp(&(self.nodes[b.0].1 + b.1)))
    }

    /// The cells walked from the start to the cell nearest `to` (as
    /// [`Reach::distance_to`] measures it), in order, each step one the
    /// fill took (a walked step, or a drop of [`Reach::by_player`]).
    pub fn way_to(&self, to: Vec3) -> Option<Vec<Vec3>> {
        let (mut i, _) = self.nearest(to)?;
        let mut way = vec![self.nodes[i].0];
        while i != 0 {
            i = self.back[i];
            way.push(self.nodes[i].0);
        }
        way.reverse();
        Some(way)
    }

    /// Whether the character walks from `from` back to this fill's start:
    /// from `from` to a cell near it (within a cell across and 1 m up or
    /// down; the nearest first), then along that cell's way back, which
    /// takes no drop, each step reversed being one the character takes
    /// (the walking physics, and the player's body where it climbs). A
    /// cheap proof of the way back; `false` proves nothing.
    pub fn walks_back(&self, world: &CollisionWorld, from: Vec3, bodies: &[BodyObstacle]) -> bool {
        self.walks_between(world, from, bodies, false)
    }

    /// Whether the character walks from this fill's start to `to`: along
    /// the way to a cell near it (as [`Reach::walks_back`] chooses one),
    /// which takes no drop, each step one the character takes, then on to
    /// `to`. A cheap proof of the way there; `false` proves nothing.
    pub fn walks_to(&self, world: &CollisionWorld, to: Vec3, bodies: &[BodyObstacle]) -> bool {
        self.walks_between(world, to, bodies, true)
    }

    /// [`Reach::walks_back`] (`out` false) and [`Reach::walks_to`].
    fn walks_between(
        &self,
        world: &CollisionWorld,
        at: Vec3,
        bodies: &[BodyObstacle],
        out: bool,
    ) -> bool {
        let walks = |a: Vec3, b: Vec3| match out {
            true => character_walks(world, a, b, bodies),
            false => character_walks(world, b, a, bodies),
        };
        let d = (at.xz() - self.origin) / self.size;
        let (x, z) = (d.x.round() as i32, d.y.round() as i32);
        let mut near: Vec<usize> = (x - 1..=x + 1)
            .flat_map(|a| (z - 1..=z + 1).map(move |b| (a, b)))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .copied()
            .filter(|&i| (self.nodes[i].0.y - at.y).abs() < 1.)
            .collect();
        near.sort_by(|&a, &b| {
            let (a, b) = (self.nodes[a].0, self.nodes[b].0);
            a.distance(at).total_cmp(&b.distance(at))
        });
        near.into_iter().any(|mut i| {
            let end = self.nodes[i].0;
            if end.distance(at) >= 0.01 && !walks(end, at) {
                return false;
            }
            while i != 0 {
                let j = self.back[i];
                if self.ran[i] || !walks(self.nodes[j].0, self.nodes[i].0) {
                    return false;
                }
                i = j;
            }
            true
        })
    }

    /// The drops on [`Reach::way_to`]'s way to `to` (steps the player's
    /// body ran, [`Reach::by_player`]), each as the cell it was taken from
    /// and its landing, from the last back to the first.
    pub fn drops_to(&self, to: Vec3) -> Vec<(Vec3, Vec3)> {
        let mut drops = Vec::new();
        let Some((mut i, _)) = self.nearest(to) else {
            return drops;
        };
        while i != 0 {
            if self.ran[i] {
                drops.push((self.nodes[self.back[i]].0, self.nodes[i].0));
            }
            i = self.back[i];
        }
        drops
    }
}

/// The source of the code a [`Reach`] fill runs (this module, the
/// collision queries and the player's fall), for a cache of fills to key
/// on: a fill kept from other code is not this code's fill.
pub const REACH_CODE: [&str; 3] = [
    include_str!("navigation.rs"),
    include_str!("collision.rs"),
    include_str!("falling.rs"),
];

impl Reach {
    /// The fill as bytes ([`Reach::from_bytes`] reads them back): each
    /// cell's feet, distance, predecessor and whether it was a drop, then
    /// the grid's origin and cell size, little-endian.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.nodes.len() * 21 + 12);
        out.extend_from_slice(&(self.nodes.len() as u64).to_le_bytes());
        for (i, (at, d)) in self.nodes.iter().enumerate() {
            for v in [at.x, at.y, at.z, *d] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&(self.back[i] as u32).to_le_bytes());
            out.push(u8::from(self.ran[i]));
        }
        for v in [self.origin.x, self.origin.y, self.size] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    /// A fill [`Reach::to_bytes`] wrote, its grid rebuilt; `None` for
    /// bytes it did not write (short, long, or a predecessor out of range).
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (count, mut rest) = bytes.split_first_chunk::<8>()?;
        let count = usize::try_from(u64::from_le_bytes(*count)).ok()?;
        if count == 0 || rest.len() != count.checked_mul(21)?.checked_add(12)? {
            return None;
        }
        // The length was checked above, so every read is in range.
        fn f32s(n: usize, rest: &mut &[u8]) -> Vec<f32> {
            (0..n)
                .map(|_| {
                    let (v, r) = rest.split_first_chunk::<4>().unwrap();
                    *rest = r;
                    f32::from_le_bytes(*v)
                })
                .collect()
        }
        let (mut nodes, mut back, mut ran) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..count {
            let v = f32s(4, &mut rest);
            nodes.push((Vec3::new(v[0], v[1], v[2]), v[3]));
            let (b, r) = rest.split_first_chunk::<4>()?;
            let b = u32::from_le_bytes(*b) as usize;
            if b >= count {
                return None;
            }
            back.push(b);
            ran.push(r[0] != 0);
            rest = &r[1..];
        }
        let v = f32s(3, &mut rest);
        let (origin, size) = (Vec2::new(v[0], v[1]), v[2]);
        if size.is_nan() || size <= 0. {
            return None;
        }
        let mut cells: std::collections::HashMap<(i32, i32), Vec<usize>> =
            std::collections::HashMap::new();
        for (i, (at, _)) in nodes.iter().enumerate() {
            let d = (at.xz() - origin) / size;
            let k = (d.x.round() as i32, d.y.round() as i32);
            cells.entry(k).or_default().push(i);
        }
        Some(Self {
            nodes,
            back,
            ran,
            cells,
            origin,
            size,
        })
    }
}

/// [`Reach::by_player`]: the least the floor beyond a refused straight step
/// lies below the cell before the player's body is run toward it (a drop);
/// nearer floor is a step or a slope that the straight step judges.
pub const DROP_FROM: f32 = 0.6;

/// [`Reach::by_player`]: what a drop adds to the distance walked, so the
/// fill's ways keep to floor that can be walked back where they can (a
/// drop is taken where no walked way within this many metres more does).
pub const DROP_COST: f32 = 20.;

/// [`Reach::by_player`]: the most a floor beyond a gap (no floor to stand
/// on in the next cell) may lie below the cell for the player's body to
/// be run toward it. Deeper gaps are left out (a shaft or a chasm), which
/// keeps the fill's reach to the ways it can afford to try.
pub const GAP_DROP: f32 = 6.;

/// [`Reach::by_player`]: the least rise of a straight step that the
/// player's body must also climb ([`character_walks`]): more than one
/// step's height (the collision's 0.5 m) in a cell is a slope, or
/// several risers, that the walking physics may climb where the player's
/// body does not.
pub const CLIMB_FROM: f32 = 0.5;

/// A straight step the character takes: the walking physics takes it, and
/// where it rises [`CLIMB_FROM`] or more the player's body run from `here`
/// arrives at `to` too (the walking physics climbs, in small strides, steep
/// faces that the player's body meets as walls).
fn character_walks(world: &CollisionWorld, here: Vec3, to: Vec3, bodies: &[BodyObstacle]) -> bool {
    walkable_with_clearance(world, here, to, bodies, 0.5, None)
        && (to.y - here.y < CLIMB_FROM
            || player_step(world, here, to.xz(), bodies)
                .is_some_and(|end| end.xz().distance(to.xz()) < 0.05))
}

/// [`Reach::by_player`]'s step: the player's body (`collision::Rules::
/// ORIGINAL`) run from `here` toward `to` (slowing to arrive), for as long
/// as the way takes at running speed and two seconds more. Where it stands
/// on the floor at `to`, that spot; where it fell on the way and stands on
/// floor lower than `here` without arriving, its landing; else `None`
/// (stopped by a wall, an edge it does not leave, or a fall past the
/// recovery bound).
fn player_step(
    world: &CollisionWorld,
    here: Vec3,
    to: Vec2,
    bodies: &[BodyObstacle],
) -> Option<Vec3> {
    use crate::collision::{Rules, RUN_SPEED};
    use crate::falling::Motion;
    const DT: f32 = 1. / 60.;
    let mut body = Player::new(here);
    let mut fell = false;
    // Ticks without coming 1 cm nearer (a wall it slides along or meets).
    let (mut best, mut still) = (f32::INFINITY, 0);
    let ticks = (here.xz().distance(to) / RUN_SPEED / DT) as usize + 60;
    for _ in 0..ticks {
        let d = to - body.position.xz();
        if d.length() < 0.02 && body.motion == Motion::Grounded {
            return Some(body.position);
        }
        if d.length() < best - 0.01 {
            (best, still) = (d.length(), 0);
        } else if body.motion == Motion::Grounded {
            still += 1;
            if still >= 6 {
                break;
            }
        }
        let stride = (d.length() / (RUN_SPEED * DT)).min(1.);
        body.tick_with_rules(
            world,
            Vec2::Y,
            ((-d.x).atan2(-d.y), stride),
            DT,
            bodies,
            Rules::ORIGINAL,
        );
        match body.motion {
            Motion::Falling { .. } => fell = true,
            Motion::Recovering => return None,
            Motion::Grounded => {}
        }
    }
    (fell && body.motion == Motion::Grounded && body.position.y < here.y - 0.1)
        .then_some(body.position)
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
    // Over open floor every pose fits: only the steps are looked at.
    let clearance = if world.open_floor(from, to) {
        crate::collision::OPEN
    } else {
        clearance
    };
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

    /// A fill read back from its bytes answers as the fill did: its
    /// cells, distances, ways and drops; bytes it did not write are refused.
    #[test]
    fn a_reach_read_back_from_its_bytes_answers_alike() {
        let quad = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| {
            [
                [[x0, y, z0], [x0, y, z1], [x1, y, z1]],
                [[x0, y, z0], [x1, y, z1], [x1, y, z0]],
            ]
        };
        // An upper floor, a ledge 2 m high (its face both ways), a lower one.
        let mut triangles: Vec<[[f32; 3]; 3]> = Vec::new();
        triangles.extend(quad(0., 0., 10., 10., 2.));
        triangles.extend(quad(10., 0., 30., 10., 0.));
        for t in [
            [[10., 0., 0.], [10., 2., 0.], [10., 2., 10.]],
            [[10., 0., 0.], [10., 2., 10.], [10., 0., 10.]],
        ] {
            triangles.push(t);
            triangles.push([t[0], t[2], t[1]]);
        }
        let world = CollisionWorld::new(triangles);
        let (upper, lower) = (Vec3::new(2., 2., 5.), Vec3::new(25., 0., 5.));
        let reach = Reach::by_player(&world, upper, &[], &[], 1., (500., 50_000));
        assert!(!reach.drops_to(lower).is_empty());
        let bytes = reach.to_bytes();
        let back = Reach::from_bytes(&bytes).unwrap();
        assert_eq!(back.to_bytes(), bytes);
        assert_eq!(
            back.cells().collect::<Vec<_>>(),
            reach.cells().collect::<Vec<_>>()
        );
        for to in [upper, lower, Vec3::new(9., 2., 9.), Vec3::new(60., 0., 5.)] {
            assert_eq!(back.distance_to(to), reach.distance_to(to));
            assert_eq!(back.way_to(to), reach.way_to(to));
            assert_eq!(back.drops_to(to), reach.drops_to(to));
            assert_eq!(
                back.walks_back(&world, to, &[]),
                reach.walks_back(&world, to, &[])
            );
        }
        assert!(Reach::from_bytes(&bytes[..bytes.len() - 1]).is_none());
        assert!(Reach::from_bytes(&[bytes.as_slice(), &[0]].concat()).is_none());
        assert!(Reach::from_bytes(&[]).is_none());
    }

    #[test]
    fn the_players_reach_takes_a_drop_one_way() {
        let quad = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| {
            [
                [[x0, y, z0], [x0, y, z1], [x1, y, z1]],
                [[x0, y, z0], [x1, y, z1], [x1, y, z0]],
            ]
        };
        // An upper floor, a ledge 2 m high at x 10 (its face both ways),
        // and the lower floor beyond.
        let mut triangles: Vec<[[f32; 3]; 3]> = Vec::new();
        triangles.extend(quad(0., 0., 10., 10., 2.));
        triangles.extend(quad(10., 0., 30., 10., 0.));
        for t in [
            [[10., 0., 0.], [10., 2., 0.], [10., 2., 10.]],
            [[10., 0., 0.], [10., 2., 10.], [10., 0., 10.]],
        ] {
            triangles.push(t);
            triangles.push([t[0], t[2], t[1]]);
        }
        let world = CollisionWorld::new(triangles);
        let (upper, lower) = (Vec3::new(2., 2., 5.), Vec3::new(25., 0., 5.));
        // The walking physics never leaves the floor.
        let walked = Reach::from(&world, upper, 1000., 10_000);
        assert!(walked.distance_to(lower).is_none());
        // The player's body drops off the ledge.
        let run = Reach::by_player(&world, upper, &[], &[], 1., (1000., 10_000));
        assert!(run.distance_to(lower).is_some());
        let drops = run.drops_to(lower);
        assert_eq!(drops.len(), 1);
        let (edge, landing) = drops[0];
        assert!(
            (edge.y - 2.).abs() < 0.01 && landing.y.abs() < 0.01,
            "{edge} {landing}"
        );
        assert!(landing.x > edge.x, "{edge} {landing}");
        let way = run.way_to(lower).unwrap();
        assert_eq!(way[0], upper);
        assert!(way.last().unwrap().xz().distance(lower.xz()) <= 3.);
        assert!(way.windows(2).all(|w| w[0].xz().distance(w[1].xz()) < 3.));
        assert!(run.drops_to(Vec3::new(5., 2., 5.)).is_empty());
        // Walked back from the upper floor, not from below the ledge.
        assert!(run.walks_back(&world, Vec3::new(5., 2., 5.), &[]));
        assert!(!run.walks_back(&world, lower, &[]));
        // Walked on to the upper floor, not past the drop.
        assert!(run.walks_to(&world, Vec3::new(8., 2., 8.), &[]));
        assert!(!run.walks_to(&world, lower, &[]));
        // Filled toward a place, it finds the same way there with fewer
        // cells.
        let toward = Reach::by_player_toward(&world, upper, lower, &[], 1., (1000., 10_000));
        let d = toward.distance_to(lower).unwrap();
        assert!((d - run.distance_to(lower).unwrap()).abs() < 0.01, "{d}");
        assert!(toward.len() < run.len(), "{} {}", toward.len(), run.len());
        // And does not climb back.
        let back = Reach::by_player(&world, lower, &[], &[], 1., (1000., 10_000));
        assert!(back.distance_to(Vec3::new(5., 2., 5.)).is_none());
        assert!(back.distance_to(Vec3::new(12., 0., 5.)).is_some());
    }

    /// Over a gap with no floor in the next cell, the player's body is run
    /// off the edge toward the floor a cell or two further on, where that
    /// floor lies at most [`GAP_DROP`] below and nothing stands across the
    /// way at the body's height; deeper floors and walled gaps are left out.
    #[test]
    fn the_players_reach_runs_across_a_gap_with_no_floor() {
        let quad = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| {
            [
                [[x0, y, z0], [x0, y, z1], [x1, y, z1]],
                [[x0, y, z0], [x1, y, z1], [x1, y, z0]],
            ]
        };
        // An upper floor ending at x 10.4, no floor to stand on under x
        // 10.4 to 11.1 (the cells at x 11 have none: only the steep sides
        // of a pit's narrow bottom 30 below, inside the original client's
        // 40-unit ground check, so the gap is not a place over nothing,
        // which would hold the body like a wall), and a lower floor from
        // x 11.1 on, `depth` below; with `wall`, a wall standing in the gap.
        let world = |depth: f32, wall: bool| {
            let mut triangles: Vec<[[f32; 3]; 3]> = Vec::new();
            triangles.extend(quad(0., 0., 10.4, 10., 4.));
            for (x0, x1) in [(10.4, 10.75), (10.75, 11.1)] {
                let y = |x: f32| if x == 10.75 { -30. } else { -26. };
                triangles.push([[x0, y(x0), 0.], [x0, y(x0), 10.], [x1, y(x1), 10.]]);
                triangles.push([[x0, y(x0), 0.], [x1, y(x1), 10.], [x1, y(x1), 0.]]);
            }
            triangles.extend(quad(11.1, 0., 30., 10., 4. - depth));
            if wall {
                for t in [
                    [[10.8, 0., 0.], [10.8, 7., 0.], [10.8, 7., 10.]],
                    [[10.8, 0., 0.], [10.8, 7., 10.], [10.8, 0., 10.]],
                ] {
                    triangles.push(t);
                    triangles.push([t[0], t[2], t[1]]);
                }
            }
            CollisionWorld::new(triangles)
        };
        let upper = Vec3::new(2., 4., 5.);
        let lower = |depth: f32| Vec3::new(20., 4. - depth, 5.);
        let shallow = world(5., false);
        // The walking physics never leaves the floor.
        let walked = Reach::from(&shallow, upper, 1000., 10_000);
        assert!(walked.distance_to(lower(5.)).is_none());
        // The player's body runs off the edge and lands beyond the gap.
        let run = Reach::by_player(&shallow, upper, &[], &[], 1., (1000., 10_000));
        assert!(run.distance_to(lower(5.)).is_some());
        let drops = run.drops_to(lower(5.));
        assert_eq!(drops.len(), 1);
        let (edge, landing) = drops[0];
        assert!(
            (edge.y - 4.).abs() < 0.01 && (landing.y + 1.).abs() < 0.01 && landing.x >= 11.1,
            "{edge} {landing}"
        );
        assert!(!run.walks_back(&shallow, lower(5.), &[]));
        // Not down past GAP_DROP, nor through a wall across the gap.
        let deep = world(GAP_DROP + 2., false);
        let run = Reach::by_player(&deep, upper, &[], &[], 1., (1000., 10_000));
        assert!(run.distance_to(lower(GAP_DROP + 2.)).is_none());
        let walled = world(5., true);
        let run = Reach::by_player(&walled, upper, &[], &[], 1., (1000., 10_000));
        assert!(run.distance_to(lower(5.)).is_none());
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
        let first = nav.detour_waypoint(from, to, &[], &mut 10_000).unwrap();
        assert_eq!(first, path[0]);
        assert!(nav.detouring());
        assert_eq!(
            nav.detour_waypoint(from, to + Vec3::X, &[], &mut 0),
            Some(first)
        );
        // Spread over ticks, the search finds the same way, and none of its
        // ticks takes more than its share.
        let mut slow = Navigator::new(world.clone(), from, vec![]);
        let mut ticks = 0;
        let found = loop {
            let mut work = DETOUR_WORK;
            if let Some(found) = slow.detour_waypoint(from, to, &[], &mut work) {
                break found;
            }
            assert_eq!(work, 0, "it searches on while it may");
            ticks += 1;
            assert!(ticks < 120);
        };
        assert!(ticks > 1);
        assert_eq!(found, path[0]);
        assert_eq!(slow.detour, nav.detour);
        // The goal moves on: the walker keeps to its way until the next is
        // found, which ends at the new goal.
        let on = to + Vec3::Z * 4.;
        for _ in 0..120 {
            let mut work = DETOUR_WORK;
            assert!(slow.detour_waypoint(from, on, &[], &mut work).is_some());
        }
        assert_eq!(slow.detour.as_ref().unwrap().0, on);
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
