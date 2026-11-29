//! Bake a private reaction sidecar for an exact existing owned rig cache, or
//! (`creature_reactions <owned-root> battle <NEW set>`, re708) the battle
//! flinch set: every owned monster model of the engine's monster model table
//! and the recorded legacy caches, one bank per converted identity.
use asset_cache::{creature::Creature, creature_reactions::Bank, mammet::Mammet};
use std::path::Path;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 3 && args[1] == "battle" {
        return battle(Path::new(&args[0]), Path::new(&args[2]));
    }
    if args.len() != 5 {
        return Err("creature_reactions <owned-root> <yagudo|mammet> <source-or-dash> <existing-actor-cache> <NEW private output>".into());
    }
    let root = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output = Path::new(&args[4]);
    let parent = output
        .parent()
        .ok_or("output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root)
        || (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
    {
        return Err("reaction output must be private and outside the owned installation".into());
    }
    let bank = match args[1].to_str() {
        Some("yagudo") => Bank::owned_yagudo(
            &root,
            Path::new(&args[2]),
            &Creature::read(Path::new(&args[3]))?,
        )?,
        Some("mammet") if args[2] == "-" => {
            Bank::owned_mammet(&root, &Mammet::read(Path::new(&args[3]))?)?
        }
        _ => return Err("unsupported owned reaction selection".into()),
    };
    bank.write(output)?;
    let reread = Bank::read(output)?;
    if reread.encode()? != bank.encode()? {
        return Err("reaction bank roundtrip differs".into());
    }
    println!("PASS owner={:?} actor={:016x} families=dfi,dbi,dfm,dbm; exact owned association, no gameplay mapping inferred", bank.owner(), bank.identity());
    Ok(())
}

/// re708: one battle flinch bank per converted creature identity the engine
/// joins to an owned monster model; a model without all four families is
/// reported and skipped.
fn battle(root: &Path, output: &Path) -> Result<(), String> {
    use asset_cache::action_effects::battle::LEGACY_CREATURES;
    if output.exists() {
        return Err("reaction set output already exists".into());
    }
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let mut joins: Vec<(u64, u16)> = asset_cache::monster_models::table()?
        .iter()
        .filter_map(|r| Some((r.identity, r.model?)))
        .chain(LEGACY_CREATURES.iter().map(|(i, m, _)| (*i, *m)))
        .collect();
    joins.sort_unstable();
    joins.dedup_by_key(|(identity, _)| *identity);
    let mut banks = Vec::new();
    for (identity, model) in joins {
        match Bank::owned_battle(&root, model, identity) {
            Ok(bank) => {
                println!("BAKED model={model} identity={identity:016x}");
                banks.push(bank);
            }
            Err(error) => println!("SKIP model={model} identity={identity:016x}: {error}"),
        }
    }
    Bank::write_set(&banks, output)?;
    let back = Bank::read_set(output)?;
    if Bank::encode_set(&back)? != Bank::encode_set(&banks)? {
        return Err("reaction set roundtrip differs".into());
    }
    println!(
        "PASS {} battle reaction banks -> {}",
        banks.len(),
        output.display()
    );
    Ok(())
}
