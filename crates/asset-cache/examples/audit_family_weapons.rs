//! Read-only bounded owned bilingual ordinary-family weapon audit.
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
        let reference = tables.resolve(slot).ok_or("Owned weapon table absent")?;
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &reference))
            .map_err(|e| e.to_string())
    };
    let mut english = open(75)?;
    let mut japanese = open(6)?;
    let read = |file: &mut std::fs::File, id: u32| -> Result<Vec<u8>, String> {
        if !(16384..23040).contains(&id) {
            return Err("Weapon ID outside calibrated table".into());
        }
        file.seek(SeekFrom::Start(
            u64::from(id - 16384) * formats::weapon::RECORD_SIZE as u64,
        ))
        .map_err(|e| e.to_string())?;
        let mut bytes = vec![0; formats::weapon::RECORD_SIZE];
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    };
    for weapon in world_core::family_weapons::weapons()? {
        let id = weapon.item as u32;
        let en = read(&mut english, id)?;
        let jp = read(&mut japanese, id)?;
        let record = formats::weapon::WeaponRecord::decode_plain_pair(&en, &jp, id)
            .map_err(|e| format!("{}: {e}", weapon.item.label()))?;
        let family =
            world_core::family_weapons::family(weapon.item).ok_or("Missing weapon family")?;
        let slots = if family == world_core::melee_skills::Skill::Axe {
            3
        } else {
            1
        };
        let flags = u16::from_le_bytes([en[4].rotate_right(5), en[5].rotate_right(5)]);
        if flags != if id == 16729 { 0x0804 } else { 0x0824 }
            || (
                record.damage,
                record.delay,
                record.level_raw,
                record.jobs_raw,
                record.slots_raw,
                record.races_raw,
                record.family_raw,
                record.name_bytes.as_slice(),
            ) != (
                weapon.damage,
                weapon.client_delay,
                u16::from(weapon.level),
                weapon.jobs,
                slots,
                0x1fe,
                family as u16,
                weapon.item.label().as_bytes(),
            )
        {
            return Err(format!(
                "Owned family weapon differs: {}",
                weapon.item.label()
            ));
        }
        println!(
            "PASS id{id} {} Lv{} family{} slots{slots} jobs{:08x} DMG{} Delay{} flags{flags:04x}",
            weapon.item.label(),
            weapon.level,
            family as u8,
            weapon.jobs,
            weapon.damage,
            weapon.client_delay
        );
    }
    // The original compound-effect research decoder remains unchanged, while
    // ordinary acquisition must reject these complete descriptions.
    for id in [16709, 18497] {
        if formats::weapon::WeaponRecord::decode_plain_pair(
            &read(&mut english, id)?,
            &read(&mut japanese, id)?,
            id,
        )
        .is_ok()
        {
            return Err(format!("Unsupported compound-effect weapon accepted: {id}"));
        }
    }
    println!("PASS30 exact bilingual ordinary-family weapons and unsupported-effect negatives; no asset/profile writes. Native props are placeholders, original acquisition and full75gear remain incomplete.");
    Ok(())
}
