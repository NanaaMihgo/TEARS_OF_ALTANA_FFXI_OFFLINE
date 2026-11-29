//! Type-0x29 character bone tables, independently observed in owned assets.
//! Bone flag semantics remain unknown. The tail after the bone table is the
//! PC semantic point table plus three state boxes; see [`SemanticTable`].

use crate::{
    error::{FormatError, FormatResult},
    rom,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    /// Root references itself; all other parents precede their child.
    pub parent: u8,
    pub flags: u8,
    /// Four stored components, without assuming handedness or application order.
    pub rotation: [f32; 4],
    pub translation: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton {
    pub tag: [u8; 4],
    pub record_offset: usize,
    pub header_word: u16,
    pub bones: Vec<Bone>,
    pub opaque_tail_len: usize,
}

pub fn parse_record(bytes: &[u8], record: &rom::ChunkHead) -> FormatResult<Skeleton> {
    if record.declared & 0x7f != 0x29 {
        return Err(FormatError::InvalidSkeleton("record type is not 0x29"));
    }
    let start = record.payload_at();
    let len = record.region().saturating_sub(rom::RECORD_HEADER_SIZE);
    let p = bytes
        .get(start..start.saturating_add(len))
        .ok_or(FormatError::Truncated {
            offset: start as u64,
            wanted: len,
            had: bytes.len().saturating_sub(start),
        })?;
    if p.len() < 4 {
        return Err(FormatError::InvalidSkeleton("missing bone table header"));
    }
    let count = u16::from_le_bytes([p[2], p[3]]) as usize;
    if count == 0 || count > 256 {
        return Err(FormatError::InvalidSkeleton(
            "bone count outside byte-index range",
        ));
    }
    let table_end = 4 + count * 30;
    if table_end > p.len() {
        return Err(FormatError::InvalidSkeleton("bone table overruns record"));
    }
    let mut bones = Vec::with_capacity(count);
    for (i, entry) in p[4..table_end].as_chunks::<30>().0.iter().enumerate() {
        let parent = entry[0];
        if (i == 0 && parent != 0) || (i != 0 && parent as usize >= i) {
            return Err(FormatError::InvalidSkeleton(
                "parent is not an earlier bone",
            ));
        }
        let mut values = [0f32; 7];
        for (value, raw) in values.iter_mut().zip(entry[2..].as_chunks::<4>().0) {
            *value = f32::from_le_bytes(*raw);
        }
        if values.iter().any(|v| !v.is_finite()) {
            return Err(FormatError::InvalidSkeleton("nonfinite transform"));
        }
        let norm: f32 = values[..4].iter().map(|v| v * v).sum();
        if (norm - 1.0).abs() > 0.001 {
            return Err(FormatError::InvalidSkeleton("rotation is not unit length"));
        }
        bones.push(Bone {
            parent,
            flags: entry[1],
            rotation: values[..4].try_into().unwrap(),
            translation: values[4..].try_into().unwrap(),
        });
    }
    Ok(Skeleton {
        tag: record.tag,
        record_offset: record.offset,
        header_word: u16::from_le_bytes([p[0], p[1]]),
        bones,
        opaque_tail_len: p.len() - table_end,
    })
}

/// Fixed indices into the 128-entry semantic point table. The client calls
/// these indices directly, so their meaning is the same for every PC race.
pub mod point {
    /// Waist/pelvis root, used when no other focus point applies.
    pub const PELVIS: usize = 1;
    /// Overhead height (target/name). Likely, not traced to its consumer.
    pub const OVERHEAD: usize = 2;
    /// Head point used as the focus while sitting or kneeling.
    pub const HEAD_SEATED: usize = 6;
    pub const RIGHT_FOOT: usize = 8;
    pub const LEFT_FOOT: usize = 9;
    pub const RIGHT_HAND: usize = 10;
    pub const LEFT_HAND: usize = 11;
    /// Camera focus; the camera uses 0.91 times this point's height.
    pub const CAMERA_FOCUS: usize = 12;
    /// Eight random hit-effect points, chosen as `13 + (n & 7)`.
    pub const HIT_FIRST: usize = 13;
    pub const HIT_COUNT: usize = 8;
    /// Collision extent; the radius is the horizontal length of its offset.
    pub const COLLISION: usize = 44;
    /// Mount/seat point on the pelvis.
    pub const SEAT: usize = 107;
    pub const LEFT_WEAPON_HAND: usize = 126;
    pub const RIGHT_WEAPON_HAND: usize = 127;
    pub const COUNT: usize = 128;
}

/// One semantic point: a bone plus a local offset. The client builds the point
/// matrix as bone world * translate(offset) * rotate X, Y, Z (radians).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemanticPoint {
    pub bone: u16,
    pub rotation: [f32; 3],
    pub offset: [f32; 3],
}

/// Actor extent for one state, in source units (Y points down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateBox {
    pub top_y: f32,
    pub bottom_y: f32,
    pub pos_x: f32,
    pub neg_x: f32,
    pub pos_z: f32,
    pub neg_z: f32,
}

/// Box selection by actor state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxState {
    Normal = 0,
    /// Engaged and similar states.
    Engaged = 1,
    Dead = 2,
}

/// The skeleton tail: 128 semantic points, three state boxes and three
/// trailing vectors whose role is not established.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticTable {
    pub points: Vec<SemanticPoint>,
    pub boxes: [StateBox; 3],
    pub trailing: [[f32; 3]; 3],
    /// Bytes after the trailing vectors (padding in every owned PC skeleton).
    pub remaining_bytes: usize,
}

impl SemanticTable {
    pub fn get(&self, index: usize) -> &SemanticPoint {
        &self.points[index]
    }
    pub fn pelvis(&self) -> &SemanticPoint {
        self.get(point::PELVIS)
    }
    pub fn overhead(&self) -> &SemanticPoint {
        self.get(point::OVERHEAD)
    }
    pub fn head_seated(&self) -> &SemanticPoint {
        self.get(point::HEAD_SEATED)
    }
    /// Footstep points: (right, left).
    pub fn feet(&self) -> [&SemanticPoint; 2] {
        [self.get(point::RIGHT_FOOT), self.get(point::LEFT_FOOT)]
    }
    pub fn right_hand(&self) -> &SemanticPoint {
        self.get(point::RIGHT_HAND)
    }
    pub fn left_hand(&self) -> &SemanticPoint {
        self.get(point::LEFT_HAND)
    }
    pub fn camera_focus(&self) -> &SemanticPoint {
        self.get(point::CAMERA_FOCUS)
    }
    pub fn hit_points(&self) -> &[SemanticPoint] {
        &self.points[point::HIT_FIRST..point::HIT_FIRST + point::HIT_COUNT]
    }
    pub fn collision(&self) -> &SemanticPoint {
        self.get(point::COLLISION)
    }
    pub fn seat(&self) -> &SemanticPoint {
        self.get(point::SEAT)
    }
    pub fn left_weapon_hand(&self) -> &SemanticPoint {
        self.get(point::LEFT_WEAPON_HAND)
    }
    pub fn right_weapon_hand(&self) -> &SemanticPoint {
        self.get(point::RIGHT_WEAPON_HAND)
    }
    /// Horizontal (X/Z) length of the collision point's offset, before the
    /// actor scale. The separation code is likely to use 0.8 times this.
    pub fn collision_extent(&self) -> f32 {
        let o = self.collision().offset;
        (o[0] * o[0] + o[2] * o[2]).sqrt()
    }
    pub fn state_box(&self, state: BoxState) -> &StateBox {
        &self.boxes[state as usize]
    }
}

/// Parse the semantic tail of a type-0x29 record. The table must hold exactly
/// the 128 entries the client indexes; every bone must exist in the skeleton.
pub fn parse_semantic_table(bytes: &[u8], record: &rom::ChunkHead) -> FormatResult<SemanticTable> {
    let skel = parse_record(bytes, record)?;
    let at = record.payload_at() + 4 + skel.bones.len() * 30;
    let end = record.payload_at() + record.region().saturating_sub(rom::RECORD_HEADER_SIZE);
    let invalid = FormatError::InvalidSkeleton;
    let tail = bytes.get(at..end).ok_or(invalid("semantic table extent"))?;
    if tail.len() < 4 {
        return Err(invalid("missing semantic table"));
    }
    let count = u16::from_le_bytes([tail[0], tail[1]]) as usize;
    let marker = u16::from_le_bytes([tail[2], tail[3]]);
    let points_end = 4 + count * 26;
    let boxes_end = points_end + 3 * 24;
    let trailing_end = boxes_end + 3 * 12;
    if count != point::COUNT || marker != u16::MAX || trailing_end > tail.len() {
        return Err(invalid("unsupported semantic table header/extent"));
    }
    let float = |o: usize| -> FormatResult<f32> {
        let v = f32::from_le_bytes(tail[o..o + 4].try_into().unwrap());
        if v.is_finite() {
            Ok(v)
        } else {
            Err(invalid("nonfinite semantic table value"))
        }
    };
    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        let o = 4 + i * 26;
        let bone = u16::from_le_bytes([tail[o], tail[o + 1]]);
        if usize::from(bone) >= skel.bones.len() {
            return Err(invalid("semantic point bone outside skeleton"));
        }
        let mut v = [0f32; 6];
        for (j, value) in v.iter_mut().enumerate() {
            *value = float(o + 2 + j * 4)?;
        }
        points.push(SemanticPoint {
            bone,
            rotation: [v[0], v[1], v[2]],
            offset: [v[3], v[4], v[5]],
        });
    }
    let mut boxes = [StateBox {
        top_y: 0.,
        bottom_y: 0.,
        pos_x: 0.,
        neg_x: 0.,
        pos_z: 0.,
        neg_z: 0.,
    }; 3];
    for (i, b) in boxes.iter_mut().enumerate() {
        let o = points_end + i * 24;
        *b = StateBox {
            top_y: float(o)?,
            bottom_y: float(o + 4)?,
            pos_x: float(o + 8)?,
            neg_x: float(o + 12)?,
            pos_z: float(o + 16)?,
            neg_z: float(o + 20)?,
        };
    }
    let mut trailing = [[0f32; 3]; 3];
    for (i, v) in trailing.iter_mut().enumerate() {
        for (j, value) in v.iter_mut().enumerate() {
            *value = float(boxes_end + i * 12 + j * 4)?;
        }
    }
    Ok(SemanticTable {
        points,
        boxes,
        trailing,
        remaining_bytes: tail.len() - trailing_end,
    })
}

/// PC body size as carried in the look record (S/M/L).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodySize {
    Small = 0,
    Medium = 1,
    Large = 2,
}
impl BodySize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];
}

/// Uniform actor-root scale from the skeleton file's 16-byte `info` record:
/// byte `10 + size` in percent, with 0xFF meaning 1.0. This is the only size
/// factor; it is applied once to the actor root, never per bone or per race.
pub fn uniform_scale(info: &[u8; 16], size: BodySize) -> f32 {
    match info[10 + size as usize] {
        0xff => 1.,
        percent => f32::from(percent) / 100.,
    }
}

/// Decode only typed skeleton records; malformed candidates are errors.
pub fn collect(bytes: &[u8]) -> FormatResult<Vec<Skeleton>> {
    rom::walk_chunks(bytes)?
        .iter()
        .filter(|r| r.declared & 0x7f == 0x29)
        .map(|r| parse_record(bytes, r))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, rom::ChunkHead) {
        let mut b = vec![0; 80];
        b[18..20].copy_from_slice(&2u16.to_le_bytes());
        for i in 0..2 {
            let o = 20 + i * 30;
            b[o + 14..o + 18].copy_from_slice(&1f32.to_le_bytes());
            b[o + 18..o + 22].copy_from_slice(&(i as f32).to_le_bytes());
        }
        (
            b,
            rom::ChunkHead {
                offset: 0,
                tag: *b"test",
                declared: (80 << 3) | 0x29,
            },
        )
    }

    #[test]
    fn reads_unaligned_transforms_and_parent_links() {
        let (b, r) = fixture();
        let s = parse_record(&b, &r).unwrap();
        assert_eq!(s.bones.len(), 2);
        assert_eq!(s.bones[1].translation, [1., 0., 0.]);
        assert_eq!(s.bones[0].rotation, [0., 0., 0., 1.]);
        assert_eq!(s.opaque_tail_len, 0);
    }

    #[test]
    fn rejects_corruption_and_every_truncation() {
        let (b, r) = fixture();
        for n in 0..b.len() {
            assert!(parse_record(&b[..n], &r).is_err());
        }
        for (o, raw) in [
            (18, 257u16.to_le_bytes().to_vec()),
            (50, vec![1]),
            (34, f32::NAN.to_le_bytes().to_vec()),
            (34, 0f32.to_le_bytes().to_vec()),
        ] {
            let mut bad = b.clone();
            bad[o..o + raw.len()].copy_from_slice(&raw);
            assert!(parse_record(&bad, &r).is_err());
        }
    }

    /// One-bone skeleton followed by a full semantic tail and padding.
    fn semantic_fixture() -> (Vec<u8>, rom::ChunkHead) {
        let mut p = vec![0u8; 4];
        p[2..4].copy_from_slice(&2u16.to_le_bytes());
        for i in 0..2 {
            let mut bone = vec![0u8; 30];
            bone[0] = 0;
            bone[14..18].copy_from_slice(&1f32.to_le_bytes());
            bone[18..22].copy_from_slice(&(i as f32).to_le_bytes());
            p.extend(bone);
        }
        p.extend_from_slice(&128u16.to_le_bytes());
        p.extend_from_slice(&u16::MAX.to_le_bytes());
        for i in 0..128u16 {
            p.extend_from_slice(&(i % 2).to_le_bytes());
            for v in [0f32, 0., 0., f32::from(i), -0.5, 0.25] {
                p.extend_from_slice(&v.to_le_bytes());
            }
        }
        for b in 0..3 {
            for v in [-2f32, 0., 0.7, -0.7, 0.8, -0.9] {
                p.extend_from_slice(&(v + b as f32).to_le_bytes());
            }
        }
        for v in [0.24f32, 0.16, 0.5, 0.16, 0.06, 0.5, 0., 0., 0.5] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        p.extend_from_slice(&[0xcd; 6]);
        p.resize(p.len().next_multiple_of(16), 0);
        let mut b = vec![0u8; 16];
        b.extend(p);
        let declared = ((b.len() as u32) << 3) | 0x29;
        (
            b,
            rom::ChunkHead {
                offset: 0,
                tag: *b"test",
                declared,
            },
        )
    }

    #[test]
    fn reads_semantic_points_boxes_and_named_indices() {
        let (b, r) = semantic_fixture();
        let skel = parse_record(&b, &r).unwrap();
        assert_eq!(skel.bones.len(), 2);
        let t = parse_semantic_table(&b, &r).unwrap();
        assert_eq!(t.points.len(), 128);
        assert_eq!(t.right_hand().offset, [10., -0.5, 0.25]);
        assert_eq!(t.left_hand().bone, 1);
        assert_eq!(t.feet()[0].offset[0], 8.);
        assert_eq!(t.feet()[1].offset[0], 9.);
        assert_eq!(t.camera_focus().offset[0], 12.);
        assert_eq!(t.overhead().offset[0], 2.);
        assert_eq!(t.hit_points().len(), 8);
        assert_eq!(t.hit_points()[7].offset[0], 20.);
        assert_eq!(t.collision().offset[0], 44.);
        assert_eq!(t.left_weapon_hand().offset[0], 126.);
        assert_eq!(t.right_weapon_hand().offset[0], 127.);
        assert_eq!(t.state_box(BoxState::Dead).top_y, 0.);
        assert_eq!(t.state_box(BoxState::Normal).neg_z, -0.9);
        assert_eq!(t.trailing[1], [0.16, 0.06, 0.5]);
        assert!(t.remaining_bytes >= 6);
        assert!((t.collision_extent() - (44f32 * 44. + 0.0625).sqrt()).abs() < 1e-4);
    }

    #[test]
    fn semantic_table_rejects_truncation_and_corruption() {
        let (b, r) = semantic_fixture();
        let tail = 16 + 4 + 2 * 30;
        // Truncating before the trailing vectors end must fail.
        let needed = tail + 4 + 128 * 26 + 72 + 36;
        for n in [0, tail, tail + 3, needed - 1] {
            assert!(parse_semantic_table(&b[..n], &r).is_err(), "len {n}");
        }
        for (o, raw) in [
            (tail, 127u16.to_le_bytes().to_vec()),
            (tail + 2, 0u16.to_le_bytes().to_vec()),
            (tail + 4, 2u16.to_le_bytes().to_vec()),
            (tail + 4 + 2, f32::NAN.to_le_bytes().to_vec()),
            (tail + 4 + 128 * 26, f32::INFINITY.to_le_bytes().to_vec()),
        ] {
            let mut bad = b.clone();
            bad[o..o + raw.len()].copy_from_slice(&raw);
            assert!(parse_semantic_table(&bad, &r).is_err(), "offset {o}");
        }
    }

    #[test]
    fn uniform_scale_reads_percent_bytes_and_full_byte() {
        let mut info = [0xffu8; 16];
        info[10..13].copy_from_slice(&[82, 87, 92]);
        assert_eq!(uniform_scale(&info, BodySize::Small), 0.82);
        assert_eq!(uniform_scale(&info, BodySize::Medium), 0.87);
        assert_eq!(uniform_scale(&info, BodySize::Large), 0.92);
        info[11] = 0xff;
        assert_eq!(uniform_scale(&info, BodySize::Medium), 1.);
    }

    /// Per-race skeleton file id, bone count, S/M/L percent, info byte 13 and
    /// the semantic bones/offsets the PC body spec records for that race.
    #[test]
    fn owned_race_skeleton_semantic_tables() {
        let Ok(root) = std::env::var("FFXI_DATA_DIR") else {
            return;
        };
        let files = crate::ftable::FileTables::open(std::path::Path::new(&root)).unwrap();
        struct Race {
            file: usize,
            bones: usize,
            scale: [u8; 3],
            byte13: u8,
            pelvis: u16,
            overhead_y: f32,
            feet: [u16; 2],
            hands: [u16; 2],
            focus_y: f32,
            hit_y: f32,
            collision: (u16, f32),
            weapon_hands: [u16; 2],
        }
        let races = [
            // HumeM, HumeF, ElvM, ElvF, Taru (M/F), Mithra, Galka.
            Race {
                file: 7072,
                bones: 94,
                scale: [95, 100, 105],
                byte13: 0,
                pelvis: 25,
                overhead_y: -2.0,
                feet: [31, 37],
                hands: [66, 80],
                focus_y: -1.81,
                hit_y: -1.1,
                collision: (0, 0.4),
                weapon_hands: [85, 68],
            },
            Race {
                file: 10248,
                bones: 97,
                scale: [95, 100, 105],
                byte13: 0,
                pelvis: 3,
                overhead_y: -2.0,
                feet: [11, 17],
                hands: [62, 47],
                focus_y: -1.68,
                hit_y: -1.0,
                collision: (0, 0.4),
                weapon_hands: [52, 67],
            },
            Race {
                file: 13424,
                bones: 99,
                scale: [95, 100, 105],
                byte13: 1,
                pelvis: 3,
                overhead_y: -2.4,
                feet: [9, 15],
                hands: [47, 61],
                focus_y: -2.09,
                hit_y: -1.3,
                collision: (52, 0.0),
                weapon_hands: [66, 52],
            },
            Race {
                file: 16600,
                bones: 99,
                scale: [95, 100, 105],
                byte13: 1,
                pelvis: 3,
                overhead_y: -2.4,
                feet: [15, 9],
                hands: [74, 88],
                focus_y: -1.97,
                hit_y: -1.3,
                collision: (0, 0.4),
                weapon_hands: [93, 79],
            },
            Race {
                file: 19776,
                bones: 93,
                scale: [82, 87, 92],
                byte13: 0,
                pelvis: 72,
                overhead_y: -1.3,
                feet: [77, 82],
                hands: [36, 22],
                focus_y: -1.0,
                hit_y: -0.65,
                collision: (0, 0.3),
                weapon_hands: [27, 41],
            },
            Race {
                file: 23176,
                bones: 108,
                scale: [89, 93, 97],
                byte13: 0,
                pelvis: 3,
                overhead_y: -2.0,
                feet: [15, 9],
                hands: [73, 58],
                focus_y: -1.68,
                hit_y: -1.0,
                collision: (0, 0.4),
                weapon_hands: [63, 78],
            },
            Race {
                file: 26352,
                bones: 107,
                scale: [92, 96, 100],
                byte13: 1,
                pelvis: 3,
                overhead_y: -2.6,
                feet: [10, 17],
                hands: [55, 68],
                focus_y: -2.3,
                hit_y: -1.2,
                collision: (0, 0.8),
                weapon_hands: [72, 59],
            },
        ];
        for race in races {
            let path = files.resolve(race.file).unwrap().relative_path();
            let b = std::fs::read(std::path::Path::new(&root).join(&path)).unwrap();
            let records = rom::walk_chunks(&b).unwrap();
            let skel_records: Vec<_> = records
                .iter()
                .filter(|r| r.declared & 0x7f == 0x29)
                .collect();
            assert_eq!(skel_records.len(), 1, "{path}");
            let skel = parse_record(&b, skel_records[0]).unwrap();
            assert_eq!(skel.bones.len(), race.bones, "{path}");
            let t = parse_semantic_table(&b, skel_records[0]).unwrap();
            assert!(t.points.iter().all(|p| p.rotation == [0.; 3]), "{path}");
            assert_eq!(t.pelvis().bone, race.pelvis, "{path}");
            assert_eq!(
                (t.overhead().bone, t.overhead().offset[1]),
                (0, race.overhead_y)
            );
            assert_eq!(t.feet().map(|p| p.bone), race.feet, "{path}");
            assert_eq!(
                [t.right_hand().bone, t.left_hand().bone],
                race.hands,
                "{path}"
            );
            assert_eq!(
                (t.camera_focus().bone, t.camera_focus().offset[1]),
                (0, race.focus_y)
            );
            assert!(t
                .hit_points()
                .iter()
                .all(|p| p.bone == 0 && p.offset[1] == race.hit_y));
            assert_eq!(t.collision().bone, race.collision.0, "{path}");
            assert!(
                (t.collision_extent() - race.collision.1).abs() < 1e-6,
                "{path}"
            );
            assert_eq!(
                [t.left_weapon_hand().bone, t.right_weapon_hand().bone],
                race.weapon_hands,
                "{path}"
            );
            // Right hand offsets lie on -Z, left on +Z: Z is the lateral axis.
            assert!(t.right_hand().offset[2] < 0. && t.left_hand().offset[2] > 0.);
            let info = records
                .iter()
                .find(|r| r.tag == *b"info" && r.declared & 0x7f == 0x45)
                .unwrap();
            let info: [u8; 16] = b[info.payload_at()..info.payload_at() + 16]
                .try_into()
                .unwrap();
            assert_eq!(&info[10..13], &race.scale, "{path}");
            assert_eq!(info[13], race.byte13, "{path}");
            for (size, percent) in BodySize::ALL.into_iter().zip(race.scale) {
                assert_eq!(uniform_scale(&info, size), f32::from(percent) / 100.);
            }
        }
    }

    #[test]
    fn owned_character_bone_tables() {
        let Ok(root) = std::env::var("FFXI_DATA_DIR") else {
            return;
        };
        for (path, count) in [
            ("ROM/27/82.DAT", 94),
            ("ROM/32/58.DAT", 97),
            ("ROM/37/31.DAT", 99),
        ] {
            let b = std::fs::read(std::path::Path::new(&root).join(path)).unwrap();
            let s = collect(&b).unwrap();
            assert_eq!(s.len(), 1);
            assert_eq!(s[0].bones.len(), count);
            assert!(s[0].opaque_tail_len > 0);
        }
    }
}
