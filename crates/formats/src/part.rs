//! Body-part asset records (`hm_b`, `hf_b`, `tr_b`, … families).
//!
//! Established empirically 2026-10-06 (`[OBS]`,
//! `docs/research/steam-client-layout.md`). This module indexes the two
//! record classes observed in body-part files and extracts the 4-character
//! attachment names from descriptor records.
//!
//! **Not decoded:** mesh geometry, skeleton, and animation. The classic
//! `IMSH`/`MODL` tags are absent from this client, so no payload semantics
//! are assumed here beyond what is stated below.

use std::collections::BTreeMap;

use crate::error::{FormatError, FormatResult};
use crate::rom::{self, ChunkHead};

/// A 4-character lowercase attachment name observed in descriptor records.
///
/// Detected as four bytes in `a`–`z` at a 2-byte-aligned payload offset,
/// followed by four NUL bytes. Names are stable per (tag, offset): across 50
/// sampled body-part files every descriptor tag reported the same name at
/// every offset it used.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttachmentName {
    /// Descriptor record tag the name was found in, e.g. `atb0`.
    pub tag: [u8; 4],
    /// Payload-relative offset of the name.
    pub offset: usize,
    pub name: [u8; 4],
}

impl AttachmentName {
    pub fn tag_str(&self) -> String {
        String::from_utf8_lossy(&self.tag).into_owned()
    }

    pub fn name_str(&self) -> String {
        String::from_utf8_lossy(&self.name).into_owned()
    }
}

/// Record classes observed in a body-part file.
///
/// The suffix digit is the only confirmed distinction; `Descriptor` records
/// are small (observed regions 0xa0–0xe0) and carry attachment names, while
/// `Payload` records are large and carry an offset table. No semantic label
/// is claimed for either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecordClass {
    /// Tag ending in `0`.
    Descriptor,
    /// Tag ending in `1`.
    Payload,
    /// Any other tag, including `end\0`.
    Other,
}

impl RecordClass {
    pub fn of(tag: [u8; 4]) -> Self {
        match tag[3] {
            b'0' => Self::Descriptor,
            b'1' => Self::Payload,
            _ => Self::Other,
        }
    }
}

/// Indexed body-part file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyPartFile {
    pub family: [u8; 4],
    pub records: Vec<ChunkHead>,
    pub attachment_names: Vec<AttachmentName>,
}

impl BodyPartFile {
    pub fn record_count(&self) -> usize {
        self.records.len()
    }

    pub fn names(&self) -> impl Iterator<Item = &AttachmentName> {
        self.attachment_names.iter()
    }

    /// Distinct attachment names in this file.
    pub fn distinct_names(&self) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        for entry in &self.attachment_names {
            *out.entry(entry.name_str()).or_default() += 1;
        }
        out
    }

    /// Count records by class.
    pub fn class_counts(&self) -> BTreeMap<RecordClass, usize> {
        let mut out = BTreeMap::new();
        for record in &self.records {
            *out.entry(RecordClass::of(record.tag)).or_default() += 1;
        }
        out
    }
}

/// Scan a record payload for 4-character lowercase attachment names.
///
/// Offsets are 2-byte aligned relative to the payload; a name must be four
/// `a`–`z` bytes followed by four NUL bytes. This is a name *shape* test, not
/// a semantic one, so it can in principle match unrelated data.
pub fn find_attachment_names(bytes: &[u8], record: &ChunkHead) -> Vec<(usize, [u8; 4])> {
    let payload = record.payload_at();
    let end = payload.saturating_add(record.region().saturating_sub(rom::RECORD_HEADER_SIZE));
    let Some(slice) = bytes.get(payload..end) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i + 8 <= slice.len() {
        let candidate = &slice[i..i + 4];
        let padded = slice.get(i + 4..i + 8) == Some(&[0u8; 4]);
        if padded && candidate.iter().all(|b| b.is_ascii_lowercase()) {
            if let Ok(name) = <[u8; 4]>::try_from(candidate) {
                out.push((i, name));
            }
        }
        i += 2;
    }
    out
}

/// Parse a body-part file: index records and collect attachment names.
///
/// The header 4CC is the asset family prefix (`hm_b`, `tr_b`, …), not a
/// generic magic, so it is returned rather than validated against a list.
pub fn parse_body_part(bytes: &[u8]) -> FormatResult<BodyPartFile> {
    let mut family = [0u8; 4];
    if bytes.len() < rom::HEADER_SIZE {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: rom::HEADER_SIZE,
            had: bytes.len(),
        });
    }
    family.copy_from_slice(&bytes[..4]);

    let records = rom::walk_chunks(bytes)?;
    let attachment_names = records
        .iter()
        .filter(|record| RecordClass::of(record.tag) == RecordClass::Descriptor)
        .flat_map(|record| {
            find_attachment_names(bytes, record)
                .into_iter()
                .map(move |(offset, name)| AttachmentName {
                    tag: record.tag,
                    offset,
                    name,
                })
        })
        .collect();

    Ok(BodyPartFile {
        family,
        records,
        attachment_names,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(tag: &[u8; 4], declared: u32) -> Vec<u8> {
        let mut v = tag.to_vec();
        v.extend_from_slice(&declared.to_le_bytes());
        v.extend_from_slice(&[0u8; 8]);
        v.resize(
            v.len() + rom::declared_region(declared) - rom::RECORD_HEADER_SIZE,
            0,
        );
        v
    }

    fn body_part_fixture() -> Vec<u8> {
        let mut bytes = vec![0u8; rom::HEADER_SIZE];
        bytes[..4].copy_from_slice(b"hm_b");
        bytes[4..8].copy_from_slice(&0x0101u32.to_le_bytes());
        bytes.extend_from_slice(&record(b"atb0", 0x207)); // region 0x40
        bytes.extend_from_slice(&record(b"end\0", 0x80));
        // Names at payload +0x10 and +0x20 of the atb0 descriptor.
        let at = rom::HEADER_SIZE + rom::RECORD_HEADER_SIZE;
        bytes[at + 0x10..at + 0x14].copy_from_slice(b"skaz");
        bytes[at + 0x20..at + 0x24].copy_from_slice(b"dada");
        bytes
    }

    #[test]
    fn classifies_by_suffix_digit() {
        assert_eq!(RecordClass::of(*b"atb0"), RecordClass::Descriptor);
        assert_eq!(RecordClass::of(*b"at11"), RecordClass::Payload);
        assert_eq!(RecordClass::of(*b"end\0"), RecordClass::Other);
        assert_eq!(RecordClass::of(*b"ati2"), RecordClass::Other);
    }

    #[test]
    fn indexes_records_and_names() {
        let part = parse_body_part(&body_part_fixture()).unwrap();
        assert_eq!(&part.family, b"hm_b");
        assert_eq!(part.record_count(), 2);
        assert_eq!(part.attachment_names.len(), 2);
        assert_eq!(part.attachment_names[0].name_str(), "skaz");
        assert_eq!(part.attachment_names[0].offset, 0x10);
        assert_eq!(part.attachment_names[1].name_str(), "dada");
        assert_eq!(part.attachment_names[1].tag_str(), "atb0");

        let counts = part.class_counts();
        let count_of = |class| counts.get(&class).copied().unwrap_or(0);
        assert_eq!(count_of(RecordClass::Descriptor), 1);
        assert_eq!(count_of(RecordClass::Payload), 0);
        assert_eq!(count_of(RecordClass::Other), 1);
    }

    #[test]
    fn name_requires_lowercase_and_nul_padding() {
        let mut bytes = body_part_fixture();
        let at = rom::HEADER_SIZE + rom::RECORD_HEADER_SIZE;
        // Both names are found in the pristine fixture.
        let names = |bytes: &[u8]| {
            let records = walk(bytes);
            find_attachment_names(bytes, &records[0])
        };
        assert_eq!(names(&bytes).len(), 2);
        // Uppercase is not a name; only `dada` at +0x20 survives.
        bytes[at + 0x10..at + 0x14].copy_from_slice(b"SKAZ");
        assert_eq!(names(&bytes).len(), 1);
        // Missing NUL padding is not a name either.
        bytes[at + 0x10..at + 0x14].copy_from_slice(b"skaz");
        // Filler must not itself be a lowercase name; use digits.
        bytes[at + 0x14..at + 0x18].copy_from_slice(b"1234");
        assert_eq!(names(&bytes).len(), 1);
    }

    #[test]
    fn odd_alignment_is_not_scanned() {
        let mut bytes = body_part_fixture();
        let at = rom::HEADER_SIZE + rom::RECORD_HEADER_SIZE;
        bytes[at + 0x10..at + 0x14].copy_from_slice(b"\0\0\0\0");
        bytes[at + 0x20..at + 0x24].copy_from_slice(b"\0\0\0\0");
        // Place a name at an odd payload offset.
        bytes[at + 0x11..at + 0x15].copy_from_slice(b"skaz");
        bytes[at + 0x15..at + 0x19].copy_from_slice(&[0u8; 4]);
        assert!(find_attachment_names(&bytes, &walk(&bytes)[0]).is_empty());
    }

    fn walk(bytes: &[u8]) -> Vec<ChunkHead> {
        rom::walk_chunks(bytes).unwrap()
    }

    /// Gated on the user's install: the observed body-part shape must hold
    /// across sampled files from several part families.
    #[test]
    fn real_body_parts_match_observed_shape() {
        let Some(root) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let root = std::path::Path::new(&root);
        let mut sampled = 0usize;
        let mut with_names = 0usize;
        let mut names_total = 0usize;
        // Known part families; take the first few files of each.
        for family in [b"hm_b", b"hf_b", b"tr_b", b"em_b", b"ef_b"] {
            let mut found = 0;
            for dir in std::fs::read_dir(root.join("ROM")).expect("ROM dir") {
                let dir = dir.expect("dir entry").path();
                if !dir.is_dir() {
                    continue;
                }
                let Ok(entries) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    let Ok(bytes) = std::fs::read(&path) else {
                        continue;
                    };
                    if bytes.len() < 8 || &bytes[..4] != family {
                        continue;
                    }
                    let Ok(part) = parse_body_part(&bytes) else {
                        continue;
                    };
                    sampled += 1;
                    if !part.attachment_names.is_empty() {
                        with_names += 1;
                    }
                    names_total += part.attachment_names.len();
                    found += 1;
                    if found >= 20 {
                        break;
                    }
                }
                if found >= 20 {
                    break;
                }
            }
        }
        println!("body-part files sampled: {sampled}; with attachment names: {with_names}");
        assert!(sampled >= 40, "sampled too few body-part files: {sampled}");
        // Roughly a third of body-part files expose attachment names, so the
        // bound is loose; it guards against the detector silently failing.
        assert!(
            with_names * 5 >= sampled,
            "attachment-name detection regressed: {with_names}/{sampled}"
        );
        assert!(names_total > with_names, "expected multiple names per file");
    }
}
