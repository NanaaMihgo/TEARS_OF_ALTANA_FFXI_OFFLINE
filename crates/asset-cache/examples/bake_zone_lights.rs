//! re887: bake every zone's own point lights from the owned install into
//! one private cache (packaged as `ui/zone.lights`), or check one. re890:
//! the bake also writes ENGINE lights for lamp props without an owned light
//! (their own row, flagged ENGINE); `--owned-only` writes re887's owned-only
//! cache (byte-identical to it). re901: lamps come from the reviewed table
//! (`zone_lights/lamps.tsv`) and take their kind's light when unpaired.
//!
//! `FFXI_DATA_DIR=<install> bake_zone_lights NEW_OUTPUT [--owned-only]`
//! `bake_zone_lights check CACHE [ZONE]`
use std::path::Path;

fn summary(cache: &asset_cache::zone_lights::Cache, zone: Option<u16>) {
    let (owned, engine) = cache.counts();
    println!(
        "{} zones, {} lights ({owned} owned, {engine} ENGINE)",
        cache.zones.len(),
        owned + engine
    );
    for (id, z) in &cache.zones {
        if zone.is_some_and(|only| only != *id) {
            continue;
        }
        let curved = z.lights.iter().filter(|l| l.curve.is_some()).count();
        let copied = z
            .engine
            .iter()
            .filter(|e| e.source == asset_cache::zone_lights::EngineSource::SameModel)
            .count();
        println!(
            "zone {id}: {} lights ({curved} on a day curve), {} curves, {} ENGINE ({copied} copied from the same model, {} kind default)",
            z.lights.len(),
            z.curves.len(),
            z.engine.len(),
            z.engine.len() - copied
        );
        if zone.is_some() {
            for l in &z.lights {
                println!(
                    "  {} at {:?} range {} strength {} rgb {:02x?} curve {:?}",
                    String::from_utf8_lossy(&l.name),
                    l.position,
                    l.range,
                    l.strength,
                    l.rgb,
                    l.curve
                );
            }
            for e in &z.engine {
                let l = e.light;
                println!(
                    "  ENGINE {} ({:?}) at {:?} range {} strength {} rgb {:02x?} curve {:?}",
                    String::from_utf8_lossy(&e.model).trim_end_matches(['\0', ' ']),
                    e.source,
                    l.position,
                    l.range,
                    l.strength,
                    l.rgb,
                    l.curve
                );
            }
        }
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bake = |output: &str, engine: bool| -> Result<(), String> {
        let output = Path::new(output);
        if output.exists() {
            return Err(format!("{} exists", output.display()));
        }
        let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?;
        let start = std::time::Instant::now();
        let cache = asset_cache::zone_lights::bake(Path::new(&root), engine)?;
        asset_cache::zone_lights::write(output, &cache)?;
        summary(&cache, None);
        println!(
            "wrote {} in {:.1}s",
            output.display(),
            start.elapsed().as_secs_f32()
        );
        Ok(())
    };
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check", path] | ["check", path, _] => {
            let cache = asset_cache::zone_lights::read(Path::new(path))?;
            let zone = args
                .get(2)
                .map(|z| z.parse().map_err(|_| "invalid zone"))
                .transpose()?;
            summary(&cache, zone);
            println!("PASS zone light cache");
            Ok(())
        }
        [output] => bake(output, true),
        [output, "--owned-only"] => bake(output, false),
        _ => Err("bake_zone_lights NEW_OUTPUT [--owned-only] | check CACHE [ZONE]".into()),
    }
}
