//! Group identity uses opening-record offsets, not merely repeated group names.
use super::{parse_type25_curve, parse_type5_program, Type25Curve, Type5Program};
use crate::{
    error::{FormatError, FormatResult},
    rom,
};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// Zero denotes the implicit file group; others are opening-record offsets.
    pub offset: usize,
    pub tag: [u8; 4],
    pub parent: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scoped<T> {
    pub offset: usize,
    pub tag: [u8; 4],
    pub scope: usize,
    pub data: T,
}

/// Record identity/scope without selecting a curve or executing a program.
/// Duplicate names do not destroy the group tree; callers retain ambiguity.
#[derive(Debug)]
pub struct RecordScopes {
    pub scopes: Vec<Scope>,
    record_scopes: HashMap<usize, usize>,
}
impl RecordScopes {
    pub fn parse(bytes: &[u8]) -> FormatResult<Self> {
        Self::from_records(bytes, &rom::walk_chunks(bytes)?)
    }
    pub fn parse_raw_tags(bytes: &[u8]) -> FormatResult<Self> {
        Self::from_records(bytes, &rom::walk_chunks_raw_tags(bytes)?)
    }
    fn from_records(bytes: &[u8], records: &[rom::ChunkHead]) -> FormatResult<Self> {
        let mut result = Self {
            scopes: vec![Scope {
                offset: 0,
                tag: bytes[..4].try_into().unwrap(),
                parent: None,
            }],
            record_scopes: HashMap::new(),
        };
        let mut stack = vec![0usize];
        for (i, record) in records.iter().enumerate() {
            let scope = *stack
                .last()
                .ok_or(FormatError::InvalidEffect("records after file group close"))?;
            result.record_scopes.insert(record.offset, scope);
            match record.declared & 0x7f {
                1 => {
                    let child = result.scopes.len();
                    result.scopes.push(Scope {
                        offset: record.offset,
                        tag: record.tag,
                        parent: Some(scope),
                    });
                    stack.push(child);
                }
                0 => {
                    stack.pop();
                    if stack.is_empty() && i + 1 != records.len() {
                        return Err(FormatError::InvalidEffect(
                            "file group closed before container end",
                        ));
                    }
                }
                _ => {}
            }
        }
        if !stack.is_empty() {
            return Err(FormatError::InvalidEffect("unclosed effect groups"));
        }
        Ok(result)
    }
    /// Opening records belong to their parent and closing records to the group
    /// they close. Interior byte offsets have no record identity.
    pub fn record_scope(&self, offset: usize) -> Option<usize> {
        self.record_scopes.get(&offset).copied()
    }
}

#[derive(Debug)]
pub struct Archive<'a> {
    pub scopes: Vec<Scope>,
    pub programs: Vec<Scoped<Type5Program<'a>>>,
    curves: Vec<Scoped<Type25Curve>>,
    by_name: HashMap<(usize, [u8; 4]), usize>,
    record_scopes: HashMap<usize, usize>,
}

impl<'a> Archive<'a> {
    /// Supported zone group grammar: type1 opens, type0 closes, including the
    /// terminal close of the implicit file group. No execution order is inferred.
    pub fn parse(bytes: &'a [u8]) -> FormatResult<Self> {
        let records = rom::walk_chunks(bytes)?;
        Self::from_records(bytes, records)
    }

    /// Explicit authoring selection of one program and its referenced local
    /// curves. Unselected programs/curve names are not interpreted. Required
    /// duplicate bindings still reject; group grammar remains fully validated.
    /// This is not a permissive fallback from `parse` or an execution policy.
    pub fn parse_program(bytes: &'a [u8], offset: usize) -> FormatResult<Self> {
        let records = rom::walk_chunks(bytes)?;
        let RecordScopes {
            scopes,
            record_scopes,
        } = RecordScopes::from_records(bytes, &records)?;
        let selected = records
            .iter()
            .find(|r| r.offset == offset && r.declared & 0x7f == 5)
            .ok_or(FormatError::InvalidEffect(
                "selected offset is not a program record",
            ))?;
        let scope = record_scopes[&selected.offset];
        let program = Scoped {
            offset,
            tag: selected.tag,
            scope,
            data: parse_type5_program(
                &bytes[selected.payload_at()..selected.offset + selected.region()],
            )?,
        };
        let names = program
            .data
            .sections
            .iter()
            .flat_map(|s| &s.commands)
            .filter_map(|c| {
                c.curve_reference()
                    .or_else(|| c.parameter_curve_reference())
            })
            .map(|r| r.name)
            .filter(|n| *n != [0; 4])
            .collect::<std::collections::HashSet<_>>();
        let mut archive = Self {
            scopes,
            programs: vec![program],
            curves: Vec::new(),
            by_name: HashMap::new(),
            record_scopes,
        };
        for r in records.iter().filter(|r| {
            r.declared & 0x7f == 25
                && archive.record_scopes[&r.offset] == scope
                && names.contains(&r.tag)
        }) {
            if archive
                .by_name
                .insert((scope, r.tag), archive.curves.len())
                .is_some()
            {
                return Err(FormatError::InvalidEffect(
                    "ambiguous selected local curve id",
                ));
            }
            archive.curves.push(Scoped {
                offset: r.offset,
                tag: r.tag,
                scope,
                data: parse_type25_curve(&bytes[r.payload_at()..r.offset + r.region()])?,
            });
        }
        Ok(archive)
    }

    /// Explicit v0x101 spell-effect containers can contain binary record names.
    /// Retain their bytes and exact scope; do not fall back from strict parsing.
    pub fn parse_raw_tags(bytes: &'a [u8]) -> FormatResult<Self> {
        let records = rom::walk_chunks_raw_tags(bytes)?;
        Self::from_records(bytes, records)
    }

    fn from_records(bytes: &'a [u8], records: Vec<rom::ChunkHead>) -> FormatResult<Self> {
        let RecordScopes {
            scopes,
            record_scopes,
        } = RecordScopes::from_records(bytes, &records)?;
        let mut archive = Self {
            scopes,
            programs: Vec::new(),
            curves: Vec::new(),
            by_name: HashMap::new(),
            record_scopes,
        };
        for record in &records {
            let scope = archive.record_scopes[&record.offset];
            let payload = &bytes[record.payload_at()..record.offset + record.region()];
            match record.declared & 0x7f {
                5 => archive.programs.push(Scoped {
                    offset: record.offset,
                    tag: record.tag,
                    scope,
                    data: parse_type5_program(payload)?,
                }),
                25 => {
                    if archive
                        .by_name
                        .insert((scope, record.tag), archive.curves.len())
                        .is_some()
                    {
                        return Err(FormatError::InvalidEffect(
                            "ambiguous curve id within group",
                        ));
                    }
                    archive.curves.push(Scoped {
                        offset: record.offset,
                        tag: record.tag,
                        scope,
                        data: parse_type25_curve(payload)?,
                    });
                }
                _ => {}
            }
        }
        Ok(archive)
    }

    pub fn curves(&self) -> &[Scoped<Type25Curve>] {
        &self.curves
    }

    /// Group containing a record beginning at this exact container offset.
    /// Opening records belong to their parent; closing records belong to the
    /// group they close. Interior byte offsets have no record identity.
    pub fn record_scope(&self, offset: usize) -> Option<usize> {
        self.record_scopes.get(&offset).copied()
    }

    /// Observed non-null 0x2d and supported 0x60..0x62 named references resolve
    /// group-locally. No global fallback or ancestor search is invented;
    /// unresolved references stay unresolved.
    pub fn curve_in_scope(&self, scope: usize, name: [u8; 4]) -> Option<&Scoped<Type25Curve>> {
        self.by_name
            .get(&(scope, name))
            .and_then(|i| self.curves.get(*i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(bytes: &mut Vec<u8>, tag: [u8; 4], kind: u32, payload: &[u8]) {
        let size = (16 + payload.len()).next_multiple_of(16);
        bytes.extend_from_slice(&tag);
        bytes.extend_from_slice(&(((size as u32) << 3) | kind).to_le_bytes());
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(payload);
        bytes.resize(bytes.len() + size - 16 - payload.len(), 0);
    }

    fn curve(value: f32) -> Vec<u8> {
        [0f32, value, 1., value]
            .into_iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    #[test]
    fn independent_record_scopes_retain_duplicate_names_and_binary_siblings() {
        let mut bytes = vec![0; 32];
        bytes[..4].copy_from_slice(b"care");
        bytes[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        record(&mut bytes, *b"dup0", 25, &curve(1.));
        record(&mut bytes, *b"dup0", 25, &curve(2.));
        record(&mut bytes, *b"end\0", 0, &[]);
        let scopes = RecordScopes::parse_raw_tags(&bytes).unwrap();
        assert_eq!(scopes.record_scope(32), Some(0));
        assert_eq!(scopes.record_scope(64), Some(0));
        assert_eq!(scopes.record_scope(33), None);
        assert!(
            Archive::parse_raw_tags(&bytes).is_err(),
            "duplicate curve lookup stays ambiguous"
        );

        bytes.truncate(32);
        for _ in 0..2 {
            record(&mut bytes, *b"gr00", 1, &[]);
            record(&mut bytes, *b"wa1\x7f", 31, &[]);
            record(&mut bytes, *b"end\0", 0, &[]);
        }
        record(&mut bytes, *b"end\0", 0, &[]);
        assert!(RecordScopes::parse(&bytes).is_err());
        let scopes = RecordScopes::parse_raw_tags(&bytes).unwrap();
        assert_eq!(scopes.scopes.len(), 3);
        assert_eq!(scopes.record_scope(32), Some(0));
        assert_eq!(scopes.record_scope(48), Some(1));
        assert_eq!(scopes.record_scope(64), Some(1));
        assert_eq!(scopes.record_scope(96), Some(2));
        assert_ne!(scopes.scopes[1].offset, scopes.scopes[2].offset);
        bytes.truncate(bytes.len() - 16);
        assert!(RecordScopes::parse_raw_tags(&bytes).is_err());
    }

    #[test]
    fn selected_program_ignores_unselected_ambiguity_but_never_rebinds_required_names() {
        let mut bytes = vec![0; 32];
        record(&mut bytes, *b"dup0", 25, &curve(1.));
        record(&mut bytes, *b"dup0", 25, &curve(2.));
        record(&mut bytes, *b"watr", 1, &[]);
        // Even unrelated names in the selected group are not guessed or
        // resolved by selecting the first occurrence.
        record(&mut bytes, *b"dup0", 25, &curve(3.));
        record(&mut bytes, *b"dup0", 25, &curve(4.));
        let offset = bytes.len();
        let mut p = vec![0; 128];
        for i in 0..4 {
            let start = p.len() + 16;
            p[0x70 + i * 4..0x74 + i * 4].copy_from_slice(&(start as u32).to_le_bytes());
            if i == 1 {
                p.extend_from_slice(&0x042du32.to_le_bytes());
                p.extend_from_slice(&0u32.to_le_bytes());
                p.extend_from_slice(b"wave");
                p.extend_from_slice(&1u32.to_le_bytes());
            }
            p.extend_from_slice(&0x0100u32.to_le_bytes());
        }
        record(&mut bytes, *b"pond", 5, &p);
        let at = bytes.len();
        record(&mut bytes, *b"wave", 25, &curve(0.2));
        let end = bytes.len();
        record(&mut bytes, *b"end\0", 0, &[]);
        record(&mut bytes, *b"end\0", 0, &[]);
        assert!(Archive::parse(&bytes).is_err());
        let selected = Archive::parse_program(&bytes, offset).unwrap();
        let scope = selected.programs[0].scope;
        assert_eq!(
            selected
                .curve_in_scope(scope, *b"wave")
                .unwrap()
                .data
                .points[0]
                .value,
            0.2
        );
        assert!(selected.curve_in_scope(0, *b"wave").is_none());
        assert!(selected.curve_in_scope(scope, *b"dup0").is_none());
        assert!(Archive::parse_program(&bytes, offset + 1).is_err());
        let mut duplicate = bytes.clone();
        duplicate.splice(end..end, bytes[at..end].iter().copied());
        assert!(Archive::parse_program(&duplicate, offset).is_err());
        let mut missing = bytes.clone();
        missing[at..at + 4].copy_from_slice(b"othr");
        let selected = Archive::parse_program(&missing, offset).unwrap();
        assert!(selected.curve_in_scope(scope, *b"wave").is_none());
    }

    #[test]
    fn forward_reference_resolves_after_whole_group_is_read() {
        let mut bytes = vec![0; 32];
        record(&mut bytes, *b"watr", 1, &[]);
        let mut program = vec![0; 128];
        for i in 0..4 {
            let offset = program.len() + 16;
            program[0x70 + i * 4..0x74 + i * 4].copy_from_slice(&(offset as u32).to_le_bytes());
            if i == 1 {
                program.extend_from_slice(&0x042du32.to_le_bytes());
                program.extend_from_slice(&0u32.to_le_bytes());
                program.extend_from_slice(b"wave");
                program.extend_from_slice(&1u32.to_le_bytes());
            }
            program.extend_from_slice(&0x0100u32.to_le_bytes());
        }
        record(&mut bytes, *b"pond", 5, &program);
        record(&mut bytes, *b"wave", 25, &curve(0.2));
        record(&mut bytes, *b"end\0", 0, &[]);
        record(&mut bytes, *b"end\0", 0, &[]);
        let archive = Archive::parse(&bytes).unwrap();
        let program = &archive.programs[0];
        let reference = program.data.sections[1].commands[0]
            .curve_reference()
            .unwrap();
        let curve = archive
            .curve_in_scope(program.scope, reference.name)
            .unwrap();
        assert!(curve.offset > program.offset);
        assert_eq!(curve.data.points[0].value, 0.2);
    }

    #[test]
    fn repeated_group_names_keep_distinct_curve_identity_without_global_fallback() {
        let mut bytes = vec![0; 32];
        bytes[..4].copy_from_slice(b"f_ts");
        for value in [1., 2.] {
            record(&mut bytes, *b"watr", 1, &[]);
            record(&mut bytes, *b"same", 25, &curve(value));
            record(&mut bytes, *b"end\0", 0, &[]);
        }
        record(&mut bytes, *b"end\0", 0, &[]);
        let archive = Archive::parse(&bytes).unwrap();
        assert_eq!(archive.scopes.len(), 3);
        assert_eq!(archive.record_scope(archive.scopes[1].offset), Some(0));
        assert_eq!(archive.record_scope(archive.curves()[0].offset), Some(1));
        assert_eq!(archive.record_scope(archive.curves()[1].offset), Some(2));
        assert_eq!(archive.record_scope(archive.curves()[0].offset + 1), None);
        let records = rom::walk_chunks(&bytes).unwrap();
        let closes = records
            .iter()
            .filter(|r| r.declared & 0x7f == 0)
            .collect::<Vec<_>>();
        assert_eq!(archive.record_scope(closes[0].offset), Some(1));
        assert_eq!(archive.record_scope(closes[1].offset), Some(2));
        assert_eq!(archive.record_scope(closes[2].offset), Some(0));
        assert_eq!(archive.scopes[1].tag, archive.scopes[2].tag);
        assert_ne!(archive.scopes[1].offset, archive.scopes[2].offset);
        assert_eq!(
            archive.curve_in_scope(1, *b"same").unwrap().data.points[0].value,
            1.
        );
        assert_eq!(
            archive.curve_in_scope(2, *b"same").unwrap().data.points[0].value,
            2.
        );
        assert!(archive.curve_in_scope(0, *b"same").is_none());
    }

    #[test]
    fn rejects_duplicate_local_curves_unbalanced_groups_and_records_after_root_close() {
        let mut bytes = vec![0; 32];
        record(&mut bytes, *b"watr", 1, &[]);
        record(&mut bytes, *b"same", 25, &curve(1.));
        assert!(Archive::parse(&bytes).is_err());
        record(&mut bytes, *b"same", 25, &curve(2.));
        record(&mut bytes, *b"end\0", 0, &[]);
        record(&mut bytes, *b"end\0", 0, &[]);
        assert!(Archive::parse(&bytes).is_err());
        let mut bytes = vec![0; 32];
        record(&mut bytes, *b"end\0", 0, &[]);
        record(&mut bytes, *b"end\0", 0, &[]);
        assert!(Archive::parse(&bytes).is_err());
    }

    #[test]
    fn owned_curves_and_unflagged_references_resolve_locally() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        for (source, curves, points, bindings, nulls) in [
            (75, 98, 455, 72, 0),
            (125, 89, 538, 173, 1),
            (126, 71, 450, 41, 0),
            (118, 0, 0, 0, 0),
        ] {
            let bytes =
                std::fs::read(std::path::Path::new(&root).join(format!("ROM/0/{source}.DAT")))
                    .unwrap();
            let archive = Archive::parse(&bytes).unwrap();
            assert_eq!(archive.curves.len(), curves);
            assert_eq!(
                archive
                    .curves
                    .iter()
                    .map(|c| c.data.points.len())
                    .sum::<usize>(),
                points
            );
            let (mut found, mut absent) = (0, 0);
            for p in &archive.programs {
                for c in p.data.sections.iter().flat_map(|s| &s.commands) {
                    if let Some(reference) = c.curve_reference() {
                        if reference.name == [0; 4] {
                            absent += 1;
                        } else {
                            assert!(archive.curve_in_scope(p.scope, reference.name).is_some());
                            found += 1;
                        }
                    }
                }
            }
            assert_eq!((found, absent), (bindings, nulls));
        }
    }
}
