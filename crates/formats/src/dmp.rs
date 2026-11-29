//! DMP "pack" files of the character-creation preview models: geometry
//! (TriStrip shapes), one skeleton and per-shape skins.
//!
//! A pack is a sequence of 16-byte aligned entries:
//! `i32 kind` (4 = shape, 3 = skeleton, 2 = skin), `i32 payloadSize`,
//! a 16-byte NUL-padded model name, ten floats of unknown meaning, then at
//! entry + 0x40 one [`crate::sqle`] object of `payloadSize` bytes. The next
//! entry starts at `entry + 0x40 + payloadSize` rounded up to 16.
//! Entries come as all shapes, the skeleton, then all skins; skin `i`
//! deforms shape `i`.
//!
//! Positions are in bind-pose model space (preview units = 10 × engine
//! units, Y up, feet at y = 0).

use crate::error::{FormatError, FormatResult};
use crate::sqle::{self, object_type, Header, Reader, HEADER_SIZE};

/// Entry header size; the SQLE object follows.
pub const ENTRY_HEADER_SIZE: usize = 0x40;
/// Entry alignment.
pub const ENTRY_ALIGN: usize = 16;

pub const KIND_SKIN: u32 = 2;
pub const KIND_SKELETON: u32 = 3;
pub const KIND_SHAPE: u32 = 4;

const MAX_ENTRIES: usize = 4096;
const MAX_VERTICES: usize = 1 << 20;
const MAX_BONES: usize = 1024;

fn bad(msg: &'static str) -> FormatError {
    FormatError::InvalidDancer(msg)
}

/// One pack entry (payload borrowed from the file).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<'a> {
    /// File offset of the entry header.
    pub offset: usize,
    pub kind: u32,
    pub name: String,
    /// Ten floats of unknown meaning (shapes/skins: 0,1,0,0,0,1,0,0,0,1).
    pub unknown: [f32; 10],
    /// The SQLE object.
    pub payload: &'a [u8],
}

/// Walk all entries. The walk must end exactly at the end of the data.
pub fn entries(bytes: &[u8]) -> FormatResult<Vec<Entry<'_>>> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o < bytes.len() {
        if out.len() >= MAX_ENTRIES {
            return Err(bad("too many pack entries"));
        }
        let mut r = Reader::new(bytes, o);
        let kind = r.u32()?;
        let size = usize::try_from(r.i32()?).map_err(|_| bad("negative entry size"))?;
        let name = sqle::latin1_until_nul(r.take(16)?);
        let mut unknown = [0f32; 10];
        for v in &mut unknown {
            *v = f32::from_bits(r.u32()?);
        }
        let payload = r.take(size)?;
        out.push(Entry {
            offset: o,
            kind,
            name,
            unknown,
            payload,
        });
        let end = r.pos();
        o = end
            .checked_next_multiple_of(ENTRY_ALIGN)
            .ok_or(bad("entry overflow"))?;
        if o > bytes.len() {
            // Padding of the final entry may be omitted; it must be the end.
            if end == bytes.len() {
                break;
            }
            return Err(bad("entry padding overruns file"));
        }
    }
    Ok(out)
}

/// One primitive of a TriStrip code stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Primitive {
    /// Triangle strip (stored with a negative length); winding alternates.
    Strip(Vec<u32>),
    /// Independent triangle list (positive length, multiple of 3).
    List(Vec<u32>),
}

/// A decoded TriStrip shape (object type 0xA0009, version ≤ 2).
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub name: String,
    pub header: Header,
    pub positions: Vec<[f32; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
    pub uvs: Option<Vec<[f32; 2]>>,
    /// Attributes other than 0/1/2: `(id, components)`; data skipped.
    pub other_attributes: Vec<(u32, u32)>,
    pub primitives: Vec<Primitive>,
    /// Trailing word (version ≥ 2); 0 in owned data, meaning unknown.
    pub extra: Option<u32>,
}

impl Shape {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Triangle count as the file's comment counts it: degenerate strip
    /// triangles included.
    pub fn stored_triangle_count(&self) -> usize {
        self.primitives
            .iter()
            .map(|p| match p {
                Primitive::Strip(i) => i.len() - 2,
                Primitive::List(i) => i.len() / 3,
            })
            .sum()
    }

    /// Independent triangles, strips unrolled with alternating winding
    /// (odd triangles swap their first two indices so every triangle keeps
    /// the strip's facing) and degenerate triangles dropped.
    pub fn triangles(&self) -> Vec<[u32; 3]> {
        let mut out = Vec::new();
        let keep = |t: [u32; 3]| t[0] != t[1] && t[1] != t[2] && t[0] != t[2];
        for p in &self.primitives {
            match p {
                Primitive::Strip(idx) => {
                    for (k, w) in idx.windows(3).enumerate() {
                        let t = if k % 2 == 0 {
                            [w[0], w[1], w[2]]
                        } else {
                            [w[1], w[0], w[2]]
                        };
                        if keep(t) {
                            out.push(t);
                        }
                    }
                }
                Primitive::List(idx) => {
                    out.extend(idx.as_chunks::<3>().0.iter().copied().filter(|t| keep(*t)));
                }
            }
        }
        out
    }

    /// Flat triangle index list (see [`Self::triangles`]).
    pub fn triangle_indices(&self) -> Vec<u32> {
        self.triangles().into_iter().flatten().collect()
    }

    /// Axis-aligned bounds of the bind-pose positions.
    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        bounds(&self.positions)
    }
}

/// Axis-aligned bounds of a point set.
pub fn bounds(points: &[[f32; 3]]) -> Option<([f32; 3], [f32; 3])> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(mut lo, mut hi), p| {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
        (lo, hi)
    }))
}

fn vec3s(v: Vec<f32>) -> Vec<[f32; 3]> {
    v.as_chunks::<3>().0.to_vec()
}

/// Parse a TriStrip SQLE object.
pub fn parse_shape(name: &str, obj: &[u8]) -> FormatResult<Shape> {
    let header = sqle::parse_header(obj)?;
    if header.object_type != object_type::TRISTRIP {
        return Err(bad("object is not a TriStrip shape"));
    }
    if header.version > 2 {
        return Err(FormatError::UnsupportedVersion(header.version));
    }
    let mut r = Reader::new(obj, HEADER_SIZE);
    let nv = r.count(MAX_VERTICES, 0)?;
    let na = r.count(16, 8)?;
    let (mut positions, mut normals, mut uvs, mut other) = (None, None, None, Vec::new());
    for _ in 0..na {
        let id = r.u32()?;
        let comps = r.count(16, 0)?;
        let n = nv.checked_mul(comps).ok_or(bad("attribute overflow"))?;
        let data = r.f32s(n)?;
        let dup = || bad("duplicate or malformed shape attribute");
        match (id, comps) {
            (0, 3) if positions.is_none() => positions = Some(vec3s(data)),
            (1, 3) if normals.is_none() => normals = Some(vec3s(data)),
            (2, 2) if uvs.is_none() => uvs = Some(data.as_chunks::<2>().0.to_vec()),
            (0..=2, _) => return Err(dup()),
            _ => other.push((id, comps as u32)),
        }
    }
    let positions = positions.ok_or(bad("shape has no position attribute"))?;
    let code_count = r.count(MAX_VERTICES * 4, 4)?;
    let codes = r.u32s(code_count)?;
    let extra = if header.version >= 2 {
        Some(r.u32()?)
    } else {
        None
    };
    if r.remaining() != 0 {
        return Err(bad("trailing bytes after TriStrip shape"));
    }
    let mut it = codes.iter().map(|&c| c as i32);
    let prim_count = usize::try_from(it.next().ok_or(bad("empty code stream"))?)
        .map_err(|_| bad("negative primitive count"))?;
    if prim_count > code_count {
        return Err(bad("primitive count exceeds code stream"));
    }
    let mut primitives = Vec::with_capacity(prim_count);
    for _ in 0..prim_count {
        let n = it.next().ok_or(bad("code stream ends mid-primitive"))?;
        let len = n.unsigned_abs() as usize;
        let mut idx = Vec::with_capacity(len.min(code_count));
        for _ in 0..len {
            let v = it.next().ok_or(bad("code stream ends mid-primitive"))?;
            if v < 0 || v as usize >= nv {
                return Err(bad("vertex index out of range"));
            }
            idx.push(v as u32);
        }
        primitives.push(match n {
            n if n < 0 && len >= 3 => Primitive::Strip(idx),
            n if n > 0 && len.is_multiple_of(3) => Primitive::List(idx),
            _ => return Err(bad("malformed primitive length")),
        });
    }
    if it.next().is_some() {
        return Err(bad("code stream has unused words"));
    }
    Ok(Shape {
        name: name.to_owned(),
        header,
        positions,
        normals,
        uvs,
        other_attributes: other,
        primitives,
        extra,
    })
}

/// One 64-byte skeleton record.
#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    /// Rest translation relative to the parent (root: to the model).
    pub translation: [f32; 3],
    /// Rest rotation `(x, y, z, w)`.
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    /// Animated channel counts `(nT, nR, nS)`: each 0 or 3 / 0 or 4 / 0 or 3.
    pub channels: [u32; 3],
    /// Words 13–14; zero in owned data, meaning unknown.
    pub unknown: [u32; 2],
    /// Parent index (always lower than this bone's), `None` for a root.
    pub parent: Option<usize>,
}

impl Bone {
    pub fn channel_count(&self) -> usize {
        self.channels.iter().map(|&c| c as usize).sum()
    }
}

/// A skeleton (object type 0xB0001, version `0x10000 | 4`).
#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton {
    pub name: String,
    pub header: Header,
    pub bones: Vec<Bone>,
}

impl Skeleton {
    /// Total animated channels; equals the width of the tracks that
    /// drive this skeleton.
    pub fn channel_count(&self) -> usize {
        self.bones.iter().map(Bone::channel_count).sum()
    }
}

/// Parse a skeleton SQLE object.
pub fn parse_skeleton(name: &str, obj: &[u8]) -> FormatResult<Skeleton> {
    let header = sqle::parse_header(obj)?;
    if header.object_type != object_type::SKELETON {
        return Err(bad("object is not a skeleton"));
    }
    if header.version != sqle::BINARY_VERSION_FLAG | 4 {
        return Err(FormatError::UnsupportedVersion(header.version));
    }
    let mut r = Reader::new(obj, HEADER_SIZE);
    let n = r.count(MAX_BONES, 64)?;
    if n == 0 {
        return Err(bad("skeleton has no bones"));
    }
    let mut bones = Vec::with_capacity(n);
    for i in 0..n {
        let f = r.f32s(10)?;
        let channels = [r.u32()?, r.u32()?, r.u32()?];
        let unknown = [r.u32()?, r.u32()?];
        let parent = r.i32()?;
        if !matches!(channels, [0 | 3, 0 | 4, 0 | 3]) {
            return Err(bad("unexpected bone channel counts"));
        }
        let parent = match parent {
            -1 => None,
            p if p >= 0 && (p as usize) < i => Some(p as usize),
            _ => return Err(bad("bone parent must precede the bone")),
        };
        bones.push(Bone {
            translation: [f[0], f[1], f[2]],
            rotation: [f[3], f[4], f[5], f[6]],
            scale: [f[7], f[8], f[9]],
            channels,
            unknown,
            parent,
        });
    }
    if r.remaining() != 0 {
        return Err(bad("trailing bytes after skeleton"));
    }
    Ok(Skeleton {
        name: name.to_owned(),
        header,
        bones,
    })
}

/// One skin cluster: a bone and the vertices it moves.
#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    pub bone: u32,
    pub vertices: Vec<u32>,
    pub weights: Vec<f32>,
}

/// A skin (object type 0x150001, version `0x10000 | 2`).
#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    pub name: String,
    pub header: Header,
    /// Stored size hint; not the shape's vertex count.
    pub id_max: i32,
    pub clusters: Vec<Cluster>,
}

/// One weighted bone influence on a vertex.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Influence {
    pub bone: u16,
    pub weight: f32,
}

/// Tolerance on per-vertex weight sums.
pub const WEIGHT_SUM_TOLERANCE: f32 = 1e-3;

impl Skin {
    /// Per-vertex influences for a shape of `vertex_count` vertices and a
    /// skeleton of `bone_count` bones. Every vertex must be covered and
    /// its weights must sum to 1 (±[`WEIGHT_SUM_TOLERANCE`]).
    pub fn influences(
        &self,
        vertex_count: usize,
        bone_count: usize,
    ) -> FormatResult<Vec<Vec<Influence>>> {
        let mut out = vec![Vec::new(); vertex_count];
        for c in &self.clusters {
            if c.bone as usize >= bone_count || c.bone > u32::from(u16::MAX) {
                return Err(bad("skin cluster bone out of range"));
            }
            for (&v, &w) in c.vertices.iter().zip(&c.weights) {
                let slot = out
                    .get_mut(v as usize)
                    .ok_or(bad("skin vertex index out of range"))?;
                if !(0.0..=1.0 + WEIGHT_SUM_TOLERANCE).contains(&w) {
                    return Err(bad("skin weight out of range"));
                }
                slot.push(Influence {
                    bone: c.bone as u16,
                    weight: w,
                });
            }
        }
        for inf in &out {
            let sum: f32 = inf.iter().map(|i| i.weight).sum();
            if (sum - 1.0).abs() > WEIGHT_SUM_TOLERANCE {
                return Err(bad("vertex weights do not sum to one"));
            }
        }
        Ok(out)
    }
}

/// Parse a skin SQLE object.
pub fn parse_skin(name: &str, obj: &[u8]) -> FormatResult<Skin> {
    let header = sqle::parse_header(obj)?;
    if header.object_type != object_type::SKIN {
        return Err(bad("object is not a skin"));
    }
    if header.version != sqle::BINARY_VERSION_FLAG | 2 {
        return Err(FormatError::UnsupportedVersion(header.version));
    }
    let mut r = Reader::new(obj, HEADER_SIZE);
    let n = r.count(MAX_BONES * 16, 8)?;
    let id_max = r.i32()?;
    let mut clusters = Vec::with_capacity(n);
    for _ in 0..n {
        let bone = u32::try_from(r.i32()?).map_err(|_| bad("negative cluster bone"))?;
        let count = r.count(MAX_VERTICES, 8)?;
        let vertices = r.u32s(count)?;
        let weights = r.f32s(count)?;
        clusters.push(Cluster {
            bone,
            vertices,
            weights,
        });
    }
    if r.remaining() != 0 {
        return Err(bad("trailing bytes after skin"));
    }
    Ok(Skin {
        name: name.to_owned(),
        header,
        id_max,
        clusters,
    })
}

/// A whole pack: shapes, the skeleton and the skins, with skin `i`
/// validated against shape `i`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub name: String,
    pub shapes: Vec<Shape>,
    pub skeleton: Skeleton,
    pub skins: Vec<Skin>,
    /// `influences[i][v]`: influences of vertex `v` of shape `i`.
    pub influences: Vec<Vec<Vec<Influence>>>,
}

/// Parse and cross-validate a DMP pack.
pub fn parse_pack(bytes: &[u8]) -> FormatResult<Pack> {
    let mut shapes = Vec::new();
    let mut skeleton = None;
    let mut skins = Vec::new();
    let mut name = String::new();
    for e in entries(bytes)? {
        if name.is_empty() {
            name.clone_from(&e.name);
        }
        match e.kind {
            KIND_SHAPE => {
                if skeleton.is_some() {
                    return Err(bad("shape entry after the skeleton"));
                }
                shapes.push(parse_shape(&e.name, e.payload)?)
            }
            KIND_SKELETON => {
                if skeleton.is_some() {
                    return Err(bad("more than one skeleton"));
                }
                skeleton = Some(parse_skeleton(&e.name, e.payload)?)
            }
            KIND_SKIN => {
                if skeleton.is_none() {
                    return Err(bad("skin entry before the skeleton"));
                }
                skins.push(parse_skin(&e.name, e.payload)?)
            }
            _ => return Err(bad("unknown pack entry kind")),
        }
    }
    let skeleton = skeleton.ok_or(bad("pack has no skeleton"))?;
    if skins.len() != shapes.len() {
        return Err(bad("skin count differs from shape count"));
    }
    let influences = shapes
        .iter()
        .zip(&skins)
        .map(|(s, k)| k.influences(s.vertex_count(), skeleton.bones.len()))
        .collect::<FormatResult<_>>()?;
    Ok(Pack {
        name,
        shapes,
        skeleton,
        skins,
        influences,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sqle::tests::header;

    fn push(b: &mut Vec<u8>, w: impl IntoIterator<Item = u32>) {
        for v in w {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    fn f(v: f32) -> u32 {
        v.to_bits()
    }

    /// A quad + one extra triangle: 5 vertices.
    pub(crate) fn shape_obj() -> Vec<u8> {
        let mut b = header(object_type::TRISTRIP, 2, "SHAPE: TriStrip ver.2, 4 tris");
        push(&mut b, [5, 3]);
        push(&mut b, [0, 3]);
        let pos = [
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 1., 0.],
            [1., 1., 0.],
            [2., 2., 0.],
        ];
        push(&mut b, pos.iter().flatten().map(|v| f(*v)));
        push(&mut b, [1, 3]);
        push(&mut b, (0..5).flat_map(|_| [f(0.), f(0.), f(1.)]));
        push(&mut b, [2, 2]);
        push(&mut b, (0..10).map(|i| f(i as f32 / 10.)));
        // 2 primitives: strip [0 1 2 3 3] (3 stored tris, 1 degenerate),
        // list [1 3 4].
        let codes: [i32; 11] = [2, -5, 0, 1, 2, 3, 3, 3, 1, 3, 4];
        push(&mut b, [codes.len() as u32]);
        push(&mut b, codes.map(|c| c as u32));
        push(&mut b, [0]);
        b
    }

    /// Two bones: root (3,4,0) and child (0,4,0).
    pub(crate) fn skeleton_obj() -> Vec<u8> {
        let mut b = header(object_type::SKELETON, 0x10004, "SKELETON");
        push(&mut b, [2]);
        for (t, ch, parent) in [
            ([0., 1., 0.], [3, 4, 0], -1i32),
            ([0., 1., 0.], [0, 4, 0], 0),
        ] {
            push(&mut b, t.map(f));
            push(&mut b, [0., 0., 0., 1.].map(f));
            push(&mut b, [1., 1., 1.].map(f));
            push(&mut b, ch);
            push(&mut b, [0, 0, parent as u32]);
        }
        b
    }

    /// Vertices 0,1 on bone 0; 2,3 split 50/50; 4 on bone 1.
    pub(crate) fn skin_obj() -> Vec<u8> {
        let mut b = header(object_type::SKIN, 0x10002, "SKIN");
        push(&mut b, [2, 9]);
        push(&mut b, [0, 4, 0, 1, 2, 3]);
        push(&mut b, [1., 1., 0.5, 0.5].map(f));
        push(&mut b, [1, 3, 2, 3, 4]);
        push(&mut b, [0.5, 0.5, 1.].map(f));
        b
    }

    fn entry(kind: u32, obj: &[u8], out: &mut Vec<u8>) {
        push(out, [kind, obj.len() as u32]);
        let mut name = [0u8; 16];
        name[..4].copy_from_slice(b"Test");
        out.extend_from_slice(&name);
        push(out, [0., 1., 0., 0., 0., 1., 0., 0., 0., 1.].map(f));
        out.extend_from_slice(obj);
        while !out.len().is_multiple_of(16) {
            out.push(0);
        }
    }

    pub(crate) fn pack_bytes() -> Vec<u8> {
        let mut b = Vec::new();
        entry(KIND_SHAPE, &shape_obj(), &mut b);
        entry(KIND_SKELETON, &skeleton_obj(), &mut b);
        entry(KIND_SKIN, &skin_obj(), &mut b);
        b
    }

    #[test]
    fn tristrip_unrolls_with_alternating_winding() {
        let s = parse_shape("x", &shape_obj()).unwrap();
        assert_eq!(s.vertex_count(), 5);
        assert_eq!(s.stored_triangle_count(), 4);
        assert_eq!(s.header.comment_triangle_count(), Some(4));
        assert_eq!(s.triangles(), vec![[0, 1, 2], [2, 1, 3], [1, 3, 4]]);
        assert_eq!(s.uvs.as_ref().unwrap()[4], [0.8, 0.9]);
        assert_eq!(s.normals.as_ref().unwrap()[0], [0., 0., 1.]);
        assert_eq!(s.extra, Some(0));
        assert_eq!(s.bounds(), Some(([0., 0., 0.], [2., 2., 0.])));
    }

    #[test]
    fn shape_rejects_bad_indices_and_truncation() {
        let b = shape_obj();
        for n in 0..b.len() {
            assert!(parse_shape("x", &b[..n]).is_err(), "prefix {n}");
        }
        let n = b.len();
        let mut extra = b.clone();
        extra.push(0);
        assert!(parse_shape("x", &extra).is_err());
        let set = |idx_from_end: usize, v: u32| {
            let mut c = b.clone();
            let at = n - 4 * idx_from_end;
            c[at..at + 4].copy_from_slice(&v.to_le_bytes());
            c
        };
        assert!(parse_shape("x", &set(2, 5)).is_err()); // index == nv
        assert!(parse_shape("x", &set(2, u32::MAX)).is_err()); // negative
        assert!(parse_shape("x", &set(5, 2)).is_err()); // list of 2
        assert!(parse_shape("x", &set(12, 3)).is_err()); // 3 prims
        assert!(parse_shape("x", &set(12, 1)).is_err()); // unused codes
        let mut v3 = b.clone();
        v3[12] = 3;
        assert!(parse_shape("x", &v3).is_err());
    }

    #[test]
    fn skeleton_reads_records_and_validates_parents() {
        let s = parse_skeleton("x", &skeleton_obj()).unwrap();
        assert_eq!(s.bones.len(), 2);
        assert_eq!(s.channel_count(), 11);
        assert_eq!(s.bones[1].parent, Some(0));
        let b = skeleton_obj();
        for n in 0..b.len() {
            assert!(parse_skeleton("x", &b[..n]).is_err());
        }
        let n = b.len();
        let mut c = b.clone();
        c[n - 4..].copy_from_slice(&1u32.to_le_bytes()); // self parent
        assert!(parse_skeleton("x", &c).is_err());
        let mut c = b.clone();
        c[n - 16..n - 12].copy_from_slice(&2u32.to_le_bytes()); // nT=2
        assert!(parse_skeleton("x", &c).is_err());
        let mut c = b;
        c[12] = 4;
        c[14] = 0; // version 4 without the binary flag
        assert!(parse_skeleton("x", &c).is_err());
    }

    #[test]
    fn skin_influences_validate_sums_and_ranges() {
        let k = parse_skin("x", &skin_obj()).unwrap();
        let inf = k.influences(5, 2).unwrap();
        assert_eq!(inf[2].len(), 2);
        assert_eq!(
            inf[4],
            vec![Influence {
                bone: 1,
                weight: 1.
            }]
        );
        assert!(k.influences(4, 2).is_err()); // vertex 4 out of range
        assert!(k.influences(6, 2).is_err()); // vertex 5 uncovered
        assert!(k.influences(5, 1).is_err()); // bone 1 out of range
        let mut c = skin_obj();
        let n = c.len();
        c[n - 4..].copy_from_slice(&0.7f32.to_bits().to_le_bytes());
        assert!(parse_skin("x", &c).unwrap().influences(5, 2).is_err());
        let b = skin_obj();
        for n in 0..b.len() {
            assert!(parse_skin("x", &b[..n]).is_err());
        }
    }

    #[test]
    fn pack_walk_pairs_skins_with_shapes() {
        let b = pack_bytes();
        let e = entries(&b).unwrap();
        assert_eq!(e.iter().map(|e| e.kind).collect::<Vec<_>>(), [4, 3, 2]);
        assert_eq!(e[0].name, "Test");
        let p = parse_pack(&b).unwrap();
        assert_eq!(p.shapes.len(), 1);
        assert_eq!(p.influences[0].len(), 5);
        // Truncation anywhere fails; so does a reordered or unknown entry.
        for n in 1..b.len() {
            assert!(parse_pack(&b[..n]).is_err(), "prefix {n}");
        }
        let mut c = b.clone();
        c[0] = 9;
        assert!(parse_pack(&c).is_err());
        let mut d = Vec::new();
        entry(KIND_SKELETON, &skeleton_obj(), &mut d);
        entry(KIND_SHAPE, &shape_obj(), &mut d);
        entry(KIND_SKIN, &skin_obj(), &mut d);
        assert!(parse_pack(&d).is_err());
        let mut big = b;
        big[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(entries(&big).is_err());
    }
}
