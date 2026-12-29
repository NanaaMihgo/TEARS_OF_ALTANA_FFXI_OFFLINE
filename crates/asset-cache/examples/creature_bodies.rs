//! Lists the baked rigs whose own mesh draws nothing.
//!
//! `creature_bodies <folder of .creature files>...` prints one line for each
//! rig whose triangles all use the blank surface layer:
//! `BODILESS <fingerprint> <bones> bones <triangles> triangles <rows>`, the
//! rows being those of the monster, NPC and Trust model tables that draw it.
//! Such a model's look is made of effect generators (the elementals, a rift,
//! a gathering point), so something else has to draw it
//! (`asset_cache::effect_models`). Writes no file.

use asset_cache::creature::{Creature, Motion};

fn main() -> Result<(), String> {
    let folders: Vec<String> = std::env::args().skip(1).collect();
    if folders.is_empty() {
        return Err("usage: creature_bodies <folder>...".into());
    }
    let tables = asset_cache::cast_models::Tables::load()?;
    let mut files = Vec::new();
    for folder in &folders {
        for entry in std::fs::read_dir(folder).map_err(|e| format!("{folder}: {e}"))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().is_some_and(|e| e == "creature") {
                files.push(path);
            }
        }
    }
    files.sort();
    let (mut read, mut bodiless) = (0, 0);
    for path in files {
        let rig = Creature::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        read += 1;
        let surface = rig.surface().map_err(|e| e.to_string())?;
        if surface.vertices.iter().any(|v| v.layer != 0) {
            continue;
        }
        bodiless += 1;
        let identity = rig.identity()?;
        let rows: Vec<String> = tables
            .monsters
            .iter()
            .chain(&tables.npcs)
            .chain(&tables.trusts)
            .filter(|r| r.identity == identity)
            .map(|r| r.name.clone())
            .collect();
        let mesh = rig.mesh(Motion::Idle, 0.).map_err(|e| e.to_string())?;
        println!(
            "BODILESS {identity:016x} {} bones {} triangles {rows:?}",
            rig.bone_count(),
            mesh.indices.len() / 3
        );
    }
    println!("TOTAL {read} rigs, {bodiless} draw nothing of their own");
    Ok(())
}
