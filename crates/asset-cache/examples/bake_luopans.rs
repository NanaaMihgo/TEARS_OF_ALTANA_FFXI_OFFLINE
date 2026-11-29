//! re796: convert the eight owned luopan models into a private cache
//! (`ui/luopans.creatures`, read by the viewer through `FFXI_LUOPANS`).
//! `FFXI_DATA_DIR=<install> bake_luopans NEW.creatures`
fn main() -> Result<(), String> {
    let output = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("bake_luopans NEW.creatures")?,
    );
    if output.exists() {
        return Err("Luopan cache output already exists".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root) {
        return Err("Luopan cache must be outside the owned install".into());
    }
    let cache = asset_cache::luopan::bake(&root, &world_core::geomancy::LUOPAN_MODELS)?;
    for (model, rig) in &cache.entries {
        println!(
            "BAKED model={model} slot={} bones={} idle-frames={} identity={:016x}",
            asset_cache::luopan::slot(*model),
            rig.bone_count(),
            rig.period(asset_cache::creature::Motion::Idle)
                .map_err(|e| e.to_string())?,
            rig.identity()?
        );
    }
    cache.write(&output)?;
    let again = asset_cache::luopan::Cache::read(&output)?;
    if again.entries.len() != cache.entries.len() {
        return Err("Written luopan cache failed roundtrip".into());
    }
    println!(
        "PASS {} luopans -> {}",
        cache.entries.len(),
        output.display()
    );
    Ok(())
}
