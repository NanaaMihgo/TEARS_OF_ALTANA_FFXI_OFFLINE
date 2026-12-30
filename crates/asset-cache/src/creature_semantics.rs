//! Optional separately versioned semantic table for an explicitly selected
//! owned creature rig. Integrity detects accidents, not malicious forgery.
use crate::{creature::Creature, external_decode::sha256, original_emote_particle::Point};
use formats::skeleton::Skeleton;

const MAGIC: &[u8; 8] = b"FFXICSM1";
const POINTS: usize = 128;
const BODY_BYTES: usize = 8 + 8 + 32 + 2 + POINTS * 26;
const TOTAL_BYTES: usize = BODY_BYTES + 32;

#[derive(Clone, Debug)]
pub struct Sidecar {
    creature_identity: u64,
    source_sha256: [u8; 32],
    bone_count: u16,
    points: Vec<Point>,
}
pub(crate) fn rig_digest(skeleton: &Skeleton) -> [u8; 32] {
    let mut data = b"ffxi-semantic-hierarchy-v1\0".to_vec();
    data.extend_from_slice(&(skeleton.bones.len() as u32).to_le_bytes());
    for bone in &skeleton.bones {
        data.extend_from_slice(&[bone.parent, bone.flags]);
        for value in bone.rotation.iter().chain(&bone.translation) {
            data.extend_from_slice(&value.to_bits().to_le_bytes());
        }
    }
    sha256(&data)
}
pub(crate) fn same_rig(a: &Skeleton, b: &Skeleton) -> bool {
    a.bones.len() == b.bones.len()
        && a.bones.iter().zip(&b.bones).all(|(a, b)| {
            a.parent == b.parent
                && a.flags == b.flags
                && a.rotation
                    .iter()
                    .zip(b.rotation)
                    .all(|(x, y)| x.to_bits() == y.to_bits())
                && a.translation
                    .iter()
                    .zip(b.translation)
                    .all(|(x, y)| x.to_bits() == y.to_bits())
        })
}
impl Sidecar {
    pub fn identity(&self) -> u64 {
        self.creature_identity
    }
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(TOTAL_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::decode(&bytes)
    }
    /// Create a new private sidecar; existing files are never replaced.
    pub fn write(&self, path: &std::path::Path) -> Result<(), String> {
        use std::io::Write;
        let bytes = self.encode()?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())
    }
    /// Construct from a selected original file only if its complete hierarchy
    /// exactly matches the rig actually carried by the converted creature.
    pub fn bake(creature: &Creature, source: &[u8]) -> Result<Self, String> {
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
        if !same_rig(&skeleton, &creature.character.skeleton) {
            return Err("semantic source does not match converted creature rig".into());
        }
        let table =
            formats::skeleton::parse_semantic_table(source, record).map_err(|e| e.to_string())?;
        let points: Vec<_> = table
            .points
            .into_iter()
            .enumerate()
            .map(|(index, p)| Point {
                index: index as u8,
                bone: p.bone,
                offset: p.offset,
                rotation: p.rotation,
            })
            .collect();
        let result = Self {
            creature_identity: creature.identity()?,
            source_sha256: sha256(source),
            bone_count: skeleton.bones.len() as u16,
            points,
        };
        result.validate()?;
        Ok(result)
    }
    fn validate(&self) -> Result<(), String> {
        if self.creature_identity == 0
            || self.bone_count == 0
            || self.bone_count > 256
            || self.points.len() != POINTS
            || self.points.iter().enumerate().any(|(i, p)| {
                usize::from(p.index) != i
                    || p.bone >= self.bone_count
                    || p.offset
                        .iter()
                        .chain(p.rotation.iter())
                        .any(|x| !x.is_finite())
            })
        {
            return Err("invalid creature semantic table".into());
        }
        Ok(())
    }
    /// Bind only to the same canonical converted creature, including its rig.
    pub fn points_for<'a>(&'a self, creature: &Creature) -> Result<&'a [Point], String> {
        self.validate()?;
        if creature.identity()? != self.creature_identity
            || creature.character.skeleton.bones.len() != usize::from(self.bone_count)
        {
            return Err("creature semantic identity mismatch".into());
        }
        Ok(&self.points)
    }
    pub fn source_sha256(&self) -> [u8; 32] {
        self.source_sha256
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut out = Vec::with_capacity(TOTAL_BYTES);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.creature_identity.to_le_bytes());
        out.extend_from_slice(&self.source_sha256);
        out.extend_from_slice(&self.bone_count.to_le_bytes());
        for p in &self.points {
            out.extend_from_slice(&p.bone.to_le_bytes());
            for f in p.rotation.iter().chain(p.offset.iter()) {
                out.extend_from_slice(&f.to_bits().to_le_bytes());
            }
        }
        out.extend_from_slice(&sha256(&out));
        Ok(out)
    }
    // slice::as_chunks requires Rust1.88; retain the declared1.87 baseline.
    #[allow(clippy::chunks_exact_to_as_chunks)]
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != TOTAL_BYTES
            || &bytes[..8] != MAGIC
            || sha256(&bytes[..BODY_BYTES]) != bytes[BODY_BYTES..]
        {
            return Err("invalid creature semantic sidecar framing or checksum".into());
        }
        let creature_identity = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        let source_sha256 = bytes[16..48].try_into().unwrap();
        let bone_count = u16::from_le_bytes(bytes[48..50].try_into().unwrap());
        let mut points = Vec::with_capacity(POINTS);
        for (i, chunk) in bytes[50..BODY_BYTES].chunks_exact(26).enumerate() {
            let bone = u16::from_le_bytes(chunk[..2].try_into().unwrap());
            let mut values = [0.; 6];
            for (value, raw) in values.iter_mut().zip(chunk[2..].chunks_exact(4)) {
                *value = f32::from_bits(u32::from_le_bytes(raw.try_into().unwrap()));
            }
            points.push(Point {
                index: i as u8,
                bone,
                rotation: values[..3].try_into().unwrap(),
                offset: values[3..].try_into().unwrap(),
            });
        }
        let result = Self {
            creature_identity,
            source_sha256,
            bone_count,
            points,
        };
        result.validate()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_effects::{
        holds::ActorHandle,
        semantic::{capture, Context},
    };
    use crate::original_emote_particle::Pose;
    use glam::{Mat4, Quat, Vec3};

    #[test]
    fn hierarchy_comparison_rejects_same_count_wrong_rig() {
        let bone = formats::skeleton::Bone {
            parent: 0,
            flags: 0,
            rotation: [0., 0., 0., 1.],
            translation: [0.; 3],
        };
        let a = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            bones: vec![bone],
            opaque_tail_len: 0,
        };
        let mut b = a.clone();
        assert!(same_rig(&a, &b));
        b.bones[0].translation[0] = 1.;
        assert!(!same_rig(&a, &b));
    }

    #[test]
    fn owned_semantic_tables_and_creature_sidecar() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        for (path, pelvis, bones) in [
            ("ROM/27/82.DAT", 25, 94),
            ("ROM/46/93.DAT", 72, 93),
            ("ROM/6/87.DAT", 2, 75),
        ] {
            let source = std::fs::read(root.join(path)).unwrap();
            let records = formats::rom::walk_chunks(&source).unwrap();
            let record = records.iter().find(|r| r.declared & 0x7f == 0x29).unwrap();
            let skeleton = formats::skeleton::parse_record(&source, record).unwrap();
            let table = formats::skeleton::parse_semantic_table(&source, record).unwrap();
            assert_eq!(skeleton.bones.len(), bones);
            assert_eq!(table.points[1].bone, pelvis);
            let points: Vec<_> = table
                .points
                .iter()
                .enumerate()
                .map(|(i, p)| Point {
                    index: i as u8,
                    bone: p.bone,
                    rotation: p.rotation,
                    offset: p.offset,
                })
                .collect();
            // Controlled palette exercises owned table bindings; it is not a
            // claim that these matrices sample the original animation.
            let mut palette = vec![Mat4::IDENTITY; bones];
            palette[usize::from(pelvis)] = Mat4::from_translation(Vec3::new(0., 4., 0.));
            let pose = Pose {
                world: Mat4::IDENTITY,
                bones: &palette,
                size: 1.,
                light: None,
                ground: None,
            };
            let context = Context {
                actor: ActorHandle {
                    entity: 1,
                    generation: 1,
                },
                rig_identity: crate::action_effects::semantic::RigIdentity::Creature(1),
                pose_revision: 1,
                pose,
                orientation: Quat::IDENTITY,
                model_scale: Vec3::ONE,
                zero_vertical: true,
            };
            let result = capture(&points, context).unwrap();
            assert_eq!(result.snapshot.points[1], Vec3::new(0., 4., 0.));
            assert_eq!(
                result.snapshot.points[2],
                Vec3::from_array(points[2].offset)
            );
            if path == "ROM/6/87.DAT" {
                let creature =
                    Creature::load_owned_candidate(root, std::path::Path::new(path)).unwrap();
                let creature = Creature::decode(&creature.encode().unwrap()).unwrap();
                let sidecar = Sidecar::bake(&creature, &source).unwrap();
                let bytes = sidecar.encode().unwrap();
                let decoded = Sidecar::decode(&bytes).unwrap();
                assert_eq!(decoded.points_for(&creature).unwrap()[1].bone(), 2);
                // Separately consume the selected creature's real owned move clip.
                let frame = creature.period(crate::creature::Motion::Move).unwrap() * 0.5;
                let actual = creature
                    .bone_frames(crate::creature::Motion::Move, frame)
                    .unwrap();
                let published = Pose {
                    world: Mat4::IDENTITY,
                    bones: &actual,
                    size: 1.,
                    light: None,
                    ground: None,
                };
                let captured = capture(
                    decoded.points_for(&creature).unwrap(),
                    Context {
                        pose: published,
                        rig_identity: crate::action_effects::semantic::RigIdentity::Creature(
                            creature.identity().unwrap(),
                        ),
                        ..context
                    },
                )
                .unwrap();
                let pelvis_point = &decoded.points_for(&creature).unwrap()[1];
                assert_eq!(
                    captured.snapshot.points[1],
                    actual[2].transform_point3(Vec3::from_array(pelvis_point.offset))
                );
                let mut bad = bytes;
                bad[60] ^= 1;
                assert!(Sidecar::decode(&bad).is_err());
                let mut wrong = creature.character;
                wrong.skeleton.bones[1].translation[0] += 1.;
                let wrong = crate::creature::Creature::of(wrong);
                assert!(Sidecar::bake(&wrong, &source).is_err());
                assert!(decoded.points_for(&wrong).is_err());
            }
        }
    }
}
