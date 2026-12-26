//! re750: where the authority places the towns' LandSandBoat NPCs in a
//! package's catalog areas (read only), checked against the owned collision
//! and drawn mesh.
//!
//! For each catalog area of a zone with `lsb_npcs` rows it builds the area as
//! the viewer does (`Authority::new_area` over the play bundle's collision)
//! and prints one line per row: `resident` (placed by `lsb_npcs`), `vendor`
//! or `mission` (an engine NPC standing at its retail spot), `population`
//! (the area's own row keeps its home), `elsewhere` (an engine NPC standing
//! at its engine spot), `dropped` (the spot does not stand on this
//! collision), with the row's height against the ground found. With
//! FFXI_DATA_DIR, each placed resident is also checked against the zone's
//! drawn mesh with every sub-area interior loaded (`zone::drawn_mesh`):
//! `inside` when a drawn shape rises 0.25-1.9 m over its feet
//! (`town_vendors::drawn_rise`).
//!
//! `off by` is the distance to the retail spot, and `unreached` an NPC no
//! floor leads to from the area's entry on foot (over a counter, behind a
//! lift or a door it may still be spoken to).
//!
//! re756: a placed NPC drawn with its own owned model (`lsb_npcs::
//! drawn_model`) is counted `own-model` and noted with the model.
//!
//! `town_npc_placements <package dir> <catalog file name>`
use std::path::Path;

fn drawn_world(zone: u16) -> Option<world_core::collision::CollisionWorld> {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR")?);
    let tables = formats::ftable::FileTables::open(&root).ok()?;
    let read_slot = |slot: usize| -> Option<Vec<u8>> {
        let r = tables.resolve(slot)?;
        std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).ok()
    };
    let bytes = read_slot(100 + usize::from(zone))?;
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).ok()?;
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).ok()?;
    let mut areas: Vec<u16> = formats::sub_area::zone_boxes(&bytes)
        .ok()?
        .iter()
        .map(|b| b.area)
        .filter(|a| *a != 0)
        .collect();
    areas.sort_unstable();
    areas.dedup();
    let files: Vec<(u16, Vec<u8>)> = areas
        .iter()
        .filter_map(|a| Some((*a, read_slot(formats::event::sub_area_file(*a) as usize)?)))
        .collect();
    let subs: Vec<(u16, &[u8])> = files.iter().map(|(a, b)| (*a, b.as_slice())).collect();
    let mesh = asset_cache::zone::drawn_mesh(&bytes, &literal, &calibration, &subs).ok()?;
    Some(world_core::town_vendors::drawn_world(
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
    ))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&args[0]);
    let catalog = std::fs::read_to_string(dir.join(&args[1])).unwrap();
    let mut seen = std::collections::HashSet::new();
    let mut totals = std::collections::BTreeMap::<&str, usize>::new();
    for line in catalog.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, bin, area_file, ..] = f[..] else {
            continue;
        };
        if bin == "-" {
            continue;
        }
        let area = asset_cache::area::read(&dir.join(area_file)).unwrap();
        let zone = area.binding().area_ordinal;
        let rows: Vec<_> = world_core::lsb_npcs::rows()
            .iter()
            .filter(|r| {
                r.zone == zone
                    && world_core::lsb_npcs::row(r.id).is_some_and(|f| std::ptr::eq(f, *r))
            })
            .collect();
        if rows.is_empty() || !seen.insert(zone) {
            continue;
        }
        let bundle = asset_cache::bundle::ExplorationBundle::read(&dir.join(bin)).unwrap();
        let mesh = &bundle.terrain;
        let ground = || {
            world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
        };
        let b = mesh.bounds().unwrap().center();
        let scene = area.binding().scene;
        let population: Vec<u32> = area.actors().iter().map(|a| a.id).collect();
        let authority = world_core::authority::Authority::new_area(
            ground(),
            glam::Vec2::new(b[0], b[2]),
            scene,
            std::sync::Arc::new(area),
        )
        .unwrap();
        let collision = &ground();
        let drawn = drawn_world(zone);
        let state = authority.state();
        // Everywhere the entry's floor leads on foot (no lift, door or drop).
        let reach = world_core::navigation::Reach::from(
            collision,
            state.player.position,
            f32::INFINITY,
            400_000,
        );
        let mut counts = std::collections::BTreeMap::<&str, usize>::new();
        for r in rows {
            let npc = state.npcs.iter().find(|n| n.id == r.id);
            let at_row = npc.is_some_and(|n| {
                glam::Vec2::new(n.position.x, n.position.z)
                    .distance(glam::Vec2::new(r.position.x, r.position.z))
                    < 0.05
            });
            let kind = match npc {
                _ if population.contains(&r.id) => "population",
                Some(_) if state.town_residents.contains(&r.id) => "resident",
                Some(_) if at_row && world_core::town_vendors::vendor_for(r.id).is_some() => {
                    "vendor"
                }
                Some(_) if at_row => "mission",
                Some(_) => "elsewhere",
                None if world_core::lsb_npcs::area_npcs(zone).any(|a| a.id == r.id) => "dropped",
                None => "not-served",
            };
            let mut note = String::new();
            let above = |world: &world_core::collision::CollisionWorld, up: f32| {
                world
                    .ground(
                        glam::Vec2::new(r.position.x, r.position.z),
                        r.position.y + up,
                    )
                    .map(|g| g.height - r.position.y)
            };
            if kind == "dropped" {
                note = format!(
                    "collision {:?}/{:?} drawn {:?}/{:?}",
                    above(collision, 0.3),
                    above(collision, 3.),
                    drawn.as_ref().and_then(|d| above(d, 0.3)),
                    drawn.as_ref().and_then(|d| above(d, 1.9)),
                );
            }
            if let Some(n) = npc {
                let off = glam::Vec2::new(n.position.x, n.position.z)
                    .distance(glam::Vec2::new(r.position.x, r.position.z));
                if off >= 0.05 {
                    note = format!(
                        "off by {off:.1} m, dy {:+.1}, there collision {:?} drawn {:?}",
                        n.position.y - r.position.y,
                        above(collision, 0.3),
                        drawn.as_ref().and_then(|d| above(d, 0.3)),
                    );
                    *counts.entry("off-spot").or_default() += 1;
                }
                if let Some(d) = &drawn {
                    // Drawn walls within a shoulder's width of the body's axis
                    // at chest height, and feet under or over the drawn floor.
                    let chest = n.position + glam::Vec3::Y * 1.1;
                    let walls = (0..8)
                        .filter(|k| {
                            let a = std::f32::consts::TAU * *k as f32 / 8.;
                            let out = chest + glam::Vec3::new(a.cos(), 0., a.sin()) * 0.2;
                            d.segment_hit(chest, out).is_some()
                        })
                        .count();
                    if walls > 0 {
                        note.push_str(&format!(" wall {walls}/8"));
                        *counts.entry("in-wall").or_default() += 1;
                    }
                    let gap = d
                        .ground(
                            glam::Vec2::new(n.position.x, n.position.z),
                            n.position.y + 0.25,
                        )
                        .map(|g| n.position.y - g.height);
                    if gap.is_none_or(|g| !(-0.08..=0.2).contains(&g)) {
                        note.push_str(&format!(" feet-gap {gap:?}"));
                        *counts.entry("feet-off-floor").or_default() += 1;
                    }
                }
            }
            if let Some(n) = npc.filter(|_| at_row) {
                note.push_str(&format!(" ground {:+.2}", n.position.y - r.position.y));
                if let Some(d) = &drawn {
                    if world_core::town_vendors::drawn_rise(d, n.position).is_some() {
                        // The drawn floor at the row's own height (a dais or
                        // stage the collision lacks).
                        let top = d
                            .ground(
                                glam::Vec2::new(r.position.x, r.position.z),
                                r.position.y + 0.3,
                            )
                            .map(|g| g.height);
                        note.push_str(&format!(" inside drawn-floor {top:?}"));
                        *counts.entry("inside-drawn").or_default() += 1;
                    }
                }
            }
            if npc.is_some_and(|n| reach.distance_to(n.position).is_none()) {
                note.push_str(" unreached");
                *counts.entry("unreached").or_default() += 1;
            }
            *counts.entry(kind).or_default() += 1;
            // re756: an NPC drawn with its own owned model (moogles,
            // chocobos, the named NPCs' models).
            if let Some(model) = npc.and(world_core::lsb_npcs::drawn_model(r.id)) {
                note.push_str(&format!(" model {model}"));
                *counts.entry("own-model").or_default() += 1;
            }
            println!(
                "{name}\t{zone}\t{:#010x}\t{}\t{kind}\t({:.2}, {:.2}, {:.2})\t{note}",
                r.id, r.name, r.position.x, r.position.y, r.position.z
            );
        }
        println!("== {name} ({zone}): {counts:?}");
        for (k, v) in counts {
            *totals.entry(k).or_default() += v;
        }
    }
    println!("== total {totals:?}");
}
