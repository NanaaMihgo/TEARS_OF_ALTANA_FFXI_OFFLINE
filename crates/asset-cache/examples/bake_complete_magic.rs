//! Append all 72 remaining family scrolls to the verified v62 Port supplier.
use std::{fs, path::Path};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("bake_complete_magic V62_CANDIDATE NEW_SHOP_STAGE".into());
    }
    let source = Path::new(&args[0]);
    let stage = Path::new(&args[1]);
    let area = asset_cache::area::read(&source.join("port-sandoria-clouds.area"))?;
    let before = asset_cache::area_shop::read(&source.join("ranged-gear.shop"), &area)?;
    if before.offers().len() != 79 {
        return Err("Expected v62 Port supplier with 79 offers".into());
    }
    let after = world_core::complete_magic::extend_shop(&area, &before)?;
    if after.offers().len() != 151
        || u32::from_le_bytes(after.encode()[8..12].try_into().unwrap()) != 44
    {
        return Err("Expected revision44 / 151 offers".into());
    }
    world_core::ranged_gear::validate_sources(&[&after])?;
    fs::create_dir(stage).map_err(|e| e.to_string())?;
    asset_cache::area_shop::write(&stage.join("ranged-gear.shop"), &after)?;
    println!("PASS complete spell families: 72 paid scrolls; Port revision44/151 offers");
    Ok(())
}
