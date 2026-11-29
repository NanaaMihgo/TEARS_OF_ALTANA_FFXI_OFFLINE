//! Audit owned recovery metadata and create an exclusive additive shop overlay.
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
fn main() -> Result<(), String> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let field_magic = args.first().is_some_and(|v| v == "--field");
    let remedies = args.first().is_some_and(|v| v == "--remedies");
    let stoneskin = args.first().is_some_and(|v| v == "--stoneskin");
    if field_magic || remedies || stoneskin {
        args.remove(0);
    }
    let audit = args == ["--audit-only"];
    if !audit && args.len() != 2 {
        return Err(
            "bake_damage_recovery [--field | --remedies | --stoneskin] BASE_CATALOG NEW_STAGE | --audit-only; FFXI_DATA_DIR required"
                .into(),
        );
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let load = |slot| -> Result<Vec<u8>, String> {
        let reference = tables.resolve(slot).ok_or("Owned slot missing")?;
        let mut bytes = Vec::new();
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &reference))
            .map_err(|e| e.to_string())?
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err("Owned metadata audit bound exceeded".into());
        }
        Ok(bytes)
    };
    let spells = formats::spell_catalog::decode(&load(11)?, &load(55702)?, &load(55734)?)
        .map_err(|e| e.to_string())?;
    let item_ref = tables.resolve(5).ok_or("Owned scroll table missing")?;
    let mut items = std::fs::File::open(formats::ftable::FileTables::path_for(&root, &item_ref))
        .map_err(|e| e.to_string())?;
    for spell in world_core::additional_magic::DAMAGE_SPELLS
        .into_iter()
        .chain(stoneskin.then_some(world_core::spellbook::Spell::Stoneskin))
    {
        let d = world_core::additional_magic::definition(spell);
        let row = spells
            .iter()
            .find(|r| r.id == spell as u16)
            .ok_or("Owned spell missing")?;
        let item = d.scroll as u32;
        items
            .seek(SeekFrom::Start(
                u64::from(item - 4096) * formats::scroll::RECORD_SIZE as u64,
            ))
            .map_err(|e| e.to_string())?;
        let mut bytes = [0; formats::scroll::RECORD_SIZE];
        items.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        let scroll =
            formats::scroll::ScrollRecord::decode(&bytes, item).map_err(|e| e.to_string())?;
        let levels = (if spell == world_core::spellbook::Spell::Stoneskin {
            formats::scroll::stoneskin_initial_levels(row, &scroll)
        } else {
            formats::scroll::recovery_initial_levels(row, &scroll)
        })
        .map_err(|e| e.to_string())?
        .map(|l| l.unwrap_or(0));
        let p = &row.numeric.prefix;
        if row.name_bytes != d.label.as_bytes()
            || levels != d.initial_job_levels
            || (
                u16::from_le_bytes([p[10], p[11]]),
                u16::from(p[12]) * 15,
                u16::from(p[13]) * 15,
            ) != (d.mp, d.casting_ticks, d.recast_ticks)
        {
            return Err(format!(
                "Owned damage recovery metadata mismatch: {}",
                d.label
            ));
        }
        println!(
            "PASS owned {} spell={} scroll={} MP={} cast={} recast={} levels={levels:?}",
            d.label, spell as u16, item, d.mp, d.casting_ticks, d.recast_ticks
        );
    }
    if audit {
        return Ok(());
    }
    if field_magic {
        for spell in [
            world_core::spellbook::Spell::Poison,
            world_core::spellbook::Spell::Blind,
        ] {
            let d = spell.definition();
            let row = spells
                .iter()
                .find(|r| r.id == spell as u16)
                .ok_or("Owned field spell missing")?;
            let p = &row.numeric.prefix;
            if row.name_bytes != d.label.as_bytes()
                || (
                    u16::from_le_bytes([p[10], p[11]]),
                    u16::from(p[12]) * 15,
                    u16::from(p[13]) * 15,
                ) != (d.mp, d.casting_ticks, d.recast_ticks)
            {
                return Err(format!("Owned field spell metadata mismatch: {}", d.label));
            }
            println!(
                "PASS owned field {} spell={} MP={} cast={} recast={}",
                d.label, spell as u16, d.mp, d.casting_ticks, d.recast_ticks
            );
        }
    }
    if remedies {
        for item in world_core::medicine::DAMAGE_ITEMS {
            let record = formats::usable_item::UsableItemRecord::read_owned(&root, item as u32)
                .map_err(|e| e.to_string())?;
            let description = String::from_utf8(record.description_bytes)
                .map_err(|_| "Owned remedy description encoding")?
                .to_ascii_lowercase();
            let expected = if item == world_core::inventory::Item::Antidote {
                "poison"
            } else {
                "blind"
            };
            if record.name_bytes != item.label().as_bytes()
                || record.metadata[6..8] != 12u16.to_le_bytes()
                || !description.contains(expected)
            {
                return Err("Owned remedy identity/stack/effect mismatch".into());
            }
            println!("PASS owned remedy item={} name={} stack12 effect-hint={expected}; use clocks remain authored",item as u32,item.label());
        }
    }
    let input = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = input.parent().ok_or("Catalog parent missing")?;
    let out = Path::new(&args[1]);
    let parent = out
        .parent()
        .ok_or("Stage parent missing")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root)
        || parent.starts_with(&repo) && !parent.starts_with(repo.join("target"))
    {
        return Err("Stage outside owned/source files in external target".into());
    }
    let mut source = String::new();
    std::fs::File::open(&input)
        .map_err(|e| e.to_string())?
        .take(2 * 1024 * 1024 + 1)
        .read_to_string(&mut source)
        .map_err(|e| e.to_string())?;
    if source.len() > 2 * 1024 * 1024 {
        return Err("Catalog exceeds2MiB".into());
    }
    let mut rows = Vec::new();
    let mut product = None;
    let mut populations = Vec::new();
    for line in source.lines() {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows.push(line.to_string());
            continue;
        }
        let mut fields: Vec<_> = line.split('\t').map(str::to_owned).collect();
        if fields.len() < 7 {
            return Err("Catalog shop column missing".into());
        }
        for field in fields.iter_mut().skip(1).filter(|f| *f != "-") {
            *field = base.join(&*field).to_string_lossy().into_owned();
        }
        let area = asset_cache::area::read(Path::new(&fields[2]))?;
        if area.binding().area_ordinal == 230 {
            if product.is_some() {
                return Err("Repeated Southern population".into());
            }
            let before = asset_cache::area_shop::read(Path::new(&fields[6]), &area)?;
            if !world_core::additional_magic::validate_sources(&[&before])? {
                return Err("Adopt original recovery sources first".into());
            }
            let mut offers = before.offers().to_vec();
            for spell in world_core::additional_magic::DAMAGE_SPELLS {
                let offer = world_core::additional_magic::offer(spell);
                if field_magic || remedies || stoneskin {
                    if before.offer(offer.item) != Some(offer) {
                        return Err("Field magic requires complete damage recovery supplies".into());
                    }
                    continue;
                }
                if before.offer(offer.item).is_some() {
                    return Err("Damage recovery already present; preserve predecessor".into());
                }
                offers.push(offer);
            }
            if remedies {
                for item in world_core::medicine::DAMAGE_ITEMS {
                    if before.offer(item).is_some() {
                        return Err("Remedy supplies already present; preserve predecessor".into());
                    }
                    offers.push(world_core::medicine::remedy_offer(item));
                }
            }
            if stoneskin {
                let offer = world_core::stoneskin::offer();
                if before.offer(offer.item).is_some() {
                    return Err("Stoneskin supplies already present".into());
                }
                offers.push(offer);
            }
            let after = world_core::area_shop::Definition::new(&area, before.actor(), offers)?;
            if !field_magic {
                world_core::area_shop::Binding::new(&before).extend(&before, &after)?;
            }
            if !world_core::additional_magic::validate_damage_sources(&[&after])? {
                return Err("Damage recovery supply absent".into());
            }
            if remedies && !world_core::medicine::validate_remedy_sources(&[&after])? {
                return Err("Remedy supplies absent".into());
            }
            if stoneskin && !world_core::stoneskin::validate_sources(&[&after])? {
                return Err("Stoneskin supplies missing".into());
            }
            product = Some(after);
            fields[6] = "southern-damage-recovery.shop".into();
        }
        populations.push(area);
        rows.push(fields.join("\t"));
    }
    if field_magic {
        world_core::field_magic::validate_pack(&populations)?;
    }
    let shop = product.ok_or("Southern population/supplier missing")?;
    let markers = [
        (
            "damage-recovery-magic.rules",
            world_core::additional_magic::DAMAGE_SOURCE,
        ),
        (
            "damage-recovery-supply.rules",
            world_core::additional_magic::DAMAGE_SUPPLY_SOURCE,
        ),
        (
            "companion-damage-recovery.rules",
            world_core::party_battle::DAMAGE_RECOVERY_SOURCE,
        ),
        (
            "friendly-damage-afflictions.rules",
            world_core::friendly_afflictions::EXTRA_SOURCE,
        ),
    ];
    let mut rules = Vec::new();
    for entry in std::fs::read_dir(base).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path
            .extension()
            .is_some_and(|e| e == "rules" || e == "connections")
        {
            let name = path.file_name().ok_or("Rule filename")?.to_owned();
            if !field_magic && !remedies && !stoneskin && markers.iter().any(|(n, _)| name == *n) {
                return Err("Predecessor already carries new recovery markers".into());
            }
            let mut bytes = Vec::new();
            std::fs::File::open(&path)
                .map_err(|e| e.to_string())?
                .take(256 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > 256 * 1024 {
                return Err("Rule copy bound exceeded".into());
            }
            rules.push((name, bytes));
        }
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    asset_cache::area_shop::write(&out.join("southern-damage-recovery.shop"), &shop)?;
    for (name, bytes) in rules {
        std::fs::write(out.join(name), bytes).map_err(|e| e.to_string())?;
    }
    for (name, text) in markers {
        std::fs::write(out.join(name), text).map_err(|e| e.to_string())?;
    }
    if field_magic {
        std::fs::write(
            out.join("field-affliction-magic.rules"),
            world_core::field_magic::SOURCE,
        )
        .map_err(|e| e.to_string())?;
    }
    if remedies {
        for (name, text) in [
            (
                "additional-medicine.rules",
                world_core::medicine::EXTRA_SOURCE,
            ),
            (
                "medicine-remedies.rules",
                world_core::medicine::REMEDIES_SOURCE,
            ),
            (
                "medicine-remedy-supply.rules",
                world_core::medicine::REMEDY_SUPPLY_SOURCE,
            ),
        ] {
            std::fs::write(out.join(name), text).map_err(|e| e.to_string())?;
        }
    }
    if stoneskin {
        for (name, text) in [
            ("friendly-absorption.rules", world_core::absorption::SOURCE),
            ("stoneskin-magic.rules", world_core::stoneskin::SOURCE),
            (
                "stoneskin-supply.rules",
                world_core::stoneskin::SUPPLY_SOURCE,
            ),
            (
                "enhancing-progression.rules",
                world_core::stoneskin::PROGRESSION_SOURCE,
            ),
        ] {
            std::fs::write(out.join(name), text).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(
        out.join("world-damage-recovery.areas"),
        rows.join("\n") + "\n",
    )
    .map_err(|e| e.to_string())?;
    println!("PASS additive Poisona/Blindna supplies; exclusive metadata overlay {} (no engine/profile/landscape mutation)",out.display());
    if stoneskin {
        println!("PASS additive Stoneskin source/policies; existing offers retained");
    }
    if field_magic {
        println!("PASS ordinary Theologist Poison/Blind source marker; existing offers and actors retained");
    }
    Ok(())
}
