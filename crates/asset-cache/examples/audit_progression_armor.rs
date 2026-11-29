//! Read-only owned bilingual armor audit. Never creates assets or profiles.
use std::{
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};

fn main() -> Result<(), String> {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let open = |slot| {
        let reference = tables.resolve(slot).ok_or("Owned armor table absent")?;
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &reference))
            .map_err(|e| e.to_string())
    };
    let mut english = open(76)?;
    let mut japanese = open(7)?;
    let read = |file: &mut std::fs::File, id: u32| -> Result<Vec<u8>, String> {
        if !(10240..16384).contains(&id) {
            return Err("Armor ID outside owned calibrated table".into());
        }
        file.seek(SeekFrom::Start(
            u64::from(id - 10240) * formats::armor::RECORD_SIZE as u64,
        ))
        .map_err(|e| e.to_string())?;
        let mut bytes = vec![0; formats::armor::RECORD_SIZE];
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    };
    for a in world_core::progression_armor::catalog()? {
        let id = a.item as u32;
        let en = read(&mut english, id)?;
        let jp = read(&mut japanese, id)?;
        let (level, slots, jobs, races, defense, modifiers, name) = if a.modifiers == [0; 7] {
            let owned = formats::armor::ArmorRecord::decode_pair(&en, &jp, id)
                .map_err(|e| format!("{}: {e}", a.item.label()))?;
            (
                owned.level,
                owned.slots,
                owned.jobs,
                owned.races_raw,
                owned.defense,
                [0; 7],
                owned.name,
            )
        } else {
            let owned = formats::armor::StatArmorRecord::decode_pair(&en, &jp, id)
                .map_err(|e| format!("{}: {e}", a.item.label()))?;
            if owned.flags_raw & 0x8000 != 0 {
                return Err(format!(
                    "Unsupported unique progression armor: {}",
                    a.item.label()
                ));
            }
            (
                owned.level,
                owned.slots,
                owned.jobs,
                owned.races_raw,
                owned.defense,
                owned.modifiers,
                owned.name,
            )
        };
        if (
            level,
            slots,
            jobs,
            races,
            defense,
            modifiers,
            name.as_slice(),
        ) != (
            u16::from(a.level),
            a.slots,
            a.jobs,
            0x1fe,
            a.defense,
            a.modifiers,
            a.item.label().as_bytes(),
        ) {
            return Err(format!(
                "Owned progression armor differs: {}",
                a.item.label()
            ));
        }
        println!("PASS id{id} {} Lv{level} slots{slots:04x} jobs{jobs:08x} DEF{defense} modifiers{modifiers:?}", a.item.label());
    }
    // Representative stronger gear is deliberately rejected; its unsupported
    // effects must never be silently dropped to make it fit the plain table.
    for id in [12555, 12605] {
        let en = read(&mut english, id)?;
        let jp = read(&mut japanese, id)?;
        if formats::armor::ArmorRecord::decode_pair(&en, &jp, id).is_ok()
            || formats::armor::StatArmorRecord::decode_pair(&en, &jp, id).is_ok()
        {
            return Err(format!(
                "Unsupported-effect armor unexpectedly accepted: {id}"
            ));
        }
    }
    println!("PASS52 bounded bilingual progression armor rows and unsupported-effect negatives; source acquisition/prices are authored, hidden effects/appearance/full75gear remain separate gates. No writes.");
    Ok(())
}
