//! Treasures of Aht Urhgan finale stage (checkpoint 28I). Reads the
//! 142-area `toau-working-r9` stage, never changes it, and writes a NEW
//! catalog directory that carries every r9 file byte for byte (zone bundles,
//! models and caches by hard link; sidecars, rules, route catalogs and notes
//! copied), with the area catalog's rows into r9 re-pointed here, and adds
//! only the exact `toau-finale.rules` policy
//! (`world_core::content_policies::TOAU_FINALE`). No zone, population,
//! sidecar, rig or passage changes.
//!
//! The finale's speakers are already in the stage: Naja Salaheem (a
//! Whitegate resident) and the Imperial Whitegate (the 28E session speaker);
//! both are checked here against Whitegate's owned name table. The finale
//! rewards are owned items: the Imperial Standard (general item 129) and
//! Balrahn's, Ulthalam's and Jalzahn's Rings and the Glory Crown (armor rows
//! 15807-15809 and 16070), each id and English name checked here against the
//! owned item tables (`world_core::inventory::Item`'s ids and labels). No
//! stat, slot or furnishing meaning is read. Never opens profiles.
//! FFXI_DATA_DIR is read only for the owned name and item tables.
use asset_cache::area;
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use world_core::{
    aht_urhgan_zones as az,
    content_policies::{self, TOAU_FINALE},
    toau_chapter_five as ch5, toau_chapter_four as ch4, toau_chapter_six as ch6,
    toau_chapter_three as ch3, toau_chapter_two as ch2, toau_missions as tm,
};

const AREAS: usize = 142;
const CATALOG: &str = "world-toau.areas";
const CONNECTIONS: [&str; 3] = [
    "world-toau.connections",
    "rank-ten.connections",
    "jungle.connections",
];
const PREDECESSOR_NOTE: &str = "TOAU-CHAPTER-SIX-STAGING.txt";
const NOTE: &str = "TOAU-FINALE-STAGING.txt";
/// Owned general-item and armor tables: English and Japanese logical slots.
const GENERAL: (usize, usize) = (73, 4);
const ARMOR: (usize, usize) = (76, 7);
const ARMOR_FIRST: u32 = 10240;
const ARMOR_ROWS: u64 = 6144;

fn canonical(s: &Path) -> Result<PathBuf, String> {
    s.canonicalize()
        .map_err(|e| format!("{}: {e}", s.display()))
}
fn same_bytes(a: &Path, b: &Path) -> Result<bool, String> {
    Ok(std::fs::read(a).map_err(|e| e.to_string())?
        == std::fs::read(b).map_err(|e| e.to_string())?)
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("bake_toau_finale TOAU_R9_STAGE NEW_STAGE_DIR; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = canonical(Path::new(&args[0]))?;
    let out = Path::new(&args[1]);
    let parent = canonical(out.parent().ok_or("Output parent")?)?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) || out.exists() {
        return Err("Use a NEW private stage directory under target/".into());
    }
    if base == out || out.starts_with(&base) {
        return Err("The predecessor stage stays unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || base.join(NOTE).exists()
        || base.join(TOAU_FINALE.name).exists()
        || std::fs::read(base.join(content_policies::TOAU.name)).map_err(|e| e.to_string())?
            != content_policies::TOAU.source.as_bytes()
    {
        return Err(
            "Predecessor must be the toau-working-r9 stage with the exact toau.rules".into(),
        );
    }
    content_policies::validate_definition()?;
    tm::validate_definition()?;

    // 1. Owned tables, read within bounds.
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let path_of = |slot| -> Result<PathBuf, String> {
        let r = tables.resolve(slot).ok_or("Missing owned slot")?;
        let p = canonical(&formats::ftable::FileTables::path_for(&root, &r))?;
        if !p.starts_with(&root) {
            return Err("Owned source escaped root".into());
        }
        Ok(p)
    };
    let record = |slot, rows: u64, row: u64| -> Result<Vec<u8>, String> {
        let mut f = std::fs::File::open(path_of(slot)?).map_err(|e| e.to_string())?;
        let size = 3072u64;
        if f.metadata().map_err(|e| e.to_string())?.len() != rows * size || row >= rows {
            return Err(format!("Unexpected owned item table extent (slot {slot})"));
        }
        f.seek(SeekFrom::Start(row * size))
            .map_err(|e| e.to_string())?;
        let mut b = vec![0; size as usize];
        f.read_exact(&mut b).map_err(|e| e.to_string())?;
        Ok(b)
    };
    // The finale rewards: owned ids and English names.
    let standard = formats::general_item::GeneralItemRecord::decode_pair(
        &record(
            GENERAL.0,
            formats::general_item::ROWS as u64,
            tm::STANDARD as u64,
        )?,
        &record(
            GENERAL.1,
            formats::general_item::ROWS as u64,
            tm::STANDARD as u64,
        )?,
        tm::STANDARD as u32,
    )
    .map_err(|e| e.to_string())?;
    if standard.name_bytes != tm::STANDARD.label().as_bytes() {
        return Err("Owned general item 129 is not the Imperial Standard".into());
    }
    println!(
        "PASS owned item {} {} (general table, slots {}/{})",
        standard.item_id,
        tm::STANDARD.label(),
        GENERAL.0,
        GENERAL.1
    );
    for item in tm::RINGS.into_iter().chain([tm::CROWN]) {
        let id = item as u32;
        let row = u64::from(id - ARMOR_FIRST);
        let name = formats::armor::decode_name_pair(
            &record(ARMOR.0, ARMOR_ROWS, row)?,
            &record(ARMOR.1, ARMOR_ROWS, row)?,
            id,
        )
        .map_err(|e| e.to_string())?;
        if name != item.label().as_bytes() {
            return Err(format!("Owned armor row {id} is not {}", item.label()));
        }
        println!(
            "PASS owned item {id} {} (armor table, slots {}/{})",
            item.label(),
            ARMOR.0,
            ARMOR.1
        );
    }
    // The finale speakers: owned rows of Whitegate's name table.
    let z = az::AHT_URHGAN_WHITEGATE;
    let mut bytes = Vec::new();
    std::fs::File::open(path_of(z.entity_slot() as usize)?)
        .map_err(|e| e.to_string())?
        .take(formats::entity_names::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let names = formats::entity_names::EntityNames::decode(&bytes).map_err(|e| e.to_string())?;
    let naja = az::WHITEGATE_RESIDENTS[0];
    let gate = ch3::IMPERIAL_WHITEGATE;
    for (row, id, name) in [
        (naja.row, naja.id, naja.name),
        (gate.row, gate.id, gate.name),
    ] {
        if !names
            .rows()
            .iter()
            .any(|r| r.row == row as usize && r.id == id && r.name_bytes == name.as_bytes())
        {
            return Err(format!(
                "{name} is not owned row {row} of Whitegate's table"
            ));
        }
        println!("PASS speaker {name} {id:#010x} row{row} (Aht Urhgan Whitegate)");
    }

    // 2. Predecessor catalog: every row parsed; rows into r9 re-pointed.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    for line in std::fs::read_to_string(base.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows.push(line.to_owned());
            continue;
        }
        let f = line.split('\t').collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog row".into());
        }
        populations.push(area::read(Path::new(f[2]))?);
        rows.push(
            f.iter()
                .map(|col| {
                    let p = Path::new(col);
                    if *col != "-" && p.parent() == Some(base.as_path()) {
                        out.join(p.file_name().unwrap()).display().to_string()
                    } else {
                        (*col).to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\t"),
        );
    }
    if populations.len() != AREAS {
        return Err(format!(
            "Expected the {AREAS}-area toau-working-r9 catalog, found {}",
            populations.len()
        ));
    }
    if !az::missions_in(&populations)?
        || !az::validate_chapter_one(&populations)?
        || !ch2::validate_chapter_two(&populations)?
        || !ch3::validate_chapter_three(&populations)?
        || !ch4::validate_chapter_four(&populations)?
        || !ch5::validate_chapter_five(&populations)?
        || !ch6::validate_chapter_six(&populations)?
    {
        return Err("Predecessor is not the 28H Aht Urhgan shape".into());
    }
    let whitegate = populations
        .iter()
        .find(|p| p.binding().area_ordinal == z.area && p.binding().scene == z.scene)
        .ok_or("Predecessor lacks Aht Urhgan Whitegate")?;
    if whitegate.actor(naja.id).is_none() || whitegate.actor(gate.id).is_some() {
        return Err("Whitegate must hold Naja Salaheem and leave the gate a session actor".into());
    }
    let connections =
        std::fs::read_to_string(base.join(CONNECTIONS[0])).map_err(|e| e.to_string())?;
    for copy in &CONNECTIONS[1..] {
        if std::fs::read_to_string(base.join(copy)).map_err(|e| e.to_string())? != connections {
            return Err(format!("Predecessor {copy} differs from its route catalog"));
        }
    }
    let graph = world_host::connections::Graph::parse(connections.as_bytes())?;
    let scenes = populations
        .iter()
        .map(|a| a.binding().scene)
        .collect::<Vec<_>>();
    graph.validate_catalog(&scenes)?;

    // 3. New stage: r9 carried byte for byte and the finale policy added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG {
            continue;
        }
        if p.is_dir() {
            std::fs::create_dir(out.join(&name)).map_err(|e| e.to_string())?;
            for f in std::fs::read_dir(&p).map_err(|e| e.to_string())? {
                let q = f.map_err(|e| e.to_string())?.path();
                if q.is_dir() {
                    return Err(format!("Unexpected nested directory in {name}"));
                }
                std::fs::hard_link(&q, out.join(&name).join(q.file_name().ok_or("Name")?))
                    .map_err(|e| e.to_string())?;
            }
        } else if name.ends_with(".bin") {
            std::fs::hard_link(&p, out.join(&name)).map_err(|e| e.to_string())?;
        } else {
            std::fs::copy(&p, out.join(&name)).map_err(|e| e.to_string())?;
            if !same_bytes(&p, &out.join(&name))? {
                return Err(format!("Carried {name} differs"));
            }
        }
        carried += 1;
    }
    std::fs::write(out.join(TOAU_FINALE.name), TOAU_FINALE.source).map_err(|e| e.to_string())?;
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    // The written catalog reads back to exactly the r9 populations.
    let mut reread = Vec::new();
    for line in std::fs::read_to_string(out.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "FFXI_AREAS_V1")
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if f.iter()
            .any(|c| Path::new(c).parent() == Some(base.as_path()))
        {
            return Err("A row still points into the predecessor".into());
        }
        reread.push(area::read(Path::new(f[2]))?);
    }
    if reread != populations {
        return Err("The written catalog differs".into());
    }
    std::fs::write(
        out.join(NOTE),
        format!(
            "Private Treasures of Aht Urhgan finale stage (checkpoint 28I), not a published release.\n\
Predecessor stage: {}\n\
Every predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules, route catalogs and notes copied); rows that pointed into the predecessor are re-pointed here and every other row is verbatim. No zone, population, sidecar, rig or passage is added or changed.\n\
Added: toau-finale.rules (exact world_core::content_policies::TOAU_FINALE): missions 45 Ragnarok and 48 Eternal Mercenary at Naja Salaheem (owned Whitegate row {}), 46 Imperial Coronation and 47 The Empress Crowned at the Imperial Whitegate (owned Whitegate row {}, the 28E session speaker). Completing 48 completes the line.\n\
Rewards are owned items, ids and English names checked against the owned item tables: Imperial Standard (general 129) with one ring chosen from Balrahn's Ring (15807), Ulthalam's Ring (15808) or Jalzahn's Ring (15809) at The Empress Crowned, and the Glory Crown (16070) at Eternal Mercenary. Identity only: no equipment stats or furnishing effects.\n\
Not modelled: the palace attire and unarmed checks of Imperial Coronation, retail's deferred ring choice and its later exchange at Nadeey, the epilogue quests and the Nashmeira trust.\n\
No profiles were opened.\n",
            base.display(),
            naja.row,
            gate.row
        ),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "PASS Aht Urhgan finale stage {}: {} areas / {} walking edges / {carried} carried entries; added {}. No profile changes.",
        out.display(),
        populations.len(),
        graph.edges().len(),
        TOAU_FINALE.name
    );
    Ok(())
}
