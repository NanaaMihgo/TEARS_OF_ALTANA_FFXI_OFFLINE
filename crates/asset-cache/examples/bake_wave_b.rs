//! Fresh metadata-only working catalog overlay. Reuses every existing area,
//! bundle and presentation reference; writes two additive shop sidecars and
//! exact policy/route metadata. It does not build or publish a playable package.
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    path::{Path, PathBuf},
};
const CATALOG_LIMIT: usize = 2 * 1024 * 1024;
const METADATA_LIMIT: usize = 2 * 1024 * 1024;
const OUTPUT_CATALOG: &str = "world-wave-b.areas";
const SHOP_NAMES: [&str; 2] = ["wave-b-weapons.shop", "wave-b-armor.shop"];

fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > limit {
        return Err(format!("Metadata exceeds bound: {}", path.display()));
    }
    Ok(bytes)
}
fn resolve(base: &Path, value: &str) -> Result<PathBuf, String> {
    let path = base
        .join(value)
        .canonicalize()
        .map_err(|error| format!("Resolve {value}: {error}"))?;
    if !path.is_file() {
        return Err(format!("Catalog reference is not a file: {value}"));
    }
    Ok(path)
}
struct Prepared {
    catalog: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}
fn prepare(catalog: &Path) -> Result<Prepared, String> {
    world_core::wave_b_supplies::validate_definition()?;
    let catalog = catalog.canonicalize().map_err(|error| error.to_string())?;
    let base = catalog.parent().ok_or("Source catalog has no parent")?;
    let bytes = bounded(&catalog, CATALOG_LIMIT)?;
    let text = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_AREAS_V1") {
        return Err("Expected area catalog v1".into());
    }
    let mut output = vec!["FFXI_AREAS_V1".to_owned()];
    let mut names = BTreeSet::new();
    let mut scenes = BTreeSet::new();
    let mut before_shops = Vec::new();
    let mut after_shops = Vec::new();
    let mut files = BTreeMap::new();
    let mut count = 0;
    for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let mut fields: Vec<_> = line.split('\t').map(str::to_owned).collect();
        if fields.len() != 8
            || count >= 84
            || fields[0].len() > 32
            || !names.insert(fields[0].clone())
            || fields.iter().any(|value| {
                value.is_empty() || value.len() > 4096 || value.chars().any(char::is_control)
            })
            || [1, 2, 4].into_iter().any(|index| fields[index] == "-")
        {
            return Err("Expected unique complete84-area catalog".into());
        }
        let area_path = resolve(base, &fields[2])?;
        let area = asset_cache::area::read(&area_path)?;
        world_core::landscapes::validate(&area)?;
        let bundle = resolve(base, &fields[1])?;
        if !scenes.insert(area.binding().scene)
            || asset_cache::bundle::ExplorationBundle::zone_hint(&bundle)? != area.binding().scene
        {
            return Err("Duplicate or mismatched source scene header".into());
        }
        if fields[6] != "-" {
            let shop_path = resolve(base, &fields[6])?;
            let before = asset_cache::area_shop::read(&shop_path, &area)?;
            if let Some(index) = world_core::wave_b_supplies::SUPPLIERS
                .iter()
                .position(|(actor, _)| *actor == before.actor())
            {
                let after = world_core::wave_b_supplies::extend_shop(&area, &before)?;
                let name = SHOP_NAMES[index];
                if files.insert(name.to_owned(), after.encode()).is_some() {
                    return Err("Duplicate Wave B supplier row".into());
                }
                fields[6] = name.into();
                before_shops.push(before);
                after_shops.push(after);
            }
        }
        for (index, field) in fields.iter_mut().enumerate().skip(1) {
            if field == "-" || (index == 6 && SHOP_NAMES.contains(&field.as_str())) {
                continue;
            }
            let resolved = resolve(base, field)?;
            *field = resolved
                .to_str()
                .ok_or("Catalog reference is not UTF-8")?
                .to_owned();
        }
        output.push(fields.join("\t"));
        count += 1;
    }
    if count != 84 || before_shops.len() != 2 {
        return Err("Need all84 unchanged areas and both predecessor equipment suppliers".into());
    }
    if !world_core::wave_b_supplies::validate_sources(&after_shops.iter().collect::<Vec<_>>())? {
        return Err("Complete Wave B stock was not prepared".into());
    }
    // These bounded files are the policies/routes read beside a catalog. Keep
    // every old byte; large assets remain referenced in their original cache.
    for entry in std::fs::read_dir(base).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "rules" || extension == "connections")
        {
            let name = entry
                .file_name()
                .to_str()
                .ok_or("Metadata filename is not UTF-8")?
                .to_owned();
            files.insert(name, bounded(&path, METADATA_LIMIT)?);
        }
    }
    for (name, source) in world_core::wave_b_supplies::POLICY_MARKERS {
        if files.contains_key(name) {
            return Err(
                "Source already contains Wave B policy metadata; use its existing working catalog"
                    .into(),
            );
        }
        files.insert(name.into(), source.as_bytes().to_vec());
    }
    files.insert("WAVE_B_WORKING_CATALOG.md".into(), format!("# Wave B working catalog\n\nSource: `{}`\n\n84 original bundle/population/presentation references are reused by absolute path. Only the two shop references change: Coumuna62→90 and Graegham66→95 offers. All predecessor offers, prices, populations and route/policy bytes are retained. This folder depends on its source cache and is not a portable or published package. No original DAT, geometry body, model, font or profile was read or changed. Bundle identity headers were read. Run metadata, full geometry/native, save-upgrade and gameplay checks separately.\n", catalog.display()).into_bytes());
    Ok(Prepared {
        catalog: (output.join("\n") + "\n").into_bytes(),
        files,
    })
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|error| format!("{}: {error}", path.display()))
}
fn write_stage(output: &Path, prepared: Prepared) -> Result<(), String> {
    std::fs::create_dir(output)
        .map_err(|error| format!("Fresh output directory required: {error}"))?;
    for (name, bytes) in prepared.files {
        write_new(&output.join(name), &bytes)?;
    }
    // The runnable catalog is committed last; a failed file write leaves only a
    // new incomplete stage and never changes a source or existing output file.
    write_new(&output.join(OUTPUT_CATALOG), &prepared.catalog)
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("bake_wave_b SOURCE_CATALOG.areas NEW_OUTPUT_DIRECTORY; metadata-only, fresh external target directory, no FFXI_DATA_DIR".into());
    }
    let source = Path::new(&args[0])
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let output = Path::new(&args[1]);
    if output.exists() || output.file_name().is_none() {
        return Err("Output must be a fresh named directory".into());
    }
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !parent.starts_with(&target) || !source.starts_with(&target) {
        return Err("Use source/output under the existing external target directory".into());
    }
    let output = parent.join(output.file_name().unwrap());
    let prepared = prepare(&source)?;
    write_stage(&output, prepared)?;
    println!("PASS metadata-only Wave B working catalog {}: 84 reused areas, two exact additive suppliers, four exact policies; no asset bodies or profiles changed. Geometry/native rendering/earned acceptance unverified.", output.join(OUTPUT_CATALOG).display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn directory(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ffxi-wave-b-{label}-{}", std::process::id()))
    }
    #[test]
    fn wave_b_baker_refuses_malformed_catalogs_before_creating_output() {
        let root = directory("bad-catalog");
        std::fs::create_dir(&root).unwrap();
        let path = root.join("source.areas");
        for bytes in [
            b"".as_slice(),
            b"FFXI_AREAS_V2\n",
            b"FFXI_AREAS_V1\n",
            b"FFXI_AREAS_V1\nname\t-\t-\t-\t-\t-\t-\t-\n",
        ] {
            std::fs::write(&path, bytes).unwrap();
            assert!(prepare(&path).is_err());
        }
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn wave_b_baker_uses_fresh_directory_and_commits_catalog_last() {
        let root = directory("fresh-output");
        std::fs::create_dir(&root).unwrap();
        let output = root.join("new");
        let prepared = || Prepared {
            catalog: b"catalog".to_vec(),
            files: BTreeMap::from([("policy.rules".into(), b"policy".to_vec())]),
        };
        write_stage(&output, prepared()).unwrap();
        assert_eq!(
            std::fs::read(output.join(OUTPUT_CATALOG)).unwrap(),
            b"catalog"
        );
        assert!(write_stage(&output, prepared()).is_err());
        assert_eq!(
            std::fs::read(output.join("policy.rules")).unwrap(),
            b"policy"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
