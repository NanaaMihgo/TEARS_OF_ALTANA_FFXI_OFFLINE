//! Append the six Enspell I scrolls to the verified private v52 supplier.
use std::{fs, path::Path};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("bake_rankten_enspell <verified v52 candidate> <new shop stage>".into());
    }
    let source = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let stage = Path::new(&args[1]);
    fs::create_dir(stage).map_err(|e| e.to_string())?;

    let area = asset_cache::area::read(&source.join("mhaura-clouds.area"))?;
    let prior = asset_cache::area_shop::read(&source.join("mhaura-control-magic.shop"), &area)?;
    let prior_header = prior.encode();
    if u32::from_le_bytes(prior_header[8..12].try_into().unwrap()) != 38
        || prior.offers().len() != 54
        || prior.actor() != world_core::support_magic::SUPPLIER
    {
        return Err("Source must contain the verified v51 Mhaura revision38/54 supplier".into());
    }

    let mut offers = prior.offers().to_vec();
    for entry in world_core::support_magic::catalog()
        .iter()
        .filter(|entry| entry.definition.effect == world_core::spellbook::Effect::Enspell)
    {
        let item = entry.definition.scroll.item();
        if prior.offer(item).is_some() {
            return Err(format!("Source already offers {}", entry.definition.label));
        }
        offers.push(world_core::area_shop::Offer {
            item,
            buy: entry.buy,
            sell: 0,
        });
    }
    let shop = world_core::area_shop::Definition::new(&area, prior.actor(), offers)?;
    let header = shop.encode();
    if u32::from_le_bytes(header[8..12].try_into().unwrap()) != 39 || shop.offers().len() != 60 {
        return Err("Enspell supplier did not produce revision39/60 stock".into());
    }
    world_core::support_magic::validate_sources(&[&shop])?;
    world_core::control_magic::validate_supplier(&shop)?;
    if !world_core::control_magic::validate_sources(&[&shop])? {
        return Err("Control-magic acquisition validation rejected Celestina stock".into());
    }
    world_core::party_magic::validate_sources(&[&shop])?;
    asset_cache::area_shop::write(&stage.join("mhaura-control-magic.shop"), &shop)?;
    println!(
        "PASS Mhaura Enspell source: revision39/60 offers, six new scrolls at {} gil",
        world_core::support_magic::catalog()
            .iter()
            .find(|entry| entry.definition.effect == world_core::spellbook::Effect::Enspell)
            .map(|entry| entry.buy)
            .unwrap_or_default()
    );
    Ok(())
}
