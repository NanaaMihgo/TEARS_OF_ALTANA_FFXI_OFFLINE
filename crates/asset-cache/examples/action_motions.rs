//! re714: bake the body clips the owned action programs of an action cache
//! ask their actor to play (op 0x05), per race, into a new private cache.
//! `action_motions bake <actions.effects>... <NEW.motions>` (needs
//! `FFXI_DATA_DIR`) | `check <action.motions>`.
use asset_cache::{action_effects::Cache, action_motions};
use std::path::Path;

fn summary(set: &action_motions::ActionMotions) {
    for r in &set.races {
        let count = |c: &[formats::motion::Motion]| c.len();
        println!(
            "race {:?} bones {} families {} movement {} plain {} shield {} battle classes {} sets {} ({} clips) files {} ({} clips)",
            r.race(),
            r.bones,
            r.families
                .iter()
                .map(|f| String::from_utf8_lossy(f).into_owned())
                .collect::<Vec<_>>()
                .join(","),
            count(&r.movement),
            count(&r.plain),
            count(&r.shield),
            r.battle.len(),
            r.battle_sets.len(),
            r.battle_sets.iter().map(Vec::len).sum::<usize>(),
            r.files.len(),
            r.files.iter().map(|(_, c)| c.len()).sum::<usize>(),
        );
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, actions @ .., output] if mode == "bake" && !actions.is_empty() => {
            let output = Path::new(output);
            if output.exists() {
                return Err("Action motion output already exists".into());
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
                return Err("Action motion cache must be outside owned install".into());
            }
            // A key two caches hold is the first one's, as the viewer joins.
            let mut cache = Cache::default();
            let mut held = std::collections::BTreeSet::new();
            for (n, path) in actions.iter().enumerate() {
                // The first cache is the game's main one; a later one is
                // optional, as its own step may have left it out.
                if n > 0 && !Path::new(path).exists() {
                    println!("SKIPPED {path}: not there");
                    continue;
                }
                let entries = Cache::read(Path::new(path))?.entries;
                cache
                    .entries
                    .extend(entries.into_iter().filter(|e| held.insert(e.key)));
            }
            let (set, report) = action_motions::bake(&root, &cache)?;
            for line in &report {
                println!("UNRESOLVED {line}");
            }
            summary(&set);
            action_motions::write(output, &set)?;
            if action_motions::read(output)? != set {
                return Err("Written action motion cache failed roundtrip".into());
            }
            println!("WROTE {}", output.display());
            Ok(())
        }
        [mode, path] if mode == "check" => {
            summary(&action_motions::read(Path::new(path))?);
            Ok(())
        }
        _ => Err(
            "action_motions bake <actions.effects>... <NEW.motions> | check <action.motions>"
                .into(),
        ),
    }
}
