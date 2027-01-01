//! Read-only walk survey: where can the player's own body walk off the
//! collision into a fall the engine recovers from ("return to safe
//! footing")?
//!
//! `fall_survey --out <NEW dir> [--cell <m>] [--max-cells <n>]
//! [--threads <n>] [--only <area>[,<area>]]`
//!
//! Needs `FFXI_DATA_DIR` (the install). For every admitted area
//! (`world_core::landscapes::VERIFIED`) the terrain is read from the
//! install and set up as the host sets it up (`CollisionWorld::for_scene`).
//! The survey floods the area the way a player walks it: it starts from
//! the standing poses at LandSandBoat's NPC, monster spawn and home point
//! positions (the tables under `content/lsb/`), and from each pose it
//! reaches walks the body each of eight headings for half a second with
//! the player's rules (`Player::tick_with_stride`, original rules, 60
//! ticks a second, as the host ticks it), holding the heading through any
//! fall. A walk that lands somewhere new (a `--cell` lattice, default 2 m,
//! by layer) adds that pose, up to `--max-cells` (default 20000) per area.
//! A walk that ends in `Motion::Recovering` (a fall of over 600 ticks or
//! over 64 m, put back) is a finding.
//!
//! Writes `falls.tsv` (one line per takeoff point, 0.25 m apart, with how
//! many walks used it, one start pose and heading, how far the body fell
//! before it was put back (a few centimetres: it hung on a face it could
//! not stand on), the floor at the takeoff
//! and 0.3 m and 0.6 m further on: height and normal, `-` for none within
//! 64 m below) and `areas.tsv` (per area: seeds, cells reached, walks,
//! recovered walks, distinct takeoff points). No asset bytes are written,
//! only coordinates. Seeds standing where no player goes (behind a
//! counter, on a roof) are possible, so counts compare movement rules;
//! each finding still needs a look.
use glam::{IVec3, Vec2, Vec3, Vec3Swizzles};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    fmt::Write as _,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
};
use world_core::{
    collision::{CollisionWorld, Player, Rules},
    falling::Motion,
};

struct Options {
    out: PathBuf,
    cell: f32,
    max_cells: usize,
    threads: usize,
    only: Option<Vec<u16>>,
}

fn options() -> Result<Options, String> {
    let mut a = std::env::args().skip(1);
    let mut o = Options {
        out: PathBuf::new(),
        cell: 2.,
        max_cells: 20000,
        threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
        only: None,
    };
    while let Some(flag) = a.next() {
        let mut value = || a.next().ok_or(format!("{flag} needs a value"));
        let number = |s: String| s.parse::<f32>().map_err(|e| e.to_string());
        match flag.as_str() {
            "--out" => o.out = PathBuf::from(value()?),
            "--cell" => o.cell = number(value()?)?,
            "--max-cells" => o.max_cells = number(value()?)? as usize,
            "--threads" => o.threads = number(value()?)? as usize,
            "--only" => {
                o.only = Some(
                    value()?
                        .split(',')
                        .map(|s| s.parse::<u16>().map_err(|e| e.to_string()))
                        .collect::<Result<_, _>>()?,
                )
            }
            _ => return Err(format!("unknown argument {flag}")),
        }
    }
    if o.out.as_os_str().is_empty() {
        return Err("fall_survey --out <NEW dir> [--cell m] [--max-cells n] \
                    [--threads n] [--only area,...]"
            .into());
    }
    if o.out.exists() {
        return Err(format!("{} exists; give a new folder", o.out.display()));
    }
    if !(0.5..=20.).contains(&o.cell) || o.max_cells == 0 {
        return Err("cell 0.5-20 m, at least one cell".into());
    }
    o.threads = o.threads.max(1);
    Ok(o)
}

/// A seed table: its text, the column of x, and a column that must hold a
/// value.
type Seeds = (&'static str, usize, Option<(usize, &'static str)>);
/// Walks from one takeoff point: count, a start, its heading, the takeoff
/// and how far the body fell.
type Finding = (usize, Vec3, f32, Vec3, f32);

/// LandSandBoat positions in `zone` (server frame: the engine's height is
/// `-y`): NPCs (x y z in columns 5-7), monster spawns placed `at` a point
/// (columns 6-8) and home points (columns 4-6).
fn seeds(zone: u16) -> Vec<Vec3> {
    let tables: [Seeds; 3] = [
        (world_core::lsb_npcs::SOURCE, 4, None),
        (world_core::lsb_mobs::SPAWN_POINTS, 5, Some((4, "at"))),
        (world_core::warp_network::HOME_POINTS_SOURCE, 4, None),
    ];
    let mut out = Vec::new();
    for (text, x, filter) in tables {
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let c: Vec<&str> = line.split('\t').collect();
            if c.get(1).and_then(|z| z.parse::<u16>().ok()) != Some(zone) {
                continue;
            }
            if filter.is_some_and(|(k, v)| c.get(k) != Some(&v)) {
                continue;
            }
            let n = |k: usize| c.get(k).and_then(|s| s.parse::<f32>().ok());
            if let (Some(px), Some(py), Some(pz)) = (n(x), n(x + 1), n(x + 2)) {
                out.push(Vec3::new(px, -py, pz));
            }
        }
    }
    out
}

/// The standing pose within 2 m of `p`'s height, if any.
fn stand(world: &CollisionWorld, p: Vec3) -> Option<Vec3> {
    let g = world.ground(p.xz(), p.y + 2.)?;
    let feet = Vec3::new(p.x, g.height, p.z);
    ((g.height - p.y).abs() <= 2. && world.can_stand(feet, 0.3)).then_some(feet)
}

enum End {
    Stood(Vec3),
    Recovered { takeoff: Vec3, drop: f32 },
}

/// Walk `heading` for 30 ticks, holding it through a fall (up to 900
/// ticks).
fn walk(world: &CollisionWorld, start: Vec3, heading: f32) -> End {
    let mut p = Player::new(start);
    let mut takeoff = None;
    let mut low = f32::INFINITY;
    for tick in 0..930 {
        p.tick_with_rules(
            world,
            Vec2::Y,
            (heading, 1.),
            1. / 60.,
            &[],
            Rules::ORIGINAL,
        );
        match p.motion {
            Motion::Falling { origin, .. } => {
                takeoff.get_or_insert(origin);
                low = low.min(p.position.y);
            }
            Motion::Recovering => {
                let takeoff = takeoff.unwrap_or(start);
                return End::Recovered {
                    takeoff,
                    drop: takeoff.y - low,
                };
            }
            Motion::Grounded => {
                takeoff = None;
                low = f32::INFINITY;
                if tick >= 29 {
                    break;
                }
            }
        }
    }
    match (p.motion, takeoff) {
        // Still falling with nowhere to be put back: as bad as a recovery.
        (Motion::Falling { .. }, Some(takeoff)) => End::Recovered {
            takeoff,
            drop: takeoff.y - low,
        },
        _ => End::Stood(p.position),
    }
}

fn floor(world: &CollisionWorld, xz: Vec2, from: f32) -> String {
    world
        .ground(xz, from + 0.5)
        .filter(|g| g.height > from - 64.)
        .map_or("-".into(), |g| {
            format!(
                "{:.2}@({:.2},{:.2},{:.2})",
                g.height, g.normal.x, g.normal.y, g.normal.z
            )
        })
}

struct Area {
    area: u16,
    seeds: usize,
    cells: usize,
    walks: usize,
    recovered: usize,
    lines: String,
    takeoffs: usize,
}

fn survey(world: &CollisionWorld, area: u16, o: &Options) -> Area {
    let key = |p: Vec3| (p / Vec3::new(o.cell, 2., o.cell)).floor().as_ivec3();
    let mut seen: HashSet<IVec3> = HashSet::new();
    let mut queue = VecDeque::new();
    let seeds: Vec<Vec3> = seeds(area)
        .into_iter()
        .filter_map(|p| stand(world, p))
        .collect();
    for &s in &seeds {
        if seen.insert(key(s)) {
            queue.push_back(s);
        }
    }
    // Takeoff points 0.25 m apart: (count, start, heading, takeoff, drop).
    let mut found: BTreeMap<(i32, i32, i32), Finding> = BTreeMap::new();
    let (mut walks, mut recovered) = (0, 0);
    while let Some(from) = queue.pop_front() {
        for h in 0..8 {
            let heading = h as f32 * std::f32::consts::TAU / 8.;
            walks += 1;
            match walk(world, from, heading) {
                End::Stood(at) => {
                    if seen.len() < o.max_cells && seen.insert(key(at)) {
                        queue.push_back(at);
                    }
                }
                End::Recovered { takeoff, drop } => {
                    recovered += 1;
                    let k = (takeoff * 4.).round().as_ivec3();
                    found
                        .entry((k.x, k.y, k.z))
                        .or_insert((0, from, heading, takeoff, drop))
                        .0 += 1;
                }
            }
        }
    }
    let mut lines = String::new();
    for (count, start, heading, t, drop) in found.values() {
        let dir = Vec2::new(-heading.sin(), -heading.cos());
        let _ = writeln!(
            lines,
            "{area}\t{:.2},{:.2},{:.2}\t{count}\t{:.2},{:.2},{:.2}\t{:.0}\t{drop:.2}\t{}\t{}\t{}",
            t.x,
            t.y,
            t.z,
            start.x,
            start.y,
            start.z,
            heading.to_degrees(),
            floor(world, t.xz(), t.y),
            floor(world, t.xz() + dir * 0.3, t.y),
            floor(world, t.xz() + dir * 0.6, t.y),
        );
    }
    Area {
        area,
        seeds: seeds.len(),
        cells: seen.len(),
        walks,
        recovered,
        lines,
        takeoffs: found.len(),
    }
}

fn main() -> Result<(), String> {
    let o = options()?;
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("set FFXI_DATA_DIR")?);
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let areas: Vec<_> = world_core::landscapes::VERIFIED
        .iter()
        .filter(|l| o.only.as_ref().is_none_or(|only| only.contains(&l.area)))
        .collect();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..o.threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(l) = areas.get(i) else { break };
                let world = match load(&root, &tables, l.area) {
                    Ok(mesh) => CollisionWorld::new(mesh).for_scene(l.scene),
                    Err(e) => {
                        eprintln!("area {}: {e}", l.area);
                        continue;
                    }
                };
                let a = survey(&world, l.area, &o);
                eprintln!(
                    "area {:>3}: {} seeds, {} cells, {} recovered walks at {} takeoffs",
                    a.area, a.seeds, a.cells, a.recovered, a.takeoffs
                );
                done.lock().unwrap().push(a);
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|a| a.area);
    let mut areas = String::from("area\tseeds\tcells\twalks\trecovered\ttakeoffs\n");
    let mut falls =
        String::from("area\ttakeoff\twalks\tstart\theading\tdrop\tfloor\tfloor_0.3\tfloor_0.6\n");
    for a in &done {
        let _ = writeln!(
            areas,
            "{}\t{}\t{}\t{}\t{}\t{}",
            a.area, a.seeds, a.cells, a.walks, a.recovered, a.takeoffs
        );
        falls.push_str(&a.lines);
    }
    write(&o.out.join("areas.tsv"), &areas)?;
    write(&o.out.join("falls.tsv"), &falls)?;
    println!(
        "{} areas: {} recovered walks at {} takeoff points; {}",
        done.len(),
        done.iter().map(|a| a.recovered).sum::<usize>(),
        done.iter().map(|a| a.takeoffs).sum::<usize>(),
        o.out.display()
    );
    Ok(())
}

fn load(
    root: &Path,
    tables: &formats::ftable::FileTables,
    area: u16,
) -> Result<Vec<[[f32; 3]; 3]>, String> {
    let file = tables
        .resolve(formats::ftable::zone_slot(u32::from(area)))
        .ok_or("no zone file")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file))
        .map_err(|e| e.to_string())?;
    let mesh = asset_cache::zone::terrain_mesh(&bytes).map_err(|e| e.to_string())?;
    Ok(mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| mesh.vertices[i as usize].position))
        .collect())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| e.to_string())
}
