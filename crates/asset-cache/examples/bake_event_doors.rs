//! Bake the zone doors that event door status (ops 0x4C/0x4D/0x8E/0x8F)
//! animates (SPEC-event-door-status) from the owned install.
//!
//! `bake_event_doors --list <zone>...` prints every door of each zone with
//! its parts' centers (engine frame). `bake_event_doors <NEW out> <binding>...`
//! writes the cache; each binding is `<zone>:<actor hex>=<tag>`, the
//! engine-authored actor -> door binding (server data the client receives
//! with the actor, not carried by owned client files). The cache also holds
//! the PCM of every wave the bound zones' door sounds (0x0B) resolve to.
use asset_cache::event_doors::{bake_waves, bake_zone, DoorCache, DoorSound};
use std::path::PathBuf;

fn sounds(list: &[DoorSound]) -> Vec<String> {
    list.iter()
        .map(|s| {
            format!(
                "{}@{} wave {}",
                String::from_utf8_lossy(&s.name),
                s.at,
                s.wave.map_or("none".into(), |w| w.to_string())
            )
        })
        .collect()
}

fn main() {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .expect("FFXI_DATA_DIR exists");
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let read_zone = |zone: u16| {
        let r = tables
            .resolve(100 + usize::from(zone))
            .unwrap_or_else(|| panic!("zone {zone} has no file"));
        std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap()
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--list") {
        for zone in &args[1..] {
            let zone: u16 = zone.parse().unwrap();
            let mut log = Vec::new();
            let z = bake_zone(
                zone,
                &read_zone(zone),
                &literal,
                &calibration,
                &[],
                &mut log,
            )
            .unwrap();
            for d in &z.doors {
                let centers: Vec<String> = d
                    .parts
                    .iter()
                    .map(|p| {
                        let n = p.corners.len().max(1) as f32;
                        let c = p
                            .corners
                            .iter()
                            .fold([0f32; 3], |a, v| [a[0] + v[0], a[1] + v[1], a[2] + v[2]]);
                        format!("({:.1}, {:.1}, {:.1})", c[0] / n, c[1] / n, c[2] / n)
                    })
                    .collect();
                println!(
                    "{zone} {} parts {} at {} open {} ticks {} tracks {:?}",
                    String::from_utf8_lossy(&d.tag),
                    d.parts.len(),
                    centers.join(" "),
                    d.open.length,
                    d.open.tracks.len(),
                    sounds(&d.open.sounds)
                );
            }
            for l in log {
                println!("  {l}");
            }
        }
        return;
    }
    let out = PathBuf::from(args.first().expect("NEW output path"));
    assert!(!out.exists(), "never overwrite an earlier bake");
    let mut bindings = std::collections::BTreeMap::<u16, Vec<(u32, [u8; 4])>>::new();
    for b in &args[1..] {
        let (zone, rest) = b.split_once(':').expect("<zone>:<actor>=<tag>");
        let (actor, tag) = rest.split_once('=').expect("<zone>:<actor>=<tag>");
        let actor = u32::from_str_radix(actor.trim_start_matches("0x"), 16).unwrap();
        let tag: [u8; 4] = tag.as_bytes().try_into().expect("four-byte tag");
        bindings
            .entry(zone.parse().unwrap())
            .or_default()
            .push((actor, tag));
    }
    let mut cache = DoorCache::default();
    for (zone, actors) in bindings {
        let mut log = Vec::new();
        let mut z = bake_zone(
            zone,
            &read_zone(zone),
            &literal,
            &calibration,
            &actors,
            &mut log,
        )
        .unwrap();
        bake_waves(&mut z, &root, &mut log);
        for (actor, tag) in &actors {
            let d = z.door_of(*actor).unwrap();
            println!(
                "zone {zone} actor {actor:#010x} -> {} ({} parts, open {} / clos {} ticks, sounds {:?} / {:?})",
                String::from_utf8_lossy(tag),
                d.parts.len(),
                d.open.length,
                d.close.length,
                sounds(&d.open.sounds),
                sounds(&d.close.sounds)
            );
        }
        let waves: Vec<String> = z
            .waves
            .iter()
            .map(|w| {
                format!(
                    "{} ({} Hz, {} samples)",
                    w.wave,
                    w.pcm.rate,
                    w.pcm.samples.len()
                )
            })
            .collect();
        println!("zone {zone} waves [{}]", waves.join(", "));
        for l in log {
            println!("  {l}");
        }
        cache.zones.push(z);
    }
    std::fs::write(&out, cache.encode()).unwrap();
    println!("wrote {} ({} zones)", out.display(), cache.zones.len());
}
