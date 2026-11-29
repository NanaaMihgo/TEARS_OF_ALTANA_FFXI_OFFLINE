//! Reuse already converted owned spell assets across explicit area caches.
//! Optional --character also carries the shared player/font across new areas.
//! No world content, actor bindings, scripts or source activation is inferred.
use asset_cache::bundle::ExplorationBundle;
use std::path::Path;
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let character = args.first().is_some_and(|s| s == "--character");
    if character {
        args.remove(0);
    }
    if args.len() != 3 {
        return Err(
            "add_cached_spell_visuals [--character] <area bundle> <spell reference bundle> <NEW private output>"
                .into(),
        );
    }
    let mut area = ExplorationBundle::read(Path::new(&args[0]))?;
    if area.cure_visuals.is_some() || area.stone_visuals.is_some() {
        return Err("Area already has a spell presentation; refuse replacement".into());
    }
    let spells = ExplorationBundle::read(Path::new(&args[1]))?;
    area.cure_visuals = Some(spells.cure_visuals.ok_or("Reference has no Cure visuals")?);
    area.stone_visuals = Some(
        spells
            .stone_visuals
            .ok_or("Reference has no Stone visuals")?,
    );
    if character {
        area.character = spells.character;
        area.font = spells.font;
    }
    let output = Path::new(&args[2]);
    let parent = output
        .parent()
        .ok_or("Output needs a parent")?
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
    {
        return Err("Output must be outside repository and owned installation".into());
    }
    area.write(output)?;
    let checked = ExplorationBundle::read(output)?;
    if checked.zone != area.zone
        || checked.terrain != area.terrain
        || checked.visual != area.visual
        || checked.sky != area.sky
        || checked.water != area.water
        || checked.world_effects != area.world_effects
        || checked.cure_visuals != area.cure_visuals
        || checked.stone_visuals != area.stone_visuals
        || checked.font != area.font
        || checked.music != area.music
        || checked.character.identity()? != area.character.identity()?
    {
        return Err("Published area differs from its converted content".into());
    }
    println!("PASS scene={:016x} spell_reference_scene={:016x} shared_character={character} exact_terrain_visuals_preserved=true source_reads=false; copied checked cached Cure/Stone layers, authored host-phase mapping",area.zone,spells.zone);
    Ok(())
}
