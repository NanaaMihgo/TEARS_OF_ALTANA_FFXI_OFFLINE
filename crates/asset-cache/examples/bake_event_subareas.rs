//! Bake the sub-area models a zone's sub-area slot shows (event op 0x75
//! sub 0 and the per-frame player follow; SPEC-event-host-state §6) from
//! the owned install.
//!
//! `bake_event_subareas <NEW out> <zone>:<area>[,<area>...]...` converts
//! each named area's file (area + 100) into its textured visual model with
//! its `ev10` environment, records each zone's stand-in placements for
//! those areas (the zone placements the client stops drawing while that
//! sub-area is loaded), and records each zone's sub-area boxes (its region
//! chunk's `M` records). `<zone>:*` names every area the zone's boxes
//! name; `<zone>:*,<area>...` adds more. The zone is the scene the area is
//! drawn with (its own zone, or the area an op 0x34 switched to).
use asset_cache::event_subareas::{bake_lookup, bake_model, bake_stand_ins, encode_with};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn hex(b: &[u8]) -> String {
    b.iter().take(6).map(|x| format!("{x:02x}")).collect()
}

fn main() {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .expect("FFXI_DATA_DIR exists");
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let read = |slot: u32| -> Option<Vec<u8>> {
        let r = tables.resolve(slot as usize)?;
        Some(std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap())
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(args.first().expect("NEW output path"));
    assert!(!out.exists(), "never overwrite an earlier bake");
    let mut zones = BTreeMap::<u16, BTreeSet<u16>>::new();
    let mut lookups = Vec::new();
    for a in &args[1..] {
        let (zone, areas) = a.split_once(':').expect("<zone>:<area>[,<area>...]");
        let zone: u16 = zone.parse().unwrap();
        let set = zones.entry(zone).or_default();
        for area in areas.split(',') {
            if area == "*" {
                continue;
            }
            set.insert(area.parse().unwrap());
        }
        if lookups
            .iter()
            .any(|l: &asset_cache::event_subareas::ZoneLookup| l.zone == zone)
        {
            continue;
        }
        let file = 100 + u32::from(zone);
        let bytes = read(file).expect("zone file");
        match bake_lookup(zone, &bytes).unwrap() {
            Some(l) => {
                let named: BTreeSet<u16> = l.boxes.iter().map(|b| b.area).collect();
                println!(
                    "zone {zone} (file {file}) lookup: {} sub-area boxes naming {:?}",
                    l.boxes.len(),
                    named
                );
                if areas.split(',').any(|a| a == "*") {
                    // Area 0 empties the slot; it has no model.
                    set.extend(named.into_iter().filter(|a| *a != 0));
                }
                lookups.push(l);
            }
            None => println!("zone {zone} (file {file}) lookup: no sub-area boxes"),
        }
    }
    lookups.sort_by_key(|l| l.zone);
    let areas: BTreeSet<u16> = zones.values().flatten().copied().collect();
    let mut models = Vec::new();
    for &area in &areas {
        let file = formats::event::sub_area_file(area);
        let Some(bytes) = read(file) else {
            println!("area {area} file {file}: not baked: no owned file");
            continue;
        };
        let m = match bake_model(area, &bytes, &literal, &calibration) {
            Ok(m) => m,
            Err(error) => {
                // Not baked: the viewer reports the swap as not drawn.
                println!(
                    "area {area} file {file} ({} bytes): not baked: {error}",
                    bytes.len()
                );
                continue;
            }
        };
        let b = m.mesh.bounds().unwrap();
        println!(
            "area {area} file {file} ({} bytes, sha256 {}…): {} triangles, {} vertices, {} images, bounds {:.1?}..{:.1?}, ev10 {}",
            bytes.len(),
            hex(&m.source),
            m.mesh.indices.len() / 3,
            m.mesh.vertices.len(),
            m.surface.images.len(),
            b.min,
            b.max,
            m.environment.as_ref().map_or("none".into(), |e| e
                .folders
                .iter()
                .map(|(t, r)| format!("{}:{}", String::from_utf8_lossy(t), r.len()))
                .collect::<Vec<_>>()
                .join(" "))
        );
        models.push(m);
    }
    let mut stand_ins = Vec::new();
    for (&zone, areas) in &zones {
        let file = 100 + u32::from(zone);
        let bytes = read(file).expect("zone file");
        let list: Vec<u16> = areas.iter().copied().collect();
        let s = bake_stand_ins(zone, &bytes, &literal, &calibration, &list).unwrap();
        for area in &list {
            match s.iter().find(|s| s.area == *area) {
                Some(s) => println!(
                    "zone {zone} (file {file}) area {area}: stand-ins [{}], {} triangles",
                    s.objects.join(", "),
                    s.corners.len() / 3
                ),
                None => println!("zone {zone} (file {file}) area {area}: no stand-in"),
            }
        }
        stand_ins.extend(s);
    }
    let bytes = encode_with(&models, &stand_ins, &lookups).unwrap();
    std::fs::write(&out, &bytes).unwrap();
    println!(
        "wrote {} ({} bytes, {} models, {} with ev10, {} stand-in sets, {} zone lookups with {} boxes)",
        out.display(),
        bytes.len(),
        models.len(),
        models.iter().filter(|m| m.environment.is_some()).count(),
        stand_ins.len(),
        lookups.len(),
        lookups.iter().map(|l| l.boxes.len()).sum::<usize>()
    );
}
