//! Join independently observed numeric prefixes, names and descriptions by row.
//! This is a resource catalog, not an authoritative gameplay rule table.
use crate::{
    message::MessageTable,
    spell_records::{RotationCandidate, SpellRecords},
    FormatError, FormatResult,
};

#[derive(Debug)]
pub struct SpellResource {
    pub id: u16,
    pub numeric: RotationCandidate,
    pub name_bytes: Vec<u8>,
    pub description_bytes: Vec<u8>,
}

pub fn decode(
    numeric: &[u8],
    names: &[u8],
    descriptions: &[u8],
) -> FormatResult<Vec<SpellResource>> {
    let records = SpellRecords::inspect(numeric)?.normalize()?;
    let names = MessageTable::decode(names)?;
    let descriptions = MessageTable::decode(descriptions)?;
    if names.len() != descriptions.len() || records.len() > names.len() {
        return Err(FormatError::InvalidMessage(
            "spell resource row-count mismatch",
        ));
    }
    records
        .into_iter()
        .enumerate()
        .map(|(index, numeric)| {
            let name = names
                .single_string_bytes(index)
                .ok_or(FormatError::InvalidMessage("unsupported spell name row"))?;
            let description =
                descriptions
                    .single_string_bytes(index)
                    .ok_or(FormatError::InvalidMessage(
                        "unsupported spell description row",
                    ))?;
            Ok(SpellResource {
                id: index as u16,
                numeric,
                name_bytes: name.to_vec(),
                description_bytes: description.to_vec(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owned_catalog_joins_every_normalized_record_when_available() {
        let Some(root) = owned_tests::reference() else {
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
        let numeric = load(11);
        let names = load(55702);
        let descriptions = load(55734);
        let catalog = decode(&numeric, &names, &descriptions).unwrap();
        assert_eq!(catalog.len(), 768);
        assert_eq!(catalog[1].name_bytes, b"Cure");
        // Descriptions start with a sentence (no install text in the tree
        // to compare against); Stone's is that one printable sentence.
        for i in [1, 159] {
            let d = &catalog[i].description_bytes;
            assert!(d.len() > 10 && d[0].is_ascii_uppercase(), "{i}");
            assert!(d.contains(&b'.'), "{i}");
        }
        let stone = &catalog[159].description_bytes;
        assert!(stone.ends_with(b".") && stone.iter().all(|b| (0x20..0x7f).contains(b)));
        assert_ne!(catalog[1].description_bytes, catalog[159].description_bytes);
        assert_eq!(catalog[159].name_bytes, b"Stone");
        for (i, record) in catalog.iter().enumerate() {
            assert_eq!(record.id as usize, i);
        }
        assert!(decode(&numeric, &names, &names[..names.len() - 1]).is_err());
        let mut corrupt = descriptions.clone();
        // The single-string descriptor type at row1 becomes unsupported.
        corrupt[64 + 256 + 8] = 1;
        assert!(decode(&numeric, &names, &corrupt).is_err());
    }
}
