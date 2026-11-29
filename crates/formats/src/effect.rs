//! Bounded command framing for observed type-5 zone effect records.
//!
//! Four record-relative section offsets occur at payload +0x70. Each command
//! has a u32 header: low byte opcode, bits8..12 size in four-byte words (header
//! included), remaining bits retained without interpretation. Opcode0 ends a
//! section and may carry opaque parameters. Commands do not yet execute;
//! lifecycle, coordinate/material semantics and other effect families are open.

use crate::error::{FormatError, FormatResult};
use crate::{io, rom};

mod archive;
mod controller;
mod curve;
mod primitive;
mod triangles;
pub use archive::{Archive, RecordScopes, Scope, Scoped};
pub use controller::{collect_type7_programs, parse_type7_program, Type7Program, Type7Reference};
pub use curve::{parse_type25_curve, CurvePoint, Type25Curve};
pub use primitive::{
    collect_type33_geometry, parse_type33_geometry, PrimitiveGroup, PrimitiveVertex, Type33Geometry,
};
pub use triangles::{
    collect_type31_geometry, parse_type31_geometry, Type31Geometry, Type31Group, Type31Vertex,
};

const HEADER_SIZE: usize = 0x80;
const MAX_COMMANDS: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct Command<'a> {
    /// Offset relative to the parent record's payload.
    pub offset: usize,
    /// Complete header, including uninterpreted parameter/curve flags.
    pub header: u32,
    /// Bounded command bytes following its header, without copying owned data.
    pub data: &'a [u8],
}

impl Command<'_> {
    pub fn opcode(&self) -> u8 {
        self.header as u8
    }

    /// Observed unflagged 0x2d reference form. Parameter words are retained;
    /// property, timing and interpolation semantics remain uninterpreted.
    pub fn curve_reference(&self) -> Option<CurveReference> {
        if self.header != 0x042d {
            return None;
        }
        self.reference_words()
    }

    /// Observed named-curve envelopes for opcodes 0x60..0x62. The complete
    /// header remains on this command; its packed flags, target property and
    /// timing semantics are not assigned by this accessor. Only the seven
    /// inspected forms are recognized, rather than masking unknown flags.
    pub fn parameter_curve_reference(&self) -> Option<CurveReference> {
        if !matches!(
            self.header,
            0x0462 | 0x4460 | 0x4461 | 0x4462 | 0x8460 | 0x8461 | 0xc460
        ) {
            return None;
        }
        self.reference_words()
    }

    fn reference_words(&self) -> Option<CurveReference> {
        if self.data.len() != 12 {
            return None;
        }
        Some(CurveReference {
            leading_word: u32::from_le_bytes(self.data[..4].try_into().ok()?),
            name: self.data[4..8].try_into().ok()?,
            trailing_word: u32::from_le_bytes(self.data[8..].try_into().ok()?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveReference {
    pub leading_word: u32,
    /// Four-byte name; all-zero is an observed null reference, not a curve id.
    pub name: [u8; 4],
    pub trailing_word: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section<'a> {
    pub offset: usize,
    /// Includes the terminating command and preserves its opaque parameters.
    pub commands: Vec<Command<'a>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Type5Program<'a> {
    /// Header metadata, retained without assigning lifecycle semantics.
    pub header: &'a [u8],
    /// Source order only; the four sections are not yet named as lifecycle stages.
    pub sections: [Section<'a>; 4],
}

/// Parse one *bounded type-5 record payload*, rather than searching arbitrary
/// bytes for command signatures. Established on owned75/125/126/118 records.
pub fn parse_type5_program(payload: &[u8]) -> FormatResult<Type5Program<'_>> {
    let header = payload.get(..HEADER_SIZE).ok_or(FormatError::Truncated {
        offset: 0,
        wanted: HEADER_SIZE,
        had: payload.len(),
    })?;
    let mut offsets = [0usize; 4];
    for (i, offset) in offsets.iter_mut().enumerate() {
        let relative = io::u32_at(header, 0x70 + i * 4)? as usize;
        *offset =
            relative
                .checked_sub(rom::RECORD_HEADER_SIZE)
                .ok_or(FormatError::InvalidEffect(
                    "section offset before record payload",
                ))?;
        if *offset < HEADER_SIZE || *offset >= payload.len() || !offset.is_multiple_of(4) {
            return Err(FormatError::InvalidEffect(
                "section offset outside command region",
            ));
        }
    }
    if offsets.windows(2).any(|p| p[0] >= p[1]) {
        return Err(FormatError::InvalidEffect(
            "overlapping or unordered section offsets",
        ));
    }
    let mut sections = Vec::with_capacity(4);
    for (i, &offset) in offsets.iter().enumerate() {
        let end = offsets.get(i + 1).copied().unwrap_or(payload.len());
        let mut at = offset;
        let mut commands = Vec::new();
        loop {
            if commands.len() == MAX_COMMANDS || end.saturating_sub(at) < 4 {
                return Err(FormatError::InvalidEffect(
                    "unterminated or excessive command section",
                ));
            }
            let raw = io::u32_at(payload, at)?;
            let words = ((raw >> 8) & 0x1f) as usize;
            let next = at + words * 4;
            if words == 0 || next > end {
                return Err(FormatError::InvalidEffect(
                    "command length crosses section boundary",
                ));
            }
            commands.push(Command {
                offset: at,
                header: raw,
                data: &payload[at + 4..next],
            });
            at = next;
            if raw as u8 == 0 {
                if payload[at..end].iter().any(|b| *b != 0) {
                    return Err(FormatError::InvalidEffect(
                        "nonzero data after section terminator",
                    ));
                }
                break;
            }
        }
        sections.push(Section { offset, commands });
    }
    Ok(Type5Program {
        header,
        sections: sections.try_into().unwrap(),
    })
}

/// Collect only type-5 programs from already walked, bounded record spans.
pub fn collect_from_container<'a>(
    bytes: &'a [u8],
    records: &[rom::ChunkHead],
) -> FormatResult<Vec<(usize, [u8; 4], Type5Program<'a>)>> {
    let mut programs = Vec::new();
    for record in records.iter().filter(|r| r.declared & 0x7f == 5) {
        if record.region() < rom::RECORD_HEADER_SIZE {
            return Err(FormatError::InvalidEffect("record shorter than header"));
        }
        let end = record
            .offset
            .checked_add(record.region())
            .ok_or(FormatError::InvalidEffect("record span overflow"))?;
        let payload = bytes
            .get(record.payload_at()..end)
            .ok_or(FormatError::InvalidEffect("record span outside container"))?;
        programs.push((record.offset, record.tag, parse_type5_program(payload)?));
    }
    Ok(programs)
}

pub fn parse_effect_member(_bytes: &[u8]) -> FormatResult<()> {
    Err(FormatError::NotImplemented("effect: emitter/texture lists"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameter_curve_envelopes_preserve_words_and_reject_unknown_flags_or_spans() {
        let mut data = Vec::new();
        data.extend_from_slice(&17u32.to_le_bytes());
        data.extend_from_slice(b"kcr1");
        data.extend_from_slice(&23u32.to_le_bytes());
        for header in [0x0462, 0x4460, 0x4461, 0x4462, 0x8460, 0x8461, 0xc460] {
            let command = Command {
                offset: 128,
                header,
                data: &data,
            };
            assert_eq!(
                command.parameter_curve_reference(),
                Some(CurveReference {
                    leading_word: 17,
                    name: *b"kcr1",
                    trailing_word: 23,
                })
            );
            assert!(command.curve_reference().is_none());
            for end in 0..data.len() {
                assert!(Command {
                    data: &data[..end],
                    ..command
                }
                .parameter_curve_reference()
                .is_none());
            }
        }
        data.extend_from_slice(&0u32.to_le_bytes());
        assert!(Command {
            offset: 128,
            header: 0x8460,
            data: &data
        }
        .parameter_curve_reference()
        .is_none());
        for header in [
            0x0460, 0x0461, 0x8462, 0xc461, 0xc462, 0x10462, 0x0362, 0x042d,
        ] {
            assert!(Command {
                offset: 128,
                header,
                data: &data[..12]
            }
            .parameter_curve_reference()
            .is_none());
        }
        data[4..8].fill(0);
        assert_eq!(
            Command {
                offset: 128,
                header: 0x8460,
                data: &data[..12]
            }
            .parameter_curve_reference()
            .unwrap()
            .name,
            [0; 4]
        );
    }

    #[test]
    fn curve_reference_preserves_words_nulls_and_opaque_flagged_forms() {
        let mut data = [0u8; 12];
        data[..4].copy_from_slice(&17u32.to_le_bytes());
        data[4..8].copy_from_slice(b"wave");
        data[8..].copy_from_slice(&3u32.to_le_bytes());
        let command = Command {
            offset: 128,
            header: 0x042d,
            data: &data,
        };
        assert_eq!(
            command.curve_reference(),
            Some(CurveReference {
                leading_word: 17,
                name: *b"wave",
                trailing_word: 3,
            })
        );
        data[4..8].fill(0);
        let command = Command {
            offset: 128,
            header: 0x042d,
            data: &data,
        };
        assert_eq!(command.curve_reference().unwrap().name, [0; 4]);
        for header in [0xe42d, 0x042e, 0x032d] {
            assert!(Command { header, ..command }.curve_reference().is_none());
        }
        assert!(Command {
            data: &data[..8],
            ..command
        }
        .curve_reference()
        .is_none());
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; 0x100];
        for i in 0..4 {
            let at = 0x80 + i * 0x20;
            bytes[0x70 + i * 4..0x74 + i * 4].copy_from_slice(&((at + 16) as u32).to_le_bytes());
            bytes[at..at + 4].copy_from_slice(&0xe409u32.to_le_bytes());
            for j in 0..3 {
                bytes[at + 4 + j * 4..at + 8 + j * 4]
                    .copy_from_slice(&(j as f32 + 0.5).to_le_bytes());
            }
            bytes[at + 16..at + 20].copy_from_slice(&0x100u32.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn flags_unknown_commands_and_opaque_terminator_parameters_are_preserved() {
        let mut bytes = fixture();
        bytes[0xa0..0xa4].copy_from_slice(&0xe4fau32.to_le_bytes());
        bytes[0xe0..0xe4].copy_from_slice(&0x300u32.to_le_bytes());
        bytes[0xe4..0xe8].copy_from_slice(&1f32.to_le_bytes());
        bytes[0xe8..0xec].copy_from_slice(&2f32.to_le_bytes());
        bytes[0xec..].fill(0);
        let program = parse_type5_program(&bytes).unwrap();
        assert_eq!(program.header, &bytes[..0x80]);
        assert_eq!(program.sections[0].commands[0].header, 0xe409);
        assert_eq!(program.sections[0].commands[0].data, &bytes[0x84..0x90]);
        assert_eq!(program.sections[1].commands[0].opcode(), 0xfa);
        assert_eq!(program.sections[3].commands.len(), 1);
        assert_eq!(program.sections[3].commands[0].data, &bytes[0xe4..0xec]);
    }

    #[test]
    fn rejects_bad_offsets_lengths_missing_termination_and_nonzero_padding() {
        let original = fixture();
        assert!(parse_type5_program(&original[..0x7f]).is_err());
        for offset in [0u32, 15, 0x80, 0x91, 0xffff_fffc] {
            let mut bytes = original.clone();
            bytes[0x70..0x74].copy_from_slice(&offset.to_le_bytes());
            assert!(parse_type5_program(&bytes).is_err());
        }
        let mut bytes = original.clone();
        bytes[0x74..0x78].copy_from_slice(&0x90u32.to_le_bytes());
        assert!(parse_type5_program(&bytes).is_err());
        for raw in [9u32, 0x1f09] {
            let mut bytes = original.clone();
            bytes[0x80..0x84].copy_from_slice(&raw.to_le_bytes());
            assert!(parse_type5_program(&bytes).is_err());
        }
        let mut bytes = original.clone();
        for at in (0x90..0xa0).step_by(4) {
            bytes[at..at + 4].copy_from_slice(&0x105u32.to_le_bytes());
        }
        assert!(parse_type5_program(&bytes).is_err());
        let mut bytes = original;
        bytes[0x94] = 1;
        assert!(parse_type5_program(&bytes).is_err());
        // Exactly the cap, including termination, remains valid; one extra
        // command must reject even when the whole section is in bounds.
        for count in [MAX_COMMANDS - 1, MAX_COMMANDS] {
            let second = HEADER_SIZE + (count + 1) * 4;
            let mut bytes = vec![0; second + 12];
            for (i, at) in [HEADER_SIZE, second, second + 4, second + 8]
                .into_iter()
                .enumerate()
            {
                bytes[0x70 + 4 * i..0x74 + 4 * i]
                    .copy_from_slice(&((at + 16) as u32).to_le_bytes());
            }
            for at in (HEADER_SIZE..second - 4).step_by(4) {
                bytes[at..at + 4].copy_from_slice(&0x105u32.to_le_bytes());
            }
            for at in (second - 4..second + 12).step_by(4) {
                bytes[at..at + 4].copy_from_slice(&0x100u32.to_le_bytes());
            }
            assert_eq!(parse_type5_program(&bytes).is_ok(), count < MAX_COMMANDS);
        }
    }

    #[test]
    fn owned_type5_programs_have_four_bounded_sections() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        for (source, count, commands) in [
            (75, 292, 4457),
            (125, 523, 8831),
            (126, 407, 5502),
            (118, 8, 62),
        ] {
            let bytes =
                std::fs::read(std::path::Path::new(&root).join(format!("ROM/0/{source}.DAT")))
                    .unwrap();
            let records = rom::walk_chunks(&bytes).unwrap();
            let programs = collect_from_container(&bytes, &records).unwrap();
            assert_eq!(programs.len(), count);
            assert_eq!(
                programs
                    .iter()
                    .flat_map(|(_, _, p)| &p.sections)
                    .map(|s| s.commands.len())
                    .sum::<usize>(),
                commands
            );
        }
    }

    #[test]
    fn collection_rejects_invalid_parent_spans_and_ignores_other_record_types() {
        let record = rom::ChunkHead {
            offset: usize::MAX,
            tag: *b"test",
            declared: 5,
        };
        assert!(collect_from_container(&[], &[record]).is_err());
        let record = rom::ChunkHead {
            offset: usize::MAX,
            tag: *b"test",
            declared: 0x805,
        };
        assert!(collect_from_container(&[], &[record]).is_err());
        let record = rom::ChunkHead {
            offset: 0,
            tag: *b"test",
            declared: 0x805,
        };
        assert!(collect_from_container(&[0; 16], &[record]).is_err());
        let other = rom::ChunkHead {
            offset: 0,
            tag: *b"test",
            declared: 0x80,
        };
        assert!(collect_from_container(&[0; 16], &[other])
            .unwrap()
            .is_empty());
    }
}
