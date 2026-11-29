//! Private layered collision survey for authoring arrivals in imported areas.
//! Produces samples, not a decoded map/zone trigger or a full-walk playtest.
use std::{io::Write, path::Path};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !matches!(args.len(), 3 | 7) {
        return Err(
            "survey_walkable_layers BUNDLE NEW_PRIVATE_CSV STEP_METRES [MIN_X MAX_X MIN_Z MAX_Z]"
                .into(),
        );
    }
    let step = args[2].parse::<f32>().map_err(|e| e.to_string())?;
    if !step.is_finite() || !(1. ..=20.).contains(&step) {
        return Err("Step must be1..20 metres".into());
    }
    let output = Path::new(&args[1]);
    let parent = output
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo) && !parent.starts_with(repo.join("target")) {
        return Err("Use a new private cache outside tracked sources".into());
    }
    if let Some(owned) = std::env::var_os("FFXI_DATA_DIR") {
        if parent.starts_with(
            Path::new(&owned)
                .canonicalize()
                .map_err(|e| e.to_string())?,
        ) {
            return Err("Never write into the owned installation".into());
        }
    }
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let region = if args.len() == 7 {
        let values = args[3..]
            .iter()
            .map(|s| s.parse::<f32>().map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        if !values.iter().all(|v| v.is_finite()) || values[0] > values[1] || values[2] > values[3] {
            return Err("Invalid survey rectangle".into());
        }
        [
            values[0].max(bounds.min[0]),
            values[1].min(bounds.max[0]),
            values[2].max(bounds.min[2]),
            values[3].min(bounds.max[2]),
        ]
    } else {
        [bounds.min[0], bounds.max[0], bounds.min[2], bounds.max[2]]
    };
    if region[0] > region[1] || region[2] > region[3] {
        return Err("Survey rectangle lies outside terrain".into());
    }
    let samples =
        ((region[1] - region[0]) / step + 1.).ceil() * ((region[3] - region[2]) / step + 1.).ceil();
    if !samples.is_finite() || samples > 1_000_000. {
        return Err("Survey exceeds one million columns".into());
    }
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let mut out = std::io::BufWriter::new(
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .map_err(|e| e.to_string())?,
    );
    writeln!(out, "x,y,z").map_err(|e| e.to_string())?;
    let mut count = 0;
    let mut x = region[0].ceil();
    while x <= region[1] {
        let mut z = region[2].ceil();
        while z <= region[3] {
            let mut top = bounds.max[1] + 1.;
            for _ in 0..16 {
                let Some(hit) = world.ground(glam::Vec2::new(x, z), top) else {
                    break;
                };
                let p = glam::Vec3::new(x, hit.height, z);
                if world.can_stand(p, 0.3) {
                    writeln!(out, "{x:.3},{:.3},{z:.3}", hit.height).map_err(|e| e.to_string())?;
                    count += 1;
                }
                top = hit.height - 0.5;
                if top < bounds.min[1] {
                    break;
                }
            }
            z += step;
        }
        x += step;
    }
    out.flush().map_err(|e| e.to_string())?;
    println!("PASS private scene{:016x} layered standing survey: {count}samples, step{step}m, bounds{bounds:?}; no route or trigger inference",bundle.zone);
    Ok(())
}
