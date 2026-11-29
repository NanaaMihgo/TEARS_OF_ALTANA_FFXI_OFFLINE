//! Earned starter-job progression on private cached Ronfaure terrain.
//! Uses production character entry, intent commands, fixed ticks and fresh-host
//! Continue. Never restores fixture poses, grants rewards or refills resources.
//! Headless evidence complements native rendering and human pacing checks.
use asset_cache::{area, area_loot, area_objective, area_shop, bundle::ExplorationBundle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::Path,
    sync::Arc,
};
use world_core::{
    area::Role,
    area_objective::Phase,
    authority::{Authority, Command, Request},
    collision::{BodyObstacle, CollisionWorld, Player},
    falling::Motion,
    inventory::Item,
    jobs::Job,
    navigation::Navigator,
    practice::Outcome,
    real_magic::Event,
    spellbook::{Scroll, Spell},
};
use world_host::{
    identity::{Appearance, CharacterEntry},
    save::{Camera, SaveStore},
    Host,
};
const DT: f32 = 1. / 60.;
const CAMERA: Camera = Camera {
    yaw: 0.,
    pitch: 0.35,
    distance: 6.,
};
const ROUTE_STEP: f32 = 2.;
const ROUTE_NODE_LIMIT: usize = 200_000;

#[derive(Clone, Copy)]
struct RouteNode {
    position: Vec3,
    grid: (i32, i32),
    parent: Option<usize>,
    cost: u32,
}

fn route_key(grid: (i32, i32), position: Vec3) -> (i32, i32, i32) {
    (grid.0, grid.1, (position.y * 2.).round() as i32)
}

fn route_distance(position: Vec3, target: Vec3) -> u32 {
    (position.xz().distance(target.xz()) * 100.).round() as u32
}

fn motor_edge(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    mut player: Player,
    target: Vec2,
) -> Option<Player> {
    for _ in 0..256 {
        let delta = target - player.position.xz();
        if delta.length() < 0.005 && player.motion == Motion::Grounded {
            return Some(player);
        }
        let (input, yaw, dt) = if delta.length() < 0.005 {
            (Vec2::ZERO, 0., DT)
        } else {
            (
                Vec2::Y,
                (-delta.x).atan2(-delta.y),
                DT.min(delta.length() / 4.),
            )
        };
        let before = player.position;
        player.tick_with_obstacles(world, input, yaw, dt, bodies);
        if player.motion == Motion::Recovering
            || !player.position.is_finite()
            || (input != Vec2::ZERO && player.position.distance_squared(before) < 1e-10)
        {
            return None;
        }
    }
    None
}

fn motor_route(
    world: &CollisionWorld,
    bodies: &[BodyObstacle],
    start: Vec3,
    target: Vec3,
) -> Result<Vec<Vec3>, String> {
    let edge = |position, goal| {
        let result = motor_edge(world, bodies, Player::new(position), goal)?;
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
            let ground = world.ground(xz, position.y + 0.2)?;
            let from = Vec3::new(xz.x, ground.height, xz.y);
            if (ground.height - position.y).abs() > 0.6
                || !world.can_stand(from, 0.3)
                || bodies.iter().any(|body| body.blocks(from))
            {
                return None;
            }
            let variant = motor_edge(world, bodies, Player::new(from), goal)?;
            if variant.position.distance(result.position) > 0.02 {
                return None;
            }
        }
        Some(result.position)
    };
    let mut nodes = vec![RouteNode {
        position: start,
        grid: (0, 0),
        parent: None,
        cost: 0,
    }];
    let mut known = HashMap::from([(route_key((0, 0), start), (0u32, 0usize))]);
    let mut open = BinaryHeap::from([(Reverse(route_distance(start, target)), 0usize)]);
    while let Some((_, index)) = open.pop() {
        let current = nodes[index];
        if known
            .get(&route_key(current.grid, current.position))
            .is_none_or(|(cost, _)| *cost != current.cost)
        {
            continue;
        }
        if current.position.xz().distance(target.xz()) <= ROUTE_STEP * 1.5
            && (current.position.y - target.y).abs() < 1.
        {
            if let Some(end_position) = edge(current.position, target.xz()) {
                if (end_position.y - target.y).abs() < 1. {
                    nodes.push(RouteNode {
                        position: end_position,
                        grid: current.grid,
                        parent: Some(index),
                        cost: current.cost,
                    });
                    let mut route = Vec::new();
                    let mut cursor = nodes.len() - 1;
                    loop {
                        route.push(nodes[cursor].position);
                        match nodes[cursor].parent {
                            Some(parent) => cursor = parent,
                            None => break,
                        }
                    }
                    route.reverse();
                    return Ok(route);
                }
            }
        }
        if nodes.len() >= ROUTE_NODE_LIMIT {
            return Err("Motor route exceeded its bounded node budget".into());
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
            let xz = start.xz() + Vec2::new(grid.0 as f32, grid.1 as f32) * ROUTE_STEP;
            if world
                .ground(xz, current.position.y + ROUTE_STEP * 6. + 1.)
                .is_none()
            {
                continue;
            }
            let Some(position) = edge(current.position, xz) else {
                continue;
            };
            let cost = current.cost
                + ((if dx != 0 && dz != 0 {
                    std::f32::consts::SQRT_2
                } else {
                    1.
                }) * ROUTE_STEP
                    * 100.)
                    .round() as u32;
            let key = route_key(grid, position);
            if known
                .get(&key)
                .is_some_and(|(previous, _)| *previous <= cost)
            {
                continue;
            }
            let next = nodes.len();
            nodes.push(RouteNode {
                position,
                grid,
                parent: Some(index),
                cost,
            });
            known.insert(key, (cost, next));
            open.push((Reverse(cost + route_distance(position, target)), next));
        }
    }
    Err("No continuous player-motor route reaches the authored exit approach".into())
}
struct Content {
    bundle: ExplorationBundle,
    area: Arc<world_core::area::Definition>,
    objective: Option<Arc<world_core::area_objective::Definition>>,
    loot: Option<Arc<world_core::area_loot::Definition>>,
    shop: Option<Arc<world_core::area_shop::Definition>>,
}
impl Content {
    fn authority(&self) -> Result<Authority, String> {
        let bounds = self.bundle.terrain.bounds().ok_or("Empty terrain")?;
        let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
        let collision = CollisionWorld::new(
            self.bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| self.bundle.terrain.vertices[i as usize].position)),
        );
        let mut authority = if let Some(objective) = &self.objective {
            Authority::new_area_with_objective(
                collision,
                center.xz(),
                self.bundle.zone,
                self.area.clone(),
                objective.clone(),
            )?
        } else {
            Authority::new_area(collision, center.xz(), self.bundle.zone, self.area.clone())?
        };
        if let Some(loot) = &self.loot {
            authority = authority.with_area_loot(loot.clone())?;
        }
        if let Some(shop) = &self.shop {
            authority = authority.with_area_shop(shop.clone())?;
        }
        Ok(authority)
    }
}
fn graph_reaches(
    graph: &world_host::connections::Graph,
    contents: &[Content],
    source: usize,
    target: usize,
) -> bool {
    let mut visited = vec![false; contents.len()];
    let mut queue = std::collections::VecDeque::from([source]);
    visited[source] = true;
    while let Some(index) = queue.pop_front() {
        if index == target {
            return true;
        }
        let zone = contents[index].bundle.zone;
        for (next, content) in contents.iter().enumerate() {
            if !visited[next]
                && graph
                    .edges()
                    .iter()
                    .any(|edge| edge.source() == zone && edge.destination() == content.bundle.zone)
            {
                visited[next] = true;
                queue.push_back(next);
            }
        }
    }
    false
}
struct Play<'a> {
    contents: &'a [Content],
    current_world: usize,
    connections: std::sync::Arc<world_host::connections::Graph>,
    // Keep the owning entry alive: dropping it closes the host's session gate.
    entry: CharacterEntry,
    host: Host,
    store: SaveStore,
    root: &'a Path,
    job: Job,
    ticks: u64,
    cures: u32,
    stones: u32,
    bomb_ash_sold: u32,
    continued_fight: bool,
    walk_trace: Vec<(usize, Vec3)>,
}
impl<'a> Play<'a> {
    fn new(
        contents: &'a [Content],
        current_world: usize,
        connections: std::sync::Arc<world_host::connections::Graph>,
        root: &'a Path,
        job: Job,
    ) -> Result<Self, String> {
        let content = contents.get(current_world).ok_or("Missing start world")?;
        let mut entry = CharacterEntry::load(root);
        entry.create_with_starting_job(format!("Play{job:?}"), Appearance::Default, Some(job))?;
        entry.enter(String::new())?;
        let store = SaveStore::new(root, content.bundle.zone);
        let mut host = Host::with_connections(
            content.authority()?,
            entry.gate(),
            store.clone(),
            connections.clone(),
        );
        host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::SanDoria))?;
        let mut play = Self {
            contents,
            current_world,
            connections,
            entry,
            host,
            store,
            root,
            job,
            ticks: 0,
            cures: 0,
            stones: 0,
            bomb_ash_sold: 0,
            continued_fight: false,
            walk_trace: Vec::new(),
        };
        // Campaign material drops are an explicit home-service opt-in. Exercise
        // the same host-validated action a player can use before heading out;
        // otherwise the staged economy route would silently omit every enemy
        // drop while still claiming to test the sell loop.
        if !play.host.state().loot.enabled() {
            play.send(Command::EnableEnemyLoot)?;
        }
        play.walk_trace
            .push((play.current_world, play.host.state().player.position));
        if let Some(starter) = world_core::equipment::campaign_starter(job) {
            if play.host.state().inventory.weapon != Some(starter) {
                play.send(Command::EquipWeapon(Some(starter)))?;
            }
        }
        Ok(play)
    }
    fn content(&self) -> &Content {
        &self.contents[self.current_world]
    }
    fn send(&mut self, command: Command) -> Result<(), String> {
        let accepted = self.host.receive(
            &Request {
                sequence: self.host.next_sequence(),
                command,
            }
            .encode()?,
        )?;
        if !accepted {
            return Err(format!("{:?}: rejected {command:?}", self.job));
        }
        Ok(())
    }
    fn tick(&mut self) -> Result<(), String> {
        let cast = self.host.state().real_magic.cast();
        self.host.advance(DT)?;
        self.ticks += 1;
        let state = self.host.state();
        let position = state.player.position;
        if self.walk_trace.last().is_none_or(|(world, previous)| {
            *world != self.current_world || previous.distance(position) >= 3.0
        }) {
            self.walk_trace.push((self.current_world, position));
        }
        if cast.is_some() && state.real_magic.cast().is_none() {
            match state.real_magic.event() {
                Event::Healed => self.cures += 1,
                Event::Hit => self.stones += 1,
                _ => (),
            }
        }
        if state.health.hp == 0 {
            return Err(format!(
                "{:?}: defeated after {} wins",
                self.job, state.progression.wins
            ));
        }
        if self.ticks > 60 * 60 * 60 * 12 {
            return Err("Twelve simulated hours exceeded".into());
        }
        Ok(())
    }
    fn progress(&self) -> Result<world_core::jobs::JobProgress, String> {
        let career = self.host.state().career;
        career.progress(self.job, world_core::job_content::rules_for(career)?)
    }
    fn neutral(&mut self) -> Result<(), String> {
        self.send(Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        })?;
        self.tick()
    }
    fn walk_direct(&mut self, target: Vec3, radius: f32) -> Result<(), String> {
        let mut navigator = None;
        let mut route_target = None;
        let mut previous_position = self.host.state().player.position;
        let mut stalled = 0;
        for _ in 0..60 * 45 {
            let position = self.host.state().player.position;
            if position.distance_squared(previous_position) < 0.0001 {
                stalled += 1;
                if stalled >= 60 * 3 {
                    return Err(format!(
                        "{:?}: movement stalled at {position:?} toward {target:?}",
                        self.job
                    ));
                }
            } else {
                stalled = 0;
                previous_position = position;
            }
            let delta = target.xz() - position.xz();
            if delta.length() <= radius {
                return self.neutral();
            }
            if route_target.is_none_or(|point: Vec3| position.distance(point) <= 0.35) {
                navigator = None;
                route_target = Some(if delta.length() > 12. {
                    position + Vec3::new(delta.x, 0., delta.y).normalize() * 12.
                } else {
                    target
                });
            }
            let route_target = route_target.expect("route target set above");
            if navigator.is_none() {
                let state = self.host.state();
                let obstacles = state
                    .area
                    .as_ref()
                    .into_iter()
                    .flat_map(|area| area.actors())
                    .filter(|actor| {
                        actor.role == Role::Interactable
                            && actor.home.xz().distance_squared(target.xz()) > 0.01
                    })
                    .map(|actor| BodyObstacle {
                        feet: actor.home,
                        radius: actor.radius,
                        height: actor.height,
                    })
                    .collect();
                navigator = Some(Navigator::new(state.collision.clone(), position, obstacles));
            }
            let waypoint = navigator
                .as_mut()
                .and_then(|navigator| navigator.waypoint(position, route_target))
                .unwrap_or(route_target);
            let delta = waypoint.xz() - position.xz();
            self.send(Command::Input {
                movement: if delta.length_squared() > 0.0001 {
                    Vec2::Y
                } else {
                    Vec2::ZERO
                },
                yaw: (-delta.x).atan2(-delta.y),
            })?;
            self.tick()?;
        }
        Err(format!(
            "{:?}: walk blocked at {:?}, target {target:?}",
            self.job,
            self.host.state().player.position
        ))
    }
    fn walk(&mut self, target: Vec3, radius: f32) -> Result<(), String> {
        match self.walk_direct(target, radius) {
            Ok(()) => Ok(()),
            Err(first_error) => {
                let start = self.host.state().player.position;
                let delta = target.xz() - start.xz();
                let Some(forward) = (delta.length_squared() > 0.01).then(|| delta.normalize())
                else {
                    return Err(first_error);
                };
                let side = Vec2::new(-forward.y, forward.x);
                let collision = self.host.state().collision.clone();
                let mut detours = Vec::new();
                for forward_step in [4., 8.] {
                    for side_step in [5., -5., 9., -9.] {
                        let xz = start.xz() + forward * forward_step + side * side_step;
                        if let Some(ground) = collision.ground(xz, start.y + 8.) {
                            let point = Vec3::new(xz.x, ground.height, xz.y);
                            if collision.can_stand(point, 0.3) {
                                detours.push(point);
                            }
                        }
                    }
                }
                let mut last_error = first_error;
                for detour in detours {
                    if let Err(error) = self.walk_direct(detour, 0.8) {
                        last_error = error;
                        continue;
                    }
                    match self.walk_direct(target, radius) {
                        Ok(()) => return Ok(()),
                        Err(error) => last_error = error,
                    }
                }
                Err(last_error)
            }
        }
    }
    fn walk_long_route(&mut self, target: Vec3) -> Result<(), String> {
        let state = self.host.state();
        let bodies = state
            .area
            .as_ref()
            .into_iter()
            .flat_map(|area| area.actors())
            .map(|actor| BodyObstacle {
                feet: actor.home,
                radius: actor.radius,
                height: actor.height,
            })
            .collect::<Vec<_>>();
        let route = motor_route(&state.collision, &bodies, state.player.position, target)?;
        println!("motor-verified live route: {} waypoints", route.len());
        let total = route.len();
        for (index, point) in route.into_iter().enumerate().skip(1) {
            self.walk_direct(point, 0.16)?;
            if index % 16 == 0 {
                println!("live motor route {index}/{total}");
            }
        }
        self.walk_direct(target, 0.25)
    }
    fn approach(&mut self, actor: u32) -> Result<(), String> {
        let npc = self
            .host
            .state()
            .npcs
            .iter()
            .find(|n| n.id == actor)
            .ok_or("Missing actor")?;
        let target = npc.position;
        let collision = self.host.state().collision.clone();
        let mut candidates = (0..24)
            .filter_map(|index| {
                let angle = index as f32 * std::f32::consts::TAU / 24.;
                let xz = target.xz() + Vec2::new(angle.cos(), angle.sin()) * 2.1;
                let ground = collision.ground(xz, target.y + 4.)?;
                let point = Vec3::new(xz.x, ground.height, xz.y);
                (collision.can_stand(point, 0.3)
                    && collision
                        .segment_hit(point + Vec3::Y, target + Vec3::Y)
                        .is_none())
                .then_some(point)
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|a, b| {
            a.distance_squared(self.host.state().player.position)
                .total_cmp(&b.distance_squared(self.host.state().player.position))
        });
        let mut last_error = String::new();
        for point in candidates {
            let distance = point.distance(self.host.state().player.position);
            let approach = if distance > 24. {
                self.walk_long_route(point)
            } else {
                self.walk(point, 0.45)
            };
            match approach {
                Ok(()) => {
                    let player = self.host.state().player.position;
                    if player.distance(target) <= 2.5
                        && collision
                            .segment_hit(player + Vec3::Y, target + Vec3::Y)
                            .is_none()
                    {
                        return Ok(());
                    }
                }
                Err(error) => last_error = error,
            }
        }
        Err(if last_error.is_empty() {
            format!("No clear reachable conversation position near actor {actor:08x}")
        } else {
            last_error
        })
    }
    fn travel_to(&mut self, destination_world: usize) -> Result<(), String> {
        if destination_world >= self.contents.len() {
            return Err("Missing travel destination".into());
        }
        if destination_world == self.current_world {
            return Ok(());
        }
        let mut previous = vec![None; self.contents.len()];
        let mut queue = std::collections::VecDeque::from([self.current_world]);
        previous[self.current_world] = Some(self.current_world);
        while let Some(source_world) = queue.pop_front() {
            if source_world == destination_world {
                break;
            }
            let source = self.contents[source_world].bundle.zone;
            for (next, previous_world) in previous.iter_mut().enumerate() {
                if previous_world.is_some() {
                    continue;
                }
                let destination = self.contents[next].bundle.zone;
                if self
                    .connections
                    .edges()
                    .iter()
                    .any(|exit| exit.source() == source && exit.destination() == destination)
                {
                    *previous_world = Some(source_world);
                    queue.push_back(next);
                }
            }
        }
        if previous[destination_world].is_none() {
            return Err("No connected walking route to the requested area".into());
        }
        let mut route = vec![destination_world];
        let mut cursor = destination_world;
        while cursor != self.current_world {
            cursor = previous[cursor].ok_or("Broken route predecessor")?;
            if cursor != self.current_world {
                route.push(cursor);
            }
        }
        route.reverse();
        for world in route {
            self.travel_leg(world)?;
        }
        Ok(())
    }
    fn travel_leg(&mut self, destination_world: usize) -> Result<(), String> {
        let source = self.content().bundle.zone;
        let destination = self
            .contents
            .get(destination_world)
            .ok_or("Missing travel destination")?;
        let exit = *self
            .connections
            .edges()
            .iter()
            .find(|exit| exit.source() == source && exit.destination() == destination.bundle.zone)
            .ok_or("No authored walking exit connects these campaign areas")?;
        let (boundary, outward) = exit.map_hint();
        if destination_world < self.current_world
            && !(destination_world == 0 && self.contents.len() > 2)
        {
            let reverse_trace = self
                .walk_trace
                .iter()
                .rev()
                .filter(|(world, _)| *world == self.current_world)
                .map(|(_, position)| *position)
                .collect::<Vec<_>>();
            println!(
                "replaying {} recorded field waypoints to return through the gate",
                reverse_trace.len()
            );
            let total = reverse_trace.len();
            for (index, point) in reverse_trace.into_iter().enumerate() {
                if self.host.state().player.position.distance(point) > 0.75 {
                    self.walk(point, 0.5)?;
                }
                if index > 0 && index % 8 == 0 {
                    println!("return route {index}/{total}");
                }
            }
        }
        let approach = boundary - outward * 0.8;
        if approach
            .xz()
            .distance(self.host.state().player.position.xz())
            > 24.
        {
            self.walk_long_route(approach)?;
        } else {
            self.walk(approach, 0.25)?;
        }
        let flat = outward.xz();
        let yaw = (-flat.x).atan2(-flat.y);
        for _ in 0..60 * 10 {
            if self.host.pending_exit().is_some() {
                break;
            }
            self.send(Command::Input {
                movement: Vec2::Y,
                yaw,
            })?;
            self.tick()?;
        }
        if self.host.pending_exit() != Some(exit) {
            return Err(format!(
                "Walking to {} failed to activate its configured exit at {:?}",
                exit.destination_name(),
                self.host.state().player.position
            ));
        }
        let store = SaveStore::new(self.root, destination.bundle.zone);
        self.host
            .cross_world(exit, destination.authority()?, store.clone(), CAMERA)?;
        self.store = store;
        self.current_world = destination_world;
        self.walk_trace
            .push((self.current_world, self.host.state().player.position));
        println!(
            "crossed {} -> {} at {:?}; native host walking permit; shared campaign state retained",
            source,
            destination.bundle.zone,
            self.host.state().player.position
        );
        Ok(())
    }
    fn learn(&mut self) -> Result<(), String> {
        for scroll in [Scroll::Cure, Scroll::Stone] {
            if self
                .host
                .state()
                .real_scroll_learning_blocker(scroll)
                .is_none()
            {
                let count = self.host.state().inventory.count(scroll.item());
                self.send(Command::LearnRealScroll(scroll))?;
                if self.host.state().inventory.count(scroll.item()) + 1 != count {
                    return Err("Scroll learning did not consume exactly one scroll".into());
                }
            }
        }
        Ok(())
    }
    fn maintain_enemy_loot(&mut self) -> Result<(), String> {
        for _ in 0..32 {
            let state = self.host.state();
            if state.loot.pending() == 0 {
                return Ok(());
            }
            if state.loot_collection_blocker().is_none() {
                self.send(Command::CollectLoot)?;
                continue;
            }
            if state.loot_collection_blocker() != Some("Make room in your bag") {
                return Err(format!(
                    "Cannot collect earned loot: {}",
                    state.loot_collection_blocker().unwrap_or("unknown blocker")
                ));
            }
            let content = self.content();
            let shop = content.shop.as_ref().ok_or("Overflow needs a field shop")?;
            let inventory = self.host.state().inventory;
            let sellable = inventory
                .stacks
                .iter()
                .filter_map(|stack| stack.item.map(|item| (item, stack.count)))
                .filter(|(item, count)| {
                    *count > 0
                        && inventory.weapon != Some(*item)
                        && shop.offer(*item).is_some_and(|offer| offer.sell > 0)
                })
                .collect::<Vec<_>>();
            let Some(item) = sellable
                .iter()
                .copied()
                .find(|(item, _)| *item != Item::BombAsh)
                .or_else(|| sellable.first().copied())
            else {
                let carried = inventory
                    .stacks
                    .iter()
                    .filter_map(|stack| {
                        stack
                            .item
                            .map(|item| format!("{}x{}", item.label(), stack.count))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let buys = shop
                    .offers()
                    .iter()
                    .filter(|offer| offer.sell > 0)
                    .map(|offer| format!("{}:{}gil", offer.item.label(), offer.sell))
                    .collect::<Vec<_>>()
                    .join(", ");
                let pending = self
                    .host
                    .state()
                    .loot
                    .slots()
                    .iter()
                    .filter_map(|stack| {
                        stack
                            .item
                            .map(|item| format!("{}x{}", item.label(), stack.count))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(format!(
                    "Bag is full with [{carried}], shop buys [{buys}], pending [{pending}]"
                ));
            };
            let actor = shop.actor();
            self.approach(actor)?;
            self.send(Command::Interact)?;
            self.send(Command::OpenShop(actor))?;
            let gil_before = self.host.state().wallet.gil();
            self.send(Command::SellShop {
                actor,
                item: item.0,
                count: item.1,
            })?;
            if item.0 == Item::BombAsh {
                if self.host.state().wallet.gil() != gil_before + 50 * u32::from(item.1) {
                    return Err("Field Manual did not pay 50 gil per earned Bomb Ash".into());
                }
                self.bomb_ash_sold += u32::from(item.1);
            }
            self.send(Command::CloseShop)?;
        }
        Err("Loot overflow did not clear after 32 ordinary pickup/sale cycles".into())
    }
    fn recover(&mut self) -> Result<(), String> {
        self.neutral()?;
        self.learn()?;
        // Use the learned healer spell after genuine injury; otherwise normal H rest.
        if self.host.state().real_spell_blocker(Spell::Cure).is_none() {
            self.send(Command::CastReal(Spell::Cure))?;
            while self.host.state().real_magic.cast().is_some() {
                self.tick()?;
            }
        }
        for _ in 0..60 * 120 {
            let state = self.host.state();
            let caps = state.resource_caps();
            if state.health.hp == caps.hp && state.magic.mana == caps.mp {
                if state.health.resting.is_some() {
                    self.send(Command::Rest)?;
                }
                return Ok(());
            }
            if state.health.resting.is_none() {
                self.send(Command::Rest)?;
            }
            self.tick()?;
        }
        Err("Normal recovery exceeded two simulated minutes".into())
    }
    fn persist(&mut self, label: &str) -> Result<(), String> {
        self.host.save(&self.store, CAMERA)?;
        let before = self.host.checkpoint();
        let path = self
            .host
            .character_save_path()
            .ok_or("No character journal")?
            .to_owned();
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        std::fs::write(self.root.join(format!("{label}.journal")), &bytes)
            .map_err(|e| e.to_string())?;
        let mut entry = CharacterEntry::load(self.root);
        let mut fresh = Host::with_connections(
            self.content().authority()?,
            entry.gate(),
            self.store.clone(),
            self.connections.clone(),
        );
        let camera = fresh.continue_character(&mut entry)?;
        if fresh.checkpoint() != before
            || camera != CAMERA
            || std::fs::read(path).map_err(|e| e.to_string())? != bytes
        {
            return Err(format!("Fresh-host Continue changed {label}"));
        }
        self.host = fresh;
        self.entry = entry;
        println!("continue job={:?} checkpoint={label} exact=true", self.job);
        Ok(())
    }
    fn fight(&mut self, actor: u32) -> Result<(), String> {
        self.recover()?;
        for _ in 0..world_core::area_combat::RESPAWN + 1 {
            if self.host.state().area_combat.available(actor) {
                break;
            }
            self.tick()?;
        }
        self.approach(actor)?;
        self.send(Command::SelectTarget(Some(actor)))?;
        let before = self.progress()?;
        let wins = self.host.state().progression.wins;
        self.send(Command::Engage)?;
        for elapsed in 0..60 * 90 {
            let round = self.host.state().practice.ok_or("No encounter")?;
            if round.outcome == Outcome::Won {
                // Area drops auto-enter the bag while a slot is available and
                // otherwise wait in the character-owned overflow pool. Mirror
                // the player's explicit pickup action after each fight so the
                // progression/economy check observes carried items, not merely
                // victories.
                if self.host.state().loot.pending() > 0
                    && self.host.state().loot_collection_blocker().is_none()
                {
                    self.send(Command::CollectLoot)?;
                }
                self.maintain_enemy_loot()?;
                let after = self.progress()?;
                let reward = world_core::enemies::builtin()?
                    .actor(actor)?
                    .reward(before.level);
                let cap = world_core::campaign::progression()?
                    .threshold(world_core::campaign::SUPPORTED_LEVEL)
                    .ok_or("Missing campaign cap threshold")?;
                if self.host.state().progression.wins != wins + 1
                    || after.total_xp != (before.total_xp + reward).min(cap)
                {
                    return Err("Victory failed exact EXP/win attribution".into());
                }
                println!(
                    "victory job={:?} actor={actor:08x} level={} xp={} wins={} hp={}",
                    self.job,
                    after.level,
                    after.total_xp,
                    wins + 1,
                    self.host.state().health.hp
                );
                if self.host.state().auto_attack.is_some() {
                    self.send(Command::SetAutoAttack(false))?;
                }
                self.send(Command::SelectTarget(None))?;
                return Ok(());
            }
            if round.outcome != Outcome::Active {
                return Err("Encounter did not end in victory".into());
            }
            if elapsed == 35 && !self.continued_fight {
                self.persist("mid-fight")?;
                self.send(Command::SelectTarget(Some(actor)))?;
                self.continued_fight = true;
            }
            let state = self.host.state();
            let caps = state.resource_caps();
            // Preserve margin for the next four-second enemy round while Cure
            // uses its normal cast and recast windows.
            let cure_now = state.health.hp <= caps.hp.saturating_mul(4) / 5
                && state.real_spell_blocker(Spell::Cure).is_none();
            if cure_now {
                self.send(Command::CastReal(Spell::Cure))?;
            } else if self.host.state().real_spell_blocker(Spell::Stone).is_none() {
                self.send(Command::CastReal(Spell::Stone))?;
            }
            if self.host.state().auto_attack.is_none()
                && self.host.state().auto_attack_blocker().is_none()
            {
                self.send(Command::SetAutoAttack(true))?;
            }
            self.tick()?;
        }
        Err("Encounter exceeded90 simulated seconds".into())
    }
    fn objective(&mut self, expected: Phase) -> Result<(), String> {
        self.recover()?;
        let giver = self
            .content()
            .objective
            .as_ref()
            .ok_or("Current area has no objective")?
            .giver();
        self.approach(giver)?;
        self.send(Command::Interact)?;
        self.send(Command::Interact)?;
        if self.host.state().area_objective.phase() != expected {
            return Err("Objective did not advance".into());
        }
        if self.host.state().conversation.is_open() {
            self.send(Command::CloseDialogue)?;
        }
        Ok(())
    }
    fn complete_current_objective(&mut self) -> Result<(), String> {
        if self.content().objective.is_none() {
            return Ok(());
        }
        self.objective(Phase::Active)?;
        let targets = self
            .content()
            .objective
            .as_ref()
            .ok_or("Current area has no objective")?
            .targets()
            .to_vec();
        for target in targets {
            self.fight(target)?;
        }
        let before_reward = self.progress()?.total_xp;
        self.objective(Phase::Claimed)?;
        let reward = self
            .content()
            .objective
            .as_ref()
            .ok_or("Current area has no objective")?
            .reward();
        if self.progress()?.total_xp != before_reward + reward {
            return Err("Objective reward differs".into());
        }
        Ok(())
    }
    fn progress_to_level(&mut self, target_level: u8) -> Result<(), String> {
        let catalog = world_core::enemies::builtin()?;
        while self.progress()?.level < target_level {
            let level = self.progress()?.level;
            // Prefer the nearest non-zero-reward level, then the weaker authored
            // solo opponent. A maximum two-level challenge avoids test-only grants.
            let mut candidates = self
                .content()
                .area
                .actors()
                .iter()
                .filter(|a| {
                    a.role == Role::Hostile && self.host.state().area_combat.available(a.id)
                })
                .map(|a| catalog.actor(a.id).map(|d| (a.id, d)))
                .collect::<Result<Vec<_>, _>>()?;
            candidates.retain(|(_, d)| d.level <= level + 2 && d.reward(level) > 0);
            candidates.sort_by_key(|(id, d)| (d.level.abs_diff(level), d.damage, d.hp, *id));
            if let Some((actor, _)) = candidates.first() {
                self.fight(*actor)?;
            } else {
                self.tick()?;
            }
        }
        self.persist(&format!("earned-level-{target_level}"))?;
        Ok(())
    }
    fn run(mut self, target_level: u8) -> Result<String, String> {
        if self.contents.len() > 1 && self.current_world == 0 {
            self.travel_to(1)?;
        }
        self.complete_current_objective()?;
        let mut weapon = world_core::equipment::campaign_starter(self.job);
        if self
            .content()
            .shop
            .as_ref()
            .is_some_and(|shop| shop.offer(Item::RabbitHide).is_some())
        {
            let merchant = self.content().shop.as_ref().ok_or("No shop")?.actor();
            self.send(Command::Interact)?;
            self.send(Command::OpenShop(merchant))?;
            self.send(Command::SellShop {
                actor: merchant,
                item: Item::RabbitHide,
                count: 2,
            })?;
            weapon = match self.job {
                Job::Monk => None,
                Job::Warrior | Job::RedMage => Some(Item::BronzeSword),
                Job::Thief => Some(Item::BronzeKnife),
                Job::WhiteMage | Job::BlackMage => Some(Item::AshStaff),
                // This walk is the six-job campaign route only.
                _ => None,
            };
            if let Some(weapon) = weapon {
                self.send(Command::BuyShop {
                    actor: merchant,
                    item: weapon,
                    count: 1,
                })?;
            }
            self.send(Command::CloseShop)?;
            if let Some(weapon) = weapon {
                self.send(Command::EquipWeapon(Some(weapon)))?;
            }
            self.persist("earned-upgrade")?;
        }
        if target_level > 5 && self.contents.len() > 2 {
            self.progress_to_level(5)?;
            self.travel_to(2)?;
            self.complete_current_objective()?;
            // Move through the authored level bands in order. These thresholds
            // describe this private pack's access pacing; they do not alter the
            // campaign's earned EXP curve or combat cadence.
            // Two levels of overlap matter here: the East pack tops out at 10,
            // while La Theine's first camp begins at 14. Earn 11–12 on the
            // strongest Ronfaure enemies before moving into that camp band.
            let area_caps = [12, 16, 20];
            while self.progress()?.level < target_level {
                let current = self.current_world;
                let cap = *area_caps
                    .get(current - 2)
                    .ok_or("No authored progression band for the current area")?;
                if target_level <= cap || current + 1 >= self.contents.len() {
                    self.progress_to_level(target_level)?;
                    break;
                }
                self.progress_to_level(cap)?;
                self.travel_to(current + 1)?;
                self.complete_current_objective()?;
            }
        } else {
            self.progress_to_level(target_level)?;
        }
        if target_level >= 10
            && self.host.state().inventory.count(Item::BombAsh) == 0
            && self.bomb_ash_sold == 0
        {
            let pending = self
                .host
                .state()
                .loot
                .slots()
                .iter()
                .filter(|slot| slot.item == Some(Item::BombAsh))
                .map(|slot| slot.count)
                .sum::<u16>();
            return Err(format!(
                    "Level10 route did not carry Bomb Ash from the added encounters (pending={pending})"
                ));
        }
        if self.host.state().inventory.count(Item::BombAsh) > 0 {
            let actor = self.content().shop.as_ref().ok_or("No shop")?.actor();
            self.approach(actor)?;
            self.send(Command::Interact)?;
            self.send(Command::OpenShop(actor))?;
            let ash_before = self.host.state().inventory.count(Item::BombAsh);
            let gil_before = self.host.state().wallet.gil();
            self.send(Command::SellShop {
                actor,
                item: Item::BombAsh,
                count: 1,
            })?;
            if self.host.state().inventory.count(Item::BombAsh) + 1 != ash_before
                || self.host.state().wallet.gil() != gil_before + 50
            {
                return Err("Field Manual did not buy one earned Bomb Ash for 50 gil".into());
            }
            self.bomb_ash_sold += 1;
            self.send(Command::CloseShop)?;
            self.persist("bomb-ash-sold")?;
        }
        self.persist(&format!("level-{target_level}"))?;
        self.travel_to(0)?;
        if self.contents.len() > 1 {
            self.persist("home-return")?;
        }
        if matches!(self.job, Job::WhiteMage | Job::RedMage) && self.cures == 0 {
            return Err("Healer progression did not resolve a learned Cure".into());
        }
        if matches!(self.job, Job::BlackMage | Job::RedMage) && self.stones == 0 {
            return Err("Caster progression did not resolve a learned Stone".into());
        }
        Ok(format!("job={:?} level={} xp={} wins={} cures={} stones={} ticks={} gear={weapon:?} bombash_remaining={} bombash_sold={} gil={} mid_fight_continue={} final_continue=true",
            self.job, self.progress()?.level, self.progress()?.total_xp, self.host.state().progression.wins,
            self.cures, self.stones, self.ticks, self.host.state().inventory.count(Item::BombAsh), self.bomb_ash_sold, self.host.state().wallet.gil(), self.continued_fight))
    }
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let town_at = args.iter().position(|arg| arg == "--town");
    let east_at = args.iter().position(|arg| arg == "--east");
    let latheine_at = args.iter().position(|arg| arg == "--latheine");
    let valkurm_at = args.iter().position(|arg| arg == "--valkurm");
    let staged_at = [east_at, latheine_at, valkurm_at]
        .into_iter()
        .flatten()
        .min();
    if staged_at.is_some_and(|staged| town_at.is_none_or(|town| town >= staged)) {
        return Err("Connected campaign packs must follow --town.".into());
    }
    let base_end = [town_at, east_at, latheine_at, valkurm_at]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(args.len());
    let base = &args[..base_end];
    let town_args = town_at.map(|index| {
        let end = staged_at.unwrap_or(args.len());
        &args[index + 1..end]
    });
    let suffix = |start: Option<usize>, next: Option<usize>| {
        start.map(|index| &args[index + 1..next.unwrap_or(args.len())])
    };
    let east_args = suffix(east_at, latheine_at.or(valkurm_at));
    let latheine_args = suffix(latheine_at, valkurm_at);
    let valkurm_args = suffix(valkurm_at, None);
    if !matches!(base.len(), 6..=8)
        || town_args.is_some_and(|suffix| suffix.len() != 4)
        || east_args.is_some_and(|suffix| suffix.len() != 5)
        || latheine_args.is_some_and(|suffix| suffix.len() != 5)
        || valkurm_args.is_some_and(|suffix| suffix.len() != 5)
    {
        return Err(
            "campaign_play BUNDLE AREA OBJECTIVE LOOT SHOP EXCLUSIVE_PRIVATE_OUTPUT [TARGET_LEVEL [JOB]] [--town BUNDLE AREA SHOP CONNECTIONS [--east BUNDLE AREA OBJECTIVE LOOT SHOP [--latheine BUNDLE AREA OBJECTIVE LOOT SHOP [--valkurm BUNDLE AREA OBJECTIVE LOOT SHOP]]]]".into(),
        );
    }
    let target_level = base.get(6).map_or(Ok(5), |value| {
        value.parse::<u8>().map_err(|e| e.to_string())
    })?;
    if !(5..=world_core::campaign::SUPPORTED_LEVEL).contains(&target_level) {
        return Err("Target level must be between 5 and the supported campaign cap.".into());
    }
    let jobs = if let Some(name) = base.get(7) {
        vec![Job::ALL
            .into_iter()
            .find(|job| format!("{job:?}") == *name)
            .ok_or(
                "Unknown starter job; use Warrior, Monk, WhiteMage, BlackMage, RedMage or Thief",
            )?]
    } else {
        Job::ALL.to_vec()
    };
    let root = Path::new(&base[5]);
    let parent = root
        .parent()
        .ok_or("Output needs a parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
    {
        return Err("Output must be outside the repository and owned installation".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&base[0]))?;
    let area = Arc::new(area::read(Path::new(&base[1]))?);
    if ![100, 101].contains(&area.binding().area_ordinal) || area.binding().scene != bundle.zone {
        return Err("This authored route requires a supported Ronfaure scene/population".into());
    }
    if target_level > 5 && town_at.is_none() && area.binding().area_ordinal != 101 {
        return Err("Progression above level5 requires the connected East Ronfaure pack.".into());
    }
    let objective = Arc::new(area_objective::read(Path::new(&base[2]), &area)?);
    let loot = Arc::new(area_loot::read(Path::new(&base[3]), &area)?);
    let shop = Arc::new(area_shop::read(Path::new(&base[4]), &area)?);
    let field = Content {
        bundle,
        area,
        objective: Some(objective),
        loot: Some(loot),
        shop: Some(shop),
    };
    let mut contents = Vec::new();
    let connections = if let Some(suffix) = town_args {
        let town_bundle = ExplorationBundle::read(Path::new(&suffix[0]))?;
        let town_area = Arc::new(area::read(Path::new(&suffix[1]))?);
        if town_area.binding().scene != town_bundle.zone
            || town_bundle.zone != world_host::connections::SANDORIA_CITY
            || field.bundle.zone != world_host::connections::WEST_RONFAURE
            || field.area.binding().area_ordinal != 100
        {
            return Err(
                "Town mode requires the supported San d’Oria and West Ronfaure areas.".into(),
            );
        }
        let town_shop = Arc::new(area_shop::read(Path::new(&suffix[2]), &town_area)?);
        let town = Content {
            bundle: town_bundle,
            area: town_area,
            objective: None,
            loot: None,
            shop: Some(town_shop),
        };
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(&suffix[3]))?);
        if !graph.edges().iter().any(|exit| {
            exit.source() == town.bundle.zone && exit.destination() == field.bundle.zone
        }) || !graph.edges().iter().any(|exit| {
            exit.source() == field.bundle.zone && exit.destination() == town.bundle.zone
        }) {
            return Err("Configured connections must provide both town/camp walking exits.".into());
        }
        let field_zone = field.bundle.zone;
        contents.push(town);
        contents.push(field);
        if let Some(east) = east_args {
            if target_level <= 5 {
                return Err("The --east route is for progression above level5.".into());
            }
            let east_bundle = ExplorationBundle::read(Path::new(&east[0]))?;
            let east_area = Arc::new(area::read(Path::new(&east[1]))?);
            if east_area.binding().scene != east_bundle.zone
                || east_bundle.zone != world_host::connections::EAST_RONFAURE
                || east_area.binding().area_ordinal != 101
            {
                return Err("--east requires the supported East Ronfaure population.".into());
            }
            let east_objective = Arc::new(area_objective::read(Path::new(&east[2]), &east_area)?);
            let east_loot = Arc::new(area_loot::read(Path::new(&east[3]), &east_area)?);
            let east_shop = Arc::new(area_shop::read(Path::new(&east[4]), &east_area)?);
            let east_content = Content {
                bundle: east_bundle,
                area: east_area,
                objective: Some(east_objective),
                loot: Some(east_loot),
                shop: Some(east_shop),
            };
            if !graph.edges().iter().any(|exit| {
                exit.source() == field_zone && exit.destination() == east_content.bundle.zone
            }) || !graph.edges().iter().any(|exit| {
                exit.source() == east_content.bundle.zone && exit.destination() == field_zone
            }) {
                return Err("Configured connections need both West/East Ronfaure exits.".into());
            }
            contents.push(east_content);
            for (name, args, zone, ordinal) in [
                (
                    "La Theine",
                    latheine_args,
                    world_host::connections::LA_THEINE,
                    102,
                ),
                (
                    "Valkurm",
                    valkurm_args,
                    world_host::connections::VALKURM,
                    103,
                ),
            ] {
                let Some(args) = args else { continue };
                if target_level <= 10 {
                    return Err(format!("--{name} is for progression above level10."));
                }
                let pack_bundle = ExplorationBundle::read(Path::new(&args[0]))?;
                let pack_area = Arc::new(area::read(Path::new(&args[1]))?);
                if pack_area.binding().scene != pack_bundle.zone
                    || pack_bundle.zone != zone
                    || pack_area.binding().area_ordinal != ordinal
                {
                    return Err(format!("--{name} requires its supported campaign pack."));
                }
                let pack_objective =
                    Arc::new(area_objective::read(Path::new(&args[2]), &pack_area)?);
                let pack_loot = Arc::new(area_loot::read(Path::new(&args[3]), &pack_area)?);
                let pack_shop = Arc::new(area_shop::read(Path::new(&args[4]), &pack_area)?);
                let pack_content = Content {
                    bundle: pack_bundle,
                    area: pack_area,
                    objective: Some(pack_objective),
                    loot: Some(pack_loot),
                    shop: Some(pack_shop),
                };
                contents.push(pack_content);
            }
        } else if target_level > 5 {
            return Err(
                "Town progression above level5 requires the connected --east route.".into(),
            );
        }
        Arc::clone(&graph)
    } else {
        if east_args.is_some() || latheine_args.is_some() || valkurm_args.is_some() {
            return Err(
                "Connected campaign packs require --town (unexpected staged area arguments)."
                    .to_string(),
            );
        }
        contents.push(field);
        Arc::new(world_host::connections::Graph::default())
    };
    if target_level > 12 && contents.len() < 4 {
        return Err("Levels above12 require the connected La Theine pack.".into());
    }
    if target_level > 16 && contents.len() < 5 {
        return Err("Levels above16 require the connected Valkurm pack.".into());
    }
    for destination in 1..contents.len() {
        if !graph_reaches(&connections, &contents, 0, destination)
            || !graph_reaches(&connections, &contents, destination, 0)
        {
            return Err(format!(
                "Campaign area {} has no reciprocal walking route to town",
                contents[destination].bundle.zone
            ));
        }
    }
    // Validate all references/terrain before creating any output.
    for content in &contents {
        content.authority()?;
    }
    std::fs::create_dir(root).map_err(|e| format!("Exclusive output directory: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    let mut report = String::new();
    for job in jobs {
        let directory = root.join(format!("{job:?}"));
        let row = match Play::new(&contents, 0, connections.clone(), &directory, job)
            .and_then(|play| play.run(target_level))
        {
            Ok(row) => row,
            Err(error) => {
                report.push_str(&format!("FAIL job={job:?} error={error}\n"));
                std::fs::write(root.join("report.txt"), format!("FAIL\n{report}"))
                    .map_err(|write_error| write_error.to_string())?;
                return Err(error);
            }
        };
        println!("PASS {row}");
        report.push_str(&row);
        report.push('\n');
        std::fs::write(root.join("report.txt"), format!("RUNNING\n{report}"))
            .map_err(|e| e.to_string())?;
    }
    std::fs::write(root.join("report.txt"), format!("PASS\n{report}"))
        .map_err(|e| e.to_string())?;
    Ok(())
}
