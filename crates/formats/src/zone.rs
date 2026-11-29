//! Top-level section index for modern Steam-client `syst` zone files.
//!
//! This exposes payload spans for every top-level record. Many zone sections
//! share a 16-byte header whose third word is a count and whose fourth word is
//! an as-yet-unexplained companion value. For the geometry-bearing sections
//! (verified on all 44 such sections in the one available zone file) that
//! count is the **triangle count** and a non-indexed triangle list follows,
//! decoded by [`parse_zone_triangle_mesh`].
//!
//! The earlier reading of these sections as a `rows × cols` array of
//! fixed-size cells was an arithmetic coincidence and is retracted: the bytes
//! are 36-byte position/normal/color/UV vertices, not uniform grid cells.

use crate::error::{FormatError, FormatResult};
use crate::io;
use crate::mmb::{self, MmbVertex};
use crate::rom;

/// Byte span of one section in a zone file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneSection {
    pub tag: [u8; 4],
    pub record_offset: usize,
    pub payload_offset: usize,
    pub payload_size: usize,
}

impl ZoneSection {
    pub fn tag_str(&self) -> String {
        String::from_utf8_lossy(&self.tag)
            .trim_end_matches('\0')
            .to_string()
    }
}

/// Indexed sections of one `syst` zone file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneFile {
    pub sections: Vec<ZoneSection>,
}

impl ZoneFile {
    pub fn has_section(&self, tag: &[u8; 4]) -> bool {
        self.sections.iter().any(|section| &section.tag == tag)
    }

    /// The first section with `tag`, if present.
    pub fn section(&self, tag: &[u8; 4]) -> Option<&ZoneSection> {
        self.sections.iter().find(|section| &section.tag == tag)
    }
}

/// Bytes of a geometry-section payload before the vertex stream when flags is
/// not `0x100`: the eight u16 header words plus the two 8-byte name fields.
///
/// The seven header words are `[kind, reserved, flags, rows, cols, aux,
/// reserved2]`. For geometry sections `rows` is the triangle count. The bytes
/// at +14..+30 are two fixed-width labels for `flags == 1` sections and binary
/// data for `flags == 0x100` sections (see [`GridHeader::names`]).
pub const GRID_HEADER_SIZE: usize = 0x10;
/// Byte offset just past the two 8-byte name fields (+14..+30).
pub const GRID_NAMES_END: usize = 0x1e;

/// The 16-byte header shared by zone geometry sections.
///
/// `rows` is the declared triangle count; the accompanying `cols` value is
/// retained but its meaning is not established.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridHeader {
    /// Observed constant `6` across every sampled geometry section.
    pub kind: u16,
    /// Observed `0`.
    pub reserved: u16,
    /// Observed `0x1` for most sections and `0x100` for `coll` and `hi14`.
    pub flags: u16,
    /// Triangle count for geometry sections.
    pub rows: u16,
    /// Companion value of unknown meaning; not used to derive geometry.
    pub cols: u16,
    /// Observed `0` for most sections; `0x2e` for `coll`.
    pub aux: u16,
    /// Observed `0`.
    pub reserved2: u16,
    /// 8 ASCII bytes at payload +14, NUL-padded. 42 of 44 geometry sections in
    /// the one available zone file carry two printable names here and at +22;
    /// `coll` and `hi14` are the exceptions (binary data).
    pub name_a: [u8; 8],
    /// 8 ASCII bytes at payload +22.
    pub name_b: [u8; 8],
}

/// True when all eight bytes are printable ASCII.
fn ascii8(field: &[u8; 8]) -> bool {
    field.iter().all(|b| (0x20..0x7f).contains(b))
}

impl GridHeader {
    /// The two name fields as trimmed strings, or `None` when either field
    /// holds non-ASCII bytes (as `coll` and `hi14` do).
    pub fn names(&self) -> Option<(&str, &str)> {
        if !ascii8(&self.name_a) || !ascii8(&self.name_b) {
            return None;
        }
        // Name fields are padded with spaces (and sometimes a trailing NUL).
        fn trim(f: &[u8; 8]) -> &str {
            let end = f.iter().position(|b| *b == 0).unwrap_or(f.len());
            std::str::from_utf8(&f[..end])
                .unwrap_or_default()
                .trim_end()
        }
        Some((trim(&self.name_a), trim(&self.name_b)))
    }

    /// Parse the header words and the two name fields.
    pub fn parse(payload: &[u8]) -> FormatResult<Self> {
        if payload.len() < GRID_NAMES_END {
            return Err(FormatError::Truncated {
                offset: 0,
                wanted: GRID_NAMES_END,
                had: payload.len(),
            });
        }
        let mut name_a = [0u8; 8];
        name_a.copy_from_slice(&payload[14..22]);
        let mut name_b = [0u8; 8];
        name_b.copy_from_slice(&payload[22..30]);
        Ok(Self {
            kind: io::u16_at(payload, 0)?,
            reserved: io::u16_at(payload, 2)?,
            flags: io::u16_at(payload, 4)?,
            rows: io::u16_at(payload, 6)?,
            cols: io::u16_at(payload, 8)?,
            aux: io::u16_at(payload, 10)?,
            reserved2: io::u16_at(payload, 12)?,
            name_a,
            name_b,
        })
    }
}

/// A non-indexed triangle mesh section embedded in a `syst` zone file.
///
/// Verified on all 44 geometry sections in the single available zone file:
/// `rows` is the triangle count, each triangle has three 36-byte
/// position/normal/color/UV vertices, and the normals are unit length with
/// consistent winding. Flags-1 sections start vertices at +30 (after two
/// 8-byte labels); flags-0x100 sections (`coll`, `hi14`) start at +14.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneTriangleMesh {
    pub tag: [u8; 4],
    pub header: GridHeader,
    pub vertices: Vec<MmbVertex>,
    /// Bytes after the vertex array. Observed as 2-byte padding for most
    /// sections and 10 bytes for 2x2 marker meshes; retained uninterpreted.
    pub trailer: Vec<u8>,
}

impl ZoneTriangleMesh {
    pub fn triangle_count(&self) -> usize {
        self.vertices.len() / 3
    }

    pub fn triangles(&self) -> impl Iterator<Item = [&MmbVertex; 3]> {
        self.vertices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|v| [&v[0], &v[1], &v[2]])
    }
}

/// Decode a mesh-shaped zone section as sequential 36-byte vertices.
///
/// Geometry-bearing flags are observed as `1` (two ASCII labels precede the
/// vertex stream) and `0x100` (binary header data, vertex stream immediately
/// follows the seven u16 header words). The declared `rows` count matches the
/// resulting number of triangles in every tested section; `cols` is retained
/// but not used to infer geometry.
pub fn parse_zone_triangle_mesh(
    bytes: &[u8],
    section: &ZoneSection,
) -> FormatResult<ZoneTriangleMesh> {
    let payload = bytes
        .get(section.payload_offset..section.payload_offset + section.payload_size)
        .ok_or(FormatError::Truncated {
            offset: section.payload_offset as u64,
            wanted: section.payload_size,
            had: bytes.len().saturating_sub(section.payload_offset),
        })?;
    let header = GridHeader::parse(payload)?;
    let vertex_at = match header.flags {
        // Flags 1 sections carry two 8-byte labels before the vertices; the
        // labels may be printable (most sections) or binary (`coll`).
        0x1 => GRID_NAMES_END,
        // Flags 0x100 (`coll`, `hi14`) go straight from the seven header words
        // to the vertex stream; the word at +12 is the first vertex's first
        // two bytes, not a separate header field.
        0x100 => GRID_HEADER_SIZE - 2,
        other => {
            return Err(FormatError::BadChunkRegion {
                offset: section.payload_offset + 4,
                declared: other as u32,
            })
        }
    };
    let vertex_count =
        (header.rows as usize)
            .checked_mul(3)
            .ok_or(FormatError::BadChunkRegion {
                offset: section.payload_offset + 6,
                declared: header.rows as u32,
            })?;
    let vertex_bytes =
        vertex_count
            .checked_mul(mmb::MMB_VERTEX_SIZE_V1)
            .ok_or(FormatError::BadChunkRegion {
                offset: section.payload_offset,
                declared: vertex_count.min(u32::MAX as usize) as u32,
            })?;
    let vertex_end = vertex_at
        .checked_add(vertex_bytes)
        .filter(|end| *end <= payload.len())
        .ok_or(FormatError::Truncated {
            offset: (section.payload_offset + vertex_at) as u64,
            wanted: vertex_bytes,
            had: payload.len().saturating_sub(vertex_at),
        })?;

    let mut vertices = Vec::with_capacity(vertex_count);
    for i in 0..vertex_count {
        vertices.push(mmb::decode_vertex_v1(
            payload,
            vertex_at + i * mmb::MMB_VERTEX_SIZE_V1,
        )?);
    }

    Ok(ZoneTriangleMesh {
        tag: section.tag,
        header,
        vertices,
        trailer: payload[vertex_end..].to_vec(),
    })
}

/// Index top-level section payloads in a `syst` file.
pub fn parse_zone_member(bytes: &[u8]) -> FormatResult<ZoneFile> {
    let (header, _) = rom::parse_head(bytes)?;
    if &header.magic != b"syst" {
        return Err(FormatError::BadMagic {
            expected: "syst zone file".into(),
            found: header.magic_str(),
        });
    }

    let sections = rom::walk_chunks(bytes)?
        .into_iter()
        .map(|chunk| ZoneSection {
            tag: chunk.tag,
            record_offset: chunk.offset,
            payload_offset: chunk.payload_at(),
            payload_size: chunk.region() - rom::RECORD_HEADER_SIZE,
        })
        .collect();
    Ok(ZoneFile { sections })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn syst_fixture() -> Vec<u8> {
        let mut bytes = vec![0; rom::HEADER_SIZE];
        bytes[..4].copy_from_slice(b"syst");
        bytes[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        for (tag, declared) in [
            (b"coll", 0x101u32),
            (b"plig", 0x101u32),
            (b"end\0", 0x80u32),
        ] {
            bytes.extend_from_slice(tag);
            bytes.extend_from_slice(&declared.to_le_bytes());
            bytes.extend_from_slice(&[0; 8]);
            bytes.resize(
                bytes.len() + rom::declared_region(declared) - rom::RECORD_HEADER_SIZE,
                0,
            );
        }
        bytes
    }

    #[test]
    fn indexes_zone_section_spans() {
        let zone = parse_zone_member(&syst_fixture()).unwrap();
        assert!(zone.has_section(b"coll"));
        assert!(zone.has_section(b"plig"));
        assert_eq!(zone.sections[0].record_offset, rom::HEADER_SIZE);
        assert_eq!(zone.sections[0].payload_offset, rom::HEADER_SIZE + 0x10);
        assert_eq!(zone.sections[0].payload_size, 0x10);
    }

    #[test]
    fn rejects_non_zone_container() {
        let mut bytes = syst_fixture();
        bytes[..4].copy_from_slice(b"d_da");
        assert!(matches!(
            parse_zone_member(&bytes),
            Err(FormatError::BadMagic { .. })
        ));
    }

    #[test]
    fn real_zone_exposes_observed_sections() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/0.DAT");
        let bytes = std::fs::read(path).unwrap();
        let zone = parse_zone_member(&bytes).unwrap();
        for tag in [b"coll", b"plig", b"spec", b"test"] {
            assert!(
                zone.has_section(tag),
                "missing {}",
                String::from_utf8_lossy(tag)
            );
        }
    }

    /// Build a geometry-section payload: header, two name fields (flags 1
    /// only), then `triangles` non-indexed triangles of 36-byte vertices.
    fn mesh_fixture(name_a: &[u8; 8], triangles: u16, flags: u16) -> Vec<u8> {
        let vertex_count = triangles as usize * 3;
        let start = if flags == 0x100 {
            GRID_HEADER_SIZE - 2
        } else {
            GRID_NAMES_END
        };
        let mut payload = vec![0u8; start + vertex_count * mmb::MMB_VERTEX_SIZE_V1 + 2];
        payload[0..2].copy_from_slice(&6u16.to_le_bytes()); // kind
        payload[4..6].copy_from_slice(&flags.to_le_bytes());
        payload[6..8].copy_from_slice(&triangles.to_le_bytes()); // rows = triangles
        payload[8..10].copy_from_slice(&triangles.to_le_bytes()); // cols (unused)
        if flags != 0x100 {
            payload[14..22].copy_from_slice(name_a);
            payload[22..30].copy_from_slice(b"second  ");
        }
        let corners = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        for vertex in 0..vertex_count {
            let at = start + vertex * mmb::MMB_VERTEX_SIZE_V1;
            for (i, value) in corners[vertex % 3].iter().enumerate() {
                payload[at + i * 4..at + i * 4 + 4].copy_from_slice(&value.to_le_bytes());
            }
            // Unit normal along +Z.
            for i in 0..3 {
                let value = if i == 2 { 1.0f32 } else { 0.0 };
                payload[at + 12 + i * 4..at + 12 + i * 4 + 4].copy_from_slice(&value.to_le_bytes());
            }
            payload[at + 24..at + 28].copy_from_slice(&0xff80_8080u32.to_le_bytes());
            payload[at + 28..at + 32].copy_from_slice(&0.5f32.to_le_bytes());
            payload[at + 32..at + 36].copy_from_slice(&0.5f32.to_le_bytes());
        }
        payload
    }

    /// Wrap a section payload into a `syst` file with a matching record region.
    fn zone_with_section(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0u8; rom::HEADER_SIZE];
        bytes[..4].copy_from_slice(b"syst");
        bytes[4..8].copy_from_slice(&0x0101u32.to_le_bytes());
        // Region = record header (0x10) + payload, rounded up to alignment.
        let region = (rom::RECORD_HEADER_SIZE + payload.len())
            .next_multiple_of(rom::REGION_ALIGN)
            .max(rom::RECORD_HEADER_SIZE);
        let declared = ((region as u32) << 3) | 7;
        bytes.extend_from_slice(tag);
        bytes.extend_from_slice(&declared.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 8]);
        bytes.extend_from_slice(payload);
        bytes.resize(rom::HEADER_SIZE + region, 0);
        bytes
    }

    #[test]
    fn decodes_triangle_mesh_section() {
        let payload = mesh_fixture(b"hit1    ", 1, 0x1);
        let bytes = zone_with_section(b"hit1", &payload);
        let zone = parse_zone_member(&bytes).unwrap();
        let mesh = parse_zone_triangle_mesh(&bytes, zone.section(b"hit1").unwrap()).unwrap();
        assert_eq!(mesh.header.kind, 6);
        assert_eq!(mesh.header.rows, 1);
        assert_eq!(mesh.header.names(), Some(("hit1", "second")));
        assert_eq!(mesh.triangle_count(), 1);
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.vertices[0].position, [0.0, 0.0, 0.0]);
        assert_eq!(mesh.vertices[1].position, [1.0, 0.0, 0.0]);
        assert_eq!(mesh.vertices[2].position, [0.0, 1.0, 0.0]);
        assert_eq!(mesh.vertices[0].normal, [0.0, 0.0, 1.0]);
        // The enclosing record region is padded to 16 bytes, so the observed
        // trailer includes alignment bytes beyond the stream.
        assert!(mesh.trailer.len() >= 2);
    }

    #[test]
    fn decodes_flags_0x100_mesh_without_names() {
        let payload = mesh_fixture(b"coll    ", 2, 0x100);
        let bytes = zone_with_section(b"coll", &payload);
        let zone = parse_zone_member(&bytes).unwrap();
        let mesh = parse_zone_triangle_mesh(&bytes, zone.section(b"coll").unwrap()).unwrap();
        assert_eq!(mesh.header.flags, 0x100);
        assert_eq!(mesh.header.names(), None);
        assert_eq!(mesh.triangle_count(), 2);
        assert_eq!(mesh.vertices.len(), 6);
    }

    #[test]
    fn mesh_rejects_truncated_vertex_stream() {
        // Header claims 100 triangles but only one is supplied; the region
        // padding cannot satisfy the declared vertex count.
        let mut payload = mesh_fixture(b"hit1    ", 1, 0x1);
        payload[6..8].copy_from_slice(&100u16.to_le_bytes());
        let bytes = zone_with_section(b"hit1", &payload);
        let zone = parse_zone_member(&bytes).unwrap();
        let err = parse_zone_triangle_mesh(&bytes, zone.section(b"hit1").unwrap()).unwrap_err();
        assert!(matches!(err, FormatError::Truncated { .. }));
    }

    #[test]
    fn mesh_rejects_unknown_flags() {
        let mut payload = mesh_fixture(b"hit1    ", 1, 0x1);
        payload[4..6].copy_from_slice(&7u16.to_le_bytes());
        let bytes = zone_with_section(b"hit1", &payload);
        let zone = parse_zone_member(&bytes).unwrap();
        let err = parse_zone_triangle_mesh(&bytes, zone.section(b"hit1").unwrap()).unwrap_err();
        assert!(matches!(err, FormatError::BadChunkRegion { .. }));
    }

    #[test]
    fn header_requires_name_fields_and_detects_ascii() {
        // A payload shorter than the header + name fields cannot be parsed. Checked
        // on the header parser directly, because the record region is always
        // padded up to the 16-byte alignment.
        assert!(matches!(
            GridHeader::parse(&[0u8; 8]),
            Err(FormatError::Truncated { .. })
        ));
        assert!(matches!(
            GridHeader::parse(&[]),
            Err(FormatError::Truncated { .. })
        ));

        // Printable names are exposed; non-ASCII name fields yield None.
        let mut payload = vec![0u8; GRID_NAMES_END];
        payload[14..22].copy_from_slice(b"hit1    ");
        payload[22..30].copy_from_slice(b"hit11   ");
        let header = GridHeader::parse(&payload).unwrap();
        assert_eq!(header.names(), Some(("hit1", "hit11")));
        payload[22..30].copy_from_slice(&[0xce, 0x1b, 0xcf, 0x3e, 0x9f, 0xaa, 0xaa, 0xbe]);
        assert_eq!(GridHeader::parse(&payload).unwrap().names(), None);
    }

    /// Gated on the user's install: every geometry-shaped section decodes as a
    /// non-indexed triangle mesh whose triangle count matches the header and
    /// whose normals are unit length with winding agreeing with the normals.
    #[test]
    fn real_zone_sections_decode_as_triangle_meshes() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/0.DAT");
        let bytes = std::fs::read(path).unwrap();
        let zone = parse_zone_member(&bytes).unwrap();

        let mut meshes = 0;
        let mut triangles = 0usize;
        let mut flags_0x100 = 0;
        let mut coll = None;
        let mut hi14 = None;
        for section in &zone.sections {
            let payload =
                &bytes[section.payload_offset..section.payload_offset + section.payload_size];
            let Ok(header) = GridHeader::parse(payload) else {
                continue;
            };
            // Observed geometry shape: kind 6, reserved word zero, non-zero
            // count, and one of the two vertex-stream flag layouts.
            if header.kind != 6 || header.reserved != 0 || header.rows == 0 {
                continue;
            }
            if header.flags != 0x1 && header.flags != 0x100 {
                continue;
            }
            let mesh = parse_zone_triangle_mesh(&bytes, section)
                .unwrap_or_else(|e| panic!("{}: {e}", section.tag_str()));
            assert_eq!(
                mesh.triangle_count(),
                header.rows as usize,
                "{} triangle count mismatch",
                section.tag_str()
            );
            for triangle in mesh.triangles() {
                let [a, b, c] = triangle.map(|v| v.position);
                let [na, nb, nc] = triangle.map(|v| v.normal);
                let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let cross = [
                    ab[1] * ac[2] - ab[2] * ac[1],
                    ab[2] * ac[0] - ab[0] * ac[2],
                    ab[0] * ac[1] - ab[1] * ac[0],
                ];
                let normal = [
                    (na[0] + nb[0] + nc[0]) / 3.0,
                    (na[1] + nb[1] + nc[1]) / 3.0,
                    (na[2] + nb[2] + nc[2]) / 3.0,
                ];
                // The averaged vertex normal points the same way as the
                // geometric normal, so winding is consistent.
                let dot = cross.iter().zip(&normal).map(|(l, r)| l * r).sum::<f32>();
                assert!(
                    dot > 0.0,
                    "{}: winding disagrees with normals",
                    section.tag_str()
                );
            }
            for vertex in &mesh.vertices {
                let len = vertex.normal.iter().map(|n| n * n).sum::<f32>().sqrt();
                assert!(
                    (len - 1.0).abs() < 0.02,
                    "{}: non-unit normal {len}",
                    section.tag_str()
                );
            }
            meshes += 1;
            triangles += mesh.triangle_count();
            if header.flags == 0x100 {
                flags_0x100 += 1;
            }
            if &section.tag == b"coll" {
                coll = Some(mesh);
            } else if &section.tag == b"hi14" {
                hi14 = Some(mesh);
            }
        }
        println!(
            "zone triangle meshes: {meshes} sections ({flags_0x100} flags-0x100), \
             {triangles} triangles"
        );
        assert_eq!(meshes, 44, "geometry section count changed");
        assert_eq!(flags_0x100, 2, "expected coll and hi14 at flags 0x100");

        // `coll` is a 12-triangle collision cube; `hi14` a 60-triangle shape.
        let coll = coll.expect("coll mesh");
        assert_eq!(coll.header.flags, 0x100);
        assert_eq!(coll.header.aux, 0x2e);
        assert_eq!(coll.triangle_count(), 12);
        assert_eq!(coll.vertices[0].position, [0.5, 0.5, -0.5]);
        assert_eq!(coll.header.names(), None);

        let hi14 = hi14.expect("hi14 mesh");
        assert_eq!(hi14.triangle_count(), 60);
        assert_eq!(hi14.header.rows, 60);
    }
}
