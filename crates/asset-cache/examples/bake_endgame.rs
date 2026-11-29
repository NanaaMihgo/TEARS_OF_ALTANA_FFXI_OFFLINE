//! Data-free terminal endgame stock overlay. Reads the staged catalog and the
//! family/defense shop sidecars it already references, appends the six authored
//! level 70-75 offers through `endgame_gear::extend_shop`, and writes the two
//! version-22 sidecars plus their `endgame-gear.rules` marker beside the catalog.
//! No owned tables, terrain, fonts, profiles or other assets are opened.
use std::{
    collections::BTreeSet,
    io::{Read, Write},
    path::Path,
};
const CATALOG_BYTES: usize = 2 * 1024 * 1024;
const RULES: &str = "endgame-gear.rules";
const WEAPON_SIDECAR: &str = "endgame-gear-weapons.shop";
const ARMOR_SIDECAR: &str = "endgame-gear-armor.shop";

fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err(format!("Metadata exceeds bound: {}", path.display()));
    }
    Ok(bytes)
}

/// The terminal sidecar a supplier's stock is written to. Every other shop keeps
/// its exact predecessor sidecar.
fn sidecar(actor: u32) -> Option<&'static str> {
    if actor == world_core::endgame_gear::WEAPON_SUPPLIER {
        Some(WEAPON_SIDECAR)
    } else if actor == world_core::endgame_gear::ARMOR_SUPPLIER {
        Some(ARMOR_SIDECAR)
    } else {
        None
    }
}

struct Prepared {
    catalog: String,
    files: Vec<(&'static str, Vec<u8>)>,
}

fn prepare(catalog: &Path) -> Result<Prepared, String> {
    world_core::endgame_gear::validate_definition()?;
    world_core::progression_gear::validate_definition()?;
    let catalog = catalog.canonicalize().map_err(|e| e.to_string())?;
    let base = catalog.parent().ok_or("Catalog parent")?;
    let bytes = bounded(&catalog, CATALOG_BYTES)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let mut rows = text.lines();
    if rows.next() != Some("FFXI_AREAS_V1") {
        return Err("Expected area catalog v1".into());
    }
    let mut output = vec!["FFXI_AREAS_V1".to_owned()];
    let mut areas = Vec::new();
    let mut shops = Vec::new();
    let mut old_shops = Vec::new();
    let mut names = BTreeSet::new();
    let mut files = Vec::<(&'static str, Vec<u8>)>::new();
    for row in rows.filter(|r| !r.is_empty() && !r.starts_with('#')) {
        let mut fields = row.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if fields.len() != 8
            || areas.len() == 80
            || !names.insert(fields[0].clone())
            || fields
                .iter()
                .any(|f| f.is_empty() || f.len() > 4096 || f.contains('\0'))
            || fields[1] == "-"
            || fields[2] == "-"
        {
            return Err("Expected unique complete80-area catalog".into());
        }
        let area = asset_cache::area::read(&base.join(&fields[2]))?;
        if fields[6] != "-" {
            let before = asset_cache::area_shop::read(&base.join(&fields[6]), &area)?;
            old_shops.push(before.clone());
            if let Some(name) = sidecar(before.actor()) {
                if files.iter().any(|(existing, _)| *existing == name) {
                    return Err("Duplicate endgame supplier row".into());
                }
                let after = world_core::endgame_gear::extend_shop(&area, &before)?;
                files.push((name, after.encode()));
                fields[6] = name.into();
                shops.push(after);
            } else {
                shops.push(before);
            }
        }
        areas.push(area);
        output.push(fields.join("\t"));
    }
    if areas.len() != 80 {
        return Err("Need all80 unchanged areas".into());
    }
    let predecessor = old_shops.iter().collect::<Vec<_>>();
    if world_core::endgame_gear::validate_sources(&predecessor)?
        || !world_core::progression_gear::validate_sources(&predecessor)?
    {
        return Err("Exact terminal family/defense predecessor stock required".into());
    }
    let sources = shops.iter().collect::<Vec<_>>();
    if !world_core::endgame_gear::validate_sources(&sources)? {
        return Err("Complete authored endgame stock required".into());
    }
    world_core::progression_gear::validate_populations(&areas, &sources)?;
    files.push((RULES, world_core::endgame_gear::SOURCE.as_bytes().to_vec()));
    Ok(Prepared {
        catalog: output.join("\n") + "\n",
        files,
    })
}

fn write_files(base: &Path, files: &[(&str, Vec<u8>)]) -> Result<(), String> {
    if files.iter().any(|(name, _)| base.join(name).exists()) {
        return Err("Endgame sidecar already exists; use a fresh stage".into());
    }
    for (name, bytes) in files {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(base.join(name))
            .and_then(|mut file| file.write_all(bytes))
            .map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 1 {
        return Err(
            "bake_endgame STAGED_CATALOG.areas; writes endgame sidecars beside it; no FFXI_DATA_DIR"
                .into(),
        );
    }
    let catalog = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = catalog.parent().ok_or("Catalog parent")?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = repo
        .join("target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.starts_with(&target) {
        return Err("Refresh a staging catalog under external target only".into());
    }
    let prepared = prepare(&catalog)?;
    write_files(parent, &prepared.files)?;
    // The catalog rewrite is last: a failed prepare or sidecar write leaves the
    // predecessor catalog readable and unchanged.
    let temporary = parent.join("endgame-catalog.partial");
    std::fs::write(&temporary, prepared.catalog.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, &catalog).map_err(|e| e.to_string())?;
    println!("PASS terminal endgame stock overlay {}; weapon 60 -> 62 and armor 62 -> 66 offers at feature revision 22, six authored offers with no grants; no owned tables, terrain, fonts, profiles or other assets read or written. Geometry and gameplay unverified.", catalog.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endgame_baker_rejects_malformed_or_incomplete_catalogs_before_writing() {
        let root = std::env::temp_dir().join(format!("ffxi-endgame-baker-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("world-ranged.areas");
        for text in [
            "",
            "FFXI_AREAS_V2\n",
            "FFXI_AREAS_V1\nname\t-\t-\t-\t-\t-\t-\t-\n",
            "FFXI_AREAS_V1\nname\tfile\tpopulation\n",
        ] {
            std::fs::write(&path, text).unwrap();
            assert!(prepare(&path).is_err());
        }
        std::fs::write(&path, "FFXI_AREAS_V1\n").unwrap();
        assert!(prepare(&path).err().unwrap().contains("all80"));
        std::fs::write(&path, vec![b'x'; CATALOG_BYTES + 1]).unwrap();
        assert!(prepare(&path).err().unwrap().contains("exceeds bound"));
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn endgame_baker_writes_each_sidecar_exclusively_and_never_partially() {
        let root =
            std::env::temp_dir().join(format!("ffxi-endgame-sidecars-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut files = vec![
            (RULES, b"rules".to_vec()),
            (WEAPON_SIDECAR, b"shop".to_vec()),
        ];
        write_files(&root, &files).unwrap();
        assert_eq!(std::fs::read(root.join(RULES)).unwrap(), b"rules");
        assert_eq!(std::fs::read(root.join(WEAPON_SIDECAR)).unwrap(), b"shop");
        files.push((ARMOR_SIDECAR, b"armor".to_vec()));
        assert!(write_files(&root, &files).is_err());
        assert!(!root.join(ARMOR_SIDECAR).exists());
        assert_eq!(std::fs::read(root.join(RULES)).unwrap(), b"rules");
        std::fs::remove_dir_all(root).unwrap();
    }
}
