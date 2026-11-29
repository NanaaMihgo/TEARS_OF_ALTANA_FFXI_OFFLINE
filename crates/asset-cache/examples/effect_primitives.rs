//! Read-only owned type-33 inventory with raw-byte/decoded-field parity.
//! Geometry is not an assignment of billboard/material/activation semantics.
use formats::effect::{collect_type33_geometry, Type33Geometry};

fn retained_bytes(geometry: &Type33Geometry) -> Vec<u8> {
    let mut bytes = Vec::new();
    for word in geometry.header_words {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(&geometry.image_name);
    for group in &geometry.groups {
        bytes.extend_from_slice(&group.header.to_le_bytes());
        if let Some(words) = group.extra_words {
            for word in words {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
        }
        for vertex in &group.vertices {
            for position in vertex.position {
                bytes.extend_from_slice(&position.to_le_bytes());
            }
            bytes.extend_from_slice(&vertex.color.to_le_bytes());
            for uv in vertex.uv {
                bytes.extend_from_slice(&uv.to_le_bytes());
            }
        }
    }
    bytes
}

fn main() -> Result<(), String> {
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("owned FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let sources = std::env::args().skip(1).collect::<Vec<_>>();
    if sources.is_empty() {
        return Err("effect_primitives <relative owned DAT>...".into());
    }
    for relative in sources {
        let path = root
            .join(&relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("source must be inside owned root".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
        let geometry = collect_type33_geometry(&bytes, &records).map_err(|e| e.to_string())?;
        let (mut groups, mut vertices) = (0, 0);
        for (offset, tag, model) in &geometry {
            let original = records
                .iter()
                .find(|r| r.offset == *offset)
                .ok_or("type33 record missing")?;
            let retained = retained_bytes(model);
            let raw = &bytes
                [original.payload_at()..original.offset + original.region() - model.padding_bytes];
            if raw != retained {
                return Err(format!(
                    "type33 decoded/raw field parity differs at {offset:#x}"
                ));
            }
            let digest = retained.iter().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            });
            let mut bounds = engine::mesh::Bounds::empty();
            let mut uv_min = [f32::INFINITY; 2];
            let mut uv_max = [f32::NEG_INFINITY; 2];
            for vertex in model.groups.iter().flat_map(|g| &g.vertices) {
                bounds.extend(vertex.position);
                for i in 0..2 {
                    uv_min[i] = uv_min[i].min(vertex.uv[i]);
                    uv_max[i] = uv_max[i].max(vertex.uv[i]);
                }
            }
            println!("OWN source={relative} record={offset:#x} tag={:?} header={:08x?} image={:?} groups={} vertices={} triangles={} padding={} retained_fnv={digest:016x} bounds={bounds:?} raw_uv={uv_min:?}..{uv_max:?}; exact raw-byte parity",String::from_utf8_lossy(tag),model.header_words,String::from_utf8_lossy(&model.image_name),model.groups.len(),model.vertex_count(),model.triangle_count(),model.padding_bytes);
            groups += model.groups.len();
            vertices += model.vertex_count();
        }
        println!("SUMMARY source={relative} records={} groups={groups} vertices={vertices} triangles={}; no runtime/material/activation interpretation",geometry.len(),vertices/3);
    }
    Ok(())
}
