//! Rebind unchanged gameplay sidecars to an explicitly extended population.
use asset_cache::{
    area, area_loot, area_objective,
    area_presentation::{self, Binding, Kind},
    area_shop,
};
use std::path::{Path, PathBuf};

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 && args.len() != 5 {
        return Err("rebind_population_sidecars BEFORE.area AFTER.area BEFORE_PREFIX EXCLUSIVE_OUTPUT_PREFIX [EXTENDED_PRESENTATION]".into());
    }
    let before = area::read(Path::new(&args[0]))?;
    let after = area::read(Path::new(&args[1]))?;
    before.validate_extension(&after)?;
    let old = PathBuf::from(&args[2]);
    let new = PathBuf::from(&args[3]);
    let path = |prefix: &Path, ext: &str| PathBuf::from(format!("{}.{}", prefix.display(), ext));
    let mut rebound = Vec::new();
    let source = path(&old, "objective");
    if source.is_file() {
        let next = area_objective::read(&source, &before)?.rebind(&after)?;
        area_objective::write(&path(&new, "objective"), &next)?;
        rebound.push("objective");
    }
    let source = path(&old, "loot");
    if source.is_file() {
        let next = area_loot::read(&source, &before)?.rebind(&after)?;
        area_loot::write(&path(&new, "loot"), &next)?;
        rebound.push("loot");
    }
    let source = path(&old, "shop");
    if source.is_file() {
        let next = area_shop::read(&source, &before)?.rebind(&after)?;
        area_shop::write(&path(&new, "shop"), &next)?;
        rebound.push("shop");
    }
    let source = args
        .get(4)
        .map_or_else(|| path(&old, "presentation"), PathBuf::from);
    if args.len() == 5 {
        let visual = area_presentation::read(&source, &after)?;
        area_presentation::write(&path(&new, "presentation"), &visual)?;
        rebound.push("presentation");
        println!(
            "PASS rebound unchanged sidecars [{}] for {:016x} -> {:016x}",
            rebound.join(", "),
            before.identity(),
            after.identity()
        );
        return Ok(());
    }
    let visual = area_presentation::read(&source, &before)?;
    let added = after
        .actors()
        .iter()
        .filter(|actor| before.actor(actor.id).is_none())
        .map(|actor| match actor.role {
            world_core::area::Role::Interactable => Ok(Binding {
                id: actor.id,
                kind: Kind::LandscapeAnchor,
                model: 0,
                scale: 1.,
                yaw: 0.,
            }),
            world_core::area::Role::Hostile => {
                Err("New hostile actors need an explicitly selected presentation rig".to_string())
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let next = visual.extend(&before, &after, &added)?;
    area_presentation::write(&path(&new, "presentation"), &next)?;
    rebound.push("presentation");
    println!(
        "PASS rebound unchanged sidecars [{}] for {:016x} -> {:016x}",
        rebound.join(", "),
        before.identity(),
        after.identity()
    );
    Ok(())
}
