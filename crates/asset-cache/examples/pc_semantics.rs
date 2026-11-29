//! Bake a private semantic table against one selected converted PC presentation.
use asset_cache::{avatar::Registry, pc_semantics::Sidecar};
use std::path::Path;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 5 {
        return Err("pc_semantics <owned-root> <relative-source-DAT> <avatar-registry> <body-id-1..8> <NEW-private-output>".into());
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
    let output = Path::new(&args[4]);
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
    let body = world_core::appearance::BodyKey::decode(
        args[3]
            .to_str()
            .ok_or("invalid body")?
            .parse::<u16>()
            .map_err(|e| e.to_string())?,
    )?;
    let registry = Registry::read(Path::new(&args[2]))?;
    // Supplemental original presentations cover the older Hume/Elvaan bodies.
    // The other bodies live in the ordinary character registry. Select that
    // actual registered rig before the sidecar's exact hierarchy comparison.
    let character = match registry.presentation(body) {
        Some(character) => character,
        None => {
            registry.character(body.appearance(world_core::appearance::Look::decode(0, 0, 1)?))?
        }
    };
    let sidecar = Sidecar::bake(
        &character,
        &std::fs::read(source).map_err(|e| e.to_string())?,
    )?;
    sidecar.write(output)?;
    let restored = Sidecar::read(output)?;
    restored.points_for(&character)?;
    if restored.encode()? != sidecar.encode()? {
        return Err("sidecar roundtrip differs".into());
    }
    println!("PASS exact converted PC skeleton matched; no race mapping inferred");
    Ok(())
}
