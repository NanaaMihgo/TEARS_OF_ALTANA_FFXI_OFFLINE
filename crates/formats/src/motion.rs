//! Independently observed type-0x2b character motion records.
//! Tracks expose stored values; timing units, bind-pose composition, and
//! the distinction between zero and 0x80000000 markers remain unproven.

use std::sync::Arc;

use crate::{
    error::{FormatError, FormatResult},
    rom,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// Zero and 0x80000000 have no sample array. Other values are float
    /// indices relative to payload +10, not byte offsets.
    pub reference: u32,
    pub constant: f32,
    pub samples: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoneTracks {
    pub bone_index: u32,
    pub rotation: [Track; 4],
    pub translation: [Track; 3],
    pub scale: [Track; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Motion {
    pub tag: [u8; 4],
    pub record_offset: usize,
    pub header_word: u16,
    pub frame_count: u16,
    /// Stored positive float; not yet interpreted as FPS or frame duration.
    pub timing: f32,
    pub bones: SharedBones,
}

/// A motion's bone tracks, shared between the copies of the motion: the
/// dressed bodies of one race all hold the same battle clips, so a copy
/// only counts a reference. Changing a copy's tracks gives it its own.
#[derive(Clone, Default, PartialEq)]
pub struct SharedBones(Arc<Vec<BoneTracks>>);

impl std::fmt::Debug for SharedBones {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<Vec<BoneTracks>> for SharedBones {
    fn from(bones: Vec<BoneTracks>) -> Self {
        Self(Arc::new(bones))
    }
}
impl FromIterator<BoneTracks> for SharedBones {
    fn from_iter<I: IntoIterator<Item = BoneTracks>>(bones: I) -> Self {
        Vec::from_iter(bones).into()
    }
}
impl std::ops::Deref for SharedBones {
    type Target = Vec<BoneTracks>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for SharedBones {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.0)
    }
}
impl<'a> IntoIterator for &'a SharedBones {
    type Item = &'a BoneTracks;
    type IntoIter = std::slice::Iter<'a, BoneTracks>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
impl<'a> IntoIterator for &'a mut SharedBones {
    type Item = &'a mut BoneTracks;
    type IntoIter = std::slice::IterMut<'a, BoneTracks>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

fn float(raw: &[u8]) -> FormatResult<f32> {
    let v = f32::from_le_bytes(raw.try_into().unwrap());
    if !v.is_finite() {
        return Err(FormatError::InvalidMotion("nonfinite value"));
    }
    Ok(v)
}

pub fn parse_record(bytes: &[u8], record: &rom::ChunkHead) -> FormatResult<Motion> {
    if record.declared & 0x7f != 0x2b {
        return Err(FormatError::InvalidMotion("record type is not 0x2b"));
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
    if p.len() < 10 {
        return Err(FormatError::InvalidMotion("missing track header"));
    }
    let count = u16::from_le_bytes([p[2], p[3]]) as usize;
    let frames = u16::from_le_bytes([p[4], p[5]]);
    let timing = float(&p[6..10])?;
    let end = 10 + count * 84;
    if count == 0 || count > 256 || frames == 0 || timing <= 0. || end > p.len() {
        return Err(FormatError::InvalidMotion("invalid track table header"));
    }
    let mut bones: Vec<BoneTracks> = Vec::with_capacity(count);
    for e in p[10..end].as_chunks::<84>().0 {
        let index = u32::from_le_bytes(e[..4].try_into().unwrap());
        if index > 255 {
            return Err(FormatError::InvalidMotion("invalid bone index"));
        }
        let tracks = |refs: usize, constants: usize, n: usize| -> FormatResult<Vec<Track>> {
            (0..n)
                .map(|j| {
                    let reference =
                        u32::from_le_bytes(e[refs + j * 4..refs + j * 4 + 4].try_into().unwrap());
                    let constant = float(&e[constants + j * 4..constants + j * 4 + 4])?;
                    let samples = if reference == 0 || reference == 0x80000000 {
                        Vec::new()
                    } else {
                        let at = 10u64 + u64::from(reference) * 4;
                        let stop = at + u64::from(frames) * 4;
                        if at < end as u64 || stop > p.len() as u64 {
                            return Err(FormatError::InvalidMotion(
                                "sample array outside data region",
                            ));
                        }
                        p[at as usize..stop as usize]
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|v| float(v))
                            .collect::<FormatResult<Vec<_>>>()?
                    };
                    Ok(Track {
                        reference,
                        constant,
                        samples,
                    })
                })
                .collect()
        };
        let entry = BoneTracks {
            bone_index: index,
            rotation: tracks(4, 20, 4)?.try_into().unwrap(),
            translation: tracks(36, 48, 3)?.try_into().unwrap(),
            scale: tracks(60, 72, 3)?.try_into().unwrap(),
        };
        // Two town models (174, a Galka, and 122, an Elvaan) list a bone
        // more than once in their idle: the first entry holds no tracks and
        // the last one the pose, so the last stands.
        match bones.iter_mut().find(|b| b.bone_index == index) {
            Some(earlier) => *earlier = entry,
            None => bones.push(entry),
        }
    }
    Ok(Motion {
        tag: record.tag,
        record_offset: record.offset,
        header_word: u16::from_le_bytes([p[0], p[1]]),
        frame_count: frames,
        timing,
        bones: bones.into(),
    })
}

pub fn collect(bytes: &[u8]) -> FormatResult<Vec<Motion>> {
    rom::walk_chunks(bytes)?
        .iter()
        .filter(|r| r.declared & 0x7f == 0x2b)
        .map(|r| parse_record(bytes, r))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Vec<u8>, rom::ChunkHead) {
        let mut b = vec![0; 128];
        let p = &mut b[16..];
        p[2..4].copy_from_slice(&1u16.to_le_bytes());
        p[4..6].copy_from_slice(&2u16.to_le_bytes());
        p[6..10].copy_from_slice(&0.5f32.to_le_bytes());
        p[14..18].copy_from_slice(&21u32.to_le_bytes());
        p[18..22].copy_from_slice(&0x80000000u32.to_le_bytes());
        p[30..34].copy_from_slice(&3f32.to_le_bytes());
        p[94..98].copy_from_slice(&1f32.to_le_bytes());
        p[98..102].copy_from_slice(&2f32.to_le_bytes());
        (
            b,
            rom::ChunkHead {
                offset: 0,
                tag: *b"walk",
                declared: (128 << 3) | 0x2b,
            },
        )
    }
    #[test]
    fn a_copied_motion_shares_its_tracks_until_it_changes() {
        let track = || Track {
            reference: 0,
            constant: 1.,
            samples: Vec::new(),
        };
        let bones: SharedBones = vec![BoneTracks {
            bone_index: 3,
            rotation: std::array::from_fn(|_| track()),
            translation: std::array::from_fn(|_| track()),
            scale: std::array::from_fn(|_| track()),
        }]
        .into();
        let mut copy = bones.clone();
        assert!(std::ptr::eq(bones.as_ptr(), copy.as_ptr()));
        copy[0].bone_index = 4;
        assert_eq!((bones[0].bone_index, copy[0].bone_index), (3, 4));
    }

    #[test]
    fn reads_samples_constants_and_preserves_markers() {
        let (b, r) = fixture();
        let m = parse_record(&b, &r).unwrap();
        assert_eq!(m.frame_count, 2);
        assert_eq!(m.timing, 0.5);
        assert_eq!(m.bones[0].rotation[0].samples, [1., 2.]);
        assert_eq!(m.bones[0].rotation[0].constant, 3.);
        assert_eq!(m.bones[0].rotation[1].reference, 0x80000000);
        assert!(m.bones[0].rotation[1].samples.is_empty());
    }
    /// A bone listed twice keeps its last entry (the Galka of Bastok, model
    /// 174: the first entry holds no tracks).
    #[test]
    fn the_last_entry_of_a_bone_stands() {
        let (b, r) = fixture();
        let (p, tail) = (&b[16..], 16 + 10 + 84);
        let mut twice = b[..tail].to_vec();
        twice[18..20].copy_from_slice(&2u16.to_le_bytes());
        // The second entry: the same bone, no samples, another constant.
        let mut second = p[10..94].to_vec();
        second[4..8].copy_from_slice(&0u32.to_le_bytes());
        second[20..24].copy_from_slice(&7f32.to_le_bytes());
        // The first entry's sample array moved past the second entry.
        twice[30..34].copy_from_slice(&42u32.to_le_bytes());
        twice.extend(second);
        twice.extend([0; 16]);
        let r = rom::ChunkHead {
            declared: ((twice.len() as u32).next_multiple_of(16) << 3) | 0x2b,
            ..r
        };
        twice.resize(twice.len().next_multiple_of(16), 0);
        let m = parse_record(&twice, &r).unwrap();
        assert_eq!(m.bones.len(), 1);
        assert_eq!(m.bones[0].rotation[0].constant, 7.);
        assert!(m.bones[0].rotation[0].samples.is_empty());
    }
    #[test]
    fn bounds_reject_bad_references_and_truncation() {
        let (b, r) = fixture();
        for n in 0..b.len() {
            assert!(parse_record(&b[..n], &r).is_err());
        }
        for reference in [1, u32::MAX, 100] {
            let mut bad = b.clone();
            bad[30..34].copy_from_slice(&reference.to_le_bytes());
            assert!(parse_record(&bad, &r).is_err());
        }
        let mut bad = b;
        bad[110..114].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(parse_record(&bad, &r).is_err());
    }
    #[test]
    fn owned_motion_tables_match_skeleton_indices() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut clips = 0;
        let mut samples = 0;
        for path in ["ROM/27/82.DAT", "ROM/32/58.DAT", "ROM/37/31.DAT"] {
            let b = std::fs::read(std::path::Path::new(&root).join(path)).unwrap();
            let s = crate::skeleton::collect(&b).unwrap();
            let motions = collect(&b).unwrap();
            for m in &motions {
                for bone in &m.bones {
                    assert!((bone.bone_index as usize) < s[0].bones.len());
                    for t in bone
                        .rotation
                        .iter()
                        .chain(&bone.translation)
                        .chain(&bone.scale)
                    {
                        assert!(t.samples.is_empty() || t.samples.len() == m.frame_count as usize);
                        samples += t.samples.len();
                    }
                }
            }
            clips += motions.len();
        }
        assert_eq!(clips, 390);
        assert_eq!(samples, 983462);
    }
}
