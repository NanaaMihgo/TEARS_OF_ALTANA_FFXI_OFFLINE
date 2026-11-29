//! Private, read-only probe (re744): what a zone file's collision tables
//! and region records hold over a square.
//!
//! `terrain_census <zone> <x0> <z0> <x1> <z1>` (FFXI_DATA_DIR; engine
//! frame, Y up). Prints, for every referenced geometry with a vertex inside
//! the square: its row's packed word, the face flag bits (the high two bits
//! of each of the four face words), and how many faces are steep; then
//! every unreferenced geometry (local bounds only, no placement); then every
//! region record of any kind whose box centre lies in the square.
use std::collections::BTreeMap;
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let zone: usize = a[0].parse().map_err(|_| "zone")?;
    let f = |i: usize| a[i].parse::<f32>().map_err(|_| "number");
    let (x0, z0, x1, z1) = (f(1)?, f(2)?, f(3)?, f(4)?);
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR")?);
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let slot = tables.resolve(100 + zone).ok_or("zone file")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &slot))
        .map_err(|e| e.to_string())?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    for r in records.iter().filter(|r| r.declared & 127 == 28) {
        let payload = &bytes[r.payload_at()..r.offset + r.region()];
        let Ok(source) = formats::mzb::parse_terrain_source(payload) else {
            continue;
        };
        println!(
            "terrain: {} geometries, {} rows, stride {}",
            source.geometry.len(),
            source.rows.len(),
            source.matrix_stride
        );
        let mut referenced = std::collections::BTreeSet::new();
        let mut summary: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for (ri, row) in source.rows.iter().enumerate() {
            for (k, r) in std::iter::once(row.primary)
                .chain(row.extra.iter().copied())
                .enumerate()
            {
                referenced.insert(r.geometry);
                let g = source
                    .geometry
                    .iter()
                    .find(|g| g.offset == r.geometry)
                    .unwrap();
                let m = source
                    .matrices
                    .iter()
                    .find(|m| m.offset == r.matrix)
                    .unwrap();
                let w = |i: usize| f32::from_bits(m.words[i]);
                let point = |p: [u32; 3]| {
                    let p = p.map(f32::from_bits);
                    [
                        w(0) * p[0] + w(4) * p[1] + w(8) * p[2] + w(12),
                        -(w(1) * p[0] + w(5) * p[1] + w(9) * p[2] + w(13)),
                        w(2) * p[0] + w(6) * p[1] + w(10) * p[2] + w(14),
                    ]
                };
                let verts: Vec<[f32; 3]> = g.position_words.iter().map(|p| point(*p)).collect();
                if !verts
                    .iter()
                    .any(|v| v[0] >= x0 && v[0] <= x1 && v[2] >= z0 && v[2] <= z1)
                {
                    continue;
                }
                let mut flags: BTreeMap<String, usize> = BTreeMap::new();
                let mut steep = 0;
                for t in &g.triangle_words {
                    let key = format!(
                        "{:x}{:x}{:x}{:x}",
                        t[0] >> 14,
                        t[1] >> 14,
                        t[2] >> 14,
                        t[3] >> 14
                    );
                    *flags.entry(key).or_default() += 1;
                    let p = [0, 1, 2].map(|i| glam::Vec3::from(verts[(t[i] & 0x3fff) as usize]));
                    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                    if n.y.abs() < 0.65 {
                        steep += 1;
                    }
                }
                let (lo, hi) = verts.iter().fold(
                    ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
                    |(lo, hi), v| {
                        (
                            std::array::from_fn(|i| lo[i].min(v[i])),
                            std::array::from_fn(|i| hi[i].max(v[i])),
                        )
                    },
                );
                let line = format!(
                    "  row {ri} ref {k} packed {:#010x} geom {:#x} count {:#x} faces {} steep {steep} flags {:?} bounds ({:.1},{:.1},{:.1})..({:.1},{:.1},{:.1})",
                    row.packed,
                    g.offset,
                    g.header_words[3],
                    g.triangle_words.len(),
                    flags,
                    lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
                );
                let e = summary.entry(format!("{:#x}", g.offset)).or_default();
                e.0 += 1;
                if e.0 <= 2 || std::env::var_os("CENSUS_ALL").is_some() {
                    println!("{line}");
                }
                e.1 += steep;
            }
        }
        println!("geometries in square: {}", summary.len());
        for g in &source.geometry {
            if referenced.contains(&g.offset) {
                continue;
            }
            let (lo, hi) = g.position_words.iter().fold(
                ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
                |(lo, hi), v| {
                    let v = v.map(f32::from_bits);
                    (
                        std::array::from_fn(|i| lo[i].min(v[i])),
                        std::array::from_fn(|i| hi[i].max(v[i])),
                    )
                },
            );
            println!(
                "  unreferenced geom {:#x} count {:#x} faces {} local ({:.1},{:.1},{:.1})..({:.1},{:.1},{:.1})",
                g.offset,
                g.header_words[3],
                g.triangle_words.len(),
                lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
            );
        }
        println!(
            "trailing bytes {} header {:x?}",
            source.trailing_bytes.len(),
            source.header_words
        );
        // The trailing words read as a cell table of row offsets.
        let t = &source.trailing_bytes;
        let words: Vec<u32> = t
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        let row_at: std::collections::BTreeMap<u32, usize> = source
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.offset, i))
            .collect();
        let nonzero = words.iter().filter(|w| **w != 0).count();
        let hits: Vec<(usize, usize)> = words
            .iter()
            .enumerate()
            .filter_map(|(k, w)| row_at.get(w).map(|r| (k, *r)))
            .collect();
        println!(
            "cell words {} nonzero {} pointing at rows {} first words {:x?}",
            words.len(),
            nonzero,
            hits.len(),
            &words[..8.min(words.len())]
        );
        let pointed: std::collections::BTreeSet<usize> = hits.iter().map(|h| h.1).collect();
        println!("rows pointed at {} of {}", pointed.len(), source.rows.len());
        for (k, r) in hits.iter().take(12) {
            let p = source.rows[*r].packed;
            println!(
                "  cell word {k} -> row {r} packed {p:#010x} a {} b {}",
                (p >> 23) & 0x1ff,
                (p >> 14) & 0x1ff
            );
        }
        for (i, row) in source.rows.iter().enumerate() {
            if !pointed.contains(&i) && std::env::var_os("CENSUS_UNPOINTED").is_some() {
                println!("  unpointed row {i} packed {:#010x}", row.packed);
            }
        }
    }
    for chunk in records.iter().filter(|c| c.declared & 0x7f == 0x36) {
        let p = &bytes[chunk.payload_at()..chunk.offset + chunk.region()];
        let count = u32::from_le_bytes(p[0x30..0x34].try_into().unwrap()) as usize;
        println!("region chunk: {count} records");
        for i in 0..count {
            let r = &p[64 + i * 64..64 + (i + 1) * 64];
            let fl = |o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
            let u = |o: usize| u32::from_le_bytes(r[o..o + 4].try_into().unwrap());
            let (x, y, z) = (fl(0), -fl(4), fl(8));
            if x < x0 || x > x1 || z < z0 || z > z1 {
                continue;
            }
            println!(
                "  {:?} at ({x:.1},{y:.1},{z:.1}) angles ({:.2},{:.2},{:.2}) scale ({:.1},{:.1},{:.1}) w28 {:#x} target {:#x} flags {:#x} h {:#x}",
                String::from_utf8_lossy(&r[0x24..0x28]),
                fl(0xc),
                fl(0x10),
                fl(0x14),
                fl(0x18),
                fl(0x1c),
                fl(0x20),
                u(0x28),
                u(0x2c),
                u(0x30),
                u(0x34)
            );
        }
    }
    Ok(())
}
