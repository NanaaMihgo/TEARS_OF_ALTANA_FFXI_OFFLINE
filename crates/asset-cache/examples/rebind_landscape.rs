//! Rebind existing authored rewards/appearances to an explicitly corrected terrain.
//! No gameplay values or owned actors are inferred or granted.
use asset_cache::{
    area, area_loot, area_objective, area_presentation, area_shop, bundle::ExplorationBundle,
};
use std::path::{Path, PathBuf};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 7 {
        return Err("rebind_landscape BEFORE_BUNDLE CORRECT_BUNDLE BEFORE_AREA AFTER_AREA BEFORE_PREFIX EXCLUSIVE_PRIVATE_PREFIX NEW_BUNDLE".into());
    }
    let old_bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let mut bundle = ExplorationBundle::read(Path::new(&args[1]))?;
    let before = area::read(Path::new(&args[2]))?;
    let after = area::read(Path::new(&args[3]))?;
    if old_bundle.zone != before.binding().scene || bundle.zone != after.binding().scene {
        return Err("Landscape bundle identities disagree with populations.".into());
    }
    let prefix = PathBuf::from(&args[5]);
    let parent = prefix
        .parent()
        .ok_or("Missing private prefix directory")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo) {
        return Err("Authored sidecar outputs must be private and outside Git".into());
    }
    let bundle_parent = Path::new(&args[6])
        .parent()
        .ok_or("Missing bundle directory")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let owned = std::env::var_os("FFXI_DATA_DIR").and_then(|p| std::fs::canonicalize(p).ok());
    for directory in [&parent, &bundle_parent] {
        if owned
            .as_ref()
            .is_some_and(|root| directory.starts_with(root))
            || directory
                .ancestors()
                .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
        {
            return Err("Corrected caches must remain outside the owned installation".into());
        }
    }
    let file = |prefix: &str, ext: &str| PathBuf::from(format!("{prefix}.{ext}"));
    let objective = area_objective::read(&file(&args[4], "objective"), &before)?;
    let loot = area_loot::read(&file(&args[4], "loot"), &before)?;
    let shop = area_shop::read(&file(&args[4], "shop"), &before)?;
    let presentation = area_presentation::read(&file(&args[4], "presentation"), &before)?;
    bundle.creature = old_bundle.creature;
    bundle.cure_visuals = old_bundle.cure_visuals;
    bundle.stone_visuals = old_bundle.stone_visuals;
    bundle.font = old_bundle.font;
    let needs_hume = presentation.bindings().iter().any(|b| {
        matches!(
            b.kind,
            area_presentation::Kind::BundledHume
                | area_presentation::Kind::BundledHumeAlternate
                | area_presentation::Kind::BundledHumeHostile
        )
    });
    let next_presentation = area_presentation::Definition::new_with_hume(
        &after,
        presentation.creature(),
        if needs_hume {
            bundle.character.identity()?
        } else {
            0
        },
        presentation.bindings().to_vec(),
    )?;
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    world_host::landscape_migration::Change {
        before: &before,
        after: &after,
        collision: &world,
        objective: Some(&objective),
        loot: Some(&loot),
        shop: Some(&shop),
    }
    .validate()?;
    area_objective::write(&file(&args[5], "objective"), &objective.rebind(&after)?)?;
    area_loot::write(&file(&args[5], "loot"), &loot.rebind(&after)?)?;
    area_shop::write(&file(&args[5], "shop"), &shop.rebind(&after)?)?;
    area_presentation::write(&file(&args[5], "presentation"), &next_presentation)?;
    bundle.write(Path::new(&args[6]))?;
    println!("Rebound exact reward/service/appearance values; corrected scene {:016x}, population {:016x}. Existing profiles require explicit migration.",bundle.zone,after.identity());
    Ok(())
}
