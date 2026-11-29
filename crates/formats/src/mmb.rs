//! MMB model geometry blocks embedded in modern Steam-client DAT records.
//!
//! Format facts were cross-checked against the user's install and a public
//! reverse-engineering format reference (see `docs/research/provenance.md`).
//! No reference implementation code is used here.

use crate::error::{FormatError, FormatResult};
use crate::io;
use crate::rom::{self, ChunkHead};

const MMB_PREFIX_SIZE: usize = 0x10;
const COLLECTION_HEADER_SIZE: usize = 0x30;
const BLOCK_HEADER_SIZE: usize = 0x20;
const MODEL_HEADER_SIZE: usize = 0x14;
const VERTEX_SIZE_V1: usize = 0x24;
const VERTEX_SIZE_V2: usize = 0x30;
const MAX_PIECES: usize = 64;
const MAX_MODELS_PER_PIECE: usize = 50;

/// Vertex fields shared by the decoded MMB versions.
#[derive(Debug, Clone, PartialEq)]
pub struct MmbVertex {
    pub position: [f32; 3],
    /// Version 1 stores this as `hx,hy,hz`; version 2 calls it a normal.
    pub normal: [f32; 3],
    /// Per-vertex displacement, present only in MMB format version 2.
    pub displacement: Option<[f32; 3]>,
    /// Raw 32-bit packed color.
    pub color: u32,
    pub uv: [f32; 2],
}

/// Primitive encoding used by an MMB model's index stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MmbPrimitive {
    TriangleStrip,
    TriangleList,
}

/// One drawable model inside an MMB piece.
#[derive(Debug, Clone, PartialEq)]
pub struct MmbModel {
    /// Fixed-width texture reference from the model header.
    pub texture_name: [u8; 16],
    pub blend: u16,
    pub vertices: Vec<MmbVertex>,
    /// The low 16 bits are the number of indices; the upper bits are retained.
    pub raw_index_count: u32,
    pub indices: Vec<u16>,
    pub primitive: MmbPrimitive,
}

impl MmbModel {
    /// Convert the index stream to triangles, omitting degenerate strip
    /// triangles. Triangle-strip winding alternates by source index.
    pub fn triangles(&self) -> Vec<[u16; 3]> {
        match self.primitive {
            MmbPrimitive::TriangleList => self
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|v| {
                    let tri = [v[0], v[1], v[2]];
                    (tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2]).then_some(tri)
                })
                .collect(),
            MmbPrimitive::TriangleStrip => {
                let mut triangles = Vec::new();
                for i in 0..self.indices.len().saturating_sub(2) {
                    let (a, b, c) = (self.indices[i], self.indices[i + 1], self.indices[i + 2]);
                    if a == b || b == c || a == c {
                        continue;
                    }
                    triangles.push(if i & 1 == 0 { [a, b, c] } else { [b, a, c] });
                }
                triangles
            }
        }
    }
}

/// One block/piece in an MMB collection.
#[derive(Debug, Clone, PartialEq)]
pub struct MmbPiece {
    /// Block-relative bounds: min/max for x, y, and z.
    pub bounds: [f32; 6],
    /// Stored face count. Some observed records set this to zero despite
    /// carrying a valid index stream, so it is retained without enforcing it.
    pub declared_faces: u32,
    pub models: Vec<MmbModel>,
}

/// Decoded MMB geometry collection.
#[derive(Debug, Clone, PartialEq)]
pub struct MmbGeometry {
    /// Byte at prefix offset +3; observed values include 1 and 4.
    pub subtype: u8,
    /// Vertex layout selector at prefix offset +4: 1 (36-byte vertices) or
    /// 2 (48-byte vertices).
    pub vertex_format: u8,
    /// 8-byte texture/reference label at prefix +8.
    pub texture_reference: [u8; 8],
    /// 16-byte model/part label in the collection header.
    pub model_name: [u8; 16],
    pub declared_pieces: u32,
    pub bounds: [f32; 6],
    /// Number of bytes in the MMB payload consumed by the decoded pieces.
    pub consumed: usize,
    pub pieces: Vec<MmbPiece>,
}

fn truncated(offset: usize, wanted: usize, had: usize) -> FormatError {
    FormatError::Truncated {
        offset: offset as u64,
        wanted,
        had,
    }
}

fn checked_slice(bytes: &[u8], at: usize, len: usize) -> FormatResult<&[u8]> {
    let end = at.checked_add(len).ok_or(FormatError::BadChunkRegion {
        offset: at,
        declared: len.min(u32::MAX as usize) as u32,
    })?;
    bytes
        .get(at..end)
        .ok_or_else(|| truncated(at, len, bytes.len().saturating_sub(at)))
}

fn f32x6(bytes: &[u8], at: usize) -> FormatResult<[f32; 6]> {
    Ok([
        io::f32_at(bytes, at)?,
        io::f32_at(bytes, at + 4)?,
        io::f32_at(bytes, at + 8)?,
        io::f32_at(bytes, at + 12)?,
        io::f32_at(bytes, at + 16)?,
        io::f32_at(bytes, at + 20)?,
    ])
}

fn vertex(bytes: &[u8], at: usize, format: u8) -> FormatResult<MmbVertex> {
    let (displacement, normal_at, color_at, uv_at) = match format {
        0 | 1 => (None, at + 12, at + 24, at + 28),
        2 => (
            Some([
                io::f32_at(bytes, at + 12)?,
                io::f32_at(bytes, at + 16)?,
                io::f32_at(bytes, at + 20)?,
            ]),
            at + 24,
            at + 36,
            at + 40,
        ),
        other => return Err(FormatError::UnsupportedVersion(other as u32)),
    };
    Ok(MmbVertex {
        position: [
            io::f32_at(bytes, at)?,
            io::f32_at(bytes, at + 4)?,
            io::f32_at(bytes, at + 8)?,
        ],
        normal: [
            io::f32_at(bytes, normal_at)?,
            io::f32_at(bytes, normal_at + 4)?,
            io::f32_at(bytes, normal_at + 8)?,
        ],
        displacement,
        color: io::u32_at(bytes, color_at)?,
        uv: [io::f32_at(bytes, uv_at)?, io::f32_at(bytes, uv_at + 4)?],
    })
}

/// Decode the 36-byte position/normal/color/UV vertex layout also used by
/// mesh sections embedded directly in zone files.
pub(crate) fn decode_vertex_v1(bytes: &[u8], at: usize) -> FormatResult<MmbVertex> {
    vertex(bytes, at, 1)
}

pub(crate) const MMB_VERTEX_SIZE_V1: usize = VERTEX_SIZE_V1;

/// Decode an MMB block from a bounded parent-record payload.
///
/// The supplied bytes start at `MMB`; the caller must bound them to the
/// enclosing top-level record. Each decoded block, model, vertex buffer, and
/// index buffer is checked against that bound before allocation or reading.
pub fn parse_mmb(bytes: &[u8]) -> FormatResult<MmbGeometry> {
    if bytes.len() < MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE {
        return Err(truncated(
            0,
            MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE,
            bytes.len(),
        ));
    }
    if &bytes[..3] != b"MMB" {
        return Err(FormatError::BadMagic {
            expected: "MMB model block".into(),
            found: format!("{:02X?}", &bytes[..3]),
        });
    }
    let subtype = bytes[3];
    let vertex_format = bytes[4];
    let vertex_size = match vertex_format {
        0 | 1 => VERTEX_SIZE_V1,
        2 => VERTEX_SIZE_V2,
        other => return Err(FormatError::UnsupportedVersion(other as u32)),
    };
    let texture_reference: [u8; 8] = bytes[8..16].try_into().unwrap();

    let collection_at = MMB_PREFIX_SIZE;
    let model_name: [u8; 16] = bytes[collection_at..collection_at + 16].try_into().unwrap();
    let declared_pieces = io::u32_at(bytes, collection_at + 16)?;
    let pieces_count = declared_pieces as usize;
    if pieces_count > MAX_PIECES {
        return Err(FormatError::BadChunkRegion {
            offset: collection_at + 16,
            declared: declared_pieces,
        });
    }
    let bounds = f32x6(bytes, collection_at + 20)?;
    let block_table_offset = io::u32_at(bytes, collection_at + 44)? as usize;

    // Empty collections appear as zero-piece MMB headers in the install.
    if pieces_count == 0 {
        return Ok(MmbGeometry {
            subtype,
            vertex_format,
            texture_reference,
            model_name,
            declared_pieces,
            bounds,
            consumed: MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE,
            pieces: Vec::new(),
        });
    }

    let mut block_offsets = Vec::with_capacity(pieces_count);
    if block_table_offset == 0 {
        let table = checked_slice(bytes, MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE, 8 * 4)?;
        for slot in 0..8 {
            let offset = io::u32_at(table, slot * 4)? as usize;
            if offset != 0 {
                block_offsets.push(offset);
            }
        }
    } else {
        if block_table_offset < MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE
            || block_table_offset >= bytes.len()
            || !block_table_offset.is_multiple_of(4)
        {
            return Err(FormatError::BadChunkRegion {
                offset: collection_at + 44,
                declared: block_table_offset.min(u32::MAX as usize) as u32,
            });
        }
        block_offsets.push(block_table_offset);
        let table_start = MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE;
        let table = checked_slice(bytes, table_start, block_table_offset - table_start)?;
        for slot in 0..table.len() / 4 {
            let offset = io::u32_at(table, slot * 4)? as usize;
            if offset != 0 {
                block_offsets.push(offset);
            }
        }
    }
    block_offsets.sort_unstable();
    block_offsets.dedup();
    if block_offsets.len() != pieces_count
        || block_offsets
            .iter()
            .any(|o| *o < MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE || *o >= bytes.len())
    {
        return Err(FormatError::BadChunkRegion {
            offset: collection_at + 44,
            declared: block_offsets.len().min(u32::MAX as usize) as u32,
        });
    }

    let mut pieces = Vec::with_capacity(pieces_count);
    let mut consumed = MMB_PREFIX_SIZE + COLLECTION_HEADER_SIZE;
    for (i, &block_at) in block_offsets.iter().enumerate() {
        let block_end = block_offsets.get(i + 1).copied().unwrap_or(bytes.len());
        let block_header = checked_slice(bytes, block_at, BLOCK_HEADER_SIZE)?;
        let model_count = io::u32_at(block_header, 0)? as usize;
        if model_count > MAX_MODELS_PER_PIECE {
            return Err(FormatError::BadChunkRegion {
                offset: block_at,
                declared: model_count as u32,
            });
        }
        let block_bounds = f32x6(block_header, 4)?;
        let declared_faces = io::u32_at(block_header, 28)?;
        let mut cursor = block_at + BLOCK_HEADER_SIZE;
        let mut models = Vec::with_capacity(model_count);

        for _ in 0..model_count {
            if cursor + MODEL_HEADER_SIZE > block_end {
                return Err(truncated(
                    cursor,
                    MODEL_HEADER_SIZE,
                    block_end.saturating_sub(cursor),
                ));
            }
            let texture_name: [u8; 16] = bytes[cursor..cursor + 16].try_into().unwrap();
            let vertex_count = io::u16_at(bytes, cursor + 16)? as usize;
            let blend = io::u16_at(bytes, cursor + 18)?;
            cursor += MODEL_HEADER_SIZE;

            let vertex_bytes =
                vertex_count
                    .checked_mul(vertex_size)
                    .ok_or(FormatError::BadChunkRegion {
                        offset: cursor,
                        declared: vertex_count.min(u32::MAX as usize) as u32,
                    })?;
            if cursor
                .checked_add(vertex_bytes)
                .is_none_or(|end| end > block_end)
            {
                return Err(truncated(
                    cursor,
                    vertex_bytes,
                    block_end.saturating_sub(cursor),
                ));
            }
            let mut vertices = Vec::with_capacity(vertex_count);
            for v in 0..vertex_count {
                vertices.push(vertex(bytes, cursor + v * vertex_size, vertex_format)?);
            }
            cursor += vertex_bytes;

            if cursor + 4 > block_end {
                return Err(truncated(cursor, 4, block_end.saturating_sub(cursor)));
            }
            let raw_index_count = io::u32_at(bytes, cursor)?;
            let index_count = (raw_index_count & 0xffff) as usize;
            cursor += 4;
            let index_bytes = index_count
                .checked_mul(2)
                .ok_or(FormatError::BadChunkRegion {
                    offset: cursor,
                    declared: index_count.min(u32::MAX as usize) as u32,
                })?;
            if cursor
                .checked_add(index_bytes)
                .is_none_or(|end| end > block_end)
            {
                return Err(truncated(
                    cursor,
                    index_bytes,
                    block_end.saturating_sub(cursor),
                ));
            }
            let mut indices = Vec::with_capacity(index_count);
            for index in 0..index_count {
                indices.push(io::u16_at(bytes, cursor + index * 2)?);
            }
            if indices.iter().any(|index| *index as usize >= vertex_count) {
                return Err(FormatError::BadChunkRegion {
                    offset: cursor,
                    declared: raw_index_count,
                });
            }
            cursor += index_bytes;
            if index_count & 1 != 0 {
                if cursor + 2 > block_end {
                    return Err(truncated(cursor, 2, block_end.saturating_sub(cursor)));
                }
                cursor += 2;
            }

            models.push(MmbModel {
                texture_name,
                blend,
                vertices,
                raw_index_count,
                indices,
                primitive: if subtype == 0 || vertex_format == 0 || vertex_format == 2 {
                    MmbPrimitive::TriangleList
                } else {
                    MmbPrimitive::TriangleStrip
                },
            });
        }
        consumed = consumed.max(cursor);
        pieces.push(MmbPiece {
            bounds: block_bounds,
            declared_faces,
            models,
        });
    }

    Ok(MmbGeometry {
        subtype,
        vertex_format,
        texture_reference,
        model_name,
        declared_pieces,
        bounds,
        consumed,
        pieces,
    })
}

/// A geometry record whose version-5 body needs a calibrated decoder. Its type code
/// and header are observed independently in the owned install. Do not infer
/// model absence from a missing literal MMB signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedMmbRecord {
    pub offset: usize,
    pub tag: [u8; 4],
    pub declared_bytes: usize,
    /// Uninterpreted header byte +4; observed 0, 1 and 2.
    pub layout_selector: u8,
    pub seed: u8,
}

/// Observed v5 envelopes: relational suffix, or the legacy Zilart ff/ff
/// sentinel. Both still require exact declared bounds and a full calibrated body
/// parse. The seed byte is retained; its dispatch meaning is not inferred.
pub(crate) fn encoded_envelope_valid(payload: &[u8]) -> bool {
    payload.len() >= 8
        && (payload[6..8] == [0xff, 0xff]
            || (payload[5] ^ payload[6] == 0xf0 && payload[6].wrapping_mul(0xe9) == payload[7]))
}

/// Inventory the observed version-5 geometry variant without decoding its body.
/// `mmb_encoded::Decoder` provides the separately calibrated body reader. Header relations are validation, not a decryption key.
pub fn encoded_records(bytes: &[u8], records: &[ChunkHead]) -> FormatResult<Vec<EncodedMmbRecord>> {
    let mut out = Vec::new();
    for record in records {
        if record.declared & 0x7f != 0x2e {
            continue;
        }
        let payload = checked_slice(
            bytes,
            record.payload_at(),
            record.region().saturating_sub(rom::RECORD_HEADER_SIZE),
        )?;
        if payload.starts_with(b"MMB") {
            continue;
        }
        if payload.len() < 8 || payload[3] != 5 {
            continue;
        }
        let declared =
            usize::from(payload[0]) | usize::from(payload[1]) << 8 | usize::from(payload[2]) << 16;
        if declared < 8
            || declared > payload.len()
            || payload.len() - declared >= 16
            || !encoded_envelope_valid(payload)
        {
            return Err(FormatError::BadChunkRegion {
                offset: record.offset,
                declared: declared as u32,
            });
        }
        out.push(EncodedMmbRecord {
            offset: record.offset,
            tag: record.tag,
            declared_bytes: declared,
            layout_selector: payload[4],
            seed: payload[5],
        });
    }
    Ok(out)
}

/// Decode MMB blocks located at the beginning of top-level record payloads.
/// Other records are ignored. The returned offset is the enclosing record's
/// header, making the nested origin auditable.
pub fn collect_from_container(
    bytes: &[u8],
    records: &[ChunkHead],
) -> FormatResult<Vec<(usize, [u8; 4], MmbGeometry)>> {
    let mut out = Vec::new();
    for record in records {
        let payload_at = record.payload_at();
        let payload_len = record.region().saturating_sub(rom::RECORD_HEADER_SIZE);
        let Some(payload) = bytes.get(payload_at..payload_at + payload_len) else {
            return Err(truncated(
                payload_at,
                payload_len,
                bytes.len().saturating_sub(payload_at),
            ));
        };
        if payload.starts_with(b"MMB") {
            out.push((record.offset, record.tag, parse_mmb(payload)?));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_inventory_is_bounded_and_checks_observed_header_relations() {
        let record = ChunkHead {
            offset: 32,
            tag: *b"test",
            declared: (80 << 3) | 0x2e,
        };
        let mut bytes = vec![0u8; 112];
        let p = &mut bytes[48..];
        p[0] = 60;
        p[3] = 5;
        p[4] = 1;
        p[5] = 0x2f;
        p[6] = p[5] ^ 0xf0;
        p[7] = p[6].wrapping_mul(0xe9);
        let inventory = encoded_records(&bytes, std::slice::from_ref(&record)).unwrap();
        assert_eq!(inventory.len(), 1);
        assert_eq!(inventory[0].declared_bytes, 60);
        assert!(encoded_records(&bytes[..80], std::slice::from_ref(&record)).is_err());
        bytes[54] ^= 1;
        assert!(encoded_records(&bytes, std::slice::from_ref(&record)).is_err());
    }

    #[test]
    fn real_ronfaure_carries_encoded_geometry() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let encoded = encoded_records(&bytes, &records).unwrap();
        assert_eq!(encoded.len(), 223);
        assert!(encoded.iter().any(|r| r.layout_selector == 1));
        assert!(encoded.iter().any(|r| r.layout_selector == 2));
        assert!(encoded.iter().map(|r| r.declared_bytes).sum::<usize>() > 1_000_000);
        // A second zone carries selector 0; inventory must not reject an
        // undecoded layout just because the literal MMB parser knows 1/2.
        let other = std::fs::read(std::path::Path::new(&root).join("ROM/0/71.DAT")).unwrap();
        let other_records = encoded_records(&other, &rom::walk_chunks(&other).unwrap()).unwrap();
        assert_eq!(other_records.len(), 233);
        assert!(other_records.iter().any(|r| r.layout_selector == 0));
        let old = std::fs::read(std::path::Path::new(&root).join("ROM/0/103.DAT")).unwrap();
        assert!(encoded_records(&old, &rom::walk_chunks(&old).unwrap())
            .unwrap()
            .is_empty());
    }

    fn synthetic_mmb(vertex_format: u8, subtype: u8) -> Vec<u8> {
        let vertex_stride = if vertex_format == 1 {
            VERTEX_SIZE_V1
        } else {
            VERTEX_SIZE_V2
        };
        let vertex_count = 3usize;
        let mut bytes =
            vec![
                0u8;
                0x40 + BLOCK_HEADER_SIZE + MODEL_HEADER_SIZE + vertex_count * vertex_stride + 12
            ];
        bytes[..3].copy_from_slice(b"MMB");
        bytes[3] = subtype;
        bytes[4] = vertex_format;
        bytes[8..16].copy_from_slice(b"texture\0");

        let collection = MMB_PREFIX_SIZE;
        bytes[collection..collection + 16].copy_from_slice(b"model           ");
        bytes[collection + 16..collection + 20].copy_from_slice(&1u32.to_le_bytes());
        bytes[collection + 36..collection + 40].copy_from_slice(&1.0f32.to_le_bytes());
        bytes[collection + 40..collection + 44].copy_from_slice(&1.0f32.to_le_bytes());
        bytes[collection + 44..collection + 48].copy_from_slice(&0x40u32.to_le_bytes());

        let block = 0x40;
        bytes[block..block + 4].copy_from_slice(&1u32.to_le_bytes());
        bytes[block + 4..block + 8].copy_from_slice(&(-1.0f32).to_le_bytes());
        bytes[block + 8..block + 12].copy_from_slice(&1.0f32.to_le_bytes());
        bytes[block + 28..block + 32].copy_from_slice(&1u32.to_le_bytes());

        let model = block + BLOCK_HEADER_SIZE;
        bytes[model..model + 16].copy_from_slice(b"texture         ");
        bytes[model + 16..model + 18].copy_from_slice(&(vertex_count as u16).to_le_bytes());
        let mut at = model + MODEL_HEADER_SIZE;
        for i in 0..vertex_count {
            // Triangle positions in XY, with a +Z unit normal.
            let position = match i {
                0 => [0.0f32, 0.0, 0.0],
                1 => [1.0, 0.0, 0.0],
                _ => [0.0, 1.0, 0.0],
            };
            for v in position {
                bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
                at += 4;
            }
            if vertex_format == 2 {
                // Zero displacement for format 2.
                at += 12;
            }
            for v in [0.0f32, 0.0, 1.0] {
                bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
                at += 4;
            }
            bytes[at..at + 4].copy_from_slice(&0xff80_8080u32.to_le_bytes());
            at += 4;
            for v in [0.0f32, 1.0] {
                bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
                at += 4;
            }
        }
        bytes[at..at + 4].copy_from_slice(&3u32.to_le_bytes());
        at += 4;
        for index in [0u16, 1, 2] {
            bytes[at..at + 2].copy_from_slice(&index.to_le_bytes());
            at += 2;
        }
        at += 2; // 16-bit alignment after an odd number of indices
        bytes.truncate(at);
        bytes
    }

    #[test]
    fn synthetic_mmb_decodes_vertices_and_triangles() {
        let mmb = parse_mmb(&synthetic_mmb(1, 0)).unwrap();
        assert_eq!(mmb.pieces.len(), 1);
        let model = &mmb.pieces[0].models[0];
        assert_eq!(model.primitive, MmbPrimitive::TriangleList);
        assert_eq!(model.vertices.len(), 3);
        assert_eq!(model.vertices[2].position, [0.0, 1.0, 0.0]);
        assert_eq!(model.vertices[0].normal, [0.0, 0.0, 1.0]);
        assert_eq!(model.triangles(), vec![[0, 1, 2]]);
        assert_eq!(mmb.consumed, synthetic_mmb(1, 0).len());
    }

    #[test]
    fn format_zero_keeps_36_byte_vertices_but_uses_triangle_lists() {
        let mut bytes = synthetic_mmb(1, 5);
        bytes[4] = 0;
        let m = parse_mmb(&bytes).unwrap();
        let model = &m.pieces[0].models[0];
        assert_eq!(m.vertex_format, 0);
        assert_eq!(model.primitive, MmbPrimitive::TriangleList);
        assert_eq!(model.vertices[2].position, [0., 1., 0.]);
        assert_eq!(model.vertices[0].displacement, None);
        assert_eq!(model.triangles(), vec![[0, 1, 2]]);
        for n in 0..bytes.len() {
            assert!(parse_mmb(&bytes[..n]).is_err());
        }
    }

    #[test]
    fn synthetic_mmb_format_two_preserves_displacement() {
        let mmb = parse_mmb(&synthetic_mmb(2, 4)).unwrap();
        let vertex = &mmb.pieces[0].models[0].vertices[0];
        assert_eq!(vertex.displacement, Some([0.0, 0.0, 0.0]));
        assert_eq!(
            mmb.pieces[0].models[0].primitive,
            MmbPrimitive::TriangleList
        );
    }

    #[test]
    fn decodes_observed_36_byte_vertex_and_strip() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/100.DAT");
        let bytes = std::fs::read(path).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let meshes = collect_from_container(&bytes, &records).unwrap();
        let (_, parent_tag, mesh) = meshes
            .iter()
            .find(|(_, tag, _)| tag == b"davo")
            .expect("davo MMB geometry");
        assert_eq!(parent_tag, b"davo");
        assert_eq!(mesh.vertex_format, 1);
        assert_eq!(mesh.declared_pieces, 1);
        assert_eq!(mesh.pieces.len(), 1);
        assert_eq!(mesh.pieces[0].models.len(), 1);
        let model = &mesh.pieces[0].models[0];
        assert_eq!(model.vertices.len(), 316);
        assert_eq!(model.indices.len(), 617);
        assert_eq!(model.primitive, MmbPrimitive::TriangleStrip);
        assert_eq!(model.triangles().len(), 300);
        let v = &model.vertices[0];
        assert!((v.position[0] - 0.252).abs() < 0.002);
        let nlen = v.normal.iter().map(|n| n * n).sum::<f32>().sqrt();
        assert!((nlen - 1.0).abs() < 0.01);
        assert_eq!(v.color, 0xff80_8080);
        assert!((v.uv[0] - 0.746).abs() < 0.002);
    }

    #[test]
    fn decodes_multiple_mmb_pieces_and_second_vertex_format() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);

        // Multi-piece strip mesh: offsets table resolves all three pieces and
        // each piece's declared face count agrees with non-degenerate strips.
        let path = root.join("ROM/0/59.DAT");
        let bytes = std::fs::read(path).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let meshes = collect_from_container(&bytes, &records).unwrap();
        let multi = meshes
            .iter()
            .find(|(_, tag, mesh)| tag == b"ri34" && mesh.pieces.len() == 3)
            .expect("three-piece MMB");
        assert_eq!(multi.2.pieces.len(), 3);
        assert!(multi.2.pieces.iter().all(|piece| piece.models.len() == 1));
        for piece in &multi.2.pieces {
            assert_eq!(
                piece.models[0].triangles().len(),
                piece.models[0].indices.len()
                    - 2
                    - piece.models[0]
                        .indices
                        .windows(3)
                        .filter(|w| w[0] == w[1] || w[1] == w[2] || w[0] == w[2])
                        .count()
            );
        }

        // Alternate 48-byte vertex layout in the documented format-2 files.
        let path = root.join("ROM/0/47.DAT");
        let bytes = std::fs::read(path).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let meshes = collect_from_container(&bytes, &records).unwrap();
        let v2 = meshes
            .iter()
            .find(|(_, tag, mesh)| tag == b"_kad" && mesh.vertex_format == 2)
            .expect("format-2 MMB");
        let model = &v2.2.pieces[0].models[0];
        assert!(model.vertices[0].displacement.is_some());
        assert!(model.vertices[0].normal.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn rejects_truncated_mmb() {
        assert!(matches!(
            parse_mmb(b"MMB"),
            Err(FormatError::Truncated { .. })
        ));
    }
}
