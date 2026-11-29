//! Explicit offline migration; never accepts caller-supplied character state.
use std::{io::Read, path::Path};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3
        || args.len() > 1027
        || !["encounters", "timing", "progression"].contains(&args[0].as_str())
        || (args[0] == "progression" && args.len() != 3)
        || (args[0] != "progression" && args.len() < 4)
    {
        return Err("Usage: migrate_campaign progression SAVE_DIRECTORY CHARACTER_NAME | encounters|timing SAVE_DIRECTORY CHARACTER_NAME population.area [population.area ...]. Close the game first.".into());
    }
    let profile = world_host::identity::Profile::new(args[2].clone())?;
    let store = world_host::journal::Store::new(Path::new(&args[1]), &profile)?;
    let previous = store.load()?.ok_or("No saved character journal.")?;
    let changed = if args[0] == "progression" {
        store.migrate_progression(previous.revision())?
    } else {
        let mut areas = Vec::new();
        for path in &args[3..] {
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .map_err(|e| e.to_string())?
                .take(world_core::area::MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            areas.push(world_core::area::Definition::decode(&bytes)?);
        }
        if args[0] == "timing" {
            store.migrate_timing(previous.revision(), &areas)?
        } else {
            store.migrate_encounters(previous.revision(), &areas)?
        }
    };
    let label = match args[0].as_str() {
        "timing" => "FFXI timing",
        "progression" => "installed campaign progression",
        _ => "versioned encounters",
    };
    println!(
        "{label}: {}. EXP, items, HP/MP, objectives and respawns preserved; no active fight is converted. Journal: {}",
        if changed {
            "migrated with original-journal backup"
        } else {
            "already adopted; no change"
        },
        store.path().display()
    );
    Ok(())
}
