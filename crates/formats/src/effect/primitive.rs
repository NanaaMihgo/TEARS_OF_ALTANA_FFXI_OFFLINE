//! Type-33 effect geometry, calibrated from 45 owned records in DAT75/125/126.
//! See the 2026-10-10 type-33 entry in docs/research/provenance.md. No external
//! parser or executable was consulted. This reads geometry, not billboard,
//! texture/material, group-transform or activation semantics.
use crate::{
    error::{FormatError, FormatResult},
    io, rom,
};

const HEADER_BYTES: usize = 24;
const VERTEX_BYTES: usize = 24;
const MAX_GROUPS: usize = 255;
const MAX_QUADS: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrimitiveVertex {
    pub position: [f32; 3],
    pub color: u32,
    /// Raw source UV coordinates. Some exceed one; no normalization is inferred.
    pub uv: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimitiveGroup {
    /// Low word is the supported value 1; high word is the number of six-vertex
    /// primitives in this group. Blend/primitive flags remain unassigned.
    pub header: u32,
    /// Four words present in the extended layout, preserved without assigning
    /// a translation, time, pivot or any other runtime property.
    pub extra_words: Option<[u32; 4]>,
    /// Complete non-indexed triangle stream, six vertices per source primitive.
    pub vertices: Vec<PrimitiveVertex>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Type33Geometry {
    /// Original header words retain every observed flag/count byte.
    pub header_words: [u32; 2],
    /// One fixed-width image reference; not a model-name lookup policy.
    pub image_name: [u8; 16],
    pub groups: Vec<PrimitiveGroup>,
    pub padding_bytes: usize,
}

impl Type33Geometry {
    pub fn vertex_count(&self) -> usize {
        self.groups.iter().map(|g| g.vertices.len()).sum()
    }
    pub fn triangle_count(&self) -> usize {
        self.vertex_count() / 3
    }
}

fn invalid(message: &'static str) -> FormatError {
    FormatError::InvalidEffect(message)
}

fn span(bytes: &[u8], at: usize, count: usize) -> FormatResult<&[u8]> {
    let end = at
        .checked_add(count)
        .ok_or(invalid("type33 span overflow"))?;
    bytes.get(at..end).ok_or(FormatError::Truncated {
        offset: at as u64,
        wanted: count,
        had: bytes.len().saturating_sub(at),
    })
}

/// Parse only an already bounded type-33 record payload. Observed compact and
/// extended layouts have four-/twenty-byte group prefixes followed by six
/// 24-byte vertices per primitive. Group counts and primitive counts differ.
pub fn parse_type33_geometry(payload: &[u8]) -> FormatResult<Type33Geometry> {
    let header = span(payload, 0, HEADER_BYTES)?;
    let layout = io::u16_at(header, 0)?;
    let group_count = io::u16_at(header, 2)? as usize;
    let quad_count = header[6] as usize;
    if !matches!(layout, 0 | 1)
        || header[4] != (1 - layout) as u8
        || header[5] as usize != group_count
        || header[7] > 1
        || group_count == 0
        || group_count > MAX_GROUPS
        || quad_count == 0
        || quad_count > MAX_QUADS
    {
        return Err(invalid("unsupported type33 header/count envelope"));
    }
    let prefix_bytes = if layout == 1 { 4 } else { 20 };
    let expected = HEADER_BYTES + prefix_bytes * group_count + quad_count * 6 * VERTEX_BYTES;
    if payload.len() != expected.next_multiple_of(16) {
        return Err(invalid(
            "type33 payload does not match declared counts/alignment",
        ));
    }
    let mut at = HEADER_BYTES;
    let mut groups = Vec::with_capacity(group_count);
    let mut remaining_quads = quad_count;
    for _ in 0..group_count {
        let prefix = span(payload, at, prefix_bytes)?;
        let group_header = io::u32_at(prefix, 0)?;
        let quads = (group_header >> 16) as usize;
        if group_header & 0xffff != 1 || quads == 0 || quads > remaining_quads {
            return Err(invalid(
                "unsupported type33 group or excessive primitive count",
            ));
        }
        let extra_words = if layout == 0 {
            Some([
                io::u32_at(prefix, 4)?,
                io::u32_at(prefix, 8)?,
                io::u32_at(prefix, 12)?,
                io::u32_at(prefix, 16)?,
            ])
        } else {
            None
        };
        at += prefix_bytes;
        let vertex_count = quads * 6;
        let stream = span(payload, at, vertex_count * VERTEX_BYTES)?;
        let mut vertices = Vec::with_capacity(vertex_count);
        for vertex in stream.as_chunks::<VERTEX_BYTES>().0 {
            let position = [
                io::f32_at(vertex, 0)?,
                io::f32_at(vertex, 4)?,
                io::f32_at(vertex, 8)?,
            ];
            let uv = [io::f32_at(vertex, 16)?, io::f32_at(vertex, 20)?];
            if position.iter().chain(&uv).any(|v| !v.is_finite()) {
                return Err(invalid("nonfinite type33 vertex"));
            }
            vertices.push(PrimitiveVertex {
                position,
                color: io::u32_at(vertex, 12)?,
                uv,
            });
        }
        at += stream.len();
        remaining_quads -= quads;
        groups.push(PrimitiveGroup {
            header: group_header,
            extra_words,
            vertices,
        });
    }
    if remaining_quads != 0 || at != expected || payload[at..].iter().any(|b| *b != 0) {
        return Err(invalid("type33 group totals or trailing padding disagree"));
    }
    Ok(Type33Geometry {
        header_words: [io::u32_at(header, 0)?, io::u32_at(header, 4)?],
        image_name: header[8..24].try_into().unwrap(),
        groups,
        padding_bytes: payload.len() - at,
    })
}

pub fn collect_type33_geometry(
    bytes: &[u8],
    records: &[rom::ChunkHead],
) -> FormatResult<Vec<(usize, [u8; 4], Type33Geometry)>> {
    records
        .iter()
        .filter(|r| r.declared & 0x7f == 33)
        .map(|r| {
            let payload_at = r
                .offset
                .checked_add(rom::RECORD_HEADER_SIZE)
                .ok_or(invalid("type33 record offset overflow"))?;
            let size = r
                .region()
                .checked_sub(rom::RECORD_HEADER_SIZE)
                .ok_or(invalid("type33 record shorter than header"))?;
            Ok((
                r.offset,
                r.tag,
                parse_type33_geometry(span(bytes, payload_at, size)?)?,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(extended: bool, counts: &[u16]) -> Vec<u8> {
        let mut bytes = vec![0; HEADER_BYTES];
        bytes[..2].copy_from_slice(&u16::from(!extended).to_le_bytes());
        bytes[2..4].copy_from_slice(&(counts.len() as u16).to_le_bytes());
        bytes[4] = u8::from(extended);
        bytes[5] = counts.len() as u8;
        bytes[6] = counts.iter().sum::<u16>() as u8;
        bytes[7] = 1;
        bytes[8..24].copy_from_slice(b"own image       ");
        for &count in counts {
            bytes.extend_from_slice(&((u32::from(count) << 16) | 1).to_le_bytes());
            if extended {
                for word in [0x12345678u32, 0, 0x7fc00000, 0xffffffff] {
                    bytes.extend_from_slice(&word.to_le_bytes());
                }
            }
            for i in 0..count * 6 {
                for position in [-4f32, f32::from(i), 2.] {
                    bytes.extend_from_slice(&position.to_le_bytes());
                }
                bytes.extend_from_slice(&0x48808080u32.to_le_bytes());
                bytes.extend_from_slice(&255f32.to_le_bytes());
                bytes.extend_from_slice(&(-0.5f32).to_le_bytes());
            }
        }
        bytes.resize(bytes.len().next_multiple_of(16), 0);
        bytes
    }

    #[test]
    fn both_layouts_preserve_multiple_primitives_and_opaque_words_without_uv_normalization() {
        for extended in [false, true] {
            let bytes = fixture(extended, &[1, 2, 1]);
            let geometry = parse_type33_geometry(&bytes).unwrap();
            assert_eq!(geometry.groups.len(), 3);
            assert_eq!(geometry.vertex_count(), 24);
            assert_eq!(geometry.triangle_count(), 8);
            assert_eq!(geometry.image_name, *b"own image       ");
            assert_eq!(geometry.groups[1].vertices[7].position, [-4., 7., 2.]);
            assert_eq!(geometry.groups[1].vertices[7].color, 0x48808080);
            assert_eq!(geometry.groups[1].vertices[7].uv, [255., -0.5]);
            assert_eq!(
                geometry.groups[0].extra_words,
                extended.then_some([0x12345678, 0, 0x7fc00000, 0xffffffff])
            );
        }
    }

    #[test]
    fn rejects_every_truncation_mismatched_counts_unknown_layouts_padding_and_nonfinite_vertices() {
        for extended in [false, true] {
            let bytes = fixture(extended, &[1, 2]);
            for end in 0..bytes.len() {
                assert!(
                    parse_type33_geometry(&bytes[..end]).is_err(),
                    "truncation {end}"
                );
            }
            for (at, value) in [
                (0, 2u8),
                (2, 0),
                (4, 2),
                (5, 0),
                (6, 0),
                (6, 4),
                (7, 2),
                (24, 2),
                (26, 0),
                (26, 4),
            ] {
                let mut changed = bytes.clone();
                changed[at] = value;
                assert!(
                    parse_type33_geometry(&changed).is_err(),
                    "mutation {at}={value}"
                );
            }
            let vertex_at = HEADER_BYTES + if extended { 20 } else { 4 };
            for field in [0, 4, 8, 16, 20] {
                for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                    let mut changed = bytes.clone();
                    changed[vertex_at + field..vertex_at + field + 4]
                        .copy_from_slice(&value.to_le_bytes());
                    assert!(parse_type33_geometry(&changed).is_err());
                }
            }
            let mut changed = bytes.clone();
            changed.extend_from_slice(&[0; 16]);
            assert!(parse_type33_geometry(&changed).is_err());
            if parse_type33_geometry(&bytes).unwrap().padding_bytes > 0 {
                let mut changed = bytes.clone();
                *changed.last_mut().unwrap() = 1;
                assert!(parse_type33_geometry(&changed).is_err());
            }
        }
    }

    #[test]
    fn collection_rejects_unbounded_record_spans_and_ignores_other_families() {
        let payload = fixture(false, &[1]);
        let mut bytes = vec![0; 16];
        bytes.extend_from_slice(&payload);
        let record = rom::ChunkHead {
            offset: 0,
            tag: *b"own ",
            declared: ((bytes.len() as u32) << 3) | 33,
        };
        assert_eq!(
            collect_type33_geometry(&bytes, std::slice::from_ref(&record))
                .unwrap()
                .len(),
            1
        );
        for changed in [
            rom::ChunkHead {
                offset: usize::MAX,
                ..record.clone()
            },
            rom::ChunkHead {
                offset: bytes.len(),
                ..record.clone()
            },
            rom::ChunkHead {
                declared: 33,
                ..record.clone()
            },
            rom::ChunkHead {
                declared: record.declared + 128,
                ..record.clone()
            },
        ] {
            assert!(collect_type33_geometry(&bytes, &[changed]).is_err());
        }
        assert!(collect_type33_geometry(
            &[],
            &[rom::ChunkHead {
                offset: usize::MAX,
                declared: 5,
                ..record
            }]
        )
        .unwrap()
        .is_empty());
    }

    #[test]
    fn owned_type33_geometry_preserves_every_group_and_vertex_in_calibrated_containers() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        for (ordinal, records, groups, vertices) in [
            (75, 18, 171, 1062),
            (125, 14, 111, 690),
            (126, 13, 139, 864),
            (118, 0, 0, 0),
        ] {
            let bytes =
                std::fs::read(std::path::Path::new(&root).join(format!("ROM/0/{ordinal}.DAT")))
                    .unwrap();
            let geometry =
                collect_type33_geometry(&bytes, &rom::walk_chunks(&bytes).unwrap()).unwrap();
            assert_eq!(geometry.len(), records);
            assert_eq!(
                geometry
                    .iter()
                    .map(|(_, _, g)| g.groups.len())
                    .sum::<usize>(),
                groups
            );
            assert_eq!(
                geometry
                    .iter()
                    .map(|(_, _, g)| g.vertex_count())
                    .sum::<usize>(),
                vertices
            );
            assert!(
                geometry
                    .iter()
                    .flat_map(|(_, _, g)| &g.groups)
                    .any(|g| g.vertices.len() == 12)
                    || records == 0
            );
        }
    }
}
