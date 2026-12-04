//! Owned entity-name resources: observed 28-byte NUL-padded ASCII name + u32 ID.
//! 2026-10-10 census: 259 sentinel tables, 107,283 rows, including duplicate IDs,
//! empty labels and named ID-zero rows. Preserve all rows and their original order.
//! The area/group join is an inference from separate owned slot55465 names;
//! this does not establish placements, models, entity types, stats or spawn rules.
//! See docs/research/provenance.md and steam-client-layout.md for calibration.
use crate::{message::MessageTable, FormatError, FormatResult};
use std::collections::BTreeSet;

pub const ROW_SIZE: usize = 32;
pub const MAX_BYTES: usize = 32 * 1024;
pub const AREA_NAME_SLOT: usize = 55465;
pub const AREA_MAX_BYTES: usize = 64 * 1024;
/// The area-name rows of the oldest client the engine supports (the row of
/// "Dynamis - Jeuno [D]", 297, is the last of them). Later clients append
/// rows for new areas; the rows below this keep their order and names.
pub const MIN_AREA_ROWS: usize = 298;
/// A tolerant upper bound on the area-name rows (and so on an area ordinal):
/// zone numbers stay below 1000, and the resource is bounded by
/// [`AREA_MAX_BYTES`] anyway.
pub const MAX_AREA_ROWS: usize = 1024;

/// re816: the FTABLE slot of a zone's entity-name table: 6720 + zone below
/// 256; the Seekers of Adoulin block (zones 256-999) starts at 86491 (owned
/// install: slot 86491 names Western Adoulin's Sylvie and Brenton, 86492
/// Eastern Adoulin's residents, 86495/86496 Yahse's and Ceizak's monsters).
pub fn zone_slot(zone: u32) -> u32 {
    match zone {
        256..=999 => 86235 + zone,
        _ => 6720 + zone,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct EntityName<'a> {
    pub row: usize,
    pub id: u32,
    /// Raw observed ASCII bytes; an empty name is retained, not an absent row.
    pub name_bytes: &'a [u8],
}

#[derive(Debug)]
pub struct EntityNames<'a> {
    rows: Vec<EntityName<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct InferredArea<'a> {
    /// Hypothesized separate area-name row, not a geometry DAT number.
    pub ordinal: u16,
    pub name_bytes: &'a [u8],
}

#[derive(Debug)]
pub struct AreaNames {
    names: Vec<Vec<u8>>,
}

impl AreaNames {
    pub fn decode(bytes: &[u8]) -> FormatResult<Self> {
        let invalid = FormatError::InvalidEntityNames;
        if bytes.len() > AREA_MAX_BYTES {
            return Err(invalid("area-name resource bound"));
        }
        let table = MessageTable::decode(bytes)?;
        // A later client appends rows for its new areas; fewer rows than the
        // minimum client's is an older or different table.
        if !(MIN_AREA_ROWS..=MAX_AREA_ROWS).contains(&table.len()) {
            return Err(invalid("unrecognized area-name row count"));
        }
        // Distinguish this indexed list from slot55464's shifted display list.
        for (row, expected) in [
            (0, b"unknown".as_slice()),
            (100, b"West Ronfaure"),
            (109, b"Pashhow Marshlands"),
            (110, b"Rolanberry Fields"),
            (297, b"Dynamis - Jeuno [D]"),
        ] {
            if table.single_string_bytes(row) != Some(expected) {
                return Err(invalid("area-name row identity/order"));
            }
        }
        let names = (0..table.len())
            .map(|i| {
                let name = table
                    .single_string_bytes(i)
                    .ok_or(invalid("unsupported area-name row shape"))?;
                // Blank area-name rows are present; keep their ordinals.
                if !name.iter().all(|b| (32..=126).contains(b)) {
                    return Err(invalid("unsupported area-name encoding"));
                }
                Ok(name.to_vec())
            })
            .collect::<FormatResult<_>>()?;
        Ok(Self { names })
    }

    pub fn get(&self, ordinal: u16) -> Option<&[u8]> {
        self.names.get(usize::from(ordinal)).map(Vec::as_slice)
    }

    /// The table's row count (at least [`MIN_AREA_ROWS`]).
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Never true: a decoded table holds at least [`MIN_AREA_ROWS`] rows.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

impl<'a> EntityNames<'a> {
    pub fn decode(bytes: &'a [u8]) -> FormatResult<Self> {
        let invalid = FormatError::InvalidEntityNames;
        if !(ROW_SIZE * 2..=MAX_BYTES).contains(&bytes.len())
            || !bytes.len().is_multiple_of(ROW_SIZE)
            || bytes[..4] != *b"none"
            || bytes[4..ROW_SIZE] != [0; ROW_SIZE - 4]
        {
            return Err(invalid("entity table extent or none sentinel"));
        }
        let rows = bytes
            .as_chunks::<ROW_SIZE>()
            .0
            .iter()
            .enumerate()
            .map(|(row, b)| {
                let name = &b[..28];
                let end = name
                    .iter()
                    .position(|b| *b == 0)
                    .ok_or(invalid("unterminated entity name"))?;
                if name[end..].iter().any(|b| *b != 0)
                    || !name[..end].iter().all(|b| (32..=126).contains(b))
                {
                    return Err(invalid("entity name encoding or padding"));
                }
                Ok(EntityName {
                    row,
                    id: u32::from_le_bytes(b[28..].try_into().unwrap()),
                    name_bytes: &name[..end],
                })
            })
            .collect::<FormatResult<_>>()?;
        Ok(Self { rows })
    }

    /// Includes the sentinel and every later ID-zero row. Consumers must not
    /// treat ID zero, empty labels or diagnostic names as an active world actor.
    pub fn rows(&self) -> &[EntityName<'a>] {
        &self.rows
    }

    /// Repeated IDs can carry different labels; never pick the first or last.
    pub fn candidates(&self, id: u32) -> impl Iterator<Item = &EntityName<'a>> {
        self.rows.iter().filter(move |row| row.id == id)
    }

    /// Observed grouping only; bit fields are not a general entity-ID protocol.
    pub fn nonzero_groups(&self) -> BTreeSet<u32> {
        self.rows
            .iter()
            .filter(|r| r.id != 0)
            .map(|r| r.id >> 12)
            .collect()
    }

    pub fn inferred_area<'b>(&self, names: &'b AreaNames) -> Option<InferredArea<'b>> {
        let groups = self.nonzero_groups();
        if groups.len() != 1 {
            return None;
        }
        let ordinal = u16::try_from(groups.first()?.checked_sub(0x1000)?).ok()?;
        // Zero is the unknown row. Out-of-range instance groups remain unjoined.
        if ordinal == 0 {
            return None;
        }
        let name_bytes = names.get(ordinal)?;
        if name_bytes.is_empty() || name_bytes == b"unknown" {
            return None;
        }
        Some(InferredArea {
            ordinal,
            name_bytes,
        })
    }
}

/// For tests: a synthetic area-name resource of `count` rows in the layout
/// [`AreaNames::decode`] reads. It holds no install data: the anchor rows
/// carry the names the decoder checks, row 133 is blank and every other row
/// is "Authored area". `wrong_order` puts another name at an anchor row.
#[doc(hidden)]
pub fn synthetic_area_names(count: usize, wrong_order: bool) -> Vec<u8> {
    let mut rows = Vec::new();
    for ordinal in 0..count {
        let name = match ordinal {
            0 => "unknown",
            100 if wrong_order => "Wrong area",
            100 => "West Ronfaure",
            109 => "Pashhow Marshlands",
            110 => "Rolanberry Fields",
            133 => "",
            297 => "Dynamis - Jeuno [D]",
            _ => "Authored area",
        };
        let mut row = vec![0; (41 + name.len()).next_multiple_of(4)];
        row[..16].copy_from_slice(&[1, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        row[40..40 + name.len()].copy_from_slice(name.as_bytes());
        rows.push(row);
    }
    let data_size: usize = rows.iter().map(Vec::len).sum();
    let mut b = vec![0; 64 + count * 8];
    b[..8].copy_from_slice(b"d_msg\0\0\0");
    for (at, value) in [
        (8, 1u32),
        (12, 3),
        (16, 3),
        (20, (b.len() + data_size) as u32),
        (24, 64),
        (28, (count * 8) as u32),
        (36, data_size as u32),
        (40, count as u32),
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

#[cfg(test)]
mod tests {
    use super::*;
    fn area_fixture(wrong_order: bool) -> Vec<u8> {
        synthetic_area_names(MIN_AREA_ROWS, wrong_order)
    }
    fn area_fixture_rows(wrong_order: bool, count: usize) -> Vec<u8> {
        synthetic_area_names(count, wrong_order)
    }
    #[test]
    fn area_resource_keeps_blank_ordinals_and_rejects_shifted_or_unbounded_list() {
        let b = area_fixture(false);
        let names = AreaNames::decode(&b).unwrap();
        assert_eq!(names.get(133), Some(b"".as_slice()));
        assert_eq!(names.get(110), Some(b"Rolanberry Fields".as_slice()));
        assert!(names.get(298).is_none());
        assert!(AreaNames::decode(&area_fixture(true)).is_err());
        assert!(AreaNames::decode(&vec![0; AREA_MAX_BYTES + 1]).is_err());
        assert!(AreaNames::decode(&b[..b.len() - 1]).is_err());
    }
    #[test]
    fn a_later_client_may_append_area_rows_but_not_drop_them() {
        // A later client's table: the minimum's rows, then two new areas.
        let later = AreaNames::decode(&area_fixture_rows(false, MIN_AREA_ROWS + 2)).unwrap();
        assert_eq!(later.len(), MIN_AREA_ROWS + 2);
        assert_eq!(later.get(297), Some(b"Dynamis - Jeuno [D]".as_slice()));
        assert_eq!(later.get(298), Some(b"Authored area".as_slice()));
        // The anchors still decide: a shifted later table is refused.
        assert!(AreaNames::decode(&area_fixture_rows(true, MIN_AREA_ROWS + 2)).is_err());
        // An older table (fewer rows: the last anchor is missing) is refused.
        assert!(AreaNames::decode(&area_fixture_rows(false, MIN_AREA_ROWS - 1)).is_err());
        assert!(AreaNames::decode(&area_fixture_rows(false, MAX_AREA_ROWS + 1)).is_err());
    }
    fn fixture() -> Vec<u8> {
        let mut bytes = Vec::new();
        for (id, name) in [
            (0, "none"),
            (0x106e007, "First"),
            (0x106e009, ""),
            (0x106e007, "Alternative"),
            (0, "Diagnostic"),
        ] {
            let mut row = [0; ROW_SIZE];
            row[..name.len()].copy_from_slice(name.as_bytes());
            row[28..].copy_from_slice(&u32::to_le_bytes(id));
            bytes.extend(row);
        }
        bytes
    }
    #[test]
    fn preserves_order_ambiguous_ids_empty_and_named_zero_rows() {
        let b = fixture();
        let names = EntityNames::decode(&b).unwrap();
        assert_eq!(names.rows().len(), 5);
        assert_eq!(names.rows()[2].name_bytes, b"");
        assert_eq!(
            names
                .candidates(0x106e007)
                .map(|r| (r.row, r.name_bytes))
                .collect::<Vec<_>>(),
            vec![(1, b"First".as_slice()), (3, b"Alternative".as_slice())]
        );
        assert_eq!(names.candidates(0).count(), 2);
        assert_eq!(names.nonzero_groups(), BTreeSet::from([0x106e]));
    }
    #[test]
    fn rejects_truncation_unbounded_data_bad_sentinel_name_and_padding() {
        let b = fixture();
        for extent in [0, 31, 32, 63, b.len() - 1] {
            assert!(EntityNames::decode(&b[..extent]).is_err());
        }
        assert!(EntityNames::decode(&vec![0; MAX_BYTES + ROW_SIZE]).is_err());
        for (at, value) in [(0, b'N'), (28, 1), (32, 1), (38, 1), (32, 128)] {
            let mut bad = b.clone();
            bad[at] = value;
            assert!(EntityNames::decode(&bad).is_err(), "offset {at}");
        }
        let mut bad = b;
        bad[32..60].fill(b'A');
        assert!(EntityNames::decode(&bad).is_err());
    }
    #[test]
    fn area_join_requires_one_nonzero_supported_group_and_named_area() {
        let mut areas = AreaNames {
            names: vec![b"unknown".to_vec(); MIN_AREA_ROWS],
        };
        areas.names[110] = b"Authored test area".to_vec();
        let b = fixture();
        let table = EntityNames::decode(&b).unwrap();
        assert_eq!(table.inferred_area(&areas).unwrap().ordinal, 110);
        for id in [0, 0x1000001, 0x13ff001, 0x100001, 0x106d001] {
            let mut b = fixture();
            for row in [1, 2, 3] {
                b[row * 32 + 28..row * 32 + 32].copy_from_slice(&u32::to_le_bytes(id));
            }
            assert!(EntityNames::decode(&b)
                .unwrap()
                .inferred_area(&areas)
                .is_none());
        }
        let mut mixed = fixture();
        mixed[60..64].copy_from_slice(&0x106d001u32.to_le_bytes());
        assert!(EntityNames::decode(&mixed)
            .unwrap()
            .inferred_area(&areas)
            .is_none());
        areas.names[110].clear();
        assert!(table.inferred_area(&areas).is_none());
    }
    #[test]
    fn owned_all_observed_tables_preserve_raw_rows_and_area_join_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = crate::ftable::FileTables::open(root).unwrap();
        let area_path =
            crate::ftable::FileTables::path_for(root, &tables.resolve(AREA_NAME_SLOT).unwrap());
        let areas = AreaNames::decode(&std::fs::read(area_path).unwrap()).unwrap();
        assert!(AreaNames::decode(&std::fs::read(root.join("ROM/165/83.DAT")).unwrap()).is_err());
        // `file.txt` is a Steam-client catalog; the documented PlayOnline
        // install (2017-2018 DATs) has none, so walk its ROM folders instead.
        let catalog = std::fs::read_to_string(root.join("file.txt")).ok();
        let entries: Vec<(String, u64)> = match &catalog {
            Some(text) => crate::filetxt::parse(text)
                .unwrap()
                .into_iter()
                .map(|e| (e.path.to_string(), e.size))
                .collect(),
            None => rom_dat_files(root),
        };
        let mut counts = (0, 0, 0, 0, 0);
        for (path, size) in &entries {
            if !path.starts_with("ROM")
                || !path.ends_with(".DAT")
                || path.contains("TABLE")
                || !(64..=MAX_BYTES as u64).contains(size)
                || !size.is_multiple_of(ROW_SIZE as u64)
            {
                continue;
            }
            use std::io::Read;
            let mut file = std::fs::File::open(root.join(path)).unwrap();
            let mut sentinel = [0; ROW_SIZE];
            file.read_exact(&mut sentinel).unwrap();
            if sentinel[..4] != *b"none" || sentinel[4..] != [0; 28] {
                continue;
            }
            let mut b = sentinel.to_vec();
            file.take((MAX_BYTES + 1 - ROW_SIZE) as u64)
                .read_to_end(&mut b)
                .unwrap();
            assert_eq!(b.len() as u64, *size);
            let names = EntityNames::decode(&b).unwrap();
            counts.0 += 1;
            counts.1 += names.rows().len();
            for r in names.rows() {
                assert_eq!(
                    r.id,
                    u32::from_le_bytes(b[r.row * 32 + 28..r.row * 32 + 32].try_into().unwrap())
                );
                assert_eq!(
                    r.name_bytes,
                    &b[r.row * 32..r.row * 32 + r.name_bytes.len()]
                );
                if r.name_bytes.is_empty() {
                    counts.2 += 1;
                }
            }
            let unique: BTreeSet<_> = names.rows().iter().map(|r| r.id).collect();
            counts.3 += names.rows().len() - unique.len();
            if names.rows().iter().skip(1).any(|r| r.id == 0) {
                counts.4 += 1;
            }
        }
        // 84 additional nonzero-ID variants plus two later ID-zero rows that
        // repeat their tables' sentinel ID, all retained by candidates().
        // The census was taken on the 2025 Steam install from its `file.txt`
        // catalog. The documented PlayOnline install has no catalog, so its
        // census walks every ROM*/ DAT on disk instead: a different install
        // and a different enumeration, not a decoder change (measured re676).
        let expected = if catalog.is_some() {
            (259, 107283, 4577, 86, 2)
        } else {
            PLAYONLINE_COUNTS
        };
        assert_eq!(counts, expected);
        for (slot, ordinal, expected) in [
            (6820, 100, b"West Ronfaure".as_slice()),
            (6829, 109, b"Pashhow Marshlands"),
            (6830, 110, b"Rolanberry Fields"),
        ] {
            let path = crate::ftable::FileTables::path_for(root, &tables.resolve(slot).unwrap());
            let b = std::fs::read(path).unwrap();
            let names = EntityNames::decode(&b).unwrap();
            assert_eq!(
                names.inferred_area(&areas).unwrap(),
                InferredArea {
                    ordinal,
                    name_bytes: expected
                }
            );
        }
        let b = std::fs::read(root.join("ROM/281/83.DAT")).unwrap();
        let names = EntityNames::decode(&b).unwrap();
        assert!(names.inferred_area(&areas).is_none());
        assert_eq!(
            names
                .candidates(0x13f40b9)
                .map(|r| r.name_bytes)
                .collect::<Vec<_>>(),
            vec![b"Capacious Coffer".as_slice(), b"Modest Coffer".as_slice()]
        );
    }
    /// Entity-name census on the PlayOnline install without `file.txt`
    /// (see the comment at its use).
    const PLAYONLINE_COUNTS: (usize, usize, usize, usize, usize) = (306, 123143, 4902, 89, 2);
    /// Every `ROM*/<n>/<m>.DAT` under `root`, as root-relative paths with sizes,
    /// in a stable order.
    fn rom_dat_files(root: &std::path::Path) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        for rom in std::fs::read_dir(root).unwrap() {
            let rom = rom.unwrap();
            let rom_name = rom.file_name().to_string_lossy().into_owned();
            if !rom_name.starts_with("ROM") || !rom.file_type().unwrap().is_dir() {
                continue;
            }
            for dir in std::fs::read_dir(rom.path()).unwrap() {
                let dir = dir.unwrap();
                if !dir.file_type().unwrap().is_dir() {
                    continue;
                }
                let dir_name = dir.file_name().to_string_lossy().into_owned();
                for file in std::fs::read_dir(dir.path()).unwrap() {
                    let file = file.unwrap();
                    let name = file.file_name().to_string_lossy().into_owned();
                    let md = file.metadata().unwrap();
                    if md.is_file() {
                        out.push((format!("{rom_name}/{dir_name}/{name}"), md.len()));
                    }
                }
            }
        }
        out.sort();
        out
    }
}
