//! The flames of the zones' own lamps and fires (`asset_cache::zone_flames`):
//! bake, check, and measure what stands near a place.
//!
//! `zone_flames bake <NEW file>` (reads `FFXI_DATA_DIR`) |
//! `zone_flames check <file>` | `zone_flames cost <file> [zone]`: per zone
//! the most images alive around any of its flames and the time of a tick.
use asset_cache::original_emote_particle::weather::{Camera, WeatherSimulation};
use asset_cache::zone_flames as flames;
use glam::{Mat4, Vec3};
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let set = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["bake", out] => {
            if Path::new(out).exists() {
                return Err(format!("{out} exists"));
            }
            let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?;
            let set = flames::bake(Path::new(&root), 1..300)?;
            flames::write(Path::new(out), &set)?;
            flames::read(Path::new(out))?
        }
        ["check", path] => flames::read(Path::new(path))?,
        ["cost", path] => return cost(&flames::read(Path::new(path))?, None),
        ["cost", path, zone] => {
            let zone = zone.parse().map_err(|_| "zone id")?;
            return cost(&flames::read(Path::new(path))?, Some(zone));
        }
        _ => return Err("zone_flames bake <NEW file> | check <file> | cost <file> [zone]".into()),
    };
    let (mut zones, mut sets, mut sources) = (0, 0, 0);
    for id in set.zone_ids() {
        let found = set.zone(id).unwrap()?;
        zones += 1;
        sets += found.len();
        sources += found.iter().map(|s| s.direct.len()).sum::<usize>();
    }
    println!("PASS zone flames: {zones} zones, {sets} sets, {sources} sources");
    Ok(())
}

fn cost(set: &flames::ZoneFlames, only: Option<u16>) -> Result<(), String> {
    for id in set.zone_ids().filter(|z| only.is_none_or(|o| o == *z)) {
        let sets = set.zone(id).unwrap()?;
        let places: Vec<Vec3> = sets
            .iter()
            .flat_map(|s| {
                s.direct.iter().map(|g| {
                    Vec3::from(
                        s.particles.generators()[usize::from(*g)]
                            .create()
                            .position(),
                    )
                })
            })
            .collect();
        // Up to four places spread over the file's order.
        let mut worst = (0, 0., 0.);
        for place in places.iter().step_by(places.len().div_ceil(4)) {
            let camera = Camera {
                view: Mat4::from_translation(-(*place + Vec3::new(3., -2., 3.))),
                distance: flames::FAR,
            };
            let (mut drawn, mut step, mut draw) = (0, 0., 0.);
            for (i, s) in sets.iter().enumerate() {
                let mut sim = WeatherSimulation::new(s.particles.clone(), &s.direct, i as u64)?;
                sim.advance_to_at(120, camera, None, 0.)?;
                let start = Instant::now();
                sim.advance_to_at(150, camera, None, 0.)?;
                step += start.elapsed().as_secs_f64() / 30.;
                let start = Instant::now();
                drawn += sim.draws(camera, 1.)?.len();
                draw += start.elapsed().as_secs_f64();
            }
            if drawn >= worst.0 {
                worst = (drawn, step * 1e6, draw * 1e6);
            }
        }
        println!(
            "zone {id}: {} sets, {} sources; most images {}, tick {:.0} us, draw list {:.0} us",
            sets.len(),
            places.len(),
            worst.0,
            worst.1,
            worst.2
        );
    }
    Ok(())
}
