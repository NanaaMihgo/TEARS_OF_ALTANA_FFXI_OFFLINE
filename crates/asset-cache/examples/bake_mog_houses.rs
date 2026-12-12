//! re775: write the private Mog House list (`asset_cache::mog_house`) from
//! the owned install: `bake_mog_houses <NEW out dir> [zone...]`. For every
//! LandSandBoat Mog House exit of the given zones (default: all), the owned
//! entrance trigger(s) and arrival marker of the zone's own file; for every
//! room model those exits show, a `room` row naming `rooms/mh-<model>.bin`
//! and a line of `bake-rooms.sh` that bakes that bundle with
//! `viewer --bake-zone <owned DAT> <bundle>`. A room whose owned file is not
//! installed is left out (its town's entrance then leads nowhere and is
//! dropped too). Also writes `moogle.motions`: each room moogle's own
//! job-change motion (`asset_cache::mog_moogle`). Requires FFXI_DATA_DIR.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .expect("FFXI_DATA_DIR exists");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(args.first().expect("NEW out dir"));
    assert!(
        !out.exists(),
        "{} exists; refusing to overwrite",
        out.display()
    );
    let zones: Vec<u16> = args[1..].iter().map(|z| z.parse().unwrap()).collect();
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let path = |slot: usize| {
        tables.resolve(slot).map(|r| {
            (
                r.relative_path(),
                formats::ftable::FileTables::path_for(&root, &r),
            )
        })
    };
    let mut entrances = Vec::new();
    let mut rooms: Vec<(u16, String)> = Vec::new();
    for exit in world_core::mog_house::exits() {
        if !zones.is_empty() && !zones.contains(&exit.zone) {
            continue;
        }
        let models: Vec<u16> = [exit.own_model, exit.other_model]
            .into_iter()
            .filter(|m| path(asset_cache::mog_house::room_slot(*m)).is_some())
            .collect();
        if models.is_empty() {
            println!(
                "zone {} entrance {}: no installed room; skipped",
                exit.zone, exit.entrance
            );
            continue;
        }
        let (_, zone_file) = path(100 + usize::from(exit.zone)).expect("town zone file");
        let bytes = std::fs::read(&zone_file).unwrap();
        for e in asset_cache::mog_house::entrances(exit.zone, &bytes)
            .unwrap()
            .into_iter()
            .filter(|e| e.entrance == exit.entrance)
        {
            println!(
                "zone {} entrance {} {} box {} extent {} arrival {} heading {:.3}",
                e.zone,
                e.entrance,
                String::from_utf8_lossy(&e.tag),
                e.centre,
                e.scale,
                e.arrival,
                e.arrival_heading
            );
            if !entrances
                .iter()
                .any(|x: &world_core::mog_house::Entrance| x.zone == e.zone && x.tag == e.tag)
            {
                entrances.push(e);
            }
        }
        for m in models {
            if !rooms.iter().any(|(r, _)| *r == m) {
                rooms.push((m, path(asset_cache::mog_house::room_slot(m)).unwrap().0));
            }
        }
    }
    std::fs::create_dir_all(out.join("rooms")).unwrap();
    let listed: Vec<asset_cache::mog_house::Room> = rooms
        .iter()
        .map(|(m, _)| asset_cache::mog_house::Room {
            model: *m,
            bundle: PathBuf::from(format!("rooms/mh-{m}.bin")),
        })
        .collect();
    let text = asset_cache::mog_house::format(&entrances, &listed);
    asset_cache::mog_house::parse(&text, &out).expect("the written list reads back");
    std::fs::write(out.join("mog.houses"), &text).unwrap();
    let mut script = String::from(
        "#!/usr/bin/env bash\n# re775: bake the Mog House rooms. Usage: bake-rooms.sh <viewer>\nset -euo pipefail\nhere=$(cd -- \"$(dirname -- \"$0\")\" && pwd)\n",
    );
    for (m, dat) in &rooms {
        script.push_str(&format!(
            "\"$1\" --bake-zone \"$FFXI_DATA_DIR/{dat}\" \"$here/rooms/mh-{m}.bin\"\n"
        ));
        println!("room {m} ({m:#x}) {dat}");
        let (_, file) = path(asset_cache::mog_house::room_slot(*m)).unwrap();
        for r in formats::zone_line::zone_lines(&std::fs::read(file).unwrap()).unwrap() {
            println!(
                "  record {} target {:?} at {:?} yaw {:.2} scale {:?}",
                formats::zone_line::tag_text(&r.tag),
                r.target.map(|t| formats::zone_line::tag_text(&t)),
                r.centre_engine(),
                r.yaw,
                r.scale
            );
        }
    }
    std::fs::write(out.join("bake-rooms.sh"), script).unwrap();
    // The room moogles' job-change motions (`asset_cache::mog_moogle`): a
    // model without the routine is left out and its moogle keeps its idle.
    let moogles: Vec<u16> = world_core::mog_house::exits()
        .iter()
        .filter(|e| zones.is_empty() || zones.contains(&e.zone))
        .filter_map(|e| world_core::mog_house::moogle(e.zone))
        .filter_map(world_core::lsb_npcs::drawn_model)
        .collect();
    let (motions, left_out) =
        asset_cache::mog_moogle::bake(&root, &moogles).expect("moogle job motions");
    for line in &left_out {
        println!("left out: {line}");
    }
    if !motions.models.is_empty() {
        std::fs::write(
            out.join(asset_cache::mog_moogle::FILE_NAME),
            motions.encode().expect("moogle job motions encode"),
        )
        .unwrap();
    }
    println!("moogle job motions: {} model(s)", motions.models.len());
    println!(
        "wrote {} entrances, {} rooms to {}",
        entrances.len(),
        rooms.len(),
        out.display()
    );
}
