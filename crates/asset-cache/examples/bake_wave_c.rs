//! Fresh regional population stage: small owned identity tables, cached terrain
//! and explicitly assigned cached creature proxies. Never reads owned geometry.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding as Visual, Definition as Presentation, Kind},
    bundle::ExplorationBundle,
    creature_registry::Registry,
};
use formats::ftable::FileTables;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use world_core::{
    area::{Definition as Area, Role},
    collision::{BodyObstacle, CollisionWorld, Player},
    regional_content::{self as regional, RegionRole},
};
use world_host::connections::Graph;
#[path = "support/regional_routes_east.rs"]
mod regional_routes_east;
#[path = "support/regional_routes_remote.rs"]
mod regional_routes_remote;
type AuthoredRoute = (u16, u32, &'static [[f32; 3]]);
fn authored_routes() -> impl Iterator<Item = &'static AuthoredRoute> {
    regional_routes_east::ROUTES
        .iter()
        .chain(regional_routes_remote::ROUTES.iter())
}
fn validate_authored_routes(routes: &[AuthoredRoute]) -> Result<(), String> {
    let mut keys = BTreeSet::new();
    for &(ordinal, id, points) in routes {
        if !keys.insert((ordinal, id)) {
            return Err(format!("Duplicate authored approach key {ordinal}/{id:#x}"));
        }
        if !regional::actors(ordinal)?.iter().any(|a| a.id == id) {
            return Err(format!("Unknown authored approach actor {ordinal}/{id:#x}"));
        }
        if points.is_empty()
            || points.len() > 512
            || points
                .iter()
                .any(|p| !Vec3::from(*p).is_finite() || Vec3::from(*p).abs().max_element() > 10000.)
        {
            return Err(format!(
                "Invalid bounded authored approach hints {ordinal}/{id:#x}"
            ));
        }
    }
    Ok(())
}

// These are authored visual assignments to existing presentation actors. They
// deliberately do not claim a decoded retail encounter/model relationship.
const DONORS: &[(&str, u32, u64, &str)] = &[
    (
        "bat",
        0x01064015,
        0xd94f144da7e8f3d9,
        "existing cached bat candidate",
    ),
    (
        "rabbit",
        0x01067007,
        0xece9905b1b42a547,
        "existing cached Sand Hare candidate",
    ),
    (
        "bee",
        0x0106701a,
        0x472fd6731b05e6d5,
        "PROXY: cached Damselfly candidate",
    ),
    (
        "lizard",
        0x0106708a,
        0xd9053ab8485f8fc8,
        "existing cached Hill Lizard candidate",
    ),
    (
        "crab",
        0x0106702b,
        0x136e8d1ef658187d,
        "existing cached Snipper candidate",
    ),
    (
        "goblin",
        0x0107b00a,
        0x1cc7cdbc5996a550,
        "existing cached Goblin candidate",
    ),
    (
        "quadav",
        0x01093023,
        0x5baa5487ae3ea495,
        "existing cached Quadav candidate",
    ),
    (
        "mandragora",
        0x0107b008,
        0xb23fb6a4b4afd9ca,
        "existing cached Mandragora candidate",
    ),
    (
        "yagudo",
        0x01078021,
        0x1b8b340ce198c55e,
        "existing cached Yagudo candidate",
    ),
    (
        "crawler",
        0x0106708a,
        0xd9053ab8485f8fc8,
        "PROXY: cached Hill Lizard; no crawler rig claim",
    ),
    (
        "worm",
        0x0106708a,
        0xd9053ab8485f8fc8,
        "PROXY: cached Hill Lizard; no worm rig claim",
    ),
    (
        "bird",
        0x0106600d,
        0xd9053ab8485f8fc8,
        "PROXY: retained Akbaba candidate shares cached lizard rig",
    ),
    (
        "goobbue",
        0x0109e02d,
        0xab5bc096ba9f5da9,
        "PROXY: cached Gigas; no Goobbue rig claim",
    ),
];

fn bounded(path: &Path, maximum: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| format!("Open {}: {e}", path.display()))?
        .take(maximum as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > maximum {
        return Err(format!("Bounded input too large: {}", path.display()));
    }
    Ok(bytes)
}
fn publish(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| format!("Publish {}: {e}", path.display()))
}
fn owned_table(
    tables: &FileTables,
    root: &Path,
    slot: u32,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let reference = tables
        .resolve(slot as usize)
        .ok_or("Owned table slot missing")?;
    bounded(&FileTables::path_for(root, &reference), limit)
}
fn world(bundle: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(bundle.terrain.indices.as_chunks::<3>().0.iter().map(|t| {
        [
            bundle.terrain.vertices[t[0] as usize].position,
            bundle.terrain.vertices[t[1] as usize].position,
            bundle.terrain.vertices[t[2] as usize].position,
        ]
    }))
}

// Caves may have several floors at the same X/Z. Select the supported floor
// nearest the preserved entry Y, not the highest ray hit. X/Z never changes.
// Motor approach and return must still establish access to the selected floor.
fn nearest_supported_floor(world: &CollisionWorld, xz: Vec2, entry_y: f32) -> Option<Vec3> {
    let mut ceiling = entry_y + 40.;
    let mut best: Option<Vec3> = None;
    for _ in 0..128 {
        let Some(ground) = world.ground(xz, ceiling) else {
            break;
        };
        if ground.height < entry_y - 40. {
            break;
        }
        let home = Vec3::new(xz.x, ground.height, xz.y);
        let supported = [
            Vec3::ZERO,
            Vec3::X * 0.3,
            Vec3::NEG_X * 0.3,
            Vec3::Z * 0.3,
            Vec3::NEG_Z * 0.3,
        ]
        .into_iter()
        .all(|offset| {
            world
                .ground((home + offset).xz(), home.y + 0.1)
                .is_some_and(|hit| (hit.height - home.y).abs() <= 0.1)
        });
        if supported
            && world.can_stand(home, 0.3)
            && best.is_none_or(|old| (home.y - entry_y).abs() < (old.y - entry_y).abs())
        {
            best = Some(home);
        }
        ceiling = ground.height - 0.15;
    }
    best
}

struct MotorProof<'a> {
    world: &'a CollisionWorld,
    graph: &'a Graph,
    scene: u64,
    bodies: Vec<BodyObstacle>,
}
impl MotorProof<'_> {
    fn leg(
        &self,
        mut player: Player,
        to: Vec3,
        tolerance: f32,
        frames: &mut usize,
    ) -> Result<Player, String> {
        let mut idle = 0;
        while *frames > 0 {
            *frames -= 1;
            if player.position.distance(to) <= tolerance
                && !player.motion.extended()
                && self
                    .world
                    .ground(player.position.xz(), player.position.y + 0.2)
                    .is_some_and(|g| (g.height - player.position.y).abs() < 0.1)
                && self.world.can_stand(player.position, 0.3)
                && self
                    .world
                    .segment_hit(player.position + Vec3::Y, to + Vec3::Y)
                    .is_none()
            {
                return Ok(player);
            }
            let direction = (to.xz() - player.position.xz()).normalize_or_zero();
            let before = player.position;
            player.tick_with_obstacles(
                self.world,
                Vec2::new(direction.x, -direction.y),
                0.,
                1. / 60.,
                &self.bodies,
            );
            if self
                .graph
                .edges()
                .iter()
                .any(|e| e.source() == self.scene && e.crossed(before, player.position))
            {
                return Err("Local camp motor path crossed an exit trigger".into());
            }
            idle = if before.distance_squared(player.position) < 0.00001 {
                idle + 1
            } else {
                0
            };
            if idle > 180 {
                break;
            }
        }
        Err(format!("Local camp motor path stalled or exceeded bounded frames: last pose {:?}, goal {:?}, motion {:?}, remaining frames {}",player.position,to,player.motion,*frames))
    }
    fn route(&self, from: Vec3, to: Vec3, waypoints: &[Vec3]) -> Result<Vec3, String> {
        self.route_tolerance(from, to, waypoints, 0.25)
    }
    fn route_tolerance(
        &self,
        from: Vec3,
        to: Vec3,
        waypoints: &[Vec3],
        tolerance: f32,
    ) -> Result<Vec3, String> {
        if self.bodies.iter().any(|b| b.blocks(from)) || !self.world.can_stand(from, 0.3) {
            return Err("Motor proof starts obstructed or unsupported".into());
        }
        let mut player = Player::new(from);
        // One shared bound per route, including all dogleg segments.
        let mut frames = 4800;
        for (index, &waypoint) in waypoints.iter().enumerate() {
            player = self
                .leg(player, waypoint, tolerance, &mut frames)
                .map_err(|e| format!("Intermediate waypoint {index} {waypoint:?}: {e}"))?;
        }
        Ok(self.leg(player, to, 2.2, &mut frames)?.position)
    }
    fn authored(
        &self,
        from: Vec3,
        to: Vec3,
        spawn: Vec3,
        offsets: &[[f32; 3]],
    ) -> Result<WalkProof, String> {
        let mut waypoints = Vec::new();
        for (index, offset) in offsets.iter().enumerate() {
            let point = spawn + Vec3::from(*offset);
            // A walking sample may lie on a slope. Apply the real Player's
            // standing rule and recorded floor hint, not stationary NPC feet.
            if !point.is_finite()
                || !self
                    .world
                    .ground(point.xz(), point.y + 0.2)
                    .is_some_and(|g| (g.height - point.y).abs() <= 0.1)
                || !self.world.can_stand(point, 0.3)
            {
                return Err(format!("Authored waypoint {index} {point:?} has unsupported/wrong-floor Player standing hint"));
            }
            if self.bodies.iter().any(|body| body.blocks(point)) {
                return Err(format!(
                    "Authored waypoint {index} {point:?} is occupied by an actor body"
                ));
            }
            waypoints.push(point);
        }
        let reached = self.route_tolerance(from, to, &waypoints, 0.08)?;
        Ok(WalkProof {
            reached,
            waypoints,
            waypoint_tolerance: 0.08,
        })
    }
}
#[derive(Debug)]
struct WalkProof {
    reached: Vec3,
    waypoints: Vec<Vec3>,
    waypoint_tolerance: f32,
}
fn motor_proof<'a>(world: &'a CollisionWorld, graph: &'a Graph, area: &Area) -> MotorProof<'a> {
    MotorProof {
        world,
        graph,
        scene: area.binding().scene,
        bodies: area
            .actors()
            .iter()
            .map(|a| BodyObstacle {
                feet: a.home,
                radius: a.radius,
                height: a.height,
            })
            .collect(),
    }
}
#[derive(Debug)]
struct ReturnProof {
    reached: Vec3,
    waypoints: Vec<Vec3>,
    strategy: &'static str,
    waypoint_tolerance: f32,
}
// Prefer recorded forward bends reversed. A direct forward motor can also
// slide along terrain without explicit bends, so a bounded fresh return search
// remains available. Both strategies run actual physics; neither infers access.
fn verify_return(
    world: &CollisionWorld,
    graph: &Graph,
    area: &Area,
    forward: &WalkProof,
    to: Vec3,
) -> Result<ReturnProof, String> {
    let reverse = forward.waypoints.iter().rev().copied().collect::<Vec<_>>();
    let recorded_error = match motor_proof(world, graph, area).route_tolerance(
        forward.reached,
        to,
        &reverse,
        forward.waypoint_tolerance,
    ) {
        Ok(reached) => {
            return Ok(ReturnProof {
                reached,
                waypoints: reverse,
                strategy: "recorded-reverse",
                waypoint_tolerance: forward.waypoint_tolerance,
            })
        }
        Err(error) => error,
    };
    // walk() never calls verify_return(), so this fallback cannot recurse.
    match walk(world,graph,area,forward.reached,to) {
        Ok(fresh)=>Ok(ReturnProof {reached:fresh.reached,waypoints:fresh.waypoints,strategy:"fresh-bounded-search",waypoint_tolerance:fresh.waypoint_tolerance}),
        Err(error)=>Err(format!("Return motor route unsupported: area {} {:?} -> {:?}; recorded reversed bends {:?} failed ({recorded_error}); fresh bounded return failed ({error})",area.binding().area_ordinal,forward.reached,to,reverse)),
    }
}

fn walk(
    world: &CollisionWorld,
    graph: &Graph,
    area: &Area,
    from: Vec3,
    to: Vec3,
) -> Result<WalkProof, String> {
    let proof = motor_proof(world, graph, area);
    let direct_error = match proof.route(from, to, &[]) {
        Ok(reached) => {
            return Ok(WalkProof {
                reached,
                waypoints: Vec::new(),
                waypoint_tolerance: 0.25,
            })
        }
        Err(error) => error,
    };
    let delta = to.xz() - from.xz();
    let length = delta.length();
    if length < 0.01 {
        return Err(format!("Local motor path has no supported movement span: area {} {from:?} -> {to:?}; {direct_error}",area.binding().area_ordinal));
    }
    let direction = delta.normalize_or_zero();
    let blocker = area
        .actors()
        .iter()
        .filter_map(|actor| {
            // The target remains in every motor collision list. Only planning
            // ignores it: the final interaction approach stops outside its body.
            if actor.home.distance_squared(to) < 0.0001 {
                return None;
            }
            let along = (actor.home.xz() - from.xz()).dot(direction);
            if along <= 0. || along >= length {
                return None;
            }
            let closest = from.xz() + direction * along;
            let y = from.y + (to.y - from.y) * (along / length);
            (actor.home.xz().distance(closest) < actor.radius + 0.3 + 0.25
                && actor.home.y < y + 1.8
                && actor.home.y + actor.height > y)
                .then_some((along, actor))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let (along, longitudinal, laterals, obstruction): (f32, f32, [f32; 6], String) = match blocker {
        Some((along, blocker)) => (
            along,
            2.,
            [1.5, -1.5, 2.5, -2.5, 4., -4.],
            format!("actor {:#x}", blocker.id),
        ),
        // A direct route may meet a rock or wall without any intervening NPC.
        // Six deterministic midpoint doglegs test actual terrain clearance;
        // unsupported waypoints or unsuccessful motors remain hard failures.
        None => (
            length * 0.5,
            (length * 0.25).min(4.),
            [4., -4., 8., -8., 16., -16.],
            String::from("terrain midpoint"),
        ),
    };
    let perpendicular = Vec2::new(-direction.y, direction.x);
    // At most six private doglegs around the NPC or the route midpoint.
    // Sampling transient player waypoints never changes any actor coordinates.
    // Each retry begins at the same original simulated pose; no teleport is
    // used within a successful motor route, and every tick checks all bodies.
    let mut detour_error = String::from("No supported dogleg candidate");
    for lateral in laterals {
        let mut waypoints = Vec::new();
        for position in [along - longitudinal, along + longitudinal] {
            let xz = from.xz() + direction * position + perpendicular * lateral;
            let hint_y = from.y + (to.y - from.y) * (position / length).clamp(0., 1.);
            if let Some(home) = nearest_supported_floor(world, xz, hint_y)
                .filter(|home| !proof.bodies.iter().any(|b| b.blocks(*home)))
            {
                waypoints.push(home);
            } else {
                detour_error = format!("Unsupported or occupied transient dogleg waypoint {xz:?}");
                break;
            }
        }
        if waypoints.len() != 2 {
            continue;
        }
        match proof.route(from, to, &waypoints) {
            Ok(reached) => {
                return Ok(WalkProof {
                    reached,
                    waypoints,
                    waypoint_tolerance: 0.25,
                })
            }
            Err(error) => detour_error = error,
        }
    }
    Err(format!("Local motor path unsupported: area {} {:?} -> {:?}; {direct_error}; six bounded doglegs around {obstruction} exhausted ({detour_error}); repair authored offset or route",area.binding().area_ordinal,from,to))
}

fn approach(
    world: &CollisionWorld,
    graph: &Graph,
    area: &Area,
    spawn: Vec3,
    actor: &world_core::area::Actor,
) -> Result<WalkProof, String> {
    if let Some(&(_, _, offsets)) = authored_routes()
        .find(|&&(ordinal, id, _)| ordinal == area.binding().area_ordinal && id == actor.id)
    {
        // Authored policies are explicit: a failed hint/motor is reported as a
        // hard diagnostic failure, never silently replaced by another route.
        motor_proof(world, graph, area)
            .authored(spawn, actor.home, spawn, offsets)
            .map_err(|e| {
                format!(
                    "Authored approach {} actor {:#x}: {e}",
                    area.binding().area_ordinal,
                    actor.id
                )
            })
    } else {
        walk(world, graph, area, spawn, actor.home)
    }
}

fn main() -> Result<(), String> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("bake_wave_c SOURCE_CATALOG.areas OWNED_ROOT NEW_OUTPUT_DIRECTORY".into());
    }
    let source = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let source_root = source.parent().ok_or("Catalog parent")?;
    let owned = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let requested = Path::new(&args[2]);
    let out = requested
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?
        .join(requested.file_name().ok_or("Output name")?);
    if out.starts_with(&owned) || out == source_root {
        return Err("Output must be a fresh private cache outside the owned installation".into());
    }
    let catalog =
        String::from_utf8(bounded(&source, 2 * 1024 * 1024)?).map_err(|e| e.to_string())?;
    let mut lines = catalog.lines();
    if lines.next() != Some("FFXI_AREAS_V1") {
        return Err("Expected FFXI_AREAS_V1".into());
    }
    let mut rows = Vec::<Vec<String>>::new();
    for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let mut row = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if row.len() != 8 {
            return Err("Wave C requires eight explicit catalog columns".into());
        }
        for item in &mut row[1..] {
            if item != "-" {
                *item = source_root
                    .join(&*item)
                    .canonicalize()
                    .map_err(|e| format!("Catalog reference {item}: {e}"))?
                    .to_string_lossy()
                    .into_owned();
            }
        }
        rows.push(row);
    }
    if rows.len() != 84 {
        return Err("Wave C requires the complete 84-area Wave B catalog".into());
    }
    let mut areas = rows
        .iter()
        .map(|row| area::read(Path::new(&row[2])))
        .collect::<Result<Vec<_>, _>>()?;
    if regional::validate_catalog(&areas)? {
        return Err("Source already has regional actors; use the historical Wave B catalog".into());
    }
    let graph_path = source_root.join("rank-ten.connections");
    let graph = Graph::read(&graph_path)?;
    if graph.edges().len() != 198 {
        return Err("Expected unchanged 198 walking exits".into());
    }
    graph.validate_catalog(&areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>())?;
    let mut donors = BTreeMap::<String, (u64, f32, f32, PathBuf)>::new();
    let mut audit = String::from("# Wave C authored regional cache\n\nSource actor IDs, rows and names are checked against bounded owned name tables. Placements, levels, rewards, visual assignments and collision approaches are authored. No retail spawn/model join is asserted. No original terrain/model DAT is read. Cached bundle bodies are decoded for collision; this is not a native renderer or visual quality check.\n\n## Explicit cached visual donors\n\n");
    for &(key, id, identity, explanation) in DONORS {
        let (i, before) = areas
            .iter()
            .enumerate()
            .find(|(_, a)| a.actor(id).is_some())
            .ok_or_else(|| format!("Missing known visual donor {id:#x}"))?;
        let visual = area_presentation::read(Path::new(&rows[i][4]), before)?;
        let binding = visual
            .binding(id)
            .ok_or("Donor presentation binding missing")?;
        if binding.kind != Kind::RegisteredCreature || binding.model != identity {
            return Err(format!("Known donor {id:#x} visual changed"));
        }
        let references = Registry::references(Path::new(&rows[i][7]))?;
        let cached = references
            .into_iter()
            .find(|(hash, _)| *hash == identity)
            .ok_or("Donor cache reference missing")?
            .1;
        donors.insert(key.into(), (identity, binding.scale, binding.yaw, cached));
        audit.push_str(&format!(
            "- {key}: old actor {id:#010x}, cached rig {identity:016x}, {explanation}.\n"
        ));
    }
    validate_authored_routes(&authored_routes().copied().collect::<Vec<_>>())?;
    let tables = FileTables::open(&owned).map_err(|e| e.to_string())?;
    let area_names = owned_table(&tables, &owned, 55465, 64 * 1024)?;
    // create_dir, not create_dir_all: neither old stages nor failed partial
    // stages can be silently overwritten by a repeat invocation.
    fs::create_dir(&out).map_err(|e| format!("Fresh stage required {}: {e}", out.display()))?;
    fs::create_dir(out.join("models")).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(source_root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_name().to_string_lossy().ends_with(".rules")
            || entry
                .file_name()
                .to_string_lossy()
                .ends_with(".connections")
        {
            publish(
                &out.join(entry.file_name()),
                &bounded(&entry.path(), 2 * 1024 * 1024)?,
            )?;
        }
    }
    for (name, source) in regional::sources() {
        publish(&out.join(name), source.as_bytes())?;
    }
    audit.push_str("\nAll interactables use explicit visible AuthoredBook boards. Creature files are hardlinks/copies of the specified converted caches inside this stage's registry root. Remaining native model fidelity is Wave G work.\n\n## Checked placements and local motor approaches\n\n");
    let mut copied = BTreeSet::new();
    let mut combat = 0;
    let mut added = 0;
    let mut failures = Vec::new();
    for region in regional::regions()? {
        let result = (|| -> Result<(), String> {
            let i = areas
                .iter()
                .position(|a| a.binding().area_ordinal == region.ordinal)
                .ok_or("Missing regional scene")?;
            let before = &areas[i];
            let entity_names = owned_table(&tables, &owned, region.entity_slot, 32 * 1024)?;
            area::verify_sources(before, &entity_names, &area_names)?;
            if region.role == RegionRole::Transit {
                regional::validate_area(before)?;
                audit.push_str(&format!("- {}: transit; zero actors, exact old binding/spawn and sidecars; bounded identity sources checked. Existing route geometry remains the historical catalog's responsibility.\n", rows[i][0]));
                return Ok(());
            }
            if !before.actors().is_empty() {
                return Err("Regional population was not empty in historical source".into());
            }
            if [3, 5, 6, 7]
                .into_iter()
                .any(|column| rows[i][column] != "-")
            {
                return Err("Unexpected historical regional objective/loot/shop/registry; explicit migration needed".into());
            }
            let bundle = ExplorationBundle::read(Path::new(&rows[i][1]))?;
            let world = world(&bundle);
            let spawn = before.spawn().ok_or("Historical regional spawn missing")?;
            let specs = regional::actors(region.ordinal)?;
            let mut placements = Vec::new();
            let mut placement_failures = Vec::new();
            for spec in &specs {
                let result = (|| -> Result<Placement, String> {
                    let xz = spawn.xz() + Vec2::from(spec.offset);
                    let home = nearest_supported_floor(&world, xz, spawn.y).ok_or_else(|| format!("No supported cached floor near preserved-entry Y: area {} actor {:#x} fixed X/Z {:?}; repair packet offset {:?}",region.ordinal,spec.id,xz,spec.offset))?;
                    if graph
                        .edges()
                        .iter()
                        .filter(|e| e.destination() == before.binding().scene)
                        .any(|e| {
                            let arrival = e.arrival_hint().0;
                            (arrival.y - home.y).abs() < 2. && arrival.xz().distance(home.xz()) < 3.
                        })
                    {
                        return Err(format!(
                            "Regional actor {:#x} obstructs a route arrival",
                            spec.id
                        ));
                    }
                    if graph
                        .edges()
                        .iter()
                        .filter(|e| e.source() == before.binding().scene)
                        .any(|e| {
                            e.crossed(home - Vec3::X * 3., home + Vec3::X * 3.)
                                || e.crossed(home + Vec3::X * 3., home - Vec3::X * 3.)
                                || e.crossed(home - Vec3::Z * 3., home + Vec3::Z * 3.)
                                || e.crossed(home + Vec3::Z * 3., home - Vec3::Z * 3.)
                        })
                    {
                        return Err(format!(
                            "Regional actor {:#x} is too close to a route trigger",
                            spec.id
                        ));
                    }
                    Ok(Placement {
                        id: spec.id,
                        home,
                        radius: 0.3,
                        height: 1.8,
                        role: spec.role,
                    })
                })();
                match result {
                    Ok(placement) => placements.push(placement),
                    Err(error) => placement_failures.push(error),
                }
            }
            if !placement_failures.is_empty() {
                return Err(format!(
                    "{} actor placement failures:\n{}",
                    placement_failures.len(),
                    placement_failures.join("\n")
                ));
            }
            let next = area::convert_with_spawn(
                SourceBinding {
                    scene: before.binding().scene,
                    area_ordinal: region.ordinal,
                    entity_slot: region.entity_slot,
                },
                &entity_names,
                &area_names,
                &placements,
                &world,
                Some(spawn),
            )?;
            before.validate_extension(&next)?;
            regional::validate_area(&next)?;
            for spec in &specs {
                let actor = next.actor(spec.id).ok_or("Converted actor missing")?;
                if actor.source_row != spec.row || actor.name != spec.name {
                    return Err(
                        "Converted actor disagrees with checked source specification".into(),
                    );
                }
            }
            let stem = format!("regional-{}", region.ordinal);
            let mut visual_bindings = Vec::new();
            let mut models = BTreeSet::new();
            for spec in &specs {
                let (kind, model, scale, yaw) = if spec.role == Role::Hostile {
                    let &(identity, scale, yaw, ref source) = donors
                        .get(&spec.visual)
                        .ok_or("Unknown explicit visual key")?;
                    if copied.insert(identity) {
                        let destination = out.join(format!("models/{identity:016x}.creature"));
                        if fs::hard_link(source, &destination).is_err() {
                            fs::copy(source, &destination).map_err(|e| e.to_string())?;
                        }
                    }
                    models.insert(identity);
                    (Kind::RegisteredCreature, identity, scale, yaw)
                } else {
                    (Kind::AuthoredBook, 0, 1., 0.)
                };
                visual_bindings.push(Visual {
                    id: spec.id,
                    kind,
                    model,
                    scale,
                    yaw,
                });
            }
            let old_presentation = area_presentation::read(Path::new(&rows[i][4]), before)?;
            let presentation = Presentation::new_with_hume(
                &next,
                old_presentation.creature(),
                old_presentation.hume(),
                visual_bindings,
            )?;
            if !old_presentation.bindings().is_empty() {
                return Err(
                "Historical empty region has presentation bindings; explicit preservation needed"
                    .into(),
            );
            }
            let registry_path = out.join(format!("{stem}.creatures"));
            if !models.is_empty() {
                let mut manifest = String::from("FFXI_CREATURES_V1\n");
                for hash in models {
                    manifest.push_str(&format!("{hash:016x}\tmodels/{hash:016x}.creature\n"));
                }
                publish(&registry_path, manifest.as_bytes())?;
                rows[i][7] = registry_path.to_string_lossy().into_owned();
            }
            let registry = if rows[i][7] == "-" {
                Registry::default()
            } else {
                Registry::read(&registry_path)?
            };
            presentation.validate_registry(
                &next,
                bundle.creature.as_ref(),
                Some(&bundle.character),
                &registry,
            )?;
            let mut actor_failures = Vec::new();
            for actor in next.actors() {
                let proof = (|| -> Result<(WalkProof, ReturnProof), String> {
                    let forward = approach(&world, &graph, &next, spawn, actor)
                        .map_err(|e| format!("Actor {:#x} forward proof: {e}", actor.id))?;
                    let returned = verify_return(&world, &graph, &next, &forward, spawn)
                        .map_err(|e| format!("Actor {:#x} return proof: {e}", actor.id))?;
                    Ok((forward, returned))
                })();
                match proof {
                Ok((forward,returned))=>audit.push_str(&format!("- {} actor {:#010x}, row {}, {}: fixed offset {:?}, grounded {:?}; reached {:?}, forward bends {:?} tolerance {}m; actual motor approach/return checked, return strategy {}, return bends {:?} tolerance {}m, return reached {:?}.\n",rows[i][0],actor.id,actor.source_row,actor.name,specs.iter().find(|s|s.id==actor.id).ok_or("Missing actor spec")?.offset,actor.home,forward.reached,forward.waypoints,forward.waypoint_tolerance,returned.strategy,returned.waypoints,returned.waypoint_tolerance,returned.reached)),
                Err(error)=>actor_failures.push(error),
            }
            }
            if !actor_failures.is_empty() {
                return Err(format!(
                    "{} actor motor proof failures:\n{}",
                    actor_failures.len(),
                    actor_failures.join("\n")
                ));
            }
            let population_path = out.join(format!("{stem}.area"));
            let presentation_path = out.join(format!("{stem}.presentation"));
            area::write(&population_path, &next)?;
            area_presentation::write(&presentation_path, &presentation)?;
            rows[i][2] = population_path.to_string_lossy().into_owned();
            rows[i][4] = presentation_path.to_string_lossy().into_owned();
            if let Some(definition) = regional::objective(&next)? {
                let path = out.join(format!("{stem}.objective"));
                asset_cache::area_objective::write(&path, &definition)?;
                rows[i][3] = path.to_string_lossy().into_owned();
                combat += 1;
            }
            if let Some(definition) = regional::loot(&next)? {
                let path = out.join(format!("{stem}.loot"));
                asset_cache::area_loot::write(&path, &definition)?;
                rows[i][5] = path.to_string_lossy().into_owned();
            }
            added += next.actors().len();
            println!("PASS area {} {}: {} source-checked authored actors, exact old binding/spawn, cached collision/motor paths and explicit cached proxies", region.ordinal, rows[i][0], next.actors().len());
            areas[i] = next;
            Ok(())
        })();
        if let Err(error) = result {
            let failure = format!("Region {} {:?}: {error}", region.ordinal, region.role);
            eprintln!("FAIL {failure}");
            failures.push(failure);
        }
    }
    if !failures.is_empty() {
        let report=format!("# INCOMPLETE Wave C diagnostic stage\n\nNo world-wave-c.areas has been published. This stage contains partial diagnostic sidecars and must not be selected as a completed catalog. All actor coordinates remained fixed; failed validation/motor checks have not been waived.\n\n## Failed regions\n\n{}\n\n{}",failures.join("\n\n"),audit);
        if let Err(error) = publish(&out.join("README-wave-c-diagnostic.md"), report.as_bytes()) {
            failures.push(format!("Write diagnostic report: {error}"));
        }
        return Err(format!(
            "Wave C incomplete: {} region/report failures; final catalog REFUSED.\n{}",
            failures.len(),
            failures.join("\n")
        ));
    }
    if combat != 15 || !regional::validate_catalog(&areas)? {
        return Err("Incomplete regional objective/role pack".into());
    }
    let mut result = String::from("FFXI_AREAS_V1\n");
    for row in rows {
        result.push_str(&row.join("\t"));
        result.push('\n');
    }
    publish(&out.join("world-wave-c.areas"), result.as_bytes())?;
    publish(&out.join("README-wave-c.md"), audit.as_bytes())?;
    println!("PASS fresh Wave C stage: 84 original bundle references, 198 unchanged walking exits, 16 populated former empty areas, {added} new actors, 15 exact objective/loot definitions; Middle Delkfutt unchanged transit. No profile writes. Native rendering, full route traversal and retail placement/model fidelity are not established by this bake.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn floor(x0: f32, x1: f32, z0: f32, z1: f32) -> Vec<[[f32; 3]; 3]> {
        vec![
            [[x0, 0., z0], [x0, 0., z1], [x1, 0., z1]],
            [[x0, 0., z0], [x1, 0., z1], [x1, 0., z0]],
        ]
    }
    fn area() -> Area {
        use world_core::area::{Actor, Binding};
        Area::new_with_spawn(
            Binding {
                scene: 12345,
                area_ordinal: 108,
                entity_slot: 6828,
                entity_source: 11,
                area_source: 12,
            },
            vec![
                Actor {
                    id: 4,
                    source_row: 1,
                    name: "Manual".into(),
                    home: Vec3::new(0., 0., -6.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                },
                Actor {
                    id: 5,
                    source_row: 2,
                    name: "Lizard".into(),
                    home: Vec3::new(0., 0., -25.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                },
            ],
            Vec3::ZERO,
        )
        .unwrap()
    }
    fn proof<'a>(world: &'a CollisionWorld, graph: &'a Graph, area: &Area) -> MotorProof<'a> {
        MotorProof {
            world,
            graph,
            scene: area.binding().scene,
            bodies: area
                .actors()
                .iter()
                .map(|a| BodyObstacle {
                    feet: a.home,
                    radius: a.radius,
                    height: a.height,
                })
                .collect(),
        }
    }
    #[test]
    fn authored_keys_reject_duplicates_unknown_actors_and_nonfinite_or_empty_hints() {
        let valid: AuthoredRoute = (115, 0x01073006, &[[0., 0., -2.]]);
        validate_authored_routes(&[valid]).unwrap();
        assert!(validate_authored_routes(&[valid, valid])
            .unwrap_err()
            .contains("Duplicate"));
        assert!(validate_authored_routes(&[(115, 4, &[[0., 0., -2.]])]).is_err());
        assert!(validate_authored_routes(&[(115, 0x01073006, &[[f32::NAN, 0., 0.]])]).is_err());
        assert!(validate_authored_routes(&[(115, 0x01073006, &[])]).is_err());
    }
    #[test]
    fn authored_transient_hints_use_player_slope_policy_and_strict_motor_tolerance() {
        let triangles = floor(-10., 10., -20., 5.).into_iter().map(|triangle| {
            triangle.map(|mut p| {
                p[1] = p[2] * 0.4;
                p
            })
        });
        let world = CollisionWorld::new(triangles);
        let graph = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        let proof = MotorProof {
            world: &world,
            graph: &graph,
            scene: 12345,
            bodies: Vec::new(),
        };
        let via = Vec3::new(0., -2., -5.);
        // A21.8-degree walking ramp exceeds stationary NPC flat-foot policy.
        assert!(nearest_supported_floor(&world, via.xz(), via.y).is_none());
        let to = Vec3::new(0., -4., -10.);
        let route = proof
            .authored(Vec3::ZERO, to, Vec3::ZERO, &[[0., -2., -5.]])
            .unwrap();
        assert_eq!(route.waypoint_tolerance, 0.08);
        assert!(route.reached.distance(to) <= 2.2);
        assert!(proof
            .authored(Vec3::ZERO, to, Vec3::ZERO, &[[0., -1., -5.]])
            .unwrap_err()
            .contains("wrong-floor"));
        let occupied = MotorProof {
            world: &world,
            graph: &graph,
            scene: 12345,
            bodies: vec![BodyObstacle {
                feet: via,
                radius: 0.3,
                height: 1.8,
            }],
        };
        assert!(occupied
            .authored(Vec3::ZERO, to, Vec3::ZERO, &[[0., -2., -5.]])
            .unwrap_err()
            .contains("occupied"));
    }
    #[test]
    fn real_motor_doglegs_around_manual_and_returns_without_moving_actors() {
        let world = CollisionWorld::new(floor(-20., 20., -40., 5.));
        let graph = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        let area = area();
        let before = area.encode();
        let to = area.actor(5).unwrap().home;
        assert!(proof(&world, &graph, &area)
            .route(Vec3::ZERO, to, &[])
            .is_err());
        let reached = walk(&world, &graph, &area, Vec3::ZERO, to).unwrap();
        assert!(reached.reached.distance(to) <= 2.2);
        let returned = verify_return(&world, &graph, &area, &reached, Vec3::ZERO).unwrap();
        assert!(returned.reached.length() <= 2.2);
        assert_eq!(area.encode(), before);
    }
    fn without_manual(area: &Area) -> Area {
        Area::new_with_spawn(
            area.binding(),
            area.actors()
                .iter()
                .filter(|a| a.id != 4)
                .cloned()
                .collect(),
            area.spawn().unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn real_motor_midpoint_doglegs_around_short_terrain_wall_and_returns() {
        let mut triangles = floor(-20., 20., -40., 5.);
        triangles.extend([
            [[-3., 0., -12.], [-3., 5., -12.], [3., 5., -12.]],
            [[-3., 0., -12.], [3., 5., -12.], [3., 0., -12.]],
        ]);
        let world = CollisionWorld::new(triangles);
        let graph = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        let area = without_manual(&area());
        let before = area.encode();
        let to = area.actor(5).unwrap().home;
        assert!(proof(&world, &graph, &area)
            .route(Vec3::ZERO, to, &[])
            .is_err());
        let reached = walk(&world, &graph, &area, Vec3::ZERO, to).unwrap();
        assert!(reached.reached.distance(to) <= 2.2);
        assert!(
            verify_return(&world, &graph, &area, &reached, Vec3::ZERO)
                .unwrap()
                .reached
                .length()
                <= 2.2
        );
        assert_eq!(area.encode(), before);
    }
    #[test]
    fn direct_forward_wall_slide_uses_actual_bounded_return_fallback() {
        let mut triangles = floor(-20., 20., -40., 5.);
        // Forward diagonal steering slides toward the open right end. A new
        // straight return aims left into the face, so it needs a real dogleg.
        triangles.extend([
            [[-20., 0., -10.], [-20., 5., -10.], [3., 5., -10.]],
            [[-20., 0., -10.], [3., 5., -10.], [3., 0., -10.]],
        ]);
        let world = CollisionWorld::new(triangles);
        let graph = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        let template = without_manual(&area());
        let mut actors = template.actors().to_vec();
        actors[0].home.x = 5.;
        let area = Area::new_with_spawn(template.binding(), actors, Vec3::ZERO).unwrap();
        let before = area.encode();
        let to = area.actor(5).unwrap().home;
        let forward = walk(&world, &graph, &area, Vec3::ZERO, to).unwrap();
        assert!(forward.waypoints.is_empty());
        assert!(proof(&world, &graph, &area)
            .route(forward.reached, Vec3::ZERO, &[])
            .is_err());
        let returned = verify_return(&world, &graph, &area, &forward, Vec3::ZERO).unwrap();
        assert_eq!(returned.strategy, "fresh-bounded-search");
        assert_eq!(returned.waypoints.len(), 2);
        assert!(returned.reached.length() <= 2.2);
        assert_eq!(area.encode(), before);
    }
    fn corridor(a: Vec2, b: Vec2) -> Vec<[[f32; 3]; 3]> {
        let direction = (b - a).normalize();
        let side = Vec2::new(-direction.y, direction.x) * 0.55;
        let start = a - direction * 0.8;
        let end = b + direction * 0.8;
        let point = |p: Vec2| [p.x, 0., p.y];
        let (la, lb, ra, rb) = (
            point(start + side),
            point(end + side),
            point(start - side),
            point(end - side),
        );
        vec![[la, lb, rb], [la, rb, ra]]
    }
    #[test]
    fn saved_forward_bends_motor_verify_return_on_asymmetric_supported_corridor() {
        let first = Vec2::new(4., -8.5);
        let second = Vec2::new(4., -16.5);
        let target = Vec2::new(0., -25.);
        let mut triangles = corridor(Vec2::ZERO, first);
        triangles.extend(corridor(first, second));
        triangles.extend(corridor(second, target));
        let world = CollisionWorld::new(triangles);
        let graph = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        let area = without_manual(&area());
        let before = area.encode();
        let to = area.actor(5).unwrap().home;
        let forward = walk(&world, &graph, &area, Vec3::ZERO, to).unwrap();
        assert_eq!(
            forward.waypoints,
            [Vec3::new(4., 0., -8.5), Vec3::new(4., 0., -16.5)]
        );
        // The reached pose stops short of the NPC. Its recomputed midpoint
        // candidates leave the narrow supported corridor; saved bends do not.
        assert!(walk(&world, &graph, &area, forward.reached, Vec3::ZERO).is_err());
        let returned = verify_return(&world, &graph, &area, &forward, Vec3::ZERO).unwrap();
        assert_eq!(returned.strategy, "recorded-reverse");
        assert!(returned.reached.length() <= 2.2);
        assert_eq!(area.encode(), before);
    }
    #[test]
    fn real_motor_rejects_doglegs_through_solid_terrain_or_unsupported_floors() {
        let mut triangles = floor(-20., 20., -40., 5.);
        triangles.extend([
            [[-20., 0., -12.], [-20., 5., -12.], [20., 5., -12.]],
            [[-20., 0., -12.], [20., 5., -12.], [20., 0., -12.]],
        ]);
        let wall = CollisionWorld::new(triangles);
        let mut islands = floor(-20., 20., -7., 5.);
        islands.extend(floor(-20., 20., -40., -16.));
        let gap = CollisionWorld::new(islands);
        let graph = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        let area = area();
        let to = area.actor(5).unwrap().home;
        assert!(walk(&wall, &graph, &area, Vec3::ZERO, to).is_err());
        let failure = walk(&gap, &graph, &area, Vec3::ZERO, to).unwrap_err();
        assert!(failure.contains("Unsupported or occupied transient dogleg waypoint"));
        let terrain_only = without_manual(&area);
        assert!(walk(&wall, &graph, &terrain_only, Vec3::ZERO, to)
            .unwrap_err()
            .contains("terrain midpoint"));
        assert!(walk(&gap, &graph, &terrain_only, Vec3::ZERO, to)
            .unwrap_err()
            .contains("Unsupported or occupied transient dogleg waypoint"));
    }
    #[test]
    fn real_motor_doglegs_still_reject_directed_exit_crossings() {
        let world = CollisionWorld::new(floor(-20., 20., -40., 5.));
        let area = area();
        let graph=Graph::parse(format!("FFXI_CONNECTIONS_V1\n{:016x}\t{:016x}\tZ\t-12\t-1\t-20\t20\t-2\t4\t0\t0\t-15\t0\t0\n",area.binding().scene,12346).as_bytes()).unwrap();
        let to = area.actor(5).unwrap().home;
        let waypoints = [Vec3::new(1.5, 0., -4.), Vec3::new(1.5, 0., -8.)];
        let failure = proof(&world, &graph, &area)
            .route(Vec3::ZERO, to, &waypoints)
            .unwrap_err();
        assert!(failure.contains("exit trigger"));
        assert!(walk(&world, &graph, &area, Vec3::ZERO, to)
            .unwrap_err()
            .contains("exit trigger"));
        let terrain_only = without_manual(&area);
        assert!(walk(&world, &graph, &terrain_only, Vec3::ZERO, to)
            .unwrap_err()
            .contains("exit trigger"));
    }
}
