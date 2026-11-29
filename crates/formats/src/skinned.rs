//! Type-0x2a character meshes, independently observed in owned Steam data.
//! See docs/research/steam-client-layout.md. Skinning transform convention
//! and packed binding semantics are not assumed by this reader.

use crate::{
    error::{FormatError, FormatResult},
    rom,
};

#[derive(Debug, Clone, PartialEq)]
pub struct SkinVertex {
    pub bindings: [u16; 2],
    pub positions: [[f32; 3]; 2],
    pub normals: [[f32; 3]; 2],
    pub weights: [f32; 2],
    pub influence_count: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub indices: [u16; 3],
    pub uv: Option<[[f32; 2]; 3]>,
    pub texture: Option<[u8; 16]>,
    /// Raw material block following opcode 0x8010, without render semantics.
    pub material: Option<[u8; 44]>,
    /// Raw per-face color for opcode 0x43.
    pub color: Option<[u8; 4]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CharacterMesh {
    pub tag: [u8; 4],
    pub record_offset: usize,
    pub header_words: [u16; 3],
    pub bone_palette: Vec<u16>,
    pub vertices: Vec<SkinVertex>,
    pub faces: Vec<Face>,
    pub trailing_bytes: usize,
}

fn invalid(reason: &'static str) -> FormatError {
    FormatError::InvalidCharacterMesh(reason)
}
fn u16_at(p: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(p[o..o + 2].try_into().unwrap())
}
fn u32_at(p: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(p[o..o + 4].try_into().unwrap())
}
fn floats<const N: usize>(p: &[u8]) -> FormatResult<[f32; N]> {
    let mut out = [0.; N];
    for (v, raw) in out.iter_mut().zip(p.as_chunks::<4>().0) {
        *v = f32::from_le_bytes(*raw);
        if !v.is_finite() {
            return Err(invalid("nonfinite vertex or UV"));
        }
    }
    Ok(out)
}

/// re829: a vertex's position and weights must be finite; a normal that is
/// not (observed: a single-influence vertex of the owned Galka Armor 2 head
/// `ROM/327/61.DAT` stores NaN for all three components) is read as the
/// zero vector, which the posed mesh normalises to zero. The client hands
/// such a normal to its fixed-function lighting unchanged; it carries no
/// usable direction either way. `normals` lists the indices of each normal
/// triple, cleared as a whole.
fn normal_floats<const N: usize>(p: &[u8], normals: &[usize]) -> FormatResult<[f32; N]> {
    let mut out = [0.; N];
    for (v, raw) in out.iter_mut().zip(p.as_chunks::<4>().0) {
        *v = f32::from_le_bytes(*raw);
    }
    if (0..N).any(|i| !normals.contains(&i) && !out[i].is_finite()) {
        return Err(invalid("nonfinite vertex or UV"));
    }
    for triple in normals.chunks(3) {
        if triple.iter().any(|&i| !out[i].is_finite()) {
            for &i in triple {
                out[i] = 0.;
            }
        }
    }
    Ok(out)
}

pub fn parse_record(bytes: &[u8], record: &rom::ChunkHead) -> FormatResult<CharacterMesh> {
    if record.declared & 127 != 0x2a {
        return Err(invalid("record type is not 0x2a"));
    }
    let start = record.payload_at();
    let len = record.region().saturating_sub(16);
    let p = bytes
        .get(start..start.saturating_add(len))
        .ok_or(invalid("record overruns input"))?;
    // Six header bytes plus five 6-byte section entries. Most records pad
    // the header to 64 bytes, but owned 3-vertex dummy weapons (for example
    // HumeF main model 0) place their first section directly at byte 52.
    const SECTION_TABLE_END: u64 = 6 + 5 * 6;
    if (p.len() as u64) < SECTION_TABLE_END {
        return Err(invalid("missing section header"));
    }
    let mut sections = [(0usize, 0usize); 5];
    for (i, s) in sections.iter_mut().enumerate() {
        let o = 6 + i * 6;
        let at = u64::from(u32_at(p, o)) * 2;
        let count = u64::from(u16_at(p, o + 4)) * 2;
        if at < SECTION_TABLE_END || at + count > p.len() as u64 {
            return Err(invalid("section outside record"));
        }
        *s = (at as usize, count as usize);
    }
    for pair in sections.windows(2) {
        if pair[0].0 + pair[0].1 != pair[1].0 {
            return Err(invalid("sections do not join"));
        }
    }
    if sections[2].1 != 4 {
        return Err(invalid("unsupported vertex count table"));
    }
    let single = u16_at(p, sections[2].0) as usize;
    let double = u16_at(p, sections[2].0 + 2) as usize;
    // re767: header word 1 bit 0 marks a positions-only record (observed on
    // the gigas `hf_s`/`hf_1` flaps, the treant `hf_1`): its single vertices
    // are three floats with no normal, and the bytes between the section
    // table and the drawing stream carry parameters the reader keeps
    // unread. re779: its blended vertices (observed on NPC model 68,
    // `ROM/3/42.DAT`: 67 single and 24 blended, 1,572 vertex bytes) are
    // the ordinary blended layout without the normals: six interleaved
    // positions and two weights, eight floats.
    let positions_only = u16_at(p, 2) & 1 != 0;
    let (single_size, double_size) = if positions_only { (12, 32) } else { (24, 56) };
    if single + double > 65536
        || sections[3].1 != (single + double) * 4
        || sections[4].1 != single * single_size + double * double_size
    {
        return Err(invalid("vertex section sizes disagree"));
    }
    let bone_palette = p[sections[1].0..sections[1].0 + sections[1].1]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| u16::from_le_bytes(*v))
        .collect();
    let mut vertices = Vec::with_capacity(single + double);
    let mut at = sections[4].0;
    for i in 0..single + double {
        let bind = sections[3].0 + i * 4;
        let bindings = [u16_at(p, bind), u16_at(p, bind + 2)];
        if i < single && positions_only {
            if bindings[1] != 0 {
                return Err(invalid("single vertex has a second binding"));
            }
            let v = floats::<3>(&p[at..at + 12])?;
            at += 12;
            vertices.push(SkinVertex {
                bindings,
                positions: [v, [0.; 3]],
                normals: [[0.; 3]; 2],
                weights: [1., 0.],
                influence_count: 1,
            });
        } else if i < single {
            if bindings[1] != 0 {
                return Err(invalid("single vertex has a second binding"));
            }
            let v = normal_floats::<6>(&p[at..at + 24], &[3, 4, 5])?;
            at += 24;
            vertices.push(SkinVertex {
                bindings,
                positions: [v[..3].try_into().unwrap(), [0.; 3]],
                normals: [v[3..].try_into().unwrap(), [0.; 3]],
                weights: [1., 0.],
                influence_count: 1,
            });
        } else if positions_only {
            let v = floats::<8>(&p[at..at + 32])?;
            at += 32;
            if !(0. ..=1.).contains(&v[6])
                || !(0. ..=1.).contains(&v[7])
                || (v[6] + v[7] - 1.).abs() > 0.0001
            {
                return Err(invalid("invalid blend weights"));
            }
            vertices.push(SkinVertex {
                bindings,
                positions: [[v[0], v[2], v[4]], [v[1], v[3], v[5]]],
                normals: [[0.; 3]; 2],
                weights: [v[6], v[7]],
                influence_count: 2,
            });
        } else {
            let v = normal_floats::<14>(&p[at..at + 56], &[8, 10, 12, 9, 11, 13])?;
            at += 56;
            if !(0. ..=1.).contains(&v[6])
                || !(0. ..=1.).contains(&v[7])
                || (v[6] + v[7] - 1.).abs() > 0.0001
            {
                return Err(invalid("invalid blend weights"));
            }
            vertices.push(SkinVertex {
                bindings,
                positions: [[v[0], v[2], v[4]], [v[1], v[3], v[5]]],
                normals: [[v[8], v[10], v[12]], [v[9], v[11], v[13]]],
                weights: [v[6], v[7]],
                influence_count: 2,
            });
        }
    }
    let mut faces = Vec::new();
    let mut texture = None;
    let mut material = None;
    let mut cur = sections[0].0;
    let end = cur + sections[0].1;
    let mut terminated = false;
    while cur < end {
        let op = u16_at(p, cur);
        cur += 2;
        let mut take = |n: usize| -> FormatResult<&[u8]> {
            if n > end - cur {
                return Err(invalid("drawing command overruns section"));
            }
            let s = &p[cur..cur + n];
            cur += n;
            Ok(s)
        };
        match op {
            0x8010 => material = Some(take(44)?.try_into().unwrap()),
            0x8000 => texture = Some(take(16)?.try_into().unwrap()),
            0x54 | 0x43 => {
                let count = u16::from_le_bytes(take(2)?.try_into().unwrap());
                for _ in 0..count {
                    let raw = take(if op == 0x54 { 30 } else { 10 })?;
                    let indices = [u16_at(raw, 0), u16_at(raw, 2), u16_at(raw, 4)];
                    if indices.iter().any(|v| *v as usize >= vertices.len()) {
                        return Err(invalid("face index outside vertices"));
                    }
                    let uv = if op == 0x54 {
                        let v = floats::<6>(&raw[6..])?;
                        Some([[v[0], v[1]], [v[2], v[3]], [v[4], v[5]]])
                    } else {
                        None
                    };
                    faces.push(Face {
                        indices,
                        uv,
                        texture,
                        material,
                        color: if op == 0x43 {
                            Some(raw[6..10].try_into().unwrap())
                        } else {
                            None
                        },
                    });
                }
            }
            0x5453 => {
                let count = u16::from_le_bytes(take(2)?.try_into().unwrap());
                if count == 0 {
                    return Err(invalid("empty triangle strip"));
                }
                let raw = take(30)?;
                let mut indices = [u16_at(raw, 0), u16_at(raw, 2), u16_at(raw, 4)];
                let v = floats::<6>(&raw[6..])?;
                let mut uv = [[v[0], v[1]], [v[2], v[3]], [v[4], v[5]]];
                for i in 0..count {
                    if i != 0 {
                        let raw = take(10)?;
                        let v = floats::<2>(&raw[2..])?;
                        indices = [indices[1], indices[2], u16_at(raw, 0)];
                        uv = [uv[1], uv[2], v];
                    }
                    if indices.iter().any(|v| *v as usize >= vertices.len()) {
                        return Err(invalid("strip index outside vertices"));
                    }
                    let mut face = Face {
                        indices,
                        uv: Some(uv),
                        texture,
                        material,
                        color: None,
                    };
                    // Conventional alternating strip order; source-facing orientation
                    // still requires a rendered pose check.
                    if i % 2 == 1 {
                        face.indices.swap(0, 1);
                        face.uv.as_mut().unwrap().swap(0, 1);
                    }
                    faces.push(face);
                }
            }
            // re767: a colored triangle strip (observed in the treant
            // `ROM/172/72.DAT` mesh): the initial triangle as 0x43 (three
            // indices and four color bytes), then one index per additional
            // triangle, the color held.
            0x4353 => {
                let count = u16::from_le_bytes(take(2)?.try_into().unwrap());
                if count == 0 {
                    return Err(invalid("empty triangle strip"));
                }
                let raw = take(10)?;
                let mut indices = [u16_at(raw, 0), u16_at(raw, 2), u16_at(raw, 4)];
                let color: [u8; 4] = raw[6..10].try_into().unwrap();
                for i in 0..count {
                    if i != 0 {
                        let raw = take(2)?;
                        indices = [indices[1], indices[2], u16_at(raw, 0)];
                    }
                    if indices.iter().any(|v| *v as usize >= vertices.len()) {
                        return Err(invalid("strip index outside vertices"));
                    }
                    let mut face = Face {
                        indices,
                        uv: None,
                        texture,
                        material,
                        color: Some(color),
                    };
                    if i % 2 == 1 {
                        face.indices.swap(0, 1);
                    }
                    faces.push(face);
                }
            }
            0xffff => {
                if cur != end {
                    return Err(invalid("data after drawing terminator"));
                }
                terminated = true;
            }
            _ => return Err(invalid("unsupported drawing opcode")),
        }
    }
    if !terminated {
        return Err(invalid("missing drawing terminator"));
    }
    if positions_only {
        derive_normals(&mut vertices, &faces);
    }
    Ok(CharacterMesh {
        tag: record.tag,
        record_offset: record.offset,
        header_words: [u16_at(p, 0), u16_at(p, 2), u16_at(p, 4)],
        bone_palette,
        vertices,
        faces,
        trailing_bytes: p.len() - at,
    })
}

/// re767: normals for a positions-only record, derived (not read): each
/// vertex takes the area-weighted sum of its faces' normals over the
/// stored positions, preferring faces whose corners share its binding
/// (one local frame); a vertex on no face points along -y (up in the
/// file's frame).
fn derive_normals(vertices: &mut [SkinVertex], faces: &[Face]) {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let mut same = vec![[0f32; 3]; vertices.len()];
    let mut any = vec![[0f32; 3]; vertices.len()];
    for f in faces {
        let [a, b, c] = f.indices.map(usize::from);
        let (pa, pb, pc) = (
            vertices[a].positions[0],
            vertices[b].positions[0],
            vertices[c].positions[0],
        );
        let (u, v) = (sub(pb, pa), sub(pc, pa));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let shared = vertices[a].bindings[0] == vertices[b].bindings[0]
            && vertices[a].bindings[0] == vertices[c].bindings[0];
        for i in [a, b, c] {
            for k in 0..3 {
                any[i][k] += n[k];
                if shared {
                    same[i][k] += n[k];
                }
            }
        }
    }
    for (i, vertex) in vertices.iter_mut().enumerate() {
        let length = |n: [f32; 3]| (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = [same[i], any[i]]
            .into_iter()
            .find(|n| length(*n) > 1e-12)
            .map_or([0., -1., 0.], |n| {
                let l = length(n);
                [n[0] / l, n[1] / l, n[2] / l]
            });
        vertex.normals[0] = n;
        // re779: a blended vertex's second frame takes the same derived
        // normal (its faces are measured in the first binding's frame).
        if vertex.influence_count == 2 {
            vertex.normals[1] = n;
        }
    }
}

pub fn collect(bytes: &[u8]) -> FormatResult<Vec<CharacterMesh>> {
    rom::walk_chunks(bytes)?
        .iter()
        .filter(|r| r.declared & 127 == 0x2a)
        .map(|r| parse_record(bytes, r))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Vec<u8>, rom::ChunkHead) {
        let mut p = vec![0u8; 64];
        let mut sections = Vec::new();
        let start = p.len();
        p.extend_from_slice(&0x8010u16.to_le_bytes());
        p.extend_from_slice(&[128u8; 44]);
        p.extend_from_slice(&0x8000u16.to_le_bytes());
        p.extend_from_slice(b"test texture    ");
        let triangle = |p: &mut Vec<u8>| {
            for id in [0u16, 1, 2] {
                p.extend_from_slice(&id.to_le_bytes());
            }
            for uv in [0f32, 0., 1., 0., 0., 1.] {
                p.extend_from_slice(&uv.to_le_bytes());
            }
        };
        p.extend_from_slice(&0x54u16.to_le_bytes());
        p.extend_from_slice(&1u16.to_le_bytes());
        triangle(&mut p);
        p.extend_from_slice(&0x5453u16.to_le_bytes());
        p.extend_from_slice(&2u16.to_le_bytes());
        triangle(&mut p);
        p.extend_from_slice(&0u16.to_le_bytes());
        for v in [1f32, 1.] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        p.extend_from_slice(&0x43u16.to_le_bytes());
        p.extend_from_slice(&1u16.to_le_bytes());
        for id in [0u16, 1, 2] {
            p.extend_from_slice(&id.to_le_bytes());
        }
        p.extend_from_slice(&[1, 2, 3, 4]);
        p.extend_from_slice(&0xffffu16.to_le_bytes());
        sections.push((start, p.len() - start));
        let start = p.len();
        for id in [25u16, 26] {
            p.extend_from_slice(&id.to_le_bytes());
        }
        sections.push((start, p.len() - start));
        let start = p.len();
        for count in [2u16, 1] {
            p.extend_from_slice(&count.to_le_bytes());
        }
        sections.push((start, p.len() - start));
        let start = p.len();
        for raw in [0xc000u16, 0, 0xc081, 0, 0xc000, 0xc081] {
            p.extend_from_slice(&raw.to_le_bytes());
        }
        sections.push((start, p.len() - start));
        let start = p.len();
        for _ in 0..2 {
            for f in [1f32, 2., 3., 0., 1., 0.] {
                p.extend_from_slice(&f.to_le_bytes());
            }
        }
        for f in [
            1f32, 2., 3., 4., 5., 6., 0.4, 0.6, 7., 8., 9., 10., 11., 12.,
        ] {
            p.extend_from_slice(&f.to_le_bytes());
        }
        sections.push((start, p.len() - start));
        for (i, (at, len)) in sections.into_iter().enumerate() {
            let o = 6 + i * 6;
            p[o..o + 4].copy_from_slice(&((at / 2) as u32).to_le_bytes());
            p[o + 4..o + 6].copy_from_slice(&((len / 2) as u16).to_le_bytes());
        }
        p.resize(p.len().next_multiple_of(16), 0);
        let mut b = vec![0; 16];
        b.extend(p);
        let declared = ((b.len() as u32) << 3) | 0x2a;
        (
            b,
            rom::ChunkHead {
                offset: 0,
                tag: *b"test",
                declared,
            },
        )
    }

    /// re829: a nonfinite normal reads as zero (whole triple), a nonfinite
    /// position or weight is still refused.
    #[test]
    fn nonfinite_normals_read_as_zero_but_positions_stay_strict() {
        let bytes = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<_>>();
        let single = bytes(&[0.1, -0.2, 0.3, f32::NAN, f32::NAN, f32::NAN]);
        assert_eq!(
            normal_floats::<6>(&single, &[3, 4, 5]).unwrap(),
            [0.1, -0.2, 0.3, 0., 0., 0.]
        );
        let partial = bytes(&[0.1, -0.2, 0.3, 1., f32::INFINITY, 0.]);
        assert_eq!(
            normal_floats::<6>(&partial, &[3, 4, 5]).unwrap(),
            [0.1, -0.2, 0.3, 0., 0., 0.]
        );
        let bad_position = bytes(&[f32::NAN, -0.2, 0.3, 0., 1., 0.]);
        assert!(normal_floats::<6>(&bad_position, &[3, 4, 5]).is_err());
        let mut blended = [0f32; 14];
        blended[6] = 1.;
        blended[8] = f32::NAN;
        blended[9] = 1.;
        let v = normal_floats::<14>(&bytes(&blended), &[8, 10, 12, 9, 11, 13]).unwrap();
        assert_eq!((v[8], v[10], v[12]), (0., 0., 0.));
        assert_eq!(v[9], 1., "the other influence's normal is kept");
        blended[6] = f32::NAN;
        assert!(normal_floats::<14>(&bytes(&blended), &[8, 10, 12, 9, 11, 13]).is_err());
    }

    #[test]
    fn reads_blended_vertices_and_all_observed_commands() {
        let (b, r) = fixture();
        let m = parse_record(&b, &r).unwrap();
        assert_eq!(m.bone_palette, [25, 26]);
        assert_eq!(m.vertices.len(), 3);
        assert_eq!(m.vertices[2].positions, [[1., 3., 5.], [2., 4., 6.]]);
        assert_eq!(m.vertices[2].normals, [[7., 9., 11.], [8., 10., 12.]]);
        assert_eq!(m.vertices[2].weights, [0.4, 0.6]);
        assert_eq!(m.faces.len(), 4);
        assert_eq!(m.faces[2].indices, [2, 1, 0]);
        assert_eq!(m.faces[2].uv, Some([[0., 1.], [1., 0.], [1., 1.]]));
        assert_eq!(m.faces[3].color, Some([1, 2, 3, 4]));
        assert!(m.faces[3].uv.is_none());
        assert_eq!(m.faces[0].texture, Some(*b"test texture    "));
    }

    /// re767: a record of `header` words whose sections are `sections`
    /// (drawing stream, palette, counts, bindings, vertices), the drawing
    /// stream starting at byte `first`.
    fn record(header: [u16; 3], first: usize, sections: [Vec<u8>; 5]) -> (Vec<u8>, rom::ChunkHead) {
        let mut p = vec![0u8; first];
        for (i, w) in header.iter().enumerate() {
            p[i * 2..i * 2 + 2].copy_from_slice(&w.to_le_bytes());
        }
        let mut at = Vec::new();
        for bytes in sections {
            at.push((p.len(), bytes.len()));
            p.extend(bytes);
        }
        for (i, (o, len)) in at.into_iter().enumerate() {
            let e = 6 + i * 6;
            p[e..e + 4].copy_from_slice(&((o / 2) as u32).to_le_bytes());
            p[e + 4..e + 6].copy_from_slice(&((len / 2) as u16).to_le_bytes());
        }
        p.resize(p.len().next_multiple_of(16), 0);
        let mut b = vec![0; 16];
        b.extend(p);
        let declared = ((b.len() as u32) << 3) | 0x2a;
        (
            b,
            rom::ChunkHead {
                offset: 0,
                tag: *b"hf_s",
                declared,
            },
        )
    }

    /// re767: header word 1 bit 0 marks a positions-only record (the gigas
    /// flaps): three floats per single vertex, normals derived from the
    /// faces; re779: blended vertices are eight floats there. A colored strip (0x4353)
    /// expands like a UV strip with one color.
    #[test]
    fn reads_positions_only_records_and_colored_strips() {
        let words = |w: &[u16]| w.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let mut draw = words(&[0x4353, 2, 0, 1, 2]);
        draw.extend([9, 8, 7, 6]);
        draw.extend(words(&[3, 0xffff]));
        let positions: Vec<u8> = [[0f32, 0., 0.], [1., 0., 0.], [0., 0., 1.], [1., 0., 1.]]
            .iter()
            .flatten()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let sections = |double: u16, vertices: Vec<u8>| {
            [
                draw.clone(),
                words(&[7]),
                words(&[4 - double, double]),
                words(&[0xc000, 0, 0xc000, 0, 0xc000, 0, 0xc000, 0]),
                vertices,
            ]
        };
        let (b, r) = record([0, 1, 0], 82, sections(0, positions.clone()));
        let m = parse_record(&b, &r).unwrap();
        assert_eq!(m.vertices.len(), 4);
        assert_eq!(m.vertices[3].positions[0], [1., 0., 1.]);
        assert_eq!(m.faces.len(), 2);
        assert_eq!(m.faces[0].indices, [0, 1, 2]);
        assert_eq!(m.faces[1].indices, [2, 1, 3]);
        assert!(m
            .faces
            .iter()
            .all(|f| f.color == Some([9, 8, 7, 6]) && f.uv.is_none()));
        // The plane's faces point along -y (cross product of their corners).
        for v in &m.vertices {
            assert_eq!(v.normals[0], [0., -1., 0.]);
        }
        // Without the flag the same 12-byte vertices disagree with the counts.
        let (b, r) = record([1, 0x80, 0], 64, sections(0, positions.clone()));
        assert!(parse_record(&b, &r).is_err());
        // re779: a positions-only record's blended vertex is eight floats
        // (interleaved positions, two weights; no normals).
        let mut blended = positions[..36].to_vec();
        blended.extend(
            [1f32, 1.5, 0., 0., 1., 1.5, 0.25, 0.75]
                .iter()
                .flat_map(|f| f.to_le_bytes()),
        );
        let (b, r) = record([0, 1, 0], 82, sections(1, blended.clone()));
        let m = parse_record(&b, &r).unwrap();
        assert_eq!(m.vertices[3].positions, [[1., 0., 1.], [1.5, 0., 1.5]]);
        assert_eq!(m.vertices[3].weights, [0.25, 0.75]);
        assert_eq!(m.vertices[3].influence_count, 2);
        assert_eq!(m.vertices[3].normals[0], m.vertices[3].normals[1]);
        // The ordinary 56-byte blended layout disagrees with the counts.
        blended.extend([0u8; 24]);
        let (b, r) = record([0, 1, 0], 82, sections(1, blended));
        assert!(parse_record(&b, &r).is_err());
    }

    #[test]
    fn rejects_truncation_bad_sections_indices_weights_and_commands() {
        let (b, r) = fixture();
        for n in 0..b.len() {
            assert!(parse_record(&b[..n], &r).is_err());
        }
        let vertex_start = u32_at(&b, 16 + 30) as usize * 2 + 16;
        for (o, raw) in [
            (16 + 6, u32::MAX.to_le_bytes().to_vec()),
            (16 + 64, 0x1234u16.to_le_bytes().to_vec()),
            (16 + 132, 3u16.to_le_bytes().to_vec()),
            (vertex_start + 48 + 24, 0.8f32.to_le_bytes().to_vec()),
            (vertex_start, f32::NAN.to_le_bytes().to_vec()),
        ] {
            let mut bad = b.clone();
            bad[o..o + raw.len()].copy_from_slice(&raw);
            assert!(parse_record(&bad, &r).is_err(), "offset {o}");
        }
    }
    #[test]
    fn reads_compact_header_dummy_and_rejects_sections_inside_the_table() {
        let build = |first: usize| {
            let mut p = vec![0u8; first];
            p[2] = 0x80;
            let mut sections = Vec::new();
            for bytes in [
                0xffffu16.to_le_bytes().to_vec(),
                0u16.to_le_bytes().to_vec(),
                [3u16.to_le_bytes(), 0u16.to_le_bytes()].concat(),
                vec![0u8; 12],
                vec![0u8; 72],
            ] {
                sections.push((p.len(), bytes.len()));
                p.extend(bytes);
            }
            for (i, (at, len)) in sections.into_iter().enumerate() {
                let o = 6 + i * 6;
                p[o..o + 4].copy_from_slice(&((at / 2) as u32).to_le_bytes());
                p[o + 4..o + 6].copy_from_slice(&((len / 2) as u16).to_le_bytes());
            }
            p.resize(p.len().next_multiple_of(16), 0);
            let mut b = vec![0; 16];
            b.extend(p);
            let declared = ((b.len() as u32) << 3) | 0x2a;
            let r = rom::ChunkHead {
                offset: 0,
                tag: *b"wep0",
                declared,
            };
            parse_record(&b, &r)
        };
        let m = build(36).unwrap();
        assert_eq!(m.vertices.len(), 3);
        assert!(m.faces.is_empty());
        assert!(build(64).is_ok());
        // Section 0 at byte 30 would overlap the section table itself.
        let mut p = vec![0u8; 36];
        p[6..10].copy_from_slice(&15u32.to_le_bytes());
        let mut b = vec![0; 16];
        b.extend(p);
        b.resize(64, 0);
        let r = rom::ChunkHead {
            offset: 0,
            tag: *b"wep0",
            declared: (64 << 3) | 0x2a,
        };
        assert!(parse_record(&b, &r).is_err());
    }

    #[test]
    fn owned_character_mesh_sections_and_faces() {
        let Ok(root) = std::env::var("FFXI_DATA_DIR") else {
            return;
        };
        let mut total = 0;
        let mut tris = 0;
        for dir in 27..33 {
            for entry in
                std::fs::read_dir(std::path::Path::new(&root).join(format!("ROM/{dir}"))).unwrap()
            {
                let p = entry.unwrap().path();
                let b = std::fs::read(&p).unwrap();
                if b.get(4..8) != Some(&[1, 1, 0, 0]) || rom::walk_chunks(&b).is_err() {
                    continue;
                }
                let meshes = collect(&b).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                for m in meshes {
                    total += 1;
                    tris += m.faces.len();
                }
            }
        }
        assert_eq!(total, 789);
        assert_eq!(tris, 91816);
    }
}
