//! Append paid Flash to the verified private v50 Mhaura supplier.
use std::{fs, path::Path};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("bake_rankten_flash <verified v50 candidate> <new shop stage>".into());
    }
    let source = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let stage = Path::new(&args[1]);
    fs::create_dir(stage).map_err(|e| e.to_string())?;

    let area_path = source.join("mhaura-clouds.area");
    let area = asset_cache::area::read(&area_path)?;
    let old_shop = asset_cache::area_shop::read(&source.join("mhaura-control-magic.shop"), &area)?;
    let old_header = old_shop.encode();
    if u32::from_le_bytes(old_header[8..12].try_into().unwrap()) != 37
        || old_shop.offers().len() != 53
    {
        return Err("Source must contain the verified v50 Mhaura revision37/53 supplier".into());
    }
    let entry = world_core::control_magic::entry(world_core::spellbook::Spell::Flash);
    if old_shop.offer(entry.definition.scroll.item()).is_some() {
        return Err("Source already offers Flash".into());
    }
    let mut offers = old_shop.offers().to_vec();
    offers.push(world_core::area_shop::Offer {
        item: entry.definition.scroll.item(),
        buy: entry.buy,
        sell: 0,
    });
    let shop = world_core::area_shop::Definition::new(&area, old_shop.actor(), offers)?;
    let new_header = shop.encode();
    if u32::from_le_bytes(new_header[8..12].try_into().unwrap()) != 38 || shop.offers().len() != 54
    {
        return Err("Flash supplier did not produce revision38/54 stock".into());
    }
    world_core::control_magic::validate_supplier(&shop)?;
    if !world_core::control_magic::validate_sources(&[&shop])? {
        return Err("Flash is not reachable from the Mhaura supplier".into());
    }
    asset_cache::area_shop::write(&stage.join("mhaura-control-magic.shop"), &shop)?;
    let southern_area = asset_cache::area::read(&source.join("southern-sandoria-clouds.area"))?;
    let prior_southern =
        asset_cache::area_shop::read(&source.join("southern-stat-gear.shop"), &southern_area)?;
    if prior_southern.offers().len() != 52 {
        return Err("Source must retain the v50 Southern 52-offer stock".into());
    }
    let southern_shop = world_core::area_shop::Definition::new(
        &southern_area,
        prior_southern.actor(),
        prior_southern.offers().to_vec(),
    )?;
    let southern_path = stage.join("southern-stoneskin.shop");
    asset_cache::area_shop::write(&southern_path, &southern_shop)?;
    let southern = fs::read(southern_path).map_err(|e| e.to_string())?;
    if southern.len() < 14
        || &southern[..8] != b"FFXISHOP"
        || u32::from_le_bytes(southern[8..12].try_into().unwrap()) != 25
        || u16::from_le_bytes(southern[12..14].try_into().unwrap()) != 52
    {
        return Err("Source must retain the v50 Southern revision25/52 supplier".into());
    }
    println!(
        "PASS Mhaura Flash source: revision38/54 offers, authored price {} gil; Southern v50 52-offer stock rebound to current rules",
        entry.buy
    );
    Ok(())
}
