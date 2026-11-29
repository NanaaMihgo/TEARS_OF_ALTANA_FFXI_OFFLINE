//! re710: where the authority places each town shopkeeper in a package's
//! catalog areas (read only): builds each catalog area holding shopkeepers
//! as the viewer does (`Authority::new_area` over the area's play-file
//! collision) and prints, per shopkeeper, its authored spot or "ring" when it
//! fell back to the market ring.
//!
//! `town_shop_placements <package dir> <catalog file name>`
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&args[0]);
    let catalog = std::fs::read_to_string(dir.join(&args[1])).unwrap();
    let (mut spots, mut ring) = (0, 0);
    let mut seen = std::collections::HashSet::new();
    for line in catalog.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, bin, area_file, ..] = f[..] else {
            continue;
        };
        let area = asset_cache::area::read(&dir.join(area_file)).unwrap();
        let zone = area.binding().area_ordinal;
        if world_core::town_vendors::area_vendors(zone)
            .next()
            .is_none()
            || !seen.insert(zone)
        {
            continue;
        }
        let bundle = asset_cache::bundle::ExplorationBundle::read(&dir.join(bin)).unwrap();
        let mesh = &bundle.terrain;
        let collision = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        );
        let b = mesh.bounds().unwrap().center();
        let scene = area.binding().scene;
        let authority = world_core::authority::Authority::new_area(
            collision,
            glam::Vec2::new(b[0], b[2]),
            scene,
            std::sync::Arc::new(area),
        )
        .unwrap();
        for v in world_core::town_vendors::area_vendors(zone) {
            let Some(npc) = authority.state().npcs.iter().find(|n| n.id == v.id) else {
                println!("{name}\t{}\tabsent", v.name);
                continue;
            };
            let at_spot = v.spot.is_some_and(|s| s.position == npc.position);
            // A population row of the area itself keeps its own home.
            let population = authority
                .state()
                .area
                .as_ref()
                .is_some_and(|a| a.actor(v.id).is_some());
            if at_spot {
                spots += 1;
            } else if !population {
                ring += 1;
            }
            println!(
                "{name}\t{}\t{}\t({:.2}, {:.2}, {:.2})",
                v.name,
                if at_spot {
                    "spot"
                } else if population {
                    "population"
                } else {
                    "ring"
                },
                npc.position.x,
                npc.position.y,
                npc.position.z
            );
        }
    }
    println!("{spots} at their spots, {ring} on the ring");
}
