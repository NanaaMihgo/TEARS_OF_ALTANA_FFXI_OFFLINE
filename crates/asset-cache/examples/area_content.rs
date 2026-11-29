//! Private area sidecar authoring/checking. No inferred spawns or source scripts.
//! Plan rows: <id> <hostile|interactable> <x> <y> <z> <radius> <height>.
//! FFXI_DATA_DIR is required only for bake/source-check. Runtime check loads the
//! existing scene and sidecar, independently of the owned installation.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    bundle::ExplorationBundle,
};
use glam::{Vec2, Vec3};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    area::{Definition, Role},
    authority::Authority,
    collision::CollisionWorld,
};

fn bounded(path: &Path, bound: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open {}: {e}", path.display()))?
        .take(bound as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > bound {
        return Err("Input exceeds calibrated bound.".into());
    }
    Ok(bytes)
}
fn number(s: &str) -> Result<u32, String> {
    if let Some(hex) = s.strip_prefix("0x") {
        u32::from_str_radix(hex, 16)
    } else {
        s.parse()
    }
    .map_err(|e| format!("Actor ID: {e}"))
}
fn plan(path: &Path) -> Result<Vec<Placement>, String> {
    let bytes = bounded(path, world_core::area::MAX_BYTES)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let mut placements = Vec::new();
    for (line, row) in text.lines().enumerate() {
        let row = row.split('#').next().unwrap().trim();
        if row.is_empty() {
            continue;
        }
        let fields: Vec<_> = row.split_whitespace().collect();
        if fields.len() != 7 || placements.len() == world_core::area::MAX_ACTORS {
            return Err(format!("Invalid plan row {} or too many actors.", line + 1));
        }
        let role = match fields[1] {
            "hostile" => Role::Hostile,
            "interactable" => Role::Interactable,
            _ => return Err("Unknown authored actor role.".into()),
        };
        let f = |i: usize| {
            fields[i]
                .parse::<f32>()
                .map_err(|e| format!("Plan coordinate/body: {e}"))
        };
        placements.push(Placement {
            id: number(fields[0])?,
            role,
            home: Vec3::new(f(2)?, f(3)?, f(4)?),
            radius: f(5)?,
            height: f(6)?,
        });
    }
    Ok(placements)
}
fn sources(slot: u32) -> Result<(PathBuf, Vec<u8>, Vec<u8>), String> {
    use formats::{
        entity_names::{AREA_MAX_BYTES, AREA_NAME_SLOT, MAX_BYTES},
        ftable::FileTables,
    };
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    let path = |slot| {
        tables
            .resolve(slot)
            .map(|r| FileTables::path_for(&root, &r))
            .ok_or_else(|| format!("Unresolved owned resource slot {slot}."))
    };
    let entities = bounded(&path(slot as usize)?, MAX_BYTES)?;
    let areas = bounded(&path(AREA_NAME_SLOT)?, AREA_MAX_BYTES)?;
    Ok((root, entities, areas))
}
fn collision(bundle: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    )
}
fn center(bundle: &ExplorationBundle) -> Result<Vec2, String> {
    let bounds = bundle.terrain.bounds().ok_or("Empty scene terrain.")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    Ok(Vec2::new(center.x, center.z))
}
fn print(definition: &Definition) {
    let b = definition.binding();
    println!("area={:016x} scene={:016x} inferred_area={} entity_slot={} entity_source={:016x} area_source={:016x}",
        definition.identity(),b.scene,b.area_ordinal,b.entity_slot,b.entity_source,b.area_source);
    for a in definition.actors() {
        println!(
            "id={:#010x} row={} name={:?} role={:?} home={:?} body={}/{}",
            a.id,
            a.source_row,
            a.name,
            a.role,
            a.home.to_array(),
            a.radius,
            a.height
        );
    }
    println!(
        "Role, placement and body are authored. Encounter statistics use authored rules; model/objective mappings remain open."
    );
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("extend-source") if (6..=5 + world_core::area::MAX_ACTORS).contains(&args.len()) => {
            let bundle = ExplorationBundle::read(Path::new(&args[1]))?;
            let before = area::read(Path::new(&args[2]))?;
            let checked = area::read(Path::new(&args[3]))?;
            let (root, entities, names) = sources(checked.binding().entity_slot)?;
            area::verify_sources(&checked, &entities, &names)?;
            let ids = args[5..].iter().map(|id| number(id)).collect::<Result<Vec<_>, _>>()?;
            let next = before.extend_source(&checked, &ids)?;
            next.validate_scene(bundle.zone, &collision(&bundle))?;
            let output = Path::new(&args[4]);
            let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize().map_err(|e| e.to_string())?;
            let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().map_err(|e| e.to_string())?;
            if parent.starts_with(&repo) || parent.starts_with(&root) {
                return Err("Extended area output must be outside repository and owned installation".into());
            }
            area::write(output, &next)?;
            print(&next);
            println!("Source extension PASS; existing actors and spawn exact; new actors independently owned-source checked");
        }
        Some("bake") if args.len()==6 || (args.len()==10 && args[6]=="--spawn") => {
            let bundle = ExplorationBundle::read(Path::new(&args[1]))?;
            let ordinal = u16::try_from(number(&args[2])?).map_err(|_| "Area ordinal exceeds u16.")?;
            let slot = number(&args[3])?;
            let (root, entities, areas) = sources(slot)?;
            let output = PathBuf::from(&args[5]);
            let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))
                .canonicalize().map_err(|e| e.to_string())?;
            let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().map_err(|e| e.to_string())?;
            if parent.starts_with(&root) || parent.starts_with(&repo) {
                return Err("Owned content output must be outside the installation and repository.".into());
            }
            let spawn = if args.len()==10 {
                let f = |i:usize| args[i].parse::<f32>().map_err(|e| format!("Entry coordinate: {e}"));
                Some(Vec3::new(f(7)?,f(8)?,f(9)?))
            } else { None };
            let definition = area::convert_with_spawn(SourceBinding {scene:bundle.zone,area_ordinal:ordinal,entity_slot:slot},&entities,&areas,
                &plan(Path::new(&args[4]))?,&collision(&bundle),spawn)?;
            world_core::landscapes::validate(&definition)?;
            area::write(&output,&definition)?;
            let copy = area::read(&output)?;
            if copy != definition { return Err("Published area differs from conversion.".into()); }
            area::verify_sources(&copy,&entities,&areas)?;
            print(&copy);
        }
        Some("check-extension") if args.len()==4 => {
            let bundle = ExplorationBundle::read(Path::new(&args[1]))?;
            let before = area::read(Path::new(&args[2]))?;
            let after = area::read(Path::new(&args[3]))?;
            let world = collision(&bundle);
            before.validate_scene(bundle.zone, &world)?;
            after.validate_scene(bundle.zone, &world)?;
            before.validate_extension(&after)?;
            println!("PASS immutable actor/spawn extension: {:016x} -> {:016x}; {} -> {} actors; source_reads=false", before.identity(), after.identity(), before.actors().len(), after.actors().len());
        }
        Some("check") if args.len()==3 => {
            let bundle = ExplorationBundle::read(Path::new(&args[1]))?;
            let definition = Arc::new(area::read(Path::new(&args[2]))?);
            let mut host = Authority::new_area(collision(&bundle),center(&bundle)?,bundle.zone,definition.clone())?;
            let cp = host.checkpoint(); host.restore(cp.clone())?;
            if host.state().npcs.len()!=definition.actors().len() || host.state().rival.is_some()
                || host.state().npcs.iter().zip(definition.actors()).any(|(n,a)| n.id!=a.id || n.name!=a.name || n.position!=a.home)
            { return Err("Host actor publication differs from area definition.".into()); }
            print(&definition);
            println!("Host actor/checkpoint validation PASS; player_spawn={:?}",host.state().spawn.to_array());
        }
        Some("source-check") if args.len()==2 => {
            let definition = area::read(Path::new(&args[1]))?;
            let (_,entities,areas)=sources(definition.binding().entity_slot)?;
            area::verify_sources(&definition,&entities,&areas)?;
            print(&definition); println!("Complete source resource comparison PASS.");
        }
        Some("survey") if matches!(args.len(), 2 | 5) => {
            let bundle=ExplorationBundle::read(Path::new(&args[1]))?;
            let world=collision(&bundle);
            let spawn=if args.len()==5 {
                let values=args[2..].iter().map(|v| v.parse::<f32>().map_err(|e| e.to_string())).collect::<Result<Vec<_>,_>>()?;
                let p=Vec3::new(values[0],values[1],values[2]);
                if !p.is_finite() || p.abs().max_element()>1_000_000. { return Err("Survey center must be finite and bounded".into()); }
                p
            } else { world.spawn_near(center(&bundle)?).ok_or("No walkable player spawn.")? };
            println!("scene={:016x} terrain_bounds={:?} player_spawn={:?}; authored placement candidates only",bundle.zone,bundle.terrain.bounds(),spawn.to_array());
            for x in [-10.,-6.,0.,6.,10.] { for z in [-10.,-6.,0.,6.,10.] {
                if let Some(g)=world.ground(Vec2::new(spawn.x+x,spawn.z+z),spawn.y+0.6) {
                    let p=Vec3::new(spawn.x+x,g.height,spawn.z+z);
                    if (g.height-spawn.y).abs()<=0.6 && world.can_stand(p,0.3) { let feet_fit=[Vec2::X,Vec2::NEG_X,Vec2::Y,Vec2::NEG_Y].iter().all(|offset| {
                        world.ground(Vec2::new(p.x,p.z)+*offset*0.3,p.y+0.1).is_some_and(|hit|(hit.height-p.y).abs()<=0.1)
                    });
                    println!("candidate={:?} actor_feet_radius0.3={feet_fit}",p.to_array()); }
                }
            }}
        }
        Some("edge-scan") if args.len() == 4 => {
            let bundle = ExplorationBundle::read(Path::new(&args[1]))?;
            let band = args[2].parse::<f32>().map_err(|e| e.to_string())?;
            let step = args[3].parse::<f32>().map_err(|e| e.to_string())?;
            if !band.is_finite() || !(1.0..=500.0).contains(&band)
                || !step.is_finite() || !(2.0..=50.0).contains(&step)
            {
                return Err("Edge scan requires band 1..500m and step 2..50m.".into());
            }
            let bounds = bundle.terrain.bounds().ok_or("Empty scene terrain.")?;
            let world = collision(&bundle);
            let sample = |side: &str, x: f32, z: f32| {
                world.ground(Vec2::new(x, z), bounds.max[1] + 1.0)
                    .map(|hit| Vec3::new(x, hit.height, z))
                    .filter(|position| world.can_stand(*position, 0.3))
                    .inspect(|position| {
                        println!("side={side} x={:.3} y={:.3} z={:.3}", position.x, position.y, position.z);
                    })
                    .is_some()
            };
            println!("scene={:016x} bounds={bounds:?} band={band} step={step}; collision-supported standing samples", bundle.zone);
            let mut hits = 0usize;
            let mut x = bounds.min[0];
            while x <= bounds.max[0] {
                let mut depth = 0.0;
                while depth <= band {
                    hits += sample("south", x, bounds.min[2] + depth) as usize;
                    hits += sample("north", x, bounds.max[2] - depth) as usize;
                    depth += step;
                }
                x += step;
            }
            let mut z = bounds.min[2];
            while z <= bounds.max[2] {
                let mut depth = 0.0;
                while depth <= band {
                    hits += sample("west", bounds.min[0] + depth, z) as usize;
                    hits += sample("east", bounds.max[0] - depth, z) as usize;
                    depth += step;
                }
                z += step;
            }
            println!("supported_samples={hits}");
        }
        Some("region-scan") if args.len() == 6 => {
            let bundle = ExplorationBundle::read(Path::new(&args[1]))?;
            let parse = |index: usize| args[index].parse::<f32>().map_err(|e| e.to_string());
            let x = parse(2)?;
            let z = parse(3)?;
            let radius = parse(4)?;
            let step = parse(5)?;
            if !x.is_finite() || !z.is_finite() || x.abs().max(z.abs()) > 1_000_000.0
                || !radius.is_finite() || !(1.0..=500.0).contains(&radius)
                || !step.is_finite() || !(1.0..=50.0).contains(&step)
            {
                return Err("Region scan requires bounded X/Z, radius 1..500m and step 1..50m.".into());
            }
            let bounds = bundle.terrain.bounds().ok_or("Empty scene terrain.")?;
            let world = collision(&bundle);
            let mut hits = 0usize;
            let mut dx = -radius;
            while dx <= radius {
                let mut dz = -radius;
                while dz <= radius {
                    let px = x + dx;
                    let pz = z + dz;
                    if let Some(hit) = world.ground(Vec2::new(px, pz), bounds.max[1] + 1.0) {
                        let position = Vec3::new(px, hit.height, pz);
                        if world.can_stand(position, 0.3) {
                            println!("x={:.3} y={:.3} z={:.3}", position.x, position.y, position.z);
                            hits += 1;
                        }
                    }
                    dz += step;
                }
                dx += step;
            }
            println!("scene={:016x} center=({x:.3},{z:.3}) radius={radius} step={step} supported_samples={hits}", bundle.zone);
        }
        _ => return Err("area_content extend-source <scene.bin> <historical-area> <checked-area> <exclusive-output> <new-actor-id>... | bake <scene.bin> <area-ordinal> <entity-slot> <plan.txt> <exclusive-output.area> [--spawn <x> <y> <z>] | check <scene.bin> <area> | check-extension <scene.bin> <before-area> <after-area> | source-check <area> | survey <scene.bin> [<x> <y> <z>] | edge-scan <scene.bin> <band-m> <step-m> | region-scan <scene.bin> <x> <z> <radius-m> <step-m>".into()),
    }
    Ok(())
}
