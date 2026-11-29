//! Read-only planar-face inventory for a bounded owned landscape region.
use glam::Vec3;
use std::{collections::BTreeMap, path::Path};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 7 {
        return Err("inspect_mesh_planes BUNDLE MIN_X MIN_Y MIN_Z MAX_X MAX_Y MAX_Z".into());
    }
    let p = args[1..]
        .iter()
        .map(|v| v.parse::<f32>().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let lo = Vec3::new(p[0], p[1], p[2]);
    let hi = Vec3::new(p[3], p[4], p[5]);
    if !lo.is_finite() || !hi.is_finite() || !hi.cmpgt(lo).all() || (hi - lo).max_element() > 100. {
        return Err("Invalid bounded region".into());
    }
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    let inspect_visual_faces = std::env::var_os("FFXI_INSPECT_VISUAL_FACES").is_some();
    if let Some((_, surface)) = &bundle.visual {
        println!(
            "visual_repeat={} layers={}",
            surface.repeat,
            surface.images.len()
        );
    }
    for (label, mesh) in [
        ("collision", Some(&bundle.terrain)),
        ("visual", bundle.visual.as_ref().map(|v| &v.0)),
    ] {
        let mut planes = BTreeMap::<(usize, i32), (usize, f32, Vec3, Vec3)>::new();
        if let Some(mesh) = mesh {
            for t in mesh.indices.as_chunks::<3>().0 {
                let v = t.map(|i| Vec3::from(mesh.vertices[i as usize].position));
                let center = (v[0] + v[1] + v[2]) / 3.;
                if !center.cmpge(lo).all() || !center.cmple(hi).all() {
                    continue;
                }
                if label == "visual" && inspect_visual_faces {
                    let ids = *t;
                    let faces = ids.map(|i| mesh.vertices[i as usize]);
                    let surfaces = bundle
                        .visual
                        .as_ref()
                        .map(|(_, surface)| ids.map(|i| surface.vertices[i as usize]));
                    println!(
                        "visual_face center={center:?} vertices={faces:?} surfaces={surfaces:?}"
                    );
                }
                let normal = (v[1] - v[0]).cross(v[2] - v[0]);
                if normal.length() < 0.001 {
                    continue;
                }
                let unit = normal.normalize().abs();
                for axis in 0..3 {
                    if unit[axis] > 0.9999 {
                        let entry = planes
                            .entry((axis, (center[axis] * 100.).round() as i32))
                            .or_insert((
                                0,
                                0.,
                                Vec3::splat(f32::INFINITY),
                                Vec3::splat(f32::NEG_INFINITY),
                            ));
                        entry.0 += 1;
                        entry.1 += normal.length() / 2.;
                        for p in v {
                            entry.2 = entry.2.min(p);
                            entry.3 = entry.3.max(p);
                        }
                    }
                }
            }
        }
        for ((axis, at), (n, area, lo, hi)) in planes {
            if area >= 2. {
                println!(
                    "{label} axis={axis} at={:.2} triangles={n} area={area:.2} bounds={lo:?}..{hi:?}",
                    at as f32 / 100.
                );
            }
        }
    }
    Ok(())
}
