//! Read-only type-31 inventory. Every retained field must reconstruct the source.
//! This does not assign source timing, material, attachment or dispatch semantics.
use formats::effect::{collect_type31_geometry, RecordScopes, Type31Geometry};
use std::io::Read;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn retained(g: &Type31Geometry) -> Vec<u8> {
    let mut bytes = Vec::new();
    for w in g.header_words {
        bytes.extend_from_slice(&w.to_le_bytes());
    }
    for n in g.triangle_counts {
        bytes.extend_from_slice(&n.to_le_bytes());
    }
    for name in &g.image_names {
        bytes.extend_from_slice(name);
    }
    for v in g.groups.iter().flat_map(|g| &g.vertices) {
        for x in v.position {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
        for x in v.normal_bits {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
        bytes.extend_from_slice(&v.color.to_le_bytes());
        for x in v.uv {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
    }
    bytes.resize(bytes.len() + g.padding_bytes, 0);
    bytes
}
fn main() -> Result<(), String> {
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("owned FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let sources = std::env::args().skip(1).collect::<Vec<_>>();
    if sources.is_empty() || sources.len() > 768 {
        return Err("effect_triangles <relative owned DAT>... (at most768)".into());
    }
    let (mut total, mut groups, mut vertices, mut nonfinite) = (0, 0, 0, 0);
    println!("source_hex,record,tag_hex,scope,header0,header1,count0,count1,count2,padding,retained_fnv,group,image_hex,triangles,nonfinite_normals");
    for relative in sources {
        let path = root
            .join(&relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("source outside owned root".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("candidate exceeds 8MiB census bound".into());
        }
        let records = formats::rom::walk_chunks_raw_tags(&bytes).map_err(|e| e.to_string())?;
        let scopes = RecordScopes::parse_raw_tags(&bytes).map_err(|e| e.to_string())?;
        for (offset, tag, geometry) in
            collect_type31_geometry(&bytes, &records).map_err(|e| e.to_string())?
        {
            let record = records
                .iter()
                .find(|r| r.offset == offset)
                .ok_or("type31 record missing")?;
            let retained = retained(&geometry);
            if retained != bytes[record.payload_at()..record.offset + record.region()] {
                return Err(format!("type31 decoded/raw parity differs at {offset:#x}"));
            }
            let digest = retained.iter().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            });
            let scope = scopes.record_scope(offset).ok_or("type31 scope missing")?;
            for (i, group) in geometry.groups.iter().enumerate() {
                let bad = group
                    .vertices
                    .iter()
                    .filter(|v| {
                        v.normal_bits
                            .iter()
                            .any(|n| !f32::from_bits(*n).is_finite())
                    })
                    .count();
                let image = group
                    .image
                    .map(|i| hex(&geometry.image_names[i]))
                    .unwrap_or_default();
                println!(
                    "{},{offset},{},{},{},{},{},{},{},{},{digest:016x},{i},{image},{},{bad}",
                    hex(relative.as_bytes()),
                    hex(&tag),
                    scopes.scopes[scope].offset,
                    geometry.header_words[0],
                    geometry.header_words[1],
                    geometry.triangle_counts[0],
                    geometry.triangle_counts[1],
                    geometry.triangle_counts[2],
                    geometry.padding_bytes,
                    group.vertices.len() / 3
                );
                groups += 1;
                nonfinite += bad;
            }
            total += 1;
            vertices += geometry.vertex_count();
        }
    }
    eprintln!("PASS type31 records={total} groups={groups} vertices={vertices} triangles={} nonfinite_source_normals={nonfinite}; complete retained-byte parity; no runtime interpretation",vertices/3);
    Ok(())
}
