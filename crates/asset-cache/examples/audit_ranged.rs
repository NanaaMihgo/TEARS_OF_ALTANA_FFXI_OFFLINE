//! Bounded independent bilingual plain ranged audit. Current owned Pebble99
//! remains exact; runtime12 is an explicit separately sourced preJune2010 rule.
use std::{
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};
use world_core::{
    inventory::Item,
    loadout::Slot,
    ranged_gear::{self, Kind},
};
// id, level, jobs, damage, delay, CURRENT stack, slots, family, raw subtype, flags.
type Expected = (u32, u16, u32, u16, u16, u16, u16, u16, u8, u16);
const EXPECTED: [Expected; 29] = [
    (17152, 1, 0x00003be2, 5, 360, 1, 0x0004, 25, 0, 0x0824),
    (17154, 24, 0x00003be2, 19, 360, 1, 0x0004, 25, 0, 0x0824),
    (17157, 58, 0x00003be2, 37, 360, 1, 0x0004, 25, 0, 0x0824),
    (17160, 5, 0x00001982, 17, 540, 1, 0x0004, 25, 0, 0x0824),
    (17162, 30, 0x00001982, 43, 540, 1, 0x0004, 25, 0, 0x0824),
    (17164, 50, 0x00001982, 65, 540, 1, 0x0004, 25, 0, 0x0824),
    (17216, 1, 0x00000902, 6, 288, 1, 0x0004, 26, 1, 0x0824),
    (17218, 30, 0x00000942, 19, 288, 1, 0x0004, 26, 1, 0x0824),
    (17220, 60, 0x00000942, 34, 288, 1, 0x0004, 26, 1, 0x0824),
    (17257, 15, 0x00022840, 14, 600, 1, 0x0004, 26, 1, 0x0824),
    (17274, 46, 0x00022840, 32, 600, 1, 0x0004, 26, 1, 0x0804),
    (17280, 14, 0x00000842, 11, 294, 1, 0x0004, 27, 2, 0x0824),
    (17282, 40, 0x00000842, 21, 294, 1, 0x0004, 27, 2, 0x0804),
    (17286, 68, 0x00092040, 30, 294, 1, 0x0004, 27, 2, 0x0824),
    (17290, 6, 0x00000842, 6, 323, 1, 0x0004, 27, 2, 0x0804),
    (17296, 1, 0x0000ef5e, 5, 276, 99, 0x0008, 27, 2, 0x0804),
    (17298, 35, 0x0000ef5e, 24, 276, 99, 0x0008, 27, 2, 0x0804),
    (17299, 50, 0x0000ef5e, 32, 276, 99, 0x0008, 27, 2, 0x0804),
    (17307, 7, 0x00422162, 6, 168, 99, 0x0008, 27, 2, 0x0804),
    (17310, 36, 0x00422162, 15, 168, 99, 0x0008, 27, 2, 0x0804),
    (17311, 58, 0x00422162, 21, 168, 99, 0x0008, 27, 2, 0x0804),
    (17312, 50, 0x00022840, 55, 240, 99, 0x0008, 26, 255, 0x0804),
    (17320, 14, 0x00003be2, 14, 120, 99, 0x0008, 25, 255, 0x0804),
    (17321, 24, 0x00003be2, 19, 120, 99, 0x0008, 25, 255, 0x0804),
    (17330, 1, 0x00003be2, 5, 120, 99, 0x0008, 25, 255, 0x0804),
    (17337, 40, 0x00000902, 40, 192, 99, 0x0008, 26, 255, 0x0804),
    (17338, 52, 0x00000902, 50, 192, 99, 0x0008, 26, 255, 0x0804),
    (17339, 1, 0x00000902, 10, 192, 99, 0x0008, 26, 255, 0x0804),
    (17340, 22, 0x00022840, 46, 240, 99, 0x0008, 26, 255, 0x0804),
];
struct Record {
    weapon: formats::weapon::WeaponRecord,
    stack: u16,
    subtype: u8,
    flags: u16,
}
fn decode_pair(en: &[u8], jp: &[u8], id: u32) -> Result<Record, String> {
    let weapon =
        formats::weapon::WeaponRecord::decode_plain_pair(en, jp, id).map_err(|e| e.to_string())?;
    let header = en[..56]
        .iter()
        .map(|v| v.rotate_right(5))
        .collect::<Vec<_>>();
    let half = |a| u16::from_le_bytes([header[a], header[a + 1]]);
    let current = (
        id,
        weapon.level_raw,
        weapon.jobs_raw,
        weapon.damage,
        weapon.delay,
        half(6),
        weapon.slots_raw,
        weapon.family_raw,
        header[36],
        half(4),
    );
    if !EXPECTED.contains(&current)
        || weapon.races_raw != 0x1fe
        || half(8) != 4
        || half(12) != 0
        || header[24..28] != [0; 4]
        || header[37..55].iter().any(|v| *v != 0)
        || header[55] != 1
    {
        return Err("Unsupported/changed owned ranged header, permissions, stack or kind".into());
    }
    Ok(Record {
        weapon,
        stack: half(6),
        subtype: header[36],
        flags: half(4),
    })
}
pub fn main() -> Result<(), String> {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let open = |slot| {
        let reference = tables.resolve(slot).ok_or("Owned weapon table absent")?;
        std::fs::File::open(formats::ftable::FileTables::path_for(&root, &reference))
            .map_err(|e| e.to_string())
    };
    let (mut en, mut jp) = (open(75)?, open(6)?);
    let read = |f: &mut std::fs::File, id: u32| -> Result<Vec<u8>, String> {
        if !(16384..23040).contains(&id) {
            return Err("Ranged ID outside calibrated table".into());
        }
        f.seek(SeekFrom::Start(
            u64::from(id - 16384) * formats::weapon::RECORD_SIZE as u64,
        ))
        .map_err(|e| e.to_string())?;
        let mut b = vec![0; formats::weapon::RECORD_SIZE];
        f.read_exact(&mut b).map_err(|e| e.to_string())?;
        Ok(b)
    };
    for g in ranged_gear::catalog()? {
        let id = g.item as u32;
        let r = decode_pair(&read(&mut en, id)?, &read(&mut jp, id)?, id)
            .map_err(|e| format!("{}: {e}", g.item.label()))?;
        let expected_family = match g.kind {
            Kind::Bow | Kind::Arrow => 25,
            Kind::Crossbow | Kind::Gun | Kind::Bolt | Kind::Bullet => 26,
            _ => 27,
        };
        let expected_subtype = match g.kind {
            Kind::Bow => 0,
            Kind::Crossbow | Kind::Gun => 1,
            Kind::Returning | Kind::Thrown => 2,
            _ => 255,
        };
        let current_stack = if g.item == Item::Pebble { 99 } else { g.stack };
        if (
            r.weapon.level_raw,
            r.weapon.jobs_raw,
            r.weapon.damage,
            r.weapon.delay,
            r.weapon.slots_raw,
            r.weapon.family_raw,
            r.stack,
            r.subtype,
            r.weapon.name_bytes.as_slice(),
        ) != (
            u16::from(g.level),
            g.jobs,
            g.damage,
            g.delay,
            if g.kind.slot() == Slot::Range { 4 } else { 8 },
            expected_family,
            current_stack,
            expected_subtype,
            g.item.label().as_bytes(),
        ) || (g.item == Item::Pebble && g.stack != 12)
        {
            return Err(format!("Owned ranged item differs: {}", g.item.label()));
        }
        println!("PASS id{id} {} Lv{} jobs{:08x} slots{:04x} family{} subtype{} DMG{} delay{} CURRENTstack{} runtimeEraStack{} flags{:04x}",g.item.label(),g.level,g.jobs,r.weapon.slots_raw,r.weapon.family_raw,r.subtype,g.damage,g.delay,r.stack,g.stack,r.flags);
    }
    // Modern ALL permissions and compound/latent/special text cannot sneak into
    // the closed policy even if a damage-only prefix happens to decode.
    for id in [17318, 17336, 17343, 17259, 17252, 18161] {
        if decode_pair(&read(&mut en, id)?, &read(&mut jp, id)?, id).is_ok() {
            return Err(format!(
                "Unsupported modern/effect ranged item accepted:{id}"
            ));
        }
    }
    println!("PASS29 bilingual plain ranged rows and6 unsupported/modern negatives. Pebble current99 audited exactly; preJune2010 runtime12 separately sourced. No profiles/assets written. Late/effect gear and complete75 gameplay remain outstanding.");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn record(en: bool, description: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; formats::weapon::RECORD_SIZE];
        b[..4].copy_from_slice(&17296u32.to_le_bytes());
        for (at, v) in [
            (4, 0x0804u16),
            (6, 99),
            (8, 4),
            (14, 1),
            (16, 8),
            (18, 0x1fe),
            (20, 0xef5e),
            (28, 5),
            (30, 276),
            (34, 27),
        ] {
            b[at..at + 2].copy_from_slice(&v.to_le_bytes())
        }
        b[36] = 2;
        b[55] = 1;
        let fields = if en {
            vec![
                (0, b"Pebble".as_slice()),
                (1, b"grammar".as_slice()),
                (0, b"pebble".as_slice()),
                (0, b"pebbles".as_slice()),
                (0, description),
            ]
        } else {
            vec![(0, b"name".as_slice()), (0, b"description".as_slice())]
        };
        b[56..60].copy_from_slice(&(fields.len() as u32).to_le_bytes());
        let mut at = 60 + 8 * fields.len();
        for (i, (kind, value)) in fields.into_iter().enumerate() {
            b[60 + i * 8..64 + i * 8].copy_from_slice(&((at - 56) as u32).to_le_bytes());
            b[64 + i * 8..68 + i * 8].copy_from_slice(&(kind as u32).to_le_bytes());
            if kind == 1 {
                at += 4
            } else {
                b[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
                b[at + 28..at + 28 + value.len()].copy_from_slice(value);
                at += (28 + value.len() + 1).next_multiple_of(4)
            }
        }
        b.iter_mut().for_each(|v| *v = v.rotate_left(5));
        b
    }
    #[test]
    fn ranged_audit_current_stack_whole_effects_and_localized_header_negatives() {
        let en = record(true, b"DMG:5 Delay:276");
        let jp = record(false, b"unused");
        let r = decode_pair(&en, &jp, 17296).unwrap();
        assert_eq!(r.stack, 99);
        assert_eq!(ranged_gear::definition(Item::Pebble).unwrap().stack, 12);
        for text in [
            b"DMG:5 Delay:276 AGI+1".as_slice(),
            b"DMG:5 Delay:276 Additional effect: Fire",
            b"DMG:5 Delay:276 Latent effect: Attack+9",
            b"DMG:5 Delay:276 ",
        ] {
            assert!(decode_pair(&record(true, text), &jp, 17296).is_err())
        }
        for (offset, value) in [(6, 12u8), (16, 4), (20, 254), (36, 255), (37, 1), (55, 0)] {
            let (mut a, mut b) = (en.clone(), jp.clone());
            a[offset] = value.rotate_left(5);
            b[offset] = value.rotate_left(5);
            assert!(decode_pair(&a, &b, 17296).is_err(), "offset{offset}")
        }
        let mut mismatch = jp.clone();
        mismatch[6] = 12u8.rotate_left(5);
        assert!(decode_pair(&en, &mismatch, 17296).is_err());
        assert!(decode_pair(&en[..en.len() - 1], &jp, 17296).is_err());
        assert!(decode_pair(&en, &jp, 17343).is_err());
    }
}
