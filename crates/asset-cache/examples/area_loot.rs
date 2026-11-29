//! Explicit loot authoring from an existing area and selected owned item records.
//! This prepares a definition; it does not activate rewards in gameplay yet.
use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use world_core::area_loot::{Definition, Drop, Material};
const PLAN_LIMIT: usize = 32768;
fn number(s: &str) -> Result<u32, String> {
    if let Some(hex) = s.strip_prefix("0x") {
        u32::from_str_radix(hex, 16)
    } else {
        s.parse()
    }
    .map_err(|e| format!("Invalid loot ID: {e}"))
}
fn parse_plan(bytes: &[u8]) -> Result<Vec<Drop>, String> {
    if bytes.len() > PLAN_LIMIT {
        return Err("Loot plan exceeds bounds.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Loot plan must be UTF-8.")?;
    let mut result = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 3 || result.len() == world_core::area::MAX_ACTORS {
            return Err(
                "Loot plan rows must be <actor ID> <item ID> <count>, within actor bounds.".into(),
            );
        }
        result.push(Drop {
            actor: number(fields[0])?,
            material: Material::decode(number(fields[1])?)?,
            count: fields[2]
                .parse()
                .map_err(|e| format!("Invalid loot count: {e}"))?,
        });
    }
    Ok(result)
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
        return Err("Loot output must be outside repository and owned installation.".into());
    }
    Ok(parent)
}
fn verify_items(def: &Definition, root: &Path) -> Result<(), String> {
    let items: BTreeSet<_> = def.offers().iter().map(|d| d.material as u32).collect();
    for id in items {
        let material = Material::decode(id)?;
        if matches!(material, Material::Sleepshroom | Material::CoeurlMeat) {
            let r = formats::usable_item::UsableItemRecord::read_owned(root, id)
                .map_err(|e| e.to_string())?;
            if r.name_bytes != material.label().as_bytes() || r.japanese_name_bytes.is_empty() {
                return Err("Sleepshroom differs from owned usable text".into());
            }
            println!("owned_item={id} localized_identity_match=true");
            continue;
        }
        let record = formats::general_item::GeneralItemRecord::read_owned(root, id)
            .map_err(|e| e.to_string())?;
        if record.name_bytes != material.label().as_bytes()
            || record.japanese_name_bytes.is_empty()
            || record.description_bytes.is_empty()
            || record.japanese_description_bytes.is_empty()
        {
            return Err("Authored material differs from checked owned item identity.".into());
        }
        println!(
            "owned_item={id} name={} localized_metadata_match=true",
            material.label()
        );
    }
    Ok(())
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("bake") if args.len() == 4 => {
            let root = std::env::var_os("FFXI_DATA_DIR").ok_or("Loot bake requires FFXI_DATA_DIR for owned item comparison.")?;
            let area = asset_cache::area::read(Path::new(&args[1]))?;
            let mut bytes = Vec::new();
            File::open(&args[2]).map_err(|e| e.to_string())?.take(PLAN_LIMIT as u64 + 1)
                .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            let def = Definition::new(&area, parse_plan(&bytes)?)?;
            verify_items(&def, Path::new(&root))?;
            let out = Path::new(&args[3]);
            private_parent(out)?;
            asset_cache::area_loot::write(out, &def)?;
            println!("PASS authored_loot={:016x} population={:016x} offers={} bytes={}; definition only, no runtime grants", def.identity(), def.population(), def.offers().len(), def.encode().len());
            Ok(())
        }
        Some("rebind") if args.len() == 5 => {
            let before=asset_cache::area::read(Path::new(&args[1]))?;
            let after=asset_cache::area::read(Path::new(&args[2]))?;
            before.validate_extension(&after)?;
            let prior=asset_cache::area_loot::read(Path::new(&args[3]),&before)?;
            let next=prior.rebind(&after)?;
            let out=Path::new(&args[4]);private_parent(out)?;
            asset_cache::area_loot::write(out,&next)?;
            println!("PASS rebound loot population={:016x}; {} prior offers preserved",after.identity(),next.offers().len());
            Ok(())
        }
        Some("check") if args.len() == 3 => {
            let area = asset_cache::area::read(Path::new(&args[1]))?;
            let def = asset_cache::area_loot::read(Path::new(&args[2]), &area)?;
            for offer in def.offers() { println!("actor={:#010x} item={} count={}", offer.actor, offer.material as u32, offer.count); }
            println!("PASS authored_loot={:016x} population={:016x} offers={} bytes={}; no source reads required", def.identity(), def.population(), def.offers().len(), def.encode().len());
            Ok(())
        }
        _ => Err("Usage: area_loot bake <population> <private plan> <NEW private loot> | check <population> <loot> | rebind <before-area> <after-area> <before-loot> <NEW private loot>".into()),
    }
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
    fn plan_is_bounded_explicit_and_keeps_actors_separate_from_items() {
        let rows = parse_plan(b"# Authored\n0x106e00b 922 1 # wing\n0x106e00c 891 2\n").unwrap();
        assert_eq!(
            rows[0],
            Drop {
                actor: 0x106e00b,
                material: Material::BatWing,
                count: 1
            }
        );
        assert_eq!(rows[1].material, Material::BatFang);
        for bad in [
            b"actor BatWing 1".as_slice(),
            b"1 923 1",
            b"1 922 -1",
            b"1 922 65536",
            b"1 922",
            b"1 922 1 extra",
            &[255],
        ] {
            assert!(parse_plan(bad).is_err());
        }
        assert!(parse_plan(&vec![b' '; PLAN_LIMIT + 1]).is_err());
        assert!(parse_plan(
            "17 922 1\n"
                .repeat(world_core::area::MAX_ACTORS + 1)
                .as_bytes()
        )
        .is_err());
    }
}
