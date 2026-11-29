//! Independently verify owned spell/scroll data and author the offline supplier.
use std::path::{Path, PathBuf};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err(
            "bake_support_magic <melee package> <new staging directory>; FFXI_DATA_DIR required"
                .into(),
        );
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?);
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let load = |slot| {
        std::fs::read(formats::ftable::FileTables::path_for(
            &root,
            &tables.resolve(slot).unwrap(),
        ))
        .map_err(|e| e.to_string())
    };
    let catalog = formats::spell_catalog::decode(&load(11)?, &load(55702)?, &load(55734)?)
        .map_err(|e| e.to_string())?;
    let items = load(5)?;
    for e in world_core::support_magic::catalog() {
        let d = &e.definition;
        let row = &catalog[d.spell as usize];
        let p = &row.numeric.prefix;
        let id = d.scroll as u32;
        let at = (id - 4096) as usize * formats::scroll::RECORD_SIZE;
        let scroll = formats::scroll::ScrollRecord::decode(
            &items[at..at + formats::scroll::RECORD_SIZE],
            id,
        )
        .map_err(|e| e.to_string())?;
        let levels = formats::scroll::support_initial_levels(row, &scroll)
            .map_err(|e| format!("{}: {e}", d.label))?
            .map(|l| l.unwrap_or(0));
        if row.name_bytes != d.label.as_bytes()
            || levels != d.initial_job_levels
            || (
                u16::from_le_bytes([p[10], p[11]]),
                u16::from(p[12]) * 15,
                u16::from(p[13]) * 15,
            ) != (d.mp, d.casting_ticks, d.recast_ticks)
        {
            return Err(format!("Owned magic metadata differs: {}", d.label));
        }
        println!(
            "PASS owned {} spell={} scroll={} MP={} cast={}/60s recast={}/60s levels={:?}",
            d.label, d.spell as u16, id, d.mp, d.casting_ticks, d.recast_ticks, levels
        );
    }
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = Path::new(&args[1]);
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let area = asset_cache::area::read(&base.join("mhaura-clouds.area"))?;
    // Celestina is an existing owned/source-bound clue actor. Additional scroll
    // stock is an explicit offline service, not a claim about her retail shop.
    // The Mhaura offline service carries both the support-spell stock and the
    // party-recovery scrolls. Keeping them on the same existing Celestina actor
    // means every newly learned tier remains reachable through ordinary paid
    // acquisition after the support-magic upgrade.
    let shop = world_core::area_shop::Definition::new(
        &area,
        world_core::support_magic::SUPPLIER,
        world_core::support_magic::catalog()
            .iter()
            .chain(world_core::party_magic::catalog())
            .map(|e| world_core::area_shop::Offer {
                item: e.definition.scroll.item(),
                buy: e.buy,
                sell: 0,
            })
            .collect(),
    )?;
    asset_cache::area_shop::write(&out.join("mhaura-support-magic.shop"), &shop)?;
    let mut lines = vec!["FFXI_AREAS_V1".to_string()];
    for line in std::fs::read_to_string(base.join("world-melee.areas"))
        .map_err(|e| e.to_string())?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "FFXI_AREAS_V1")
    {
        let mut f: Vec<String> = line.split('\t').map(str::to_owned).collect();
        let mhaura = f[2] == "mhaura-clouds.area";
        for v in f.iter_mut().skip(1) {
            if v != "-" {
                *v = base.join(&*v).to_string_lossy().into_owned();
            }
        }
        if mhaura {
            f[6] = "mhaura-support-magic.shop".into();
        }
        lines.push(f.join("\t"));
    }
    std::fs::write(
        out.join("world-support-magic-assembly.areas"),
        lines.join("\n") + "\n",
    )
    .map_err(|e| e.to_string())?;
    println!(
        "PASS{} verified support and party spell/scroll rows; offline Celestina supply; output {}",
        world_core::support_magic::catalog().len() + world_core::party_magic::catalog().len(),
        out.display()
    );
    Ok(())
}
