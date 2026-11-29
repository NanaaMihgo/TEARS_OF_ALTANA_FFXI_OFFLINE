//! Verify selected owned bilingual armor metadata and author the small supply
//! sidecar/assembly. No landscape conversion, implementation import or profiles.
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err(
            "bake_equipment <inventory package> <new output directory>; requires FFXI_DATA_DIR"
                .into(),
        );
    }
    let data = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?);
    let tables = formats::ftable::FileTables::open(&data).map_err(|e| e.to_string())?;
    let mut en = std::fs::File::open(formats::ftable::FileTables::path_for(
        &data,
        &tables.resolve(76).ok_or("Missing owned armor slot76")?,
    ))
    .map_err(|e| e.to_string())?;
    let mut jp = std::fs::File::open(formats::ftable::FileTables::path_for(
        &data,
        &tables.resolve(7).ok_or("Missing owned armor slot7")?,
    ))
    .map_err(|e| e.to_string())?;
    let read = |file: &mut std::fs::File, id: u32| -> Result<Vec<u8>, String> {
        file.seek(SeekFrom::Start(
            u64::from(id - 10240) * formats::armor::RECORD_SIZE as u64,
        ))
        .map_err(|e| e.to_string())?;
        let mut b = vec![0; formats::armor::RECORD_SIZE];
        file.read_exact(&mut b).map_err(|e| e.to_string())?;
        Ok(b)
    };
    for a in world_core::loadout::catalog()? {
        let id = a.item as u32;
        let owned =
            formats::armor::ArmorRecord::decode_pair(&read(&mut en, id)?, &read(&mut jp, id)?, id)
                .map_err(|e| e.to_string())?;
        if (
            owned.level,
            owned.slots,
            owned.jobs,
            owned.defense,
            owned.races_raw,
            owned.name.as_slice(),
        ) != (
            u16::from(a.level),
            a.slots,
            a.jobs,
            a.defense,
            0x1fe,
            a.item.label().as_bytes(),
        ) {
            return Err(format!("Armor metadata mismatch for {id}"));
        }
        println!(
            "PASS owned armor {id} {} level={} slots={:04x} jobs={:08x} DEF={}",
            a.item.label(),
            a.level,
            a.slots,
            a.jobs,
            a.defense
        );
    }
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = Path::new(&args[1]);
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let area = asset_cache::area::read(&base.join("southern-sandoria-clouds.area"))?;
    let old = asset_cache::area_shop::read(&base.join("southern-sandoria-clouds.shop"), &area)?;
    let new = old.with_armor(&area)?;
    asset_cache::area_shop::write(&out.join("southern-sandoria-equipment.shop"), &new)?;
    let mut lines = vec!["FFXI_AREAS_V1".to_string()];
    for line in std::fs::read_to_string(base.join("world-inventory.areas"))
        .map_err(|e| e.to_string())?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "FFXI_AREAS_V1")
    {
        let mut f: Vec<String> = line.split('\t').map(str::to_owned).collect();
        for value in f.iter_mut().skip(1) {
            if value != "-" {
                *value = base.join(&*value).to_string_lossy().into_owned();
            }
        }
        if f[1] == base.join("sandoria.bin").to_string_lossy() {
            f[6] = "southern-sandoria-equipment.shop".into();
        }
        lines.push(f.join("\t"));
    }
    std::fs::write(
        out.join("world-equipment-assembly.areas"),
        lines.join("\n") + "\n",
    )
    .map_err(|e| e.to_string())?;
    println!(
        "PASS source-verified22-item armor supply, {} offers; output {}",
        new.offers().len(),
        out.display()
    );
    Ok(())
}
