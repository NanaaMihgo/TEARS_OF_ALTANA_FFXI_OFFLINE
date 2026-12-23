//! Type-31 effect triangle streams, observed on owned spell candidates.
//! See the 2026-10-10 type31 entries in research/layout and provenance docs.
//! Source normals are retained as bits, including nonfinite values. This is
//! structural decoding, not source material, attachment or lifecycle execution.
use crate::{io, rom, FormatError, FormatResult};

const HEADER_BYTES: usize = 14;
const VERTEX_BYTES: usize = 36;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Type31Vertex {
    pub position: [f32; 3],
    /// Three source normal float words. Some owned records contain NaNs;
    /// retain their bits without passing them to a renderer as usable normals.
    pub normal_bits: [u32; 3],
    pub color: u32,
    pub uv: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Type31Group {
    /// Index in image_names, or the observed optional untextured group.
    pub image: Option<usize>,
    pub vertices: Vec<Type31Vertex>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Type31Geometry {
    /// Layout word6 and packed image/extra-group/total-triangle envelope.
    pub header_words: [u32; 2],
    /// Three source count words. Unused words can be nonzero and remain opaque.
    pub triangle_counts: [u16; 3],
    pub image_names: Vec<[u8; 16]>,
    pub groups: Vec<Type31Group>,
    pub padding_bytes: usize,
}
impl Type31Geometry {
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
fn span(bytes: &[u8], start: usize, count: usize) -> FormatResult<&[u8]> {
    let end = start
        .checked_add(count)
        .ok_or(invalid("type31 span overflow"))?;
    bytes.get(start..end).ok_or(FormatError::Truncated {
        offset: start as u64,
        wanted: count,
        had: bytes.len().saturating_sub(start),
    })
}
pub fn parse_type31_geometry(payload: &[u8]) -> FormatResult<Type31Geometry> {
    let header = span(payload, 0, HEADER_BYTES)?;
    let images = header[4] as usize;
    let extra = header[5] as usize;
    let groups = images + extra;
    let total = io::u16_at(header, 6)? as usize;
    let triangle_counts = [
        io::u16_at(header, 8)?,
        io::u16_at(header, 10)?,
        io::u16_at(header, 12)?,
    ];
    // Kind 5 has kind 6's layout; one owned kind-5 record counts no group
    // at all and holds a single untextured one.
    let kind = io::u32_at(header, 0)?;
    let (groups, triangle_counts) = if kind == 5 && groups == 0 {
        (1, [io::u16_at(header, 6)?, 0, 0])
    } else {
        (groups, triangle_counts)
    };
    if !matches!(kind, 5 | 6)
        || images > 3
        || extra > 1
        || !(1..=3).contains(&groups)
        || total == 0
        || triangle_counts[..groups].contains(&0)
        || triangle_counts[..groups]
            .iter()
            .map(|v| usize::from(*v))
            .sum::<usize>()
            != total
    {
        return Err(invalid("unsupported type31 layout/group/count envelope"));
    }
    let expected = HEADER_BYTES + images * 16 + total * 3 * VERTEX_BYTES;
    if payload.len() != expected.next_multiple_of(rom::REGION_ALIGN) {
        return Err(invalid("type31 payload count/alignment mismatch"));
    }
    let image_names = span(payload, HEADER_BYTES, images * 16)?
        .as_chunks::<16>()
        .0
        .to_vec();
    let mut at = HEADER_BYTES + images * 16;
    let mut parsed = Vec::with_capacity(groups);
    for (i, &count) in triangle_counts[..groups].iter().enumerate() {
        let stream = span(payload, at, usize::from(count) * 3 * VERTEX_BYTES)?;
        let mut vertices = Vec::with_capacity(usize::from(count) * 3);
        for raw in stream.as_chunks::<VERTEX_BYTES>().0 {
            let position = [
                io::f32_at(raw, 0)?,
                io::f32_at(raw, 4)?,
                io::f32_at(raw, 8)?,
            ];
            let uv = [io::f32_at(raw, 28)?, io::f32_at(raw, 32)?];
            if position.iter().chain(&uv).any(|v| !v.is_finite()) {
                return Err(invalid("nonfinite type31 position/UV"));
            }
            vertices.push(Type31Vertex {
                position,
                normal_bits: [
                    io::u32_at(raw, 12)?,
                    io::u32_at(raw, 16)?,
                    io::u32_at(raw, 20)?,
                ],
                color: io::u32_at(raw, 24)?,
                uv,
            });
        }
        at += stream.len();
        parsed.push(Type31Group {
            image: (i < images).then_some(i),
            vertices,
        });
    }
    // The bytes after the last vertex pad the chunk; a few owned records
    // leave other values there and nothing counts them.
    if at != expected {
        return Err(invalid("type31 payload count/alignment mismatch"));
    }
    Ok(Type31Geometry {
        header_words: [io::u32_at(header, 0)?, io::u32_at(header, 4)?],
        triangle_counts,
        image_names,
        groups: parsed,
        padding_bytes: payload.len() - at,
    })
}
pub fn collect_type31_geometry(
    bytes: &[u8],
    records: &[rom::ChunkHead],
) -> FormatResult<Vec<(usize, [u8; 4], Type31Geometry)>> {
    records
        .iter()
        .filter(|r| r.declared & 0x7f == 31)
        .map(|r| {
            let at = r
                .offset
                .checked_add(rom::RECORD_HEADER_SIZE)
                .ok_or(invalid("type31 record offset overflow"))?;
            let count = r
                .region()
                .checked_sub(rom::RECORD_HEADER_SIZE)
                .ok_or(invalid("type31 record shorter than header"))?;
            Ok((
                r.offset,
                r.tag,
                parse_type31_geometry(span(bytes, at, count)?)?,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(images: u8, extra: u8) -> Vec<u8> {
        let groups = usize::from(images + extra);
        let mut bytes = 6u32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[images, extra]);
        bytes.extend_from_slice(&((1..=groups).sum::<usize>() as u16).to_le_bytes());
        for i in 0..3 {
            bytes
                .extend_from_slice(&(if i < groups { (i + 1) as u16 } else { 0x65 }).to_le_bytes());
        }
        for _ in 0..images {
            bytes.extend_from_slice(b"own image       ");
        }
        for i in 0..groups {
            for vertex in 0..(i + 1) * 3 {
                for p in [vertex as f32, -2., -0.] {
                    bytes.extend_from_slice(&p.to_le_bytes());
                }
                for n in [0xffc00000u32, 0x3f666666, 0] {
                    bytes.extend_from_slice(&n.to_le_bytes());
                }
                bytes.extend_from_slice(&0x80402080u32.to_le_bytes());
                for uv in [-0.5f32, 256.] {
                    bytes.extend_from_slice(&uv.to_le_bytes());
                }
            }
        }
        bytes.resize(bytes.len().next_multiple_of(16), 0);
        bytes
    }
    fn retained(g: &Type31Geometry) -> Vec<u8> {
        let mut b = Vec::new();
        for w in g.header_words {
            b.extend_from_slice(&w.to_le_bytes());
        }
        for n in g.triangle_counts {
            b.extend_from_slice(&n.to_le_bytes());
        }
        for name in &g.image_names {
            b.extend_from_slice(name);
        }
        for v in g.groups.iter().flat_map(|g| &g.vertices) {
            for x in v.position {
                b.extend_from_slice(&x.to_le_bytes());
            }
            for x in v.normal_bits {
                b.extend_from_slice(&x.to_le_bytes());
            }
            b.extend_from_slice(&v.color.to_le_bytes());
            for x in v.uv {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        b.resize(b.len() + g.padding_bytes, 0);
        b
    }
    #[test]
    fn all_group_layouts_preserve_unaligned_vertices_unused_counts_and_nonfinite_normal_bits() {
        for (images, extra) in [(1, 0), (2, 0), (3, 0), (0, 1), (1, 1), (2, 1)] {
            let bytes = fixture(images, extra);
            let g = parse_type31_geometry(&bytes).unwrap();
            assert_eq!(g.image_names.len(), usize::from(images));
            assert_eq!(g.groups.len(), usize::from(images + extra));
            assert_eq!(retained(&g), bytes);
            assert_eq!(
                g.groups.last().unwrap().image,
                if extra == 1 {
                    None
                } else {
                    Some(usize::from(images) - 1)
                }
            );
            assert_eq!(
                g.groups[0].vertices[0].normal_bits,
                [0xffc00000, 0x3f666666, 0]
            );
            assert_eq!(g.groups[0].vertices[0].uv, [-0.5, 256.]);
        }
    }
    #[test]
    fn rejects_all_truncations_unknown_envelopes_and_nonfinite_position_uv() {
        let bytes = fixture(2, 1);
        for length in 0..bytes.len() {
            assert!(parse_type31_geometry(&bytes[..length]).is_err());
        }
        for (at, value) in [
            (0, 4u16),
            (4, 0x0202),
            (4, 3),
            (6, 0),
            (6, 0xffff),
            (8, 0),
            (10, 0xffff),
        ] {
            let mut bad = bytes.clone();
            bad[at..at + 2].copy_from_slice(&value.to_le_bytes());
            assert!(parse_type31_geometry(&bad).is_err());
        }
        let mut bad = bytes.clone();
        // Kind 5 reads as kind 6, and what pads the chunk is not looked at.
        bad[0] = 5;
        *bad.last_mut().unwrap() = 1;
        assert_eq!(
            parse_type31_geometry(&bad).unwrap().groups,
            parse_type31_geometry(&bytes).unwrap().groups
        );
        for at in [46, 46 + 28] {
            let mut bad = bytes.clone();
            bad[at..at + 4].copy_from_slice(&f32::NAN.to_le_bytes());
            assert!(parse_type31_geometry(&bad).is_err());
        }
        for record in [
            rom::ChunkHead {
                offset: usize::MAX,
                tag: *b"own ",
                declared: 31,
            },
            rom::ChunkHead {
                offset: 0,
                tag: *b"own ",
                declared: 31,
            },
            rom::ChunkHead {
                offset: bytes.len(),
                tag: *b"own ",
                declared: 0x101f,
            },
        ] {
            assert!(collect_type31_geometry(&bytes, &[record]).is_err());
        }
    }
    #[test]
    fn owned_candidate_population_retains_every_record_when_available() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = crate::ftable::FileTables::open(&root).unwrap();
        let paths = (2800..3568)
            .filter_map(|slot| tables.resolve(slot))
            .map(|file| file.relative_path())
            .collect::<std::collections::BTreeSet<_>>();
        let (mut records_total, mut groups, mut vertices, mut nonfinite) = (0, 0, 0, 0);
        for relative in paths {
            let bytes = std::fs::read(root.join(&relative)).unwrap();
            let records = rom::walk_chunks_raw_tags(&bytes).unwrap();
            let geometry = collect_type31_geometry(&bytes, &records).unwrap();
            for (offset, _, g) in geometry {
                let record = records.iter().find(|r| r.offset == offset).unwrap();
                assert_eq!(
                    retained(&g),
                    bytes[record.payload_at()..record.offset + record.region()]
                );
                records_total += 1;
                groups += g.groups.len();
                vertices += g.vertex_count();
                nonfinite += g
                    .groups
                    .iter()
                    .flat_map(|g| &g.vertices)
                    .filter(|v| {
                        v.normal_bits
                            .iter()
                            .any(|b| !f32::from_bits(*b).is_finite())
                    })
                    .count();
            }
        }
        assert_eq!(
            (records_total, groups, vertices, nonfinite),
            (4742, 4801, 374235, 546)
        );
    }
}
