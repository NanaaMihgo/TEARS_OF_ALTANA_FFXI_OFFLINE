//! Owned-terrain winding audit and explicit, exclusive derived cache correction.
//! The determinant selects handedness; no walkable material policy is inferred.
use glam::{DMat3, DVec3, Vec2, Vec3, Vec3Swizzles};
use std::{collections::HashMap, path::PathBuf};
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

fn height(p: [Vec3; 3], q: Vec2) -> Option<f32> {
    let [a, b, c] = p.map(|p| p.xz());
    let det = (b - a).perp_dot(c - a);
    if det.abs() < 1e-8 {
        return None;
    }
    let u = (q - a).perp_dot(c - a) / det;
    let v = (b - a).perp_dot(q - a) / det;
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001)
        .then_some(p[0].y + u * (p[1].y - p[0].y) + v * (p[2].y - p[0].y))
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 && !(args.len() == 6 && args[3] == "--correct-bundle") {
        return Err("terrain_winding <relative zone DAT> <x> <z> [--correct-bundle <existing bundle> <new output>]".into());
    }
    let q = Vec2::new(
        args[1].parse::<f32>().map_err(|e| e.to_string())?,
        args[2].parse::<f32>().map_err(|e| e.to_string())?,
    );
    if !q.is_finite() || q.abs().max_element() > 1_000_000. {
        return Err("Probe must be finite and bounded".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let path = root
        .join(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(&root) {
        return Err("DAT must be inside the owned root".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let point = |[x, y, z]: [f32; 3]| Vec3::new(x, -y, z);
    for record in formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())? {
        let payload = &bytes[record.payload_at()..record.offset + record.region()];
        if !formats::mzb::looks_like_mzb(payload) {
            continue;
        }
        let source = formats::mzb::parse_terrain_source(payload).map_err(|e| e.to_string())?;
        let terrain = source.to_terrain().map_err(|e| e.to_string())?;
        let geometry: HashMap<_, _> = source.geometry.iter().map(|g| (g.offset, g)).collect();
        let matrices: HashMap<_, _> = source
            .matrices
            .iter()
            .enumerate()
            .map(|(i, m)| (m.offset, (i, m)))
            .collect();
        let refs: Vec<_> = source
            .rows
            .iter()
            .flat_map(|r| std::iter::once(r.primary).chain(r.extra.iter().copied()))
            .filter(|r| {
                let g = geometry[&r.geometry];
                !g.position_words.is_empty()
                    && !g.normal_words.is_empty()
                    && !g.triangle_words.is_empty()
            })
            .collect();
        if refs.len() != terrain.blocks.len() {
            return Err("Reference/block alignment differs".into());
        }
        // Each row is [triangles, agreeing normals, opposed normals, other].
        let mut counts = [[0usize; 4]; 2];
        let mut mirrored_blocks = 0usize;
        for (block_index, (block, r)) in terrain.blocks.iter().zip(refs).enumerate() {
            let (matrix_index, m) = matrices[&r.matrix];
            let col = |at| {
                DVec3::new(
                    f64::from(f32::from_bits(m.words[at])),
                    f64::from(f32::from_bits(m.words[at + 1])),
                    f64::from(f32::from_bits(m.words[at + 2])),
                )
            };
            let determinant = DMat3::from_cols(col(0), col(4), col(8)).determinant();
            let mirrored = determinant < 0.;
            if m.mirrored() != mirrored || block.mirrored != mirrored {
                return Err("Retained handedness differs from independent determinant".into());
            }
            mirrored_blocks += usize::from(mirrored);
            for (triangle_index, (tri, &ni)) in block
                .triangles
                .iter()
                .zip(&block.triangle_normals)
                .enumerate()
            {
                let p = tri.map(|i| point(block.vertices[usize::from(i)]));
                let face = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                let normal = point(block.normals[usize::from(ni)]).normalize_or_zero();
                let dot = face.dot(normal);
                let row = &mut counts[usize::from(mirrored)];
                row[0] += 1;
                row[if dot > 0.95 {
                    1
                } else if dot < -0.95 {
                    2
                } else {
                    3
                }] += 1;
                if let Some(y) = height(p, q) {
                    println!("HIT block={block_index} triangle={triangle_index} matrix={matrix_index} determinant={determinant:.9} y={y:.6} face_y={:.6} source_normal_y={:.6} dot={dot:.6} mirror_corrected_face_y={:.6} vertices={p:?}",face.y,normal.y,if mirrored {-face.y} else {face.y});
                }
            }
        }
        println!("CENSUS {} record={:#x} blocks={} mirrored_blocks={mirrored_blocks} ordinary={:?} mirrored={:?}; counts=triangles/agrees/opposes/other; no geometry/cache/playable changes",args[0],record.offset,terrain.blocks.len(),counts[0],counts[1]);
    }
    if args.len() == 6 {
        let expected_zone = hash(&bytes) ^ hash(b"FFXI engine world: upward Y reflection v1");
        let mut bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&args[4]))?;
        if bundle.zone != expected_zone {
            return Err("Bundle identity differs from owned DAT/coordinate policy".into());
        }
        let mesh = asset_cache::zone::terrain_mesh(&bytes).map_err(|e| e.to_string())?;
        if mesh.vertices != bundle.terrain.vertices
            || mesh.indices.len() != bundle.terrain.indices.len()
        {
            return Err(
                "Terrain correction must preserve every existing vertex and triangle count".into(),
            );
        }
        let mut swapped = 0usize;
        for (old, new) in bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(mesh.indices.as_chunks::<3>().0.iter())
        {
            if old == new {
                continue;
            }
            if *new != [old[0], old[2], old[1]] {
                return Err("Correction changes more than triangle handedness".into());
            }
            swapped += 1;
        }
        bundle.terrain = mesh;
        bundle.write(std::path::Path::new(&args[5]))?;
        println!("CONVERT zone={expected_zone:016x} swapped_triangles={swapped}; exact vertices/counts retained, only terrain winding corrected; exclusive output {}", args[5]);
    }
    Ok(())
}
