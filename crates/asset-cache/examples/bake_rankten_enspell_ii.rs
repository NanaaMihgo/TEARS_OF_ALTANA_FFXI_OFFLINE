//! Append the six provisional Enspell II scrolls to the verified v54 supplier.
use std::{fs, path::Path};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("bake_rankten_enspell_ii <verified v54 candidate> <new shop stage>".into());
    }
    let source = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let stage = Path::new(&args[1]);
    fs::create_dir(stage).map_err(|e| e.to_string())?;

    let area = asset_cache::area::read(&source.join("mhaura-clouds.area"))?;
    let prior = asset_cache::area_shop::read(&source.join("mhaura-control-magic.shop"), &area)?;
    let prior_header = prior.encode();
    if u32::from_le_bytes(prior_header[8..12].try_into().unwrap()) != 39
        || prior.offers().len() != 60
        || prior.actor() != world_core::support_magic::SUPPLIER
    {
        return Err("Source must contain the verified v54 Mhaura revision39/60 supplier".into());
    }

    let mut offers = prior.offers().to_vec();
    for spell in &world_core::spellbook::Spell::ENSPELL_NEW[6..] {
        let entry = world_core::support_magic::entry(*spell);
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
    if u32::from_le_bytes(header[8..12].try_into().unwrap()) != 40 || shop.offers().len() != 66 {
        return Err("Enspell II supplier did not produce revision40/66 stock".into());
    }
    world_core::support_magic::validate_sources(&[&shop])?;
    world_core::control_magic::validate_supplier(&shop)?;
    if !world_core::control_magic::validate_sources(&[&shop])? {
        return Err("Control-magic acquisition validation rejected Celestina stock".into());
    }
    world_core::party_magic::validate_sources(&[&shop])?;
    asset_cache::area_shop::write(&stage.join("mhaura-control-magic.shop"), &shop)?;
    println!(
        "PASS Mhaura Enspell II source: revision40/66 offers; provisional scroll IDs; authored stacking policy"
    );
    Ok(())
}
