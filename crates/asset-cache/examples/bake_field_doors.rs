//! Bake the field doors (re735, re737; private SPEC-field-doors) from the owned
//! install: `bake_field_doors <NEW out> <zone>...`. Each zone joins its owned
//! door entities to its door objects and collision boxes by owned evidence,
//! then door-entity order (`asset_cache::field_doors`); a door that does not
//! join is reported and left out. The output also holds the bound doors'
//! parts, `open`/`clos` programs and sound PCM. Requires FFXI_DATA_DIR.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .expect("FFXI_DATA_DIR exists");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(&args[0]);
    assert!(
        !out.exists(),
        "{} exists; refusing to overwrite",
        out.display()
    );
    let zones: Vec<u16> = args[1..].iter().map(|z| z.parse().unwrap()).collect();
    let mut log = Vec::new();
    let doors = asset_cache::field_doors::bake(&root, &zones, &mut log).unwrap();
    for z in &doors.zones {
        let bound = doors.cache.zone(z.zone).unwrap();
        println!(
            "zone {} doors {} waves {} locked {:?}",
            z.zone,
            z.doors.len(),
            bound.waves.len(),
            z.locked
        );
        for d in &z.doors {
            let door = bound.door_of(d.id).unwrap();
            println!(
                "  {:#010x} {} -> {} parts {} open {}t clos {}t sounds {}/{} box ({:.1}, {:.1}, {:.1}) extent ({:.2}, {:.2}, {:.2}) yaw {:.2} by {}{}{}",
                d.id,
                d.name,
                String::from_utf8_lossy(&d.tag),
                door.parts.len(),
                door.open.length,
                door.close.length,
                door.open.sounds.len(),
                door.close.sounds.len(),
                d.centre[0],
                d.centre[1],
                d.centre[2],
                d.extent[0],
                d.extent[1],
                d.extent[2],
                d.yaw,
                d.evidence.label(),
                if d.locked { " locked" } else { "" },
                if d.opens.is_empty() {
                    String::new()
                } else {
                    format!(" opens {:#010x?}", d.opens)
                }
            );
        }
    }
    // re747: the closed floor slabs (flat `_` boxes no door joined).
    for z in &doors.floors {
        for b in &z.boxes {
            println!(
                "floor zone {} {} box ({:.1}, {:.1}, {:.1}) extent ({:.2}, {:.2}, {:.2}) yaw {:.2}",
                z.zone,
                String::from_utf8_lossy(&b.tag),
                b.centre[0],
                b.centre[1],
                b.centre[2],
                b.extent[0],
                b.extent[1],
                b.extent[2],
                b.yaw
            );
        }
    }
    for l in &log {
        println!("log: {l}");
    }
    let bytes = doors.encode();
    std::fs::write(&out, &bytes).unwrap();
    println!(
        "wrote {} ({} bytes, sha256 {})",
        out.display(),
        bytes.len(),
        asset_cache::external_decode::sha256(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
}
