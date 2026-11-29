//! Read-only owned identities for San d'Oria8-1 through9-2. Names alone do
//! not prove spawn positions, quest associations, models or gameplay rules.
use formats::{
    entity_names::{AreaNames, EntityNames},
    ftable::FileTables,
};
use std::{io::Read, path::Path};
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if !matches!(a.len(), 1 | 2) {
        return Err("audit_nation_finale OWNED_INSTALL [FINALE_LAND_STAGE]".into());
    }
    let root = Path::new(&a[0]).canonicalize().map_err(|e| e.to_string())?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing owned source")?;
        let p = FileTables::path_for(&root, &r)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !p.starts_with(&root) {
            return Err("Source escaped owned root".into());
        }
        let mut b = Vec::new();
        std::fs::File::open(p)
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned source exceeds bound".into());
        }
        Ok(b)
    };
    let names = AreaNames::decode(&read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?)
    .map_err(|e| e.to_string())?;
    let areas = [
        "Quicksand Caves",
        "Temple of Uggalepih",
        "Den of Rancor",
        "Yhoator Jungle",
        "Yuhtunga Jungle",
        "Kazham",
        "Kuftal Tunnel",
        "Cape Teriggan",
        "Valley of Sorrows",
        "The Eldieme Necropolis",
        "Batallia Downs",
        "Xarcabard",
        "Chateau d'Oraguille",
        "Qu'Bia Arena",
    ];
    let selected = [
        "Honor",
        "Valor",
        "Fountain of Kings",
        "Temple Guardian",
        "Nio-A",
        "Nio-Hum",
        "Granite Door",
        "Tonberry Stabber",
        "Tonberry Slasher",
        "Suparna",
        "Suparna Fledgling",
        "Death Clan Destroyer",
        "Yukvok of Clan Death",
        "Rallbrog of Clan Death",
        "Vangknok of Clan Death",
        "Worgbut of Clan Death",
        "Warlord Rojgnoj",
        "Rojgnoj's Left Hand",
        "Rojgnoj's Right Hand",
        "Trion",
        "Rahal",
        "Halver",
        "Burning Circle",
        "???",
    ];
    for name in areas {
        let ordinal = (1..298)
            .find(|i| names.get(*i).is_some_and(|s| s == name.as_bytes()))
            .ok_or(format!("Owned area absent: {name}"))?;
        let b = read(6720 + ordinal as usize, formats::entity_names::MAX_BYTES)?;
        let entities = EntityNames::decode(&b).map_err(|e| e.to_string())?;
        if entities
            .inferred_area(&names)
            .is_none_or(|a| a.ordinal != ordinal)
        {
            return Err("Area/entity source join differs".into());
        }
        println!(
            "AREA {ordinal} {name} source={:016x} slot={}",
            world_core::area::fingerprint(&b),
            6720 + ordinal as usize
        );
        for row in entities
            .rows()
            .iter()
            .filter(|r| selected.iter().any(|n| r.name_bytes == n.as_bytes()))
        {
            println!(
                "OWNED area{ordinal} row{} actor{:#010x} {}",
                row.row,
                row.id,
                String::from_utf8_lossy(row.name_bytes)
            );
        }
    }
    for (ordinal, id, _) in world_core::nation_mission::finale::required_actors() {
        let b = read(6720 + ordinal as usize, formats::entity_names::MAX_BYTES)?;
        let rows = EntityNames::decode(&b).map_err(|e| e.to_string())?;
        if rows.candidates(id).count() != 1 {
            return Err(format!(
                "Missing/ambiguous required finale actor{ordinal}/{id:#010x}"
            ));
        }
    }
    let extent = formats::general_item::ROWS * formats::general_item::RECORD_SIZE;
    let en = read(73, extent)?;
    let jp = read(4, extent)?;
    if en.len() != extent || jp.len() != extent {
        return Err("Unexpected owned item resource extent".into());
    }
    let mut found = 0;
    for id in 1..formats::general_item::ROWS {
        let at = id * formats::general_item::RECORD_SIZE;
        if let Ok(row) = formats::general_item::GeneralItemRecord::decode_pair(
            &en[at..at + formats::general_item::RECORD_SIZE],
            &jp[at..at + formats::general_item::RECORD_SIZE],
            id as u32,
        ) {
            if row.name_bytes == b"Prelate Key" || row.name_bytes == b"San d'Orian Flag" {
                println!(
                    "OWNED item{} {}",
                    row.item_id,
                    String::from_utf8_lossy(&row.name_bytes)
                );
                found += 1;
            }
        }
    }
    if found != 2 {
        return Err("Required owned Prelate Key/flag identities unresolved".into());
    }
    if let Some(stage) = a.get(1) {
        for (ordinal, stem, relative) in [
            (208, "quicksand", "ROM2/12/120.DAT"),
            (159, "uggalepih", "ROM2/0/10.DAT"),
            (250, "kazham", "ROM2/0/25.DAT"),
            (123, "yuhtunga", "ROM2/0/4.DAT"),
            (124, "yhoator", "ROM2/0/5.DAT"),
            (174, "kuftal", "ROM2/0/14.DAT"),
            (113, "teriggan", "ROM2/0/0.DAT"),
            (128, "sorrows", "ROM2/0/7.DAT"),
        ] {
            let path = root
                .join(relative)
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if !path.starts_with(&root) {
                return Err("Landscape escaped owned root".into());
            }
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .map_err(|e| e.to_string())?
                .take(128 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > 128 * 1024 * 1024 {
                return Err("Landscape exceeds bound".into());
            }
            let expected = world_core::area::fingerprint(&bytes)
                ^ world_core::area::fingerprint(b"FFXI engine world: upward Y reflection v1");
            let bundle = asset_cache::bundle::ExplorationBundle::read(
                &Path::new(stage).join(format!("{stem}-raw.bin")),
            )?;
            if bundle.zone != expected || bundle.visual.is_none() {
                return Err(format!(
                    "Landscape/cache identity or visuals differ: {ordinal}"
                ));
            }
            println!("LAND {ordinal} {relative} {expected:016x} collision={} visual={} textures={} source-bytes={}",bundle.terrain.triangle_count(),bundle.visual.as_ref().unwrap().0.triangle_count(),bundle.visual.as_ref().unwrap().1.images.len(),bytes.len());
        }
    }
    println!("PASS owned names/source joins only; placements, encounter roles, routes, quest and item rules require separate verification");
    Ok(())
}
