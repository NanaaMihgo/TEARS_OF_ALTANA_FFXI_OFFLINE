//! Owned Instant Warp identity and additive offline supply; new private metadata
//! only. Keeps every existing scroll, price, population and cache immutable.
use std::path::Path;
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("bake_item_use STARS_PREVIEW NEW_PRIVATE_STAGE; FFXI_DATA_DIR required".into());
    }
    let owned =
        std::fs::canonicalize(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
            .map_err(|e| e.to_string())?;
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = Path::new(&args[1]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&owned)
        || parent.starts_with(&repo) && !parent.starts_with(repo.join("target"))
    {
        return Err("Use an exclusive private metadata cache outside tracked/owned sources".into());
    }
    let record = formats::usable_item::UsableItemRecord::read_owned(&owned, 4181)
        .map_err(|e| e.to_string())?;
    if record.name_bytes != b"Instant Warp"
        || record.japanese_name_bytes.is_empty()
        || record.description_bytes.is_empty()
    {
        return Err("Owned Instant Warp identity differs".into());
    }
    let area = asset_cache::area::read(&base.join("port-sandoria-clouds.area"))?;
    let before = asset_cache::area_shop::read(&base.join("port-sandoria-party-magic.shop"), &area)?;
    if area.binding().area_ordinal != 232 || before.actor() != world_core::item_use::SUPPLIER {
        return Err("Wrong supply area/actor".into());
    }
    let mut offers = before.offers().to_vec();
    offers.push(world_core::area_shop::Offer {
        item: world_core::inventory::Item::InstantWarp,
        buy: world_core::item_use::WARP_PRICE,
        sell: 0,
    });
    let next = world_core::area_shop::Definition::new(&area, before.actor(), offers)?;
    world_core::area_shop::Binding::new(&before).extend(&before, &next)?;
    world_core::item_use::validate_supply(&next)?;
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    asset_cache::area_shop::write(&out.join("port-sandoria-item-use.shop"), &next)?;
    for (name, source) in [
        ("item-use.rules", world_core::item_use::SOURCE),
        ("item-use-supply.rules", world_core::item_use::SUPPLY_SOURCE),
        (
            "stars-transport.rules",
            world_core::limit_break::stars::transport::SOURCE,
        ),
    ] {
        std::fs::write(out.join(name), source).map_err(|e| e.to_string())?;
    }
    for name in [
        "stars.rules",
        "stars-world.rules",
        "steal.rules",
        "maat.rules",
        "special-abilities.rules",
    ] {
        std::fs::copy(base.join(name), out.join(name)).map_err(|e| e.to_string())?;
    }
    let mut lines = Vec::new();
    for line in std::fs::read_to_string(base.join("world-stars.areas"))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line == "FFXI_AREAS_V1" || line.is_empty() || line.starts_with('#') {
            lines.push(line.to_string());
            continue;
        }
        let mut fields = line.split('\t').map(String::from).collect::<Vec<_>>();
        for field in &mut fields[1..] {
            if field != "-" {
                *field = base.join(&*field).to_str().ok_or("UTF8 path")?.into();
            }
        }
        if fields[0] == "Port San d'Oria" {
            fields[6] = "port-sandoria-item-use.shop".into();
        }
        lines.push(fields.join("\t"));
    }
    std::fs::write(out.join("world-item-use.areas"), lines.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    std::fs::copy(
        base.join("stars.connections"),
        out.join("stars.connections"),
    )
    .map_err(|e| e.to_string())?;
    println!("PASS owned Instant Warp4181; explicit offline Fontoumant100gil/no-resale source; preserved all{} old offers,{} new total; private stage {}; no profiles or shared inodes changed",before.offers().len(),next.offers().len(),out.display());
    Ok(())
}
