//! Read-only exact-segment collision/visual triangle diagnostic. Uses the same
//! CollisionWorld::segment_hit as authority target_selection_blocker, then
//! independently lists intersected mesh triangles to expose their geometry.
use glam::Vec3;
use std::path::Path;
fn intersect(a: Vec3, b: Vec3, t: [Vec3; 3]) -> Option<f32> {
    let d = b - a;
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-8 {
        return None;
    }
    let inv = det.recip();
    let s = a - t[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let time = e2.dot(q) * inv;
    (0.0..=1.0).contains(&time).then_some(time)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 7 {
        return Err("inspect_target_segment BUNDLE AX AY AZ BX BY BZ".into());
    }
    let n = args[1..]
        .iter()
        .map(|v| {
            v.parse::<f32>()
                .map_err(|_| "invalid coordinate".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let a = Vec3::new(n[0], n[1], n[2]);
    let b = Vec3::new(n[3], n[4], n[5]);
    if !a.is_finite()
        || !b.is_finite()
        || a.abs().max_element() > 1000000.
        || b.abs().max_element() > 1000000.
        || a.distance(b) > 1000.
    {
        return Err("non-finite or unbounded segment".into());
    }
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    println!(
        "scene={:016x} targeting_segment={a:?}->{b:?}; caller supplies exact eye-height endpoints",
        bundle.zone
    );
    for (label, mesh) in [
        ("collision", Some(&bundle.terrain)),
        ("visual", bundle.visual.as_ref().map(|v| &v.0)),
    ] {
        let Some(mesh) = mesh else {
            continue;
        };
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|i| i.map(|j| mesh.vertices[j as usize].position)),
        )
        .for_scene(bundle.zone);
        println!(
            "{label} authority_segment_hit={:?}",
            world.segment_hit(a, b)
        );
        let mut hits = Vec::new();
        for (index, ids) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
            let tri = ids.map(|j| Vec3::from(mesh.vertices[j as usize].position));
            if let Some(t) = intersect(a, b, tri) {
                let normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
                hits.push((t, index, tri, normal));
            }
        }
        hits.sort_by(|x, y| x.0.total_cmp(&y.0));
        println!("{label} intersection_count={}", hits.len());
        for (t, index, tri, normal) in hits.iter().take(16) {
            println!(
                "{label} tri={index} t={t:.8} point={:?} normal={normal:?} vertices={tri:?}",
                a + (b - a) * (*t)
            );
        }
    }
    Ok(())
}
