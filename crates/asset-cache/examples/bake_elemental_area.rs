//! Append all 18 elemental area scrolls to the verified v61 Port supplier.
use std::{fs, path::Path};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("bake_elemental_area V61_CANDIDATE NEW_SHOP_STAGE".into());
    }
    let source = Path::new(&args[0]);
    let stage = Path::new(&args[1]);
    let area = asset_cache::area::read(&source.join("port-sandoria-clouds.area"))?;
    let before = asset_cache::area_shop::read(&source.join("ranged-gear.shop"), &area)?;
    if before.offers().len() != 61 {
        return Err("Expected v61 Port supplier with 61 offers".into());
    }
    let after = world_core::elemental_area_magic::extend_shop(&area, &before)?;
    if after.offers().len() != 79
        || u32::from_le_bytes(after.encode()[8..12].try_into().unwrap()) != 43
    {
        return Err("Expected revision43 / 79 offers".into());
    }
    world_core::ranged_gear::validate_sources(&[&after])?;
    fs::create_dir(stage).map_err(|e| e.to_string())?;
    asset_cache::area_shop::write(&stage.join("ranged-gear.shop"), &after)?;
    println!("PASS complete elemental area family: 18 paid scrolls; Port revision43/79 offers");
    Ok(())
}
