//! Bake an explicit authored supply service; owned materials are checked by ID.
use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use world_core::{
    area_shop::{Definition, Offer},
    inventory::Item,
};
const PLAN_LIMIT: usize = 32768;
fn number(s: &str) -> Result<u32, String> {
    if let Some(s) = s.strip_prefix("0x") {
        u32::from_str_radix(s, 16)
    } else {
        s.parse()
    }
    .map_err(|e| format!("Invalid shop number: {e}"))
}
fn parse_plan(b: &[u8]) -> Result<(u32, Vec<Offer>), String> {
    if b.len() > PLAN_LIMIT {
        return Err("Shop plan exceeds bounds.".into());
    }
    let text = std::str::from_utf8(b).map_err(|_| "Shop plan must be UTF-8.")?;
    let mut actor = None;
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() == 2 && f[0] == "actor" && actor.is_none() {
            actor = Some(number(f[1])?);
            continue;
        }
        if actor.is_none() || f.len() != 3 || rows.len() == world_core::area_shop::MAX_OFFERS {
            return Err(
                "Plan: actor <ID>, then <item ID> <buy price or 0> <sell price or 0>.".into(),
            );
        }
        let item = Item::decode(number(f[0])?)?;
        if !world_core::midgame::is_weapon(item)
            && !matches!(
                item,
                Item::TrainingSalve
                    | Item::YagudoFeather
                    | Item::RockSalt
                    | Item::CrystalBass
                    | Item::CoeurlMeat
                    | Item::BlackTigerFang
                    | Item::TigerHide
                    | Item::BatWing
                    | Item::BatFang
                    | Item::RabbitHide
                    | Item::BombAsh
                    | Item::BirdFeather
                    | Item::Sleepshroom
                    | Item::InsectWing
                    | Item::LizardSkin
                    | Item::LizardTail
                    | Item::AnimalGlue
                    | Item::BronzeKnife
                    | Item::BronzeSword
                    | Item::AshStaff
                    | Item::Pickaxe
            )
        {
            return Err(
                "This baker supports authored salves, checked materials, Pickaxes and the three verified weapon upgrades.".into(),
            );
        }
        rows.push(Offer {
            item,
            buy: number(f[1])?,
            sell: number(f[2])?,
        });
    }
    Ok((actor.ok_or("Missing explicit shop actor.")?, rows))
}
fn private_parent(path: &Path) -> Result<PathBuf, String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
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
        return Err("Shop output must be outside repository and owned installation.".into());
    }
    Ok(parent)
}

fn verify_weapons(def: &Definition) -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    let weapons: Vec<_> = def
        .offers()
        .iter()
        .filter_map(|o| world_core::equipment::definition(o.item))
        .collect();
    if weapons.is_empty() {
        return Ok(());
    }
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("Weapon shop bake requires owned data.")?;
    let root = Path::new(&root);
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    for weapon in weapons {
        let read = |slot| -> Result<Vec<u8>, String> {
            let entry = tables.resolve(slot).ok_or("Missing owned weapon table")?;
            let mut file = File::open(formats::ftable::FileTables::path_for(root, &entry))
                .map_err(|e| e.to_string())?;
            if file.metadata().map_err(|e| e.to_string())?.len()
                != 6656 * formats::weapon::RECORD_SIZE as u64
            {
                return Err("Unexpected owned weapon table extent".into());
            }
            file.seek(SeekFrom::Start(
                u64::from(weapon.item as u32 - 16384) * formats::weapon::RECORD_SIZE as u64,
            ))
            .map_err(|e| e.to_string())?;
            let mut b = vec![0; formats::weapon::RECORD_SIZE];
            file.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(b)
        };
        if world_core::midgame::is_hand_to_hand(weapon.item) {
            let record = formats::weapon::HandToHandRecord::decode_pair(
                &read(75)?,
                &read(6)?,
                weapon.item as u32,
            )
            .map_err(|e| e.to_string())?;
            if record.name_bytes != weapon.item.label().as_bytes()
                || record.damage_bonus != weapon.damage
                || record.delay_bonus != weapon.client_delay
                || record.level_raw != u16::from(weapon.level)
                || record.jobs_raw != weapon.jobs
            {
                return Err("Shop hand-to-hand bonuses differ from checked owned data".into());
            }
            println!(
                "owned_weapon={} additive_metadata_match=true",
                weapon.item as u32
            );
            continue;
        }
        let record =
            formats::weapon::WeaponRecord::decode_pair(&read(75)?, &read(6)?, weapon.item as u32)
                .map_err(|e| e.to_string())?;
        if record.name_bytes != weapon.item.label().as_bytes()
            || record.damage != weapon.damage
            || record.delay != weapon.client_delay
            || record.level_raw != u16::from(weapon.level)
            || record.jobs_raw != weapon.jobs
        {
            return Err("Shop weapon differs from checked owned data".into());
        }
        println!(
            "owned_weapon={} localized_metadata_match=true",
            weapon.item as u32
        );
    }
    Ok(())
}
fn verify_pickaxes(def: &Definition) -> Result<(), String> {
    if !def.offers().iter().any(|o| o.item == Item::Pickaxe) {
        return Ok(());
    }
    let root = std::env::var_os("FFXI_DATA_DIR")
        .ok_or("Pickaxe shop bake requires owned item verification.")?;
    let record = formats::general_item::GeneralItemRecord::read_owned(Path::new(&root), 605)
        .map_err(|e| e.to_string())?;
    if record.name_bytes != Item::Pickaxe.label().as_bytes()
        || record.japanese_name_bytes.is_empty()
        || record.description_bytes.is_empty()
        || record.japanese_description_bytes.is_empty()
    {
        return Err("Pickaxe differs from owned localized identity.".into());
    }
    println!("owned_item=605 localized_metadata_match=true; supply prices authored");
    Ok(())
}
fn verify_crystal(def: &Definition) -> Result<(), String> {
    if !def.offers().iter().any(|o| o.item == Item::CrystalBass) {
        return Ok(());
    }
    let root = std::env::var_os("FFXI_DATA_DIR")
        .ok_or("Crystal Bass requires owned usable-item verification")?;
    let r = formats::usable_item::UsableItemRecord::read_owned(Path::new(&root), 4528)
        .map_err(|e| e.to_string())?;
    if r.name_bytes != Item::CrystalBass.label().as_bytes()
        || r.japanese_name_bytes.is_empty()
        || r.description_bytes.is_empty()
    {
        return Err("Crystal Bass differs from owned localized identity".into());
    }
    println!("owned_item=4528 localized_identity_match=true; stock/price authored, no NPC resale");
    Ok(())
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str){
    Some("rebind") if args.len()==5=>{
        let before=asset_cache::area::read(Path::new(&args[1]))?;
        let shop=asset_cache::area_shop::read(Path::new(&args[2]),&before)?;
        let after=asset_cache::area::read(Path::new(&args[3]))?;
        before.validate_extension(&after)?;
        let next=shop.rebind(&after)?;
        let out=Path::new(&args[4]);private_parent(out)?;
        asset_cache::area_shop::write(out,&next)?;
        println!("PASS shop rebind; actor and all {} offers preserved",next.offers().len());Ok(())},
    Some("bake") if args.len()==4=>{let area=asset_cache::area::read(Path::new(&args[1]))?;let mut b=Vec::new();File::open(&args[2]).map_err(|e|e.to_string())?.take(PLAN_LIMIT as u64+1).read_to_end(&mut b).map_err(|e|e.to_string())?;let (actor,rows)=parse_plan(&b)?;let def=Definition::new(&area,actor,rows)?;
        let materials:BTreeSet<_>=def.offers().iter().filter(|o|matches!(o.item,Item::CoeurlMeat|Item::YagudoFeather|Item::RockSalt|Item::BatWing|Item::BatFang|Item::RabbitHide|Item::BombAsh|Item::BirdFeather|Item::Sleepshroom|Item::InsectWing|Item::LizardSkin|Item::LizardTail|Item::AnimalGlue)).map(|o|o.item as u32).collect();
        if !materials.is_empty(){let root=std::env::var_os("FFXI_DATA_DIR").ok_or("Shop bake requires owned material verification.")?;for id in materials{let material=world_core::area_loot::Material::decode(id)?;if matches!(material,world_core::area_loot::Material::Sleepshroom|world_core::area_loot::Material::CoeurlMeat){let r=formats::usable_item::UsableItemRecord::read_owned(Path::new(&root),id).map_err(|e|e.to_string())?;if r.name_bytes!=material.label().as_bytes()||r.japanese_name_bytes.is_empty(){return Err("Sleepshroom differs from owned usable item".into());}println!("owned_item={id} localized_identity_match=true");continue;}let record=formats::general_item::GeneralItemRecord::read_owned(Path::new(&root),id).map_err(|e|e.to_string())?;if record.name_bytes!=material.label().as_bytes() || record.japanese_name_bytes.is_empty() || record.description_bytes.is_empty() || record.japanese_description_bytes.is_empty(){return Err("Material differs from owned localized identity.".into());}println!("owned_item={id} localized_metadata_match=true");}}
        verify_weapons(&def)?;
        verify_pickaxes(&def)?;
        verify_crystal(&def)?;
        let out=Path::new(&args[3]);private_parent(out)?;asset_cache::area_shop::write(out,&def)?;println!("PASS authored_shop={:016x} population={:016x} actor={:#x} offers={} bytes={}; prices authored, no retail merchant claim",def.identity(),def.population(),def.actor(),def.offers().len(),def.encode().len());Ok(())},
    Some("check") if args.len()==3=>{let area=asset_cache::area::read(Path::new(&args[1]))?;let def=asset_cache::area_shop::read(Path::new(&args[2]),&area)?;for o in def.offers(){println!("item={} buy={} sell={}",o.item as u32,o.buy,o.sell);}println!("PASS authored_shop={:016x} population={:016x} actor={:#x} bytes={}",def.identity(),def.population(),def.actor(),def.encode().len());Ok(())},
    _=>Err("Usage: area_shop bake <population> <private plan> <NEW private shop> | check <population> <shop> | rebind <before population> <before shop> <after population> <NEW private shop>".into())}
}
fn main() {
    if let Err(e) = run() {
        eprintln!("FAIL: {e}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_explicit_plan() {
        assert_eq!(
            parse_plan(b"actor 0x106e25a\n928 0 50\n922 0 10\n2 5 0\n")
                .unwrap()
                .1
                .len(),
            3
        );
        for bad in [
            b"922 0 10".as_slice(),
            b"actor 1\nactor 2\n2 5 0",
            b"actor 1\n1 0 10",
            b"actor 1\n2 -1 0",
        ] {
            assert!(parse_plan(bad).is_err());
        }
        assert!(parse_plan(&vec![0; PLAN_LIMIT + 1]).is_err());
    }
}
