//! SPEC-horutoto-pc-event-motion-parts: exact canonical93 rig + five owned
//! invocation resources, mandatory disjoint83-core pair. No garment guess.
use crate::character::{self, AnimatedCharacter};
use formats::motion::Motion;
use std::collections::BTreeSet;

/// Constructed only from the actual original character's full closed bind
/// topology. Private fields prevent external bone-count/race assertions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaruEventRig {
    frame: u64,
}
impl TaruEventRig {
    pub(crate) fn from_character(character: &AnimatedCharacter) -> Result<Self, String> {
        let skeleton = &character.skeleton;
        let frame = character::bone_frame_fingerprint(skeleton);
        let canonical = world_core::appearance::profile_motion_identity(
            world_core::appearance::Appearance::TarutaruMale,
        );
        if !character.is_original()
            || skeleton.bones.len() != 93
            || frame != canonical
            || skeleton.bones[83..].iter().any(|b| b.parent != 72)
        {
            return Err("Not the exact canonical original Tarutaru93 event rig".into());
        }
        character::bind_pose(skeleton).map_err(|e| e.to_string())?;
        Ok(Self { frame })
    }
    pub fn identity(&self) -> u64 {
        self.frame
    }
    pub const fn certified_file(file: u32) -> bool {
        matches!(file, 32269 | 32441 | 32443 | 32445 | 32752)
    }
    pub(crate) fn require_source(&self, file: u32, bytes: &[u8]) -> Result<(), String> {
        let (length, hash) = match file {
            32269 => (
                334528,
                "8d43a547974bbbc1cd597ecde7aed18eaa1efff48e6195f25aa0ed85dc6823b8",
            ),
            32441 => (
                595104,
                "c1b0c243a967f7f3ab7c12b3480953fd19ccc2e432a791c75bf3d58f601052ff",
            ),
            32443 => (
                272800,
                "f7861f8acf76a7f4535f059f414223935d9c88cc1ad6d48f6c6c29cd0d4f6e35",
            ),
            32445 => (
                289024,
                "068882834483a6d049544551db7adce4ea17114c7b38e3e8ef30f5d71caba54c",
            ),
            32752 => (
                496512,
                "9bf5d74b2f33a3635240ea9474b31e4a4b5c8a9a2f2f3e77e4321123c065b04b",
            ),
            _ => return Err("Uncertified Tarutaru PC event resource".into()),
        };
        if self.frame
            != world_core::appearance::profile_motion_identity(
                world_core::appearance::Appearance::TarutaruMale,
            )
            || bytes.len() != length
            || crate::external_decode::sha256(bytes) != super::sha256_bytes(hash)?
        {
            return Err("Tarutaru event resource identity differs from owned proof".into());
        }
        Ok(())
    }
}

pub(super) fn validate_core(parts: &[Motion]) -> Result<(), String> {
    if parts.len() != 2 {
        return Err("Tarutaru event requires mandatory0/1 pair".into());
    }
    for (part, clip) in parts.iter().enumerate() {
        let expected: BTreeSet<u32> = if part == 0 {
            [0, 1, 2].into_iter().chain(72..83).collect()
        } else {
            (3..72).collect()
        };
        let actual: BTreeSet<u32> = clip.bones.iter().map(|b| b.bone_index).collect();
        if clip.tag[3] != b'0' + part as u8
            || actual != expected
            || actual.len() != clip.bones.len()
            || clip.bones.iter().any(|b| b.bone_index >= 93)
        {
            return Err("Tarutaru event core track/part partition differs".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        character::{original_global_pose, sample_original_locals, LocalPose},
        original_blend::Command,
        original_emote::{EventRoutine, Step},
    };
    use formats::{
        motion::{BoneTracks, Track},
        skeleton::{Bone, Skeleton},
    };
    fn skeleton() -> Skeleton {
        Skeleton {
            tag: *b"tar ",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: (0..93)
                .map(|i| Bone {
                    parent: if i >= 83 { 72 } else { 0 },
                    flags: 0,
                    rotation: [0., 0., 0., 1.],
                    translation: if i >= 83 { [0., 2., 0.] } else { [0., 0., 0.] },
                })
                .collect(),
        }
    }
    fn motion(part: u8) -> Motion {
        let indices: Vec<u32> = match part {
            0 => [0, 1, 2].into_iter().chain(72..83).collect(),
            1 => (3..72).collect(),
            _ => (83..93).collect(),
        };
        let t = |constant| Track {
            reference: 0,
            constant,
            samples: vec![],
        };
        Motion {
            tag: [b't', b'l', b'k', b'0' + part],
            record_offset: 0,
            header_word: 0,
            frame_count: 2,
            timing: 1.,
            bones: indices
                .into_iter()
                .map(|bone_index| BoneTracks {
                    bone_index,
                    rotation: [t(0.), t(0.), t(0.), t(1.)],
                    translation: [
                        t(if part == 0 && bone_index == 72 {
                            3.
                        } else if part == 2 {
                            7.
                        } else {
                            0.
                        }),
                        t(0.),
                        t(0.),
                    ],
                    scale: [t(1.), t(1.), t(1.)],
                })
                .collect(),
        }
    }
    #[test]
    fn taru_event_core_partition_rejects_missing_wrong_duplicate_and_tail_tracks() {
        let pair = vec![motion(0), motion(1)];
        validate_core(&pair).unwrap();
        assert!(validate_core(&pair[..1]).is_err());
        for index in [82, 83, 93] {
            let mut wrong = pair.clone();
            wrong[1].bones[0].bone_index = index;
            assert!(validate_core(&wrong).is_err());
        }
        let mut duplicate = pair.clone();
        duplicate[0].bones[0].bone_index = 1;
        assert!(validate_core(&duplicate).is_err());
        let mut literal = pair;
        literal[1].tag[3] = b'2';
        assert!(validate_core(&literal).is_err());
    }
    #[test]
    fn taru_event_sparse_core_preserves_all_ten_supplied_tail_locals_and_parent_bind() {
        // Synthetic sampling test ONLY: no proof is constructed and this
        // skeleton cannot pass canonical rig admission.
        let skeleton = skeleton();
        let base = sample_original_locals(&skeleton, &[&motion(2)], 0.).unwrap();
        let character = AnimatedCharacter {
            binding: Default::default(),
            skeleton: skeleton.clone(),
            parts: vec![],
            clips: vec![],
            images: vec![],
            alternate_surface: None,
            original: None,
        };
        assert!(character.canonical_taru_event_rig().is_err());
        let routine = EventRoutine {
            steps: vec![Step {
                family: *b"tlk",
                start: 0,
                command: Command::new(60, 0, 0),
                loops: 0,
            }],
            clips: vec![vec![motion(0), motion(1)]],
            selectors: vec![*b"tlk?"],
            unresolved: vec![],
            taru_core_only: true,
        };
        assert!(
            character.event_local_rig(&routine, &base, 10.).is_err(),
            "synthetic93 never borrows the actual canonical proof"
        );
        let layers = routine
            .layers(0)
            .unwrap()
            .iter()
            .map(|m| (m, 0., false))
            .collect::<Vec<_>>();
        let sampled: LocalPose = AnimatedCharacter::over(&skeleton, &base, &layers).unwrap();
        let globals = original_global_pose(&skeleton, &sampled, &[]).unwrap();
        // Core parent72 moves by3; the existing tail contribution7 and bind2
        // remain inherited, instead of resetting the tail to its bind alone.
        for joint in &globals[83..93] {
            assert!(joint
                .w_axis
                .truncate()
                .abs_diff_eq(glam::Vec3::new(10., 2., 0.), 1e-5));
        }
        assert_eq!(globals.len(), 93);
    }
    #[test]
    fn taru_event_owned_rig_sources_selectors_and_corruption_admission() {
        let Some(registry) = std::env::var_os("FFXI_AVATAR_TEST_REGISTRY") else {
            return;
        };
        let Some(events) = std::env::var_os("FFXI_EVENTS") else {
            return;
        };
        let registry = crate::avatar::Registry::read(std::path::Path::new(&registry)).unwrap();
        let events = crate::events::read(std::path::Path::new(&events)).unwrap();
        use world_core::appearance::{Appearance, BodyKey};
        for body in [BodyKey::TarutaruMale, BodyKey::TarutaruFemale] {
            let character = registry
                .character(body.appearance(Appearance::TarutaruMale.implied_look()))
                .unwrap();
            let proof = character.canonical_taru_event_rig().unwrap();
            assert_eq!(character.bone_count(), 93);
            assert_eq!(proof.identity(), 0x960bfa785f021a59);
            for (file, names) in [
                (
                    32269,
                    &[*b"tlk0", *b"tlk1", *b"kbk0", *b"kbk1", *b"spp0", *b"spp1"][..],
                ),
                (32441, &[*b"iro0", *b"tlk0"][..]),
                (32443, &[*b"gmn0"][..]),
                (32445, &[*b"msu0", *b"msu1", *b"nmo0"][..]),
                (32752, &[*b"tlk0"][..]),
            ] {
                let bytes = &events.motions[&file];
                for name in names {
                    let routine =
                        EventRoutine::resolve_taru_pc_core(bytes, file, *name, &proof).unwrap();
                    assert!(routine.taru_core_only());
                    for parts in &routine.clips {
                        validate_core(parts).unwrap();
                    }
                    let base =
                        sample_original_locals(&character.skeleton, &[&motion(2)], 0.).unwrap();
                    let sampled = character.event_local(&routine, &base, 10.).unwrap();
                    let before = original_global_pose(&character.skeleton, &base, &[]).unwrap();
                    let after = original_global_pose(&character.skeleton, &sampled, &[]).unwrap();
                    for joint in 83..93 {
                        assert!(
                            (before[72].inverse() * before[joint])
                                .abs_diff_eq(after[72].inverse() * after[joint], 1e-4),
                            "actual event sampler must preserve tail local{joint}"
                        );
                    }
                    assert_eq!(after.len(), 93);
                    assert!(
                        EventRoutine::resolve(bytes, *name, 93).is_err(),
                        "generic fit guard remains strict"
                    );
                }
                let mut changed = bytes.to_vec();
                changed[32] ^= 1;
                assert!(
                    EventRoutine::resolve_taru_pc_core(&changed, file, names[0], &proof).is_err()
                );
                assert!(EventRoutine::resolve_taru_pc_core(bytes, 1, names[0], &proof).is_err());
            }
            for corrupt in [0, 72, 83, 92] {
                let mut changed = crate::avatar::decode(
                    &crate::avatar::encode_for(
                        body.appearance(Appearance::TarutaruMale.implied_look()),
                        &character,
                    )
                    .unwrap(),
                )
                .unwrap();
                changed.skeleton.bones[corrupt].translation[0] += 0.125;
                assert!(changed.canonical_taru_event_rig().is_err());
            }
            let mut corrupt_cache = crate::avatar::encode_for(
                body.appearance(Appearance::TarutaruMale.implied_look()),
                &character,
            )
            .unwrap();
            // Even a recomputed outer checksum cannot certify changed bind
            // bytes against the cache's immutable source assembly identity.
            corrupt_cache[44 + 83 * 30 + 2] ^= 1;
            let end = corrupt_cache.len() - 8;
            let checksum = world_core::area::fingerprint(&corrupt_cache[..end]);
            corrupt_cache[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(crate::avatar::decode(&corrupt_cache).is_err());
        }
        if let Some(other) = registry.presentation(BodyKey::HumeMale) {
            assert!(other.canonical_taru_event_rig().is_err());
            let taru = registry.character(Appearance::TarutaruMale).unwrap();
            let rig = taru.canonical_taru_event_rig().unwrap();
            let routine =
                EventRoutine::resolve_taru_pc_core(&events.motions[&32269], 32269, *b"tlk0", &rig)
                    .unwrap();
            let base = sample_original_locals(&other.skeleton, &[], 0.).unwrap();
            assert!(
                other.event_local(&routine, &base, 10.).is_err(),
                "valid proof cannot be replayed on another consuming rig"
            );
        }
    }
}
