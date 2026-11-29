//! Private offline bake (re749): grow each catalog population by its zone's
//! field spawns (`world_core::field_spawns`).
//!
//! `bake_field_spawns <catalog.areas> <owned-root> <NEW output dir> [-suffix]`
//!
//! re756: the optional suffix (default `-field`) names the sidecars and the
//! catalog (`world<suffix>.areas`), so a package can hold an earlier
//! revision's field catalog (the predecessor its saves upgrade from) beside
//! the new one; rigs stay in the shared `models-field/` by fingerprint.
//!
//! For every catalog row whose zone has field spawns to add, writes beside
//! nothing existing (into the new directory):
//! * `<stem>-field.area`: the population with the field spawns added
//!   (every historical actor, source, entry and binding exact), checked on
//!   the row's cached collision;
//! * `<stem>-field.presentation`: the old bindings plus one registered
//!   creature binding per added hostile, its species' owned rig
//!   (`asset_cache::monster_models`);
//! * `<stem>-field.creatures`: the old registry rows plus those rigs, each
//!   a rig the package already holds (by fingerprint) or one converted from
//!   the owned install into `models-field/<fingerprint>.creature`;
//! * the row's objective, loot and shop rebound to the grown population
//!   (same content, new identity), as `<stem>-field.*`;
//! * `world-field.areas`: the catalog with those rows replaced.
//!
//! The output directory's files go beside the catalog's (the package root).
//! Never reads or writes a save or profile.
use asset_cache::{
    area_presentation::{Binding, Kind},
    creature_registry::Registry,
};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn text(path: &Path) -> Result<String, String> {
    let mut s = String::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open {}: {e}", path.display()))?
        .take(1 << 20)
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    Ok(s)
}

fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err(
            "bake_field_spawns <catalog.areas> <owned-root> <NEW output dir> [-suffix]".into(),
        );
    }
    let suffix = args.get(3).map_or("-field", String::as_str);
    if !suffix.starts_with('-')
        || suffix.len() < 2
        || !suffix[1..].bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err("The suffix is a dash and letters or digits".into());
    }
    let catalog = Path::new(&args[0]);
    let owned = Path::new(&args[1]);
    let out = PathBuf::from(&args[2]);
    std::fs::create_dir(&out).map_err(|e| format!("Output must be new: {e}"))?;
    std::fs::create_dir(out.join("models-field")).map_err(|e| e.to_string())?;
    let base = catalog
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let models = asset_cache::monster_models::table()?;
    // Every rig the package holds, by fingerprint, as a path relative to it.
    let mut held: BTreeMap<u64, String> = BTreeMap::new();
    for entry in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "creatures") {
            for (identity, file) in Registry::references(&path)? {
                if let Ok(rel) = file.strip_prefix(&base) {
                    held.entry(identity)
                        .or_insert_with(|| rel.to_string_lossy().into_owned());
                }
            }
        }
    }
    let event = base.join("events/creatures/event-creatures.registry");
    if event.is_file() {
        for (identity, file) in Registry::references(&event)? {
            if let Ok(rel) = file.strip_prefix(&base) {
                held.entry(identity)
                    .or_insert_with(|| rel.to_string_lossy().into_owned());
            }
        }
    }
    let source = text(catalog)?;
    let mut lines = source.lines();
    let mut next = String::from(lines.next().ok_or("Empty catalog")?);
    next.push('\n');
    let (mut zones, mut added_total, mut converted) = (0, 0, 0);
    for line in lines {
        let mut f: Vec<String> = line.split('\t').map(str::to_owned).collect();
        if line.is_empty() || line.starts_with('#') || f.len() < 5 {
            next += line;
            next.push('\n');
            continue;
        }
        let field = |i: usize, f: &[String]| -> Option<PathBuf> {
            f.get(i).filter(|v| *v != "-").map(|v| base.join(v))
        };
        let before = asset_cache::area::read(&base.join(&f[2]))?;
        let Some(after) = world_core::field_spawns::extend(&before)? else {
            next += line;
            next.push('\n');
            continue;
        };
        let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join(&f[1]))?;
        let world = world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        )
        .for_scene(bundle.zone);
        after.validate_scene(before.binding().scene, &world)?;
        world_core::field_spawns::validate_expansion(&before, &after)?;
        world_core::regional_content::validate_area(&after)?;
        world_core::enemies::builtin()?.validate_area(&after)?;
        let s = stem(&f[2]).to_owned();
        let name = |ext: &str| format!("{s}{suffix}.{ext}");
        asset_cache::area::write(&out.join(name("area")), &after)?;
        f[2] = name("area");
        if let Some(path) = field(3, &f) {
            let def = asset_cache::area_objective::read(&path, &before)?.rebind(&after)?;
            asset_cache::area_objective::write(&out.join(name("objective")), &def)?;
            f[3] = name("objective");
        }
        if let Some(path) = field(5, &f) {
            let def = asset_cache::area_loot::read(&path, &before)?.rebind(&after)?;
            asset_cache::area_loot::write(&out.join(name("loot")), &def)?;
            f[5] = name("loot");
        }
        if let Some(path) = field(6, &f) {
            let def = asset_cache::area_shop::read(&path, &before)?.rebind(&after)?;
            asset_cache::area_shop::write(&out.join(name("shop")), &def)?;
            f[6] = name("shop");
        }
        // The creature registry: old rows plus the added species' rigs.
        let mut rows: BTreeMap<u64, String> = BTreeMap::new();
        if let Some(path) = field(7, &f) {
            for (identity, file) in Registry::references(&path)? {
                let rel = file
                    .strip_prefix(&base)
                    .map_err(|_| "Registry rig outside the catalog directory")?;
                rows.insert(identity, rel.to_string_lossy().into_owned());
            }
        }
        let mut bindings = Vec::new();
        for actor in after
            .actors()
            .iter()
            .filter(|a| before.actor(a.id).is_none())
        {
            let row = asset_cache::monster_models::lookup_field(
                &models,
                &actor.name,
                asset_cache::monster_models::field_model(actor.id),
            )
            .ok_or_else(|| format!("No rig row for {}", actor.name))?;
            let path = match held.get(&row.identity) {
                Some(path) => path.clone(),
                None => {
                    let rel = format!("models-field/{:016x}.creature", row.identity);
                    let target = out.join(&rel);
                    if !target.exists() {
                        row.load(owned, &base)?.write(&target)?;
                        converted += 1;
                    }
                    held.insert(row.identity, rel.clone());
                    rel
                }
            };
            rows.insert(row.identity, path);
            bindings.push(Binding {
                id: actor.id,
                kind: Kind::RegisteredCreature,
                model: row.identity,
                scale: row.scale,
                yaw: 0.,
            });
        }
        if rows.len() > asset_cache::creature_registry::MAX_MODELS {
            return Err(format!(
                "{}: more than {} rigs",
                f[0],
                asset_cache::creature_registry::MAX_MODELS
            ));
        }
        let mut registry = String::from("FFXI_CREATURES_V1\n");
        for (identity, path) in &rows {
            registry += &format!("{identity:016x}\t{path}\n");
        }
        std::fs::File::create(out.join(name("creatures")))
            .and_then(|mut file| file.write_all(registry.as_bytes()))
            .map_err(|e| e.to_string())?;
        while f.len() < 8 {
            f.push("-".into());
        }
        f[7] = name("creatures");
        let presentation = asset_cache::area_presentation::read(&base.join(&f[4]), &before)?
            .extend(&before, &after, &bindings)?;
        asset_cache::area_presentation::write(&out.join(name("presentation")), &presentation)?;
        f[4] = name("presentation");
        zones += 1;
        added_total += bindings.len();
        println!(
            "{}\t{}\t+{}\t{:016x} -> {:016x}",
            before.binding().area_ordinal,
            f[0],
            bindings.len(),
            before.identity(),
            after.identity()
        );
        next += &f.join("\t");
        next.push('\n');
    }
    std::fs::File::create(out.join(format!("world{suffix}.areas")))
        .and_then(|mut file| file.write_all(next.as_bytes()))
        .map_err(|e| e.to_string())?;
    println!("PASS field spawns: {zones} zones, {added_total} hostiles added, {converted} rigs converted");
    Ok(())
}
