//! Read-only terrain digest/source inventory for private owned-format checks.
use formats::mzb::{MzbTerrain, MzbTerrainGeometry, MzbTerrainSource};
use std::path::PathBuf;

fn digest(terrain: &MzbTerrain) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    let mut bytes = |b: &[u8]| {
        for v in b {
            hash = (hash ^ u64::from(*v)).wrapping_mul(0x100000001b3);
        }
    };
    bytes(&(terrain.blocks.len() as u64).to_le_bytes());
    for block in &terrain.blocks {
        for n in [
            block.vertices.len(),
            block.normals.len(),
            block.triangles.len(),
        ] {
            bytes(&(n as u64).to_le_bytes());
        }
        for v in block.vertices.iter().chain(&block.normals).flatten() {
            bytes(&v.to_bits().to_le_bytes());
        }
        for (t, n) in block.triangles.iter().zip(&block.triangle_normals) {
            for i in t {
                bytes(&i.to_le_bytes());
            }
            bytes(&n.to_le_bytes());
        }
    }
    hash
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

fn geometry_bytes(g: &MzbTerrainGeometry) -> Vec<u8> {
    let mut b = Vec::new();
    for word in g.header_words {
        b.extend_from_slice(&word.to_le_bytes());
    }
    for word in g.position_words.iter().chain(&g.normal_words).flatten() {
        b.extend_from_slice(&word.to_le_bytes());
    }
    for word in g.triangle_words.iter().flatten() {
        b.extend_from_slice(&word.to_le_bytes());
    }
    b
}

fn source_bytes(source: &MzbTerrainSource) -> Vec<u8> {
    let mut b = Vec::new();
    for word in source.header_words {
        b.extend_from_slice(&word.to_le_bytes());
    }
    for g in &source.geometry {
        b.extend_from_slice(&geometry_bytes(g));
    }
    for m in &source.matrices {
        for word in &m.words {
            b.extend_from_slice(&word.to_le_bytes());
        }
    }
    for row in &source.rows {
        for word in [
            row.packed,
            row.primary.matrix,
            row.primary.geometry,
            row.extra_head,
        ] {
            b.extend_from_slice(&word.to_le_bytes());
        }
        for (i, r) in row.extra.iter().enumerate() {
            if i != 0 {
                b.extend_from_slice(&r.matrix.to_le_bytes());
            }
            b.extend_from_slice(&r.geometry.to_le_bytes());
        }
        if !row.extra.is_empty() {
            b.extend_from_slice(&0u32.to_le_bytes());
        }
    }
    b.extend_from_slice(&source.trailing_bytes);
    b
}

fn inventory(label: &str, record: usize, source: &MzbTerrainSource) {
    let mut refs = std::collections::BTreeMap::<u32, usize>::new();
    for r in source
        .rows
        .iter()
        .flat_map(|r| std::iter::once(r.primary).chain(r.extra.iter().copied()))
    {
        *refs.entry(r.geometry).or_default() += 1;
    }
    let unused = source
        .geometry
        .iter()
        .filter(|g| !refs.contains_key(&g.offset))
        .count();
    let numbers = source.geometry.iter().fold([0usize; 5], |mut n, g| {
        n[0] += g.position_words.len();
        n[1] += g.normal_words.len();
        n[2] += g.triangle_words.len();
        n[3] += g
            .position_words
            .iter()
            .flatten()
            .filter(|w| !f32::from_bits(**w).is_finite())
            .count();
        n[4] += g
            .normal_words
            .iter()
            .flatten()
            .filter(|w| !f32::from_bits(**w).is_finite())
            .count();
        n
    });
    println!(
        "SOURCE,{label},{record},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",
        source.header_offset,
        source.geometry.len(),
        source.matrices.len(),
        source.matrix_stride,
        source.rows.len(),
        refs.values().sum::<usize>(),
        unused,
        numbers[0],
        numbers[1],
        numbers[2],
        numbers[3],
        numbers[4],
        source.trailing_bytes.len(),
        fnv(&source_bytes(source))
    );
    for g in source
        .geometry
        .iter()
        .filter(|g| !refs.contains_key(&g.offset))
    {
        let nonfinite = g
            .position_words
            .iter()
            .flatten()
            .filter(|w| !f32::from_bits(**w).is_finite())
            .count();
        println!(
            "UNREFERENCED,{label},{record},{},{},{},{},{:08x},{nonfinite},{:016x}",
            g.offset,
            g.position_words.len(),
            g.normal_words.len(),
            g.triangle_words.len(),
            g.header_words[3],
            fnv(&geometry_bytes(g))
        );
    }
}

fn model_candidates(
    label: &str,
    record: usize,
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    source: &MzbTerrainSource,
    decoder: &formats::mmb_encoded::Decoder,
) -> Result<(), String> {
    let models = decoder.collect(bytes, records).map_err(|e| e.to_string())?;
    let positions = models
        .iter()
        .map(|(_, _, m)| {
            m.pieces
                .iter()
                .flat_map(|p| &p.models)
                .flat_map(|m| &m.vertices)
                .map(|v| v.position.map(f32::to_bits))
                .collect::<std::collections::HashSet<_>>()
        })
        .collect::<Vec<_>>();
    let mut object_ids = std::collections::BTreeMap::<[u8; 16], usize>::new();
    for (_, _, mzb) in
        formats::mzb::collect_from_container(bytes, records).map_err(|e| e.to_string())?
    {
        for object in mzb.objects {
            *object_ids.entry(object.id).or_default() += 1;
        }
    }
    let referenced = source
        .rows
        .iter()
        .flat_map(|r| std::iter::once(r.primary).chain(r.extra.iter().copied()))
        .map(|r| r.geometry)
        .collect::<std::collections::BTreeSet<_>>();
    let mut unused = 0;
    let mut matched = 0;
    let mut named = 0;
    for g in source
        .geometry
        .iter()
        .filter(|g| !referenced.contains(&g.offset))
    {
        unused += 1;
        let candidates = positions
            .iter()
            .enumerate()
            .filter(|(_, set)| {
                !g.position_words.is_empty() && g.position_words.iter().all(|p| set.contains(p))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        matched += usize::from(!candidates.is_empty());
        if candidates.is_empty() {
            println!("UNMATCHED,{label},{record},{}", g.offset);
        }
        for i in candidates {
            let (offset, _, model) = &models[i];
            let count = object_ids.get(&model.model_name).copied().unwrap_or(0);
            named += usize::from(count != 0);
            let name = model
                .model_name
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            println!(
                "CANDIDATE,{label},{record},{},{offset},{name},{count}",
                g.offset
            );
        }
    }
    println!("MATCH_SUMMARY,{label},{record},{unused},{matched},{named}; bitwise local vertex subset only, no attachment or model selector");
    Ok(())
}

fn load(root: &std::path::Path, label: &str) -> Result<Vec<u8>, String> {
    let p = root.join(label).canonicalize().map_err(|e| e.to_string())?;
    if !p.starts_with(root) {
        return Err("source must be inside owned root".into());
    }
    if std::fs::metadata(&p).map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
        return Err("32 MiB input bound exceeded".into());
    }
    std::fs::read(p).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let root =
        PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("owned FFXI_DATA_DIR required")?)
            .canonicalize()
            .map_err(|e| e.to_string())?;
    let mut sources = std::env::args().skip(1).collect::<Vec<_>>();
    let decoder = if sources.first().is_some_and(|s| s == "--models") {
        if sources.len() < 4 {
            return Err("terrain_source --models <literal calibration DAT> <encoded calibration DAT> <relative owned DAT>...".into());
        }
        let d = formats::mmb_encoded::Decoder::from_containers(
            &load(&root, &sources[1])?,
            &load(&root, &sources[2])?,
        )
        .map_err(|e| e.to_string())?;
        sources.drain(..3);
        Some(d)
    } else {
        None
    };
    let source_mode = if sources.first().is_some_and(|s| s == "--source") {
        sources.remove(0);
        true
    } else {
        false
    };
    if sources.is_empty() || sources.len() > 128 {
        return Err("terrain_source [--source] <1..128 relative owned DATs>".into());
    }
    for source in sources {
        if source.contains([',', '\n', '\r']) {
            return Err("source label contains CSV delimiters".into());
        }
        let b = load(&root, &source)?;
        let records = formats::rom::walk_chunks(&b).map_err(|e| e.to_string())?;
        for r in records.iter().filter(|r| r.declared & 127 == 28) {
            if source_mode || decoder.is_some() {
                let archive =
                    formats::mzb::parse_terrain_source(&b[r.payload_at()..r.offset + r.region()])
                        .map_err(|e| e.to_string())?;
                inventory(&source, r.offset, &archive);
                if let Some(decoder) = &decoder {
                    model_candidates(&source, r.offset, &b, &records, &archive, decoder)?;
                }
                continue;
            }
            let terrain = formats::mzb::parse_terrain(&b[r.payload_at()..r.offset + r.region()])
                .map_err(|e| e.to_string())?;
            println!(
                "TERRAIN,{source},{},{},{},{},{:016x}",
                r.offset,
                terrain.blocks.len(),
                terrain.vertex_count(),
                terrain.triangle_count(),
                digest(&terrain)
            );
        }
    }
    Ok(())
}
