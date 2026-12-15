//! Bake the zone lifts from the owned install: `bake_lifts <NEW out>
//! <zone>...` (`asset_cache::lifts`). Each lift's shaft, stops, ride,
//! landing gates and platform triangles; a lift whose parts do not agree is
//! reported and left out. Requires FFXI_DATA_DIR.
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?)
        .canonicalize()
        .map_err(|e| format!("FFXI_DATA_DIR: {e}"))?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(
        args.first()
            .ok_or("usage: bake_lifts <NEW out> <zone>...")?,
    );
    if out.exists() {
        return Err(format!("{} exists; refusing to overwrite", out.display()));
    }
    let zones = args[1..]
        .iter()
        .map(|z| z.parse::<u16>().map_err(|_| format!("not a zone: {z}")))
        .collect::<Result<Vec<_>, _>>()?;
    let mut log = Vec::new();
    let lifts = asset_cache::lifts::bake(&root, &zones, &mut log)?;
    for z in &lifts.zones {
        for l in &z.lifts {
            println!(
                "zone {} lift {}: shaft ({:.1}, {:.1}) stops {:.2} / {:.2}, ride {}t, {} gates, {} parts",
                z.zone,
                String::from_utf8_lossy(&l.tag),
                l.centre[0],
                l.centre[2],
                l.rest,
                l.other,
                l.ride,
                l.gates.len(),
                l.parts.len()
            );
            for g in &l.gates {
                println!(
                    "  gate {} at stop {}",
                    String::from_utf8_lossy(&g.tag),
                    g.stop
                );
            }
        }
    }
    for l in &log {
        println!("log: {l}");
    }
    let bytes = lifts.encode();
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    println!("wrote {} ({} bytes)", out.display(), bytes.len());
    Ok(())
}
