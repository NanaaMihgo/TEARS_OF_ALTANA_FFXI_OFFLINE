//! Separately baked semantic positions bound to the actual converted PC rig.
//! This is local cache integrity, not authentication or a race inference.
use crate::{
    character::AnimatedCharacter, creature_semantics::same_rig, external_decode::sha256,
    original_emote_particle::Point,
};
use std::path::Path;
const MAGIC: &[u8; 8] = b"FFXIPSM1";
const BODY: usize = 8 + 32 + 32 + 2 + 128 * 26;
const TOTAL: usize = BODY + 32;
#[derive(Clone, Debug)]
pub struct Sidecar {
    rig: [u8; 32],
    source: [u8; 32],
    bones: u16,
    points: Vec<Point>,
}
impl Sidecar {
    pub fn bake(character: &AnimatedCharacter, source: &[u8]) -> Result<Self, String> {
        if source.len() > 16 * 1024 * 1024 {
            return Err("semantic source exceeds bound".into());
        }
        let records = formats::rom::walk_chunks(source).map_err(|e| e.to_string())?;
        let mut records = records.iter().filter(|r| r.declared & 0x7f == 0x29);
        let record = records.next().ok_or("semantic source missing skeleton")?;
        if records.next().is_some() {
            return Err("semantic source has multiple skeletons".into());
        }
        let skeleton =
            formats::skeleton::parse_record(source, record).map_err(|e| e.to_string())?;
        if !same_rig(&skeleton, &character.skeleton) {
            return Err("semantic source does not match converted PC rig".into());
        }
        let table =
            formats::skeleton::parse_semantic_table(source, record).map_err(|e| e.to_string())?;
        let points = table
            .points
            .into_iter()
            .enumerate()
            .map(|(index, p)| Point {
                index: index as u8,
                bone: p.bone,
                rotation: p.rotation,
                offset: p.offset,
            })
            .collect();
        let result = Self {
            rig: character.semantic_rig_identity(),
            source: sha256(source),
            bones: skeleton.bones.len() as u16,
            points,
        };
        result.validate()?;
        Ok(result)
    }
    fn validate(&self) -> Result<(), String> {
        if self.rig == [0; 32]
            || self.bones == 0
            || self.bones > 256
            || self.points.len() != 128
            || self.points.iter().enumerate().any(|(i, p)| {
                usize::from(p.index) != i
                    || p.bone >= self.bones
                    || p.rotation.iter().chain(&p.offset).any(|x| !x.is_finite())
            })
        {
            return Err("invalid PC semantic sidecar".into());
        }
        Ok(())
    }
    pub fn identity(&self) -> [u8; 32] {
        self.rig
    }
    pub fn points_for<'a>(&'a self, character: &AnimatedCharacter) -> Result<&'a [Point], String> {
        self.validate()?;
        if character.semantic_rig_identity() != self.rig
            || character.bone_count() != usize::from(self.bones)
        {
            return Err("PC semantic rig identity mismatch".into());
        }
        Ok(&self.points)
    }
    /// Exact comparison; a race label alone is not sufficient.
    pub fn matches_points(&self, points: &[Point]) -> bool {
        points.len() == self.points.len()
            && points.iter().zip(&self.points).all(|(a, b)| {
                a.index == b.index
                    && a.bone == b.bone
                    && a.rotation
                        .iter()
                        .chain(&a.offset)
                        .zip(b.rotation.iter().chain(&b.offset))
                        .all(|(x, y)| x.to_bits() == y.to_bits())
            })
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut bytes = Vec::with_capacity(TOTAL);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.rig);
        bytes.extend_from_slice(&self.source);
        bytes.extend_from_slice(&self.bones.to_le_bytes());
        for p in &self.points {
            bytes.extend_from_slice(&p.bone.to_le_bytes());
            for v in p.rotation.iter().chain(&p.offset) {
                bytes.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }
        let digest = sha256(&bytes);
        bytes.extend_from_slice(&digest);
        Ok(bytes)
    }
    // slice::as_chunks requires Rust1.88; retain the declared1.87 baseline.
    #[allow(clippy::chunks_exact_to_as_chunks)]
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != TOTAL || &bytes[..8] != MAGIC || sha256(&bytes[..BODY]) != bytes[BODY..] {
            return Err("invalid PC semantic framing or checksum".into());
        }
        let rig = bytes[8..40].try_into().unwrap();
        let source = bytes[40..72].try_into().unwrap();
        let bones = u16::from_le_bytes(bytes[72..74].try_into().unwrap());
        let mut points = Vec::with_capacity(128);
        for (i, c) in bytes[74..BODY].chunks_exact(26).enumerate() {
            let bone = u16::from_le_bytes(c[..2].try_into().unwrap());
            let mut v = [0.; 6];
            for (out, raw) in v.iter_mut().zip(c[2..].chunks_exact(4)) {
                *out = f32::from_bits(u32::from_le_bytes(raw.try_into().unwrap()));
            }
            points.push(Point {
                index: i as u8,
                bone,
                rotation: v[..3].try_into().unwrap(),
                offset: v[3..].try_into().unwrap(),
            });
        }
        let result = Self {
            rig,
            source,
            bones,
            points,
        };
        result.validate()?;
        Ok(result)
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(TOTAL as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::decode(&bytes)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        use std::io::Write;
        let bytes = self.encode()?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owned_pc_table_binds_exact_hierarchy_and_preserves_bits() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let source = std::fs::read(root.join("ROM/46/93.DAT")).unwrap();
        let character =
            crate::rig_probe::load_owned(root, crate::rig_probe::Candidate::TaruRaw93).unwrap();
        let sidecar = Sidecar::bake(&character, &source).unwrap();
        assert_eq!(sidecar.points_for(&character).unwrap()[1].bone(), 72);
        let bytes = sidecar.encode().unwrap();
        let restored = Sidecar::decode(&bytes).unwrap();
        assert!(restored.matches_points(sidecar.points_for(&character).unwrap()));
        let alternate =
            crate::rig_probe::load_owned(root, crate::rig_probe::Candidate::TaruAlternateHeadRaw93)
                .unwrap();
        assert!(restored.points_for(&alternate).is_ok());
        let mut wrong = alternate;
        wrong.skeleton.bones[1].translation[0] += 1.;
        assert!(Sidecar::bake(&wrong, &source).is_err());
        assert!(restored.points_for(&wrong).is_err());
        let mut wrong_points = restored.points.clone();
        wrong_points[1].offset[0] = f32::from_bits(wrong_points[1].offset[0].to_bits() ^ 1);
        assert!(!restored.matches_points(&wrong_points));
        let mut damaged = bytes;
        damaged[100] ^= 1;
        assert!(Sidecar::decode(&damaged).is_err());
    }
}
