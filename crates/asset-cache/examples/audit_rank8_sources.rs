//! Read-only owned rank7 mission identity and landscape audit. This does not
//! infer NPC placements, jobs, timings, encounter stats or quest associations.
use formats::{
    entity_names::{AreaNames, EntityNames},
    ftable::FileTables,
};
use std::{io::Read, path::Path};
use world_core::nation_mission::rank_seven as rank;
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("audit_rank8_sources OWNED_INSTALL BOSTAUNIEUX_BUNDLE".into());
    }
    let root = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot: usize, bound: usize| -> Result<Vec<u8>, String> {
        let reference = tables.resolve(slot).ok_or("Missing owned slot")?;
        let path = FileTables::path_for(&root, &reference)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("Source escaped owned install".into());
        }
        let mut data = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() > bound {
            return Err("Owned source exceeds bound".into());
        }
        Ok(data)
    };
    let names = AreaNames::decode(&read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?)
    .map_err(|e| e.to_string())?;
    if names.get(167) != Some(b"Bostaunieux Oubliette".as_slice()) {
        return Err("Owned area167 differs".into());
    }
    for (ordinal, id, expected) in [
        (
            231,
            world_core::nation_mission::PAPAL_CHAMBERS,
            "Door:Papal Chambers",
        ),
        (100, rank::MARAUDER, "Marauder Dvogzog"),
        (100, rank::FIELD_TRIGGER, "???"),
        (167, rank::SEWER_ATTENDANT, "Couchatorage"),
        (167, rank::SEWER_LID, "Sewer Lid"),
        (139, rank::CIRCLE, "Burning Circle"),
        (139, rank::ORCS[0], "Darokbok of Clan Reaper"),
        (139, rank::ORCS[1], "Jagidbod of Clan Reaper"),
        (139, rank::ORCS[2], "Derakbak of Clan Wolf"),
        (139, rank::ORCS[3], "Reaper Clan Warmachine"),
        (139, rank::ORCS[4], "Wolf Clan Warmachine"),
    ] {
        let data = read(6720 + ordinal, formats::entity_names::MAX_BYTES)?;
        let entities = EntityNames::decode(&data).map_err(|e| e.to_string())?;
        if entities
            .inferred_area(&names)
            .is_none_or(|a| a.ordinal as usize != ordinal)
            || !entities
                .rows()
                .iter()
                .any(|r| r.id == id && r.name_bytes == expected.as_bytes())
        {
            return Err(format!(
                "Owned identity differs: area{ordinal}/{id:#010x}/{expected}"
            ));
        }
        println!("PASS owned area{ordinal} actor{id:#010x} {expected}; type/placement/behavior remain authored");
    }
    let arena_bytes = read(6859, formats::entity_names::MAX_BYTES)?;
    let arena_names = EntityNames::decode(&arena_bytes).map_err(|e| e.to_string())?;
    for row in arena_names
        .rows()
        .iter()
        .filter(|r| r.name_bytes.windows(6).any(|s| s == b"Wyvern"))
    {
        println!(
            "OWNED Horlais pet candidate {:#010x}: {}; association not inferred from name",
            row.id,
            String::from_utf8_lossy(row.name_bytes)
        );
    }
    let path = root
        .join("ROM/0/108.DAT")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(&root) {
        return Err("Landscape escaped owned root".into());
    }
    let source = std::fs::read(path).map_err(|e| e.to_string())?;
    let scene = world_core::area::fingerprint(&source)
        ^ world_core::area::fingerprint(b"FFXI engine world: upward Y reflection v1");
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[1]))?;
    if scene != rank::BOSTAUNIEUX || scene != bundle.zone {
        return Err("Bostaunieux owned landscape/cache identity differs".into());
    }
    println!("PASS Bostaunieux167 ROM/0/108.DAT source/cache={scene:016x};{}collision triangles. Landscape only; no route, quest activation or publication claimed",bundle.terrain.triangle_count());
    Ok(())
}
