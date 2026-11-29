//! Bounded owned stat-gear audit and exclusive additive catalog overlay.
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("bake_attributes BASE_CATALOG NEW_STAGE; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let open = |slot| {
        let r = tables.resolve(slot).ok_or("Owned armor slot absent")?;
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &r))
            .map_err(|e| e.to_string())
    };
    let mut en = open(76)?;
    let mut jp = open(7)?;
    let read = |f: &mut std::fs::File, id: u32| -> Result<Vec<u8>, String> {
        f.seek(SeekFrom::Start(
            u64::from(id - 10240) * formats::armor::RECORD_SIZE as u64,
        ))
        .map_err(|e| e.to_string())?;
        let mut b = vec![0; formats::armor::RECORD_SIZE];
        f.read_exact(&mut b).map_err(|e| e.to_string())?;
        Ok(b)
    };
    world_core::attributes::validate_definition()?;
    for a in world_core::stat_gear::catalog()? {
        let id = a.item as u32;
        let owned = formats::armor::StatArmorRecord::decode_pair(
            &read(&mut en, id)?,
            &read(&mut jp, id)?,
            id,
        )
        .map_err(|e| e.to_string())?;
        if (
            owned.level,
            owned.slots,
            owned.jobs,
            owned.races_raw,
            owned.defense,
            owned.modifiers,
            owned.name.as_slice(),
            owned.flags_raw & 0x8000 != 0,
        ) != (
            u16::from(a.level),
            a.slots,
            a.jobs,
            0x1fe,
            a.defense,
            a.modifiers,
            a.item.label().as_bytes(),
            a.item.stars_rare(),
        ) {
            return Err(format!("Owned stat gear differs: {}", a.item.label()));
        }
        println!(
            "PASS owned {} id={id} level={} slots={:04x} DEF={} attributes={:?} unique={}",
            a.item.label(),
            a.level,
            a.slots,
            a.defense,
            a.modifiers,
            a.item.stars_rare()
        );
    }
    let input = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = input.parent().ok_or("Catalog parent")?;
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
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) {
        return Err("Use external target staging outside source/owned install".into());
    }
    let mut text = String::new();
    std::fs::File::open(&input)
        .map_err(|e| e.to_string())?
        .take(2 * 1024 * 1024 + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 2 * 1024 * 1024 {
        return Err("Catalog exceeds bound".into());
    }
    let mut lines = Vec::new();
    let mut product = None;
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            lines.push(line.to_owned());
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if f.len() < 7 {
            return Err("Catalog shop column missing".into());
        }
        for value in f.iter_mut().skip(1).filter(|v| *v != "-") {
            *value = base.join(&*value).to_string_lossy().into_owned();
        }
        let area = asset_cache::area::read(Path::new(&f[2]))?;
        if area.binding().area_ordinal == 230 {
            if product.is_some() {
                return Err("Duplicate Southern supplier population".into());
            }
            let before = asset_cache::area_shop::read(Path::new(&f[6]), &area)?;
            if !world_core::stoneskin::validate_sources(&[&before])?
                || world_core::stat_gear::validate_sources(&[&before])?
            {
                return Err("Need exact Stoneskin predecessor, no stat gear offers".into());
            }
            let mut offers = before.offers().to_vec();
            offers.extend(world_core::stat_gear::offers()?);
            let after = world_core::area_shop::Definition::new(&area, before.actor(), offers)?;
            world_core::area_shop::Binding::new(&before).extend(&before, &after)?;
            if !world_core::stat_gear::validate_sources(&[&after])? {
                return Err("Incomplete stat supplies".into());
            }
            product = Some(after);
            f[6] = "southern-stat-gear.shop".into();
        }
        lines.push(f.join("\t"));
    }
    let shop = product.ok_or("Southern supplier missing")?;
    let mut rules = Vec::new();
    for entry in std::fs::read_dir(base).map_err(|e| e.to_string())? {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.extension()
            .is_some_and(|e| e == "rules" || e == "connections")
        {
            let name = p.file_name().ok_or("Rule filename")?.to_owned();
            if name == "attributes.rules" || name == "stat-gear.rules" {
                return Err("Attribute policies already present".into());
            }
            let mut bytes = Vec::new();
            std::fs::File::open(&p)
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
    asset_cache::area_shop::write(&out.join("southern-stat-gear.shop"), &shop)?;
    for (name, bytes) in rules {
        std::fs::write(out.join(name), bytes).map_err(|e| e.to_string())?;
    }
    for (name, source) in [
        ("attributes.rules", world_core::attributes::SOURCE),
        ("stat-gear.rules", world_core::stat_gear::SOURCE),
    ] {
        std::fs::write(out.join(name), source).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join("world-attributes.areas"), lines.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    println!("PASS exclusive additive14-item attribute overlay {}; no terrain/models/fonts/profile writes; post50 base stats remain approximate",out.display());
    Ok(())
}
