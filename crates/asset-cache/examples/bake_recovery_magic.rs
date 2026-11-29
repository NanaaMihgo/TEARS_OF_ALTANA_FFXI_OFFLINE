//! Bounded owned metadata verification, exclusive private additive shop assembly.
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    let fountain = a.len() == 3 && a[2] == "--fountain";
    if a.len() != 2 && !fountain {
        return Err(
            "bake_recovery_magic BASE_CATALOG NEW_STAGE [--fountain]; FFXI_DATA_DIR required"
                .into(),
        );
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let input = Path::new(&a[0]).canonicalize().map_err(|e| e.to_string())?;
    let base = input.parent().ok_or("Catalog parent")?;
    let out = Path::new(&a[1]);
    let parent = out
        .parent()
        .ok_or("Stage parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root)
        || parent.starts_with(&repo) && !parent.starts_with(repo.join("target"))
    {
        return Err("Use an exclusive private target directory outside owned/source files".into());
    }
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let load = |slot| -> Result<Vec<u8>, String> {
        let reference = tables.resolve(slot).ok_or("Owned slot missing")?;
        let mut b = Vec::new();
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &reference))
            .map_err(|e| e.to_string())?
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > 4 * 1024 * 1024 {
            return Err("Owned audit bound exceeded".into());
        }
        Ok(b)
    };
    let catalog = formats::spell_catalog::decode(&load(11)?, &load(55702)?, &load(55734)?)
        .map_err(|e| e.to_string())?;
    let item_reference = tables.resolve(5).ok_or("Owned scroll slot missing")?;
    let mut items = std::fs::File::open(formats::ftable::FileTables::path_for(
        &root,
        &item_reference,
    ))
    .map_err(|e| e.to_string())?;
    for spell in world_core::additional_magic::SPELLS {
        let d = world_core::additional_magic::definition(spell);
        let row = catalog
            .iter()
            .find(|r| r.id == spell as u16)
            .ok_or("Owned spell missing")?;
        let p = &row.numeric.prefix;
        let id = d.scroll as u32;
        items
            .seek(SeekFrom::Start(
                u64::from(id - 4096) * formats::scroll::RECORD_SIZE as u64,
            ))
            .map_err(|e| e.to_string())?;
        let mut bytes = [0; formats::scroll::RECORD_SIZE];
        items.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        let scroll =
            formats::scroll::ScrollRecord::decode(&bytes, id).map_err(|e| e.to_string())?;
        let levels = formats::scroll::recovery_initial_levels(row, &scroll)
            .map_err(|e| e.to_string())?
            .map(|l| l.unwrap_or(0));
        if row.name_bytes != d.label.as_bytes()
            || levels != d.initial_job_levels
            || (
                u16::from_le_bytes([p[10], p[11]]),
                u16::from(p[12]) * 15,
                u16::from(p[13]) * 15,
            ) != (d.mp, d.casting_ticks, d.recast_ticks)
        {
            return Err(format!("Owned recovery metadata mismatch: {}", d.label));
        }
        println!(
            "PASS owned {} spell={} scroll={} MP={} cast={} recast={} levels={levels:?}",
            d.label, spell as u16, id, d.mp, d.casting_ticks, d.recast_ticks
        );
    }
    if fountain {
        let r = formats::usable_item::UsableItemRecord::read_owned(&root, 4151)
            .map_err(|e| e.to_string())?;
        if r.name_bytes != b"Echo Drops"
            || r.japanese_name_bytes.is_empty()
            || u16::from_le_bytes(r.metadata[6..8].try_into().unwrap()) != 12
        {
            return Err("Owned Echo Drops identity/stack mismatch".into());
        }
        println!(
            "PASS owned Echo Drops4151 stack12; activation/recovery clocks explicitly approximated"
        );
    }
    let mut populations = Vec::new();
    let source = std::fs::read_to_string(&input).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let mut found = 0;
    let mut product = None;
    for line in source.lines() {
        if line.starts_with('#') || line == "FFXI_AREAS_V1" || line.is_empty() {
            rows.push(line.to_owned());
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if f.len() < 7 {
            return Err("Catalog has no shop column".into());
        }
        for v in f.iter_mut().skip(1) {
            if v != "-" {
                *v = base.join(&*v).to_string_lossy().into_owned();
            }
        }
        let area = asset_cache::area::read(Path::new(&f[2]))?;
        populations.push(area.clone());
        if area.binding().area_ordinal == 230 {
            let before = asset_cache::area_shop::read(Path::new(&f[6]), &area)?;
            if before.actor() != world_core::additional_magic::SUPPLIER {
                return Err("Wrong existing Southern supplier".into());
            }
            let mut offers = before.offers().to_vec();
            offers.extend(
                world_core::additional_magic::SPELLS.map(world_core::additional_magic::offer),
            );
            if fountain {
                offers.push(world_core::medicine::offer());
            }
            let after = world_core::area_shop::Definition::new(&area, before.actor(), offers)?;
            world_core::area_shop::Binding::new(&before).extend(&before, &after)?;
            if !world_core::additional_magic::validate_sources(&[&after])? {
                return Err("Recovery supply absent".into());
            }
            product = Some(after);
            f[6] = "southern-recovery.shop".into();
            found += 1;
        }
        rows.push(f.join("\t"));
    }
    if found != 1 {
        return Err("Need exactly one Southern San d'Oria".into());
    }
    if fountain && !world_core::nation_mission::finale::fountain::available_in(&populations)? {
        return Err("Fountain actor pack absent".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    asset_cache::area_shop::write(&out.join("southern-recovery.shop"), &product.unwrap())?;
    for (name, expected) in [
        (
            "additional-magic.rules",
            world_core::additional_magic::SOURCE,
        ),
        (
            "recovery-magic.rules",
            world_core::additional_magic::RECOVERY_SOURCE,
        ),
        (
            "recovery-supply.rules",
            world_core::additional_magic::SUPPLY_SOURCE,
        ),
        (
            "companion-recovery.rules",
            world_core::party_battle::ADDITIONAL_SOURCE,
        ),
    ] {
        std::fs::write(out.join(name), expected).map_err(|e| e.to_string())?;
    }
    // Exact predecessor capability files only; no landscape/rig/source rewrites.
    for entry in std::fs::read_dir(base).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "rules") {
            let name = path.file_name().ok_or("Rule filename")?;
            if out.join(name).exists() {
                return Err("Predecessor already has recovery rules".into());
            }
            let b = std::fs::read(&path).map_err(|e| e.to_string())?;
            if b.len() > 256 * 1024 {
                return Err("Rule copy exceeds bound".into());
            }
            std::fs::write(out.join(name), b).map_err(|e| e.to_string())?;
        }
    }
    if fountain {
        for (name, expected) in world_core::nation_mission::finale::fountain::PACK_MARKERS
            .into_iter()
            .chain([
                ("medicine.rules", world_core::medicine::SOURCE),
                ("medicine-supply.rules", world_core::medicine::SUPPLY_SOURCE),
            ])
        {
            let path = out.join(name);
            if path.exists()
                && std::fs::read(&path).map_err(|e| e.to_string())? != expected.as_bytes()
            {
                return Err("Conflicting Fountain marker".into());
            }
            if !path.exists() {
                std::fs::write(path, expected).map_err(|e| e.to_string())?;
            }
        }
    }
    std::fs::write(out.join("world-recovery.areas"), rows.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    println!(
        "PASS additive Valeriano offline supplies; metadata-only stage {}",
        out.display()
    );
    Ok(())
}
