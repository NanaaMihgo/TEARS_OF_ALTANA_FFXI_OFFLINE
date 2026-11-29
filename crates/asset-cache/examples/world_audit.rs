//! Owned-data presentation audit; no asset bytes are persisted.
use glam::Vec3;
use std::collections::BTreeMap;
fn main() {
    let root =
        std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("set FFXI_DATA_DIR"));
    let bytes = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let reference = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let decoder = formats::mmb_encoded::Decoder::from_containers(&reference, &bytes).unwrap();
    let records = formats::rom::walk_chunks(&bytes).unwrap();
    let models = decoder.collect(&bytes, &records).unwrap();
    let world = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, m)| m).collect(),
    )
    .unwrap();
    for c in &world.models {
        let foliage = c.pieces.iter().flat_map(|p| &p.models).any(|m| {
            m.texture_name == *b"model   kusa_02c" || m.texture_name == *b"model   ju_e01c "
        });
        if foliage {
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for v in c
                .pieces
                .iter()
                .flat_map(|p| &p.models)
                .flat_map(|m| &m.vertices)
            {
                lo = lo.min(v.position[1]);
                hi = hi.max(v.position[1]);
            }
            println!(
                "foliage model={:?} local_y={lo}..{hi}",
                String::from_utf8_lossy(&c.model_name)
            );
        }
    }
    let mut stats = BTreeMap::<u16, [usize; 6]>::new();
    let mut colors = BTreeMap::<u16, BTreeMap<u32, usize>>::new();
    for collection in &world.models {
        for model in collection.pieces.iter().flat_map(|p| &p.models) {
            let s = stats.entry(model.blend).or_default();
            for v in &model.vertices {
                let length = Vec3::from(v.normal).length();
                if (length - 1.).abs() < 0.01 {
                    s[0] += 1;
                } else if length < 0.0001 {
                    s[1] += 1;
                } else {
                    s[2] += 1;
                }
                *colors
                    .entry(model.blend)
                    .or_default()
                    .entry(v.color)
                    .or_default() += 1;
            }
            for tri in model.triangles() {
                let p = tri.map(|i| Vec3::from(model.vertices[i as usize].position));
                let n = tri
                    .into_iter()
                    .map(|i| Vec3::from(model.vertices[i as usize].normal))
                    .sum::<Vec3>();
                let face = (p[1] - p[0]).cross(p[2] - p[0]);
                let dot = face.normalize_or_zero().dot(n.normalize_or_zero());
                if dot > 0.1 {
                    s[3] += 1;
                } else if dot < -0.1 {
                    s[4] += 1;
                } else {
                    s[5] += 1;
                }
            }
        }
    }
    for (blend, s) in stats {
        let mut c = colors
            .remove(&blend)
            .unwrap()
            .into_iter()
            .collect::<Vec<_>>();
        c.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        println!("blend={blend:#06x} normal_unit/zero/other={:?} dot_positive/negative/zero={:?} colors={:?}",&s[..3],&s[3..],&c[..c.len().min(10)]);
    }
    let mut placements = BTreeMap::new();
    for p in &world.placements {
        let key = (
            p.object.id,
            p.object.translation.map(f32::to_bits),
            p.object.rotation.map(f32::to_bits),
            p.object.scale.map(f32::to_bits),
        );
        *placements.entry(key).or_insert(0usize) += 1;
    }
    println!(
        "placements={} unique={} max_duplicate={}",
        world.placements.len(),
        placements.len(),
        placements.values().max().unwrap()
    );
    for c in &world.models {
        for p in &c.pieces {
            for (i, m) in p.models.iter().enumerate() {
                for o in &p.models[..i] {
                    if m.indices == o.indices
                        && m.vertices.len() == o.vertices.len()
                        && m.vertices
                            .iter()
                            .zip(&o.vertices)
                            .all(|(a, b)| a.position == b.position && a.uv == b.uv)
                    {
                        println!("overlap model={:?} texture={:?} blend={:#06x}/{:#06x} tris={} colors={:#x}/{:#x}",String::from_utf8_lossy(&c.model_name),String::from_utf8_lossy(&m.texture_name),m.blend,o.blend,m.triangles().len(),m.vertices.first().map_or(0,|v|v.color),o.vertices.first().map_or(0,|v|v.color));
                    }
                }
            }
        }
    }
}
