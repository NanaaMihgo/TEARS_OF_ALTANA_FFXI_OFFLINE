//! Opt-in camera-segment experiment. This does not alter actor sweeps, gameplay
//! LOS, the follow-camera sphere, or old exploration bundles. The exact mesh
//! bytes and scene are checked on admission; sidecars are not authenticated.
use engine::mesh::MeshData;
use formats::{mzb, rom};
use glam::Vec3;

const MAGIC: &[u8; 8] = b"FFXICAM2";
const MAX_FACES: usize = 2_000_000;
const RECORD_BYTES: usize = 72;
const MAX_EXPANDED_BYTES: usize = 512 * 1024 * 1024;

// Accidental corruption detection only; this is not authentication.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

fn add_expansion_budget(
    total: usize,
    positions: usize,
    normals: usize,
    faces: usize,
) -> Result<usize, String> {
    positions
        .checked_add(normals)
        .and_then(|n| n.checked_mul(12))
        .and_then(|n| faces.checked_mul(8).and_then(|v| n.checked_add(v)))
        .and_then(|n| n.checked_add(std::mem::size_of::<mzb::MzbTerrainBlock>()))
        .and_then(|n| total.checked_add(n))
        .filter(|n| *n <= MAX_EXPANDED_BYTES)
        .ok_or_else(|| "camera cumulative terrain expansion exceeds bounds".into())
}

#[derive(Clone, Debug, PartialEq)]
struct Face {
    vertices: [[f32; 3]; 3],
    record_offset: u32,
    row_offset: u32,
    row_packed: u32,
    geometry: u32,
    matrix: u32,
    face_ordinal: u32,
    count_word: u32,
    words: [u16; 4],
}
impl Face {
    fn camera_eligible(&self) -> bool {
        self.row_packed & 0x2000 == 0 && (self.count_word >> 16 == 0 || self.words[2] & 0x4000 == 0)
    }
}

/// An admitted sidecar. This is an experimental face-filtered segment query,
/// not a full native camera, dynamic-grid implementation, or server LOS.
pub struct CameraCollision {
    faces: Vec<Face>,
}

fn mesh_triangles(mesh: &MeshData) -> Result<Vec<[[f32; 3]; 3]>, String> {
    if !mesh.indices.len().is_multiple_of(3) || mesh.indices.len() / 3 > MAX_FACES {
        return Err("camera terrain face count exceeds bounds".into());
    }
    // The check above guarantees every chunk is complete (also on Rust 1.87).
    mesh.indices
        .chunks(3)
        .map(|tri| {
            let mut result = [[0.; 3]; 3];
            for (i, &index) in tri.iter().enumerate() {
                let p = mesh
                    .vertices
                    .get(index as usize)
                    .ok_or("camera terrain index invalid")?
                    .position;
                if !p.iter().all(|v| v.is_finite()) {
                    return Err("nonfinite camera terrain".into());
                }
                result[i] = p;
            }
            Ok(result)
        })
        .collect()
}
fn same_triangles(a: &[[[f32; 3]; 3]], b: &[[[f32; 3]; 3]]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.iter()
                .flatten()
                .zip(b.iter().flatten())
                .all(|(x, y)| x.to_bits() == y.to_bits())
        })
}

/// Bake source provenance only after independently rebuilding and comparing the
/// complete ordered terrain triangles. Existing bundle formats remain unchanged.
pub fn bake(source: &[u8], scene: u64, terrain: &MeshData) -> Result<Vec<u8>, String> {
    let expected = mesh_triangles(terrain)?;
    let mut metadata = Vec::new();
    let mut expanded = 0usize;
    let mut referenced_faces = 0usize;
    for record in rom::walk_chunks(source).map_err(|e| e.to_string())? {
        let at = record.payload_at();
        let len = record.region().saturating_sub(0x10);
        let Some(payload) = source.get(at..at.saturating_add(len)) else {
            continue;
        };
        if record.declared & 0x7f != 28 && !mzb::looks_like_mzb(payload) {
            continue;
        }
        let parsed = mzb::parse_terrain_source(payload).map_err(|e| e.to_string())?;
        let record_offset = u32::try_from(at).map_err(|_| "camera source offset exceeds bounds")?;
        for (ri, row) in parsed.rows.iter().enumerate() {
            for (refi, reference) in std::iter::once(row.primary)
                .chain(row.extra.iter().copied())
                .enumerate()
            {
                let geometry = parsed
                    .geometry
                    .iter()
                    .find(|g| g.offset == reference.geometry)
                    .ok_or("camera geometry missing")?;
                expanded = add_expansion_budget(
                    expanded,
                    geometry.position_words.len(),
                    geometry.normal_words.len(),
                    geometry.triangle_words.len(),
                )?;
                referenced_faces = referenced_faces
                    .checked_add(geometry.triangle_words.len())
                    .filter(|n| *n <= MAX_FACES)
                    .ok_or("camera cumulative referenced faces exceed bounds")?;
                if geometry.position_words.is_empty() || geometry.normal_words.is_empty() {
                    continue;
                }
                for (fi, words) in geometry.triangle_words.iter().enumerate() {
                    let [a, b, c, _] = words.map(|n| n & 0x3fff);
                    if a == b || b == c || a == c {
                        continue;
                    }
                    if metadata.len() >= MAX_FACES {
                        return Err("camera face count exceeds bounds".into());
                    }
                    let p = parsed
                        .face_provenance(ri, refi, fi)
                        .map_err(|e| e.to_string())?
                        .ok_or("camera provenance missing")?;
                    metadata.push((
                        record_offset,
                        p.row_offset,
                        p.row_packed,
                        p.reference.geometry,
                        p.reference.matrix,
                        u32::try_from(fi).map_err(|_| "camera face ordinal exceeds bounds")?,
                        p.geometry_count_word,
                        p.face_words,
                    ));
                }
            }
        }
    }
    // Only expand after the cumulative budget across all MZB records is known.
    let rebuilt = crate::zone::terrain_mesh(source).map_err(|e| e.to_string())?;
    if !same_triangles(&expected, &mesh_triangles(&rebuilt)?) {
        return Err("camera terrain does not match source".into());
    }
    if metadata.len() != expected.len() {
        return Err("camera source/terrain face count mismatch".into());
    }
    let mut out = Vec::with_capacity(28 + expected.len() * RECORD_BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&scene.to_le_bytes());
    out.extend_from_slice(&(expected.len() as u32).to_le_bytes());
    for (vertices, (record, row, packed, geometry, matrix, ordinal, count, words)) in
        expected.iter().zip(metadata)
    {
        for n in vertices.iter().flatten() {
            out.extend_from_slice(&n.to_bits().to_le_bytes());
        }
        for n in [record, row, packed, geometry, matrix, ordinal, count] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        for n in words {
            out.extend_from_slice(&n.to_le_bytes());
        }
    }
    out.extend_from_slice(&checksum(&out).to_le_bytes());
    Ok(out)
}

impl CameraCollision {
    /// Exact scene, count and every ordered coordinate bit must match terrain.
    /// A malformed/mismatched sidecar fails as a whole; callers may retain the
    /// existing legacy camera behavior. Source provenance is not authenticated.
    pub fn decode(bytes: &[u8], scene: u64, terrain: &MeshData) -> Result<Self, String> {
        if bytes.len() < 28
            || &bytes[..8] != MAGIC
            || u64::from_le_bytes(bytes[8..16].try_into().unwrap()) != scene
        {
            return Err("camera sidecar identity mismatch".into());
        }
        let count = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
        if count > MAX_FACES
            || count
                .checked_mul(RECORD_BYTES)
                .and_then(|n| n.checked_add(28))
                != Some(bytes.len())
        {
            return Err("invalid camera sidecar size".into());
        }
        let payload_end = bytes.len() - 8;
        if checksum(&bytes[..payload_end])
            != u64::from_le_bytes(bytes[payload_end..].try_into().unwrap())
        {
            return Err("camera sidecar checksum mismatch".into());
        }
        let mesh = mesh_triangles(terrain)?;
        if count != mesh.len() {
            return Err("camera terrain face count mismatch".into());
        }
        let mut faces = Vec::with_capacity(count);
        // Exact serialized length was checked before this traversal.
        for (record, vertices) in bytes[20..payload_end].chunks(RECORD_BYTES).zip(mesh) {
            let mut cursor = 0;
            let mut read32 = || {
                let value = u32::from_le_bytes(record[cursor..cursor + 4].try_into().unwrap());
                cursor += 4;
                value
            };
            for value in vertices.iter().flatten() {
                if read32() != value.to_bits() {
                    return Err("camera terrain coordinate mismatch".into());
                }
            }
            let record_offset = read32();
            let row_offset = read32();
            let row_packed = read32();
            let geometry = read32();
            let matrix = read32();
            let face_ordinal = read32();
            let count_word = read32();
            let mut words = [0; 4];
            for word in &mut words {
                *word = u16::from_le_bytes(record[cursor..cursor + 2].try_into().unwrap());
                cursor += 2;
            }
            let [a, b, c, _] = words.map(|word| word & 0x3fff);
            if face_ordinal >= (count_word & 0xffff) || a == b || b == c || a == c {
                return Err("invalid camera source face metadata".into());
            }
            faces.push(Face {
                vertices,
                record_offset,
                row_offset,
                row_packed,
                geometry,
                matrix,
                face_ordinal,
                count_word,
                words,
            });
        }
        Ok(Self { faces })
    }
    /// First two-sided eligible segment hit, including t=0 and excluding t=1.
    /// Brute-force bounded scan: tie ordering, native grid and dynamic shapes
    /// are outside this experimental query's scope.
    pub fn segment_hit(&self, start: Vec3, end: Vec3) -> Option<f32> {
        if !start.is_finite() || !end.is_finite() {
            return None;
        }
        // Convert before subtracting: finite f32 endpoints and vertices can
        // otherwise overflow during subtraction, cross products, or dot
        // products. f64 has ample range for products of finite f32 values.
        let start = start.as_dvec3();
        let dir = end.as_dvec3() - start;
        let mut nearest: Option<f64> = None;
        for face in &self.faces {
            if !face.camera_eligible() {
                continue;
            }
            let [a, b, c] = face.vertices.map(|v| Vec3::from(v).as_dvec3());
            let ab = b - a;
            let ac = c - a;
            let h = dir.cross(ac);
            let det = ab.dot(h);
            if det.abs() < 1e-8 {
                continue;
            }
            let inv = 1. / det;
            let s = start - a;
            let u = s.dot(h) * inv;
            if !(0. ..=1.).contains(&u) {
                continue;
            }
            let q = s.cross(ab);
            let v = dir.dot(q) * inv;
            if !(0. ..=1.).contains(&v) || u + v > 1. {
                continue;
            }
            let t = ac.dot(q) * inv;
            if (0. ..1.).contains(&t) && nearest.is_none_or(|old| t < old) {
                nearest = Some(t);
            }
        }
        // A valid t just below one may round up to 1.0 when narrowed.
        nearest.map(|t| (t as f32).min(f32::from_bits(0x3f7fffff)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single_face_bytes(vertices: [[f32; 3]; 3], count: u32, words: [u16; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&123u64.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        for f in vertices.iter().flatten() {
            out.extend_from_slice(&f.to_bits().to_le_bytes());
        }
        for n in [4640u32, 975600, 0x3d984004, 724384, 775808, 4, count] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        for n in words {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out.extend_from_slice(&checksum(&out).to_le_bytes());
        out
    }

    #[test]
    fn camera_sidecar_binding_and_segment_bounds() {
        let vertices = [[0., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let mut mesh = MeshData::new();
        mesh.push_triangle(vertices[0], vertices[1], vertices[2], [1., 0., 0.], [1.; 3]);
        let hidden = single_face_bytes(vertices, 0x1000c, [4, 0x8006, 0xc005, 3]);
        let filtered = CameraCollision::decode(&hidden, 123, &mesh).unwrap();
        let start = Vec3::new(-1., 0.2, 0.2);
        let end = Vec3::new(1., 0.2, 0.2);
        assert_eq!(filtered.segment_hit(start, end), None);
        let visible = single_face_bytes(vertices, 0x1000c, [4, 0x8006, 0x8005, 3]);
        let camera = CameraCollision::decode(&visible, 123, &mesh).unwrap();
        assert_eq!(camera.segment_hit(start, end), Some(0.5));
        assert_eq!(camera.segment_hit(Vec3::new(0., 0.2, 0.2), end), Some(0.));
        assert_eq!(camera.segment_hit(start, Vec3::new(0., 0.2, 0.2)), None);
        assert!(CameraCollision::decode(&visible, 124, &mesh).is_err());
        assert!(CameraCollision::decode(&visible[..visible.len() - 1], 123, &mesh).is_err());
        let mut damaged = visible.clone();
        damaged[20 + 36 + 8] ^= 0x20; // row policy metadata
        assert!(CameraCollision::decode(&damaged, 123, &mesh).is_err());
        let mut forged = visible.clone();
        forged[20 + 36 + 20..20 + 36 + 24].copy_from_slice(&12u32.to_le_bytes()); // face ordinal == count
        let end = forged.len() - 8;
        let forged_checksum = checksum(&forged[..end]);
        forged[end..].copy_from_slice(&forged_checksum.to_le_bytes());
        assert!(CameraCollision::decode(&forged, 123, &mesh).is_err());
        mesh.vertices[0].position[0] = 1.;
        assert!(CameraCollision::decode(&visible, 123, &mesh).is_err());
    }

    #[test]
    fn camera_expansion_budget_accumulates_and_rejects_overflow() {
        let one = add_expansion_budget(0, 100, 40, 20).unwrap();
        assert_eq!(add_expansion_budget(one, 100, 40, 20).unwrap(), one * 2);
        assert!(add_expansion_budget(MAX_EXPANDED_BYTES, 1, 0, 0).is_err());
        assert!(add_expansion_budget(0, usize::MAX, 1, 1).is_err());
    }

    #[test]
    fn finite_extreme_triangle_does_not_produce_overflow_hit() {
        let vertices = [[0., 0., 0.], [1e30, 0., 0.], [0., 1., 0.]];
        let mut mesh = MeshData::new();
        mesh.push_triangle(vertices[0], vertices[1], vertices[2], [0., 0., 1.], [1.; 3]);
        let bytes = single_face_bytes(vertices, 12, [0, 1, 2, 0]);
        let camera = CameraCollision::decode(&bytes, 123, &mesh).unwrap();
        assert_eq!(
            camera.segment_hit(Vec3::new(1., 2., 1.), Vec3::new(1., 2., -1e20)),
            None
        );
        // The same extreme triangle still admits a geometrically valid crossing.
        assert!(camera
            .segment_hit(Vec3::new(1., 0.5, 1.), Vec3::new(1., 0.5, -1e20))
            .is_some());
    }

    #[test]
    fn owned_holla_camera_sidecar_retains_collision_only_face() {
        let (Some(root), Some(bundle_path)) = (
            std::env::var_os("FFXI_DATA_DIR"),
            std::env::var_os("FFXI_CAMERA_HOLLA_BUNDLE"),
        ) else {
            return;
        };
        let source = std::fs::read(std::path::Path::new(&root).join("ROM3/0/16.DAT")).unwrap();
        let bundle =
            crate::bundle::ExplorationBundle::read(std::path::Path::new(&bundle_path)).unwrap();
        assert_eq!(bundle.zone, 0xa1a1861c1cdf44f6);
        let bytes = bake(&source, bundle.zone, &bundle.terrain).unwrap();
        let sidecar = CameraCollision::decode(&bytes, bundle.zone, &bundle.terrain).unwrap();
        let face = &sidecar.faces[42501];
        assert_eq!(face.row_offset, 975600);
        assert_eq!(face.geometry, 724384);
        assert_eq!(face.matrix, 775808);
        assert_eq!(face.face_ordinal, 4);
        assert_eq!(face.count_word, 0x1000c);
        assert_eq!(face.words, [4, 0x8006, 0xc005, 3]);
        assert!(!face.camera_eligible());
        let triangle = face.vertices.map(Vec3::from);
        let center = (triangle[0] + triangle[1] + triangle[2]) / 3.;
        let normal = (triangle[1] - triangle[0])
            .cross(triangle[2] - triangle[0])
            .normalize();
        let isolated = CameraCollision {
            faces: vec![face.clone()],
        };
        assert_eq!(isolated.segment_hit(center - normal, center + normal), None);
        let world = world_core::collision::CollisionWorld::new([face.vertices]);
        assert!(world
            .segment_hit(center - normal, center + normal)
            .is_some());
    }
}
