//! Bake the crystal effects of a synthesis
//! (`asset_cache::action_effects::synthesis`) into a new private action
//! effects cache: for each of the eight crystal effects and each PC body,
//! the work scheduler and the three result schedulers.
//! `bake_synthesis_effects bake <NEW synthesis.effects>` (needs
//! `FFXI_DATA_DIR`) | `check <synthesis.effects>`. The viewer joins it to
//! its action effects from `FFXI_SYNTHESIS_EFFECTS`.
use asset_cache::action_effects::{
    synthesis::{self, Stage},
    Cache, SYNTHESIS_CATEGORY,
};
use formats::pc_tables::LookRace;
use std::path::Path;

fn check(cache: &Cache) -> Result<(), String> {
    cache.validate()?;
    for race in LookRace::ALL {
        for effect in 0..synthesis::EFFECTS {
            for stage in Stage::ALL {
                let key = synthesis::key(effect, stage, race).ok_or("key")?;
                let entry = cache
                    .entry(key)
                    .ok_or_else(|| format!("no entry for effect {effect} {stage:?} {race:?}"))?;
                synthesis::length(entry)
                    .ok_or_else(|| format!("effect {effect} {stage:?} has no length"))?;
            }
        }
    }
    if cache
        .entries
        .iter()
        .any(|e| e.key.category != SYNTHESIS_CATEGORY)
    {
        return Err("The cache holds an entry that is no crystal effect".into());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, output] if mode == "bake" => {
            let output = Path::new(output);
            if output.exists() {
                return Err("Synthesis effects output already exists".into());
            }
            let root = std::path::PathBuf::from(
                std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
            )
            .canonicalize()
            .map_err(|e| e.to_string())?;
            let parent = output
                .parent()
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if parent.starts_with(&root) {
                return Err("Synthesis effects cache must be outside owned install".into());
            }
            let mut entries = Vec::new();
            let mut skipped = 0;
            for race in LookRace::ALL {
                for effect in 0..synthesis::EFFECTS {
                    for stage in Stage::ALL {
                        let (entry, left) = synthesis::bake(&root, race, effect, stage)
                            .map_err(|e| format!("effect {effect} {stage:?} {race:?}: {e}"))?;
                        skipped += left.len();
                        entries.push(entry);
                    }
                }
            }
            entries.sort_by_key(|e| e.key);
            let cache = Cache { entries };
            check(&cache)?;
            cache.write(output)?;
            println!(
                "wrote {} entries ({skipped} commands left out) to {}",
                cache.entries.len(),
                output.display()
            );
            Ok(())
        }
        [mode, cache] if mode == "check" => {
            let cache = Cache::read(Path::new(cache))?;
            check(&cache)?;
            for stage in Stage::ALL {
                let lengths: Vec<_> = (0..synthesis::EFFECTS)
                    .filter_map(|e| {
                        synthesis::length(cache.entry(synthesis::key(
                            e,
                            stage,
                            LookRace::HumeMale,
                        )?)?)
                    })
                    .collect();
                println!("{stage:?}: ticks per crystal effect {lengths:?}");
            }
            println!("PASS synthesis effects: {} entries", cache.entries.len());
            Ok(())
        }
        _ => Err(
            "bake_synthesis_effects bake <NEW synthesis.effects> | check <synthesis.effects>"
                .into(),
        ),
    }
}
