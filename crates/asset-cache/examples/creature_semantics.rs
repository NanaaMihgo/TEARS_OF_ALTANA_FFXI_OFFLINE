//! Bake a separately selected private semantic table for an existing creature.
use asset_cache::{creature::Creature, creature_semantics::Sidecar};
use std::path::Path;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 {
        return Err("creature_semantics <owned-root> <relative-source-DAT> <existing-creature-cache> <NEW-private-output>".into());
    }
    let root = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let relative = Path::new(&args[1]);
    if relative.is_absolute() {
        return Err("source must be relative to owned root".into());
    }
    let source = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !source.starts_with(&root) {
        return Err("source escaped owned root".into());
    }
    let output = Path::new(&args[3]);
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root)
        || (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
    {
        return Err("output must be private and outside the owned installation".into());
    }
    if std::fs::metadata(&source).map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
        return Err("source exceeds bound".into());
    }
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let creature = Creature::read(Path::new(&args[2]))?;
    let sidecar = Sidecar::bake(&creature, &bytes)?;
    sidecar.write(output)?;
    let restored = Sidecar::read(output)?;
    restored.points_for(&creature)?;
    if restored.encode()? != sidecar.encode()? {
        return Err("sidecar roundtrip differs".into());
    }
    println!(
        "PASS creature={:016x}; exact rig matched; no actor mapping inferred",
        sidecar.identity()
    );
    Ok(())
}
