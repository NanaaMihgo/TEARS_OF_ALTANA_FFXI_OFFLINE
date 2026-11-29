//! Bounded ordinary-family weapon audit and exclusive metadata overlay; no terrain/profile writes.
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
const SMALL: usize = 256 * 1024;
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
fn predecessor_policies() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "progression-gear.rules",
            world_core::progression_gear::SOURCE,
        ),
        (
            "progression-weapons.rules",
            world_core::progression_weapons::SOURCE,
        ),
        (
            "progression-armor.rules",
            world_core::progression_armor::SOURCE,
        ),
        ("physical-melee.rules", world_core::physical::SOURCE),
        (
            "additional-magic.rules",
            include_str!("../../world-core/content/campaign/additional-magic.txt"),
        ),
        (
            "additional-medicine.rules",
            include_str!("../../world-core/content/campaign/additional-medicine.txt"),
        ),
        (
            "attributes.rules",
            include_str!("../../world-core/content/campaign/attributes.txt"),
        ),
        (
            "companion-damage-recovery.rules",
            include_str!("../../world-core/content/campaign/companion-damage-recovery.txt"),
        ),
        (
            "companion-recovery.rules",
            include_str!("../../world-core/content/campaign/companion-recovery.txt"),
        ),
        (
            "damage-recovery-magic.rules",
            include_str!("../../world-core/content/campaign/damage-recovery-magic.txt"),
        ),
        (
            "damage-recovery-supply.rules",
            include_str!("../../world-core/content/campaign/damage-recovery-supply.txt"),
        ),
        (
            "enhancing-progression.rules",
            include_str!("../../world-core/content/campaign/enhancing-progression.txt"),
        ),
        (
            "field-affliction-magic.rules",
            include_str!("../../world-core/content/campaign/field-affliction-magic.txt"),
        ),
        (
            "fountain-combat.rules",
            include_str!("../../world-core/content/campaign/fountain-combat.txt"),
        ),
        (
            "friendly-absorption.rules",
            include_str!("../../world-core/content/campaign/friendly-absorption.txt"),
        ),
        (
            "friendly-afflictions.rules",
            include_str!("../../world-core/content/campaign/friendly-afflictions.txt"),
        ),
        (
            "friendly-damage-afflictions.rules",
            include_str!("../../world-core/content/campaign/friendly-damage-afflictions.txt"),
        ),
        (
            "item-use-supply.rules",
            include_str!("../../world-core/content/campaign/item-use-supply.txt"),
        ),
        (
            "item-use.rules",
            include_str!("../../world-core/content/campaign/item-use.txt"),
        ),
        (
            "kazham.rules",
            include_str!("../../world-core/content/campaign/kazham.txt"),
        ),
        (
            "lightbringer.rules",
            world_core::nation_mission::finale::lightbringer::PACK_MARKER,
        ),
        (
            "maat.rules",
            include_str!("../../world-core/content/campaign/maat.txt"),
        ),
        (
            "medicine-remedies.rules",
            include_str!("../../world-core/content/campaign/medicine-remedies.txt"),
        ),
        (
            "medicine-remedy-supply.rules",
            include_str!("../../world-core/content/campaign/medicine-remedy-supply.txt"),
        ),
        (
            "medicine-supply.rules",
            include_str!("../../world-core/content/campaign/medicine-supply.txt"),
        ),
        (
            "medicine.rules",
            include_str!("../../world-core/content/campaign/medicine.txt"),
        ),
        (
            "nation-finale-world.rules",
            include_str!("../../world-core/content/campaign/nation-finale-world.txt"),
        ),
        (
            "nation-finale.rules",
            include_str!("../../world-core/content/campaign/nation-finale.txt"),
        ),
        (
            "rank-seven-combat.rules",
            include_str!("../../world-core/content/campaign/rank-seven-combat.txt"),
        ),
        (
            "rank-seven-world.rules",
            include_str!("../../world-core/content/campaign/rank-seven-world.txt"),
        ),
        (
            "rank-seven.rules",
            include_str!("../../world-core/content/campaign/rank-seven.txt"),
        ),
        (
            "rank-ten.rules",
            world_core::nation_mission::finale::rank_ten::PACK_MARKER,
        ),
        (
            "recovery-magic.rules",
            include_str!("../../world-core/content/campaign/recovery-magic.txt"),
        ),
        (
            "recovery-supply.rules",
            include_str!("../../world-core/content/campaign/recovery-supply.txt"),
        ),
        (
            "secret-weapon-combat.rules",
            include_str!("../../world-core/content/campaign/secret-weapon-combat.txt"),
        ),
        (
            "special-abilities.rules",
            include_str!("../../world-core/content/campaign/special-abilities.txt"),
        ),
        (
            "stars-transport.rules",
            include_str!("../../world-core/content/campaign/stars-transport.txt"),
        ),
        (
            "stars-world.rules",
            include_str!("../../world-core/content/campaign/stars-world.txt"),
        ),
        (
            "stars.rules",
            include_str!("../../world-core/content/campaign/stars.txt"),
        ),
        (
            "stat-gear.rules",
            include_str!("../../world-core/content/campaign/stat-gear.txt"),
        ),
        (
            "steal.rules",
            include_str!("../../world-core/content/campaign/steal.txt"),
        ),
        (
            "stoneskin-magic.rules",
            include_str!("../../world-core/content/campaign/stoneskin-magic.txt"),
        ),
        (
            "stoneskin-supply.rules",
            include_str!("../../world-core/content/campaign/stoneskin-supply.txt"),
        ),
    ]
}
fn prepare(input: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>, String> {
    world_core::physical::validate_definition()?;
    world_core::progression_gear::validate_definition()?;
    world_core::extra_skills::validate_definition()?;
    let input = input.canonicalize().map_err(|e| e.to_string())?;
    let base = input.parent().ok_or("Catalog parent")?;
    let mut files = BTreeMap::new();
    let policies = predecessor_policies();
    for (name, expected) in &policies {
        let bytes = bounded(&base.join(name), SMALL)?;
        if bytes != expected.as_bytes() {
            return Err(format!("Unknown predecessor policy: {name}"));
        }
        files.insert(PathBuf::from(*name), bytes);
    }
    for entry in std::fs::read_dir(base).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "rules")
            && !policies
                .iter()
                .any(|(name, _)| path.file_name().is_some_and(|n| n == *name))
        {
            return Err(format!(
                "Unexpected/already adopted policy: {}",
                path.display()
            ));
        }
    }
    let bytes = bounded(&input, 2 * 1024 * 1024)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let mut rows = text.lines();
    if rows.next() != Some("FFXI_AREAS_V1") {
        return Err("Expected area catalog v1".into());
    }
    let mut output = vec!["FFXI_AREAS_V1".to_owned()];
    let mut areas = Vec::new();
    let mut shops = Vec::new();
    let mut old_shops = Vec::new();
    let mut bundles = BTreeSet::new();
    let mut scenes = BTreeSet::new();
    let mut names = BTreeSet::new();
    for row in rows.filter(|r| !r.is_empty() && !r.starts_with('#')) {
        let mut fields = row.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if fields.len() != 8 || areas.len() == 80 || !names.insert(fields[0].clone()) {
            return Err("Expected unique complete80-area predecessor".into());
        }
        for value in fields.iter_mut().skip(1).filter(|v| *v != "-") {
            if value.is_empty() || value.contains('\0') || value.len() > 4096 {
                return Err("Invalid catalog path".into());
            }
            *value = base
                .join(&*value)
                .canonicalize()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();
        }
        if !bundles.insert(fields[1].clone()) {
            return Err("Duplicate asset reference".into());
        }
        let area = asset_cache::area::read(Path::new(&fields[2]))?;
        if !scenes.insert(area.binding().scene) {
            return Err("Duplicate population scene".into());
        }
        let next_shop = if fields[6] != "-" {
            let before = asset_cache::area_shop::read(Path::new(&fields[6]), &area)?;
            old_shops.push(before.clone());
            if before.actor() == world_core::family_weapons::SUPPLIER {
                Some(world_core::family_weapons::extend_shop(&area, &before)?)
            } else {
                shops.push(before);
                None
            }
        } else {
            None
        };
        // Only local small sidecars are copied. Every unchanged area/asset keeps
        // its canonical absolute reference; no asset bodies are opened.
        for (index, value) in fields
            .iter_mut()
            .enumerate()
            .skip(3)
            .filter(|(_, v)| *v != "-")
        {
            if index == 6 && next_shop.is_some() {
                continue; // The replaced local Coumuna sidecar must not be copied unused.
            }
            let path = Path::new(value);
            if path.parent() == Some(base) {
                let name = PathBuf::from(path.file_name().ok_or("Sidecar filename")?);
                if name.extension().is_none_or(|e| {
                    !["objective", "presentation", "loot", "shop", "creatures"]
                        .iter()
                        .any(|allowed| e == *allowed)
                }) {
                    return Err("Unknown local sidecar".into());
                }
                let bytes = bounded(path, SMALL)?;
                if files
                    .insert(name.clone(), bytes.clone())
                    .is_some_and(|old| old != bytes)
                {
                    return Err("Conflicting sidecar".into());
                }
                *value = name.to_string_lossy().into_owned();
            }
        }
        if let Some(shop) = next_shop {
            let name = "family-weapons.shop";
            files.insert(name.into(), shop.encode());
            fields[6] = name.into();
            shops.push(shop);
        }
        areas.push(area);
        output.push(fields.join("\t"));
    }
    if areas.len() != 80 {
        return Err("Need all80 unchanged areas".into());
    }
    let predecessor = old_shops.iter().collect::<Vec<_>>();
    if world_core::family_weapons::validate_sources(&predecessor)?
        || !world_core::progression_gear::validate_sources(&predecessor)?
    {
        return Err("Exact original progression supplies required".into());
    }
    let sources = shops.iter().collect::<Vec<_>>();
    if !world_core::family_weapons::validate_sources(&sources)?
        || !world_core::progression_gear::validate_sources(&sources)?
    {
        return Err("Complete new progression stock required".into());
    }
    world_core::progression_gear::validate_populations(&areas, &sources)?;
    if !world_core::control_magic::validate_sources(&sources)?
        || !world_core::additional_magic::validate_sources(&sources)?
        || !world_core::additional_magic::validate_damage_sources(&sources)?
        || !world_core::medicine::validate_sources(&sources)?
        || !world_core::medicine::validate_remedy_sources(&sources)?
        || !world_core::stoneskin::validate_sources(&sources)?
        || !world_core::stat_gear::validate_sources(&sources)?
    {
        return Err("Incomplete/exact-price predecessor acquisition".into());
    }
    world_core::kazham::validate_acquisition(&areas)?;
    world_core::field_magic::validate_pack(&areas)?;
    if !world_core::nation_mission::finale::fountain::available_in(&areas)?
        || !world_core::nation_mission::finale::rank_ten::available_in(&areas)?
        || !world_core::nation_mission::finale::lightbringer::content_gaps(&areas).is_empty()
    {
        return Err("Incomplete predecessor actors".into());
    }
    let scenes = scenes.into_iter().collect::<Vec<_>>();
    for name in ["jungle.connections", "rank-ten.connections"] {
        let bytes = bounded(&base.join(name), SMALL)?;
        let graph = world_host::connections::Graph::parse(&bytes)?.with_kazham_services(&areas)?;
        graph.validate_lightbringer_pack(&scenes)?;
        if name == "rank-ten.connections" {
            graph.validate_rank_ten_pack(&scenes)?;
        }
        files.insert(PathBuf::from(name), bytes);
    }
    for (name, source) in [
        ("family-weapons.rules", world_core::family_weapons::SOURCE),
        (
            "combat-skills-extension.rules",
            world_core::extra_skills::SOURCE,
        ),
    ] {
        files.insert(name.into(), source.as_bytes().to_vec());
    }
    files.insert(
        "world-families.areas".into(),
        (output.join("\n") + "\n").into_bytes(),
    );
    Ok(files)
}
fn audit_owned() -> Result<(), String> {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let open = |slot| {
        let reference = tables.resolve(slot).ok_or("Owned weapon table absent")?;
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &reference))
            .map_err(|e| e.to_string())
    };
    let mut english = open(75)?;
    let mut japanese = open(6)?;
    let read = |file: &mut std::fs::File, id: u32| -> Result<Vec<u8>, String> {
        if !(16384..23040).contains(&id) {
            return Err("Weapon ID outside calibrated table".into());
        }
        file.seek(SeekFrom::Start(
            u64::from(id - 16384) * formats::weapon::RECORD_SIZE as u64,
        ))
        .map_err(|e| e.to_string())?;
        let mut bytes = vec![0; formats::weapon::RECORD_SIZE];
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    };
    for weapon in world_core::family_weapons::weapons()? {
        let id = weapon.item as u32;
        let en = read(&mut english, id)?;
        let jp = read(&mut japanese, id)?;
        let record = formats::weapon::WeaponRecord::decode_plain_pair(&en, &jp, id)
            .map_err(|e| format!("{}: {e}", weapon.item.label()))?;
        let family =
            world_core::family_weapons::family(weapon.item).ok_or("Missing weapon family")?;
        let slots = if family == world_core::melee_skills::Skill::Axe {
            3
        } else {
            1
        };
        let flags = u16::from_le_bytes([en[4].rotate_right(5), en[5].rotate_right(5)]);
        if flags != if id == 16729 { 0x0804 } else { 0x0824 }
            || (
                record.damage,
                record.delay,
                record.level_raw,
                record.jobs_raw,
                record.slots_raw,
                record.races_raw,
                record.family_raw,
                record.name_bytes.as_slice(),
            ) != (
                weapon.damage,
                weapon.client_delay,
                u16::from(weapon.level),
                weapon.jobs,
                slots,
                0x1fe,
                family as u16,
                weapon.item.label().as_bytes(),
            )
        {
            return Err(format!(
                "Owned family weapon differs: {}",
                weapon.item.label()
            ));
        }
        println!(
            "PASS id{id} {} Lv{} family{} slots{slots} jobs{:08x} DMG{} Delay{} flags{flags:04x}",
            weapon.item.label(),
            weapon.level,
            family as u8,
            weapon.jobs,
            weapon.damage,
            weapon.client_delay
        );
    }
    // The original compound-effect research decoder remains unchanged, while
    // ordinary acquisition must reject these complete descriptions.
    for id in [16709, 18497] {
        if formats::weapon::WeaponRecord::decode_plain_pair(
            &read(&mut english, id)?,
            &read(&mut japanese, id)?,
            id,
        )
        .is_ok()
        {
            return Err(format!("Unsupported compound-effect weapon accepted: {id}"));
        }
    }
    println!("PASS30 exact bilingual ordinary-family weapons and unsupported-effect negatives; no asset/profile writes. Native props are placeholders, original acquisition and full75gear remain incomplete.");
    Ok(())
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err(
            "bake_families progression-v1-staging/world-progression.areas NEW_families-v1-staging; FFXI_DATA_DIR required"
                .into(),
        );
    }
    let out = Path::new(&args[1]);
    let parent = out
        .parent()
        .ok_or("Stage parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = repo
        .join("target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.starts_with(target) || out.exists() {
        return Err("Use a NEW exclusive stage under external target".into());
    }
    audit_owned()?;
    let files = prepare(Path::new(&args[0]))?;
    // Validate every input before the exclusive create; never overwrite a stage.
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (name, bytes) in files {
        std::fs::write(out.join(name), bytes).map_err(|e| e.to_string())?;
    }
    println!("PASS exclusive80-area ordinary five-family metadata overlay {}; unchanged absolute assets, bounded sidecars/rules/routes; no terrain/asset/profile writes. Geometry and gameplay unverified; campaign incomplete.", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn family_baker_rejects_missing_unknown_and_extra_predecessor_policies() {
        let base = std::env::temp_dir().join(format!("ffxi-families-baker-{}", std::process::id()));
        std::fs::create_dir(&base).unwrap();
        let input = base.join("world-progression.areas");
        std::fs::write(&input, "FFXI_AREAS_V1\n").unwrap();
        let policies = predecessor_policies();
        for (name, source) in &policies {
            std::fs::write(base.join(name), source).unwrap();
        }
        for (name, source) in &policies {
            std::fs::remove_file(base.join(name)).unwrap();
            assert!(
                prepare(&input).unwrap_err().contains(name),
                "missing dependency {name}"
            );
            std::fs::write(base.join(name), format!("{source}unknown-policy\n")).unwrap();
            assert!(
                prepare(&input)
                    .unwrap_err()
                    .contains("Unknown predecessor policy"),
                "unknown policy {name}"
            );
            std::fs::write(base.join(name), source).unwrap();
        }
        std::fs::write(
            base.join("family-weapons.rules"),
            world_core::family_weapons::SOURCE,
        )
        .unwrap();
        assert!(prepare(&input)
            .unwrap_err()
            .contains("Unexpected/already adopted policy"));
        std::fs::remove_file(base.join("family-weapons.rules")).unwrap();
        assert!(prepare(&input)
            .unwrap_err()
            .contains("Need all80 unchanged areas"));
        std::fs::remove_dir_all(base).unwrap();
    }
}
