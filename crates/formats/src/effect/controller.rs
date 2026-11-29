//! Owned type-7 effect command framing, observed 2026-10-10.
//! Three record-relative section offsets are at payload +0x10..+0x18.
//! The word at +0x1c is opaque metadata, not a fourth section offset.
//! See docs/research/steam-client-layout.md and provenance.md. No timing,
//! emission, attachment or execution semantics are assigned here.
use super::{Command, Section};
use crate::{io, rom, FormatError, FormatResult};

const HEADER_SIZE: usize = 32;
const MAX_COMMANDS: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct Type7Program<'a> {
    pub header: &'a [u8],
    /// Source order only; these are not named as lifecycle stages.
    pub sections: [Section<'a>; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Type7Reference {
    pub leading_word: u32,
    pub name: [u8; 4],
    pub trailing_word: u32,
}

impl Type7Program<'_> {
    /// Observed exact 0x0402/0x0403 named-record envelopes. Callers retain
    /// unresolved/external names; no fallback, dispatch or time unit is inferred.
    pub fn record_references(&self) -> impl Iterator<Item = (usize, &Command<'_>, Type7Reference)> {
        self.sections.iter().enumerate().flat_map(|(section, s)| {
            s.commands.iter().filter_map(move |command| {
                if !matches!(command.header, 0x0402 | 0x0403) || command.data.len() != 12 {
                    return None;
                }
                Some((
                    section,
                    command,
                    Type7Reference {
                        leading_word: u32::from_le_bytes(command.data[..4].try_into().unwrap()),
                        name: command.data[4..8].try_into().unwrap(),
                        trailing_word: u32::from_le_bytes(command.data[8..].try_into().unwrap()),
                    },
                ))
            })
        })
    }
}

pub fn parse_type7_program(payload: &[u8]) -> FormatResult<Type7Program<'_>> {
    if !payload.len().is_multiple_of(rom::REGION_ALIGN) {
        return Err(FormatError::InvalidEffect("controller payload alignment"));
    }
    let header = payload.get(..HEADER_SIZE).ok_or(FormatError::Truncated {
        offset: 0,
        wanted: HEADER_SIZE,
        had: payload.len(),
    })?;
    let mut offsets = [0usize; 3];
    for (i, offset) in offsets.iter_mut().enumerate() {
        *offset = (io::u32_at(header, 0x10 + i * 4)? as usize)
            .checked_sub(rom::RECORD_HEADER_SIZE)
            .ok_or(FormatError::InvalidEffect(
                "controller section before payload",
            ))?;
        if *offset < HEADER_SIZE || *offset >= payload.len() || !offset.is_multiple_of(4) {
            return Err(FormatError::InvalidEffect(
                "controller section outside command region",
            ));
        }
    }
    // re753: the bytes between the header and the first section are not
    // read through any offset. Two owned records carry four nonzero words
    // there (the first of two `pip0` routines in the "kage" Shadowbind banks
    // HumeM 33415 and ElvaanM 34952, word 0x1c = 1); they are kept unread.
    if offsets.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(FormatError::InvalidEffect(
            "controller offsets or header padding",
        ));
    }
    let mut sections = Vec::with_capacity(3);
    for (index, &offset) in offsets.iter().enumerate() {
        let end = offsets.get(index + 1).copied().unwrap_or(payload.len());
        let mut at = offset;
        let mut commands = Vec::new();
        loop {
            if commands.len() == MAX_COMMANDS || end.saturating_sub(at) < 4 {
                return Err(FormatError::InvalidEffect(
                    "unterminated/excessive controller section",
                ));
            }
            let raw = io::u32_at(payload, at)?;
            let words = ((raw >> 8) & 0x1f) as usize;
            let next = at + words * 4;
            if words == 0 || next > end {
                return Err(FormatError::InvalidEffect(
                    "controller command crosses section boundary",
                ));
            }
            commands.push(Command {
                offset: at,
                header: raw,
                data: &payload[at + 4..next],
            });
            at = next;
            if raw as u8 == 0 {
                if payload[at..end].iter().any(|byte| *byte != 0) {
                    return Err(FormatError::InvalidEffect(
                        "nonzero controller section tail",
                    ));
                }
                break;
            }
        }
        sections.push(Section { offset, commands });
    }
    Ok(Type7Program {
        header,
        sections: sections.try_into().unwrap(),
    })
}

pub fn collect_type7_programs<'a>(
    bytes: &'a [u8],
    records: &[rom::ChunkHead],
) -> FormatResult<Vec<(usize, [u8; 4], Type7Program<'a>)>> {
    records
        .iter()
        .filter(|r| r.declared & 0x7f == 7)
        .map(|r| {
            let start =
                r.offset
                    .checked_add(rom::RECORD_HEADER_SIZE)
                    .ok_or(FormatError::InvalidEffect(
                        "controller payload offset overflow",
                    ))?;
            let end = r
                .offset
                .checked_add(r.region())
                .ok_or(FormatError::InvalidEffect(
                    "controller record span overflow",
                ))?;
            let payload = bytes.get(start..end).ok_or(FormatError::InvalidEffect(
                "controller record span outside container",
            ))?;
            Ok((r.offset, r.tag, parse_type7_program(payload)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; 80];
        for (i, offset) in [48u32, 60, 88].into_iter().enumerate() {
            bytes[16 + i * 4..20 + i * 4].copy_from_slice(&offset.to_le_bytes());
        }
        // Metadata can be unaligned and outside the record. It is not an offset.
        bytes[28..32].copy_from_slice(&9999u32.to_le_bytes());
        for (at, word) in [
            (32, 0x0169u32),
            (36, 0x016a),
            (40, 0x80000100),
            (44, 0x0402),
            (48, 0x0055000b),
            (52, u32::from_le_bytes(*b"test")),
            (56, 9),
            (60, 0x0200),
            (64, 5),
            (72, 0x0100),
        ] {
            bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }
    #[test]
    fn three_sections_preserve_flags_metadata_envelopes_and_exact_bytes() {
        let bytes = fixture();
        let parsed = parse_type7_program(&bytes).unwrap();
        assert_eq!(parsed.sections.map(|s| s.offset), [32, 44, 72]);
        let parsed = parse_type7_program(&bytes).unwrap();
        let refs = parsed.record_references().collect::<Vec<_>>();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].0, 1);
        assert_eq!(
            refs[0].2,
            Type7Reference {
                leading_word: 0x0055000b,
                name: *b"test",
                trailing_word: 9
            }
        );
        let mut rebuilt = vec![0; bytes.len()];
        rebuilt[..32].copy_from_slice(parsed.header);
        for command in parsed.sections.iter().flat_map(|s| &s.commands) {
            rebuilt[command.offset..command.offset + 4]
                .copy_from_slice(&command.header.to_le_bytes());
            rebuilt[command.offset + 4..command.offset + 4 + command.data.len()]
                .copy_from_slice(command.data);
        }
        assert_eq!(rebuilt, bytes);
        let mut other = bytes.clone();
        other[44..48].copy_from_slice(&0x0403u32.to_le_bytes());
        assert_eq!(
            parse_type7_program(&other)
                .unwrap()
                .record_references()
                .count(),
            1
        );
        other[44..48].copy_from_slice(&0x4403u32.to_le_bytes());
        assert_eq!(
            parse_type7_program(&other)
                .unwrap()
                .record_references()
                .count(),
            0
        );
    }
    #[test]
    fn rejects_bad_offsets_lengths_terminators_padding_and_collection_spans() {
        let bytes = fixture();
        for size in 0..bytes.len() {
            assert!(parse_type7_program(&bytes[..size]).is_err());
        }
        for (at, word) in [
            (16, 0u32),
            (16, 47),
            (20, 48),
            (20, 61),
            (24, 1000),
            (44, 0x0002),
            (44, 0x1f02),
            (40, 0x0101),
            (68, 1),
            (72, 0x0101),
            (76, 1),
        ] {
            let mut bad = bytes.clone();
            bad[at..at + 4].copy_from_slice(&word.to_le_bytes());
            assert!(
                parse_type7_program(&bad).is_err(),
                "mutation {at}/{word:#x}"
            );
        }
        // re753: bytes between the header and the first section are not read
        // through any offset (two owned "kage" banks carry nonzero words
        // there), so a later first section parses and leaves them unread.
        let mut gap = bytes.clone();
        gap[16..20].copy_from_slice(&56u32.to_le_bytes());
        let parsed = parse_type7_program(&gap).unwrap();
        assert_eq!(parsed.sections[0].offset, 40);
        for record in [
            rom::ChunkHead {
                offset: usize::MAX,
                tag: *b"main",
                declared: 7,
            },
            rom::ChunkHead {
                offset: 0,
                tag: *b"main",
                declared: 7,
            },
            rom::ChunkHead {
                offset: 64,
                tag: *b"main",
                declared: 0x307,
            },
        ] {
            assert!(collect_type7_programs(&bytes, &[record]).is_err());
        }
        let middle = 32 + (MAX_COMMANDS + 1) * 4;
        let last = middle + 4;
        let mut excessive = vec![0; (last + 4).next_multiple_of(16)];
        for (i, offset) in [32, middle, last].into_iter().enumerate() {
            excessive[16 + i * 4..20 + i * 4]
                .copy_from_slice(&((offset + 16) as u32).to_le_bytes());
        }
        for at in (32..middle - 4).step_by(4) {
            excessive[at..at + 4].copy_from_slice(&0x0101u32.to_le_bytes());
        }
        for at in [middle - 4, middle, last] {
            excessive[at..at + 4].copy_from_slice(&0x0100u32.to_le_bytes());
        }
        assert!(parse_type7_program(&excessive).is_err());
    }
    #[test]
    fn owned_cure_candidate_and_earlier_compact_controllers_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        for (relative, expected) in [
            ("ROM/10/9.DAT", 3),
            ("ROM/11/32.DAT", 1),
            ("ROM/268/44.DAT", 27),
        ] {
            let bytes = std::fs::read(root.join(relative)).unwrap();
            let records = rom::walk_chunks(&bytes).unwrap();
            let programs = collect_type7_programs(&bytes, &records).unwrap();
            assert_eq!(programs.len(), expected);
            if relative == "ROM/10/9.DAT" {
                let main = &programs[0];
                assert_eq!(main.1, *b"main");
                assert_eq!(main.2.record_references().next().unwrap().2.name, *b"tgt0");
                assert_eq!(programs[2].1, *b"tgt0");
                assert_eq!(
                    programs[2]
                        .2
                        .record_references()
                        .filter(|(_, c, _)| c.header == 0x0402)
                        .count(),
                    7
                );
            }
        }
    }
}
