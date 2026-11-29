//! Owned-data survey used to author `content/npc/town-shops.tsv` (re707).
//!
//! - `town_shop_survey names <zone>` — every row of the zone's entity-name
//!   table (index hex, id, name);
//! - `town_shop_survey doors <zone>` — the zone's door objects (tag, center);
//! - `town_shop_survey ground <zone> <x> <z> [<y>]` — the collision ground
//!   under a point (engine frame), whether a body can stand there, and the
//!   ground of the eight neighbours 1 m away;
//! - `town_shop_survey counters <zone> <x> <z> <radius> [<y>]` — candidate
//!   counter spots near a point: standable ground with a raised ledge
//!   (0.6-1.4 m above it) 0.5-1.2 m away and standable floor at the same
//!   level beyond the ledge (where a customer stands), within 2.5 m;
//! - `town_shop_survey placements <zone>` — door placements (tag, hinge
//!   point) for zones whose door programs the door bake does not admit;
//! - `town_shop_survey room <zone> <x1> <z1> <x2> <z2> <y> <keepers>` — the
//!   shop room behind a door and the keepers' spots (the method of
//!   `content/npc/town-shops.tsv`);
//! - `town_shop_survey path <zone> <x> <y> <z> <x1> <z1>` — a floor walk
//!   (steps up to 0.6 m, drops allowed; CLEAR sets the body clearance);
//! - `town_shop_survey map <zone> <x0> <z0> <x1> <z1> <ceiling> <base> <out.ppm>
//!   [x,z...]` — a top-down height image (PPM sets pixels per metre);
//! - `town_shop_survey spawn <file.area>` — an area sidecar's spawn and actors;
//! - `town_shop_survey bundle <file.bin> <x> <z> <ceiling>` — a play bundle's
//!   mesh sizes and drawn surfaces under a point;
//! - `town_shop_survey subareas <zone>` — the zone's sub-area boxes;
//! - `town_shop_survey messages <zone> <needle>` — the zone's English event
//!   messages containing a word (re735);
//! - `town_shop_survey doorboxes <zone>` — the zone's door collision boxes
//!   (re735);
//! - re710, over the zone's drawn mesh with its sub-area interiors loaded
//!   (`zone::drawn_mesh`; SUBAREAS=0 for none): `drawn`, `dmap`, `dprobe`,
//!   `dbox`, `stalls`, `shops`, `behind`, `pair`, `walk` (see `drawn_modes`).
//!
//! Requires FFXI_DATA_DIR. Collision is the zone's owned terrain mesh, as the
//! viewer and the package's play files build it.
use glam::Vec3Swizzles;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .expect("FFXI_DATA_DIR exists");
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let read_slot = |slot: usize| {
        let r = tables
            .resolve(slot)
            .unwrap_or_else(|| panic!("slot {slot}"));
        std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap()
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "spawn" {
        // spawn <file.area>: an area sidecar's spawn point and actors.
        let area = asset_cache::area::read(std::path::Path::new(&args[1])).unwrap();
        println!("spawn {:?}", area.spawn());
        for a in area.actors() {
            println!("{:#010x} {} {:?}", a.id, a.name, a.home);
        }
        return;
    }
    if args[0] == "bundle" {
        // bundle <file.bin> <x> <z> <ceiling>: a play bundle's mesh sizes and
        // the drawn surfaces under a point (read only).
        let b =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&args[1])).unwrap();
        let v = &b.visual.as_ref().unwrap().0;
        println!(
            "terrain {} triangles, visual {} triangles",
            b.terrain.indices.len() / 3,
            v.indices.len() / 3
        );
        let drawn = world_core::town_vendors::drawn_world(
            v.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| v.vertices[i as usize].position)),
        );
        let q = glam::Vec2::new(args[2].parse().unwrap(), args[3].parse().unwrap());
        let mut ceiling: f32 = args[4].parse().unwrap();
        let top = ceiling;
        while let Some(g) = drawn.ground(q, ceiling) {
            println!("drawn {:.2}", g.height);
            ceiling = g.height - 0.05;
        }
        // re842: the collision (terrain) ground under the point, as the
        // authority grounds a placed actor.
        let t = &b.terrain;
        let collision = world_core::collision::CollisionWorld::new(
            t.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|tri| tri.map(|i| t.vertices[i as usize].position)),
        );
        if let Some(g) = collision.ground(q, top) {
            println!("terrain {:.2}", g.height);
        }
        return;
    }
    let zone: u16 = args[1].parse().unwrap();
    let f = |i: usize| args.get(i).map(|s| s.parse::<f32>().unwrap());
    match args[0].as_str() {
        "names" => {
            // re839: the zone's own table (the Adoulin block from 256).
            let bytes = read_slot(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = formats::entity_names::EntityNames::decode(&bytes).unwrap();
            for r in names.rows() {
                if r.id == 0 {
                    continue;
                }
                println!(
                    "{zone}\t{:03x}\t{:#010x}\t{}",
                    r.id & 0xfff,
                    r.id,
                    String::from_utf8_lossy(r.name_bytes)
                );
            }
        }
        "doors" => {
            let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
            let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
            let mut log = Vec::new();
            let z = asset_cache::event_doors::bake_zone(
                zone,
                &read_slot(formats::ftable::zone_slot(u32::from(zone))),
                &literal,
                &calibration,
                &[],
                &mut log,
            )
            .unwrap();
            for d in &z.doors {
                for p in &d.parts {
                    let n = p.corners.len().max(1) as f32;
                    let c = p
                        .corners
                        .iter()
                        .fold([0f32; 3], |a, v| [a[0] + v[0], a[1] + v[1], a[2] + v[2]]);
                    println!(
                        "{zone}\t{}\t{:.1}\t{:.1}\t{:.1}",
                        String::from_utf8_lossy(&d.tag),
                        c[0] / n,
                        c[1] / n,
                        c[2] / n
                    );
                }
            }
        }
        "placements" => {
            // Door-like placements ("_xyz" object labels) with their
            // translation in the engine frame, for zones whose door programs
            // the door bake does not admit.
            let bytes = read_slot(formats::ftable::zone_slot(u32::from(zone)));
            let records = formats::rom::walk_chunks(&bytes).unwrap();
            let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
            let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
            let models = if formats::mmb::encoded_records(&bytes, &records)
                .unwrap()
                .is_empty()
            {
                formats::mmb::collect_from_container(&bytes, &records)
                    .unwrap()
                    .into_iter()
                    .map(|(_, _, m)| m)
                    .collect::<Vec<_>>()
            } else {
                formats::mmb_encoded::Decoder::from_containers(&literal, &calibration)
                    .unwrap()
                    .collect(&bytes, &records)
                    .unwrap()
                    .into_iter()
                    .map(|(_, _, m)| m)
                    .collect::<Vec<_>>()
            };
            let world = formats::landscape::assemble_with_models(&bytes, &records, models).unwrap();
            for p in &world.placements {
                if let Some(tag) = asset_cache::event_doors::placement_tag(&p.object) {
                    let label = String::from_utf8_lossy(&tag);
                    let [x, y, z] = p.object.translation;
                    println!("{zone}\t{label}\t{x:.1}\t{:.1}\t{z:.1}", -y);
                }
            }
        }
        "room" => {
            // room <zone> <x1> <z1> <x2> <z2> <y> <keepers>: the doorway
            // between two door-leaf hinge points (placements mode) at floor
            // height y. Walks the floor on each side of it (0.5 m cells,
            // steps <= 0.45 m, bounded at 1,600 cells): the bounded side is
            // the room. Prints the room size per side, then `keepers` spots
            // at the back of the room (<= 6 m in), 1.4 m apart across it,
            // each facing the doorway, with the customer spot 1.5 m in front.
            let mesh = asset_cache::zone::terrain_mesh(&read_slot(formats::ftable::zone_slot(
                u32::from(zone),
            )))
            .unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let a = glam::Vec2::new(f(2).unwrap(), f(3).unwrap());
            let b = glam::Vec2::new(f(4).unwrap(), f(5).unwrap());
            let y0 = f(6).unwrap();
            let keepers: usize = args[7].parse().unwrap();
            let c = (a + b) / 2.;
            let d = (b - a).normalize();
            let mut sides = Vec::new();
            for s in [d.perp(), -d.perp()] {
                let q = c + s * 1.0;
                let Some(g) = world.ground(q, y0 + 0.5) else {
                    println!("side ({:.2},{:.2}): no floor", s.x, s.y);
                    continue;
                };
                if (g.height - y0).abs() > 2.0 {
                    println!(
                        "side ({:.2},{:.2}): floor {:.2} off the door",
                        s.x, s.y, g.height
                    );
                    continue;
                }
                let key = |p: glam::Vec2| ((p.x * 2.).round() as i32, (p.y * 2.).round() as i32);
                let mut seen = std::collections::HashMap::new();
                let start = glam::Vec2::new((q.x * 2.).round() / 2., (q.y * 2.).round() / 2.);
                let Some(g0) = world.ground(start, g.height + 0.6) else {
                    continue;
                };
                seen.insert(key(start), g0.height);
                let mut todo = vec![(start, g0.height)];
                let mut bounded = true;
                while let Some((p, h)) = todo.pop() {
                    if seen.len() > 1600 {
                        bounded = false;
                        break;
                    }
                    for n in [glam::Vec2::X, -glam::Vec2::X, glam::Vec2::Y, -glam::Vec2::Y] {
                        let np = p + n * 0.5;
                        if seen.contains_key(&key(np)) || (np - c).dot(s) < 0.3 {
                            continue;
                        }
                        let Some(g) = world.ground(np, h + 0.6) else {
                            continue;
                        };
                        if (g.height - h).abs() > 0.45
                            || g.normal.y < 0.85
                            || !world.can_stand(glam::Vec3::new(np.x, g.height, np.y), 0.3)
                        {
                            continue;
                        }
                        seen.insert(key(np), g.height);
                        todo.push((np, g.height));
                    }
                }
                println!(
                    "side ({:.2},{:.2}): {} cells{}",
                    s.x,
                    s.y,
                    seen.len(),
                    if bounded { " (room)" } else { " (open)" }
                );
                sides.push((s, bounded, seen));
            }
            let Some((s, _, cells)) = sides
                .iter()
                .filter(|(_, bounded, _)| *bounded)
                .min_by_key(|(_, _, cells)| cells.len())
            else {
                println!("no room");
                return;
            };
            let pts: Vec<glam::Vec3> = cells
                .iter()
                .map(|((i, j), h)| glam::Vec3::new(*i as f32 / 2., *h, *j as f32 / 2.))
                .collect();
            let depth = |p: glam::Vec3| (p.xz() - c).dot(*s);
            let lateral = |p: glam::Vec3| (p.xz() - c).dot(d);
            let max_depth = pts.iter().map(|p| depth(*p)).fold(0f32, f32::max);
            println!("room depth {max_depth:.1} m, {} cells", pts.len());
            let mut chosen: Vec<glam::Vec3> = Vec::new();
            for k in 0..keepers {
                let want = [0., 1.4, -1.4, 2.8, -2.8][k % 5];
                let best = pts
                    .iter()
                    .filter(|p| {
                        depth(**p) <= 6.
                            && depth(**p) >= 1.8
                            && world.can_stand(**p, 0.45)
                            && chosen.iter().all(|q| q.distance(**p) >= 1.2)
                            && cells.contains_key(&(
                                ((p.x - s.x * 1.5) * 2.).round() as i32,
                                ((p.z - s.y * 1.5) * 2.).round() as i32,
                            ))
                    })
                    .max_by(|p, q| {
                        let score = |p: glam::Vec3| depth(p) - 1.5 * (lateral(p) - want).abs();
                        score(**p).total_cmp(&score(**q))
                    });
                let Some(p) = best.copied() else {
                    println!("keeper {k}: no spot");
                    continue;
                };
                chosen.push(p);
                let to_door = c - p.xz();
                let heading = to_door.x.atan2(to_door.y).to_degrees();
                let cust = p.xz() - *s * 1.5;
                println!(
                    "keeper {k}\t{:.2}\t{:.2}\t{:.2}\t{:.0}\tdepth {:.1} lateral {:.1} customer ({:.1}, {:.1})",
                    p.x,
                    p.y,
                    p.z,
                    heading,
                    depth(p),
                    lateral(p),
                    cust.x,
                    cust.y
                );
            }
        }
        "path" => {
            // path <zone> <x0> <y0> <z0> <x1> <z1>: the shortest floor walk
            // (0.5 m cells, steps <= 0.45 m, 1 m clear of walls where it
            // can) from a feet point to a goal, printed as runs along +x
            // (east), -x, +z (north), -z with their length in metres.
            let mesh = asset_cache::zone::terrain_mesh(&read_slot(formats::ftable::zone_slot(
                u32::from(zone),
            )))
            .unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let start = glam::Vec3::new(f(2).unwrap(), f(3).unwrap(), f(4).unwrap());
            let goal = glam::Vec2::new(f(5).unwrap(), f(6).unwrap());
            let key = |p: glam::Vec2| ((p.x * 2.).round() as i32, (p.y * 2.).round() as i32);
            let s0 = glam::Vec2::new((start.x * 2.).round() / 2., (start.z * 2.).round() / 2.);
            let mut prev = std::collections::HashMap::new();
            prev.insert(key(s0), (key(s0), start.y));
            let mut todo = std::collections::VecDeque::from([(s0, start.y)]);
            let mut found = None;
            while let Some((p, h)) = todo.pop_front() {
                if p.distance(goal) < 0.6 {
                    found = Some(p);
                    break;
                }
                for n in [glam::Vec2::X, -glam::Vec2::X, glam::Vec2::Y, -glam::Vec2::Y] {
                    let q = p + n * 0.5;
                    if prev.contains_key(&key(q)) || q.distance(s0) > 400. {
                        continue;
                    }
                    let Some(g) = world.ground(q, h + 0.6) else {
                        continue;
                    };
                    let feet = glam::Vec3::new(q.x, g.height, q.y);
                    if g.height - h
                        > std::env::var("STEP")
                            .ok()
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0.6)
                        || g.normal.y < 0.6
                        || !world.can_stand(
                            feet,
                            std::env::var("CLEAR")
                                .ok()
                                .and_then(|s| s.parse().ok())
                                .unwrap_or(0.6),
                        )
                    {
                        continue;
                    }
                    prev.insert(key(q), (key(p), g.height));
                    todo.push_back((q, g.height));
                }
            }
            let Some(end) = found else {
                println!("no path ({} cells)", prev.len());
                return;
            };
            let mut cells = vec![key(end)];
            while let Some((from, _)) = prev.get(cells.last().unwrap()) {
                if *from == *cells.last().unwrap() {
                    break;
                }
                cells.push(*from);
            }
            cells.reverse();
            let mut runs: Vec<((i32, i32), f32)> = Vec::new();
            for w in cells.windows(2) {
                let d = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                match runs.last_mut() {
                    Some((dir, len)) if *dir == d => *len += 0.5,
                    _ => runs.push((d, 0.5)),
                }
            }
            for (d, len) in runs {
                let name = match d {
                    (1, 0) => "east",
                    (-1, 0) => "west",
                    (0, 1) => "north",
                    _ => "south",
                };
                println!("{name}\t{len:.1}");
            }
        }
        "map" => {
            // map <zone> <x0> <z0> <x1> <z1> <ceiling> <base> <out.ppm> [x,z,...]:
            // top-down ground heights at 4 px/m, north (+z) up; colour = height
            // relative to <base> (blue low, green level, yellow/red raised),
            // dark where a body cannot stand, grey lines every 5 m (darker
            // every 10 m), white marks at the given points.
            let mesh = asset_cache::zone::terrain_mesh(&read_slot(formats::ftable::zone_slot(
                u32::from(zone),
            )))
            .unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let (x0, z0, x1, z1) = (f(2).unwrap(), f(3).unwrap(), f(4).unwrap(), f(5).unwrap());
            let (ceiling, base) = (f(6).unwrap(), f(7).unwrap());
            let out = &args[8];
            let marks: Vec<(f32, f32)> = args[9..]
                .iter()
                .map(|s| {
                    let (a, b) = s.split_once(',').unwrap();
                    (a.parse().unwrap(), b.parse().unwrap())
                })
                .collect();
            let ppm: f32 = std::env::var("PPM")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(8.);
            let (w, h) = (((x1 - x0) * ppm) as usize, ((z1 - z0) * ppm) as usize);
            let mut img = vec![0u8; w * h * 3];
            for py in 0..h {
                for px in 0..w {
                    let x = x0 + (px as f32 + 0.5) / ppm;
                    let z = z1 - (py as f32 + 0.5) / ppm;
                    let mut c = [0u8, 0, 0];
                    if let Some(hit) = world.ground(glam::Vec2::new(x, z), ceiling) {
                        let d = ((hit.height - base) / 3.).clamp(-1., 1.);
                        c = if d < 0. {
                            [0, (200. * (1. + d)) as u8, (255. * -d) as u8]
                        } else {
                            [(255. * d) as u8, (200. - 80. * d) as u8, 0]
                        };
                        let stand = hit.normal.y > 0.9
                            && world.can_stand(glam::Vec3::new(x, hit.height, z), 0.3);
                        if !stand {
                            c = c.map(|v| v / 3);
                        }
                    }
                    let on =
                        |v: f32, m: f32| (v / m - (v / m).round()).abs() * m <= 0.5 / ppm + 1e-3;
                    if on(x, 10.) || on(z, 10.) {
                        c = [90, 90, 90];
                    } else if on(x, 5.) || on(z, 5.) {
                        c = c.map(|v| v / 2 + 60);
                    }
                    if marks
                        .iter()
                        .any(|(mx, mz)| (mx - x).abs() < 0.3 && (mz - z).abs() < 0.3)
                    {
                        c = [255, 255, 255];
                    }
                    img[(py * w + px) * 3..][..3].copy_from_slice(&c);
                }
            }
            let mut file = format!("P6\n{w} {h}\n255\n").into_bytes();
            file.extend_from_slice(&img);
            std::fs::write(out, file).unwrap();
        }
        mode @ ("ground" | "counters") => {
            let mesh = asset_cache::zone::terrain_mesh(&read_slot(formats::ftable::zone_slot(
                u32::from(zone),
            )))
            .unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let (x, z) = (f(2).unwrap(), f(3).unwrap());
            if mode == "ground" {
                let ceiling = f(4).unwrap_or(200.);
                let Some(hit) = world.ground(glam::Vec2::new(x, z), ceiling) else {
                    println!("no ground");
                    return;
                };
                let p = glam::Vec3::new(x, hit.height, z);
                println!(
                    "ground {:.2} normal.y {:.2} stand {}",
                    hit.height,
                    hit.normal.y,
                    world.can_stand(p, 0.3)
                );
                for k in 0..8 {
                    let a = std::f32::consts::TAU * k as f32 / 8.;
                    let q = glam::Vec2::new(x + a.cos(), z + a.sin());
                    let g = world.ground(q, hit.height + 2.);
                    println!(
                        "  dir {:>3}deg ground {}",
                        k * 45,
                        g.map_or("none".into(), |g| format!("{:.2}", g.height))
                    );
                }
                return;
            }
            let radius = f(4).unwrap();
            let ceiling = f(5).unwrap_or(200.);
            let mut out = Vec::new();
            let step = 0.5;
            let n = (radius / step) as i32;
            for i in -n..=n {
                for j in -n..=n {
                    let xz = glam::Vec2::new(x + i as f32 * step, z + j as f32 * step);
                    if xz.distance(glam::Vec2::new(x, z)) > radius {
                        continue;
                    }
                    let Some(hit) = world.ground(xz, ceiling) else {
                        continue;
                    };
                    let feet = glam::Vec3::new(xz.x, hit.height, xz.y);
                    if hit.normal.y < 0.9 || !world.can_stand(feet, 0.3) {
                        continue;
                    }
                    for k in 0..16 {
                        let a = std::f32::consts::TAU * k as f32 / 16.;
                        let dir = glam::Vec2::new(a.cos(), a.sin());
                        // The ledge: raised ground 0.5-1.2 m ahead.
                        let ledge = (1..=4).find_map(|s| {
                            let d = 0.4 + 0.2 * s as f32;
                            let g = world.ground(xz + dir * d, hit.height + 1.6)?;
                            let rise = g.height - hit.height;
                            (0.6..=1.4).contains(&rise).then_some((d, rise))
                        });
                        let Some((ledge_at, rise)) = ledge else {
                            continue;
                        };
                        // The customer side: level floor beyond the ledge.
                        let customer = (0..8).find_map(|s| {
                            let d = ledge_at + 0.6 + 0.2 * s as f32;
                            if d > 2.3 {
                                return None;
                            }
                            let q = xz + dir * d;
                            let g = world.ground(q, hit.height + 0.5)?;
                            let c = glam::Vec3::new(q.x, g.height, q.y);
                            ((g.height - hit.height).abs() < 0.5
                                && g.normal.y > 0.9
                                && world.can_stand(c, 0.3))
                            .then_some((d, c))
                        });
                        let Some((d, c)) = customer else {
                            continue;
                        };
                        let yaw = dir.y.atan2(dir.x).to_degrees();
                        out.push((feet, yaw, ledge_at, rise, d, c));
                    }
                }
            }
            for (p, yaw, l, rise, d, c) in out {
                println!(
                    "stand ({:.1}, {:.2}, {:.1}) face {:>6.1}deg ledge {:.1}m rise {:.2} customer {:.1}m ({:.1}, {:.2}, {:.1})",
                    p.x, p.y, p.z, yaw, l, rise, d, c.x, c.y, c.z
                );
            }
        }
        "subareas" => {
            // The zone's sub-area boxes (engine frame centre, extents, yaw).
            let bytes = read_slot(formats::ftable::zone_slot(u32::from(zone)));
            for b in formats::sub_area::zone_boxes(&bytes).unwrap() {
                let [x, y, z] = b.position;
                let [sx, sy, sz] = b.scale;
                println!(
                    "{zone}\tarea {}\tcentre ({x:.1}, {:.1}, {z:.1})\textent ({sx:.1}, {sy:.1}, {sz:.1})\tyaw {:.2}",
                    b.area, -y, b.yaw
                );
            }
        }
        "messages" => {
            // re735: messages <zone> <needle>: the zone's English event
            // messages containing `needle` (case-insensitive), by index.
            let id = formats::event::message_file_id_english(u32::from(zone)) as usize;
            let file = formats::event::text::MessageFile::parse(&read_slot(id)).unwrap();
            let needle = args[2].to_lowercase();
            for n in 0..file.len() {
                let raw = String::from_utf8_lossy(file.get(n).unwrap()).to_string();
                if raw.to_lowercase().contains(&needle) {
                    println!("{zone}\t{n}\t{}", raw.escape_debug());
                }
            }
        }
        "doorboxes" => {
            // re735: the zone's door collision boxes (`_` region records,
            // engine frame centre, extents, yaw).
            let bytes = read_slot(formats::ftable::zone_slot(u32::from(zone)));
            for b in formats::sub_area::zone_door_boxes(&bytes).unwrap() {
                let [x, y, z] = b.centre_engine();
                let [sx, sy, sz] = b.scale;
                println!(
                    "{zone}\t{}\tcentre ({x:.1}, {y:.1}, {z:.1})\textent ({sx:.2}, {sy:.2}, {sz:.2})\tyaw {:.2}",
                    String::from_utf8_lossy(&b.tag),
                    b.yaw
                );
            }
        }
        "entered" => {
            // re718: entered <zone> [<x> <y> <z>]: the sub-area the client's
            // box follow has loaded at a point (zone::entered_sub_area), or at
            // every authored customer spot of the zone's shopkeepers.
            let bytes = read_slot(formats::ftable::zone_slot(u32::from(zone)));
            let boxes = formats::sub_area::zone_boxes(&bytes).unwrap();
            let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let at = |x: f32, y: f32, z: f32| {
                let g = world.ground(glam::Vec2::new(x, z), y + 0.5);
                let feet = glam::Vec3::new(x, g.map_or(y, |g| g.height), z);
                asset_cache::zone::entered_sub_area(&boxes, &world, feet, 20_000)
            };
            if let (Some(x), Some(y), Some(z)) = (f(2), f(3), f(4)) {
                println!("{zone}\t({x}, {y}, {z})\t{:?}", at(x, y, z));
            } else {
                for v in world_core::town_vendors::area_vendors(zone) {
                    if let Some(s) = v.spot {
                        println!(
                            "{zone}\t{}\tcustomer ({:.2}, {:.2})\t{:?}",
                            v.name,
                            s.customer.x,
                            s.customer.y,
                            at(s.customer.x, s.position.y, s.customer.y)
                        );
                    }
                }
            }
        }
        mode @ ("drawn" | "behind" | "stalls" | "dprobe" | "dmap" | "dbox" | "shops" | "pair"
        | "walk") => drawn_modes(mode, zone, &args, &root, &read_slot),
        other => panic!("unknown mode {other}"),
    }
}

/// The re710 modes over the zone's drawn mesh (the shop counters stand only
/// there; the collision has none):
///
/// - `drawn <zone> <x0> <z0> <x1> <z1> <y> [x,z...]` — a top-down text map
///   (0.25 m cells, north up) of the collision floor near height y and the
///   drawn shapes over it: `.` clear standable floor, `,` floor a body cannot
///   stand on, `C` a drawn counter top (0.6-1.4 m over the floor), `l` a low
///   drawn shape, `H` a tall one, blank no floor; letters (A, B, ...) mark the points;
/// - `stalls <zone> <x0> <z0> <x1> <z1>` — every drawn counter (connected
///   counter-top cells over walkable collision floor, 0.5 m cells) with its
///   extent, floor height and size;
/// - `behind <zone> <x> <y> <z> <door_x> <door_z> <keepers> [<radius>]` — the
///   keeper spots behind a drawn counter in the shop room around a feet
///   point: the customer side is the drawn-clear floor reached from the
///   door point; each keeper stands on standable, drawn-clear floor whose line
///   to a customer spot 1.0-2.3 m away crosses the counter
///   (`town_vendors::across_counter`), the customer spot on the door side.
fn drawn_modes(
    mode: &str,
    zone: u16,
    args: &[String],
    root: &std::path::Path,
    read_slot: &dyn Fn(usize) -> Vec<u8>,
) {
    use glam::{Vec2, Vec3};
    use world_core::town_vendors::{across_counter, drawn_clear, drawn_rise, COUNTER_RISE};
    let f = |i: usize| args[i].parse::<f32>().unwrap();
    let bytes = read_slot(formats::ftable::zone_slot(u32::from(zone)));
    let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
    let world = world_core::collision::CollisionWorld::new(
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
    );
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let t0 = std::time::Instant::now();
    // Every sub-area the zone's boxes name, drawn as loaded (the shop
    // interiors are sub-area models); SUBAREAS=0 draws none.
    let mut areas: Vec<u16> = formats::sub_area::zone_boxes(&bytes)
        .unwrap()
        .iter()
        .map(|b| b.area)
        .filter(|a| *a != 0)
        .collect();
    areas.sort_unstable();
    areas.dedup();
    // SUBAREAS=0 draws none; SUBAREAS=a,b draws only those (as the client
    // draws a shop with its own interior loaded, `zone::shop_sub_area`).
    if let Ok(only) = std::env::var("SUBAREAS") {
        let only: Vec<u16> = only.split(',').filter_map(|s| s.parse().ok()).collect();
        areas.retain(|a| only.contains(a));
    }
    let files: Vec<(u16, Vec<u8>)> = areas
        .iter()
        .map(|a| (*a, read_slot(formats::event::sub_area_file(*a) as usize)))
        .collect();
    let subs: Vec<(u16, &[u8])> = files.iter().map(|(a, b)| (*a, b.as_slice())).collect();
    eprintln!("sub-areas {areas:?}");
    let drawn_mesh = asset_cache::zone::drawn_mesh(&bytes, &literal, &calibration, &subs).unwrap();
    let drawn = world_core::town_vendors::drawn_world(
        drawn_mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| drawn_mesh.vertices[i as usize].position)),
    );
    eprintln!(
        "drawn mesh {} triangles in {:.1} s",
        drawn_mesh.indices.len() / 3,
        t0.elapsed().as_secs_f32()
    );
    let floor = |xz: Vec2, near: f32| -> Option<(Vec3, bool)> {
        let g = world.ground(xz, near + 0.6)?;
        let feet = Vec3::new(xz.x, g.height, xz.y);
        Some((feet, g.normal.y > 0.85 && world.can_stand(feet, 0.3)))
    };
    let xz = |p: Vec3| Vec2::new(p.x, p.z);
    match mode {
        "drawn" => {
            let (x0, z0, x1, z1, y) = (f(2), f(3), f(4), f(5), f(6));
            let marks: Vec<Vec2> = args[7..]
                .iter()
                .map(|s| {
                    let (a, b) = s.split_once(',').unwrap();
                    Vec2::new(a.parse().unwrap(), b.parse().unwrap())
                })
                .collect();
            let mut z = z1;
            while z >= z0 {
                let mut line = format!("{z:>7.2} ");
                let mut x = x0;
                while x <= x1 {
                    let q = Vec2::new(x, z);
                    let top = world.ground(q, y + 2.0).map(|g| g.height - y);
                    let heights = std::env::var("HEIGHTS").is_ok();
                    let mut c = match floor(q, y) {
                        // HEIGHTS: the drawn top over y in 0.25 m steps
                        // (body height), '.' level, '-' lower, ' ' none.
                        _ if heights => match drawn.ground(q, y + 2.2) {
                            Some(g) if (g.height - y).abs() < 0.12 => '.',
                            Some(g) if g.height < y => '-',
                            Some(g) => {
                                char::from_digit((((g.height - y) / 0.25) as u32).min(9), 10)
                                    .unwrap()
                            }
                            None => ' ',
                        },
                        _ if top.is_some_and(|r| r > 1.4) => 'W',
                        _ if top.is_some_and(|r| r > 0.6) => 'K',
                        Some((feet, stand)) if (feet.y - y).abs() <= 0.6 => {
                            match drawn_rise(&drawn, feet) {
                                None if stand => '.',
                                None => ',',
                                Some(r) if COUNTER_RISE.contains(&r) => 'C',
                                Some(r) if r < *COUNTER_RISE.start() => 'l',
                                Some(_) => 'H',
                            }
                        }
                        _ => ' ',
                    };
                    if let Some(k) = marks.iter().position(|m| m.distance(q) < 0.13) {
                        c = (b'A' + (k % 26) as u8) as char;
                    }
                    line.push(c);
                    x += 0.25;
                }
                println!("{line}");
                z -= 0.25;
            }
            println!("x from {x0} by 0.25 m");
        }
        "shops" => {
            // shops <zone> <x0> <z0> <x1> <z1>: every place a keeper can stand
            // behind a drawn counter (0.5 m cells): standable, drawn-clear
            // floor with, in one of 16 directions, a counter
            // (`across_counter`) and standable drawn-clear floor at the same
            // level 1.4-2.2 m beyond it, in the collision sight line 1 m up
            // (the authority's buy range test). Prints groups of such cells (within
            // 1 m of each other) with their extent, floor and facings.
            let (x0, z0, x1, z1) = (f(2), f(3), f(4), f(5));
            let key = |p: Vec2| ((p.x * 2.).round() as i32, (p.y * 2.).round() as i32);
            let mut found: std::collections::HashMap<(i32, i32), (Vec3, Vec<i32>)> =
                Default::default();
            let ok = |p: Vec3| world.can_stand(p, 0.3) && drawn_clear(&drawn, p, 0.3);
            let mut x = (x0 * 2.).round() / 2.;
            while x <= x1 {
                let mut z = (z0 * 2.).round() / 2.;
                while z <= z1 {
                    let q = Vec2::new(x, z);
                    let mut ceiling = 1000.;
                    // Every storey's floor under this column.
                    while let Some(g) = world.ground(q, ceiling) {
                        ceiling = g.height - 1.8;
                        let feet = Vec3::new(x, g.height, z);
                        if g.normal.y < 0.85
                            || !(0..8).any(|k| {
                                let a = std::f32::consts::TAU * k as f32 / 8.;
                                let d = Vec3::new(a.cos(), 0., a.sin()) * 0.8;
                                drawn_rise(&drawn, feet + d)
                                    .is_some_and(|r| COUNTER_RISE.contains(&r))
                            })
                            || !ok(feet)
                        {
                            continue;
                        }
                        let mut dirs = Vec::new();
                        for k in 0..16 {
                            let a = std::f32::consts::TAU * k as f32 / 16.;
                            let dir = Vec2::new(a.sin(), a.cos());
                            let hit = [1.4f32, 1.8, 2.2].into_iter().any(|d| {
                                let c = q + dir * d;
                                world.ground(c, g.height + 0.3).is_some_and(|cg| {
                                    let cp = Vec3::new(c.x, cg.height, c.y);
                                    (cg.height - g.height).abs() <= 0.2
                                        && ok(cp)
                                        && world.segment_hit(feet + Vec3::Y, cp + Vec3::Y).is_none()
                                        && across_counter(&drawn, feet, cp)
                                })
                            });
                            if hit {
                                dirs.push((a.to_degrees().round()) as i32);
                            }
                        }
                        if !dirs.is_empty() {
                            found.insert(key(q), (feet, dirs));
                        }
                    }
                    z += 0.5;
                }
                x += 0.5;
            }
            let mut seen = std::collections::HashSet::new();
            let mut groups = Vec::new();
            for k in found.keys() {
                if !seen.insert(*k) {
                    continue;
                }
                let mut todo = vec![*k];
                let mut cells = vec![*k];
                while let Some((i, j)) = todo.pop() {
                    for di in -2..=2 {
                        for dj in -2..=2 {
                            let q = (i + di, j + dj);
                            if found.contains_key(&q)
                                && (found[&q].0.y - found[&(i, j)].0.y).abs() < 0.5
                                && seen.insert(q)
                            {
                                todo.push(q);
                                cells.push(q);
                            }
                        }
                    }
                }
                groups.push(cells);
            }
            groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
            for g in &groups {
                let pts: Vec<Vec3> = g.iter().map(|k| found[k].0).collect();
                let c = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
                let (mut ax, mut bx, mut az, mut bz) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                for p in &pts {
                    (ax, bx, az, bz) = (ax.min(p.x), bx.max(p.x), az.min(p.z), bz.max(p.z));
                }
                let mut facings: Vec<i32> = g.iter().flat_map(|k| found[k].1.clone()).collect();
                facings.sort_unstable();
                facings.dedup();
                println!(
                    "{zone}\tbehind {} cells\tcentre ({:.1}, {:.2}, {:.1})\tx {ax:.1}..{bx:.1} z {az:.1}..{bz:.1}\tfacing {facings:?}",
                    g.len(),
                    c.x,
                    c.y,
                    c.z
                );
            }
        }
        "stalls" => {
            let (x0, z0, x1, z1) = (f(2), f(3), f(4), f(5));
            let key = |p: Vec2| ((p.x * 2.).round() as i32, (p.y * 2.).round() as i32);
            let mut counter = std::collections::HashMap::new();
            let mut x = (x0 * 2.).round() / 2.;
            while x <= x1 {
                let mut z = (z0 * 2.).round() / 2.;
                while z <= z1 {
                    let q = Vec2::new(x, z);
                    if let Some(g) = world.ground(q, 1000.) {
                        let feet = Vec3::new(x, g.height, z);
                        if g.normal.y > 0.85
                            && drawn_rise(&drawn, feet).is_some_and(|r| COUNTER_RISE.contains(&r))
                        {
                            counter.insert(key(q), g.height);
                        }
                    }
                    z += 0.5;
                }
                x += 0.5;
            }
            let mut seen = std::collections::HashSet::new();
            let mut clusters = Vec::new();
            for (&k, &h) in &counter {
                if !seen.insert(k) {
                    continue;
                }
                let mut todo = vec![(k, h)];
                let mut cells = vec![(k, h)];
                while let Some(((i, j), h)) = todo.pop() {
                    for n in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let q = (i + n.0, j + n.1);
                        if let Some(&hq) = counter.get(&q) {
                            if (hq - h).abs() < 0.3 && seen.insert(q) {
                                todo.push((q, hq));
                                cells.push((q, hq));
                            }
                        }
                    }
                }
                clusters.push(cells);
            }
            clusters.sort_by_key(|c| std::cmp::Reverse(c.len()));
            for c in clusters.iter().filter(|c| c.len() >= 3) {
                let (mut ax, mut bx, mut az, mut bz) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                for ((i, j), _) in c {
                    let (x, z) = (*i as f32 / 2., *j as f32 / 2.);
                    (ax, bx, az, bz) = (ax.min(x), bx.max(x), az.min(z), bz.max(z));
                }
                let h = c.iter().map(|(_, h)| h).sum::<f32>() / c.len() as f32;
                println!(
                    "{zone}\tcounter {} cells\tx {ax:.1}..{bx:.1}\tz {az:.1}..{bz:.1}\tfloor {h:.2}",
                    c.len()
                );
            }
        }
        "behind" => {
            let seed = Vec3::new(f(2), f(3), f(4));
            let door = Vec2::new(f(5), f(6));
            let keepers: usize = args[7].parse().unwrap();
            let radius = args.get(8).map_or(10., |s| s.parse().unwrap());
            const S: f32 = 0.25;
            let key = |p: Vec2| ((p.x / S).round() as i32, (p.y / S).round() as i32);
            let at = |k: (i32, i32)| Vec2::new(k.0 as f32 * S, k.1 as f32 * S);
            // The room: standable collision floor at the seed's level within
            // the radius (not flooded: a collision counter may part it).
            let mut room: std::collections::HashMap<(i32, i32), Vec3> = Default::default();
            let r = (radius / S).ceil() as i32;
            let c0 = key(xz(seed));
            for i in -r..=r {
                for j in -r..=r {
                    let q = (c0.0 + i, c0.1 + j);
                    if at(q).distance(xz(seed)) > radius {
                        continue;
                    }
                    if let Some((feet, _)) = floor(at(q), seed.y) {
                        if (feet.y - seed.y).abs() <= 0.35 && world.can_stand(feet, 0.2) {
                            room.insert(q, feet);
                        }
                    }
                }
            }
            // The customer side: drawn-clear floor reached from the door.
            let clear = |k: &(i32, i32)| drawn_clear(&drawn, room[k], 0.2);
            let Some(entry) = room
                .keys()
                .filter(|k| clear(k))
                .min_by(|a, b| at(**a).distance(door).total_cmp(&at(**b).distance(door)))
                .copied()
            else {
                println!("no clear floor");
                return;
            };
            // Walking distance (cells) from the door over drawn-clear floor.
            let mut front = std::collections::HashMap::from([(entry, 0usize)]);
            let mut todo = std::collections::VecDeque::from([entry]);
            while let Some(k) = todo.pop_front() {
                let d = front[&k];
                for n in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let q = (k.0 + n.0, k.1 + n.1);
                    if room.contains_key(&q) && !front.contains_key(&q) && clear(&q) {
                        front.insert(q, d + 1);
                        todo.push_back(q);
                    }
                }
            }
            // OPEN=1 (an open stall, no door): every clear cell is customer
            // floor and neither the detour nor the door-facing rule applies.
            let open_stall = std::env::var("OPEN").is_ok_and(|s| s == "1");
            if open_stall {
                for k in room.keys() {
                    if clear(k) {
                        front.entry(*k).or_insert(0);
                    }
                }
            }
            println!(
                "room {} cells; customer side {} cells from ({:.2}, {:.2})",
                room.len(),
                front.len(),
                at(entry).x,
                at(entry).y
            );
            // Keeper and customer stand on the shop floor (the seed's level,
            // not a raised display or stage) where a body fits clear of every
            // drawn shape.
            let body: std::collections::HashSet<(i32, i32)> = room
                .iter()
                .filter(|(_, p)| {
                    (p.y - seed.y).abs() <= 0.35
                        && world.can_stand(**p, 0.3)
                        && drawn_clear(&drawn, **p, 0.3)
                })
                .map(|(k, _)| *k)
                .collect();
            let mut pairs = Vec::new();
            let reach = (2.3 / S).ceil() as i32;
            for (k, &p) in &room {
                if !body.contains(k) {
                    continue;
                }
                let near = (-reach..=reach)
                    .flat_map(|i| (-reach..=reach).map(move |j| (k.0 + i, k.1 + j)))
                    .filter(|c| front.contains_key(c) && body.contains(c));
                for c in near {
                    let c = &c;
                    let cp = room[c];
                    let d = cp.distance(p);
                    // The keeper's side: shut off from the door, or a walk
                    // round the counter at least 3 m longer than the
                    // customer's.
                    let detour = front
                        .get(k)
                        .map_or(usize::MAX, |dk| dk.saturating_sub(front[c]));
                    // ... and faces the way customers come in.
                    let faces_door =
                        (xz(cp) - xz(p)).normalize().dot((door - xz(p)).normalize()) >= 0.3;
                    if !(1.2..=2.3).contains(&d)
                        || (cp.y - p.y).abs() > 0.3
                        || (!open_stall && (detour < (3.0 / S) as usize || !faces_door))
                        || !across_counter(&drawn, p, cp)
                        || world
                            .segment_hit(p + Vec3::Y * 1.0, cp + Vec3::Y * 1.0)
                            .is_some()
                    {
                        continue;
                    }
                    pairs.push((p, cp, d, front.contains_key(k), detour));
                }
            }
            println!("{} keeper/customer pairs across a counter", pairs.len());
            // A keeper shut off from the customer side first, then the
            // longest walk round.
            // Then the keepers nearest the seed (whole 2 m bands): the seed
            // names the counter.
            let band = |p: Vec3| (p.distance(seed) / 2.) as u32;
            pairs.sort_by(|a, b| {
                a.3.cmp(&b.3)
                    .then(b.4.min(400).cmp(&a.4.min(400)))
                    .then(band(a.0).cmp(&band(b.0)))
                    .then(a.2.total_cmp(&b.2))
            });
            let mut chosen: Vec<(Vec3, Vec3)> = Vec::new();
            for (p, c, d, open, _) in pairs {
                if chosen.len() >= keepers {
                    break;
                }
                if chosen
                    .iter()
                    .any(|(q, cq)| q.distance(p) < 1.3 || cq.distance(c) < 0.9)
                {
                    continue;
                }
                chosen.push((p, c));
                let to = c - p;
                println!(
                    "keeper\t{:.2}\t{:.2}\t{:.2}\t{:.0}\tcustomer\t{:.2}\t{:.2}\tdistance {d:.2}{}",
                    p.x,
                    p.y,
                    p.z,
                    to.x.atan2(to.z).to_degrees(),
                    c.x,
                    c.z,
                    if open {
                        " (keeper side open to the door)"
                    } else {
                        ""
                    }
                );
            }
        }
        "dmap" => {
            // dmap <zone> <x0> <z0> <x1> <z1> <ceiling> <base> <out.ppm> [x,z...]:
            // the drawn mesh's highest surface under the ceiling, top-down
            // (PPM px/m, north up), grey by height over <base> (black 0.5 m
            // below, white 2.5 m above); magenta where the collision has no
            // floor within 0.3 m of that drawn surface and the drawn surface is
            // 0.3 m or more above the collision floor (a drawn shape the body
            // walks through), cyan grid every metre (every 10 m under 8 px/m), marks yellow.
            let (x0, z0, x1, z1) = (f(2), f(3), f(4), f(5));
            let (ceiling, base) = (f(6), f(7));
            let out = &args[8];
            let marks: Vec<Vec2> = args[9..]
                .iter()
                .map(|s| {
                    let (a, b) = s.split_once(',').unwrap();
                    Vec2::new(a.parse().unwrap(), b.parse().unwrap())
                })
                .collect();
            let ppm: f32 = std::env::var("PPM")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(16.);
            let (w, h) = (((x1 - x0) * ppm) as usize, ((z1 - z0) * ppm) as usize);
            let mut img = vec![0u8; w * h * 3];
            for py in 0..h {
                for px in 0..w {
                    let x = x0 + (px as f32 + 0.5) / ppm;
                    let z = z1 - (py as f32 + 0.5) / ppm;
                    let q = Vec2::new(x, z);
                    let mut c = [40u8, 0, 0];
                    if let Some(g) = drawn.ground(q, ceiling) {
                        let v = (((g.height - base + 0.5) / 3.).clamp(0., 1.) * 255.) as u8;
                        c = [v, v, v];
                        let col = world.ground(q, g.height + 0.3).map(|c| c.height);
                        if col.is_none_or(|ch| g.height - ch >= 0.3) {
                            c = [v.max(90), v / 3, v.max(90)];
                        }
                    }
                    let step = if ppm < 8. { 10. } else { 1. };
                    let on = |v: f32| (v / step - (v / step).round()).abs() * step <= 0.5 / ppm;
                    if on(x) || on(z) {
                        c = [c[0] / 2, c[1] / 2 + 80, c[2] / 2 + 80];
                    }
                    if marks.iter().any(|m| m.distance(q) < 0.25) {
                        c = [255, 255, 0];
                    }
                    img[(py * w + px) * 3..][..3].copy_from_slice(&c);
                }
            }
            let mut file = format!("P6\n{w} {h}\n255\n").into_bytes();
            file.extend_from_slice(&img);
            std::fs::write(out, file).unwrap();
        }
        "pair" => {
            // pair <zone> <x> <y> <z> <cx> <cz>: the owned-test checks of one
            // keeper and customer spot (town-shops.tsv), each printed.
            let p = Vec3::new(f(2), f(3), f(4));
            let cq = Vec2::new(f(5), f(6));
            let g = world.ground(cq, p.y + 0.3);
            println!(
                "keeper stands {}",
                world_core::town_vendors::spot_stands(
                    &world,
                    &world_core::town_vendors::Spot {
                        position: p,
                        heading: 0.,
                        behind_counter: true,
                        customer: cq,
                    },
                )
            );
            let Some(g) = g else {
                println!("no customer floor");
                return;
            };
            let c = Vec3::new(cq.x, g.height, cq.y);
            let to = c - p;
            println!(
                "customer floor {:.2} stand {} distance {:.2} sight {} heading {:.0}",
                c.y,
                world.can_stand(c, 0.3),
                c.distance(p),
                world.segment_hit(p + Vec3::Y, c + Vec3::Y).is_none(),
                to.x.atan2(to.z).to_degrees()
            );
            println!(
                "drawn clear keeper {} customer {} counter {}",
                drawn_clear(&drawn, p, 0.25),
                drawn_clear(&drawn, c, 0.25),
                across_counter(&drawn, p, c)
            );
            let snapped = world
                .ground(xz(p), p.y + 0.3)
                .map(|g| Vec3::new(p.x, g.height, p.z));
            println!(
                "keeper floor {:?} counter from it {:?}",
                snapped.map(|s| s.y),
                snapped.map(|s| across_counter(&drawn, s, c))
            );
            let n = (to.length() / 0.1).ceil() as usize;
            let rises: Vec<String> = (1..n)
                .map(|k| {
                    let q = p + to * (k as f32 / n as f32);
                    drawn_rise(&drawn, Vec3::new(q.x, p.y, q.z))
                        .map_or("-".into(), |r| format!("{r:.2}"))
                })
                .collect();
            println!("rises {}", rises.join(" "));
        }
        "walk" => {
            // walk <zone> <x> <y> <z> [<tx> <tz>]: the owned test's backward
            // floor walk from a customer spot (rises <= 0.5 m, drops <= 1 m,
            // normal.y >= 0.65); prints the cells reached (to 20,000) and
            // whether the target cell is among them.
            let from = Vec3::new(f(2), f(3), f(4));
            let k = |p: Vec2| ((p.x * 2.).round() as i32, (p.y * 2.).round() as i32);
            let start = Vec2::new((from.x * 2.).round() / 2., (from.z * 2.).round() / 2.);
            let mut seen = std::collections::HashMap::from([(k(start), from.y)]);
            let mut todo = std::collections::VecDeque::from([(start, from.y)]);
            while let Some((p, h)) = todo.pop_front() {
                if seen.len() >= 20000 {
                    break;
                }
                for n in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                    let q = p + n * 0.5;
                    if seen.contains_key(&k(q)) {
                        continue;
                    }
                    let Some(g) = world.ground(
                        q,
                        h + std::env::var("DROP")
                            .ok()
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(1.0),
                    ) else {
                        continue;
                    };
                    if g.height < h - 0.5
                        || g.normal.y < 0.65
                        || !world.can_stand(Vec3::new(q.x, g.height, q.y), 0.3)
                    {
                        continue;
                    }
                    seen.insert(k(q), g.height);
                    todo.push_back((q, g.height));
                }
            }
            println!("{} cells", seen.len());
            if let Some(t) = args.get(5).map(|_| Vec2::new(f(5), f(6))) {
                println!("target reached {}", seen.contains_key(&k(t)));
            }
            let mut by: std::collections::BTreeMap<i32, usize> = Default::default();
            for h in seen.values() {
                *by.entry((h * 2.).round() as i32).or_default() += 1;
            }
            for (h, n) in by {
                println!("  floor {:.1}: {n}", h as f32 / 2.);
            }
        }
        "dbox" => {
            // dbox <zone> <x0> <y0> <z0> <x1> <y1> <z1>: drawn triangles with a
            // vertex inside the box, by up-facing / vertical / down-facing.
            let lo = Vec3::new(f(2), f(3), f(4));
            let hi = Vec3::new(f(5), f(6), f(7));
            let (mut up, mut side, mut down) = (0, 0, 0);
            for t in drawn_mesh.indices.as_chunks::<3>().0 {
                let p = t.map(|i| Vec3::from(drawn_mesh.vertices[i as usize].position));
                if !p.iter().any(|v| v.cmpge(lo).all() && v.cmple(hi).all()) {
                    continue;
                }
                let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                match n.y {
                    y if y > 0.7 => up += 1,
                    y if y < -0.7 => down += 1,
                    _ => side += 1,
                }
            }
            println!("up {up} side {side} down {down}");
        }
        "dprobe" => {
            let q = Vec2::new(f(2), f(3));
            let mut ceiling = f(4);
            while let Some(g) = drawn.ground(q, ceiling) {
                println!("drawn {:.2} normal.y {:.2}", g.height, g.normal.y);
                ceiling = g.height - 0.05;
            }
            let mut ceiling = f(4);
            while let Some(g) = world.ground(q, ceiling) {
                println!("collision {:.2} normal.y {:.2}", g.height, g.normal.y);
                ceiling = g.height - 0.05;
            }
        }
        _ => unreachable!(),
    }
}
