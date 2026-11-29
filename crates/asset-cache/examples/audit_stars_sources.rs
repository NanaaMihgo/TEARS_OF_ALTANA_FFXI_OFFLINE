//! Read-only owned testimony/usable-item and actor identity audit. Names do not
//! imply spawns, job associations, battlefield behavior or loot probabilities.
use formats::{
    entity_names::EntityNames, ftable::FileTables, general_item::GeneralItemRecord,
    usable_item::UsableItemRecord,
};
use std::{io::Read, path::Path};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 1 {
        return Err("audit_stars_sources OWNED_INSTALL".into());
    }
    let root = Path::new(&args[0]);
    for (i, expected) in [
        "War. Testimony",
        "Mnk. Testimony",
        "Whm. Testimony",
        "Blm. Testimony",
        "Rdm. Testimony",
        "Thf. Testimony",
    ]
    .into_iter()
    .enumerate()
    {
        let item = world_core::limit_break::stars::TESTIMONIES[i];
        let row = GeneralItemRecord::read_owned(root, item as u32).map_err(|e| e.to_string())?;
        if row.name_bytes != expected.as_bytes() {
            return Err(format!("Owned testimony identity differs: {}", item as u32));
        }
        println!(
            "PASS owned testimony {} -> job {:?}",
            row.item_id,
            item.testimony_job().unwrap()
        );
    }
    let warp = UsableItemRecord::read_owned(root, world_core::inventory::Item::InstantWarp as u32)
        .map_err(|e| e.to_string())?;
    if warp.name_bytes != b"Instant Warp" {
        return Err("Owned Instant Warp identity differs".into());
    }
    println!("PASS owned Instant Warp4181; effects/rarity are documented gameplay policy");
    let tables = FileTables::open(root).map_err(|e| e.to_string())?;
    for (ordinal, id, name) in [
        (147, 0x01093189, "Ancient Quadav"),
        (151, 0x0109717f, "Yagudo Flagellant"),
        (151, 0x0109719f, "Yagudo High Priest"),
        (147, 0x0109319a, "Sapphire Quadav"),
        (148, 0x01094009, "Ruby Quadav"),
        (147, 0x01093199, "Platinum Quadav"),
        (139, 0x0108b019, "Maat"),
        (139, 0x0108b01c, "Maat"),
        (146, 0x01092019, "Maat"),
        (146, 0x0109201c, "Maat"),
        (144, 0x01090022, "Maat"),
        (144, 0x01090025, "Maat"),
        (139, 0x0108b223, "Burning Circle"),
    ] {
        let slot = 6720 + ordinal;
        let reference = tables.resolve(slot).ok_or("Missing entity source")?;
        let mut bytes = Vec::new();
        std::fs::File::open(FileTables::path_for(root, &reference))
            .map_err(|e| e.to_string())?
            .take(formats::entity_names::MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let entities = EntityNames::decode(&bytes).map_err(|e| e.to_string())?;
        if !entities
            .rows()
            .iter()
            .any(|r| r.id == id && r.name_bytes == name.as_bytes())
        {
            return Err(format!("Owned actor {id:#010x} differs in area{ordinal}"));
        }
        println!(
            "PASS owned actor area={ordinal} id={id:#010x} {name}; placement/job binding authored"
        );
    }
    for ordinal in [139, 141, 142, 144, 146] {
        let reference = tables
            .resolve(6720 + ordinal)
            .ok_or("Missing circle source")?;
        let mut bytes = Vec::new();
        std::fs::File::open(FileTables::path_for(root, &reference))
            .map_err(|e| e.to_string())?
            .take(formats::entity_names::MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let entities = EntityNames::decode(&bytes).map_err(|e| e.to_string())?;
        for row in entities.rows().iter().filter(|r| {
            r.name_bytes == b"Burning Circle"
                || r.name_bytes == b"Maat"
                || matches!(ordinal, 141 | 142)
                    && matches!(
                        r.name_bytes,
                        b"Orcish Fighter"
                            | b"Orcish Serjeant"
                            | b"Orcish Cursemaker"
                            | b"Orcish Grunt"
                    )
        }) {
            println!("OWNED arena identity area={ordinal} id={:#010x} name={}; instance/placement authored",row.id,String::from_utf8_lossy(row.name_bytes));
        }
    }
    Ok(())
}
