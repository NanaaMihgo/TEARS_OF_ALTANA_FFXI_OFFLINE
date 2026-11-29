//! Private, read-only owned-data probe (re739): what the zone file holds
//! over one engine-frame point, and what the decode/bake leaves out.
//!
//! `zone_pieces <zone ordinal> [<x> <z> [<y>]]`
//!
//! Prints the zone file's record inventory (type code, count, MMB/MZB
//! signatures, version-5 records the inventory skips), every decoded model
//! and whether a placement draws it, and, for a point, every placed or
//! unplaced model whose transformed triangles cover it (height, facing,
//! texture, blend, primitive). Nothing is written.
use formats::{landscape, mmb, rom};
use std::collections::{BTreeMap, BTreeSet};

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .unwrap();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let zone: u32 = args[0].parse().unwrap();
    let point: Option<(f32, f32, Option<f32>)> = (args.len() >= 3).then(|| {
        (
            args[1].parse().unwrap(),
            args[2].parse().unwrap(),
            args.get(3).map(|y| y.parse().unwrap()),
        )
    });
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let slot = if zone >= 1000 {
        zone - 1000
    } else {
        100 + zone
    };
    let r = tables.resolve(slot as usize).unwrap();
    let path = formats::ftable::FileTables::path_for(&root, &r);
    println!("zone {zone}: slot {slot} {}", path.display());
    let bytes = std::fs::read(&path).unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let records = rom::walk_chunks(&bytes).unwrap();
    let mut kinds: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
    let mut skipped = Vec::new();
    for rec in &records {
        let e = kinds.entry(rec.declared & 0x7f).or_default();
        e.0 += 1;
        e.1 += rec.region();
        let p = &bytes[rec.payload_at()..rec.offset + rec.region()];
        if rec.declared & 0x7f == 0x2e && !p.starts_with(b"MMB") && (p.len() < 8 || p[3] != 5) {
            skipped.push((
                rec.offset,
                String::from_utf8_lossy(&rec.tag).into_owned(),
                p.get(..8).map(|b| b.to_vec()),
            ));
        }
    }
    println!("record kinds (type: count, bytes): {kinds:?}");
    println!(
        "type-0x2e records not MMB and not version 5: {}",
        skipped.len()
    );
    for s in skipped.iter().take(20) {
        println!("  {s:?}");
    }
    let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &calibration).unwrap();
    let models = if mmb::encoded_records(&bytes, &records).unwrap().is_empty() {
        mmb::collect_from_container(&bytes, &records).unwrap()
    } else {
        decoder.collect(&bytes, &records).unwrap()
    };
    let (world, _) = landscape::assemble_with_models_and_sources(
        &bytes,
        &records,
        models.iter().map(|(_, _, m)| m.clone()).collect(),
    )
    .unwrap();
    let placed: BTreeSet<usize> = world.placements.iter().map(|p| p.model).collect();
    let mut strips = 0;
    let mut lists = 0;
    let mut subtypes = BTreeMap::<(u8, u8), usize>::new();
    for m in &world.models {
        *subtypes.entry((m.subtype, m.vertex_format)).or_default() += 1;
        for p in &m.pieces {
            for mm in &p.models {
                match mm.primitive {
                    mmb::MmbPrimitive::TriangleStrip => strips += 1,
                    mmb::MmbPrimitive::TriangleList => lists += 1,
                }
            }
        }
    }
    println!(
        "models {} (placed {}), placements {}, unmatched {}, sub-models strip {strips} list {lists}, (subtype, format) {subtypes:?}",
        world.models.len(),
        placed.len(),
        world.placements.len(),
        world.unmatched
    );
    // Models whose ids are duplicated: the later one wins in the join.
    let mut names = BTreeMap::<[u8; 16], usize>::new();
    for m in &world.models {
        *names.entry(m.model_name).or_default() += 1;
    }
    let dup: Vec<_> = names.iter().filter(|(_, c)| **c > 1).collect();
    println!("duplicate model ids: {}", dup.len());
    for (n, c) in dup.iter().take(10) {
        println!("  {:?} x{c}", String::from_utf8_lossy(&n[..]));
    }
    let unplaced: Vec<_> = (0..world.models.len())
        .filter(|i| !placed.contains(i))
        .collect();
    println!("unplaced models: {}", unplaced.len());
    // LOD siblings: an unplaced `<stem>_h` whose `<stem>_l` is placed.
    let name = |i: usize| {
        String::from_utf8_lossy(&world.models[i].model_name)
            .trim_end()
            .to_owned()
    };
    let placed_names: BTreeSet<String> = placed.iter().map(|&i| name(i)).collect();
    let siblings: Vec<String> = unplaced
        .iter()
        .map(|&i| name(i))
        .filter(|n| {
            n.strip_suffix("_h")
                .is_some_and(|s| placed_names.contains(&format!("{s}_l")))
        })
        .collect();
    println!(
        "unplaced _h models whose _l sibling is placed: {} {:?}",
        siblings.len(),
        siblings.iter().take(12).collect::<Vec<_>>()
    );
    let shown = if std::env::var_os("FFXI_PIECES_ALL").is_some() {
        usize::MAX
    } else {
        40
    };
    for &i in unplaced.iter().take(shown) {
        let m = &world.models[i];
        let tris: usize = m
            .pieces
            .iter()
            .flat_map(|p| &p.models)
            .map(|x| x.triangles().len())
            .sum();
        println!(
            "  {:?} pieces {} tris {tris} bounds {:?}",
            String::from_utf8_lossy(&m.model_name),
            m.pieces.len(),
            m.bounds
        );
    }
    // re742: placements whose id contains `FFXI_PIECES_GREP`.
    if let Some(pattern) = std::env::var_os("FFXI_PIECES_GREP") {
        let pattern = pattern.to_string_lossy().into_owned();
        for (k, pl) in world.placements.iter().enumerate() {
            let id = String::from_utf8_lossy(&pl.object.id).into_owned();
            if id.contains(&pattern) {
                let m = &world.models[pl.model];
                let shape: Vec<String> = m
                    .pieces
                    .iter()
                    .flat_map(|p| &p.models)
                    .map(|x| {
                        format!(
                            "{:?} {:?} v{} t{} blend {:#06x}",
                            String::from_utf8_lossy(&x.texture_name),
                            x.primitive,
                            x.vertices.len(),
                            x.triangles().len(),
                            x.blend
                        ) + &if std::env::var_os("FFXI_PIECES_VERTS").is_some() {
                            format!(
                                " verts {:?} tris {:?}",
                                x.vertices.iter().map(|v| v.position).collect::<Vec<_>>(),
                                x.triangles()
                            )
                        } else {
                            String::new()
                        }
                    })
                    .collect();
                println!(
                    "  grep placement {k} {id:?} -> model {:?} {shape:?} at {:?} rot {:?} sc {:?} extra {:?} refs {:x?} bounds {:?}",
                    String::from_utf8_lossy(&m.model_name),
                    pl.object.translation,
                    pl.object.rotation,
                    pl.object.scale,
                    pl.object.extra,
                    pl.object.refs,
                    m.bounds
                );
            }
        }
    }
    let Some((x, z, y)) = point else { return };
    // Engine frame: y up (source y down).
    println!(
        "over engine ({x}, {z}){}:",
        y.map_or(String::new(), |y| format!(" near y {y}"))
    );
    let bary = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| -> Option<f32> {
        let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
        if d.abs() < 1e-9 {
            return None;
        }
        let l0 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
        let l1 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
        let l2 = 1. - l0 - l1;
        (l0 >= 0. && l1 >= 0. && l2 >= 0.).then(|| l0 * a[1] + l1 * b[1] + l2 * c[1])
    };
    let report = |label: String,
                  m: &mmb::MmbGeometry,
                  tf: &dyn Fn([f32; 3]) -> [f32; 3],
                  mirrored: bool| {
        for (pi, p) in m.pieces.iter().enumerate() {
            for (mi, mm) in p.models.iter().enumerate() {
                for mut t in mm.triangles() {
                    if mirrored {
                        t.swap(1, 2);
                    }
                    let q = t.map(|i| {
                        let [a, b, c] = tf(mm.vertices[i as usize].position);
                        [a, -b, c]
                    });
                    if let Some(h) = bary(q[0], q[1], q[2]) {
                        if y.is_some_and(|y| (h - y).abs() > 5.) {
                            continue;
                        }
                        let u = [q[1][0] - q[0][0], q[1][1] - q[0][1], q[1][2] - q[0][2]];
                        let v = [q[2][0] - q[0][0], q[2][1] - q[0][1], q[2][2] - q[0][2]];
                        let ny = u[2] * v[0] - u[0] * v[2];
                        println!(
                            "  {label} piece {pi} model {mi} tex {:?} blend {:#06x} {:?} raw_idx {:#x} h {h:.2} {}",
                            String::from_utf8_lossy(&mm.texture_name),
                            mm.blend,
                            mm.primitive,
                            mm.raw_index_count,
                            if ny > 0. { "up" } else { "DOWN" }
                        );
                    }
                }
            }
        }
    };
    for (k, pl) in world.placements.iter().enumerate() {
        let m = &world.models[pl.model];
        let mirrored = pl.object.scale.into_iter().product::<f32>() < 0.;
        report(
            format!(
                "placement {k} {:?} sc {:?} rot {:?}",
                String::from_utf8_lossy(&m.model_name),
                pl.object.scale,
                pl.object.rotation
            ),
            m,
            &|p| pl.object.transform_point(p),
            mirrored,
        );
    }
    for &i in &unplaced {
        let m = &world.models[i];
        report(
            format!("UNPLACED {:?}", String::from_utf8_lossy(&m.model_name)),
            m,
            &|p| p,
            false,
        );
    }
}
