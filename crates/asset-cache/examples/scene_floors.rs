//! Read-only discovery of large horizontal collision surfaces in a cached area.
//! These are candidates, not asserted floors: roofs must still be rejected by
//! scene inspection and stated-height ground/body checks before authoring.
use asset_cache::bundle::ExplorationBundle;
use glam::Vec3;
use std::{collections::BTreeMap, path::Path};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 1 {
        return Err("scene_floors <bundle>".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let mut levels = BTreeMap::<i32, (f32, Vec3, Vec3, Vec3, usize)>::new();
    for indices in bundle.terrain.indices.as_chunks::<3>().0 {
        let [a, b, c] = indices.map(|i| Vec3::from(bundle.terrain.vertices[i as usize].position));
        let cross = (b - a).cross(c - a);
        let length = cross.length();
        if length <= 0.001 || cross.y / length < 0.995 {
            continue;
        }
        let center = (a + b + c) / 3.;
        let key = (center.y * 4.).round() as i32;
        let area = length * 0.5;
        let entry = levels.entry(key).or_insert((
            0.,
            Vec3::ZERO,
            Vec3::splat(f32::INFINITY),
            Vec3::splat(f32::NEG_INFINITY),
            0,
        ));
        entry.0 += area;
        entry.1 += center * area;
        entry.2 = entry.2.min(a).min(b).min(c);
        entry.3 = entry.3.max(a).max(b).max(c);
        entry.4 += 1;
    }
    let mut levels = levels.into_iter().collect::<Vec<_>>();
    levels.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
    println!(
        "scene={:016x}; horizontal surfaces only, not verified floor/actor positions",
        bundle.zone
    );
    for (height, (area, sum, min, max, count)) in levels.into_iter().take(24) {
        println!(
            "height={:.2} area={area:.1} center={:?} min={:?} max={:?} triangles={count}",
            height as f32 * 0.25,
            (sum / area).to_array(),
            min.to_array(),
            max.to_array()
        );
    }
    Ok(())
}
