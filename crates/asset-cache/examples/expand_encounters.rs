//! Preserve existing rewards and appearances while adding explicit creature bindings.
use asset_cache::{
    area, area_loot, area_objective, area_presentation, area_shop, bundle::ExplorationBundle,
};
use std::path::{Path, PathBuf};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() < 10
        || (args.len() - 6) % 4 != 0
        || args.len() > 6 + 4 * world_core::area::MAX_ACTORS
    {
        return Err("expand_encounters BUNDLE BEFORE_AREA AFTER_AREA BEFORE_PREFIX EXCLUSIVE_PRIVATE_PREFIX CREATURE_REGISTRY [NEW_ID MODEL_FINGERPRINT SCALE YAW]...; use hume|hume-alternate|hume-hostile|authored-book for an explicit temporary appearance".into());
    }
    let file = |prefix: &str, extension: &str| PathBuf::from(format!("{prefix}.{extension}"));
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let before = area::read(Path::new(&args[1]))?;
    let after = area::read(Path::new(&args[2]))?;
    let parent = Path::new(&args[4])
        .parent()
        .ok_or("Missing output directory")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
        || std::env::var_os("FFXI_DATA_DIR")
            .and_then(|p| std::fs::canonicalize(p).ok())
            .is_some_and(|p| parent.starts_with(p))
    {
        return Err("Sidecar output must be private, outside Git and owned installation".into());
    }
    for ext in ["objective", "loot", "shop", "presentation"] {
        if file(&args[4], ext).exists() {
            return Err("Outputs must be exclusive new files".into());
        }
    }
    let objective = area_objective::read(&file(&args[3], "objective"), &before)?;
    let loot = area_loot::read(&file(&args[3], "loot"), &before)?;
    let shop = area_shop::read(&file(&args[3], "shop"), &before)?;
    let previous = area_presentation::read(&file(&args[3], "presentation"), &before)?;
    let next_loot = loot.rebind(&after)?;
    let next_shop = shop.rebind(&after)?;
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    world_host::population_migration::Change {
        before: &before,
        after: &after,
        collision: &world,
        objective: Some(&objective),
        loot: Some(&loot),
        shop: Some(&shop),
        expansion: after
            .actors()
            .iter()
            .any(|a| before.actor(a.id).is_none() && a.role == world_core::area::Role::Hostile)
            .then_some(world_host::population_migration::Expansion::Loot {
                loot: &next_loot,
                shop: Some(&next_shop),
            }),
    }
    .validate()?;
    let mut bindings = previous.bindings().to_vec();
    for row in args[6..].as_chunks::<4>().0 {
        let id = u32::from_str_radix(row[0].strip_prefix("0x").unwrap_or(&row[0]), 16)
            .map_err(|_| "Invalid actor ID")?;
        if before.actor(id).is_some() {
            return Err("Existing appearances must remain exact".into());
        }
        let kind = match row[1].as_str() {
            "hume" => area_presentation::Kind::BundledHume,
            "hume-alternate" => area_presentation::Kind::BundledHumeAlternate,
            "hume-hostile" => area_presentation::Kind::BundledHumeHostile,
            "authored-book" => area_presentation::Kind::AuthoredBook,
            _ => area_presentation::Kind::RegisteredCreature,
        };
        bindings.push(area_presentation::Binding {
            id,
            kind,
            model: if kind == area_presentation::Kind::RegisteredCreature {
                u64::from_str_radix(&row[1], 16).map_err(|_| "Invalid model fingerprint")?
            } else {
                0
            },
            scale: row[2].parse().map_err(|_| "Invalid scale")?,
            yaw: row[3].parse().map_err(|_| "Invalid yaw")?,
        });
    }
    let needs_hume = bindings.iter().any(|b| {
        matches!(
            b.kind,
            area_presentation::Kind::BundledHume
                | area_presentation::Kind::BundledHumeAlternate
                | area_presentation::Kind::BundledHumeHostile
        )
    });
    let presentation = area_presentation::Definition::new_with_hume(
        &after,
        previous.creature(),
        if needs_hume {
            bundle.character.identity()?
        } else {
            0
        },
        bindings,
    )?;
    let registry = asset_cache::creature_registry::Registry::read(Path::new(&args[5]))?;
    presentation.validate_registry(
        &after,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        &registry,
    )?;
    area_objective::write(&file(&args[4], "objective"), &objective.rebind(&after)?)?;
    area_loot::write(&file(&args[4], "loot"), &next_loot)?;
    area_shop::write(&file(&args[4], "shop"), &next_shop)?;
    area_presentation::write(&file(&args[4], "presentation"), &presentation)?;
    println!("PASS expansion population={:016x} presentation={:016x}; previous reward/service/appearance values exact", after.identity(), presentation.identity());
    Ok(())
}
