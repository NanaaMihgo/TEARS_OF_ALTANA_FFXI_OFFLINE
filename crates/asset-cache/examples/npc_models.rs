//! re756: bake the town NPC model shelf (`asset_cache::npc_models`).
//!
//! `npc_models bake <owned-root> <NEW dir>` converts every row of the NPC
//! model table from the owned install, writes one `<fingerprint>.creature`
//! per distinct rig (the fingerprint the install gives: a row whose model
//! file a patch changed converts to another than the one it records, which
//! is still written, with a `compat` row `model <name> degraded` on stderr
//! and the recorded fingerprint as the manifest row's third column, by
//! which the shelf still finds it) and
//! the manifest `npc.models` (`FFXI_CREATURES_V1`, read lazily by
//! `creature_registry::Shelf`), and reads the shelf back. The viewer draws
//! a town NPC whose LandSandBoat look is such a model with its rig
//! (`FFXI_NPC_MODELS` = the manifest). Never reads or writes a save,
//! profile or package.
use std::io::Write;
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [cmd, owned, out] = args.as_slice() else {
        return Err("npc_models bake <owned-root> <NEW dir>".into());
    };
    if cmd != "bake" {
        return Err("npc_models bake <owned-root> <NEW dir>".into());
    }
    let out = Path::new(out);
    std::fs::create_dir(out).map_err(|e| format!("{}: must be new: {e}", out.display()))?;
    let rows = asset_cache::npc_models::table()?;
    let mut manifest = String::from("FFXI_CREATURES_V1\n");
    let mut seen = std::collections::BTreeSet::new();
    let mut bytes = 0u64;
    for row in &rows {
        if !seen.insert(row.identity) {
            continue;
        }
        let rig = row.load_any(Path::new(owned), Path::new("."))?;
        let actual = rig.identity()?;
        let file = format!("{actual:016x}.creature");
        rig.write(&out.join(&file))?;
        bytes += std::fs::metadata(out.join(&file))
            .map_err(|e| e.to_string())?
            .len();
        if actual == row.identity {
            manifest += &format!("{actual:016x}\t{file}\n");
        } else {
            manifest += &format!("{actual:016x}\t{file}\t{:016x}\n", row.identity);
            eprintln!(
                "{}",
                formats::client_profile::compat_line(
                    "model",
                    &row.name,
                    formats::client_profile::CompatStatus::Degraded,
                    &format!(
                        "model file changed; rig rebuilt from your install: recorded {:016x}, \
                         this install gives {actual:016x}",
                        row.identity
                    ),
                )
            );
        }
        println!(
            "RIG\t{}\t{}\t{:?}\t{file}",
            row.model.unwrap_or(0),
            row.source,
            row.export
        );
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("npc.models"))
        .and_then(|mut f| f.write_all(manifest.as_bytes()))
        .map_err(|e| e.to_string())?;
    let shelf = asset_cache::creature_registry::Shelf::open(&out.join("npc.models"))?;
    for identity in shelf.identities().collect::<Vec<_>>() {
        shelf.get(identity)?.ok_or("shelf rig")?;
    }
    println!(
        "PASS {} models, {} rigs, {bytes} bytes -> {}",
        rows.len(),
        seen.len(),
        out.join("npc.models").display()
    );
    Ok(())
}
