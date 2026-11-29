//! Read-only comparison of the two existing riser classifiers for one bundle.
use asset_cache::bundle::ExplorationBundle;
use glam::Vec3;
use std::{collections::BTreeSet, path::Path};
use world_core::collision::CollisionWorld;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("compare_collision_rules BUNDLE")?;
    if args.next().is_some() {
        return Err("compare_collision_rules BUNDLE".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&path))?;
    let triangles: Vec<_> = bundle
        .terrain
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|ids| ids.map(|id| bundle.terrain.vertices[id as usize].position))
        .filter(|tri| {
            let v = tri.map(Vec3::from);
            v.iter().all(|p| p.is_finite())
                && (v[1] - v[0]).cross(v[2] - v[0]).length_squared() >= 1e-10
        })
        .collect();
    let first: BTreeSet<_> = CollisionWorld::new(triangles.iter().copied())
        .step_risers()
        .into_iter()
        .collect();
    let second: BTreeSet<_> = CollisionWorld::new_sloped_landings(triangles.iter().copied())
        .step_risers()
        .into_iter()
        .collect();
    let scoped: BTreeSet<_> = CollisionWorld::new(triangles.iter().copied())
        .for_scene(bundle.zone)
        .step_risers()
        .into_iter()
        .collect();
    if !first.is_subset(&second) {
        return Err("Rule two unexpectedly removed a rule-one riser".into());
    }
    if !first.is_subset(&scoped) || !scoped.is_subset(&second) {
        return Err("Scoped rule is not between rules one and two".into());
    }
    println!("scene={:016x} triangles={} rule1={} rule2={} added={} scoped={} scoped_added={}; diagnostic classification only, not host-route or native-parity proof", bundle.zone, triangles.len(), first.len(), second.len(), second.len() - first.len(), scoped.len(), scoped.len() - first.len());
    for &i in second.difference(&first) {
        let v = triangles[i].map(Vec3::from);
        let min = v[0].min(v[1]).min(v[2]);
        let max = v[0].max(v[1]).max(v[2]);
        println!(
            "added={i} min={min:?} max={max:?} height={:.6}",
            max.y - min.y
        );
    }
    Ok(())
}
