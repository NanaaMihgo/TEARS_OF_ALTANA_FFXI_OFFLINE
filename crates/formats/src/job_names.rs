//! Owned English job-name rows (logical slot55467), independently observed.
//! The weapon-mask bit/row correspondence is an explicit resource inference,
//! not proof of current server equipment rules. See the 2026-10-09 entries in
//! `docs/research/provenance.md` and `steam-client-layout.md`.
use crate::{message::MessageTable, FormatError, FormatResult};

const NAMES: [&str; 22] = [
    "Warrior",
    "Monk",
    "White Mage",
    "Black Mage",
    "Red Mage",
    "Thief",
    "Paladin",
    "Dark Knight",
    "Beastmaster",
    "Bard",
    "Ranger",
    "Samurai",
    "Ninja",
    "Dragoon",
    "Summoner",
    "Blue Mage",
    "Corsair",
    "Puppetmaster",
    "Dancer",
    "Scholar",
    "Geomancer",
    "Rune Fencer",
];
const JOB_BITS: u32 = 0x007f_fffe;

/// Constructed only after checking the separate owned job-name resource.
#[derive(Debug)]
pub struct JobNames {
    names: [Vec<u8>; 22],
}

#[derive(Debug, PartialEq, Eq)]
pub struct InferredJob<'a> {
    /// Owned name row, also the hypothesized weapon-mask bit index.
    pub ordinal: u8,
    pub name_bytes: &'a [u8],
}

impl JobNames {
    pub fn decode(bytes: &[u8]) -> FormatResult<Self> {
        // The observed resource is1864 bytes. Leave room for envelope/row padding,
        // but reject unbounded input before MessageTable allocates its payload.
        if bytes.len() > 4096 {
            return Err(FormatError::InvalidMessage("job-name resource bound"));
        }
        let table = MessageTable::decode(bytes)?;
        if table.len() != 32 || table.single_string_bytes(0) != Some(b"None".as_slice()) {
            return Err(FormatError::InvalidMessage("job-name resource identity"));
        }
        for (i, expected) in NAMES.iter().enumerate() {
            if table.single_string_bytes(i + 1) != Some(expected.as_bytes()) {
                return Err(FormatError::InvalidMessage("job-name row/order mismatch"));
            }
        }
        // These are placeholder rows, not additional equippable jobs.
        for (i, expected) in [
            "???", "888", "999", "AAA", "BBB", "CCC", "DDD", "EEE", "FFF",
        ]
        .iter()
        .enumerate()
        {
            if table.single_string_bytes(i + 23) != Some(expected.as_bytes()) {
                return Err(FormatError::InvalidMessage("job-name placeholder row"));
            }
        }
        Ok(Self {
            names: std::array::from_fn(|i| table.single_string_bytes(i + 1).unwrap().to_vec()),
        })
    }

    /// Interpret only bits1..22, using checked owned row ordinals. Reserved bit0,
    /// placeholder bits and empty masks fail rather than inventing job eligibility.
    /// Consumers must retain the inference qualifier until gameplay is calibrated.
    pub fn infer_weapon_jobs(&self, mask: u32) -> FormatResult<Vec<InferredJob<'_>>> {
        if mask == 0 || mask & !JOB_BITS != 0 {
            return Err(FormatError::InvalidMessage("unsupported weapon job mask"));
        }
        Ok(self
            .names
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << (i + 1)) != 0)
            .map(|(i, name)| InferredJob {
                ordinal: (i + 1) as u8,
                name_bytes: name,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Authored indexed d_msg envelope; no client byte fixture is committed.
    fn fixture() -> Vec<u8> {
        let mut rows = Vec::new();
        for name in std::iter::once("None").chain(NAMES).chain([
            "???", "888", "999", "AAA", "BBB", "CCC", "DDD", "EEE", "FFF",
        ]) {
            let mut row = vec![0; (41 + name.len()).next_multiple_of(4)];
            row[..16].copy_from_slice(&[1, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
            row[40..40 + name.len()].copy_from_slice(name.as_bytes());
            rows.push(row);
        }
        let size: usize = rows.iter().map(Vec::len).sum();
        let mut b = vec![0; 64 + 256];
        b[..8].copy_from_slice(b"d_msg\0\0\0");
        for (at, value) in [
            (8, 1u32),
            (12, 3),
            (16, 3),
            (20, (b.len() + size) as u32),
            (24, 64),
            (28, 256),
            (36, size as u32),
            (40, 32),
            (44, 1),
        ] {
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let mut offset = 0;
        for (i, row) in rows.into_iter().enumerate() {
            let at = 64 + i * 8;
            b[at..at + 4].copy_from_slice(&(offset as u32).to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&(row.len() as u32).to_le_bytes());
            offset += row.len();
            b.extend(row);
        }
        b
    }

    #[test]
    fn separate_dictionary_rejects_reordered_malformed_or_placeholder_jobs() {
        let b = fixture();
        let jobs = JobNames::decode(&b).unwrap();
        let all = jobs.infer_weapon_jobs(JOB_BITS).unwrap();
        assert_eq!(all.len(), 22);
        assert_eq!(
            all[0],
            InferredJob {
                ordinal: 1,
                name_bytes: b"Warrior"
            }
        );
        assert_eq!(
            all[21],
            InferredJob {
                ordinal: 22,
                name_bytes: b"Rune Fencer"
            }
        );
        let staff = jobs.infer_weapon_jobs(0x0030_863e).unwrap();
        assert_eq!(
            staff
                .iter()
                .filter(|job| job.ordinal <= 6)
                .map(|job| job.ordinal)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4, 5]
        );
        for mask in [0, 1, 1 << 23, 1 << 31, JOB_BITS | 1] {
            assert!(jobs.infer_weapon_jobs(mask).is_err());
        }
        // A swapped name, altered type, missing terminator or placeholder change
        // cannot be accepted as the observed English dictionary.
        let warrior = 320 + 48;
        for at in [warrior + 40, warrior + 8, warrior + 47, b.len() - 4] {
            let mut bad = b.clone();
            bad[at] ^= 1;
            assert!(JobNames::decode(&bad).is_err(), "offset {at}");
        }
        assert!(JobNames::decode(&vec![0; 4097]).is_err());
        assert!(JobNames::decode(&b[..b.len() - 1]).is_err());
    }

    #[test]
    fn owned_dictionary_and_weapon_masks_when_available() {
        use std::io::{Read, Seek, SeekFrom};
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = crate::ftable::FileTables::open(&root).unwrap();
        let file = tables.resolve(55467).unwrap();
        assert_eq!(file.relative_path(), "ROM/165/86.DAT");
        let bytes = std::fs::read(crate::ftable::FileTables::path_for(&root, &file)).unwrap();
        assert_eq!(bytes.len(), 1864);
        let jobs = JobNames::decode(&bytes).unwrap();
        let read = |slot, id: u32| {
            let mut f = std::fs::File::open(crate::ftable::FileTables::path_for(
                &root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap();
            assert_eq!(
                f.metadata().unwrap().len(),
                6656 * crate::weapon::RECORD_SIZE as u64
            );
            f.seek(SeekFrom::Start(
                u64::from(id - 16384) * crate::weapon::RECORD_SIZE as u64,
            ))
            .unwrap();
            let mut bytes = vec![0; crate::weapon::RECORD_SIZE];
            f.read_exact(&mut bytes).unwrap();
            bytes
        };
        for (id, name, mask, initial) in [
            (16465, "Bronze Knife", 0x000e_7dc2, vec![1, 6]),
            (16482, "Onion Dagger", 0x0030_fff2, vec![1, 4, 5, 6]),
            (16534, "Onion Sword", 0x0043_6fe2, vec![1, 5, 6]),
            (16535, "Bronze Sword", 0x0041_6de2, vec![1, 5, 6]),
            (17068, "Onion Rod", 0x0030_8018, vec![3, 4]),
            (17104, "Onion Staff", 0x0030_863e, vec![1, 2, 3, 4, 5]),
            // Primary official description: Sword Lv.1 All Jobs. A calibration
            // record, not the ordinary Onion Sword16534 or a starter reward.
            (21608, "Onion Sword II", JOB_BITS, vec![1, 2, 3, 4, 5, 6]),
        ] {
            let record =
                crate::weapon::WeaponRecord::decode_pair(&read(75, id), &read(6, id), id).unwrap();
            assert_eq!(record.name_bytes, name.as_bytes());
            assert_eq!(record.jobs_raw, mask);
            assert_eq!(record.level_raw, 1);
            let inferred = jobs.infer_weapon_jobs(record.jobs_raw).unwrap();
            assert_eq!(
                inferred
                    .iter()
                    .filter(|job| job.ordinal <= 6)
                    .map(|job| job.ordinal)
                    .collect::<Vec<_>>(),
                initial
            );
        }
        // Exclusive bits cross-check the ordinal inference. The official page
        // names these job-specific weapons, but does not establish their jobs.
        for (id, name, ordinal) in [
            (20860, "Minos", 1),
            (21110, "Sindri", 3),
            (21173, "Kaladanda", 4),
            (20720, "Egeking", 5),
            (20618, "Sandung", 6),
            (20811, "Arktoi", 9),
            (21175, "Coeus", 20),
        ] {
            let record =
                crate::weapon::WeaponRecord::decode_pair(&read(75, id), &read(6, id), id).unwrap();
            assert_eq!(record.name_bytes, name.as_bytes());
            assert_eq!(record.jobs_raw, 1 << ordinal);
            let inferred = jobs.infer_weapon_jobs(record.jobs_raw).unwrap();
            assert_eq!(inferred.len(), 1);
            assert_eq!(inferred[0].ordinal, ordinal);
            assert_eq!(
                inferred[0].name_bytes,
                NAMES[usize::from(ordinal) - 1].as_bytes()
            );
        }
        // Nyepel is hand-to-hand: its additive description remains outside the
        // absolute-stat reader. Check only localized raw prefixes here.
        let en = read(75, 20534);
        let jp = read(6, 20534);
        let en: Vec<_> = en[..56].iter().map(|v| v.rotate_right(5)).collect();
        let jp: Vec<_> = jp[..56].iter().map(|v| v.rotate_right(5)).collect();
        assert_eq!(en, jp);
        assert_eq!(u32::from_le_bytes(en[..4].try_into().unwrap()), 20534);
        let mask = u32::from_le_bytes(en[20..24].try_into().unwrap());
        assert_eq!(mask, 4);
        assert_eq!(jobs.infer_weapon_jobs(mask).unwrap()[0].name_bytes, b"Monk");
    }
}
