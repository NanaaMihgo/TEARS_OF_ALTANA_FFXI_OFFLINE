//! Build the private rank-ten Celestina and Southern recovery shops.
//!
//! The full `bake_control_magic` example additionally audits spell and item
//! metadata against an owned retail install. This helper is for rebuilding the
//! candidate sidecars when that install is not mounted; catalog identities,
//! authored offline offer prices, and actor binding come from game sources.
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err("bake_rankten_supplier <candidate area directory> <existing Southern shop> <new output directory>".into());
    }
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let southern_source = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = Path::new(&args[2]);
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let area = asset_cache::area::read(&base.join("mhaura-clouds.area"))?;
    let shop = world_core::area_shop::Definition::new(
        &area,
        world_core::support_magic::SUPPLIER,
        world_core::control_magic::catalog()
            .iter()
            .chain(world_core::support_magic::catalog())
            .chain(world_core::party_magic::catalog())
            .chain(
                [
                    world_core::spellbook::Spell::Banish,
                    world_core::spellbook::Spell::BanishII,
                    world_core::spellbook::Spell::BanishIII,
                    world_core::spellbook::Spell::Banishga,
                    world_core::spellbook::Spell::BanishgaII,
                ]
                .map(world_core::additional_magic::banish_entry),
            )
            .chain(std::iter::once(world_core::additional_magic::holy_entry()))
            .chain(std::iter::once(world_core::additional_magic::esuna_entry()))
            .chain(std::iter::once(
                world_core::additional_magic::sacrifice_entry(),
            ))
            .chain(std::iter::once(
                world_core::additional_magic::status_recovery_entry(
                    world_core::spellbook::Spell::Erase,
                ),
            ))
            .filter(|e| e.buy > 0)
            .map(|e| world_core::area_shop::Offer {
                item: e.definition.scroll.item(),
                buy: e.buy,
                sell: 0,
            })
            .collect(),
    )?;
    world_core::control_magic::validate_supplier(&shop)?;
    world_core::support_magic::validate_sources(&[&shop])?;
    if !world_core::support_magic::validate_aquaveil_sources(&[&shop])? {
        return Err("Aquaveil source validation did not accept Celestina stock".into());
    }
    world_core::party_magic::validate_sources(&[&shop])?;
    if !world_core::additional_magic::validate_banish_sources(&[&shop])? {
        return Err("Banish scroll source validation did not accept the Celestina stock".into());
    }
    if !world_core::additional_magic::validate_holy_sources(&[&shop])? {
        return Err("Holy scroll source validation did not accept the Celestina stock".into());
    }
    if !world_core::additional_magic::validate_esuna_sources(&[&shop])? {
        return Err("Esuna scroll source validation did not accept the Celestina stock".into());
    }
    if !world_core::additional_magic::validate_sacrifice_sources(&[&shop])? {
        return Err("Sacrifice scroll source validation did not accept the Celestina stock".into());
    }
    asset_cache::area_shop::write(&out.join("mhaura-control-magic.shop"), &shop)?;
    let southern_area = asset_cache::area::read(&base.join("southern-sandoria-clouds.area"))?;
    let southern_prior = asset_cache::area_shop::read(&southern_source, &southern_area)?;
    if southern_prior.actor() != world_core::additional_magic::SUPPLIER {
        return Err(format!(
            "Southern shop actor differs: actor {}, expected {}",
            southern_prior.actor(),
            world_core::additional_magic::SUPPLIER
        ));
    }
    let mut southern_offers = southern_prior.offers().to_vec();
    for offer in [
        world_core::stoneskin::offer(),
        world_core::additional_magic::status_recovery_offer(world_core::spellbook::Spell::Stona),
        world_core::additional_magic::status_recovery_offer(world_core::spellbook::Spell::Viruna),
        world_core::additional_magic::cursna_offer(),
    ]
    .into_iter()
    .chain(world_core::medicine::DAMAGE_ITEMS.map(world_core::medicine::remedy_offer))
    {
        if let Some(existing) = southern_prior.offer(offer.item) {
            if existing != offer {
                return Err(format!(
                    "Southern offer {:?} differs from the authored source",
                    offer.item
                ));
            }
        } else {
            southern_offers.push(offer);
        }
    }
    let southern = world_core::area_shop::Definition::new(
        &southern_area,
        southern_prior.actor(),
        southern_offers,
    )?;
    if !world_core::stoneskin::validate_sources(&[&shop, &southern])? {
        return Err("Stoneskin source validation did not accept the combined shops".into());
    }
    if !world_core::additional_magic::validate_status_recovery_campaign_sources(&[
        &shop, &southern,
    ])? {
        return Err("Stona/Viruna/Erase sources did not accept the combined shops".into());
    }
    if !world_core::additional_magic::validate_cursna_sources(&[&shop, &southern])? {
        return Err("Cursna source did not accept the combined shops".into());
    }
    if !world_core::medicine::validate_remedy_sources(&[&southern])? {
        return Err("Remedy source validation did not accept the Southern stock".into());
    }
    asset_cache::area_shop::write(&out.join("southern-stoneskin.shop"), &southern)?;
    println!(
        "PASS {} Celestina offers and {} Southern offers including recovery scrolls and Holy Water; output {}",
        shop.offers().len(),
        southern.offers().len(),
        out.display()
    );
    Ok(())
}
