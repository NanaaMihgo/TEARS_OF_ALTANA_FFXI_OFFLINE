//! Convert the bodies of the player's pets (`world_core::pet_looks`) into
//! one cache (`ui/pets.creatures`, read through `FFXI_PETS`).
//! `FFXI_DATA_DIR=<install> bake_pets NEW.creatures`. A model the install
//! does not give is reported and left out.
fn main() -> Result<(), String> {
    let output = std::env::args().nth(1).ok_or("bake_pets NEW.creatures")?;
    let output = std::path::PathBuf::from(output);
    if output.exists() {
        return Err("The output already exists".into());
    }
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?;
    let root = std::path::PathBuf::from(root)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root) {
        return Err("The output must be outside the install".into());
    }
    let mut bodies = Vec::new();
    for (model, animations) in world_core::pet_looks::models() {
        match asset_cache::pet_models::bake(&root, model, &animations) {
            Ok(body) => {
                println!(
                    "BAKED model={model} bones={} moves={}/{} death={}",
                    body.rig.bone_count(),
                    body.clips.as_ref().map_or(0, |c| c.files.len()),
                    animations.len(),
                    !body.hidden_defeat
                );
                bodies.push(body);
            }
            Err(e) => println!("SKIP model={model}: {e}"),
        }
    }
    if bodies.is_empty() {
        return Err("No pet model converted".into());
    }
    asset_cache::pet_models::write(&output, &bodies)?;
    let shelf = asset_cache::pet_models::Shelf::open(&output)?;
    for body in &bodies {
        shelf.get(body.model)?.ok_or("A written body is missing")?;
    }
    println!("PASS {} pet bodies -> {}", bodies.len(), output.display());
    Ok(())
}
