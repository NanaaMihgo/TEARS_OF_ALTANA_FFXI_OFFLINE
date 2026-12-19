//! re751 survey of the teleport sites and arrivals (`world_core::warp_network`)
//! on the owned data. Read-only; prints one line per row.
//!
//! `warp_survey names`  the owned area name of every area of the tables
//!                      (`content/npc/area-names.tsv` rows); `names all`:
//!                      of every area of the world
//! `warp_survey check`  for every site and arrival of a carried area: the owned
//!                      entity row of each site, the floor and standing check
//!                      on the owned collision, and the drawn-mesh clearance
//!
//! Needs FFXI_DATA_DIR.
use formats::entity_names::{AreaNames, EntityNames, AREA_NAME_SLOT};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;
use world_core::warp_network as wn;

fn main() -> Result<(), String> {
    let mode = std::env::args().nth(1).unwrap_or_default();
    // Optional: `drawn` also builds each zone's drawn mesh (slow); a list of
    // zone numbers limits the check to them.
    let rest: Vec<String> = std::env::args().skip(2).collect();
    let with_drawn = rest.iter().any(|a| a == "drawn");
    let only: Vec<u16> = rest.iter().filter_map(|a| a.parse().ok()).collect();
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?;
    let root = std::path::Path::new(&root);
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let read = |slot: usize| -> Result<Vec<u8>, String> {
        let file = tables.resolve(slot).ok_or(format!("slot {slot}"))?;
        std::fs::read(formats::ftable::FileTables::path_for(root, &file)).map_err(|e| e.to_string())
    };
    let area_bytes = read(AREA_NAME_SLOT)?;
    let areas = AreaNames::decode(&area_bytes).map_err(|e| e.to_string())?;
    let mut zones: Vec<u16> = wn::sites()
        .iter()
        .map(|s| s.at.zone)
        .chain(wn::destinations().iter().map(|d| d.arrival.zone))
        .collect();
    if mode == "names" && rest.iter().any(|a| a == "all") {
        zones.extend(world_core::landscapes::VERIFIED.iter().map(|l| l.area));
    }
    zones.sort_unstable();
    zones.dedup();
    if mode == "names" {
        for zone in zones {
            if let Some(name) = areas.get(zone) {
                println!("{zone}\t{}", String::from_utf8_lossy(name));
            }
        }
        return Ok(());
    }
    if mode != "check" {
        return Err("warp_survey names | check".into());
    }
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let mut tally: BTreeMap<&str, u32> = BTreeMap::new();
    for zone in zones
        .into_iter()
        .filter(|z| wn::carried(*z) && (only.is_empty() || only.contains(z)))
    {
        let bytes = read(100 + usize::from(zone))?;
        let mesh = asset_cache::zone::terrain_mesh(&bytes).map_err(|e| e.to_string())?;
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        );
        let drawn = if with_drawn {
            let drawn = asset_cache::zone::drawn_mesh(&bytes, &literal, &calibration, &[])
                .map_err(|e| e.to_string())?;
            Some(world_core::town_vendors::drawn_world(
                drawn
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| drawn.vertices[i as usize].position)),
            ))
        } else {
            None
        };
        let names_bytes = read(6720 + usize::from(zone))?;
        let names = EntityNames::decode(&names_bytes).map_err(|e| e.to_string())?;
        for s in wn::sites().iter().filter(|s| s.at.zone == zone) {
            let owned: Vec<_> = names.candidates(s.id).collect();
            let entity = if owned.len() == 1 && owned[0].name_bytes == s.name.as_bytes() {
                "owned".to_string()
            } else {
                let by_name: Vec<String> = names
                    .rows()
                    .iter()
                    .filter(|r| r.name_bytes == s.name.as_bytes())
                    .map(|r| format!("{:03x}", r.id & 0xfff))
                    .collect();
                format!("MISMATCH owned-by-name={}", by_name.join(","))
            };
            let floor = wn::site_floor(&world, s.at);
            let verdict = match floor {
                Some(f) => format!("floor dy={:+.2}", f.y - s.at.position.y),
                None => "NO-FLOOR".into(),
            };
            *tally
                .entry(if floor.is_some() && entity == "owned" {
                    "site ok"
                } else {
                    "site bad"
                })
                .or_default() += 1;
            println!(
                "site\t{zone}\t{:08x}\t{}\t{:?}\t{:.2},{:.2},{:.2}\t{entity}\t{verdict}",
                s.id, s.name, s.role, s.at.position.x, s.at.position.y, s.at.position.z
            );
        }
        for d in wn::destinations().iter().filter(|d| d.arrival.zone == zone) {
            let a = wn::warp_arrival(&world, d);
            let clear = a.map(|p| {
                drawn
                    .as_ref()
                    .is_none_or(|drawn| world_core::town_vendors::drawn_clear(drawn, p, 0.3))
            });
            // A drawn-blocked arrival: the nearest clear standing point on a
            // ring of 0.5-4 m around it (a correction candidate).
            if let (Some(p), Some(false), Some(drawn)) = (a, clear, drawn.as_ref()) {
                let found = (1..=8).find_map(|r| {
                    (0..16).find_map(|k| {
                        let ang = std::f32::consts::TAU * k as f32 / 16.;
                        let q = p + Vec3::new(ang.cos(), 0., ang.sin()) * (r as f32 * 0.5);
                        let g = world.ground(Vec2::new(q.x, q.z), q.y + 0.5)?;
                        let q = Vec3::new(q.x, g.height, q.z);
                        (wn::stands(&world, q)
                            && world_core::town_vendors::drawn_clear(drawn, q, 0.3)
                            && world.segment_hit(p + Vec3::Y, q + Vec3::Y).is_none())
                        .then_some(q)
                    })
                });
                println!(
                    "suggest\t{zone}\t{:?}:{}\t{found:?}",
                    d.key.network, d.key.index
                );
            }
            let verdict = match (a, clear) {
                (Some(p), Some(c)) => format!(
                    "arrival moved={:.2} dy={:+.2} drawn-clear={c}",
                    Vec2::new(p.x - d.arrival.position.x, p.z - d.arrival.position.z).length(),
                    p.y - d.arrival.position.y
                ),
                _ => "NO-ARRIVAL".into(),
            };
            *tally
                .entry(match (a, clear) {
                    (Some(_), Some(true)) => "arrival ok",
                    (Some(_), _) => "arrival drawn-blocked",
                    _ => "arrival bad",
                })
                .or_default() += 1;
            println!(
                "dest\t{zone}\t{:?}:{}\t{}\t{:.2},{:.2},{:.2}\t{verdict}",
                d.key.network,
                d.key.index,
                d.label,
                d.arrival.position.x,
                d.arrival.position.y,
                d.arrival.position.z
            );
            let _ = Vec3::ZERO;
        }
    }
    for (k, v) in tally {
        eprintln!("{k}: {v}");
    }
    Ok(())
}
