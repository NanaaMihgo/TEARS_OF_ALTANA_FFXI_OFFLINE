//! Owned English weapon-skill names/descriptions joined to numeric action rows.
//! Observed slots10/55701/55733; see the 2026-10-09 provenance/layout entries.
//! Row IDs are resource ordinals. Rotation hypotheses remain explicit; no skill
//! requirements, jobs, TP gain, damage formulas or numeric field meanings implied.
use crate::{
    message::MessageTable,
    spell_records::{RotationCandidate, SpellRecords},
    FormatError, FormatResult,
};

pub const NUMERIC_SLOT: usize = 10;
pub const NAME_SLOT: usize = 55701;
pub const DESCRIPTION_SLOT: usize = 55733;
pub const WEAPON_SKILL_ROWS: usize = 256;
const ACTION_ROWS: usize = 1024;
const TEXT_ROWS: usize = 5888;
const ANCHORS: [(usize, &str); 5] = [
    (1, "Combo"),
    (16, "Wasp Sting"),
    (32, "Fast Blade"),
    (160, "Shining Strike"),
    (176, "Heavy Swing"),
];
#[derive(Debug)]
pub struct WeaponSkillResource {
    pub id: u16,
    pub name_bytes: Vec<u8>,
    pub description_bytes: Vec<u8>,
    pub numeric_candidates: Vec<RotationCandidate>,
}

/// Decode only the observed first256 name/description ordinals. Later action
/// namespaces remain outside this API. Ambiguous rotations are never selected.
pub fn decode(
    numeric: &[u8],
    names: &[u8],
    descriptions: &[u8],
) -> FormatResult<Vec<WeaponSkillResource>> {
    let invalid = FormatError::InvalidMessage;
    if numeric.len() != ACTION_ROWS * 1024
        || names.len() != 64 + TEXT_ROWS * 80
        || descriptions.len() != 64 + TEXT_ROWS * 256
    {
        return Err(invalid("unsupported weapon skill resource extent"));
    }
    // Slot10 has the same observed1024-byte envelope as the independent spell
    // table. Use only raw candidates, not spell-specific metadata calibration.
    let numeric = SpellRecords::inspect(numeric)?;
    let names = MessageTable::decode(names)?;
    let descriptions = MessageTable::decode(descriptions)?;
    if names.len() != TEXT_ROWS
        || descriptions.len() != TEXT_ROWS
        || names.fixed_row_size != Some(80)
        || descriptions.fixed_row_size != Some(256)
        || names.inverted
        || descriptions.inverted
        || names.single_string_bytes(0) != Some(b".".as_slice())
        || descriptions.single_string_bytes(0) != Some(b".".as_slice())
    {
        return Err(invalid("weapon skill text table identity"));
    }
    for (id, name) in ANCHORS {
        if names.single_string_bytes(id) != Some(name.as_bytes()) {
            return Err(invalid("weapon skill name ordinal mismatch"));
        }
    }
    // Validate all numeric row IDs, including later namespaces, without naming
    // their semantics. This prevents a zero-filled/corrupt tail being accepted.
    for id in WEAPON_SKILL_ROWS..numeric.len() {
        if numeric.candidates(id).is_none_or(|c| c.is_empty()) {
            return Err(invalid("numeric action ordinal mismatch"));
        }
    }
    (0..WEAPON_SKILL_ROWS)
        .map(|id| {
            let numeric_candidates = numeric.candidates(id).unwrap();
            if numeric_candidates.is_empty() {
                return Err(invalid("numeric weapon skill ordinal mismatch"));
            }
            Ok(WeaponSkillResource {
                id: id as u16,
                name_bytes: names
                    .single_string_bytes(id)
                    .ok_or(invalid("unsupported weapon skill name row"))?
                    .to_vec(),
                description_bytes: descriptions
                    .single_string_bytes(id)
                    .ok_or(invalid("unsupported weapon skill description row"))?
                    .to_vec(),
                numeric_candidates,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text_table(stride: usize, names: bool) -> Vec<u8> {
        let mut bytes = vec![0; 64 + TEXT_ROWS * stride];
        bytes[..8].copy_from_slice(b"d_msg\0\0\0");
        for (at, value) in [
            (8, 1),
            (12, 3),
            (16, 3),
            (20, bytes.len() as u32),
            (24, 64),
            (32, stride as u32),
            (36, (TEXT_ROWS * stride) as u32),
            (40, TEXT_ROWS as u32),
            (44, 1),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        for id in 0..TEXT_ROWS {
            let row = &mut bytes[64 + id * stride..64 + (id + 1) * stride];
            row[..16].copy_from_slice(&[1, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
            let text = if id == 0 {
                ".".into()
            } else if names {
                ANCHORS
                    .iter()
                    .find(|(i, _)| *i == id)
                    .map_or_else(|| format!("Own action {id}"), |(_, name)| name.to_string())
            } else {
                format!("Own description {id}")
            };
            row[40..40 + text.len()].copy_from_slice(text.as_bytes());
        }
        bytes
    }
    fn numeric_table() -> Vec<u8> {
        let mut bytes = vec![0; ACTION_ROWS * 1024];
        for id in 0..ACTION_ROWS {
            let row = &mut bytes[id * 1024..(id + 1) * 1024];
            row[..2].copy_from_slice(&(id as u16).to_le_bytes());
            row[2] = 1;
            for byte in &mut row[..42] {
                *byte = byte.rotate_left((id % 8) as u32);
            }
            row[1023] = 255;
        }
        bytes
    }
    #[test]
    fn joins_ordinals_and_preserves_ambiguous_rotations_without_guessing() {
        let catalog = decode(
            &numeric_table(),
            &text_table(80, true),
            &text_table(256, false),
        )
        .unwrap();
        assert_eq!(catalog.len(), WEAPON_SKILL_ROWS);
        assert_eq!(catalog[32].name_bytes, b"Fast Blade");
        assert_eq!(catalog[32].description_bytes, b"Own description 32");
        assert_eq!(catalog[32].numeric_candidates.len(), 1);
        assert_eq!(catalog[17].numeric_candidates.len(), 2);
        assert_eq!(catalog[255].numeric_candidates.len(), 8);
        for (id, row) in catalog.iter().enumerate() {
            assert_eq!(row.id as usize, id);
            for candidate in &row.numeric_candidates {
                assert_eq!(
                    u16::from_le_bytes(candidate.prefix[..2].try_into().unwrap()) as usize,
                    id
                );
            }
        }
    }
    #[test]
    fn rejects_mixed_tables_missing_ordinals_and_malformed_strings() {
        let numeric = numeric_table();
        let names = text_table(80, true);
        let descriptions = text_table(256, false);
        assert!(decode(&numeric[..numeric.len() - 1], &names, &descriptions).is_err());
        assert!(decode(&numeric, &descriptions, &names).is_err());
        let mut bad = numeric.clone();
        bad[900 * 1024..900 * 1024 + 2].fill(0);
        assert!(decode(&bad, &names, &descriptions).is_err());
        let mut bad = numeric;
        bad[90 * 1024 + 90] = 1;
        assert!(decode(&bad, &names, &descriptions).is_err());
        let mut bad = names.clone();
        bad[64 + 32 * 80 + 40] = b'X';
        assert!(decode(&numeric_table(), &bad, &descriptions).is_err());
        let mut bad = descriptions;
        bad[64 + 100 * 256 + 16] = 1;
        assert!(decode(&numeric_table(), &names, &bad).is_err());
    }
    #[test]
    fn owned_tables_confirm_skill_rows_and_rotation_census_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = crate::ftable::FileTables::open(&root).unwrap();
        let load = |slot| {
            std::fs::read(crate::ftable::FileTables::path_for(
                &root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let numeric = load(NUMERIC_SLOT);
        let raw = SpellRecords::inspect(&numeric).unwrap();
        let mut counts = [0usize; 9];
        for id in 0..raw.len() {
            counts[raw.candidates(id).unwrap().len()] += 1;
        }
        assert_eq!(counts, [0, 1008, 12, 0, 2, 0, 0, 0, 2]);
        let catalog = decode(&numeric, &load(NAME_SLOT), &load(DESCRIPTION_SLOT)).unwrap();
        for (id, name) in ANCHORS {
            assert_eq!(catalog[id].name_bytes, name.as_bytes());
            assert!(!catalog[id].description_bytes.is_empty());
        }
        assert!(catalog[32]
            .description_bytes
            .starts_with(b"Delivers a twofold attack."));
        assert_eq!(catalog[32].numeric_candidates.len(), 1);
        assert_eq!(catalog[17].numeric_candidates.len(), 2);
        assert_eq!(catalog[255].numeric_candidates.len(), 8);
    }
}
