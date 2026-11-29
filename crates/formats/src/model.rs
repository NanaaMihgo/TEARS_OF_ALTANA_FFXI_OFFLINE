//! Model metadata observed in the modern Steam client's `d_da` records.
//!
//! Two layers are decoded: the leading `RID` placement table, and the nested
//! `SeSe` sound-event sub-records carried by the `0<mesh><material><variant>`
//! record family.
//!
//! This module does not decode mesh geometry. Character bone and motion
//! tables live in [`crate::skeleton`] and [`crate::motion`]. Missing literal
//! `IMSH`/`MODL`/`RTPA` signatures do not establish missing asset structures.

use crate::error::{FormatError, FormatResult};
use crate::{io, rom};

const RID_HEADER_SIZE: usize = 0x10;
const RID_TABLE_OFFSET: usize = 0x40;
const PLACEMENT_SIZE: usize = 0x40;

/// One observed 64-byte model placement record.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshPlacement {
    pub position: [f32; 3],
    pub rotation_y: f32,
    /// Three uninterpreted u32 values at placement offsets 0x18..0x24.
    pub attributes: [u32; 3],
    pub texture_a: [u8; 4],
    pub texture_b: [u8; 4],
    pub flags: u32,
}

/// Placement metadata from the leading `RID` table of a `d_da` file.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPart {
    pub rid_version: u32,
    pub mesh_placements: Vec<MeshPlacement>,
    /// Nested `SeSe` sound events found in the same file.
    pub sound_events: Vec<SoundEvent>,
}

/// One nested `SeSe` sound-event sub-record.
///
/// Observed header, 0x18 bytes: `[tag "SeSe"][name:4 ascii][id:u32][len:u32]
/// [count:u32 = 2][refs: u32 pair]`, then an opaque body.
///
/// `mesh`, `material`, and `variant` are decoded from the *carrier* record tag
/// `0<mesh><material><variant>`, not from this header. Only mesh and material
/// are treated as digits; `variant` is left as its raw byte because the
/// observed values span digits and letters without a confirmed split.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundEvent {
    /// Carrier record tag, e.g. `01c1`.
    pub carrier: [u8; 4],
    /// Second carrier byte, the mesh slot. Observed values in `0`,`1`,`2`,
    /// `5`..`9`,`a`; slots `03`/`04` are sparse (2 records each).
    pub mesh: u8,
    /// Third carrier byte, a material-like index over the observed alphabet
    /// `0-9a-r`. Its encoding base is unconfirmed, so the raw byte is kept.
    pub material: u8,
    /// Fourth carrier byte, observed over `0-9` and `2`,`3`,`8`.
    pub variant: u8,
    /// 4-byte name field; observed as `"p  "` in 770 of 776 records.
    pub name: [u8; 4],
    /// Event id. Shared across meshes: ids with fan-out 8 are carried by
    /// `01c1`…`0ac1`, i.e. one copy per mesh slot.
    pub id: u32,
    /// `len` word at header +0x0c. Its exact unit is unconfirmed, so it is
    /// exposed raw rather than converted to a byte length.
    pub declared_len: u32,
    /// Always observed as `2`; retained verbatim.
    pub ref_count: u32,
    /// Absolute offset of the opaque body.
    pub body_offset: usize,
    /// Body bytes available within the carrier record.
    pub body_len: usize,
}

/// Size of the nested `SeSe` header preceding its opaque body.
const SESE_HEADER_SIZE: usize = 0x18;

/// A carrier tag `0<mesh><material><variant>`, or `None` if the tag does not
/// follow that shape.
///
/// Only the leading `0` and the remaining three bytes being lowercase
/// alphanumerics are required. The material byte runs past hex into `q`/`r`,
/// so no numeric interpretation is imposed on any of the three.
fn carrier_parts(tag: [u8; 4]) -> Option<(u8, u8, u8)> {
    if tag[0] != b'0' {
        return None;
    }
    if !tag[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return None;
    }
    Some((tag[1], tag[2], tag[3]))
}

/// Collect nested `SeSe` sound events from a walked `d_da` record list.
///
/// Records that are not `SeSe` carriers are ignored, so this is cheap to call
/// on a full walk.
pub fn collect_sound_events(bytes: &[u8], records: &[rom::ChunkHead]) -> Vec<SoundEvent> {
    let mut out = Vec::new();
    for record in records {
        let Some((mesh, material, variant)) = carrier_parts(record.tag) else {
            continue;
        };
        let body_at = record.payload_at();
        if bytes.get(body_at..body_at + 4) != Some(b"SeSe") {
            continue;
        }
        let body_len = record.region().saturating_sub(rom::RECORD_HEADER_SIZE);
        let Some(header) = bytes.get(body_at..body_at + SESE_HEADER_SIZE) else {
            continue;
        };
        let name: [u8; 4] = header[4..8].try_into().unwrap();
        out.push(SoundEvent {
            carrier: record.tag,
            mesh,
            material,
            variant,
            name,
            id: io::u32_at(header, 8).unwrap_or(0),
            declared_len: io::u32_at(header, 0x0c).unwrap_or(0),
            ref_count: io::u32_at(header, 0x10).unwrap_or(0),
            body_offset: body_at + SESE_HEADER_SIZE,
            body_len: body_len.saturating_sub(SESE_HEADER_SIZE),
        });
    }
    out
}

/// Parse the observed leading `d_da` -> `RID` placement table plus the
/// nested sound-event records.
///
/// This does not decode mesh geometry, bones, or animation.
pub fn parse_model_member(bytes: &[u8]) -> FormatResult<ModelPart> {
    let (header, first) = rom::parse_head(bytes)?;
    if &header.magic != b"d_da" || &first.id != b"d_da" {
        return Err(FormatError::BadMagic {
            expected: "d_da file and first record".into(),
            found: format!("{} / {}", header.magic_str(), first.id_str()),
        });
    }

    let record_end = rom::HEADER_SIZE
        .checked_add(first.region())
        .filter(|end| *end <= bytes.len())
        .ok_or(FormatError::ChunkOverrun {
            offset: rom::HEADER_SIZE,
            overrun: rom::HEADER_SIZE
                .saturating_add(first.region())
                .saturating_sub(bytes.len()),
        })?;
    let rid_at = first.payload_at;
    let rid_end = rid_at + RID_HEADER_SIZE;
    if rid_end > record_end {
        return Err(FormatError::Truncated {
            offset: rid_at as u64,
            wanted: RID_HEADER_SIZE,
            had: record_end.saturating_sub(rid_at),
        });
    }
    let rid_header = bytes.get(rid_at..rid_end).ok_or(FormatError::Truncated {
        offset: rid_at as u64,
        wanted: RID_HEADER_SIZE,
        had: bytes.len().saturating_sub(rid_at),
    })?;
    if &rid_header[..4] != b"RID\0" {
        return Err(FormatError::BadMagic {
            expected: "RID\\0 model metadata".into(),
            found: format!("{:02X?}", &rid_header[..4]),
        });
    }
    let rid_version = io::u32_at(rid_header, 4)?;
    if rid_version != 5 {
        return Err(FormatError::UnsupportedVersion(rid_version));
    }

    let count_at = rid_at
        .checked_add(0x30)
        .ok_or(FormatError::BadChunkRegion {
            offset: rid_at,
            declared: first.declared,
        })?;
    if count_at + 4 > record_end {
        return Err(FormatError::Truncated {
            offset: count_at as u64,
            wanted: 4,
            had: record_end.saturating_sub(count_at),
        });
    }
    let count = io::u32_at(bytes, count_at)? as usize;
    let table_at = rid_at + RID_TABLE_OFFSET;
    let table_bytes = count
        .checked_mul(PLACEMENT_SIZE)
        .ok_or(FormatError::BadChunkRegion {
            offset: rid_at,
            declared: first.declared,
        })?;
    let table_end = table_at
        .checked_add(table_bytes)
        .ok_or(FormatError::BadChunkRegion {
            offset: rid_at,
            declared: first.declared,
        })?;
    if table_end > record_end {
        return Err(FormatError::Truncated {
            offset: table_at as u64,
            wanted: table_bytes,
            had: record_end.saturating_sub(table_at),
        });
    }

    let mut mesh_placements = Vec::with_capacity(count);
    for i in 0..count {
        let at = table_at + i * PLACEMENT_SIZE;
        mesh_placements.push(MeshPlacement {
            position: [
                io::f32_at(bytes, at)?,
                io::f32_at(bytes, at + 4)?,
                io::f32_at(bytes, at + 8)?,
            ],
            rotation_y: io::f32_at(bytes, at + 0x10)?,
            attributes: [
                io::u32_at(bytes, at + 0x18)?,
                io::u32_at(bytes, at + 0x1c)?,
                io::u32_at(bytes, at + 0x20)?,
            ],
            texture_a: bytes[at + 0x24..at + 0x28].try_into().unwrap(),
            texture_b: bytes[at + 0x28..at + 0x2c].try_into().unwrap(),
            flags: io::u32_at(bytes, at + 0x2c)?,
        });
    }

    let records = rom::walk_chunks(bytes)?;
    let sound_events = collect_sound_events(bytes, &records);

    Ok(ModelPart {
        rid_version,
        mesh_placements,
        sound_events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model_fixture() -> Vec<u8> {
        let mut bytes = vec![0; 0xb0];
        bytes[..4].copy_from_slice(b"d_da");
        bytes[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        bytes[0x20..0x24].copy_from_slice(b"d_da");
        bytes[0x24..0x28].copy_from_slice(&0x481u32.to_le_bytes());
        bytes[0x30..0x34].copy_from_slice(b"RID\0");
        bytes[0x34..0x38].copy_from_slice(&5u32.to_le_bytes());
        bytes[0x60..0x64].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x70..0x74].copy_from_slice(&1.0f32.to_le_bytes());
        bytes[0x74..0x78].copy_from_slice(&2.0f32.to_le_bytes());
        bytes[0x78..0x7c].copy_from_slice(&3.0f32.to_le_bytes());
        bytes[0x80..0x84].copy_from_slice(&1.5f32.to_le_bytes());
        bytes[0x94..0x98].copy_from_slice(b"tex1");
        bytes[0x98..0x9c].copy_from_slice(b"tex2");
        bytes[0x9c..0xa0].copy_from_slice(&0x96u32.to_le_bytes());
        bytes
    }

    #[test]
    fn parses_rid_placement_table() {
        let model = parse_model_member(&model_fixture()).unwrap();
        assert_eq!(model.rid_version, 5);
        assert_eq!(model.mesh_placements.len(), 1);
        let placement = &model.mesh_placements[0];
        assert_eq!(placement.position, [1.0, 2.0, 3.0]);
        assert_eq!(placement.rotation_y, 1.5);
        assert_eq!(&placement.texture_a, b"tex1");
        assert_eq!(&placement.texture_b, b"tex2");
        assert_eq!(placement.flags, 0x96);
        assert!(model.sound_events.is_empty());
    }

    /// A `0<mesh><material><variant>` record carrying a `SeSe` sub-record,
    /// appended after the leading `d_da` placement record.
    fn sese_fixture() -> Vec<u8> {
        let mut bytes = model_fixture();
        // Region must cover the 0x18-byte SeSe header plus a body.
        let declared = (0x40u32 << 3) | 7;
        bytes.extend_from_slice(b"01c1");
        bytes.extend_from_slice(&declared.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 8]);
        bytes.resize(
            bytes.len() + rom::declared_region(declared) - rom::RECORD_HEADER_SIZE,
            0,
        );
        let body = rom::HEADER_SIZE + rom::declared_region(0x481) + rom::RECORD_HEADER_SIZE;
        bytes[body..body + 4].copy_from_slice(b"SeSe");
        bytes[body + 4..body + 8].copy_from_slice(b"p  \0");
        bytes[body + 8..body + 12].copy_from_slice(&0x1f7e9u32.to_le_bytes());
        bytes[body + 12..body + 16].copy_from_slice(&0x1bu32.to_le_bytes());
        bytes[body + 16..body + 20].copy_from_slice(&2u32.to_le_bytes());
        bytes
    }

    #[test]
    fn reads_nested_sound_event() {
        let model = parse_model_member(&sese_fixture()).unwrap();
        assert_eq!(model.sound_events.len(), 1);
        let ev = &model.sound_events[0];
        assert_eq!(&ev.carrier, b"01c1");
        assert_eq!(ev.mesh, b'1');
        assert_eq!(ev.material, b'c');
        assert_eq!(ev.variant, b'1');
        assert_eq!(&ev.name, b"p  \0");
        assert_eq!(ev.id, 0x1f7e9);
        assert_eq!(ev.declared_len, 0x1b);
        assert_eq!(ev.ref_count, 2);
        assert!(ev.body_offset > 0);
    }

    #[test]
    fn carrier_requires_hex_mesh_and_material() {
        assert_eq!(carrier_parts(*b"01c1"), Some((b'1', b'c', b'1')));
        assert_eq!(carrier_parts(*b"0ac1"), Some((b'a', b'c', b'1')));
        // Material indices extend past hex, so letters are accepted.
        assert_eq!(carrier_parts(*b"01qr"), Some((b'1', b'q', b'r')));
        // Not a carrier: wrong leading byte or non-alphanumeric remainder.
        assert_eq!(carrier_parts(*b"d_da"), None);
        assert_eq!(carrier_parts(*b"coll"), None);
        assert_eq!(carrier_parts(*b"01 z"), None);
    }

    #[test]
    fn ignores_non_sese_payloads_in_carrier_tags() {
        let mut bytes = sese_fixture();
        // Corrupt the *carrier's* payload, which sits after the d_da record.
        let body = rom::HEADER_SIZE + rom::declared_region(0x481) + rom::RECORD_HEADER_SIZE;
        bytes[body..body + 4].copy_from_slice(b"junk");
        let model = parse_model_member(&bytes).unwrap();
        assert!(model.sound_events.is_empty());
    }

    #[test]
    fn rejects_placement_table_outside_d_da_record() {
        let mut bytes = model_fixture();
        bytes[0x60..0x64].copy_from_slice(&2u32.to_le_bytes());
        assert!(matches!(
            parse_model_member(&bytes),
            Err(FormatError::Truncated { .. })
        ));
    }

    #[test]
    fn real_actor_model_has_observed_placements() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/100.DAT");
        let bytes = std::fs::read(path).unwrap();
        let model = parse_model_member(&bytes).unwrap();
        assert_eq!(model.rid_version, 5);
        assert_eq!(model.mesh_placements.len(), 10);
        assert_eq!(&model.mesh_placements[0].texture_a, b"z460");
        assert_eq!(&model.mesh_placements[0].texture_b, b"z453");

        // Observed sound-event population.
        assert_eq!(model.sound_events.len(), 774);
        // The dominant shape: ref_count 2 and a "p" name; a handful of outliers exist.
        let dominant = model
            .sound_events
            .iter()
            .filter(|e| e.ref_count == 2 && &e.name == b"p  \0")
            .count();
        assert!(
            dominant * 100 >= model.sound_events.len() * 98,
            "sound-event header shape drifted: {dominant}/{}",
            model.sound_events.len()
        );
        // Ids with fan-out 8 are carried once per mesh slot 1..=a.
        let mut shared: std::collections::HashMap<u32, Vec<u8>> = Default::default();
        for e in &model.sound_events {
            shared.entry(e.id).or_default().push(e.mesh);
        }
        let eight = shared
            .values()
            .find(|meshes| meshes.len() == 8)
            .expect("a fan-out-8 sound event");
        let mut sorted = eight.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![b'1', b'2', b'5', b'6', b'7', b'8', b'9', b'a']);
    }
}
