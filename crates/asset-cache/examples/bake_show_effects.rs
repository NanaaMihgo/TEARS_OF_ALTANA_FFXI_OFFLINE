//! Bake the effects of the shows the viewer plays on a PC body outside
//! the host's action categories, into a new private action effects cache:
//! - a synthesis's crystal effects
//!   (`asset_cache::action_effects::synthesis`): for each of the eight
//!   crystal effects, the work scheduler and the three result schedulers;
//! - a Trust call's own cast effects
//!   (`asset_cache::action_effects::trust_cast`): its start and finish;
//! - a used scroll's effect (`asset_cache::action_effects::item_use`).
//!
//! Each for every PC body. `bake_show_effects bake <NEW show.effects>`
//! (needs `FFXI_DATA_DIR`) | `check <show.effects>`. The viewer joins it
//! to its action effects from `FFXI_SHOW_EFFECTS`.
use asset_cache::action_effects::{
    item_use, synthesis, trust_cast, Cache, ITEM_USE_CATEGORY, SYNTHESIS_CATEGORY,
    TRUST_CAST_CATEGORY,
};
use formats::pc_tables::LookRace;
use std::path::Path;

fn check(cache: &Cache) -> Result<(), String> {
    cache.validate()?;
    for race in LookRace::ALL {
        for effect in 0..synthesis::EFFECTS {
            for stage in synthesis::Stage::ALL {
                let key = synthesis::key(effect, stage, race).ok_or("key")?;
                let entry = cache
                    .entry(key)
                    .ok_or_else(|| format!("no entry for effect {effect} {stage:?} {race:?}"))?;
                synthesis::length(entry)
                    .ok_or_else(|| format!("effect {effect} {stage:?} has no length"))?;
            }
        }
        for stage in trust_cast::Stage::ALL {
            cache
                .entry(trust_cast::key(stage, race))
                .ok_or_else(|| format!("no Trust cast entry {stage:?} {race:?}"))?;
        }
        for scroll in item_use::Scroll::ALL {
            cache
                .entry(item_use::key(scroll, race))
                .ok_or_else(|| format!("no scroll entry {scroll:?} {race:?}"))?;
        }
    }
    if cache.entries.iter().any(|e| {
        !matches!(
            e.key.category,
            SYNTHESIS_CATEGORY | TRUST_CAST_CATEGORY | ITEM_USE_CATEGORY
        )
    }) {
        return Err("The cache holds an entry of another kind".into());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, output] if mode == "bake" => {
            let output = Path::new(output);
            if output.exists() {
                return Err("Show effects output already exists".into());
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
                return Err("Show effects cache must be outside owned install".into());
            }
            let mut entries = Vec::new();
            let mut skipped = 0;
            for race in LookRace::ALL {
                for effect in 0..synthesis::EFFECTS {
                    for stage in synthesis::Stage::ALL {
                        let (entry, left) = synthesis::bake(&root, race, effect, stage)
                            .map_err(|e| format!("effect {effect} {stage:?} {race:?}: {e}"))?;
                        skipped += left.len();
                        entries.push(entry);
                    }
                }
                for stage in trust_cast::Stage::ALL {
                    let (entry, left) = trust_cast::bake(&root, race, stage)
                        .map_err(|e| format!("Trust cast {stage:?} {race:?}: {e}"))?;
                    skipped += left.len();
                    entries.push(entry);
                }
                for scroll in item_use::Scroll::ALL {
                    let (entry, left) = item_use::bake(&root, race, scroll)
                        .map_err(|e| format!("scroll {scroll:?} {race:?}: {e}"))?;
                    skipped += left.len();
                    entries.push(entry);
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
            for stage in synthesis::Stage::ALL {
                let lengths: Vec<_> = (0..synthesis::EFFECTS)
                    .filter_map(|e| {
                        synthesis::length(cache.entry(synthesis::key(
                            e,
                            stage,
                            LookRace::HumeMale,
                        )?)?)
                    })
                    .collect();
                println!("synthesis {stage:?}: ticks per crystal effect {lengths:?}");
            }
            for stage in trust_cast::Stage::ALL {
                let e = cache
                    .entry(trust_cast::key(stage, LookRace::HumeMale))
                    .ok_or("entry")?;
                println!(
                    "Trust cast {stage:?}: {} generators, {} sounds",
                    e.particles.generators().len(),
                    e.sounds.len()
                );
            }
            println!("PASS show effects: {} entries", cache.entries.len());
            Ok(())
        }
        _ => Err("bake_show_effects bake <NEW show.effects> | check <show.effects>".into()),
    }
}
