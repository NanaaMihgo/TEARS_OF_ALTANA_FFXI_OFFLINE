//! Independent bounded bilingual shield audit. No assets or profiles are written.
use std::{
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};

struct ShieldRecord {
    armor: formats::armor::ArmorRecord,
    kind: u8,
}
fn decode_pair(english: &[u8], japanese: &[u8], id: u32) -> Result<ShieldRecord, String> {
    // Preserve the existing calibrated armor decoder and its strict whole-DEF
    // description check. No suffix is discarded to make stronger gear fit.
    let armor = formats::armor::ArmorRecord::decode_pair(english, japanese, id)
        .map_err(|e| e.to_string())?;
    let header = english[..44]
        .iter()
        .map(|b| b.rotate_right(5))
        .collect::<Vec<_>>();
    let half = |at| u16::from_le_bytes([header[at], header[at + 1]]);
    let kind = half(26);
    if half(4) != 0x0824
        || half(6) != 1
        || half(8) != 5
        || half(12) != 0
        || armor.slots != 2
        || armor.races_raw != 0x1fe
        || armor.jobs & !0x7ffffe != 0
        || armor.level > 75
        || !(1..=4).contains(&kind)
        || half(24) != 0
        || header[28..43].iter().any(|b| *b != 0)
        || header[43] != 1
    {
        return Err("Unsupported plain shield header/type/eligibility".into());
    }
    // Observed u16@26 is a raw size/type correlation, never a skill rank,
    // block percentage or damage reduction. DEF is from the complete text.
    Ok(ShieldRecord {
        armor,
        kind: kind as u8,
    })
}

pub fn main() -> Result<(), String> {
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
            return Err("Shield ID outside calibrated armor table".into());
        }
        file.seek(SeekFrom::Start(
            u64::from(id - 10240) * formats::armor::RECORD_SIZE as u64,
        ))
        .map_err(|e| e.to_string())?;
        let mut bytes = vec![0; formats::armor::RECORD_SIZE];
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    };
    for a in world_core::shield_gear::armor()?.iter().chain(
        world_core::loadout::catalog()?
            .iter()
            .filter(|a| a.item == world_core::inventory::Item::LauanShield),
    ) {
        let id = a.item as u32;
        let r = decode_pair(&read(&mut english, id)?, &read(&mut japanese, id)?, id)
            .map_err(|e| format!("{}: {e}", a.item.label()))?;
        if (
            r.armor.level,
            r.armor.slots,
            r.armor.races_raw,
            r.armor.jobs,
            r.armor.defense,
            r.armor.name.as_slice(),
            Some(r.kind),
        ) != (
            u16::from(a.level),
            2,
            0x1fe,
            a.jobs,
            a.defense,
            a.item.label().as_bytes(),
            world_core::shield_gear::kind(a.item),
        ) {
            return Err(format!("Owned shield differs: {}", a.item.label()));
        }
        println!(
            "PASS id{id} {} Lv{} slots0002 races01fe jobs{:08x} DEF{} type{} flags0824",
            a.item.label(),
            a.level,
            a.jobs,
            a.defense,
            r.kind
        );
    }
    for id in [12296, 12298, 12302, 12305] {
        if decode_pair(&read(&mut english, id)?, &read(&mut japanese, id)?, id).is_ok() {
            return Err(format!("Unsupported compound-effect shield accepted: {id}"));
        }
    }
    println!("PASS9 new bilingual plain shields plus unchanged Lauan and four unsupported-effect negatives; no asset/profile writes. Late special-effect/endgame shields and original acquisition remain incomplete.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(japanese: bool, description: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; formats::armor::RECORD_SIZE];
        b[..4].copy_from_slice(&12290u32.to_le_bytes());
        for (at, value) in [
            (4, 0x0824u16),
            (6, 1),
            (8, 5),
            (14, 8),
            (16, 2),
            (18, 0x1fe),
            (20, 0x12ea),
            (26, 2),
        ] {
            b[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        b[43] = 1;
        let fields = if japanese {
            vec![(0, b"name".as_slice()), (0, b"description".as_slice())]
        } else {
            vec![
                (0, b"Maple Shield".as_slice()),
                (1, b"grammar".as_slice()),
                (0, b"shield".as_slice()),
                (0, b"shields".as_slice()),
                (0, description),
            ]
        };
        b[44..48].copy_from_slice(&(fields.len() as u32).to_le_bytes());
        let mut at = 48 + 8 * fields.len();
        for (i, (kind, value)) in fields.into_iter().enumerate() {
            b[48 + i * 8..52 + i * 8].copy_from_slice(&((at - 44) as u32).to_le_bytes());
            b[52 + i * 8..56 + i * 8].copy_from_slice(&(kind as u32).to_le_bytes());
            if kind == 1 {
                at += 4;
            } else {
                b[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
                b[at + 28..at + 28 + value.len()].copy_from_slice(value);
                at += 28 + value.len() + 1;
            }
        }
        b.iter_mut().for_each(|v| *v = v.rotate_left(5));
        b
    }
    #[test]
    fn shields_audit_plain_header_and_effect_negatives() {
        let en = record(false, b"DEF:2");
        let jp = record(true, b"unused");
        let r = decode_pair(&en, &jp, 12290).unwrap();
        assert_eq!((r.armor.defense, r.kind), (2, 2));
        for text in [
            b"DEF:2 Attack+3".as_slice(),
            b"DEF:2 STR+1",
            b"DEF:2 Latent effect: DEF+10",
            b"DEF:2 MP+10",
            b"DEF:2 Enchantment: Phalanx",
        ] {
            assert!(decode_pair(&record(false, text), &jp, 12290).is_err());
        }
        for (offset, value) in [(26, 0u8), (26, 5), (27, 1), (16, 32), (43, 0)] {
            let mut bad_en = en.clone();
            let mut bad_jp = jp.clone();
            bad_en[offset] = value.rotate_left(5);
            bad_jp[offset] = value.rotate_left(5);
            assert!(decode_pair(&bad_en, &bad_jp, 12290).is_err());
        }
        let mut mismatch = jp.clone();
        mismatch[26] = 1u8.rotate_left(5);
        assert!(decode_pair(&en, &mismatch, 12290).is_err());
        assert!(decode_pair(&en[..en.len() - 1], &jp, 12290).is_err());
    }
}
