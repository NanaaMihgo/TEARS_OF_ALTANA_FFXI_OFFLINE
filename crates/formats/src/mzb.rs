//! MZB landscape placement blocks in modern `f_*` zone files.
//!
//! A zone file (`ROM/<n>/<m>.DAT` whose magic is `f_xx`) carries one or more
//! MZB records. Each MZB is a **placement tree**: a header followed by an array
//! of fixed-size object records holding a 16-byte id plus a translation,
//! rotation, and scale. The referenced meshes are MMB models carried by later
//! records of the same file, matched by that 16-byte id.
//!
//! Two observed variants share the same 0x20-byte header and object array:
//!
//! * **Tagged** — payload begins with the literal `MZB` and a version byte, and
//!   the object ids are stored in the clear. Seen in `f_te`/`f_gu`-style files
//!   whose records are `terr`/`cons`/…
//! * **Plain** — payload begins with a `u24` length and version `0x1b`, and the
//!   body is lightly obfuscated. Seen in `f_ro`-style files.
//!
//! The plain variant's obfuscation was established against the user's install
//! (see `docs/research/provenance.md` for the spec lead): bytes from offset 8
//! to the declared length are XORed with `0xFF` in runs of 16–23 bytes whose
//! flip pattern is periodic in a seed modulo 128, so the seed is recovered here
//! by brute force rather than read from any table. The 16-byte id of every
//! object record is additionally XORed with `0x55`.
//!
//! Placements and embedded terrain meshes are decoded. The opt-in spatial
//! reader retains the calibrated plain-variant loose tree; visibility/activation
//! semantics and the tagged variant's different trailing layout remain open.

use crate::error::{FormatError, FormatResult};
use crate::io;
use crate::rom::{self, ChunkHead};

mod spatial;
pub use spatial::{parse_spatial_tree, MzbPlacementList, MzbSpatialNode, MzbSpatialTree};
mod point_lights;
pub use point_lights::{parse_point_light_source, MzbPointLightSource};
mod terrain;
pub use terrain::{
    ground_kind, parse_terrain_source, MzbTerrainGeometry, MzbTerrainMatrix, MzbTerrainReference,
    MzbTerrainRow, MzbTerrainSource,
};

const MZB_HEADER_SIZE: usize = 0x20;
const OBJECT_ID_SIZE: usize = 16;
const ID_XOR: u8 = 0x55;
/// Object record sizes observed by matching the declared record end against the
/// object count: `SMZBBlock100`, `SMZBBlock92b`, and `SMZBBlock84`.
const NODE_SIZES: [usize; 3] = [100, 92, 84];
const SEED_MODULUS: u8 = 128;

fn u24_at(bytes: &[u8], at: usize) -> FormatResult<u32> {
    let b = bytes.get(at..at + 3).ok_or(FormatError::Truncated {
        offset: at as u64,
        wanted: 3,
        had: bytes.len().saturating_sub(at),
    })?;
    Ok(b[0] as u32 | (b[1] as u32) << 8 | (b[2] as u32) << 16)
}

fn truncated(offset: usize, wanted: usize, had: usize) -> FormatError {
    FormatError::Truncated {
        offset: offset as u64,
        wanted,
        had,
    }
}

/// Apply the plain-variant byte obfuscation in place.
///
/// Runs start at offset 8 and alternate between "flip with `0xFF`" and "leave"
/// according to the evolving key. `limit` is normally the declared MZB length;
/// it is clamped to the buffer so the same routine can decode a prefix while
/// recovering the seed.
fn deobfuscate(bytes: &mut [u8], seed: u8, limit: usize) {
    let limit = limit.min(bytes.len());
    let mut key = seed as u32;
    let mut counter = 0u32;
    let mut pos = 8;
    while pos < limit {
        let run = (((key >> 4) & 7) + 16) as usize;
        if key & 1 != 0 && pos + run < limit {
            for byte in &mut bytes[pos..pos + run] {
                *byte ^= 0xFF;
            }
        }
        counter += 1;
        key = key.wrapping_add(counter);
        pos += run;
    }
}

fn id_at(bytes: &[u8], at: usize, xor: u8) -> [u8; OBJECT_ID_SIZE] {
    let mut id = [0u8; OBJECT_ID_SIZE];
    for (i, slot) in id.iter_mut().enumerate() {
        *slot = bytes[at + i] ^ xor;
    }
    id
}

fn ascii_id(id: &[u8; OBJECT_ID_SIZE]) -> bool {
    id.iter().all(|b| (0x20..0x7f).contains(b))
}

/// One decoded object placement.
#[derive(Debug, Clone, PartialEq)]
pub struct MzbObject {
    /// 16-byte label, already XOR-decoded. Model ids reference MMB models.
    pub id: [u8; OBJECT_ID_SIZE],
    pub translation: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    /// Four trailing floats observed as `0, 10, 100, 1000` in the reference
    /// layout; retained without interpretation.
    pub extra: [f32; 4],
    /// Trailing u32 fields; count depends on the object record size.
    pub refs: Vec<u32>,
}

impl MzbObject {
    pub fn id_str(&self) -> String {
        let end = self
            .id
            .iter()
            .position(|b| *b == 0 || *b == b' ')
            .unwrap_or(self.id.len());
        String::from_utf8_lossy(&self.id[..end]).into_owned()
    }

    /// Place a model-space point into world space.
    ///
    /// The rotation is the observed placement convention (the matrix stored by
    /// the original viewer, rotation order x→y→z), applied after per-axis
    /// scale. `scale` is applied because some placements use `-1` mirrors.
    pub fn transform_point(&self, point: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = [
            point[0] * self.scale[0],
            point[1] * self.scale[1],
            point[2] * self.scale[2],
        ];
        let (rx, ry, rz) = (self.rotation[0], self.rotation[1], self.rotation[2]);
        let (cx, sx) = (rx.cos(), rx.sin());
        let (cy, sy) = (ry.cos(), ry.sin());
        let (cz, sz) = (rz.cos(), rz.sin());
        // Row-major rotation matrix.
        let m = [
            [cy * cz, cz * sx * sy - cx * sz, cx * cz * sy + sx * sz],
            [cy * sz, cx * cz + sx * sy * sz, -cz * sx + cx * sy * sz],
            [-sy, cy * sx, cx * cy],
        ];
        [
            m[0][0] * x + m[0][1] * y + m[0][2] * z + self.translation[0],
            m[1][0] * x + m[1][1] * y + m[1][2] * z + self.translation[1],
            m[2][0] * x + m[2][1] * y + m[2][2] * z + self.translation[2],
        ]
    }
}

/// Which MZB header form a payload used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MzbVariant {
    /// Literal `MZB` tag; object ids in the clear.
    Tagged,
    /// `u24` length + version `0x1b`; body obfuscated.
    Plain,
}

/// Decoded MZB placement block.
#[derive(Debug, Clone, PartialEq)]
pub struct MzbFile {
    pub variant: MzbVariant,
    /// Byte at offset +3.
    pub version: u8,
    /// Declared length (plain variant) or payload length (tagged variant).
    pub declared_size: usize,
    /// Object count from the header.
    pub object_count: u32,
    /// Bytes per object record (84, 92, or 100).
    pub object_size: usize,
    /// Recovered obfuscation seed for the plain variant.
    pub seed: Option<u8>,
    pub offset_header2: u32,
    pub offset_loose_tree: u32,
    pub offset_end_record: u32,
    pub offset_end_loose_tree: u32,
    pub objects: Vec<MzbObject>,
}

/// True when `bytes` looks like an MZB payload of either variant.
pub fn looks_like_mzb(bytes: &[u8]) -> bool {
    if bytes.len() < MZB_HEADER_SIZE {
        return false;
    }
    if &bytes[..3] == b"MZB" {
        return true;
    }
    if bytes[3] < 0x1b {
        return false;
    }
    let declared = (bytes[0] as usize) | (bytes[1] as usize) << 8 | (bytes[2] as usize) << 16;
    declared >= MZB_HEADER_SIZE && declared <= bytes.len()
}

/// Recover the plain-variant seed and object-record size by requiring every
/// object id to be printable ASCII once decoded. Returns `(seed, size)`.
fn recover_layout(bytes: &[u8], count: usize, declared: usize) -> Option<(u8, usize)> {
    let mut best: Option<(usize, u8, usize)> = None;
    for &size in &NODE_SIZES {
        let end = MZB_HEADER_SIZE.checked_add(count.checked_mul(size)?)?;
        if end > declared || end > bytes.len() {
            continue;
        }
        for seed in 0..SEED_MODULUS {
            let mut buf = bytes[..end].to_vec();
            deobfuscate(&mut buf, seed, end);
            let ascii = (0..count)
                .filter(|i| ascii_id(&id_at(&buf, MZB_HEADER_SIZE + i * size, ID_XOR)))
                .count();
            if best.is_none_or(|(a, _, _)| ascii > a) {
                best = Some((ascii, seed, size));
            }
        }
    }
    match best {
        Some((ascii, seed, size)) if ascii == count => Some((seed, size)),
        _ => None,
    }
}

/// Decode an MZB payload to its working bytes, reporting the variant and
/// (for the plain variant) the recovered obfuscation seed.
fn decode_body(bytes: &[u8]) -> FormatResult<(Vec<u8>, MzbVariant, Option<u8>)> {
    if bytes.len() < MZB_HEADER_SIZE {
        return Err(truncated(0, MZB_HEADER_SIZE, bytes.len()));
    }
    let tagged = &bytes[..3] == b"MZB";
    if !tagged && bytes[3] < 0x1b {
        return Err(FormatError::UnsupportedVersion(bytes[3] as u32));
    }
    if tagged {
        return Ok((bytes.to_vec(), MzbVariant::Tagged, None));
    }
    let declared = u24_at(bytes, 0)? as usize;
    if declared < MZB_HEADER_SIZE || declared > bytes.len() {
        return Err(FormatError::BadChunkRegion {
            offset: 0,
            declared: declared.min(u32::MAX as usize) as u32,
        });
    }
    let count = u24_at(bytes, 4)? as usize;
    let (seed, _) = recover_layout(bytes, count, declared).ok_or(FormatError::BadChunkRegion {
        offset: 4,
        declared: count.min(u32::MAX as usize) as u32,
    })?;
    let mut work = bytes[..declared].to_vec();
    deobfuscate(&mut work, seed, declared);
    Ok((work, MzbVariant::Plain, Some(seed)))
}

/// Decode one MZB placement block from its payload.
pub fn parse_mzb(bytes: &[u8]) -> FormatResult<MzbFile> {
    let (work, variant, seed) = decode_body(bytes)?;
    let id_xor = if variant == MzbVariant::Plain {
        ID_XOR
    } else {
        0
    };

    let version = work[3];
    let object_count = u24_at(&work, 4)?;
    let count = object_count as usize;
    if count == 0 {
        return Err(FormatError::BadChunkRegion {
            offset: 4,
            declared: object_count,
        });
    }

    let offset_header2 = io::u32_at(&work, 8)?;
    let offset_loose_tree = io::u32_at(&work, 16)?;
    let offset_end_record = io::u32_at(&work, 20)? as usize;
    let offset_end_loose_tree = io::u32_at(&work, 24)?;

    // The object records are contiguous from +0x20 and their end must agree
    // with `count * object_size`; that pins the record size.
    let object_size = offset_end_record
        .checked_sub(MZB_HEADER_SIZE)
        .and_then(|n| n.checked_div(count))
        .filter(|size| NODE_SIZES.contains(size))
        .ok_or(FormatError::BadChunkRegion {
            offset: 20,
            declared: offset_end_record.min(u32::MAX as usize) as u32,
        })?;
    if MZB_HEADER_SIZE + count * object_size != offset_end_record {
        return Err(FormatError::BadChunkRegion {
            offset: 20,
            declared: offset_end_record.min(u32::MAX as usize) as u32,
        });
    }
    if offset_end_record > work.len() {
        return Err(truncated(0, offset_end_record, work.len()));
    }

    let mut objects = Vec::with_capacity(count);
    for i in 0..count {
        let at = MZB_HEADER_SIZE + i * object_size;
        let object = &work[at..at + object_size];
        let id = id_at(object, 0, id_xor);
        if !ascii_id(&id) {
            return Err(FormatError::BadChunkRegion {
                offset: at,
                declared: i as u32,
            });
        }
        let f = |offset: usize| io::f32_at(object, offset);
        let translation = [f(16)?, f(20)?, f(24)?];
        let rotation = [f(28)?, f(32)?, f(36)?];
        let scale = [f(40)?, f(44)?, f(48)?];
        let extra = [f(52)?, f(56)?, f(60)?, f(64)?];
        let refs = (68..object_size)
            .step_by(4)
            .map(|offset| io::u32_at(object, offset))
            .collect::<FormatResult<Vec<_>>>()?;
        objects.push(MzbObject {
            id,
            translation,
            rotation,
            scale,
            extra,
            refs,
        });
    }

    Ok(MzbFile {
        variant,
        version,
        declared_size: work.len(),
        object_count,
        object_size,
        seed,
        offset_header2,
        offset_loose_tree,
        offset_end_record: offset_end_record as u32,
        offset_end_loose_tree,
        objects,
    })
}

/// One decoded terrain sub-mesh: local vertices/normals already transformed to
/// world space by its `SMZBBlock112` matrix, plus a triangle list.
#[derive(Debug, Clone, PartialEq)]
pub struct MzbTerrainBlock {
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// The source placement has a negative linear determinant. Raw triangle
    /// order is retained here; engine conversion must compensate for the mirror.
    pub mirrored: bool,
    pub triangles: Vec<[u16; 3]>,
    /// Normal index per triangle (index into [`Self::normals`]).
    pub triangle_normals: Vec<u16>,
    /// Ground kind per triangle ([`ground_kind`]).
    pub kinds: Vec<u8>,
    /// The area map the piece lies on ([`MzbTerrainMatrix::map_section`]).
    pub section: Option<u8>,
}

/// The terrain geometry embedded in an MZB (the second header's mesh blocks).
#[derive(Debug, Clone, PartialEq)]
pub struct MzbTerrain {
    pub blocks: Vec<MzbTerrainBlock>,
}

impl MzbTerrain {
    pub fn vertex_count(&self) -> usize {
        self.blocks.iter().map(|b| b.vertices.len()).sum()
    }

    pub fn triangle_count(&self) -> usize {
        self.blocks.iter().map(|b| b.triangles.len()).sum()
    }
}

/// The 4x4 transform and 3x3 normal matrix stored in an `SMZBBlock112`.
struct TerrainMatrix {
    /// Rows of the 4x4 matrix: `rows[row][col]`, translation in `rows[*][3]`.
    rows: [[f32; 4]; 3],
    normals: [[f32; 3]; 3],
}

impl TerrainMatrix {
    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|row| {
            self.rows[row][0] * p[0]
                + self.rows[row][1] * p[1]
                + self.rows[row][2] * p[2]
                + self.rows[row][3]
        })
    }

    fn normal(&self, n: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|row| {
            self.normals[row][0] * n[0] + self.normals[row][1] * n[1] + self.normals[row][2] * n[2]
        })
    }
}

/// Decode framed terrain references. Malformed tables reject rather than
/// silently skipping invalid references or returning a truncated world.
pub fn parse_terrain(bytes: &[u8]) -> FormatResult<MzbTerrain> {
    parse_terrain_source(bytes)?.to_terrain()
}

/// Decode every MZB block whose payload begins at a top-level record.
pub fn collect_from_container(
    bytes: &[u8],
    records: &[ChunkHead],
) -> FormatResult<Vec<(usize, [u8; 4], MzbFile)>> {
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
        if record.declared & 0x7f == 28 || looks_like_mzb(payload) {
            out.push((record.offset, record.tag, parse_mzb(payload)?));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a synthetic plain-variant MZB payload: a header plus `count`
    /// 100-byte objects, obfuscated with `seed`.
    fn plain_fixture(count: usize, seed: u8) -> Vec<u8> {
        let declared = MZB_HEADER_SIZE + count * 100;
        let mut bytes = vec![0u8; declared];
        bytes[0] = (declared & 0xff) as u8;
        bytes[1] = ((declared >> 8) & 0xff) as u8;
        bytes[2] = ((declared >> 16) & 0xff) as u8;
        bytes[3] = 0x1b;
        bytes[4] = (count & 0xff) as u8;
        bytes[5] = ((count >> 8) & 0xff) as u8;
        bytes[6] = ((count >> 16) & 0xff) as u8;
        bytes[8..12].copy_from_slice(&(declared as u32).to_le_bytes());
        bytes[16..20].copy_from_slice(&((declared - 128) as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&(declared as u32).to_le_bytes());
        bytes[24..28].copy_from_slice(&(declared as u32).to_le_bytes());
        for i in 0..count {
            let at = MZB_HEADER_SIZE + i * 100;
            let label = format!("obj_{i:<12}");
            for (j, b) in label.bytes().enumerate() {
                bytes[at + j] = b ^ ID_XOR;
            }
            for (j, value) in [1.0f32, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]
                .iter()
                .enumerate()
            {
                bytes[at + 16 + j * 4..at + 20 + j * 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        deobfuscate(&mut bytes, seed, declared);
        bytes
    }

    /// Build a synthetic tagged-variant MZB payload with `count` 84-byte
    /// objects and clear-text ids.
    fn tagged_fixture(count: usize) -> Vec<u8> {
        let end = MZB_HEADER_SIZE + count * 84;
        let mut bytes = vec![0u8; end];
        bytes[..3].copy_from_slice(b"MZB");
        bytes[3] = 0x08;
        bytes[4] = (count & 0xff) as u8;
        bytes[5] = ((count >> 8) & 0xff) as u8;
        bytes[6] = ((count >> 16) & 0xff) as u8;
        bytes[20..24].copy_from_slice(&(end as u32).to_le_bytes());
        for i in 0..count {
            let at = MZB_HEADER_SIZE + i * 84;
            let label = format!("obj_{i:<12}");
            bytes[at..at + 16].copy_from_slice(label.as_bytes());
            for (j, value) in [1.0f32, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]
                .iter()
                .enumerate()
            {
                bytes[at + 16 + j * 4..at + 20 + j * 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        bytes
    }

    #[test]
    fn round_trips_plain_placements() {
        let bytes = plain_fixture(4, 39);
        let mzb = parse_mzb(&bytes).unwrap();
        assert_eq!(mzb.variant, MzbVariant::Plain);
        assert_eq!(mzb.object_count, 4);
        assert_eq!(mzb.object_size, 100);
        assert_eq!(mzb.seed, Some(39));
        assert_eq!(mzb.objects[0].id_str(), "obj_0");
        assert_eq!(mzb.objects[3].id_str(), "obj_3");
        assert_eq!(mzb.objects[0].translation, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn round_trips_tagged_placements() {
        let bytes = tagged_fixture(3);
        let mzb = parse_mzb(&bytes).unwrap();
        assert_eq!(mzb.variant, MzbVariant::Tagged);
        assert_eq!(mzb.object_count, 3);
        assert_eq!(mzb.object_size, 84);
        assert_eq!(mzb.seed, None);
        assert_eq!(mzb.objects[1].id_str(), "obj_1");
        assert_eq!(mzb.objects[1].translation, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn transform_applies_translation() {
        let mut object = MzbObject {
            id: *b"id              ",
            translation: [10.0, -5.0, 2.0],
            rotation: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            extra: [0.0; 4],
            refs: Vec::new(),
        };
        assert_eq!(object.transform_point([1.0, 2.0, 3.0]), [11.0, -3.0, 5.0]);
        // Quarter turn about Y maps +X to -Z.
        object.rotation = [0.0, std::f32::consts::FRAC_PI_2, 0.0];
        let p = object.transform_point([1.0, 0.0, 0.0]);
        assert!((p[0] - 10.0).abs() < 1e-4 && (p[2] + 1.0 - 2.0).abs() < 1e-4);
    }

    #[test]
    fn rejects_short_payload() {
        assert!(matches!(
            parse_mzb(&[0u8; 8]),
            Err(FormatError::Truncated { .. })
        ));
    }

    #[test]
    fn classified_mzb_with_damaged_header_is_not_silently_omitted() {
        let bytes = vec![0u8; 48];
        let record = ChunkHead {
            offset: 0,
            tag: *b"mzb0",
            declared: 384 | 28,
        };
        assert!(!looks_like_mzb(&bytes[16..]));
        assert!(collect_from_container(&bytes, &[record]).is_err());
    }

    #[test]
    fn rejects_unsupported_version() {
        let mut bytes = plain_fixture(1, 39);
        bytes[3] = 0x01;
        assert!(matches!(
            parse_mzb(&bytes),
            Err(FormatError::UnsupportedVersion(1))
        ));
    }

    #[test]
    fn real_plain_zone_landscape_places_objects() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/126.DAT");
        let bytes = std::fs::read(path).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let blocks = collect_from_container(&bytes, &records).unwrap();
        assert_eq!(blocks.len(), 1, "expected one landscape MZB in f_ro");
        let (_, tag, mzb) = &blocks[0];
        assert_eq!(tag, b"rola");
        assert_eq!(mzb.variant, MzbVariant::Plain);
        assert_eq!(mzb.object_size, 100);
        assert_eq!(mzb.object_count, 9650);
        assert_eq!(mzb.seed, Some(39));
        assert!(mzb.objects.iter().all(|o| ascii_id(&o.id)));
        assert_eq!(mzb.objects[0].id_str(), "pl_flb_1_m");
        assert_eq!(mzb.objects[0].translation, [20.0, -16.0, -180.0]);
    }

    #[test]
    fn real_tagged_zone_landscape_places_objects() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/103.DAT");
        let bytes = std::fs::read(path).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let blocks = collect_from_container(&bytes, &records).unwrap();
        assert_eq!(blocks.len(), 1, "expected one landscape MZB in f_te");
        let (_, tag, mzb) = &blocks[0];
        assert_eq!(tag, b"terr");
        assert_eq!(mzb.variant, MzbVariant::Tagged);
        assert_eq!(mzb.object_size, 84);
        assert_eq!(mzb.object_count, 788);
        assert_eq!(mzb.objects[0].id_str(), "ter_mof_st1_m");
        assert_eq!(mzb.objects[0].translation, [-460.0, -32.0, 340.0]);
    }

    #[test]
    fn real_zone_landscape_terrain_decodes() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/126.DAT");
        let bytes = std::fs::read(path).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let payload = {
            let record = records.iter().find(|r| &r.tag == b"rola").unwrap();
            &bytes[record.payload_at()..record.payload_at() + record.region() - 0x10]
        };
        let terrain = parse_terrain(payload).unwrap();
        assert!(
            terrain.blocks.len() > 50_000,
            "terrain block count regressed"
        );
        assert!(terrain.vertex_count() > 500_000);
        assert!(terrain.triangle_count() > 400_000);
        // Every decoded triangle indexes real vertices, and normals are unit.
        let block = terrain
            .blocks
            .iter()
            .find(|b| b.triangles.len() >= 2)
            .expect("a multi-triangle terrain block");
        for triangle in &block.triangles {
            assert!(triangle
                .iter()
                .all(|i| (*i as usize) < block.vertices.len()));
        }
        for normal in &block.normals {
            let len = normal.iter().map(|n| n * n).sum::<f32>().sqrt();
            assert!((len - 1.0).abs() < 0.05, "non-unit terrain normal {len}");
        }
    }
}
