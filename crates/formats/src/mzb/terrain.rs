//! Complete, bounded second-header terrain tables. Preserve opaque words and
//! raw float/index bits, including physical meshes not named by any grid row.
use super::{decode_body, u24_at, MzbTerrain, MzbTerrainBlock, TerrainMatrix};
use crate::{
    error::{FormatError, FormatResult},
    io,
};

const INDEX_MASK: u16 = 0x3fff;
const MAX_EXPANDED_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MzbTerrainGeometry {
    pub offset: u32,
    /// Absolute position/normal/triangle offsets and the complete count word.
    pub header_words: [u32; 4],
    pub position_words: Vec<[u32; 3]>,
    pub normal_words: Vec<[u32; 3]>,
    /// Three vertex words and one normal word. High two bits remain uninterpreted.
    pub triangle_words: Vec<[u16; 4]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MzbTerrainMatrix {
    pub offset: u32,
    /// 28 or 48 words in the calibrated layouts. All unused words are retained.
    pub words: Vec<u32>,
}
impl MzbTerrainMatrix {
    /// Handedness of the retained position transform, independent of material,
    /// normal values and opaque triangle flags. f64 avoids f32 product overflow.
    pub fn mirrored(&self) -> bool {
        let f = |i| f64::from(f32::from_bits(self.words[i]));
        let determinant = f(0) * (f(5) * f(10) - f(9) * f(6)) - f(4) * (f(1) * f(10) - f(9) * f(2))
            + f(8) * (f(1) * f(6) - f(5) * f(2));
        determinant < 0.
    }
    /// Which of the zone's area maps the placed piece lies on: five bits of
    /// the flag word after its transforms (bits 3 to 5, then 26 and 27).
    /// Derived from the owned files: the numbers are exactly those of the
    /// client's area map rows in every zone of several maps
    /// (`world-core/content/map-grids.tsv`); 0 also marks pieces on no map.
    /// The short layout has no such word.
    pub fn map_section(&self) -> Option<u8> {
        (self.words.len() == 48).then(|| {
            let flags = self.words[41];
            ((flags >> 3 & 7) | (flags >> 26 & 3) << 3) as u8
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MzbTerrainReference {
    pub matrix: u32,
    pub geometry: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MzbTerrainRow {
    pub offset: u32,
    /// First row word; cell/flag semantics remain unassigned.
    pub packed: u32,
    pub primary: MzbTerrainReference,
    pub extra_head: u32,
    /// Serialized as first geometry, then matrix/geometry pairs and a zero
    /// matrix terminator. The first matrix is stored in `extra_head`.
    pub extra: Vec<MzbTerrainReference>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MzbTerrainSource {
    pub header_offset: u32,
    pub header_words: [u32; 8],
    pub geometry: Vec<MzbTerrainGeometry>,
    pub matrix_stride: usize,
    pub matrices: Vec<MzbTerrainMatrix>,
    pub rows: Vec<MzbTerrainRow>,
    /// Bytes after the reference table, retained without execution/geometry
    /// interpretation. The fourth/fifth header words bound that table.
    pub trailing_bytes: Vec<u8>,
}

/// Source identity and unmodified words for one referenced face. This is not a
/// flattened triangle ordinal: the same geometry can have many placements.
#[derive(Debug, Clone, Copy)]
pub struct MzbTerrainFaceProvenance<'a> {
    pub row_offset: u32,
    pub row_packed: u32,
    pub reference_ordinal: usize,
    pub reference: MzbTerrainReference,
    pub geometry_count_word: u32,
    pub matrix_words: &'a [u32],
    pub face_ordinal: usize,
    pub face_words: [u16; 4],
}

impl MzbTerrainFaceProvenance<'_> {
    /// Face eligibility only, not a complete camera segment intersection or
    /// native grid/tie-order implementation.
    pub fn camera_segment_eligible(&self) -> bool {
        self.row_packed & 0x2000 == 0
            && (self.geometry_count_word >> 16 == 0 || self.face_words[2] & 0x4000 == 0)
    }

    /// Face eligibility after native-style loading has recomputed the second
    /// vertex word's 0x4000 bit. `None` means that loaded word is unavailable;
    /// the raw source word must not be substituted for the recomputation.
    /// This is not a complete swept-body collision response.
    pub fn actor_sweep_eligible(&self, loaded_second_word: Option<u16>) -> Option<bool> {
        if self.row_packed & 0x2000 != 0 {
            Some(false)
        } else {
            loaded_second_word.map(|word| word & 0x4000 == 0)
        }
    }
}

/// A face's ground kind (what a footstep on it sounds like): the top bit of
/// each of its four words, the first the lowest bit.
pub fn ground_kind(words: [u16; 4]) -> u8 {
    words
        .iter()
        .enumerate()
        .fold(0, |k, (i, w)| k | ((w >> 15) as u8) << i)
}

fn invalid(at: usize, n: usize) -> FormatError {
    FormatError::BadChunkRegion {
        offset: at,
        declared: n.min(u32::MAX as usize) as u32,
    }
}

fn span(at: usize, n: usize, end: usize) -> FormatResult<usize> {
    at.checked_add(n)
        .filter(|n| *n <= end)
        .ok_or(invalid(at, n))
}

fn valid_indices(g: &MzbTerrainGeometry) -> FormatResult<()> {
    for (i, words) in g.triangle_words.iter().enumerate() {
        for (slot, value) in words.iter().enumerate() {
            let n = if slot == 3 {
                g.normal_words.len()
            } else {
                g.position_words.len()
            };
            if usize::from(*value & INDEX_MASK) >= n {
                return Err(invalid(
                    g.header_words[2] as usize + i * 8 + slot * 2,
                    usize::from(*value),
                ));
            }
        }
    }
    Ok(())
}

/// Read all physical geometry, transforms and framed reference rows. Invalid
/// references/counts/termination fail; no partial terrain is returned.
pub fn parse_terrain_source(bytes: &[u8]) -> FormatResult<MzbTerrainSource> {
    let (work, _, _) = decode_body(bytes)?;
    read_decoded(&work)
}

fn read_decoded(work: &[u8]) -> FormatResult<MzbTerrainSource> {
    let h = io::u32_at(work, 8)? as usize;
    let h_end = span(h, 32, work.len())?;
    if h < io::u32_at(work, 20)? as usize {
        return Err(invalid(8, h));
    }
    let mut words = [0; 8];
    for (i, w) in words.iter_mut().enumerate() {
        *w = io::u32_at(work, h + i * 4)?;
    }
    let [ngeom, geometry_at, nrows, rows_at, rows_end, matrix_at, nmatrices, _] =
        words.map(|w| w as usize);
    if geometry_at != h_end
        || !h.is_multiple_of(4)
        || geometry_at > matrix_at
        || matrix_at > rows_at
        || rows_at > rows_end
        || rows_end > work.len()
        || [matrix_at, rows_at, rows_end]
            .iter()
            .any(|n| !n.is_multiple_of(4))
        || ngeom == 0
        || nrows == 0
        || nmatrices == 0
        || ngeom > (matrix_at - geometry_at) / 16
        || nrows > (rows_end - rows_at) / 16
        || nmatrices != u24_at(work, 4)? as usize
    {
        return Err(invalid(h, ngeom));
    }
    let matrix_bytes = rows_at - matrix_at;
    if !matrix_bytes.is_multiple_of(nmatrices) {
        return Err(invalid(h + 24, nmatrices));
    }
    let matrix_stride = matrix_bytes / nmatrices;
    if !matches!(matrix_stride, 112 | 192) {
        return Err(invalid(h + 20, matrix_stride));
    }

    let mut geometry = Vec::with_capacity(ngeom);
    let mut cursor = geometry_at;
    for _ in 0..ngeom {
        let at = cursor;
        span(at, 16, matrix_at)?;
        let mut header = [0; 4];
        for (i, w) in header.iter_mut().enumerate() {
            *w = io::u32_at(work, at + i * 4)?;
        }
        let [r1, r2, r3, _] = header.map(|w| w as usize);
        let nt = (header[3] & 0xffff) as usize;
        if r1 != at + 16
            || r1 > r2
            || r2 > r3
            || r3 > matrix_at
            || !(r2 - r1).is_multiple_of(12)
            || !(r3 - r2).is_multiple_of(12)
        {
            return Err(invalid(at, r1));
        }
        cursor = span(r3, nt * 8, matrix_at)?;
        let vectors = |start: usize, end: usize| -> FormatResult<Vec<[u32; 3]>> {
            (start..end)
                .step_by(12)
                .map(|at| {
                    Ok([
                        io::u32_at(work, at)?,
                        io::u32_at(work, at + 4)?,
                        io::u32_at(work, at + 8)?,
                    ])
                })
                .collect()
        };
        let triangle_words = (r3..cursor)
            .step_by(8)
            .map(|at| {
                Ok([
                    io::u16_at(work, at)?,
                    io::u16_at(work, at + 2)?,
                    io::u16_at(work, at + 4)?,
                    io::u16_at(work, at + 6)?,
                ])
            })
            .collect::<FormatResult<Vec<_>>>()?;
        let g = MzbTerrainGeometry {
            offset: at as u32,
            header_words: header,
            position_words: vectors(r1, r2)?,
            normal_words: vectors(r2, r3)?,
            triangle_words,
        };
        valid_indices(&g)?;
        geometry.push(g);
    }
    if cursor != matrix_at {
        return Err(invalid(cursor, matrix_at));
    }
    let mut matrices = Vec::with_capacity(nmatrices);
    for at in (matrix_at..rows_at).step_by(matrix_stride) {
        let words = (at..at + matrix_stride)
            .step_by(4)
            .map(|at| io::u32_at(work, at))
            .collect::<FormatResult<Vec<_>>>()?;
        matrices.push(MzbTerrainMatrix {
            offset: at as u32,
            words,
        });
    }
    let check = |r: MzbTerrainReference| -> FormatResult<()> {
        let m = r.matrix as usize;
        if m < matrix_at
            || m >= rows_at
            || !(m - matrix_at).is_multiple_of(matrix_stride)
            || geometry
                .binary_search_by_key(&r.geometry, |g| g.offset)
                .is_err()
        {
            return Err(invalid(m, r.geometry as usize));
        }
        Ok(())
    };
    let mut rows = Vec::with_capacity(nrows);
    cursor = rows_at;
    for _ in 0..nrows {
        let at = cursor;
        cursor = span(at, 16, rows_end)?;
        let packed = io::u32_at(work, at)?;
        let primary = MzbTerrainReference {
            matrix: io::u32_at(work, at + 4)?,
            geometry: io::u32_at(work, at + 8)?,
        };
        check(primary)?;
        let extra_head = io::u32_at(work, at + 12)?;
        let mut extra = Vec::new();
        if extra_head != 0 {
            let mut matrix = extra_head;
            loop {
                let at = cursor;
                cursor = span(at, 4, rows_end)?;
                let r = MzbTerrainReference {
                    matrix,
                    geometry: io::u32_at(work, at)?,
                };
                check(r)?;
                extra.push(r);
                let at = cursor;
                cursor = span(at, 4, rows_end)?;
                matrix = io::u32_at(work, at)?;
                if matrix == 0 {
                    break;
                }
            }
        }
        rows.push(MzbTerrainRow {
            offset: at as u32,
            packed,
            primary,
            extra_head,
            extra,
        });
    }
    if cursor != rows_end {
        return Err(invalid(cursor, rows_end));
    }
    Ok(MzbTerrainSource {
        header_offset: h as u32,
        header_words: words,
        geometry,
        matrix_stride,
        matrices,
        rows,
        trailing_bytes: work[rows_end..].to_vec(),
    })
}

impl MzbTerrainSource {
    fn resolve(
        &self,
        r: MzbTerrainReference,
    ) -> FormatResult<(&MzbTerrainGeometry, &MzbTerrainMatrix)> {
        let g = self
            .geometry
            .binary_search_by_key(&r.geometry, |g| g.offset)
            .ok()
            .and_then(|i| self.geometry.get(i))
            .ok_or(invalid(r.geometry as usize, 0))?;
        let m = self
            .matrices
            .binary_search_by_key(&r.matrix, |m| m.offset)
            .ok()
            .and_then(|i| self.matrices.get(i))
            .ok_or(invalid(r.matrix as usize, 0))?;
        if m.words.len() != self.matrix_stride / 4 || !matches!(self.matrix_stride, 112 | 192) {
            return Err(invalid(r.matrix as usize, m.words.len()));
        }
        Ok((g, m))
    }

    /// Find a face by row, reference within that row, and local face index.
    /// Returns no record for an out-of-range index; malformed references fail.
    pub fn face_provenance(
        &self,
        row_index: usize,
        reference_ordinal: usize,
        face_ordinal: usize,
    ) -> FormatResult<Option<MzbTerrainFaceProvenance<'_>>> {
        let Some(row) = self.rows.get(row_index) else {
            return Ok(None);
        };
        let Some(reference) = std::iter::once(row.primary)
            .chain(row.extra.iter().copied())
            .nth(reference_ordinal)
        else {
            return Ok(None);
        };
        let (geometry, matrix) = self.resolve(reference)?;
        let Some(&face_words) = geometry.triangle_words.get(face_ordinal) else {
            return Ok(None);
        };
        Ok(Some(MzbTerrainFaceProvenance {
            row_offset: row.offset,
            row_packed: row.packed,
            reference_ordinal,
            reference,
            geometry_count_word: geometry.header_words[3],
            matrix_words: &matrix.words,
            face_ordinal,
            face_words,
        }))
    }

    /// Expand only framed references in their source order. Unreferenced local
    /// meshes are retained in the archive but gain no guessed world attachment.
    /// The 512 MiB expansion budget is an authored allocation bound.
    pub fn to_terrain(&self) -> FormatResult<MzbTerrain> {
        let refs = || {
            self.rows
                .iter()
                .flat_map(|row| std::iter::once(row.primary).chain(row.extra.iter().copied()))
        };
        let mut budget = 0usize;
        for r in refs() {
            let (g, _) = self.resolve(r)?;
            valid_indices(g)?;
            let bytes = g
                .position_words
                .len()
                .checked_add(g.normal_words.len())
                .and_then(|n| n.checked_mul(12))
                .and_then(|n| {
                    g.triangle_words
                        .len()
                        .checked_mul(8)
                        .and_then(|t| n.checked_add(t))
                })
                .and_then(|n| n.checked_add(std::mem::size_of::<MzbTerrainBlock>()))
                .ok_or(invalid(r.geometry as usize, MAX_EXPANDED_BYTES))?;
            budget = budget
                .checked_add(bytes)
                .filter(|n| *n <= MAX_EXPANDED_BYTES)
                .ok_or(invalid(r.geometry as usize, MAX_EXPANDED_BYTES))?;
        }
        let mut blocks = Vec::new();
        for r in refs() {
            let (g, m) = self.resolve(r)?;
            if g.position_words.is_empty()
                || g.normal_words.is_empty()
                || g.triangle_words.is_empty()
            {
                continue;
            }
            let f = |i| f32::from_bits(m.words[i]);
            let matrix = TerrainMatrix {
                rows: [
                    [f(0), f(4), f(8), f(12)],
                    [f(1), f(5), f(9), f(13)],
                    [f(2), f(6), f(10), f(14)],
                ],
                normals: [
                    [f(16), f(20), f(24)],
                    [f(17), f(21), f(25)],
                    [f(18), f(22), f(26)],
                ],
            };
            let vertices = g
                .position_words
                .iter()
                .map(|p| matrix.point(p.map(f32::from_bits)))
                .collect::<Vec<_>>();
            if vertices.iter().flatten().any(|p| !p.is_finite()) {
                return Err(invalid(r.geometry as usize, vertices.len()));
            }
            // Nonfinite source/transform normal words remain allowed. The
            // existing mesh baker derives geometric normals for those faces.
            let normals = g
                .normal_words
                .iter()
                .map(|n| matrix.normal(n.map(f32::from_bits)))
                .collect();
            let mut triangles = Vec::with_capacity(g.triangle_words.len());
            let mut triangle_normals = Vec::with_capacity(g.triangle_words.len());
            let mut kinds = Vec::with_capacity(g.triangle_words.len());
            for words in &g.triangle_words {
                let [a, b, c, n] = words.map(|i| i & INDEX_MASK);
                if a == b || b == c || a == c {
                    continue;
                }
                triangles.push([a, b, c]);
                triangle_normals.push(n);
                kinds.push(ground_kind(*words));
            }
            blocks.push(MzbTerrainBlock {
                vertices,
                normals,
                mirrored: m.mirrored(),
                triangles,
                triangle_normals,
                kinds,
                section: m.map_section(),
            });
        }
        Ok(MzbTerrain { blocks })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mzb::parse_terrain;
    const H: usize = 200;
    const G: usize = H + 32;
    const M: usize = G + 144;
    fn word(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn fixture(stride: usize) -> Vec<u8> {
        let rows = M + 2 * stride;
        let mut b = vec![0; rows + 32 + 8];
        b[..3].copy_from_slice(b"MZB");
        b[3] = 9;
        b[4] = 2;
        word(&mut b, 8, H as u32);
        word(&mut b, 20, H as u32);
        for i in 0..2 {
            b[32 + i * 84..48 + i * 84].copy_from_slice(b"object          ");
        }
        for (i, v) in [2, G, 1, rows, rows + 32, M, 2, 0xdeadcafe]
            .into_iter()
            .enumerate()
        {
            word(&mut b, H + i * 4, v as u32);
        }
        for i in 0..2 {
            let at = G + i * 72;
            for (j, v) in [at + 16, at + 52, at + 64, 0x10001].into_iter().enumerate() {
                word(&mut b, at + j * 4, v as u32);
            }
            for (j, v) in [0f32, 0., 0., 1., 0., 0., 0., 0., 1., 0., -1., 0.]
                .into_iter()
                .enumerate()
            {
                word(&mut b, at + 16 + j * 4, v.to_bits());
            }
            for (j, v) in [0u16, 0x8001, 0x4002, 0].into_iter().enumerate() {
                b[at + 64 + j * 2..at + 66 + j * 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        // Unreferenced local geometry may contain raw nonfinite words. Retain
        // them exactly without inventing a world placement or rendering them.
        word(&mut b, G + 72 + 20, 0x7fa00037);
        for i in 0..2 {
            for j in [0, 5, 10, 15, 16, 21, 26] {
                word(&mut b, M + i * stride + j * 4, 1f32.to_bits());
            }
            word(
                &mut b,
                M + i * stride + 12 * 4,
                (10f32 * i as f32).to_bits(),
            );
            word(&mut b, M + i * stride + 27 * 4, 0x7fa00058);
            if stride == 192 {
                for j in 32..48 {
                    word(&mut b, M + i * stride + j * 4, 0xaabb0000 + j as u32);
                }
            }
        }
        for (i, v) in [0xdead1234, M, G, M + stride, G, M, G, 0]
            .into_iter()
            .enumerate()
        {
            word(&mut b, rows + i * 4, v as u32);
        }
        b[rows + 32..].copy_from_slice(b"TAILDATA");
        b
    }

    #[test]
    fn source_face_policies_keep_camera_and_loaded_movement_separate() {
        // The Holla reader fixture: retain all high bits as source payload.
        let mut face = MzbTerrainFaceProvenance {
            row_offset: 975600,
            row_packed: 0x3d984004,
            reference_ordinal: 2,
            reference: MzbTerrainReference {
                matrix: 775808,
                geometry: 724384,
            },
            geometry_count_word: 0x0001000c,
            matrix_words: &[],
            face_ordinal: 4,
            face_words: [0x0004, 0x8006, 0xc005, 0x0003],
        };
        assert!(!face.camera_segment_eligible());
        assert_eq!(face.actor_sweep_eligible(None), None);
        assert_eq!(face.actor_sweep_eligible(Some(0x8006)), Some(true));
        assert_eq!(face.actor_sweep_eligible(Some(0xc006)), Some(false));
        face.face_words[2] = 0x8005;
        assert!(face.camera_segment_eligible());
        face.face_words[2] = 0xc005;
        face.geometry_count_word = 12;
        assert!(face.camera_segment_eligible());
        face.row_packed |= 0x2000;
        assert!(!face.camera_segment_eligible());
        assert_eq!(face.actor_sweep_eligible(None), Some(false));
        assert_eq!(face.actor_sweep_eligible(Some(0x8006)), Some(false));
    }

    #[test]
    fn source_face_provenance_preserves_reference_identity_and_words() {
        let source = parse_terrain_source(&fixture(192)).unwrap();
        let first = source.face_provenance(0, 0, 0).unwrap().unwrap();
        let second = source.face_provenance(0, 1, 0).unwrap().unwrap();
        assert_eq!(first.face_words, [0, 0x8001, 0x4002, 0]);
        assert_eq!(first.geometry_count_word, 0x10001);
        assert_eq!(first.reference.geometry, second.reference.geometry);
        assert_ne!(first.reference.matrix, second.reference.matrix);
        assert_ne!(first.matrix_words[12], second.matrix_words[12]);
        assert!(source.face_provenance(1, 0, 0).unwrap().is_none());
        assert!(source.face_provenance(0, 3, 0).unwrap().is_none());
        assert!(source.face_provenance(0, 0, 1).unwrap().is_none());
    }

    #[test]
    fn the_top_bits_of_a_face_are_its_ground_kind() {
        assert_eq!(ground_kind([0, 1, 2, 0x3fff]), 0);
        assert_eq!(ground_kind([0x8000, 0x4001, 0x8002, 0]), 5);
        assert_eq!(ground_kind([0, 0x8001, 0, 0x8000]), 10);
    }

    #[test]
    fn retains_both_matrix_layouts_unused_meshes_flags_and_extra_references() {
        for stride in [112, 192] {
            let b = fixture(stride);
            let source = parse_terrain_source(&b).unwrap();
            assert_eq!(source.geometry.len(), 2);
            assert_eq!(source.matrix_stride, stride);
            assert_eq!(source.geometry[1].position_words[0][1], 0x7fa00037);
            assert_eq!(source.header_words[7], 0xdeadcafe);
            assert_eq!(source.geometry[0].header_words[3], 0x10001);
            assert_eq!(source.geometry[0].triangle_words, [[0, 0x8001, 0x4002, 0]]);
            assert_eq!(source.matrices[1].words[27], 0x7fa00058);
            assert_eq!(source.rows[0].packed, 0xdead1234);
            assert_eq!(source.rows[0].extra.len(), 2);
            assert_eq!(source.trailing_bytes, b"TAILDATA");
            let terrain = parse_terrain(&b).unwrap();
            assert_eq!(terrain.blocks.len(), 3);
            assert_eq!(
                terrain
                    .blocks
                    .iter()
                    .map(|b| b.vertices[0][0])
                    .collect::<Vec<_>>(),
                [0., 10., 0.]
            );
            assert!(terrain
                .blocks
                .iter()
                .all(|b| b.triangles == [[0, 1, 2]] && b.triangle_normals == [0]));
            if stride == 192 {
                assert_eq!(source.matrices[0].words[47], 0xaabb002f);
            }
        }
    }

    #[test]
    fn mirrored_position_transform_retains_raw_triangles_and_marks_only_its_blocks() {
        for stride in [112, 192] {
            let mut bytes = fixture(stride);
            word(&mut bytes, M + stride, (-1f32).to_bits());
            let source = parse_terrain_source(&bytes).unwrap();
            assert!(!source.matrices[0].mirrored());
            assert!(source.matrices[1].mirrored());
            assert_eq!(source.geometry[0].triangle_words, [[0, 0x8001, 0x4002, 0]]);
            let terrain = source.to_terrain().unwrap();
            assert_eq!(
                terrain
                    .blocks
                    .iter()
                    .map(|b| b.mirrored)
                    .collect::<Vec<_>>(),
                [false, true, false]
            );
            assert!(terrain.blocks.iter().all(|b| b.triangles == [[0, 1, 2]]));
            assert_eq!(terrain.blocks[1].vertices[1], [9., 0., 0.]);
        }
    }

    #[test]
    fn malformed_terrain_never_returns_partial_geometry() {
        let stride = 112;
        let rows = M + 2 * stride;
        let mutations = [
            (8, 0),
            (H, 3),
            (H + 4, G as u32 + 4),
            (H + 8, u32::MAX),
            (H + 12, rows as u32 + 4),
            (H + 16, u32::MAX),
            (H + 20, M as u32 + 4),
            (H + 24, 3),
            (G, G as u32 + 12),
            (G + 4, G as u32 + 51),
            (G + 8, G as u32 + 48),
            (G + 12, 0xffff),
            (rows + 4, 0),
            (rows + 8, G as u32 + 4),
            (rows + 12, (M + stride + 4) as u32),
            (rows + 16, u32::MAX),
            (rows + 28, M as u32),
        ];
        for (at, v) in mutations {
            let mut b = fixture(stride);
            word(&mut b, at, v);
            assert!(
                parse_terrain_source(&b).is_err(),
                "source accepted {at:#x}={v:#x}"
            );
            assert!(
                super::super::parse_terrain(&b).is_err(),
                "partial world at {at:#x}"
            );
        }
        // The old iterative mask could strip additional low index bits until
        // an invalid index happened to fit. Only the calibrated high two bits
        // are separated now; out-of-range lower bits reject.
        let mut b = fixture(stride);
        b[G + 68..G + 70].copy_from_slice(&0x2002u16.to_le_bytes());
        assert!(parse_terrain_source(&b).is_err());
        let b = fixture(stride);
        for n in 0..rows + 32 {
            assert!(parse_terrain_source(&b[..n]).is_err(), "truncation {n}");
        }
    }

    #[test]
    fn encoded_truncations_reference_finiteness_and_expansion_budget() {
        let mut b = fixture(192);
        let size = b.len();
        b[..3].copy_from_slice(&(size as u32).to_le_bytes()[..3]);
        b[3] = 0x1b;
        for i in 0..2 {
            for v in &mut b[32 + i * 84..48 + i * 84] {
                *v ^= 0x55;
            }
        }
        super::super::deobfuscate(&mut b, 39, size);
        assert_eq!(parse_terrain_source(&b).unwrap().rows.len(), 1);
        for n in 0..b.len() {
            assert!(
                parse_terrain_source(&b[..n]).is_err(),
                "encoded truncation {n}"
            );
        }
        let mut source = parse_terrain_source(&fixture(112)).unwrap();
        source.rows[0].primary.geometry = (G + 72) as u32;
        assert!(source.to_terrain().is_err()); // referenced nonfinite position
        let mut source = parse_terrain_source(&fixture(112)).unwrap();
        source.geometry[0].normal_words[0][0] = 0x7fc00037;
        assert!(source.to_terrain().unwrap().blocks[0].normals[0][0].is_nan());
        let mut source = parse_terrain_source(&fixture(112)).unwrap();
        source.geometry[0].position_words.resize(16384, [0; 3]);
        source.geometry[0].normal_words.resize(16384, [0; 3]);
        source.rows = vec![source.rows[0].clone(); 512];
        assert!(source.to_terrain().is_err()); // rejected before huge expansion
    }

    #[test]
    fn owned_tables_keep_unreferenced_records_and_all_framed_references() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        for (file, ngeom, refs, stride) in [
            (125, 5237, 54709, 192),
            (126, 5284, 100448, 192),
            (118, 7178, 5776, 112),
            (103, 2601, 58020, 112),
        ] {
            let b = std::fs::read(std::path::Path::new(&root).join(format!("ROM/0/{file}.DAT")))
                .unwrap();
            let records = crate::rom::walk_chunks(&b).unwrap();
            let r = records.iter().find(|r| r.declared & 127 == 28).unwrap();
            let source = parse_terrain_source(&b[r.payload_at()..r.offset + r.region()]).unwrap();
            assert_eq!(source.geometry.len(), ngeom);
            assert_eq!(source.matrix_stride, stride);
            assert_eq!(
                source.rows.iter().map(|r| 1 + r.extra.len()).sum::<usize>(),
                refs
            );
            let terrain = source.to_terrain().unwrap();
            assert_eq!(terrain.blocks.len(), refs);
        }
    }
}
