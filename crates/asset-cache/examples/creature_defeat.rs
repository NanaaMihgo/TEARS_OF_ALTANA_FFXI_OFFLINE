//! Explicit private bake of the bounded Fenrir body/primary-alpha sidecar.
use asset_cache::{creature::Creature, creature_defeat::Bank};
use std::path::Path;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err(
            "creature_defeat <owned-root> <existing-fenrir.creature> <NEW-private-output>".into(),
        );
    }
    let root = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output = Path::new(&args[2]);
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
        return Err("defeat output must be private, outside the owned installation".into());
    }
    let actor = Creature::read(Path::new(&args[1]))?;
    let bank = Bank::bake(&root, &actor)?;
    bank.write(output)?;
    if Bank::read(output)?.encode()? != bank.encode()? {
        return Err("defeat sidecar roundtrip differs".into());
    }
    println!("PASS exact Fenrir {:016x}; motion+primary-alpha ONLY; fixed idle lower pose; omitted={:?}; no full routine/audio/particle/control claim",bank.identity(),bank.omitted());
    Ok(())
}
