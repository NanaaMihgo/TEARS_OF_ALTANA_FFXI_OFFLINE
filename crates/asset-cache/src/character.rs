//! Character bind-pose assembly from owned type-0x29/0x2a records.
//! Observed binding pairs and symmetry documented in steam-client-layout.md.
//! Material/texture rendering remains a separate work item.

use crate::original_armory::{Armament, Armory, Stance};
use engine::mesh::{MeshData, MeshVertex};
use formats::{
    motion::{Motion, Track},
    skeleton::Skeleton,
    skinned::CharacterMesh,
};
use glam::{Mat4, Quat, Vec3};
use world_core::appearance::{self, CalibrationDefinition, FramePolicy};

const RIG_FILE_LIMIT: usize = 8 * 1024 * 1024;
const RIG_TOTAL_LIMIT: usize = 32 * 1024 * 1024;

/// One immutable read per canonical asset, including skeleton/motion overlap.
/// Preflight the complete manifest before allocating any asset byte buffers.
struct OwnedRigAssets {
    paths: std::collections::BTreeMap<String, std::path::PathBuf>,
    bytes: std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
}

fn same_rig_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (a.dev(), a.ino(), a.ctime(), a.ctime_nsec())
            != (b.dev(), b.ino(), b.ctime(), b.ctime_nsec())
        {
            return false;
        }
    }
    a.is_file()
        && b.is_file()
        && a.len() == b.len()
        && matches!((a.modified(), b.modified()), (Ok(a), Ok(b)) if a == b)
}

fn read_rig_stream(
    mut reader: impl std::io::Read,
    expected: usize,
) -> Result<Vec<u8>, CharacterError> {
    use std::io::Read;
    if expected > RIG_FILE_LIMIT {
        return Err(CharacterError::Invalid("rig asset exceeds file limit"));
    }
    // Metadata is not a stream bound: a file may grow after preflight. One
    // sentinel byte detects that race without reading an unbounded stream.
    let mut bytes = Vec::with_capacity(expected);
    (&mut reader)
        .take(expected as u64)
        .read_to_end(&mut bytes)?;
    let mut sentinel = [0u8; 1];
    if bytes.len() != expected || reader.read(&mut sentinel)? != 0 {
        return Err(CharacterError::Invalid("rig asset changed during read"));
    }
    Ok(bytes)
}

fn verify_rig_handle(file: &std::fs::File, path: &std::path::Path) -> Result<(), CharacterError> {
    // On Linux, also inspect the opened descriptor rather than trusting a
    // second path lookup after a directory/symlink rename race.
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        let opened = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
        if opened != path {
            return Err(CharacterError::Invalid("rig asset changed during read"));
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (file, path);
    Ok(())
}

impl OwnedRigAssets {
    fn load(root: &std::path::Path, relatives: &[&str]) -> Result<Self, CharacterError> {
        for relative in relatives {
            let path = std::path::Path::new(relative);
            if path.as_os_str().is_empty()
                || path.is_absolute()
                || path
                    .components()
                    .any(|c| !matches!(c, std::path::Component::Normal(_)))
            {
                return Err(CharacterError::Invalid("rig path escapes asset root"));
            }
        }
        let root = root.canonicalize()?;
        if !root.is_dir() {
            return Err(CharacterError::Invalid("rig asset root is not a directory"));
        }
        let mut paths = std::collections::BTreeMap::new();
        let mut pending = std::collections::BTreeMap::new();
        let mut total = 0usize;
        for relative in relatives {
            let path = root.join(relative).canonicalize()?;
            if !path.starts_with(&root) {
                return Err(CharacterError::Invalid("rig path escapes asset root"));
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = pending.entry(path.clone()) {
                let metadata = std::fs::metadata(&path)?;
                if !metadata.is_file() {
                    return Err(CharacterError::Invalid("rig asset is not a regular file"));
                }
                if metadata.len() > RIG_FILE_LIMIT as u64 {
                    return Err(CharacterError::Invalid("rig asset exceeds file limit"));
                }
                total += metadata.len() as usize;
                if total > RIG_TOTAL_LIMIT {
                    return Err(CharacterError::Invalid("rig assets exceed aggregate limit"));
                }
                entry.insert(metadata);
            }
            paths.insert((*relative).to_owned(), path);
        }
        let mut bytes = std::collections::BTreeMap::new();
        for (path, before) in pending {
            let file = std::fs::File::open(&path)?;
            verify_rig_handle(&file, &path)?;
            if !same_rig_file(&before, &file.metadata()?) {
                return Err(CharacterError::Invalid("rig asset changed during read"));
            }
            let data = read_rig_stream(&file, before.len() as usize)?;
            verify_rig_handle(&file, &path)?;
            if !same_rig_file(&before, &file.metadata()?)
                || path.canonicalize()? != path
                || !same_rig_file(&before, &std::fs::metadata(&path)?)
            {
                return Err(CharacterError::Invalid("rig asset changed during read"));
            }
            bytes.insert(path, data);
        }
        Ok(Self { paths, bytes })
    }

    fn get(&self, relative: &str) -> Result<&[u8], CharacterError> {
        self.paths
            .get(relative)
            .and_then(|path| self.bytes.get(path))
            .map(Vec::as_slice)
            .ok_or(CharacterError::Invalid("rig asset missing from manifest"))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CharacterError {
    #[error(transparent)]
    Format(#[from] formats::FormatError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("invalid character assembly: {0}")]
    Invalid(&'static str),
}

pub fn bind_pose(skeleton: &Skeleton) -> Result<Vec<Mat4>, CharacterError> {
    sample_pose(skeleton, &[], 0.)
}

fn sample_track(track: &Track, frame: usize, fallback: f32) -> Result<f32, CharacterError> {
    let value = if track.reference == 0x80000000 {
        fallback
    } else if track.samples.is_empty() {
        track.constant
    } else {
        *track
            .samples
            .get(frame)
            .ok_or(CharacterError::Invalid("motion sample outside track"))?
    };
    if !value.is_finite() {
        return Err(CharacterError::Invalid("nonfinite motion value"));
    }
    Ok(value)
}

/// Sampled local joint transforms. Blend before hierarchy evaluation to preserve rigid joints.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalPose {
    joints: Vec<JointTransform>,
}
#[derive(Clone, Debug, PartialEq)]
struct JointTransform {
    scale: Vec3,
    rotation: Quat,
    translation: Vec3,
}
impl LocalPose {
    /// Exact local transforms in skeleton order, bounded to the rig limit.
    pub fn checkpoint_joints(&self) -> Vec<([f32; 3], [f32; 4], [f32; 3])> {
        self.joints
            .iter()
            .map(|j| {
                (
                    j.scale.to_array(),
                    j.rotation.to_array(),
                    j.translation.to_array(),
                )
            })
            .collect()
    }
    pub fn from_checkpoint_joints(
        joints: Vec<([f32; 3], [f32; 4], [f32; 3])>,
        bones: usize,
    ) -> Result<Self, CharacterError> {
        if bones == 0 || bones > 256 || joints.len() != bones {
            return Err(CharacterError::Invalid("invalid checkpoint pose extent"));
        }
        let mut out = Vec::with_capacity(bones);
        for (scale, rotation, translation) in joints {
            let scale = Vec3::from_array(scale);
            let rotation = Quat::from_array(rotation);
            let translation = Vec3::from_array(translation);
            if !scale.is_finite()
                || !rotation.is_finite()
                || !translation.is_finite()
                || (rotation.length_squared() - 1.).abs() > 1e-4
            {
                return Err(CharacterError::Invalid("invalid checkpoint pose joint"));
            }
            out.push(JointTransform {
                scale,
                rotation,
                translation,
            });
        }
        Ok(Self { joints: out })
    }
    pub fn blend(&self, target: &Self, amount: f32) -> Result<Self, CharacterError> {
        if !amount.is_finite()
            || !(0. ..=1.).contains(&amount)
            || self.joints.len() != target.joints.len()
        {
            return Err(CharacterError::Invalid("invalid local pose blend"));
        }
        if amount == 0. {
            return Ok(self.clone());
        }
        if amount == 1. {
            return Ok(target.clone());
        }
        Ok(Self {
            joints: self
                .joints
                .iter()
                .zip(&target.joints)
                .map(|(a, b)| JointTransform {
                    scale: a.scale.lerp(b.scale, amount),
                    rotation: a.rotation.slerp(b.rotation, amount).normalize(),
                    translation: a.translation.lerp(b.translation, amount),
                })
                .collect(),
        })
    }
    /// Stage S3n original layer mix (SPEC-motion-blend §1.1): linear
    /// translation and scale, quaternion lerp taking the short way (sign
    /// fix), renormalised. No easing; weights outside [0, 1] are clamped.
    pub fn mix_original(&self, target: &Self, amount: f32) -> Result<Self, CharacterError> {
        if !amount.is_finite() || self.joints.len() != target.joints.len() {
            return Err(CharacterError::Invalid("invalid original layer mix"));
        }
        let amount = amount.clamp(0., 1.);
        if amount == 0. {
            return Ok(self.clone());
        }
        if amount == 1. {
            return Ok(target.clone());
        }
        Ok(Self {
            joints: self
                .joints
                .iter()
                .zip(&target.joints)
                .map(|(a, b)| {
                    let to = if a.rotation.dot(b.rotation) < 0. {
                        -b.rotation
                    } else {
                        b.rotation
                    };
                    JointTransform {
                        scale: a.scale.lerp(b.scale, amount),
                        rotation: a.rotation.lerp(to, amount).normalize(),
                        translation: a.translation.lerp(b.translation, amount),
                    }
                })
                .collect(),
        })
    }
}
pub(crate) fn global_pose(
    skeleton: &Skeleton,
    locals: &LocalPose,
) -> Result<Vec<Mat4>, CharacterError> {
    global_pose_with_frames(skeleton, locals, &[])
}

/// Original PC hierarchy: inherit componentwise scale separately from rigid
/// frames, scale joint offsets by the parent's cumulative scale, then apply
/// scale to the completed frames. Owned client 0x100339b0 uses these three
/// passes. Ordinary parent * TRS introduces shear and gives different results.
/// Grip pairs are (destination joint, source hand joint), not skinned matrices:
/// the source local scale and rigid frame are copied independently. Keep this
/// convention separate from existing admitted character caches.
pub(crate) fn original_global_pose(
    skeleton: &Skeleton,
    locals: &LocalPose,
    grips: &[(usize, usize)],
) -> Result<Vec<Mat4>, CharacterError> {
    let count = skeleton.bones.len();
    if count == 0 || count != locals.joints.len() || grips.len() > 2 {
        return Err(CharacterError::Invalid("invalid original pose extent"));
    }
    for (i, (bone, joint)) in skeleton.bones.iter().zip(&locals.joints).enumerate() {
        if (i == 0 && bone.parent != 0) || (i > 0 && usize::from(bone.parent) >= i) {
            return Err(CharacterError::Invalid("invalid original skeleton parent"));
        }
        if !joint.scale.is_finite()
            || !joint.translation.is_finite()
            || !joint.rotation.is_finite()
            || (joint.rotation.length_squared() - 1.).abs() > 1e-4
        {
            return Err(CharacterError::Invalid("invalid original local transform"));
        }
    }
    let mut affected = vec![false; count];
    for &(destination, source) in grips {
        if destination == 0 || destination >= count || source >= count || affected[destination] {
            return Err(CharacterError::Invalid("invalid original grip joints"));
        }
        affected[destination] = true;
    }
    for i in 1..count {
        affected[i] |= affected[usize::from(skeleton.bones[i].parent)];
    }
    // The source frame must exist before the attachment pass. Reject cycles
    // and interdependent overrides instead of depending on their input order.
    if grips.iter().any(|&(_, source)| affected[source]) {
        return Err(CharacterError::Invalid("dependent original grip source"));
    }
    let mut scales = vec![Vec3::ONE; count];
    let mut rigid = vec![Mat4::IDENTITY; count];
    for i in 0..count {
        let scale_joint = grips
            .iter()
            .find(|&&(destination, _)| destination == i)
            .map_or(i, |&(_, source)| source);
        let parent = usize::from(skeleton.bones[i].parent);
        scales[i] =
            locals.joints[scale_joint].scale * if i == 0 { Vec3::ONE } else { scales[parent] };
        if !scales[i].is_finite() {
            return Err(CharacterError::Invalid("original inherited scale overflow"));
        }
        if !affected[i] {
            let joint = &locals.joints[i];
            rigid[i] = if i == 0 {
                Mat4::from_rotation_translation(joint.rotation, joint.translation)
            } else {
                rigid[parent]
                    * Mat4::from_rotation_translation(
                        joint.rotation,
                        joint.translation * scales[parent],
                    )
            };
        }
    }
    for i in 1..count {
        if affected[i] {
            rigid[i] = if let Some(&(_, source)) = grips.iter().find(|&&(d, _)| d == i) {
                rigid[source]
            } else {
                let joint = &locals.joints[i];
                let parent = usize::from(skeleton.bones[i].parent);
                rigid[parent]
                    * Mat4::from_rotation_translation(
                        joint.rotation,
                        joint.translation * scales[parent],
                    )
            };
        }
    }
    rigid
        .into_iter()
        .zip(scales)
        .map(|(frame, scale)| {
            let matrix = frame * Mat4::from_scale(scale);
            if matrix.is_finite() {
                Ok(matrix)
            } else {
                Err(CharacterError::Invalid("original frame overflow"))
            }
        })
        .collect()
}

/// Legacy parent-times-TRS hierarchy with optional world-frame replacement.
/// Ordinary actor poses supply no overrides. Original PC proofs instead use
/// `original_global_pose`, which keeps rigid frames and inherited scale separate.
pub(crate) fn global_pose_with_frames(
    skeleton: &Skeleton,
    locals: &LocalPose,
    frames: &[(usize, Mat4)],
) -> Result<Vec<Mat4>, CharacterError> {
    if skeleton.bones.len() != locals.joints.len() {
        return Err(CharacterError::Invalid("local pose outside skeleton"));
    }
    for (at, (bone, frame)) in frames.iter().enumerate() {
        if *bone == 0
            || *bone >= skeleton.bones.len()
            || !frame.is_finite()
            || frame.determinant().abs() < 1e-6
            || frames[..at].iter().any(|(previous, _)| previous == bone)
        {
            return Err(CharacterError::Invalid("invalid attachment frame override"));
        }
    }
    let mut pose: Vec<Mat4> = Vec::with_capacity(skeleton.bones.len());
    for (i, (bone, joint)) in skeleton.bones.iter().zip(&locals.joints).enumerate() {
        if (i == 0 && bone.parent != 0) || (i > 0 && bone.parent as usize >= i) {
            return Err(CharacterError::Invalid("invalid skeleton parent"));
        }
        let local =
            Mat4::from_scale_rotation_translation(joint.scale, joint.rotation, joint.translation);
        if !local.is_finite() {
            return Err(CharacterError::Invalid("nonfinite sampled transform"));
        }
        pose.push(
            if let Some((_, frame)) = frames.iter().find(|(bone, _)| *bone == i) {
                *frame
            } else if i == 0 {
                local
            } else {
                pose[bone.parent as usize] * local
            },
        );
    }
    Ok(pose)
}
/// Additive local motion over bind pose, evaluated through the hierarchy.
pub fn sample_pose(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
) -> Result<Vec<Mat4>, CharacterError> {
    global_pose(skeleton, &sample_locals(skeleton, clips, frame, true)?)
}

/// Additive local motion over the bind pose, clamped to each clip's first/last
/// sample so a one-shot animation can hold its terminal pose.
pub fn sample_pose_clamped(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
) -> Result<Vec<Mat4>, CharacterError> {
    global_pose(skeleton, &sample_locals(skeleton, clips, frame, false)?)
}
pub(crate) fn sample_locals(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
    looping: bool,
) -> Result<LocalPose, CharacterError> {
    sample_locals_order(skeleton, clips, frame, looping, false, false)
}

/// Owned client 0x10033800/0x10031d30 composes motion * bind, then normalizes.
/// Kept separate from the frozen legacy body presentation convention.
pub(crate) fn sample_original_locals(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
) -> Result<LocalPose, CharacterError> {
    sample_locals_order(skeleton, clips, frame, false, true, false)
}

/// Monster rigs (type-0x2b clips on their own skeletons): the client's
/// motion · bind composition with the original hierarchy, sampled at a
/// stored frame (looping or clamped). Before Gate F1 creatures used the
/// legacy bind · motion order, which bends every joint whose bind rotation
/// is not the identity about the wrong axes once a clip rotates it far
/// (attack and death clips: arms folding into the body, weapons sideways).
pub(crate) fn sample_creature_pose(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
    looping: bool,
) -> Result<Vec<Mat4>, CharacterError> {
    let locals = sample_creature_locals(skeleton, clips, frame, looping)?;
    original_global_pose(skeleton, &locals, &[])
}

pub(crate) fn sample_creature_locals(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
    looping: bool,
) -> Result<LocalPose, CharacterError> {
    sample_locals_order(skeleton, clips, frame, looping, true, false)
}

/// [`sample_creature_locals`] of clips that each stand at their own frame.
pub(crate) fn sample_creature_layers(
    skeleton: &Skeleton,
    clips: &[(&Motion, f32)],
) -> Result<LocalPose, CharacterError> {
    let layers: Vec<_> = clips.iter().map(|(c, at)| (*c, *at, false)).collect();
    sample_layers(skeleton, &layers, true, false)
}

/// A shared source clock, with each part retaining its own stored key rate.
/// Owned controller 0x10019ab0 advances each clip by rate * shared delta (and
/// shared playback speed); it does not require equal part lengths or rates.
/// The proof clock uses units before that common delta/speed factor. This is
/// clamped sampling, not execution of the original loop/blend/effect schedule.
pub(crate) fn sample_original_timed_locals(
    skeleton: &Skeleton,
    clips: &[&Motion],
    time: f32,
) -> Result<LocalPose, CharacterError> {
    if !time.is_finite() || time < 0. {
        return Err(CharacterError::Invalid("invalid original source time"));
    }
    sample_locals_order(skeleton, clips, time, false, true, true)
}

pub(crate) fn sample_original_pose_clamped(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
) -> Result<Vec<Mat4>, CharacterError> {
    original_global_pose(
        skeleton,
        &sample_original_locals(skeleton, clips, frame)?,
        &[],
    )
}

fn sample_locals_order(
    skeleton: &Skeleton,
    clips: &[&Motion],
    frame: f32,
    looping: bool,
    original: bool,
    source_time: bool,
) -> Result<LocalPose, CharacterError> {
    if !frame.is_finite() {
        return Err(CharacterError::Invalid("nonfinite animation frame"));
    }
    let layers: Vec<_> = clips.iter().map(|c| (*c, frame, looping)).collect();
    sample_layers(skeleton, &layers, original, source_time)
}

/// re688: one play of a face clip at rate 1, in ticks.
pub fn face_clip_ticks(clip: &Motion) -> Option<f32> {
    (clip.frame_count > 0 && clip.timing.is_finite() && clip.timing > 0.)
        .then(|| crate::original_blend::cycle_ticks(clip))
        .filter(|t| t.is_finite() && *t > 0.)
}

/// Bones tracked by any of the clips.
fn tracked<'a>(skeleton: &Skeleton, clips: impl IntoIterator<Item = &'a Motion>) -> Vec<bool> {
    let mut tracked = vec![false; skeleton.bones.len()];
    for clip in clips {
        for bone in &clip.bones {
            if let Some(t) = tracked.get_mut(bone.bone_index as usize) {
                *t = true;
            }
        }
    }
    tracked
}

/// Original-body clips composed at independent source times (each clip its
/// own clock and loop mode), e.g. legs walking while the upper body draws;
/// the `base` clips supply only the bones none of `layers` tracks.
pub(crate) fn sample_original_underlaid(
    skeleton: &Skeleton,
    base: &[(&Motion, f32, bool)],
    layers: &[(&Motion, f32, bool)],
) -> Result<LocalPose, CharacterError> {
    if base
        .iter()
        .chain(layers)
        .any(|(_, t, _)| !t.is_finite() || *t < 0.)
    {
        return Err(CharacterError::Invalid("invalid original source time"));
    }
    let covered = tracked(skeleton, layers.iter().map(|l| l.0));
    let all: Vec<_> = base.iter().chain(layers).copied().collect();
    sample_layers_with(skeleton, &all, true, true, |layer, bone| {
        layer >= base.len() || !covered[bone]
    })
}

fn sample_layers(
    skeleton: &Skeleton,
    layers: &[(&Motion, f32, bool)],
    original: bool,
    source_time: bool,
) -> Result<LocalPose, CharacterError> {
    sample_layers_with(skeleton, layers, original, source_time, |_, _| true)
}

fn sample_layers_with(
    skeleton: &Skeleton,
    layers: &[(&Motion, f32, bool)],
    original: bool,
    source_time: bool,
    include: impl Fn(usize, usize) -> bool,
) -> Result<LocalPose, CharacterError> {
    if layers.iter().any(|(_, frame, _)| !frame.is_finite()) {
        return Err(CharacterError::Invalid("nonfinite animation frame"));
    }
    let mut rotations = vec![Quat::IDENTITY; skeleton.bones.len()];
    let mut translations = vec![Vec3::ZERO; skeleton.bones.len()];
    let mut scales = vec![Vec3::ONE; skeleton.bones.len()];
    for (layer, &(clip, frame, looping)) in layers.iter().enumerate() {
        if clip.frame_count == 0 {
            return Err(CharacterError::Invalid("empty motion"));
        }
        let frame = if source_time {
            if !clip.timing.is_finite() || clip.timing <= 0. {
                return Err(CharacterError::Invalid("invalid original clip rate"));
            }
            // SPEC-motion-blend §0.1: a clip advances timing × 0.5 frames
            // per 60 Hz tick at rate 1 (one cycle = 2 × frames / timing).
            let value = frame * clip.timing * crate::original_blend::FRAMES_PER_TICK;
            if !value.is_finite() {
                return Err(CharacterError::Invalid("original source time overflow"));
            }
            value
        } else {
            frame
        };
        let period = usize::from(clip.frame_count.saturating_sub(1)).max(1);
        let f = if looping {
            frame.rem_euclid(period as f32)
        } else {
            frame.clamp(0., f32::from(clip.frame_count - 1))
        };
        let first = f.floor() as usize;
        let next = (first + 1).min(usize::from(clip.frame_count) - 1);
        let blend = f.fract();
        for bone in &clip.bones {
            let i = bone.bone_index as usize;
            if i >= skeleton.bones.len() {
                return Err(CharacterError::Invalid("motion bone outside skeleton"));
            }
            if !include(layer, i) {
                continue;
            }
            let read_quat = |at| -> Result<Quat, CharacterError> {
                let mut q = [0.; 4];
                for (j, value) in q.iter_mut().enumerate() {
                    *value = sample_track(&bone.rotation[j], at, if j == 3 { 1. } else { 0. })?;
                }
                let q = Quat::from_array(q);
                if !q.length_squared().is_finite() || q.length_squared() < 1e-10 {
                    return Err(CharacterError::Invalid("zero motion quaternion"));
                }
                Ok(q.normalize())
            };
            rotations[i] *= read_quat(first)?.slerp(read_quat(next)?, blend);
            let vector = |tracks: &[Track; 3], fallback| -> Result<Vec3, CharacterError> {
                let mut v = [0.; 3];
                for j in 0..3 {
                    let a = sample_track(&tracks[j], first, fallback)?;
                    let b = sample_track(&tracks[j], next, fallback)?;
                    v[j] = a + (b - a) * blend;
                }
                Ok(Vec3::from_array(v))
            };
            translations[i] += vector(&bone.translation, 0.)?;
            scales[i] *= vector(&bone.scale, 1.)?;
        }
    }
    let mut joints = Vec::with_capacity(skeleton.bones.len());
    for (i, bone) in skeleton.bones.iter().enumerate() {
        let q = Quat::from_array(bone.rotation);
        let t = Vec3::from_array(bone.translation);
        if !q.is_finite()
            || (q.length_squared() - 1.).abs() > 0.001
            || !t.is_finite()
            || (i == 0 && bone.parent != 0)
            || (i > 0 && bone.parent as usize >= i)
        {
            return Err(CharacterError::Invalid(
                "invalid skeleton transform or parent",
            ));
        }
        joints.push(JointTransform {
            scale: scales[i],
            rotation: if original {
                (rotations[i] * q).normalize()
            } else {
                q.normalize() * rotations[i]
            },
            translation: t + translations[i],
        });
    }
    let pose = LocalPose { joints };
    global_pose(skeleton, &pose)?;
    Ok(pose)
}

/// Armed presentation of original-clip bodies with an armory. Bodies without
/// one (every authored-calibration body, and original caches baked before
/// the armory) never reach these paths.
impl AnimatedCharacter {
    /// Digest the actual converted hierarchy, independent of clothing, clips,
    /// heads and equipment. This is a local integrity binding, not authentication.
    pub fn semantic_rig_identity(&self) -> [u8; 32] {
        crate::creature_semantics::rig_digest(&self.skeleton)
    }
    pub fn armory(&self) -> Option<&Armory> {
        self.original.as_deref()?.armory.as_deref()
    }
    /// A locomotion clip: the body's own, else the back step's from the
    /// armory (caches baked before the back step have none).
    fn locomotion_clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.clips
            .iter()
            .find(|c| c.tag == tag)
            .or_else(|| self.armory().and_then(|a| a.back_clip(tag)))
    }
    /// re756: the shared armory itself (the same allocation every
    /// presentation of this body holds).
    pub(crate) fn shared_armory(&self) -> Option<std::sync::Arc<Armory>> {
        self.original.as_deref()?.armory.clone()
    }
    /// re756: attach an armory another presentation already validated and
    /// holds (no copy): a dressed look shares its body's battle banks, or
    /// the one armed armory of its weapon set.
    pub(crate) fn with_shared_armory(
        mut self,
        armory: std::sync::Arc<Armory>,
    ) -> Result<Self, CharacterError> {
        let original = self
            .original
            .as_deref_mut()
            .ok_or(CharacterError::Invalid("armory requires an original body"))?;
        original.armory = Some(armory);
        Ok(self)
    }
    /// Attach real weapons and battle banks to an original-clip body. The
    /// assembly and motion identities are unchanged.
    pub fn with_armory(mut self, armory: Armory) -> Result<Self, CharacterError> {
        let original = self
            .original
            .as_deref_mut()
            .ok_or(CharacterError::Invalid("armory requires an original body"))?;
        armory
            .validate(self.skeleton.bones.len())
            .map_err(|_| CharacterError::Invalid("invalid original armory"))?;
        original.armory = Some(std::sync::Arc::new(armory));
        Ok(self)
    }
    fn bank(&self, armament: Armament) -> Result<&crate::original_armory::Bank, CharacterError> {
        self.armory()
            .and_then(|a| a.bank(armament.class))
            .ok_or(CharacterError::Invalid("missing original battle bank"))
    }
    /// Length in source ticks of the draw (`true`) or stow clip for this
    /// armament; `None` when the bank has no such routine for the variant.
    pub fn stance_ticks(&self, armament: Armament, draw: bool) -> Option<f32> {
        let bank = self.bank(armament).ok()?;
        let steps = bank.draw_steps(armament.variant, draw);
        // A dual wielder draws one hand after the other.
        (!steps.is_empty()).then(|| steps.iter().map(|(_, ticks)| ticks).sum())
    }
    /// Stage S3n: the draw (`true`) or stow routine's clip command (D,
    /// blend-in, blend-out); `None` when uncached or absent.
    pub fn stance_command(
        &self,
        armament: Armament,
        draw: bool,
    ) -> Option<crate::original_blend::Command> {
        self.bank(armament)
            .ok()?
            .draw_command(armament.variant, draw)
    }
    /// Stage S3n: the start time (ticks) of locomotion `to` replacing `from`
    /// at `ticks`, keeping the legs' footfall phase (SPEC-motion-blend §1.2).
    pub fn phase_matched(
        &self,
        from: Locomotion,
        ticks: f32,
        to: Locomotion,
        rate: f32,
        blend: u16,
    ) -> Result<f32, CharacterError> {
        let lead = |state| {
            let tag = Self::locomotion_tags(state)[0];
            self.locomotion_clip(tag)
                .ok_or(CharacterError::Invalid("missing locomotion clip"))
        };
        Ok(crate::original_blend::phase_matched(
            lead(from)?,
            ticks,
            lead(to)?,
            rate,
            blend,
        ))
    }
    /// Battle stance loop length in source ticks.
    pub fn battle_ticks(&self, armament: Armament) -> Result<f32, CharacterError> {
        let [lead, _] = self
            .bank(armament)?
            .parts(*b"btl")
            .ok_or(CharacterError::Invalid("missing battle stance"))?;
        Ok(crate::original_blend::cycle_ticks(lead))
    }
    /// Locomotion composed with the engagement stance. Sheathed, resting and
    /// downed bodies use their movement clips unchanged. Engaged standing
    /// plays the battle stance (`btl`) on its own clock; engaged movement
    /// keeps the legs' movement clip with the bank's movement upper body.
    /// Draw and stow play their clips once; while moving only the upper
    /// body (part 1) is replaced.
    pub fn sample_armed(
        &self,
        state: Locomotion,
        frame: f32,
        armament: Armament,
        stance: Stance,
        battle: f32,
    ) -> Result<LocalPose, CharacterError> {
        if self.original.is_none() || !frame.is_finite() || frame < 0. {
            return Err(CharacterError::Invalid("invalid armed sample"));
        }
        let [legs, upper] = self.armed_locomotion(state, armament)?;
        if matches!(stance, Stance::Sheathed)
            || matches!(state, Locomotion::Rest | Locomotion::Downed)
        {
            if !armament.shield {
                return self.sample_locomotion(state, frame);
            }
            return sample_locals_order(
                &self.skeleton,
                &[legs, upper],
                frame,
                state != Locomotion::Downed,
                true,
                true,
            );
        }
        let bank = self.bank(armament)?;
        let layers: Vec<(&Motion, f32, bool)> = match stance {
            Stance::Sheathed => unreachable!(),
            Stance::Engaged if state == Locomotion::Idle => {
                let [a, b] = bank
                    .parts(*b"btl")
                    .ok_or(CharacterError::Invalid("missing battle stance"))?;
                vec![(a, battle, true), (b, battle, true)]
            }
            Stance::Engaged => {
                let tag = match state {
                    Locomotion::Walk => *b"wlk1",
                    Locomotion::Back => *b"mvb1",
                    Locomotion::Left => *b"mvl1",
                    Locomotion::Right => *b"mvr1",
                    _ => *b"run1",
                };
                vec![
                    (legs, frame, true),
                    (bank.clip(tag).unwrap_or(upper), frame, true),
                ]
            }
            Stance::Drawing(t) | Stance::Stowing(t) => {
                let drawing = matches!(stance, Stance::Drawing(_));
                let steps = bank.draw_steps(armament.variant, drawing);
                let &(mut family, mut span) = steps
                    .first()
                    .ok_or(CharacterError::Invalid("missing draw routine"))?;
                let mut t = t;
                if let Some(&(second, ticks)) = steps.get(1).filter(|_| t > span) {
                    // A dual wielder's other hand follows the first, blended
                    // in over its command's blend-in from the first's end.
                    let blend = bank
                        .second_command(armament.variant, drawing)
                        .map_or(0, |c| c.blend_in);
                    let since = t - span;
                    if since < f32::from(blend) {
                        let from = self
                            .sample_draw_step(state, frame, armament, bank, family, span, span)?;
                        let to = self
                            .sample_draw_step(state, frame, armament, bank, second, ticks, since)?;
                        return from.mix_original(&to, since / f32::from(blend));
                    }
                    (family, span, t) = (second, ticks, since);
                }
                return self.sample_draw_step(state, frame, armament, bank, family, span, t);
            }
        };
        // Only the engaged stance reaches here.
        let pose = self.sample_over_movement(frame, [legs, upper], &layers)?;
        self.held(pose, armament)
    }
    /// One clip of a draw or stow `t` ticks into its `span`.
    #[allow(clippy::too_many_arguments)]
    fn sample_draw_step(
        &self,
        state: Locomotion,
        frame: f32,
        armament: Armament,
        bank: &crate::original_armory::Bank,
        family: [u8; 3],
        span: f32,
        t: f32,
    ) -> Result<LocalPose, CharacterError> {
        let [legs, upper] = self.armed_locomotion(state, armament)?;
        let [a, b] = bank
            .parts(family)
            .ok_or(CharacterError::Invalid("missing draw clip"))?;
        // Stretched over the routine's D ticks (op 0x05 rule), held on its
        // last frame once finished (parts 0-2, §1.4).
        let cycle = crate::original_blend::cycle_ticks(a);
        let t = t.clamp(0., span) * (cycle / span);
        let layers = if state == Locomotion::Idle {
            vec![(a, t, false), (b, t, false)]
        } else {
            vec![(legs, frame, true), (b, t, false)]
        };
        self.sample_over_movement(frame, [legs, upper], &layers)
    }
    /// `layers` over the movement clips `under`, which place every bone the
    /// layers do not track (e.g. the hidden ranged bones) instead of its
    /// bind placement.
    fn sample_over_movement(
        &self,
        frame: f32,
        [legs, upper]: [&Motion; 2],
        layers: &[(&Motion, f32, bool)],
    ) -> Result<LocalPose, CharacterError> {
        sample_original_underlaid(
            &self.skeleton,
            &[(legs, frame, true), (upper, frame, true)],
            layers,
        )
    }
    /// [`Self::sample_armed`] with a ranged shot over it (Stage S3l): the
    /// shot's routine step plays both clip parts standing (only the upper
    /// body while moving), stretched over its duration; bones the step does
    /// not track keep the armed pose. Blending in and out is the caller's
    /// layer stack (Stage S3n). The ranged weapon shows only through
    /// the ranged bone scale these clips animate. Resting and downed bodies
    /// ignore the shot.
    #[allow(clippy::too_many_arguments)]
    pub fn sample_armed_shot(
        &self,
        state: Locomotion,
        frame: f32,
        armament: Armament,
        stance: Stance,
        battle: f32,
        shot: Option<crate::original_ranged::Shot>,
    ) -> Result<LocalPose, CharacterError> {
        let base = self.sample_armed(state, frame, armament, stance, battle)?;
        let Some(shot) = shot else {
            return Ok(base);
        };
        if matches!(state, Locomotion::Rest | Locomotion::Downed) {
            return Ok(base);
        }
        let routine = self
            .armory()
            .and_then(|a| a.routine(shot.class))
            .ok_or(CharacterError::Invalid("missing original ranged routine"))?;
        let (step, time, looping) = routine
            .sample(shot.phase, shot.ticks)
            .ok_or(CharacterError::Invalid("invalid ranged shot time"))?;
        let part = |p: u8| {
            routine
                .clip([step.family[0], step.family[1], step.family[2], p])
                .ok_or(CharacterError::Invalid("missing original ranged clip"))
        };
        let clips = if state == Locomotion::Idle {
            vec![part(b'0')?, part(b'1')?]
        } else {
            vec![part(b'1')?]
        };
        let layers: Vec<_> = clips.iter().map(|c| (*c, time, looping)).collect();
        let mut target = sample_layers(&self.skeleton, &layers, true, true)?;
        let covered = tracked(&self.skeleton, clips.iter().copied());
        for (i, joint) in target.joints.iter_mut().enumerate() {
            if !covered[i] {
                *joint = base
                    .joints
                    .get(i)
                    .ok_or(CharacterError::Invalid("pose outside skeleton"))?
                    .clone();
            }
        }
        // Stage S3n: the shot replaces the tracked bones outright; its
        // start, release and end crossfade as layers over the routine's
        // blend words (`original_blend`, SPEC-motion-blend §1.1).
        Ok(target)
    }
    /// Stage S3o: the cached body-state routines and reactions.
    pub fn states(&self) -> Option<&crate::original_states::States> {
        self.armory()?.states()
    }
    /// Stage S3o: `base` with a body-state routine over it (rest, death,
    /// cast, release; SPEC-motion-blend §1.6). The routine's `step` at
    /// `ticks` (routine time) plays both clip parts (only the upper body while walking or
    /// running), each cycle stretched over its D ticks; bones the step does
    /// not track keep `base`. Blending between steps and in and out is the
    /// caller's layer stack.
    pub fn sample_act(
        &self,
        base: &LocalPose,
        state: Locomotion,
        act: crate::original_states::Act,
        step: usize,
        ticks: f32,
    ) -> Result<LocalPose, CharacterError> {
        let states = self
            .states()
            .ok_or(CharacterError::Invalid("missing original state routines"))?;
        self.sample_act_with(states, base, state, act, step, ticks)
    }
    /// Stage S4b: [`Self::sample_act`] over explicit `states` (this body's
    /// states with a spell family's cast routines, `States::with_cast`).
    pub fn sample_act_with(
        &self,
        states: &crate::original_states::States,
        base: &LocalPose,
        state: Locomotion,
        act: crate::original_states::Act,
        step: usize,
        ticks: f32,
    ) -> Result<LocalPose, CharacterError> {
        let (step, fraction) = states
            .sample(act, step, ticks)
            .ok_or(CharacterError::Invalid("invalid original state time"))?;
        let part = |p: u8| {
            states
                .clip([step.family[0], step.family[1], step.family[2], p])
                .ok_or(CharacterError::Invalid("missing original state clip"))
        };
        let clips = if state.moving() {
            vec![part(b'1')?]
        } else {
            vec![part(b'0')?, part(b'1')?]
        };
        // Each part spans the step's D on its own stored rate.
        let layers: Vec<_> = clips
            .iter()
            .map(|c| (*c, fraction * crate::original_blend::cycle_ticks(c), false))
            .collect();
        Self::over(&self.skeleton, base, &layers)
    }
    /// re714: `base` with an action's op 0x05 clip over it: both parts
    /// (only the upper body while walking or running) at `fraction` of their
    /// cycle, as [`Self::sample_act_with`] plays a routine step; bones the
    /// clips do not track keep `base`. A clip that does not fit this body's
    /// skeleton is refused.
    pub fn sample_action_motion(
        &self,
        base: &LocalPose,
        state: Locomotion,
        parts: [&Motion; 2],
        fraction: f32,
    ) -> Result<LocalPose, CharacterError> {
        if !fraction.is_finite() || !(0. ..=1.).contains(&fraction) {
            return Err(CharacterError::Invalid("invalid action motion time"));
        }
        let bones = self.skeleton.bones.len();
        if parts
            .iter()
            .any(|c| c.bones.iter().any(|b| b.bone_index as usize >= bones))
        {
            return Err(CharacterError::Invalid(
                "action motion outside the skeleton",
            ));
        }
        let clips: &[&Motion] = if state.moving() { &parts[1..] } else { &parts };
        let layers: Vec<_> = clips
            .iter()
            .map(|c| (*c, fraction * crate::original_blend::cycle_ticks(c), false))
            .collect();
        Self::over(&self.skeleton, base, &layers)
    }
    /// Stage S3o: the overlay pose a reaction blends toward (§1.5): the
    /// 2-frame all-bone pose clip at its clip time (its loops played, then
    /// held), from the engaged battle bank's part-2 companion when `class`
    /// is given, else from movement + 3; untracked bones keep `base`.
    pub fn reaction_target(
        &self,
        base: &LocalPose,
        reaction: crate::original_states::Reaction,
        front: bool,
        class: Option<u8>,
        ticks: f32,
    ) -> Result<LocalPose, CharacterError> {
        let states = self
            .states()
            .ok_or(CharacterError::Invalid("missing original state routines"))?;
        let tag = reaction.overlay(front);
        let clip = match class {
            Some(class) => self
                .armory()
                .and_then(|a| a.bank(class))
                .and_then(|b| b.overlay(tag)),
            None => states.overlay(tag),
        }
        .ok_or(CharacterError::Invalid("missing original overlay clip"))?;
        let cycle = crate::original_blend::cycle_ticks(clip);
        let hold = f32::from(states.reaction(reaction).loops().max(1)) * cycle;
        if !ticks.is_finite() || ticks < 0. {
            return Err(CharacterError::Invalid("invalid original reaction time"));
        }
        let (time, looping) = if ticks < hold {
            (ticks, true)
        } else {
            (cycle, false)
        };
        Self::over(&self.skeleton, base, &[(clip, time, looping)])
    }
    /// Whether `pose` itself has a dual wielder's Sub weapon in the left
    /// hand: a clip that does places both weapons, so a Main weapon away
    /// from its hand has been let go on purpose (a thrown one).
    pub fn holds_off_hand(
        &self,
        pose: &LocalPose,
        armament: Armament,
    ) -> Result<bool, CharacterError> {
        let pair = self.armory().and_then(|a| a.pair);
        let Some(pair) = pair.filter(|_| armament.class == Armament::DUAL) else {
            return Ok(false);
        };
        let global = original_global_pose(&self.skeleton, pose, &[])?;
        let at = |bone: u16| global[usize::from(bone)].w_axis.truncate();
        let (anchor, hand) = pair.grips[1];
        Ok(at(anchor).distance(at(hand)) < 0.05)
    }
    /// ENGINE-AUTHORED: `pose` with a dual wielder's drawn weapons in its
    /// hands. Each weapon's grip joint takes the frame of its hand's weapon
    /// joint, the joints the weapon's own `info` names (owned data); that
    /// the original does so over every clip is not confirmed. The stances and
    /// swings already hold both there; some movement clips and guard and
    /// parry poses, and the casts, leave one at the hip or under the feet.
    /// Any other armament keeps `pose`.
    pub fn held(
        &self,
        mut pose: LocalPose,
        armament: Armament,
    ) -> Result<LocalPose, CharacterError> {
        let pair = self
            .armory()
            .filter(|_| armament.class == Armament::DUAL)
            .and_then(|a| a.pair);
        let Some(pair) = pair else {
            return Ok(pose);
        };
        let global = original_global_pose(&self.skeleton, &pose, &[])?;
        for (anchor, hand) in pair.grips.map(|(a, h)| (usize::from(a), usize::from(h))) {
            let parent = usize::from(self.skeleton.bones[anchor].parent);
            let local = global[parent].inverse() * global[hand];
            let (_, rotation, translation) = local.to_scale_rotation_translation();
            if !rotation.is_finite() || !translation.is_finite() {
                return Err(CharacterError::Invalid("invalid held weapon placement"));
            }
            pose.joints[anchor].rotation = rotation.normalize();
            pose.joints[anchor].translation = translation;
        }
        Ok(pose)
    }
    /// A retained native 21/25 request, sampled only from this PC body's
    /// selected overlay bank. Unsupported alternate/missing clips stay absent.
    pub fn native_reaction(
        &self,
        base: &LocalPose,
        command: crate::action_effects::reactions::Playback,
        class: Option<u8>,
        age: f32,
    ) -> Result<Option<LocalPose>, CharacterError> {
        let Some(clip) = self.native_reaction_clip(command, class) else {
            return Ok(None);
        };
        let Some((frame, weight)) = command
            .sample_fixed60(clip, age)
            .map_err(|_| CharacterError::Invalid("unsupported native reaction reconstruction"))?
        else {
            return Ok(None);
        };
        self.native_reaction_frame(base, command, class, frame, weight)
    }
    /// Exact already-bound PC overlay provider. A missing engaged bank does
    /// not silently choose another body's or weapon class's resource.
    pub fn native_reaction_clip(
        &self,
        command: crate::action_effects::reactions::Playback,
        class: Option<u8>,
    ) -> Option<&Motion> {
        let tag = command.pc_tag();
        match class {
            Some(class) => self.armory()?.bank(class)?.overlay(tag),
            None => self.states()?.overlay(tag),
        }
    }
    /// Sample a slot5 controller frame with its already-computed amplitude.
    /// The slot owner owns timing, layer weights and resource lifetime.
    pub fn native_reaction_frame(
        &self,
        base: &LocalPose,
        command: crate::action_effects::reactions::Playback,
        class: Option<u8>,
        frame: f32,
        amplitude: f32,
    ) -> Result<Option<LocalPose>, CharacterError> {
        let Some(clip) = self.native_reaction_clip(command, class) else {
            return Ok(None);
        };
        if !frame.is_finite()
            || frame < 0.
            || frame > f32::from(clip.frame_count.saturating_sub(1))
            || !amplitude.is_finite()
            || amplitude < 0.
        {
            return Err(CharacterError::Invalid(
                "invalid bound native reaction sample",
            ));
        }
        let time = frame * 2. / clip.timing;
        let target = Self::over(&self.skeleton, base, &[(clip, time, false)])?;
        Ok(Some(base.mix_original(&target, amplitude)?))
    }
    pub fn has_native_reaction(
        &self,
        command: crate::action_effects::reactions::Playback,
        class: Option<u8>,
    ) -> bool {
        self.native_reaction_clip(command, class).is_some()
    }
    /// Stage S3o: whether a reaction has an overlay pose on this body in
    /// that state (no loaded file holds a parry pose while not engaged, nor
    /// in the Tarutaru battle banks; the client then plays none).
    pub fn has_reaction(
        &self,
        reaction: crate::original_states::Reaction,
        front: bool,
        class: Option<u8>,
    ) -> bool {
        let tag = reaction.overlay(front);
        match class {
            Some(class) => self
                .armory()
                .and_then(|a| a.bank(class))
                .is_some_and(|b| b.overlay(tag).is_some()),
            None => self.states().is_some_and(|s| s.overlay(tag).is_some()),
        }
    }
    /// Clips sampled at their source times; bones they do not track keep
    /// `base`.
    pub(crate) fn over(
        skeleton: &Skeleton,
        base: &LocalPose,
        layers: &[(&Motion, f32, bool)],
    ) -> Result<LocalPose, CharacterError> {
        let mut target = sample_layers(skeleton, layers, true, true)?;
        let covered = tracked(skeleton, layers.iter().map(|l| l.0));
        for (i, joint) in target.joints.iter_mut().enumerate() {
            if !covered[i] {
                *joint = base
                    .joints
                    .get(i)
                    .ok_or(CharacterError::Invalid("pose outside skeleton"))?
                    .clone();
            }
        }
        Ok(target)
    }
    /// Movement clip parts of a state; a carried shield takes the upper body
    /// from the shield movement file where it has the clip.
    fn armed_locomotion(
        &self,
        state: Locomotion,
        armament: Armament,
    ) -> Result<[&Motion; 2], CharacterError> {
        let [legs, upper] = Self::locomotion_tags(state).map(|tag| {
            self.locomotion_clip(tag)
                .ok_or(CharacterError::Invalid("missing locomotion clip"))
        });
        let (legs, mut upper) = (legs?, upper?);
        if armament.shield {
            let armory = self
                .armory()
                .ok_or(CharacterError::Invalid("missing original armory"))?;
            if armory.shield_moves.is_empty() {
                return Err(CharacterError::Invalid("missing shield movement"));
            }
            if let Some(clip) = armory.shield_clip(upper.tag) {
                upper = clip;
            }
        }
        Ok([legs, upper])
    }
    /// Body mesh of an armed pose (an armed Strike plays the class's swing).
    pub fn armed_mesh_from_local(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Armament,
    ) -> Result<MeshData, CharacterError> {
        let pose = self.armed_pose(local, gesture, armament)?;
        let mut mesh = pose_mesh(&self.parts, &pose)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    fn armed_pose(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Armament,
    ) -> Result<Vec<Mat4>, CharacterError> {
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "armed pose requires an original body",
        ))?;
        self.original_pose(original, local, gesture, Some(armament))
    }
    /// re882: the actor scale an original body's frames carry (props drawn
    /// in its actor space take it too); `None` for other bodies.
    pub fn original_scale(&self) -> Option<f32> {
        self.original.as_ref().map(|o| o.scale)
    }
    /// Stage S3u: the source-space frames (Y down, root scale included)
    /// of every bone in the pose drawn from `local` and `gesture`, armed
    /// when `armament` is given.
    pub fn original_bone_frames(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Option<Armament>,
    ) -> Result<Vec<Mat4>, CharacterError> {
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "bone frames require an original body",
        ))?;
        self.original_pose(original, local, gesture, armament)
    }
    /// Right weapon-hand frame of an armed pose (for authored props).
    pub fn armed_hand_from_local(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Armament,
    ) -> Result<Mat4, CharacterError> {
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "armed pose requires an original body",
        ))?;
        let pose = self.armed_pose(local, gesture, armament)?;
        self.hand_frame(original, &pose)
    }
    /// Real weapon meshes skinned to the free weapon bones of the same pose
    /// as the body, in model order, with their combined surface.
    pub fn armed_weapons(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Armament,
        models: &[(u8, u16)],
    ) -> Result<MeshData, CharacterError> {
        let armory = self
            .armory()
            .ok_or(CharacterError::Invalid("missing original armory"))?;
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "armed pose requires an original body",
        ))?;
        let local = self.original_local(original, local, gesture, Some(armament))?;
        let pose = self.original_global(original, &local)?;
        let mut mesh = MeshData::new();
        for &(slot, model) in models {
            let weapon = armory
                .weapon(slot, model)
                .ok_or(CharacterError::Invalid("weapon outside original armory"))?;
            let mut next = pose_mesh(&weapon.parts, &pose)?;
            let parked = weapon.slot() == formats::pc_tables::ModelSlot::Ranged as u8
                && parked(&self.skeleton, weapon, &local)?;
            for vertex in &mut next.vertices {
                vertex.color = [1.; 3];
                if parked {
                    vertex.position = [0.; 3];
                }
            }
            mesh.append(&next);
        }
        Ok(mesh)
    }
    /// Pose the same model and part sequence while hiding only explicitly
    /// named concrete mesh instances. Source geometry and surface layout stay
    /// unchanged; unlisted parts follow the ordinary weapon path.
    pub fn armed_weapons_masked(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Armament,
        models: &[(u8, u16)],
        hidden: &std::collections::BTreeSet<(u8, u16, usize)>,
    ) -> Result<MeshData, CharacterError> {
        if hidden.is_empty() {
            return self.armed_weapons(local, gesture, armament, models);
        }
        let armory = self
            .armory()
            .ok_or(CharacterError::Invalid("missing original armory"))?;
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "armed pose requires an original body",
        ))?;
        let local = self.original_local(original, local, gesture, Some(armament))?;
        let pose = self.original_global(original, &local)?;
        let mut mesh = MeshData::new();
        for &(slot, model) in models {
            let weapon = armory
                .weapon(slot, model)
                .ok_or(CharacterError::Invalid("weapon outside original armory"))?;
            let parked = slot == formats::pc_tables::ModelSlot::Ranged as u8
                && parked(&self.skeleton, weapon, &local)?;
            for (index, part) in weapon.parts.iter().enumerate() {
                let mut next = pose_mesh(std::slice::from_ref(part), &pose)?;
                for vertex in &mut next.vertices {
                    vertex.color = [1.; 3];
                    if parked || hidden.contains(&(slot, model, index)) {
                        vertex.position = [0.; 3];
                    }
                }
                mesh.append(&next);
            }
        }
        Ok(mesh)
    }
    pub fn armed_weapon_surface(
        &self,
        models: &[(u8, u16)],
    ) -> Result<engine::surface::MeshSurface, CharacterError> {
        let armory = self
            .armory()
            .ok_or(CharacterError::Invalid("missing original armory"))?;
        let mut surface = engine::surface::MeshSurface {
            repeat: false,
            vertices: Vec::new(),
            images: Vec::new(),
        };
        for &(slot, model) in models {
            let weapon = armory
                .weapon(slot, model)
                .ok_or(CharacterError::Invalid("weapon outside original armory"))?;
            let next = build_surface(&weapon.parts, &weapon.images, true)?;
            let base = surface.images.len() as u32;
            surface
                .vertices
                .extend(next.vertices.into_iter().map(|mut v| {
                    v.layer += base;
                    v
                }));
            surface.images.extend(next.images);
        }
        Ok(surface)
    }
}

/// A ranged model whose root bone (its lowest bound bone, the ranged bone;
/// the others are its children) the clips leave exactly at its bind
/// placement is parked: the clips that do not show it either scale it to
/// zero or leave it untouched at the actor origin. Parked models collapse to
/// a point. This only covers poses that never track the bone (e.g. emote
/// gestures); the original shows the weapon solely through the ranged bone
/// scale, which the S3l ranged routine clips animate (0 → 1 in the draw,
/// back to 0 in the release), so a shot is never parked.
fn parked(
    skeleton: &Skeleton,
    weapon: &crate::original_armory::Weapon,
    local: &LocalPose,
) -> Result<bool, CharacterError> {
    let mut root = usize::MAX;
    for part in &weapon.parts {
        for vertex in &part.vertices {
            for raw in vertex
                .bindings
                .iter()
                .take(usize::from(vertex.influence_count.min(2)))
            {
                root = root.min(binding(part, *raw, false)?.0);
            }
        }
    }
    let (Some(bone), Some(joint)) = (skeleton.bones.get(root), local.joints.get(root)) else {
        return Err(CharacterError::Invalid("weapon bone outside pose"));
    };
    let bind_rotation = Quat::from_array(bone.rotation).normalize();
    Ok(
        (joint.translation - Vec3::from_array(bone.translation)).length() < 1e-5
            && joint.rotation.angle_between(bind_rotation) < 1e-4
            && (joint.scale - Vec3::ONE).abs().max_element() < 1e-5,
    )
}

/// Resolve one packed influence word to (bone, reflected source axis).
/// Bits 14-15 give the mirrored copy's reflection: 0 none, 1 X, 2 Y, 3 Z.
/// The normal copy is never reflected.
pub(crate) fn binding(
    mesh: &CharacterMesh,
    raw: u16,
    mirrored: bool,
) -> Result<(usize, Option<usize>), CharacterError> {
    let index = if mirrored {
        (raw >> 7) & 127
    } else {
        raw & 127
    };
    let bone = if mesh.header_words[1] & 0x80 != 0 {
        *mesh
            .bone_palette
            .get(index as usize)
            .ok_or(CharacterError::Invalid("binding outside bone palette"))? as usize
    } else {
        index as usize
    };
    if !mirrored {
        return Ok((bone, None));
    }
    Ok((
        bone,
        match raw >> 14 {
            0 => None,
            1 => Some(0),
            // Owned Hippogryph kind2 influences reflect local Y. Independent bind-pose
            // symmetry matches global source-Z reflection; X/Z candidates do not.
            2 => Some(1),
            _ => Some(2),
        },
    ))
}

/// Source character Y points down, X is forward and Z is left. This places
/// the actor upright and facing engine +Z with its left on engine -X: a
/// reflection, like the world's (x, -y, z), so actors and areas share one
/// handedness and the presented view's mirror shows both the right way
/// round (`renderer::perspective`).
pub fn actor_frame() -> Mat4 {
    Mat4::from_cols(
        Vec3::Z.extend(0.),
        Vec3::NEG_Y.extend(0.),
        Vec3::NEG_X.extend(0.),
        Vec3::ZERO.extend(1.),
    )
}
fn presentation(v: Vec3) -> Vec3 {
    Vec3::new(-v.z, -v.y, v.x)
}

pub fn pose_mesh(parts: &[CharacterMesh], pose: &[Mat4]) -> Result<MeshData, CharacterError> {
    let mut out = MeshData::new();
    for part in parts {
        if part.header_words[2] > 1 {
            return Err(CharacterError::Invalid("unsupported symmetry word"));
        }
        for mirrored in [false, true] {
            if mirrored && part.header_words[2] == 0 {
                continue;
            }
            let mut vertices = Vec::with_capacity(part.vertices.len());
            for vertex in &part.vertices {
                if !(1..=2).contains(&vertex.influence_count) {
                    return Err(CharacterError::Invalid("invalid influence count"));
                }
                let mut position = Vec3::ZERO;
                let mut normal = Vec3::ZERO;
                for i in 0..vertex.influence_count as usize {
                    let (bone, axis) = binding(part, vertex.bindings[i], mirrored)?;
                    let m = *pose
                        .get(bone)
                        .ok_or(CharacterError::Invalid("binding outside skeleton"))?;
                    let mut p = Vec3::from_array(vertex.positions[i]);
                    let mut n = Vec3::from_array(vertex.normals[i]);
                    // Reflection applies to this influence's position and
                    // normal only; its weight is unchanged.
                    if let Some(axis) = axis {
                        p[axis] = -p[axis];
                        n[axis] = -n[axis];
                    }
                    // Positions and normals are stored with their influence weight
                    // already applied. Only the bone translation needs weighting.
                    position += m.transform_vector3(p) + m.w_axis.truncate() * vertex.weights[i];
                    normal += m.transform_vector3(n);
                }
                if !position.is_finite() || !normal.is_finite() {
                    return Err(CharacterError::Invalid("nonfinite posed vertex"));
                }
                vertices.push((
                    presentation(position),
                    presentation(normal).normalize_or_zero(),
                ));
            }
            for face in &part.faces {
                let mut ids = face.indices;
                // Owned character faces wind opposite to their stored normals.
                ids.swap(0, 1);
                if mirrored {
                    ids.swap(0, 1);
                }
                for id in ids {
                    let (p, n) = *vertices
                        .get(id as usize)
                        .ok_or(CharacterError::Invalid("face outside vertex buffer"))?;
                    let index = u32::try_from(out.vertices.len())
                        .map_err(|_| CharacterError::Invalid("mesh exceeds index range"))?;
                    out.vertices.push(MeshVertex::new(
                        p.to_array(),
                        n.to_array(),
                        [0.65, 0.7, 0.76],
                    ));
                    out.indices.push(index);
                }
                // The reflecting presentation reverses the winding; the
                // corners (and so their texture coordinates) keep their order.
                let last = out.indices.len() - 1;
                out.indices.swap(last - 1, last);
            }
        }
    }
    Ok(out)
}

/// Explicit supported-install diagnostic assembly; this is not a character
/// creation/equipment system or a retail-default outfit claim.
pub fn load_hume_bind_pose(root: &std::path::Path) -> Result<MeshData, CharacterError> {
    let character = AnimatedCharacter::load_hume(root)?;
    pose_mesh(&character.parts, &bind_pose(&character.skeleton)?)
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Locomotion {
    Idle,
    Walk,
    Run,
    Rest,
    Downed,
    /// The back step (`mvb0`/`mvb1` of the movement files): walking away
    /// from a target the body keeps facing. Only original-clip bodies whose
    /// armory caches the clips have it ([`AnimatedCharacter::period`]).
    Back,
    /// The side steps (`mvl0`/`mvl1` and `mvr0`/`mvr1`): stepping to the
    /// body's left or right while it keeps facing a target. Only
    /// original-clip bodies whose armory caches the clips have them.
    Left,
    Right,
}
impl Locomotion {
    /// A moving loop: walk, run, the back step or a side step.
    pub fn moving(self) -> bool {
        matches!(
            self,
            Self::Walk | Self::Run | Self::Back | Self::Left | Self::Right
        )
    }
}

/// An original Strike's swing timing in routine ticks
/// ([`AnimatedCharacter::strike_timing`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrikeTiming {
    /// The swing's D: its clip plays over these ticks, then holds.
    pub span: f32,
    pub blend_in: f32,
    pub blend_out: f32,
}

/// Authored presentation gestures over the independently decoded Hume rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Wave,
    Bow,
    Strike,
    /// Stage S3p: a standing emote beyond Wave and Bow, played by original
    /// bodies whose armory holds it (no authored calibration exists).
    Emote(world_core::emote::Kind),
}

pub(crate) const BASE_TAGS: [[u8; 4]; 6] =
    [*b"idl0", *b"idl1", *b"wlk0", *b"wlk1", *b"run0", *b"run1"];
pub(crate) const BODY_TAGS: [[u8; 4]; 4] = [*b"si10", *b"si11", *b"ded0", *b"ded1"];
/// Independently observed owned head assemblies. These names do not imply
/// retail character-creation face or hair numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HumeHead {
    Default,
    Alternate,
}

/// Owned DAT inputs for one independently verified character rig. Paths are
/// relative to the user's FFXI install; the loader rejects absolute and parent
/// paths so a rig definition cannot escape that asset root.
#[derive(Clone, Copy, Debug)]
pub struct CharacterRigFiles<'a> {
    pub skeleton: &'a str,
    pub motions: &'a [&'a str],
    pub parts: &'a [&'a str],
}

pub struct AnimatedCharacter {
    pub(crate) skeleton: Skeleton,
    pub(crate) parts: Vec<CharacterMesh>,
    pub(crate) clips: Vec<Motion>,
    pub(crate) images: Vec<([u8; 16], engine::surface::RgbaImage)>,
    pub(crate) alternate_surface: Option<Vec<engine::surface::SurfaceVertex>>,
    /// Present only for original-clip bodies; `None` keeps every authored
    /// calibration path, cache and identity exactly as before.
    pub(crate) original: Option<Box<OriginalClips>>,
    /// The appearance (or presentation) this body is drawn as, once known
    /// ([`AnimatedCharacter::bind`]). Not cached and not part of any
    /// identity: it only chooses the committed calibration when the body's
    /// own data is not the one that calibration was proved against (a
    /// client that revised the body file).
    pub(crate) binding: std::sync::OnceLock<BodyBinding>,
}

/// What a body is drawn as: a player appearance, or the original-clip
/// presentation of a calibrated body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyBinding {
    Appearance(appearance::Appearance),
    Presentation(appearance::BodyKey),
}

/// One compat line per body whose data differs from the reference client's.
fn report_rebound(binding: BodyBinding, what: &str) {
    static SEEN: std::sync::Mutex<Vec<(BodyBinding, String)>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.iter().any(|(b, w)| *b == binding && w == what) {
        return;
    }
    seen.push((binding, what.to_string()));
    eprintln!(
        "{}",
        formats::client_profile::compat_line(
            "body",
            &format!("{binding:?}"),
            formats::client_profile::CompatStatus::Resolved,
            &format!(
                "{what} differs from the reference client's; its committed calibration is used"
            ),
        )
    );
}

/// Original-clip presentation data for a body without an authored gesture
/// calibration. Locomotion composes the owned clips as the client does
/// (motion times bind, rigid frames with inherited scale) and advances in
/// source ticks; Wave/Bow/Strike play the original emote and battle clips;
/// the held prop follows the right weapon-hand bone; one uniform root scale
/// applies the medium body size.
#[derive(Clone, Debug, PartialEq)]
pub struct OriginalClips {
    pub(crate) scale: f32,
    pub(crate) weapon_bone: u16,
    pub(crate) strike_animation: u8,
    /// Wave, Bow and Strike clip parts (part 0 first).
    pub(crate) gestures: [Vec<Motion>; 3],
    /// Real weapon models and battle banks. Not part of the motion identity;
    /// `None` keeps the bare-handed presentation exactly.
    /// re750: shared between the presentations of one body (a dressed NPC
    /// look no longer copies every battle bank); copied on write.
    pub(crate) armory: Option<std::sync::Arc<crate::original_armory::Armory>>,
}

/// Original source ticks per second (the host's fixed tick).
pub const ORIGINAL_TICKS_PER_SECOND: f32 = 60.;
/// Legacy authored playback rate in sample frames per second.
pub const LEGACY_FRAMES_PER_SECOND: f32 = 30.;
/// The viewer's strike window in ticks (its swing phase is elapsed / 30).
/// Original-clip bodies time a Strike over [`AnimatedCharacter::strike_ticks`]
/// instead (Stage S3n).
const STRIKE_WINDOW_TICKS: f32 = 30.;

impl OriginalClips {
    fn index(gesture: Gesture) -> Option<usize> {
        match gesture {
            Gesture::Wave => Some(0),
            Gesture::Bow => Some(1),
            Gesture::Strike => Some(2),
            Gesture::Emote(_) => None,
        }
    }
    /// The gesture's world window in ticks.
    fn window(gesture: Gesture) -> f32 {
        match gesture {
            Gesture::Wave => f32::from(world_core::emote::Kind::Wave.ticks()),
            Gesture::Bow => f32::from(world_core::emote::Kind::Bow.ticks()),
            Gesture::Strike => STRIKE_WINDOW_TICKS,
            Gesture::Emote(kind) => f32::from(kind.ticks()),
        }
    }
    pub(crate) fn validate(&self, skeleton: &Skeleton) -> Result<(), CharacterError> {
        if !self.scale.is_finite()
            || !(0.5..=1.5).contains(&self.scale)
            || usize::from(self.weapon_bone) >= skeleton.bones.len()
            || self.weapon_bone == 0
        {
            return Err(CharacterError::Invalid("invalid original-clip parameters"));
        }
        for parts in &self.gestures {
            if !(2..=3).contains(&parts.len()) {
                return Err(CharacterError::Invalid("invalid original gesture parts"));
            }
            let family = &parts[0].tag[..3];
            for (index, clip) in parts.iter().enumerate() {
                if &clip.tag[..3] != family
                    || clip.tag[3] != b'0' + index as u8
                    || clip.frame_count < 2
                    || !clip.timing.is_finite()
                    || clip.timing <= 0.
                    || clip
                        .bones
                        .iter()
                        .any(|b| b.bone_index as usize >= skeleton.bones.len())
                {
                    return Err(CharacterError::Invalid("invalid original gesture clip"));
                }
            }
        }
        if let Some(armory) = &self.armory {
            armory
                .validate(skeleton.bones.len())
                .map_err(|_| CharacterError::Invalid("invalid original armory"))?;
        }
        Ok(())
    }
}

/// Surface of skinned parts in `pose_mesh` vertex order. Original parts use
/// the client's neutral material threshold.
pub(crate) fn build_surface(
    parts: &[CharacterMesh],
    named: &[([u8; 16], engine::surface::RgbaImage)],
    original: bool,
) -> Result<engine::surface::MeshSurface, CharacterError> {
    use engine::surface::{MeshSurface, RgbaImage, SurfaceVertex};
    let mut images = vec![RgbaImage {
        width: 1,
        height: 1,
        pixels: vec![255; 4],
    }];
    images.extend(named.iter().map(|(_, image)| image.clone()));
    let mut vertices = Vec::new();
    for part in parts {
        for mirrored in [false, true] {
            if mirrored && part.header_words[2] == 0 {
                continue;
            }
            for face in &part.faces {
                let layer = if let Some(name) = face.texture {
                    named
                        .iter()
                        .position(|(id, _)| *id == name)
                        .ok_or(CharacterError::Invalid("missing face texture"))?
                        as u32
                        + 1
                } else {
                    0
                };
                let mut uv = face.uv.unwrap_or([[0.; 2]; 3]);
                uv.swap(0, 1);
                if mirrored {
                    uv.swap(0, 1);
                }
                for uv in uv {
                    vertices.push(SurfaceVertex {
                        uv,
                        layer,
                        alpha_cutoff: 0.5,
                        alpha_mode: engine::surface::AlphaMode::OPAQUE,
                        opacity: 1.,
                    });
                }
            }
        }
    }
    if original {
        // Original bodies use the client's alpha test (plain faces cut what
        // is transparent; opaque specular faces never cut out).
        let mut at = 0;
        for part in parts {
            for mirrored in [false, true] {
                if mirrored && part.header_words[2] == 0 {
                    continue;
                }
                for face in &part.faces {
                    let cutoff = crate::original_gear::alpha_cutoff(face)
                        .map_err(|_| CharacterError::Invalid("unsupported material"))?;
                    for vertex in vertices
                        .get_mut(at..at + 3)
                        .ok_or(CharacterError::Invalid("surface topology mismatch"))?
                    {
                        vertex.alpha_cutoff = cutoff;
                    }
                    at += 3;
                }
            }
        }
    }
    Ok(MeshSurface {
        repeat: false,
        vertices,
        images,
    })
}

/// Equal decoded tracks, bit for bit (sample-array references are source
/// offsets and are not kept by caches).
fn same_tracks(a: &formats::motion::BoneTracks, b: &formats::motion::BoneTracks) -> bool {
    let tracks = |t: &formats::motion::BoneTracks| {
        t.rotation
            .iter()
            .chain(&t.translation)
            .chain(&t.scale)
            .map(|k| {
                (
                    k.constant.to_bits(),
                    k.samples.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    a.bone_index == b.bone_index && tracks(a) == tracks(b)
}

pub(crate) fn bone_frame_fingerprint(skeleton: &Skeleton) -> u64 {
    let mut bytes = b"ffxi-calibrated-joints-v1\0".to_vec();
    bytes.extend_from_slice(&(skeleton.bones.len() as u32).to_le_bytes());
    for bone in &skeleton.bones {
        bytes.extend_from_slice(&[bone.parent, bone.flags]);
        for value in bone.rotation.iter().chain(&bone.translation) {
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
    }
    world_core::area::fingerprint(&bytes)
}

fn authored_joints(
    skeleton: &Skeleton,
    binding: Option<BodyBinding>,
) -> Result<&'static CalibrationDefinition, CharacterError> {
    // The skeleton the calibration was proved against, or else (a client
    // that revised the body) the committed calibration of the appearance the
    // body is bound to, if it fits this skeleton (checked below).
    let joints = match appearance::calibration_for_bone_frame(bone_frame_fingerprint(skeleton)) {
        Some(joints) => joints,
        None => {
            let Some(BodyBinding::Appearance(a)) = binding else {
                return Err(CharacterError::Invalid(
                    "unknown authored bone-frame fingerprint",
                ));
            };
            let joints = appearance::calibration(a).ok_or(CharacterError::Invalid(
                "unknown authored bone-frame fingerprint",
            ))?;
            if [joints.wrist, joints.torso, joints.shoulder, joints.elbow]
                .iter()
                .any(|i| *i >= skeleton.bones.len())
            {
                return Err(CharacterError::Invalid(
                    "authored joints outside the skeleton",
                ));
            }
            report_rebound(BodyBinding::Appearance(a), "skeleton");
            joints
        }
    };
    let chains = joints.chains;
    if chains.iter().any(|(index, parent)| {
        skeleton
            .bones
            .get(*index)
            .is_none_or(|bone| bone.parent != *parent)
    }) {
        return Err(CharacterError::Invalid("invalid authored joint chain"));
    }
    // Validate every bind frame as well as the selected chains; no count-based
    // or approximately similar skeleton may borrow a known calibration.
    let bind = bind_pose(skeleton)?;
    if bind.iter().any(|matrix| !matrix.is_finite()) {
        return Err(CharacterError::Invalid("nonfinite authored bind frame"));
    }
    Ok(joints)
}

impl AnimatedCharacter {
    /// Canonical cached rig, parts, images, clips and supported appearance surfaces.
    pub fn identity(&self) -> Result<u64, String> {
        crate::bundle::character_identity(self)
    }

    /// Digest of the exact shared parameters consumed by hand/gesture runtime.
    /// Full bone-frame admission and bind validation precede this projection.
    pub fn calibration_identity(&self) -> Result<u64, CharacterError> {
        if let Some(original) = &self.original {
            return Ok(self.original_definition(original)?.identity());
        }
        Ok(authored_joints(&self.skeleton, self.binding())?.identity())
    }

    /// Bind the body to what it is drawn as (the first binding stays).
    pub fn bind(&self, binding: BodyBinding) {
        let _ = self.binding.set(binding);
    }
    /// What the body is bound to, if known.
    pub fn binding(&self) -> Option<BodyBinding> {
        self.binding.get().copied()
    }

    /// The closed definition matching every original-clip value exactly.
    fn original_definition(
        &self,
        original: &OriginalClips,
    ) -> Result<&'static appearance::OriginalMotionDefinition, CharacterError> {
        original.validate(&self.skeleton)?;
        let frame = bone_frame_fingerprint(&self.skeleton);
        let clips = crate::bundle::original_clips_identity(original)
            .map_err(|_| CharacterError::Invalid("unencodable original clips"))?;
        appearance::original_motions()
            .into_iter()
            .map(|(_, definition)| definition)
            .chain(
                appearance::original_presentations()
                    .into_iter()
                    .map(|(_, definition)| definition),
            )
            .find(|d| {
                d.bone_frame == frame
                    && d.weapon_bone == original.weapon_bone
                    && d.scale.to_bits() == original.scale.to_bits()
                    && d.strike_animation == original.strike_animation
                    && d.clips == clips
            })
            .map_or_else(
                // A client that revised the body or its motions: the
                // committed definition of what the body is bound to (its
                // clips were validated above; they play as the install
                // has them).
                || {
                    let binding = self
                        .binding()
                        .ok_or(CharacterError::Invalid("unknown original-clip definition"))?;
                    let definition = match binding {
                        BodyBinding::Appearance(a) => appearance::original_motion(a),
                        BodyBinding::Presentation(b) => appearance::original_presentation(b),
                    }
                    .ok_or(CharacterError::Invalid("unknown original-clip definition"))?;
                    if usize::from(original.weapon_bone) >= self.skeleton.bones.len() {
                        return Err(CharacterError::Invalid("weapon bone outside the skeleton"));
                    }
                    report_rebound(binding, "skeleton or motions");
                    Ok(definition)
                },
                Ok,
            )
    }

    /// Digest of the canonical original gesture clips, for closed definitions.
    pub fn original_clip_digest(&self) -> Result<u64, String> {
        crate::bundle::original_clips_identity(
            self.original
                .as_deref()
                .ok_or("Not an original-clip body")?,
        )
    }
    /// The original-clip parameters (scale, weapon-hand bone, strike class).
    pub fn original_parameters(&self) -> Option<(f32, u16, u8)> {
        self.original
            .as_deref()
            .map(|o| (o.scale, o.weapon_bone, o.strike_animation))
    }
    /// True for bodies presented through their original clips.
    /// Bones of the body's skeleton.
    pub fn bone_count(&self) -> usize {
        self.skeleton.bones.len()
    }
    /// Proof from the actual converted canonical rig, including every bind
    /// float/parent/flag. A race label or bare bone count grants nothing.
    pub fn canonical_taru_event_rig(&self) -> Result<crate::original_emote::TaruEventRig, String> {
        crate::original_emote::TaruEventRig::from_character(self)
    }
    /// Skinned parts drawn.
    pub fn parts_len(&self) -> usize {
        self.parts.len()
    }
    pub fn is_original(&self) -> bool {
        self.original.is_some()
    }

    /// Playback clock: legacy bodies advance 30 sample frames per second;
    /// original-clip bodies advance source ticks (each clip at its own rate).
    pub fn clock_rate(&self) -> f32 {
        if self.original.is_some() {
            ORIGINAL_TICKS_PER_SECOND
        } else {
            LEGACY_FRAMES_PER_SECOND
        }
    }

    /// Attach original-clip presentation to a source assembly. The identity
    /// of the parts, locomotion clips and images is unchanged.
    pub fn with_original(mut self, original: OriginalClips) -> Result<Self, CharacterError> {
        if self.alternate_surface.is_some() {
            return Err(CharacterError::Invalid("original body has one surface"));
        }
        original.validate(&self.skeleton)?;
        self.original = Some(Box::new(original));
        Ok(self)
    }

    /// Whether this body draws the same body as `other` (a frozen body it
    /// presents): the same skeleton, the clips it plays, bind-posed mesh, and
    /// Default-head surface texel for texel (images matched by use, so a body
    /// that also carries an Alternate head still matches its Default head).
    pub fn presents_body_of(&self, other: &AnimatedCharacter) -> bool {
        // Every clip this body plays is one of the other's clips (an
        // original-clip cache keeps just the locomotion clips it composes).
        let same_clips = !self.clips.is_empty()
            && self.clips.iter().all(|a| {
                other.clips.iter().any(|b| {
                    a.tag == b.tag
                        && a.frame_count == b.frame_count
                        && a.timing.to_bits() == b.timing.to_bits()
                        && a.bones.len() == b.bones.len()
                        && a.bones.iter().zip(&b.bones).all(|(x, y)| same_tracks(x, y))
                })
            });
        let meshes = || -> Result<bool, CharacterError> {
            let ours = pose_mesh(&self.parts, &bind_pose(&self.skeleton)?)?;
            let theirs = pose_mesh(&other.parts, &bind_pose(&other.skeleton)?)?;
            let a = build_surface(&self.parts, &self.images, false)?;
            let b = other.surface_for_head(HumeHead::Default)?;
            Ok(ours == theirs
                && a.vertices.len() == b.vertices.len()
                && a.vertices.iter().zip(&b.vertices).all(|(x, y)| {
                    x.uv == y.uv
                        && x.alpha_cutoff.to_bits() == y.alpha_cutoff.to_bits()
                        && x.alpha_mode == y.alpha_mode
                        && a.images.get(x.layer as usize) == b.images.get(y.layer as usize)
                }))
        };
        self.skeleton.bones == other.skeleton.bones && same_clips && meshes().unwrap_or(false)
    }

    /// Loads both observed appearances after proving that every posed vertex
    /// and face index is shared. Only the independently decoded surface varies.
    pub fn load_hume_appearances(root: &std::path::Path) -> Result<Self, CharacterError> {
        let mut base = Self::load_hume(root)?;
        let alternate = Self::load_hume_with_head(root, HumeHead::Alternate)?;
        if base.parts.len() != alternate.parts.len() {
            return Err(CharacterError::Invalid("appearance part counts differ"));
        }
        for (a, b) in base.parts.iter().zip(&alternate.parts) {
            if a.tag != b.tag
                || a.header_words != b.header_words
                || a.bone_palette != b.bone_palette
                || a.vertices != b.vertices
                || a.faces.len() != b.faces.len()
                || a.faces.iter().zip(&b.faces).any(|(a, b)| {
                    a.indices != b.indices || a.material != b.material || a.color != b.color
                })
            {
                return Err(CharacterError::Invalid(
                    "appearance geometry is not interchangeable",
                ));
            }
        }
        let mut surface = alternate.surface()?;
        for (name, image) in &alternate.images {
            match base.images.iter().find(|(id, _)| id == name) {
                Some((_, existing)) if existing != image => {
                    return Err(CharacterError::Invalid("conflicting appearance image"))
                }
                Some(_) => {}
                None => base.images.push((*name, image.clone())),
            }
        }
        for vertex in &mut surface.vertices {
            if vertex.layer != 0 {
                let name = alternate.images[vertex.layer as usize - 1].0;
                vertex.layer =
                    base.images.iter().position(|(id, _)| *id == name).unwrap() as u32 + 1;
            }
        }
        base.alternate_surface = Some(surface.vertices);
        Ok(base)
    }

    pub fn supports_head(&self, head: HumeHead) -> bool {
        head == HumeHead::Default || self.alternate_surface.is_some()
    }

    pub fn surface_for_head(
        &self,
        head: HumeHead,
    ) -> Result<engine::surface::MeshSurface, CharacterError> {
        let mut surface = self.surface()?;
        if head == HumeHead::Alternate {
            surface.vertices = self
                .alternate_surface
                .as_ref()
                .ok_or(CharacterError::Invalid("appearance unavailable"))?
                .clone();
        }
        Ok(surface)
    }

    pub fn load_hume(root: &std::path::Path) -> Result<Self, CharacterError> {
        Self::load_hume_with_head(root, HumeHead::Default)
    }

    /// Loads the complete selected head, including its own face UV coordinates.
    /// The two observed heads cannot be represented by a texture-only swap.
    pub fn load_hume_with_head(
        root: &std::path::Path,
        head: HumeHead,
    ) -> Result<Self, CharacterError> {
        let head = match head {
            HumeHead::Default => "ROM/27/100.DAT",
            HumeHead::Alternate => "ROM/27/99.DAT",
        };
        let parts = [
            head,
            "ROM/28/7.DAT",
            "ROM/28/52.DAT",
            "ROM/28/84.DAT",
            "ROM/28/116.DAT",
        ];
        Self::load_rig(
            root,
            CharacterRigFiles {
                skeleton: "ROM/27/82.DAT",
                motions: &["ROM/27/82.DAT", "ROM/27/83.DAT"],
                parts: &parts,
            },
        )
    }

    /// Loads a rig from an explicit owned-asset manifest. The manifest is kept
    /// separate from the Hume convenience API so race-specific skeletons,
    /// motion packs, and body parts can be registered without changing save or
    /// presentation formats. Canonical assets must remain within the root;
    /// each regular file is limited to 8 MiB and unique files total 32 MiB.
    pub fn load_rig(
        root: &std::path::Path,
        files: CharacterRigFiles<'_>,
    ) -> Result<Self, CharacterError> {
        if files.motions.is_empty()
            || files.motions.len() > 64
            || files.parts.is_empty()
            || files.parts.len() > 128
        {
            return Err(CharacterError::Invalid("invalid rig asset manifest"));
        }
        let paths: Vec<_> = std::iter::once(files.skeleton)
            .chain(files.motions.iter().copied())
            .chain(files.parts.iter().copied())
            .collect();
        let assets = OwnedRigAssets::load(root, &paths)?;
        let mut skeletons = formats::skeleton::collect(assets.get(files.skeleton)?)?;
        if skeletons.len() != 1 {
            return Err(CharacterError::Invalid("expected one character skeleton"));
        }
        let mut clips = Vec::new();
        let mut parts = Vec::new();
        let mut images = Vec::new();
        for path in files.motions {
            clips.extend(formats::motion::collect(assets.get(path)?)?);
        }
        for path in files.parts {
            let bytes = assets.get(path)?;
            let meshes = formats::skinned::collect(bytes)?;
            for texture in formats::texture::textures(bytes)? {
                let image = engine::surface::RgbaImage {
                    width: texture.width,
                    height: texture.height,
                    pixels: texture.decode_rgba(),
                };
                if let Some((_, existing)) = images.iter().find(|(name, _)| *name == texture.name) {
                    if existing != &image {
                        return Err(CharacterError::Invalid(
                            "conflicting character texture identifier",
                        ));
                    }
                } else {
                    images.push((texture.name, image));
                }
            }
            if meshes.is_empty() {
                return Err(CharacterError::Invalid("character part has no mesh"));
            }
            parts.extend(meshes);
        }
        let character = Self {
            binding: Default::default(),
            skeleton: skeletons.remove(0),
            parts,
            clips,
            images,
            alternate_surface: None,
            original: None,
        };
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            character.mesh(state, 0.)?;
            character.mesh(state, character.period(state)?)?;
        }
        Ok(character)
    }

    pub fn mesh(&self, state: Locomotion, frame: f32) -> Result<MeshData, CharacterError> {
        self.mesh_with_gesture(state, frame, None)
    }
    pub fn mesh_with_gesture(
        &self,
        state: Locomotion,
        frame: f32,
        gesture: Option<(Gesture, f32)>,
    ) -> Result<MeshData, CharacterError> {
        self.mesh_from_local(&self.sample_locomotion(state, frame)?, gesture)
    }
    pub fn mesh_from_local(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
    ) -> Result<MeshData, CharacterError> {
        let pose = self.pose_from_local(local, gesture)?;
        let mut mesh = pose_mesh(&self.parts, &pose)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    /// Authored positive-X prop frame selected by an exact observed bone-frame
    /// fingerprint. The legacy wrist80 math is unchanged; wrist47 follows the
    /// separately audited authored body/gesture/prop presentation convention.
    /// Engine-oriented at bind pose, then follows the same animated joint transform.
    pub fn hand_attachment(
        &self,
        state: Locomotion,
        frame: f32,
        gesture: Option<(Gesture, f32)>,
    ) -> Result<Mat4, CharacterError> {
        self.hand_from_local(&self.sample_locomotion(state, frame)?, gesture)
    }
    pub fn hand_from_local(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
    ) -> Result<Mat4, CharacterError> {
        if let Some(original) = &self.original {
            return self.original_hand(original, local, gesture);
        }
        let joints = authored_joints(&self.skeleton, self.binding())?;
        let pose = self.pose_from_local(local, gesture)?;
        let bind = bind_pose(&self.skeleton)?;
        let orientation = glam::Mat3::from_mat4(bind[joints.wrist]);
        if orientation.determinant().abs() < 1e-8 {
            return Err(CharacterError::Invalid("singular wrist bind frame"));
        }
        let presentation = actor_frame();
        let attachment = match joints.frame_policy {
            FramePolicy::InverseBindRotation => {
                presentation
                    * pose[joints.wrist]
                    * Mat4::from_mat3(orientation.inverse())
                    * presentation.inverse()
            }
        };
        if !attachment.is_finite() {
            return Err(CharacterError::Invalid("invalid wrist attachment"));
        }
        Ok(attachment)
    }
    #[cfg(test)]
    fn pose_with_gesture(
        &self,
        state: Locomotion,
        frame: f32,
        gesture: Option<(Gesture, f32)>,
    ) -> Result<Vec<Mat4>, CharacterError> {
        self.pose_from_local(&self.sample_locomotion(state, frame)?, gesture)
    }
    /// The right weapon-hand bone frame, engine-oriented at bind pose (the
    /// same prop convention as the calibrated wrist), under the root scale.
    fn original_hand(
        &self,
        original: &OriginalClips,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
    ) -> Result<Mat4, CharacterError> {
        let pose = self.pose_from_local(local, gesture)?;
        self.hand_frame(original, &pose)
    }
    fn hand_frame(&self, original: &OriginalClips, pose: &[Mat4]) -> Result<Mat4, CharacterError> {
        let bone = usize::from(original.weapon_bone);
        let bind_local = sample_original_locals(&self.skeleton, &[], 0.)?;
        let bind = original_global_pose(&self.skeleton, &bind_local, &[])?;
        let orientation = glam::Mat3::from_mat4(
            *bind
                .get(bone)
                .ok_or(CharacterError::Invalid("weapon bone outside pose"))?,
        );
        if orientation.determinant().abs() < 1e-8 {
            return Err(CharacterError::Invalid("singular weapon-hand bind frame"));
        }
        let presentation = actor_frame();
        let attachment = presentation
            * pose[bone]
            * Mat4::from_mat3(orientation.inverse())
            * presentation.inverse();
        if !attachment.is_finite() {
            return Err(CharacterError::Invalid("invalid weapon-hand attachment"));
        }
        Ok(attachment)
    }
    fn locomotion_tags(state: Locomotion) -> [[u8; 4]; 2] {
        match state {
            Locomotion::Idle => [*b"idl0", *b"idl1"],
            Locomotion::Walk => [*b"wlk0", *b"wlk1"],
            Locomotion::Run => [*b"run0", *b"run1"],
            Locomotion::Rest => [*b"si10", *b"si11"],
            Locomotion::Downed => [*b"ded0", *b"ded1"],
            Locomotion::Back => [*b"mvb0", *b"mvb1"],
            Locomotion::Left => [*b"mvl0", *b"mvl1"],
            Locomotion::Right => [*b"mvr0", *b"mvr1"],
        }
    }
    pub fn sample_locomotion(
        &self,
        state: Locomotion,
        frame: f32,
    ) -> Result<LocalPose, CharacterError> {
        if self.original.is_some() {
            if !frame.is_finite() || frame < 0. {
                return Err(CharacterError::Invalid("invalid original source time"));
            }
            let clips = Self::locomotion_tags(state)
                .iter()
                .map(|tag| {
                    self.locomotion_clip(*tag)
                        .ok_or(CharacterError::Invalid("missing locomotion clip"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            return sample_locals_order(
                &self.skeleton,
                &clips,
                frame,
                state != Locomotion::Downed,
                true,
                true,
            );
        }
        let tags = match state {
            Locomotion::Idle => [*b"idl0", *b"idl1"],
            Locomotion::Walk => [*b"wlk0", *b"wlk1"],
            Locomotion::Run => [*b"run0", *b"run1"],
            Locomotion::Rest => [*b"si10", *b"si11"],
            Locomotion::Downed => [*b"ded0", *b"ded1"],
            Locomotion::Back => [*b"mvb0", *b"mvb1"],
            Locomotion::Left => [*b"mvl0", *b"mvl1"],
            Locomotion::Right => [*b"mvr0", *b"mvr1"],
        };
        let clips = tags
            .iter()
            .map(|tag| {
                self.clips
                    .iter()
                    .find(|c| c.tag == *tag)
                    .ok_or(CharacterError::Invalid("missing locomotion clip"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        sample_locals(&self.skeleton, &clips, frame, state != Locomotion::Downed)
    }
    /// Original gestures replace the locomotion parts with the gesture's own
    /// clips, played at their source rate from the gesture start (held at the
    /// last frame), blended in and out over a short authored window.
    fn original_pose(
        &self,
        original: &OriginalClips,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Option<Armament>,
    ) -> Result<Vec<Mat4>, CharacterError> {
        let local = self.original_local(original, local, gesture, armament)?;
        self.original_global(original, &local)
    }
    fn original_global(
        &self,
        original: &OriginalClips,
        local: &LocalPose,
    ) -> Result<Vec<Mat4>, CharacterError> {
        let scale = Mat4::from_scale(Vec3::splat(original.scale));
        Ok(original_global_pose(&self.skeleton, local, &[])?
            .into_iter()
            .map(|m| scale * m)
            .collect())
    }
    /// The op 0x05 timing of an original gesture: an armed Strike's swing
    /// routine (the bare-handed bank's first swing without an armament),
    /// and the emote routines' D and 10/10 for Wave and Bow
    /// (SPEC-motion-blend §1.6, checked on the owned `em00`/`em02`). Caches
    /// baked before the commands were cached use the spec table.
    fn gesture_command(
        &self,
        gesture: Gesture,
        armament: Option<Armament>,
    ) -> crate::original_blend::Command {
        use crate::original_blend::{table, Command};
        match gesture {
            Gesture::Wave => {
                return Command::new(table::WAVE_TICKS, table::EMOTE.0, table::EMOTE.1)
            }
            Gesture::Bow => return Command::new(table::BOW_TICKS, table::EMOTE.0, table::EMOTE.1),
            Gesture::Emote(kind) => {
                return self
                    .original_emote(kind)
                    .map(|e| e.command())
                    .unwrap_or(Command::new(0, table::EMOTE.0, table::EMOTE.1))
            }
            Gesture::Strike => (),
        }
        let armament = armament.unwrap_or(Armament::UNARMED);
        self.armory()
            .and_then(|a| a.bank(armament.class))
            .and_then(|bank| bank.swing_command(armament.swing))
            .unwrap_or(Command::new(0, table::SWING.0, table::SWING.1))
    }
    /// Stage S3r: an original body's cached routine emote.
    pub fn original_emote_routine(
        &self,
        kind: world_core::emote::Kind,
    ) -> Option<&crate::original_emote::Routine> {
        self.armory()?.emotes()?.routine(kind)
    }
    /// Stage S3r: the local pose of a routine emote `ticks` into the world's
    /// window. The playing step's parts sample at their own cycle fraction;
    /// a later step crossfades from the earlier one over its blend-in; the
    /// routine weighs in over its first step's blend-in (not when it
    /// continues a seated pose) and out over its ending step's blend-out
    /// after its last step ends (a held routine stays).
    fn routine_local(
        &self,
        routine: &crate::original_emote::Routine,
        kind: world_core::emote::Kind,
        local: &LocalPose,
        ticks: f32,
    ) -> Result<LocalPose, CharacterError> {
        use crate::original_blend::{cycle_ticks, ticks as blend};
        let missing = || CharacterError::Invalid("missing original emote routine clip");
        // Stage S3s: an effect-only job emote keeps the idle body.
        if routine.steps().is_empty() {
            return Ok(local.clone());
        }
        let sample = |index: usize| -> Result<LocalPose, CharacterError> {
            let step = routine.steps()[index];
            let parts = routine.parts(step.family()).ok_or_else(missing)?;
            let fraction = routine.fraction(index, ticks).ok_or_else(missing)?;
            let layers: Vec<_> = parts
                .iter()
                .map(|c| (*c, fraction * cycle_ticks(c), false))
                .collect();
            sample_layers(&self.skeleton, &layers, true, true)
        };
        let (index, step) = routine.step_at(ticks);
        let mut target = sample(index)?;
        let entering = (ticks - f32::from(step.start())) / blend(step.command().blend_in);
        if index > 0 && entering < 1. {
            target = sample(index - 1)?.mix_original(&target, entering.clamp(0., 1.))?;
        }
        let first = routine.steps()[0];
        let weigh_in = if kind.continues() {
            1.
        } else {
            (ticks / blend(first.command().blend_in)).clamp(0., 1.)
        };
        let weigh_out = match routine.end() {
            Some(end) if !kind.held() => {
                let out = routine
                    .steps()
                    .iter()
                    .filter(|s| s.span().map(|n| u32::from(s.start()) + n) == Some(end))
                    .map(|s| s.command().blend_out)
                    .max()
                    .unwrap_or(0);
                1. - ((ticks - end as f32) / blend(out)).clamp(0., 1.)
            }
            _ => 1.,
        };
        local.mix_original(&target, weigh_in * weigh_out)
    }
    /// re688: the body's own face motion `tag` (`eye3`, `mou4`), if its
    /// skeleton file carries one. Face clips track only face bones (the
    /// eyelids, the jaw).
    pub fn face_clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.clips.iter().find(|c| {
            c.tag == tag
                && c.frame_count > 0
                && c.timing.is_finite()
                && c.timing > 0.
                && c.bones.len() <= 8
                && c.bones
                    .iter()
                    .all(|b| (b.bone_index as usize) < self.skeleton.bones.len())
        })
    }
    /// re688: one play of face motion `tag` at rate 1, in ticks.
    pub fn face_ticks(&self, tag: [u8; 4]) -> Option<f32> {
        self.face_clip(tag).and_then(face_clip_ticks)
    }
    /// Whether `skeleton` has this body's bones under the same parents.
    pub fn same_bone_tree(&self, skeleton: &Skeleton) -> bool {
        self.skeleton.bones.len() == skeleton.bones.len()
            && self
                .skeleton
                .bones
                .iter()
                .zip(&skeleton.bones)
                .all(|(a, b)| a.parent == b.parent)
    }
    /// re688: whether `skeleton` is this body's own (a race's face clips
    /// apply only to that race's skeleton).
    pub fn has_skeleton(&self, skeleton: &Skeleton) -> bool {
        self.skeleton.bones == skeleton.bones
    }
    /// re688 (SPEC-event-actor-flags §6): `local` with face motions over
    /// it. Each `(clip, ticks, weight)` plays its clip once (clamped at its
    /// last frame) `ticks` after it started and mixes the bones it tracks
    /// toward it by `weight`; every other bone keeps `local`. The clip is
    /// composed with the body's own convention (original-clip bodies:
    /// motion · bind; authored bodies: bind · motion).
    pub fn face_local(
        &self,
        local: &LocalPose,
        layers: &[(&Motion, f32, f32)],
    ) -> Result<LocalPose, CharacterError> {
        if local.joints.len() != self.skeleton.bones.len() {
            return Err(CharacterError::Invalid("face pose outside skeleton"));
        }
        let mut out = local.clone();
        for &(clip, ticks, weight) in layers {
            let weight = weight.clamp(0., 1.);
            if weight == 0. || !ticks.is_finite() || ticks < 0. {
                continue;
            }
            if clip
                .bones
                .iter()
                .any(|b| b.bone_index as usize >= self.skeleton.bones.len())
            {
                return Err(CharacterError::Invalid("face clip outside skeleton"));
            }
            let sampled = sample_layers(
                &self.skeleton,
                &[(clip, ticks, false)],
                self.original.is_some(),
                true,
            )?;
            for bone in &clip.bones {
                let i = bone.bone_index as usize;
                let (a, b) = (&out.joints[i], &sampled.joints[i]);
                let to = if a.rotation.dot(b.rotation) < 0. {
                    -b.rotation
                } else {
                    b.rotation
                };
                out.joints[i] = JointTransform {
                    scale: a.scale.lerp(b.scale, weight),
                    rotation: a.rotation.lerp(to, weight).normalize(),
                    translation: a.translation.lerp(b.translation, weight),
                };
            }
        }
        Ok(out)
    }
    /// Gate E2: the local pose with an event routine `ticks` into its run
    /// (ops 0x5B/0x66): the playing step's parts at their cycle fraction,
    /// a later step crossfading from the earlier one over its blend-in,
    /// the routine weighing in over its first step's blend-in and out over
    /// the largest blend-out after its last step ends. Only original-clip
    /// bodies play it; others keep `local`.
    pub fn event_local(
        &self,
        routine: &crate::original_emote::EventRoutine,
        local: &LocalPose,
        ticks: f32,
    ) -> Result<LocalPose, CharacterError> {
        if routine.taru_core_only() {
            // A proved routine is not transferable to another consuming rig.
            return self.event_local_rig(routine, local, ticks);
        }
        if self.original.is_none() || !ticks.is_finite() {
            return Ok(local.clone());
        }
        self.event_local_rig(routine, local, ticks)
    }

    /// Sample actor-owned event controllers, independently of the named
    /// program which installed them. Each part composes its own controller
    /// stack over this frame's lower pose; untracked joints keep lower locals.
    pub fn event_controllers_local(
        &self,
        controllers: &crate::original_emote::event_motion::BodyControllers,
        local: &LocalPose,
    ) -> Result<LocalPose, CharacterError> {
        if controllers.is_empty() {
            return Ok(local.clone());
        }
        let mut composed = local.clone();
        for part in 0..3 {
            let lower = composed.clone();
            let mut mixed = lower.clone();
            let samples = controllers
                .samples(part)
                .map_err(|_| CharacterError::Invalid("Invalid event controller part"))?;
            if samples.iter().all(|sample| sample.motion.is_none()) {
                continue;
            }
            for sample in samples {
                let target = match sample.motion {
                    Some(motion) => {
                        if sample.rig != self.semantic_rig_identity() {
                            return Err(CharacterError::Invalid(
                                "Event controller consuming rig changed",
                            ));
                        }
                        if sample.taru_core && self.canonical_taru_event_rig().is_err() {
                            return Err(CharacterError::Invalid(
                                "Event controller bound to another rig",
                            ));
                        }
                        if motion.timing <= 0. || !motion.timing.is_finite() {
                            return Err(CharacterError::Invalid("Event controller timing invalid"));
                        }
                        let ticks = sample.frame * 2. / motion.timing;
                        Self::over(&self.skeleton, &lower, &[(motion, ticks, false)])?
                    }
                    None => lower.clone(),
                };
                mixed = mixed.mix_original(&target, sample.weight)?;
            }
            composed = mixed;
        }
        Ok(composed)
    }
    /// Shared owned-rig event sampling, including non-PC single-part routines.
    pub(crate) fn event_local_rig(
        &self,
        routine: &crate::original_emote::EventRoutine,
        local: &LocalPose,
        ticks: f32,
    ) -> Result<LocalPose, CharacterError> {
        use crate::original_blend::{cycle_ticks, ticks as blend};
        if routine.taru_core_only() && self.canonical_taru_event_rig().is_err() {
            return Err(CharacterError::Invalid(
                "certified event routine targets another rig",
            ));
        }
        if !ticks.is_finite() {
            return Err(CharacterError::Invalid("nonfinite event routine time"));
        }
        let missing = || CharacterError::Invalid("missing event routine clip");
        let ticks = ticks.max(0.);
        let first = routine.steps()[0];
        if ticks < f32::from(first.start()) {
            return Ok(local.clone());
        }
        let sample = |index: usize| -> Result<LocalPose, CharacterError> {
            let parts = routine.layers(index).ok_or_else(missing)?;
            let fraction = routine.fraction(index, ticks).ok_or_else(missing)?;
            let layers: Vec<_> = parts
                .iter()
                .map(|c| (c, fraction * cycle_ticks(c), false))
                .collect();
            if routine.taru_core_only() {
                //93-joint core routines intentionally omit garment joints.
                // Preserve the supplied lower-composed/bind locals, never
                // stale previous-frame matrices or a fabricated83-joint rig.
                Self::over(&self.skeleton, local, &layers)
            } else {
                sample_layers(&self.skeleton, &layers, true, true)
            }
        };
        let (index, step) = routine.step_at(ticks);
        let mut target = sample(index)?;
        let entering = (ticks - f32::from(step.start())) / blend(step.command().blend_in);
        if index > 0 && entering < 1. {
            target = sample(index - 1)?.mix_original(&target, entering.clamp(0., 1.))?;
        }
        let weigh_in =
            ((ticks - f32::from(first.start())) / blend(first.command().blend_in)).clamp(0., 1.);
        let weigh_out = match routine.end() {
            Some(end) => {
                let out = routine
                    .steps()
                    .iter()
                    .map(|s| s.command().blend_out)
                    .max()
                    .unwrap_or(0);
                1. - ((ticks - end as f32) / blend(out)).clamp(0., 1.)
            }
            None => 1.,
        };
        local.mix_original(&target, weigh_in * weigh_out)
    }
    /// Stage S3p: an original body's cached standing emote.
    pub fn original_emote(
        &self,
        kind: world_core::emote::Kind,
    ) -> Option<&crate::original_emote::Entry> {
        if kind.routine() {
            return None;
        }
        self.armory()?.emotes()?.entry(kind.command_id())
    }
    /// Length in ticks of an original Strike: the swing's D (its own cycle
    /// when uncached) plus its blend-out back to locomotion.
    pub fn strike_ticks(&self, armament: Option<Armament>) -> Result<f32, CharacterError> {
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "strike window requires an original body",
        ))?;
        let command = self.gesture_command(Gesture::Strike, armament);
        let lead = match (armament, original.armory.as_deref()) {
            (Some(a), Some(armory)) => {
                let bank = armory
                    .bank(a.class)
                    .ok_or(CharacterError::Invalid("missing original battle bank"))?;
                let (_, family) = bank
                    .swing(a.swing)
                    .ok_or(CharacterError::Invalid("missing original swing"))?;
                bank.parts(family)
                    .ok_or(CharacterError::Invalid("missing original swing"))?[0]
            }
            _ => &original.gestures[2][0],
        };
        let span = if command.duration > 0 {
            f32::from(command.duration)
        } else {
            crate::original_blend::cycle_ticks(lead)
        };
        Ok(span + crate::original_blend::ticks(command.blend_out))
    }
    /// The timing of an original Strike's swing in routine ticks: its D
    /// (its clip's own cycle when D is 0) and its command's blend-in and
    /// blend-out (SPEC-motion-blend §1.6).
    pub fn strike_timing(
        &self,
        armament: Option<Armament>,
    ) -> Result<StrikeTiming, CharacterError> {
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "strike timing requires an original body",
        ))?;
        let (parts, _) = self.swing_parts(original, armament)?;
        let command = self.gesture_command(Gesture::Strike, armament);
        Ok(StrikeTiming {
            span: if command.duration > 0 {
                f32::from(command.duration)
            } else {
                crate::original_blend::cycle_ticks(parts[0])
            },
            blend_in: crate::original_blend::ticks(command.blend_in),
            blend_out: crate::original_blend::ticks(command.blend_out),
        })
    }
    /// `local` with swings laid over it in order, each `(swing, ticks,
    /// weight)`: the armament's swing `ticks` routine ticks in (held on its
    /// last frame after its D), mixed in by `weight`. A later swing mixes
    /// over the earlier ones, so a swing still playing under a newer one
    /// carries on until the newer one is fully in.
    pub fn strike_layers(
        &self,
        local: &LocalPose,
        armament: Armament,
        layers: &[(u8, f32, f32)],
    ) -> Result<LocalPose, CharacterError> {
        let original = self.original.as_deref().ok_or(CharacterError::Invalid(
            "strike layers require an original body",
        ))?;
        let mut pose = local.clone();
        for &(swing, ticks, weight) in layers {
            if !ticks.is_finite() || !weight.is_finite() {
                return Err(CharacterError::Invalid("invalid strike layer"));
            }
            if weight <= 0. {
                continue;
            }
            let target =
                self.strike_target(original, &pose, Some(armament.with_swing(swing)), ticks)?;
            pose = pose.mix_original(&target, weight)?;
        }
        Ok(pose)
    }
    /// The clips of a Strike: an armed Strike plays the armament's swing of
    /// the class's bank (rotating over `ati0..2`); the bare-handed first
    /// swing (and a body without an armament) keeps the identity-bound
    /// gesture clips. `true` when the bank's clips are played.
    fn swing_parts<'a>(
        &'a self,
        original: &'a OriginalClips,
        armament: Option<Armament>,
    ) -> Result<(Vec<&'a Motion>, bool), CharacterError> {
        if let (Some(a), Some(armory)) = (armament, original.armory.as_deref()) {
            let bank = armory
                .bank(a.class)
                .ok_or(CharacterError::Invalid("missing original battle bank"))?;
            let (index, family) = bank
                .swing(a.swing)
                .ok_or(CharacterError::Invalid("missing original swing"))?;
            if a.class != Armament::UNARMED.class || index != 0 {
                return Ok((
                    bank.parts(family)
                        .ok_or(CharacterError::Invalid("missing original swing"))?
                        .to_vec(),
                    true,
                ));
            }
        }
        let index = OriginalClips::index(Gesture::Strike).expect("strike gesture clips");
        Ok((original.gestures[index].iter().collect(), false))
    }
    /// The pose a Strike's swing holds `t` routine ticks in: its clip over
    /// its D, held on its last frame. A bone a bank swing does not track
    /// keeps its placement in `local` (e.g. hidden ranged or shield bones),
    /// not its bind.
    fn strike_target(
        &self,
        original: &OriginalClips,
        local: &LocalPose,
        armament: Option<Armament>,
        t: f32,
    ) -> Result<LocalPose, CharacterError> {
        let (parts, armed) = self.swing_parts(original, armament)?;
        let cycle = crate::original_blend::cycle_ticks(parts[0]);
        let span = self.strike_timing(armament)?.span;
        let ticks = t.clamp(0., span) * (cycle / span);
        let mut target = sample_locals_order(&self.skeleton, &parts, ticks, false, true, true)?;
        if armed {
            let covered = tracked(&self.skeleton, parts.iter().copied());
            for (i, joint) in target.joints.iter_mut().enumerate() {
                if !covered[i] {
                    *joint = local
                        .joints
                        .get(i)
                        .ok_or(CharacterError::Invalid("pose outside skeleton"))?
                        .clone();
                }
            }
        }
        match armament {
            Some(armament) => self.held(target, armament),
            None => Ok(target),
        }
    }
    /// The local pose with the gesture applied.
    fn original_local(
        &self,
        original: &OriginalClips,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
        armament: Option<Armament>,
    ) -> Result<LocalPose, CharacterError> {
        Ok(if let Some((gesture, phase)) = gesture {
            if !phase.is_finite() || !(0. ..=1.).contains(&phase) {
                return Err(CharacterError::Invalid("invalid gesture phase"));
            }
            // Stage S3r: a routine emote plays its own steps; a cache baked
            // before S3r has none: stand.
            if let Gesture::Emote(kind) = gesture {
                if kind.routine() {
                    return match self.original_emote_routine(kind) {
                        Some(routine) => self.routine_local(
                            routine,
                            kind,
                            local,
                            phase * f32::from(kind.ticks()),
                        ),
                        None => Ok(local.clone()),
                    };
                }
            }
            let parts = match gesture {
                Gesture::Strike => self.swing_parts(original, armament)?.0,
                _ => match OriginalClips::index(gesture) {
                    Some(index) => original.gestures[index].iter().collect(),
                    None => match gesture {
                        Gesture::Emote(kind) => match self.original_emote(kind) {
                            Some(entry) => entry.parts().iter().collect(),
                            // A cache baked before S3p has no such emote: stand.
                            None => return Ok(local.clone()),
                        },
                        _ => unreachable!(),
                    },
                },
            };
            let lead = parts[0];
            // Stage S3n (SPEC-motion-blend §1.3/§1.6): the clip plays from
            // its start over its routine's D ticks (its own cycle when D is
            // 0), weighted in linearly over the command's blend-in, held on
            // its last frame and weighted back out over its blend-out.
            let command = self.gesture_command(gesture, armament);
            let cycle = crate::original_blend::cycle_ticks(lead);
            let span = if command.duration > 0 {
                f32::from(command.duration)
            } else {
                cycle
            };
            let (blend_in, blend_out) = (
                crate::original_blend::ticks(command.blend_in),
                crate::original_blend::ticks(command.blend_out),
            );
            let window = match gesture {
                Gesture::Strike => span + blend_out,
                _ => OriginalClips::window(gesture),
            };
            let t = phase * window;
            let end = span.min(window - blend_out).max(0.);
            let target = match gesture {
                Gesture::Strike => self.strike_target(original, local, armament, t)?,
                _ => {
                    let ticks = t.min(end) * (cycle / span);
                    sample_locals_order(&self.skeleton, &parts, ticks, false, true, true)?
                }
            };
            let weight =
                (t / blend_in).clamp(0., 1.) * (1. - ((t - end) / blend_out).clamp(0., 1.));
            local.mix_original(&target, weight)?
        } else {
            local.clone()
        })
    }
    fn pose_from_local(
        &self,
        local: &LocalPose,
        gesture: Option<(Gesture, f32)>,
    ) -> Result<Vec<Mat4>, CharacterError> {
        if let Some(original) = &self.original {
            return self.original_pose(original, local, gesture, None);
        }
        let mut pose = global_pose(&self.skeleton, local)?;
        if let Some((gesture, phase)) = gesture {
            if !phase.is_finite() || !(0. ..=1.).contains(&phase) {
                return Err(CharacterError::Invalid("invalid gesture phase"));
            }
            // Same frozen authored transforms, selected by exact rig evidence.
            // Native body/gesture/prop evidence is separate from retail motion
            // claims. Shared definition bits bind these actual authored values.
            let joints = authored_joints(&self.skeleton, self.binding())?;
            let ease = |t: f32| {
                let t = t.clamp(0., 1.);
                t * t * (3. - 2. * t)
            };
            let envelope = ease(phase / joints.envelope_fraction)
                * ease((1. - phase) / joints.envelope_fraction);
            match gesture {
                Gesture::Bow => transform_subtree(
                    &self.skeleton,
                    &mut pose,
                    joints.torso,
                    Quat::from_rotation_z(joints.bow_z * envelope),
                ),
                Gesture::Strike => {
                    transform_subtree(
                        &self.skeleton,
                        &mut pose,
                        joints.shoulder,
                        Quat::from_rotation_z(joints.strike_shoulder_z * envelope),
                    );
                    transform_subtree(
                        &self.skeleton,
                        &mut pose,
                        joints.elbow,
                        Quat::from_rotation_z(joints.strike_elbow_z * envelope),
                    );
                }
                // Stage S3p: no authored calibration exists for the other
                // standing emotes; an authored body stands still.
                Gesture::Emote(_) => (),
                Gesture::Wave => {
                    transform_subtree(
                        &self.skeleton,
                        &mut pose,
                        joints.shoulder,
                        Quat::from_rotation_x(
                            envelope
                                * (joints.wave_x_base
                                    + joints.wave_x_oscillation
                                        * (phase * std::f32::consts::TAU * joints.wave_frequency)
                                            .sin()),
                        ),
                    );
                    transform_subtree(
                        &self.skeleton,
                        &mut pose,
                        joints.elbow,
                        Quat::from_rotation_x(joints.wave_elbow_x * envelope),
                    );
                }
            }
        }
        Ok(pose)
    }

    pub fn surface(&self) -> Result<engine::surface::MeshSurface, CharacterError> {
        build_surface(&self.parts, &self.images, self.original.is_some())
    }

    pub fn has_body_states(&self) -> bool {
        BODY_TAGS
            .iter()
            .all(|tag| self.clips.iter().any(|c| c.tag == *tag))
    }
    pub fn period(&self, state: Locomotion) -> Result<f32, CharacterError> {
        let tag = match state {
            Locomotion::Idle => *b"idl0",
            Locomotion::Walk => *b"wlk0",
            Locomotion::Run => *b"run0",
            Locomotion::Rest => *b"si10",
            Locomotion::Downed => *b"ded0",
            Locomotion::Back => *b"mvb0",
            Locomotion::Left => *b"mvl0",
            Locomotion::Right => *b"mvr0",
        };
        let clip = self
            .locomotion_clip(tag)
            .ok_or(CharacterError::Invalid("missing locomotion clip"))?;
        let frames = f32::from(clip.frame_count.saturating_sub(1).max(1));
        if self.original.is_some() {
            // Source ticks: each sample interval lasts 1 / timing ticks.
            if !clip.timing.is_finite() || clip.timing <= 0. {
                return Err(CharacterError::Invalid("invalid original clip rate"));
            }
            // Source ticks at 60 Hz: one cycle = 2 × frames / timing (§0.1).
            return Ok(2. * (frames / clip.timing));
        }
        Ok(frames)
    }
}

fn transform_subtree(skeleton: &Skeleton, pose: &mut [Mat4], root: usize, rotation: Quat) {
    let pivot = pose[root].transform_point3(Vec3::ZERO);
    let delta =
        Mat4::from_translation(pivot) * Mat4::from_quat(rotation) * Mat4::from_translation(-pivot);
    for (index, matrix) in pose.iter_mut().enumerate().skip(root) {
        let mut ancestor = index;
        while ancestor > root {
            ancestor = skeleton.bones[ancestor].parent as usize;
        }
        if ancestor == root {
            *matrix = delta * *matrix;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::skinned::{Face, SkinVertex};

    struct RigTestDirectory(std::path::PathBuf);

    impl RigTestDirectory {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "ffxi-rig-reader-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn sparse(&self, name: &str, len: usize) {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(self.0.join(name))
                .unwrap()
                .set_len(len as u64)
                .unwrap();
        }
    }

    impl Drop for RigTestDirectory {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn owned_rig_reader_rejects_traversal_and_non_regular_assets() {
        let dir = RigTestDirectory::new();
        for relative in [
            "",
            "../outside.DAT",
            "/outside.DAT",
            "./asset.DAT",
            "a/../b",
        ] {
            assert!(matches!(
                OwnedRigAssets::load(&dir.0, &[relative]),
                Err(CharacterError::Invalid("rig path escapes asset root"))
            ));
        }
        std::fs::create_dir(dir.0.join("folder")).unwrap();
        assert!(matches!(
            OwnedRigAssets::load(&dir.0, &["folder"]),
            Err(CharacterError::Invalid("rig asset is not a regular file"))
        ));
    }

    #[test]
    fn owned_rig_reader_bounds_extents_and_unique_aggregate_before_reads() {
        let dir = RigTestDirectory::new();
        dir.sparse("oversized.DAT", RIG_FILE_LIMIT + 1);
        assert!(matches!(
            OwnedRigAssets::load(&dir.0, &["oversized.DAT"]),
            Err(CharacterError::Invalid("rig asset exceeds file limit"))
        ));
        for name in ["a", "b", "c", "d", "e"] {
            dir.sparse(name, RIG_FILE_LIMIT);
        }
        assert!(matches!(
            OwnedRigAssets::load(&dir.0, &["a", "b", "c", "d", "e"]),
            Err(CharacterError::Invalid("rig assets exceed aggregate limit"))
        ));
        let repeated = OwnedRigAssets::load(&dir.0, &["a", "a", "a", "a", "a"]).unwrap();
        assert_eq!(repeated.bytes.len(), 1);
        assert_eq!(repeated.get("a").unwrap().len(), RIG_FILE_LIMIT);
        let exact = OwnedRigAssets::load(&dir.0, &["a", "b", "c", "d"]).unwrap();
        assert_eq!(
            exact.bytes.values().map(Vec::len).sum::<usize>(),
            RIG_TOTAL_LIMIT
        );
    }

    #[test]
    fn owned_rig_reader_rejects_changed_streams_and_limits_the_actual_read() {
        let mut growing = std::io::Cursor::new([0u8; 32]);
        assert!(matches!(
            read_rig_stream(&mut growing, 7),
            Err(CharacterError::Invalid("rig asset changed during read"))
        ));
        assert_eq!(
            growing.position(),
            8,
            "read only expected extent plus sentinel"
        );
        assert!(matches!(
            read_rig_stream(&[0u8; 6][..], 7),
            Err(CharacterError::Invalid("rig asset changed during read"))
        ));
        assert!(matches!(
            read_rig_stream(std::io::empty(), RIG_FILE_LIMIT + 1),
            Err(CharacterError::Invalid("rig asset exceeds file limit"))
        ));
        assert_eq!(read_rig_stream(&b"rig"[..], 3).unwrap(), b"rig");
        let dir = RigTestDirectory::new();
        dir.sparse("changing", 3);
        let before = std::fs::metadata(dir.0.join("changing")).unwrap();
        std::fs::write(dir.0.join("changing"), b"changed").unwrap();
        assert!(!same_rig_file(
            &before,
            &std::fs::metadata(dir.0.join("changing")).unwrap()
        ));
    }

    #[cfg(unix)]
    #[test]
    fn owned_rig_reader_rejects_symlink_escape_and_deduplicates_inside_aliases() {
        use std::os::unix::fs::symlink;
        let dir = RigTestDirectory::new();
        let outside = RigTestDirectory::new();
        std::fs::write(outside.0.join("asset"), b"outside").unwrap();
        symlink(&outside.0, dir.0.join("escape")).unwrap();
        assert!(matches!(
            OwnedRigAssets::load(&dir.0, &["escape/asset"]),
            Err(CharacterError::Invalid("rig path escapes asset root"))
        ));
        std::fs::write(dir.0.join("asset"), b"inside").unwrap();
        symlink(dir.0.join("asset"), dir.0.join("alias")).unwrap();
        let assets = OwnedRigAssets::load(&dir.0, &["asset", "alias", "asset"]).unwrap();
        assert_eq!(assets.bytes.len(), 1);
        assert!(std::ptr::eq(
            assets.get("asset").unwrap(),
            assets.get("alias").unwrap()
        ));
        assert_eq!(assets.get("asset").unwrap(), b"inside");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn owned_rig_reader_detects_open_descriptor_rename() {
        let dir = RigTestDirectory::new();
        let outside = RigTestDirectory::new();
        std::fs::write(dir.0.join("asset"), b"original").unwrap();
        let path = dir.0.join("asset").canonicalize().unwrap();
        let file = std::fs::File::open(&path).unwrap();
        verify_rig_handle(&file, &path).unwrap();
        std::fs::rename(&path, outside.0.join("moved")).unwrap();
        std::fs::write(&path, b"replacement").unwrap();
        assert!(matches!(
            verify_rig_handle(&file, &path),
            Err(CharacterError::Invalid("rig asset changed during read"))
        ));
    }

    #[test]
    fn owned_hippogryph_kind_two_has_independent_bind_pose_mirror_evidence() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/5/80.DAT")).unwrap();
        let skeleton = formats::skeleton::collect(&bytes).unwrap().remove(0);
        let parts = formats::skinned::collect(&bytes).unwrap();
        let pose = bind_pose(&skeleton).unwrap();
        let mut errors = [0f32; 3];
        let mut count = 0;
        for part in parts.iter().filter(|p| p.header_words[2] == 1) {
            for v in &part.vertices {
                for i in 0..v.influence_count as usize {
                    if v.bindings[i] >> 14 != 2 {
                        continue;
                    }
                    let raw = (v.bindings[i] & 0x3fff) | 0x4000;
                    let left = pose[binding(part, raw, false).unwrap().0];
                    let right = pose[binding(part, raw, true).unwrap().0];
                    let local = Vec3::from_array(v.positions[i]);
                    let placed =
                        left.transform_vector3(local) + left.w_axis.truncate() * v.weights[i];
                    let expected = Vec3::new(placed.x, placed.y, -placed.z);
                    for axis in 0..3 {
                        let mut reflected = local;
                        reflected[axis] = -reflected[axis];
                        let actual = right.transform_vector3(reflected)
                            + right.w_axis.truncate() * v.weights[i];
                        errors[axis] += actual.distance(expected);
                    }
                    count += 1;
                }
            }
        }
        println!("owned Hippogryph kind2 count={count} candidate-axis mirror errors={errors:?}");
        assert!(count > 0, "owned file has no applicable kind2 evidence");
        assert!(
            errors[1] < 0.01 && errors[0] > 1. && errors[2] > 1.,
            "kind2 mirror axis is not established by source geometry"
        );
        let creature = crate::creature::Creature::load_owned_candidate(
            std::path::Path::new(&root),
            std::path::Path::new("ROM/5/80.DAT"),
        )
        .unwrap();
        for motion in [
            crate::creature::Motion::Idle,
            crate::creature::Motion::Move,
            crate::creature::Motion::Strike,
            crate::creature::Motion::Downed,
        ] {
            let period = creature.period(motion).unwrap();
            let first = creature.mesh(motion, 0.).unwrap();
            for fraction in [0., 0.25, 0.5, 0.75, 1.] {
                let posed = creature.mesh(motion, period * fraction).unwrap();
                assert_eq!(posed.indices, first.indices);
                assert!(posed.vertices.iter().all(|v| v
                    .position
                    .iter()
                    .chain(&v.normal)
                    .all(|n| n.is_finite())));
            }
        }
    }

    #[test]
    fn owned_rig_manifest_rejects_paths_outside_the_asset_root() {
        let files = CharacterRigFiles {
            skeleton: "../outside.DAT",
            motions: &["ROM/27/83.DAT"],
            parts: &["ROM/27/100.DAT"],
        };
        assert!(matches!(
            AnimatedCharacter::load_rig(std::path::Path::new("/owned/ffxi"), files),
            Err(CharacterError::Invalid("rig path escapes asset root"))
        ));
    }

    #[test]
    fn owned_alternate_head_preserves_its_uvs_and_supports_every_pose() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let default = AnimatedCharacter::load_hume(root).unwrap();
        let alternate = AnimatedCharacter::load_hume_with_head(root, HumeHead::Alternate).unwrap();
        let source =
            formats::skinned::collect(&std::fs::read(root.join("ROM/27/99.DAT")).unwrap()).unwrap();
        assert_eq!(&alternate.parts[..source.len()], source.as_slice());
        assert_eq!(default.parts.len(), alternate.parts.len());
        assert_ne!(default.parts[1].faces[0].uv, alternate.parts[1].faces[0].uv);
        assert_eq!(
            &default.parts[source.len()..],
            &alternate.parts[source.len()..]
        );
        let surface = alternate.surface().unwrap();
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            let period = alternate.period(state).unwrap();
            for frame in [0., period * 0.5, period] {
                for gesture in [
                    None,
                    Some((Gesture::Wave, 0.5)),
                    Some((Gesture::Bow, 0.5)),
                    Some((Gesture::Strike, 0.5)),
                ] {
                    let mesh = alternate.mesh_with_gesture(state, frame, gesture).unwrap();
                    assert_eq!(
                        mesh,
                        default.mesh_with_gesture(state, frame, gesture).unwrap()
                    );
                    assert_eq!(surface.vertices.len(), mesh.vertices.len());
                    alternate.hand_attachment(state, frame, gesture).unwrap();
                }
            }
        }
        let alternate_layer = alternate
            .images
            .iter()
            .position(|(id, _)| *id == *b"tim     hm_hed_6")
            .unwrap() as u32
            + 1;
        assert!(surface
            .vertices
            .iter()
            .any(|vertex| vertex.layer == alternate_layer));
        assert!(!alternate
            .images
            .iter()
            .any(|(id, _)| *id == *b"tim     hm_h61_2"));
        let face = &source[1].faces[0];
        let offset = source[0].faces.len() * 3 * if source[0].header_words[2] == 0 { 1 } else { 2 };
        let mut uv = face.uv.unwrap();
        uv.swap(0, 1);
        for (vertex, uv) in surface.vertices[offset..offset + 3].iter().zip(uv) {
            assert_eq!(vertex.uv, uv);
            assert_eq!(vertex.layer, alternate_layer);
        }
    }

    #[test]
    fn owned_body_states_hold_terminal_fall_and_render_seated_idle() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let c = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        let end = c.period(Locomotion::Downed).unwrap();
        let first = c.mesh(Locomotion::Downed, 0.).unwrap();
        let final_pose = c.mesh(Locomotion::Downed, end).unwrap();
        assert_eq!(c.mesh(Locomotion::Downed, end + 1000.).unwrap(), final_pose);
        assert_eq!(c.mesh(Locomotion::Downed, -100.).unwrap(), first);
        assert!(first.bounds().unwrap().max[1] > 1.5);
        assert!(final_pose.bounds().unwrap().max[1] < 0.4);
        let seated = c.mesh(Locomotion::Rest, 0.).unwrap();
        assert!(seated.bounds().unwrap().max[1] < 1.0);
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let mut actor =
            renderer::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let eye = Vec3::new(3., 2., 4.);
        let vp = renderer::perspective(0.65, 4. / 3., 0.05, 100.)
            * Mat4::look_at_rh(eye, Vec3::new(0., 0.7, 0.), Vec3::Y);
        for (label, state, frame) in [
            ("seated", Locomotion::Rest, 7.),
            ("falling", Locomotion::Downed, 14.),
            ("downed", Locomotion::Downed, end),
        ] {
            let mesh = c.mesh(state, frame).unwrap();
            actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            actor
                .attach_surface(&gpu.device, &gpu.queue, &mesh, &c.surface().unwrap())
                .unwrap();
            let capture = actor.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 480);
            assert!(capture.non_background_count() > 2000);
            if let Ok(dir) = std::env::var("FFXI_POSE_CAPTURE_DIR") {
                std::fs::create_dir_all(&dir).unwrap();
                capture
                    .write_png(&std::path::Path::new(&dir).join(format!("{label}.png")))
                    .unwrap();
            }
        }
    }
    #[test]
    fn local_crossfade_keeps_hierarchy_rigid_and_validates_weights() {
        use formats::skeleton::Bone;
        let bone = |parent| Bone {
            parent,
            flags: 0,
            rotation: Quat::IDENTITY.to_array(),
            translation: [0.; 3],
        };
        let skeleton = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: vec![bone(0), bone(0)],
        };
        let joint = |rotation, translation| JointTransform {
            scale: Vec3::ONE,
            rotation,
            translation,
        };
        let a = LocalPose {
            joints: vec![
                joint(Quat::IDENTITY, Vec3::ZERO),
                joint(Quat::IDENTITY, Vec3::X),
            ],
        };
        let b = LocalPose {
            joints: vec![
                joint(Quat::from_rotation_y(3.), Vec3::ZERO),
                joint(Quat::IDENTITY, Vec3::X),
            ],
        };
        assert_eq!(a.blend(&b, 0.).unwrap(), a);
        assert_eq!(a.blend(&b, 1.).unwrap(), b);
        let globals = global_pose(&skeleton, &a.blend(&b, 0.5).unwrap()).unwrap();
        let parent = globals[0].transform_point3(Vec3::ZERO);
        let child = globals[1].transform_point3(Vec3::ZERO);
        assert!((child.distance(parent) - 1.).abs() < 1e-5);
        let endpoint_mid = (global_pose(&skeleton, &a).unwrap()[1].transform_point3(Vec3::ZERO)
            + global_pose(&skeleton, &b).unwrap()[1].transform_point3(Vec3::ZERO))
            * 0.5;
        assert!(
            child.distance(endpoint_mid) > 0.8,
            "global matrix blend collapses the limb"
        );
        let mut antipodal = a.clone();
        antipodal.joints[0].rotation = -Quat::IDENTITY;
        assert!(global_pose(&skeleton, &a.blend(&antipodal, 0.5).unwrap())
            .unwrap()
            .iter()
            .all(|m| m.is_finite()));
        for amount in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            assert!(a.blend(&b, amount).is_err());
        }
        assert!(a.blend(&LocalPose { joints: vec![] }, 0.5).is_err());
    }
    #[test]
    fn owned_local_blend_mesh_and_wrist_share_the_same_pose() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let character = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        let idle = character.sample_locomotion(Locomotion::Idle, 3.).unwrap();
        let run = character.sample_locomotion(Locomotion::Run, 5.).unwrap();
        assert_eq!(
            character
                .mesh_from_local(&idle.blend(&run, 0.).unwrap(), None)
                .unwrap(),
            character.mesh(Locomotion::Idle, 3.).unwrap()
        );
        assert_eq!(
            character
                .mesh_from_local(&idle.blend(&run, 1.).unwrap(), None)
                .unwrap(),
            character.mesh(Locomotion::Run, 5.).unwrap()
        );
        for amount in [0., 0.1, 0.5, 0.9, 1.] {
            let blend = idle.blend(&run, amount).unwrap();
            let pose = character
                .pose_from_local(&blend, Some((Gesture::Strike, 0.5)))
                .unwrap();
            let mesh = character
                .mesh_from_local(&blend, Some((Gesture::Strike, 0.5)))
                .unwrap();
            assert_eq!(mesh.triangle_count(), 1725);
            assert!(mesh.vertices.iter().all(
                |v| Vec3::from(v.position).is_finite() && Vec3::from(v.normal).is_normalized()
            ));
            let hand = character
                .hand_from_local(&blend, Some((Gesture::Strike, 0.5)))
                .unwrap();
            assert!(
                hand.transform_point3(Vec3::ZERO)
                    .distance(presentation(pose[80].transform_point3(Vec3::ZERO)))
                    < 1e-5
            );
        }
    }
    #[test]
    fn motion_is_additive_interpolated_looped_and_preserves_bind_rotation() {
        use formats::{motion::BoneTracks, skeleton::Bone};
        let skeleton = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: vec![Bone {
                parent: 0,
                flags: 0,
                rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).to_array(),
                translation: [1., 0., 0.],
            }],
        };
        let constant = |v| Track {
            reference: 0,
            constant: v,
            samples: vec![],
        };
        let q = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).to_array();
        let mut clip = Motion {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            frame_count: 3,
            timing: 0.5,
            bones: vec![BoneTracks {
                bone_index: 0,
                rotation: q.map(constant),
                translation: [
                    Track {
                        reference: 1,
                        constant: 0.,
                        samples: vec![0., 2., 0.],
                    },
                    constant(0.),
                    constant(0.),
                ],
                scale: [constant(1.), constant(1.), constant(1.)],
            }]
            .into(),
        };
        let pose = sample_pose(&skeleton, &[&clip], 0.5).unwrap();
        assert!(
            pose[0].transform_point3(Vec3::X).distance(Vec3::X) < 1e-5,
            "motion replaced bind transform"
        );
        assert_eq!(
            sample_pose(&skeleton, &[&clip], 0.).unwrap(),
            sample_pose(&skeleton, &[&clip], 2.).unwrap()
        );
        assert_eq!(
            sample_pose(&skeleton, &[&clip], -0.5).unwrap(),
            sample_pose(&skeleton, &[&clip], 1.5).unwrap()
        );
        for track in &mut clip.bones[0].rotation {
            track.reference = 0x80000000;
            track.constant = f32::NAN;
        }
        let pose = sample_pose(&skeleton, &[&clip], 0.).unwrap();
        assert!(pose[0].transform_vector3(Vec3::X).distance(-Vec3::Z) < 1e-5);
        assert!(sample_pose(&skeleton, &[&clip], f32::NAN).is_err());
        clip.bones[0].bone_index = 1;
        assert!(sample_pose(&skeleton, &[&clip], 0.).is_err());
    }

    #[test]
    fn body_probe_authored_fingerprint_binds_every_frame_bit() {
        let bone = formats::skeleton::Bone {
            parent: 0,
            flags: 0,
            rotation: Quat::IDENTITY.to_array(),
            translation: [0.; 3],
        };
        let mut skeleton = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            bones: vec![bone],
            opaque_tail_len: 0,
        };
        let original = bone_frame_fingerprint(&skeleton);
        skeleton.bones[0].translation[0] = -0.;
        assert_ne!(
            bone_frame_fingerprint(&skeleton),
            original,
            "signed-zero bits must bind"
        );
        skeleton.bones[0].translation[0] = 0.;
        skeleton.bones[0].flags = 1;
        assert_ne!(bone_frame_fingerprint(&skeleton), original);
        assert!(authored_joints(&skeleton, None).is_err());
        skeleton.bones[0].rotation[0] = f32::NAN;
        assert!(authored_joints(&skeleton, None).is_err());
    }

    // Frozen predecessor oracle: explicit old indices and multiplication order,
    // independent of the new map lookup. Kept only to prove exact compatibility.
    fn legacy_authored_pose(
        c: &AnimatedCharacter,
        state: Locomotion,
        frame: f32,
        gesture: Option<(Gesture, f32)>,
    ) -> Vec<Mat4> {
        let mut pose =
            global_pose(&c.skeleton, &c.sample_locomotion(state, frame).unwrap()).unwrap();
        if let Some((gesture, phase)) = gesture {
            let ease = |t: f32| {
                let t = t.clamp(0., 1.);
                t * t * (3. - 2. * t)
            };
            let envelope = ease(phase / 0.18) * ease((1. - phase) / 0.18);
            match gesture {
                Gesture::Bow => transform_subtree(
                    &c.skeleton,
                    &mut pose,
                    48,
                    Quat::from_rotation_z(0.85 * envelope),
                ),
                Gesture::Strike => {
                    transform_subtree(
                        &c.skeleton,
                        &mut pose,
                        77,
                        Quat::from_rotation_z(-1.3 * envelope),
                    );
                    transform_subtree(
                        &c.skeleton,
                        &mut pose,
                        79,
                        Quat::from_rotation_z(-0.25 * envelope),
                    );
                }
                Gesture::Emote(_) => (),
                Gesture::Wave => {
                    transform_subtree(
                        &c.skeleton,
                        &mut pose,
                        77,
                        Quat::from_rotation_x(
                            envelope * (2.5 + 0.22 * (phase * std::f32::consts::TAU * 3.).sin()),
                        ),
                    );
                    transform_subtree(
                        &c.skeleton,
                        &mut pose,
                        79,
                        Quat::from_rotation_x(-0.35 * envelope),
                    );
                }
            }
        }
        pose
    }

    #[test]
    fn body_probe_owned_legacy_authored_map_is_bit_exact() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let c = AnimatedCharacter::load_hume_appearances(std::path::Path::new(&root)).unwrap();
        assert_eq!(bone_frame_fingerprint(&c.skeleton), 0xf3d99f4f01567804);
        assert_eq!(c.identity().unwrap(), 0x48aec8257a94ba47);
        assert_eq!(
            c.calibration_identity().unwrap(),
            appearance::calibration_identity(appearance::Appearance::Default)
        );
        assert_eq!(c.calibration_identity().unwrap(), 0xf9a424058fcbccd3);
        let bind = bind_pose(&c.skeleton).unwrap();
        let orientation = glam::Mat3::from_mat4(bind[80]);
        let p = actor_frame();
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            let period = c.period(state).unwrap();
            for frame in [0., period * 0.5, period] {
                for gesture in [
                    None,
                    Some((Gesture::Wave, 0.5)),
                    Some((Gesture::Bow, 0.5)),
                    Some((Gesture::Strike, 0.5)),
                ] {
                    let old = legacy_authored_pose(&c, state, frame, gesture);
                    assert_eq!(c.pose_with_gesture(state, frame, gesture).unwrap(), old);
                    let mut old_mesh = pose_mesh(&c.parts, &old).unwrap();
                    for vertex in &mut old_mesh.vertices {
                        vertex.color = [1.; 3];
                    }
                    assert_eq!(
                        c.mesh_with_gesture(state, frame, gesture).unwrap(),
                        old_mesh
                    );
                    let hand = p * old[80] * Mat4::from_mat3(orientation.inverse()) * p.inverse();
                    assert_eq!(c.hand_attachment(state, frame, gesture).unwrap(), hand);
                }
            }
        }
    }

    #[test]
    fn body_probe_owned_candidate_gestures_feet_normals_and_same_pose_attachment() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let c = crate::body_probe::load_candidate(std::path::Path::new(&root)).unwrap();
        assert_eq!(bone_frame_fingerprint(&c.skeleton), 0x757507b7062b8a8b);
        assert_eq!(c.identity().unwrap(), 9_038_900_392_146_816_907);
        assert_eq!(
            c.calibration_identity().unwrap(),
            appearance::calibration_identity(appearance::Appearance::HumeFemale)
        );
        assert_eq!(c.calibration_identity().unwrap(), 0x9f735a55a4aa90d3);
        let joints = authored_joints(&c.skeleton, None).unwrap();
        assert_eq!(
            (joints.wrist, joints.shoulder, joints.elbow, joints.torso),
            (47, 44, 46, 26)
        );
        let surface = c.surface().unwrap();
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            let frame = c.period(state).unwrap() * 0.3;
            let local = c.sample_locomotion(state, frame).unwrap();
            let base = c.mesh_from_local(&local, None).unwrap();
            let base_pose = global_pose(&c.skeleton, &local).unwrap();
            let feet = pose_mesh(&c.parts[5..], &base_pose).unwrap();
            for gesture in [Gesture::Wave, Gesture::Bow, Gesture::Strike] {
                for phase in [0., 0.18, 0.5, 0.82, 1.] {
                    let g = Some((gesture, phase));
                    let pose = c.pose_from_local(&local, g).unwrap();
                    let mesh = c.mesh_from_local(&local, g).unwrap();
                    assert_eq!(mesh.indices, base.indices);
                    assert_eq!(mesh.vertices.len(), surface.vertices.len());
                    assert_eq!(
                        pose_mesh(&c.parts[5..], &pose).unwrap(),
                        feet,
                        "upper-body gesture moved feet"
                    );
                    assert!(mesh
                        .vertices
                        .iter()
                        .all(|v| Vec3::from(v.position).is_finite()
                            && Vec3::from(v.normal).is_normalized()));
                    if phase == 0. || phase == 1. {
                        assert_eq!(mesh, base);
                    }
                    let hand = c.hand_from_local(&local, g).unwrap();
                    assert!(hand.is_finite() && hand.determinant().abs() > 0.1);
                    assert!(
                        hand.transform_point3(Vec3::ZERO)
                            .distance(presentation(pose[47].transform_point3(Vec3::ZERO)))
                            < 1e-5
                    );
                }
            }
        }
        let idle = c.sample_locomotion(Locomotion::Idle, 3.).unwrap();
        let run = c.sample_locomotion(Locomotion::Run, 5.).unwrap();
        for amount in [0., 0.5, 1.] {
            let local = idle.blend(&run, amount).unwrap();
            let pose = c
                .pose_from_local(&local, Some((Gesture::Strike, 0.5)))
                .unwrap();
            let hand = c
                .hand_from_local(&local, Some((Gesture::Strike, 0.5)))
                .unwrap();
            assert!(
                hand.transform_point3(Vec3::ZERO)
                    .distance(presentation(pose[47].transform_point3(Vec3::ZERO)))
                    < 1e-5
            );
        }
        assert!(c
            .hand_from_local(&idle, Some((Gesture::Wave, f32::NAN)))
            .is_err());
        assert!(c
            .mesh_from_local(&idle, Some((Gesture::Wave, 1.01)))
            .is_err());
    }

    #[test]
    fn body_probe_owned_candidate_rejects_similar_mutated_joint_frames() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut c = crate::body_probe::load_candidate(std::path::Path::new(&root)).unwrap();
        let local = c.sample_locomotion(Locomotion::Idle, 0.).unwrap();
        let original = c.skeleton.clone();
        for change in 0..6 {
            c.skeleton = original.clone();
            match change {
                0 => c.skeleton.bones[90].translation[0] += 0.00001,
                1 => c.skeleton.bones[90].flags ^= 1,
                2 => c.skeleton.bones[47].parent = 45,
                3 => c.skeleton.bones[90].rotation[0] = f32::NAN,
                4 => {
                    c.skeleton.bones[90].rotation[0] =
                        f32::from_bits(c.skeleton.bones[90].rotation[0].to_bits() ^ 1)
                }
                _ => {
                    c.skeleton.bones.pop();
                }
            }
            assert!(c.hand_from_local(&local, None).is_err());
            assert!(c.calibration_identity().is_err());
            assert!(c
                .mesh_from_local(&local, Some((Gesture::Wave, 0.5)))
                .is_err());
        }
        c.skeleton = original;
        assert!(c.hand_from_local(&local, None).is_ok());
    }

    fn elvaan_owned_semantic_case(candidate: crate::rig_probe::Candidate) {
        use crate::rig_probe::Candidate;
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut c = crate::rig_probe::load_owned(std::path::Path::new(&root), candidate).unwrap();
        let (assembly, calibration, wrist, torso, shoulder, elbow) = match candidate {
            Candidate::Em99 => (0xd464b5d68fe4aa0a, 0xf80e7f9392567fa6, 61, 26, 58, 60),
            Candidate::Ef99 => (0x08d871b1760c4f94, 0x57155997c591ccb1, 88, 53, 85, 87),
            Candidate::MithraRaw108
            | Candidate::GalkaRaw107
            | Candidate::TaruRaw93
            | Candidate::TaruAlternateHeadRaw93 => {
                panic!("Raw candidates have no Elvaan semantic fixture")
            }
        };
        assert_eq!(c.identity().unwrap(), assembly);
        assert_eq!(c.calibration_identity().unwrap(), calibration);
        let joints = authored_joints(&c.skeleton, None).unwrap();
        assert_eq!(
            (joints.wrist, joints.torso, joints.shoulder, joints.elbow),
            (wrist, torso, shoulder, elbow)
        );
        let surface = c.surface().unwrap();
        let bind = bind_pose(&c.skeleton).unwrap();
        let inverse_bind = Mat4::from_mat3(glam::Mat3::from_mat4(bind[wrist]).inverse());
        let p = actor_frame();
        let foot = c.parts.len() - 1;
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            let period = c.period(state).unwrap();
            for fraction in [0., 0.18, 0.37, 0.82, 1.] {
                let frame = period * fraction;
                let local = c.sample_locomotion(state, frame).unwrap();
                let baseline = c.mesh_from_local(&local, None).unwrap();
                let baseline_pose = global_pose(&c.skeleton, &local).unwrap();
                let feet = pose_mesh(&c.parts[foot..], &baseline_pose).unwrap();
                let baseline_hand = c.hand_from_local(&local, None).unwrap();
                for gesture in [Gesture::Wave, Gesture::Bow, Gesture::Strike] {
                    for phase in [0., 0.18, 0.5, 0.82, 1.] {
                        let gesture = Some((gesture, phase));
                        let pose = c.pose_from_local(&local, gesture).unwrap();
                        let mesh = c.mesh_from_local(&local, gesture).unwrap();
                        assert_eq!(mesh, c.mesh_with_gesture(state, frame, gesture).unwrap());
                        assert_eq!(mesh.indices, baseline.indices);
                        assert_eq!(mesh.vertices.len(), surface.vertices.len());
                        assert!(mesh
                            .vertices
                            .iter()
                            .all(|v| Vec3::from(v.position).is_finite()
                                && Vec3::from(v.normal).is_normalized()));
                        assert_eq!(
                            pose_mesh(&c.parts[foot..], &pose).unwrap(),
                            feet,
                            "upper-body gesture moved feet"
                        );
                        let hand = c.hand_from_local(&local, gesture).unwrap();
                        let expected = p * pose[wrist] * inverse_bind * p.inverse();
                        assert_eq!(
                            hand, expected,
                            "hand differs from exact skinning-pose frame"
                        );
                        assert!(hand.is_finite() && hand.determinant() > 0.1);
                        assert!(
                            hand.transform_point3(Vec3::ZERO)
                                .distance(presentation(pose[wrist].transform_point3(Vec3::ZERO)))
                                < 1e-5
                        );
                        if phase == 0. || phase == 1. {
                            assert_eq!(mesh, baseline);
                            assert_eq!(hand, baseline_hand);
                        } else {
                            assert_ne!(mesh.vertices, baseline.vertices);
                        }
                    }
                }
            }
        }
        let idle = c
            .sample_locomotion(Locomotion::Idle, c.period(Locomotion::Idle).unwrap() * 0.18)
            .unwrap();
        let run = c
            .sample_locomotion(Locomotion::Run, c.period(Locomotion::Run).unwrap() * 0.37)
            .unwrap();
        for amount in [0., 0.18, 0.5, 0.82, 1.] {
            let local = idle.blend(&run, amount).unwrap();
            for gesture in [Gesture::Wave, Gesture::Bow, Gesture::Strike] {
                let gesture = Some((gesture, 0.37));
                let pose = c.pose_from_local(&local, gesture).unwrap();
                let mesh = c.mesh_from_local(&local, gesture).unwrap();
                assert!(mesh
                    .vertices
                    .iter()
                    .all(|v| Vec3::from(v.position).is_finite()
                        && Vec3::from(v.normal).is_normalized()));
                assert_eq!(
                    c.hand_from_local(&local, gesture).unwrap(),
                    p * pose[wrist] * inverse_bind * p.inverse()
                );
            }
        }
        let terminal = c
            .mesh(Locomotion::Downed, c.period(Locomotion::Downed).unwrap())
            .unwrap();
        assert_eq!(terminal, c.mesh(Locomotion::Downed, 1000.).unwrap());
        for phase in [f32::NAN, f32::INFINITY, -0.01, 1.01] {
            assert!(c
                .hand_from_local(&idle, Some((Gesture::Wave, phase)))
                .is_err());
            assert!(c
                .mesh_from_local(&idle, Some((Gesture::Wave, phase)))
                .is_err());
        }
        let original = c.skeleton.clone();
        for change in 0..6 {
            c.skeleton = original.clone();
            match change {
                0 => c.skeleton.bones[90].translation[0] += 0.00001,
                1 => c.skeleton.bones[90].flags ^= 1,
                2 => c.skeleton.bones[wrist].parent = 0,
                3 => c.skeleton.bones[90].rotation[0] = f32::NAN,
                4 => {
                    c.skeleton.bones[90].rotation[0] =
                        f32::from_bits(c.skeleton.bones[90].rotation[0].to_bits() ^ 1)
                }
                _ => {
                    c.skeleton.bones.pop();
                }
            }
            assert!(c.calibration_identity().is_err());
            assert!(c.hand_from_local(&idle, None).is_err());
            assert!(c
                .mesh_from_local(&idle, Some((Gesture::Strike, 0.5)))
                .is_err());
        }
        c.skeleton = original;
        assert_eq!(c.calibration_identity().unwrap(), calibration);
        assert_eq!(c.identity().unwrap(), assembly);
    }
    #[test]
    fn elvaan_owned_em_semantic_pose_hand_feet_endpoints_and_mutations() {
        elvaan_owned_semantic_case(crate::rig_probe::Candidate::Em99);
    }
    #[test]
    fn elvaan_owned_ef_semantic_pose_hand_feet_endpoints_and_mutations() {
        elvaan_owned_semantic_case(crate::rig_probe::Candidate::Ef99);
    }

    #[test]
    fn owned_wrist_attachment_follows_the_exact_gesture_pose() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let c = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        let idle = c.hand_attachment(Locomotion::Idle, 0., None).unwrap();
        for state in [Locomotion::Idle, Locomotion::Walk, Locomotion::Run] {
            for phase in [0., 0.25, 0.5, 0.75, 1.] {
                let gesture = Some((Gesture::Strike, phase));
                let frame = c.period(state).unwrap() * 0.3;
                let hand = c.hand_attachment(state, frame, gesture).unwrap();
                let pose = c.pose_with_gesture(state, frame, gesture).unwrap();
                let expected = presentation(pose[80].transform_point3(Vec3::ZERO));
                assert!(hand.transform_point3(Vec3::ZERO).distance(expected) < 1e-5);
                assert!(hand.is_finite() && hand.determinant().abs() > 0.1);
            }
        }
        let strike = c
            .hand_attachment(Locomotion::Idle, 0., Some((Gesture::Strike, 0.5)))
            .unwrap();
        assert!(
            strike
                .transform_point3(Vec3::new(0., 0., 0.82))
                .distance(idle.transform_point3(Vec3::new(0., 0., 0.82)))
                > 0.25
        );
        assert!(c
            .hand_attachment(Locomotion::Idle, 0., Some((Gesture::Strike, f32::NAN)))
            .is_err());
    }
    #[test]
    fn owned_gestures_preserve_feet_topology_surfaces_and_endpoints() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let c = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        let base = c.mesh(Locomotion::Idle, 0.).unwrap();
        for gesture in [Gesture::Wave, Gesture::Bow, Gesture::Strike] {
            for phase in [0., 1.] {
                assert_eq!(
                    c.mesh_with_gesture(Locomotion::Idle, 0., Some((gesture, phase)))
                        .unwrap(),
                    base
                );
            }
            for phase in [0.15, 0.3, 0.5, 0.8] {
                let mesh = c
                    .mesh_with_gesture(Locomotion::Idle, 0., Some((gesture, phase)))
                    .unwrap();
                assert_eq!(mesh.indices, base.indices);
                assert_eq!(mesh.vertices.len(), base.vertices.len());
                assert_ne!(mesh.vertices, base.vertices);
                for (a, b) in base.vertices.iter().zip(&mesh.vertices) {
                    assert!(Vec3::from(b.position).is_finite());
                    if a.position[1] < 0.3 {
                        assert_eq!(a, b, "gesture moved a foot");
                    }
                }
                assert_eq!(mesh.vertices.len(), c.surface().unwrap().vertices.len());
            }
        }
        assert!(c
            .mesh_with_gesture(Locomotion::Idle, 0., Some((Gesture::Wave, f32::NAN)))
            .is_err());
        assert!(c
            .mesh_with_gesture(Locomotion::Idle, 0., Some((Gesture::Wave, 1.01)))
            .is_err());
    }
    #[test]
    fn owned_locomotion_cycles_close_without_topology_changes() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let c = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        for state in [Locomotion::Idle, Locomotion::Walk, Locomotion::Run] {
            let period = c.period(state).unwrap();
            let first = c.mesh(state, 0.).unwrap();
            assert_eq!(first, c.mesh(state, period).unwrap());
            for f in [0.25, 0.5, 0.75] {
                let posed = c.mesh(state, f * period).unwrap();
                assert_eq!(posed.indices, first.indices);
                assert_eq!(posed.vertices.len(), first.vertices.len());
                assert_ne!(posed.vertices, first.vertices);
            }
        }
    }

    #[test]
    fn owned_surface_matches_posed_corner_order_and_requires_every_texture() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut c = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        let mesh = c.mesh(Locomotion::Idle, 0.).unwrap();
        let surface = c.surface().unwrap();
        assert_eq!(surface.vertices.len(), mesh.vertices.len());
        assert_eq!(surface.images.len(), 6);
        let face = &c.parts[0].faces[0];
        let uv = face.uv.unwrap();
        assert_eq!(surface.vertices[0].uv, uv[1]);
        assert_eq!(surface.vertices[1].uv, uv[0]);
        assert_eq!(surface.vertices[2].uv, uv[2]);
        for tri in surface.vertices.as_chunks::<3>().0 {
            assert_eq!(tri[0].layer, tri[1].layer);
            assert_eq!(tri[1].layer, tri[2].layer);
        }
        let texture = face.texture.unwrap();
        c.images.retain(|(name, _)| *name != texture);
        assert!(
            c.surface().is_err(),
            "missing referenced texture was silently replaced"
        );
    }
    #[test]
    fn skinning_uses_weighted_positions_paired_bones_and_reversed_faces() {
        let part = CharacterMesh {
            tag: *b"test",
            record_offset: 0,
            header_words: [1, 128, 1],
            bone_palette: vec![0, 1],
            trailing_bytes: 0,
            vertices: (0..3)
                .map(|i| SkinVertex {
                    bindings: [0xc080, 0xc080],
                    positions: [[i as f32, 1., 2.], [0., 1., 1.]],
                    normals: [[0., 1., 0.], [0., 1., 0.]],
                    weights: [0.25, 0.75],
                    influence_count: 2,
                })
                .collect(),
            faces: vec![Face {
                indices: [0, 1, 2],
                uv: None,
                texture: None,
                material: None,
                color: None,
            }],
        };
        let pose = [
            Mat4::from_translation(Vec3::new(0., 0., 10.)),
            Mat4::from_translation(Vec3::new(0., 0., -10.)),
        ];
        let mesh = pose_mesh(std::slice::from_ref(&part), &pose).unwrap();
        assert_eq!(mesh.triangle_count(), 2);
        assert_eq!(mesh.vertices[0].position, [-13., -2., 1.]);
        assert_eq!(mesh.vertices[3].position, [13., -2., 0.]);
        assert_eq!(mesh.vertices[4].position, [13., -2., 1.]);
        let mut palette_part = part.clone();
        palette_part.bone_palette = vec![7, 8];
        assert_eq!(binding(&palette_part, 0x4000, false).unwrap(), (7, None));
        assert_eq!(binding(&palette_part, 0xc080, true).unwrap(), (8, Some(2)));
        palette_part.header_words[1] = 0;
        assert_eq!(binding(&palette_part, 0x4c99, false).unwrap(), (25, None));
        assert_eq!(binding(&palette_part, 0xc080, true).unwrap(), (1, Some(2)));
        // Kind 0 is the identity reflection, not an invalid binding.
        assert_eq!(binding(&palette_part, 0x0080, true).unwrap(), (1, None));
        assert_eq!(binding(&palette_part, 0x4080, true).unwrap(), (1, Some(0)));
        assert_eq!(binding(&palette_part, 0x8080, true).unwrap(), (1, Some(1)));
        assert!(pose_mesh(&[part], &[]).is_err());
    }

    #[test]
    fn mirrored_copy_reflects_each_influence_by_its_own_kind_and_keeps_weights() {
        // Influence 0: kind 0 (no reflection) to bone 1; influence 1: kind 1
        // (X) to bone 1. Normal copy binds both to bone 0.
        let part = CharacterMesh {
            tag: *b"test",
            record_offset: 0,
            header_words: [1, 0, 1],
            bone_palette: vec![],
            trailing_bytes: 0,
            vertices: (0..3)
                .map(|i| SkinVertex {
                    bindings: [0x0080, 0x4080],
                    positions: [[0.5, i as f32, 0.25], [1.5, 0., 0.75]],
                    normals: [[1., 0., 0.], [1., 0., 0.]],
                    weights: [0.25, 0.75],
                    influence_count: 2,
                })
                .collect(),
            faces: vec![Face {
                indices: [0, 1, 2],
                uv: None,
                texture: None,
                material: None,
                color: None,
            }],
        };
        let pose = [
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(4., 0., 0.)),
        ];
        let mesh = pose_mesh(std::slice::from_ref(&part), &pose).unwrap();
        // presentation(x, y, z) = (-z, -y, x). Normal copy: p0 + p1 (weights pre-applied).
        assert_eq!(mesh.vertices[1].position, [-1., -0., 2.]);
        // Mirrored copy, vertex 0: (0.5,0,0.25) + 0.25*(4,0,0) + (-1.5,0,0.75) + 0.75*(4,0,0).
        let mirrored = &mesh.vertices[3..6];
        assert!(mirrored.iter().any(|v| v.position == [-1., -0., 3.]));
        // Normals: (1,0,0) + (-1,0,0) cancel; output is normalised or zero.
        assert!(mirrored.iter().all(|v| v.normal == [0., 0., 0.]));
    }

    #[test]
    fn owned_hume_assembly_is_complete_upright_and_bounded() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mesh = load_hume_bind_pose(std::path::Path::new(&root)).unwrap();
        assert_eq!(mesh.triangle_count(), 1725);
        let b = mesh.bounds().unwrap();
        assert!(b.min[0] < -0.35 && b.max[0] > 0.35);
        assert!(b.min[1] > -0.01 && b.max[1] > 1.7 && b.max[1] < 1.9);
        assert!(mesh
            .vertices
            .iter()
            .all(|v| Vec3::from_array(v.normal).is_finite()));
        let mut outward = 0;
        let mut inward = 0;
        for corners in mesh.indices.as_chunks::<3>().0 {
            let tri = corners.map(|i| mesh.vertices[i as usize]);
            let a = Vec3::from_array(tri[0].position);
            let b = Vec3::from_array(tri[1].position);
            let c = Vec3::from_array(tri[2].position);
            let n = Vec3::from_array(tri[0].normal)
                + Vec3::from_array(tri[1].normal)
                + Vec3::from_array(tri[2].normal);
            let dot = (b - a).cross(c - a).dot(n);
            if dot > 1e-8 {
                outward += 1;
            } else if dot < -1e-8 {
                inward += 1;
            }
        }
        eprintln!("character face-normal signs: {outward} outward, {inward} inward");
        assert!(
            outward > inward * 50,
            "character winding should agree with stored normals"
        );
    }
}

#[cfg(test)]
mod attachment_frame_tests {
    use super::*;
    #[test]
    fn original_source_clock_preserves_independent_rates_and_lengths() {
        let skeleton = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: (0..3)
                .map(|_| formats::skeleton::Bone {
                    parent: 0,
                    flags: 0,
                    rotation: [0., 0., 0., 1.],
                    translation: [0.; 3],
                })
                .collect(),
        };
        let constant = |constant| Track {
            reference: 0,
            constant,
            samples: Vec::new(),
        };
        let clip = |index, timing, values: Vec<f32>| Motion {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            frame_count: values.len() as u16,
            timing,
            bones: vec![formats::motion::BoneTracks {
                bone_index: index,
                rotation: [0., 0., 0., 1.].map(constant),
                scale: [1.; 3].map(constant),
                translation: [
                    Track {
                        reference: 1,
                        constant: 0.,
                        samples: values,
                    },
                    constant(0.),
                    constant(0.),
                ],
            }]
            .into(),
        };
        let a = clip(1, 1., vec![0., 10., 20.]);
        let b = clip(2, 0.5, vec![0., 10., 20., 30.]);
        // 60 Hz ticks: each clip advances timing × 0.5 frames per tick
        // (SPEC-motion-blend §0.1).
        let at_two = sample_original_timed_locals(&skeleton, &[&a, &b], 4.).unwrap();
        assert_eq!(at_two.joints[1].translation.x, 20.);
        assert_eq!(at_two.joints[2].translation.x, 10.);
        let later = sample_original_timed_locals(&skeleton, &[&a, &b], 6.).unwrap();
        assert_eq!(later.joints[1].translation.x, 20.);
        assert_eq!(later.joints[2].translation.x, 15.);
        for time in [-1., f32::NAN, f32::INFINITY] {
            assert!(sample_original_timed_locals(&skeleton, &[&a, &b], time).is_err());
        }
        for rate in [0., -1., f32::NAN, f32::INFINITY] {
            let mut bad = b.clone();
            bad.timing = rate;
            assert!(sample_original_timed_locals(&skeleton, &[&bad], 0.).is_err());
        }
    }
    #[test]
    fn original_motion_precedes_bind_rotation_and_legacy_stays_frozen() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let skeleton = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: vec![formats::skeleton::Bone {
                parent: 0,
                flags: 0,
                rotation: Quat::from_rotation_z(quarter).to_array(),
                translation: [0.; 3],
            }],
        };
        let constant = |value| Track {
            reference: 0,
            constant: value,
            samples: vec![],
        };
        let clip = Motion {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            frame_count: 1,
            timing: 1.,
            bones: vec![formats::motion::BoneTracks {
                bone_index: 0,
                rotation: Quat::from_rotation_x(quarter).to_array().map(constant),
                translation: [0.; 3].map(constant),
                scale: [1.; 3].map(constant),
            }]
            .into(),
        };
        let original = sample_original_pose_clamped(&skeleton, &[&clip], 0.).unwrap();
        let legacy = sample_pose_clamped(&skeleton, &[&clip], 0.).unwrap();
        assert!(original[0]
            .transform_vector3(Vec3::X)
            .abs_diff_eq(Vec3::Z, 1e-6));
        assert!(legacy[0]
            .transform_vector3(Vec3::X)
            .abs_diff_eq(Vec3::Y, 1e-6));
        assert!(sample_original_locals(&skeleton, &[&clip], f32::NAN).is_err());
    }

    #[test]
    fn original_nonuniform_scale_follows_rigid_axes_without_legacy_shear() {
        let skeleton = original_test_skeleton(&[0, 0, 1]);
        let mut local = sample_original_locals(&skeleton, &[], 0.).unwrap();
        local.joints[0].scale = Vec3::new(2., 3., 4.);
        local.joints[1].translation = Vec3::new(1., 2., 3.);
        local.joints[1].rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        local.joints[2].translation = Vec3::new(2., 0., 0.);
        local.joints[2].rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        local.joints[2].scale = Vec3::new(5., 1., 0.5);
        let pose = original_global_pose(&skeleton, &local, &[]).unwrap();
        assert!(pose[1]
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(Vec3::new(2., 6., 12.), 1e-5));
        assert!(pose[1]
            .transform_vector3(Vec3::X)
            .abs_diff_eq(Vec3::new(0., 2., 0.), 1e-5));
        assert!(pose[2]
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(Vec3::new(2., 10., 12.), 1e-5));
        for (axis, expected) in [
            (Vec3::X, Vec3::new(0., 0., -10.)),
            (Vec3::Y, Vec3::new(-3., 0., 0.)),
            (Vec3::Z, Vec3::new(0., 2., 0.)),
        ] {
            assert!(pose[2].transform_vector3(axis).abs_diff_eq(expected, 1e-5));
        }
        let legacy = global_pose(&skeleton, &local).unwrap();
        assert!(legacy[1]
            .transform_vector3(Vec3::X)
            .abs_diff_eq(Vec3::new(0., 3., 0.), 1e-5));
    }

    fn original_test_skeleton(parents: &[u16]) -> Skeleton {
        Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: parents
                .iter()
                .map(|&parent| formats::skeleton::Bone {
                    parent: parent as u8,
                    flags: 0,
                    rotation: [0., 0., 0., 1.],
                    translation: [0.; 3],
                })
                .collect(),
        }
    }

    #[test]
    fn original_grip_copies_local_scale_and_rigid_frame_separately() {
        let skeleton = original_test_skeleton(&[0, 0, 0, 2, 3]);
        let mut local = sample_original_locals(&skeleton, &[], 0.).unwrap();
        local.joints[1].translation = Vec3::new(10., 0., 0.);
        local.joints[1].rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        local.joints[1].scale = Vec3::new(2., 3., 4.);
        local.joints[2].scale = Vec3::new(5., 7., 11.);
        local.joints[3].scale = Vec3::ZERO;
        local.joints[4].translation = Vec3::ONE;
        let before = original_global_pose(&skeleton, &local, &[]).unwrap();
        let drawn = original_global_pose(&skeleton, &local, &[(3, 1)]).unwrap();
        assert_eq!(&before[..3], &drawn[..3]);
        assert_eq!(before[3].determinant(), 0.);
        assert!(drawn[3]
            .transform_vector3(Vec3::X)
            .abs_diff_eq(Vec3::new(0., 10., 0.), 1e-5));
        assert!(drawn[4]
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(Vec3::new(-11., 10., 44.), 1e-5));
        assert_eq!(
            before,
            original_global_pose(&skeleton, &local, &[]).unwrap()
        );
        // Hand may appear after the grip in the skeleton, provided it is not
        // dependent on that grip. Its rigid frame is prepared in the first pass.
        assert!(original_global_pose(&skeleton, &local, &[(2, 1)]).is_ok());
        let later_hand = original_test_skeleton(&[0, 0, 1, 0]);
        let later_local = sample_original_locals(&later_hand, &[], 0.).unwrap();
        assert!(original_global_pose(&later_hand, &later_local, &[(1, 3)]).is_ok());
    }

    #[test]
    fn original_hierarchy_rejects_bad_grips_cycles_and_numeric_overflow() {
        let skeleton = original_test_skeleton(&[0, 0, 1, 0]);
        let local = sample_original_locals(&skeleton, &[], 0.).unwrap();
        for grips in [
            vec![(0, 1)],
            vec![(4, 1)],
            vec![(1, 4)],
            vec![(1, 1)],
            vec![(1, 2)],
            vec![(1, 3), (1, 0)],
            vec![(1, 3), (3, 2)],
        ] {
            assert!(original_global_pose(&skeleton, &local, &grips).is_err());
        }
        let invalid = original_test_skeleton(&[0, 2, 0, 0]);
        assert!(original_global_pose(&invalid, &local, &[]).is_err());
        let mut invalid = local.clone();
        invalid.joints[1].rotation = Quat::from_xyzw(0., 0., 0., 0.);
        assert!(original_global_pose(&skeleton, &invalid, &[]).is_err());
        let mut invalid = local.clone();
        invalid.joints[0].scale = Vec3::splat(f32::MAX);
        invalid.joints[1].scale = Vec3::splat(2.);
        assert!(original_global_pose(&skeleton, &invalid, &[]).is_err());
        let mut invalid = local;
        invalid.joints[1].translation.x = f32::NAN;
        assert!(original_global_pose(&skeleton, &invalid, &[]).is_err());
    }

    #[test]
    fn zero_scale_grip_can_draw_without_losing_child_motion_or_changing_body() {
        let skeleton = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: [0, 0, 0, 2]
                .into_iter()
                .map(|parent| formats::skeleton::Bone {
                    parent,
                    flags: 0,
                    rotation: [0., 0., 0., 1.],
                    translation: [0.; 3],
                })
                .collect(),
        };
        let mut locals = sample_locals(&skeleton, &[], 0., false).unwrap();
        locals.joints[1].translation = Vec3::new(4., 5., 6.);
        locals.joints[1].rotation = Quat::from_rotation_z(0.7);
        locals.joints[2].scale = Vec3::ZERO;
        locals.joints[3].translation = Vec3::new(2., 0., 0.);
        let stowed = global_pose(&skeleton, &locals).unwrap();
        assert_eq!(stowed[2].determinant(), 0.);
        let drawn = global_pose_with_frames(&skeleton, &locals, &[(2, stowed[1])]).unwrap();
        assert_eq!(&drawn[..2], &stowed[..2]);
        assert_eq!(drawn[2], stowed[1]);
        assert!(drawn[3].abs_diff_eq(
            stowed[1] * Mat4::from_translation(Vec3::new(2., 0., 0.)),
            1e-6
        ));
        assert_eq!(stowed, global_pose(&skeleton, &locals).unwrap());
        for overrides in [
            vec![(0, Mat4::IDENTITY)],
            vec![(4, Mat4::IDENTITY)],
            vec![(2, Mat4::ZERO)],
            vec![(2, Mat4::IDENTITY), (2, Mat4::IDENTITY)],
            vec![(2, Mat4::from_translation(Vec3::splat(f32::NAN)))],
        ] {
            assert!(global_pose_with_frames(&skeleton, &locals, &overrides).is_err());
        }
    }
}

#[cfg(test)]
mod face_tests {
    use super::*;
    use formats::{motion::BoneTracks, skeleton::Bone};

    fn constant(v: f32) -> Track {
        Track {
            reference: 0,
            constant: v,
            samples: vec![],
        }
    }

    /// Three bones (root, head, eyelid) and an `eye3` that tracks only the
    /// eyelid: it rotates it about X by 0 → 90° → 0 over 3 frames.
    fn face_body(original: bool) -> AnimatedCharacter {
        let bone = |parent| Bone {
            parent,
            flags: 0,
            rotation: Quat::IDENTITY.to_array(),
            translation: [0., 1., 0.],
        };
        let half = std::f32::consts::FRAC_PI_4;
        let lid = BoneTracks {
            bone_index: 2,
            rotation: [
                Track {
                    reference: 1,
                    constant: 0.,
                    samples: vec![0., half.sin(), 0.],
                },
                constant(0.),
                constant(0.),
                Track {
                    reference: 4,
                    constant: 1.,
                    samples: vec![1., half.cos(), 1.],
                },
            ],
            translation: [constant(0.), constant(0.), constant(0.)],
            scale: [constant(1.), constant(1.), constant(1.)],
        };
        AnimatedCharacter {
            binding: Default::default(),
            skeleton: Skeleton {
                tag: *b"test",
                record_offset: 0,
                header_word: 0,
                opaque_tail_len: 0,
                bones: vec![bone(0), bone(0), bone(1)],
            },
            parts: vec![],
            clips: vec![Motion {
                tag: *b"eye3",
                record_offset: 0,
                header_word: 0,
                frame_count: 3,
                timing: 1.,
                bones: vec![lid].into(),
            }],
            images: vec![],
            alternate_surface: None,
            original: original.then(|| {
                Box::new(OriginalClips {
                    scale: 1.,
                    weapon_bone: 1,
                    strike_animation: 0,
                    gestures: [vec![], vec![], vec![]],
                    armory: None,
                })
            }),
        }
    }

    /// re689: a cached body keeps no face clips; the baked sidecar's clips
    /// of its race draw its face with no install at all.
    #[test]
    fn baked_face_clips_draw_on_a_cached_body_without_the_install() {
        use crate::original_face::{synthetic_movement, FaceBank};
        use formats::pc_tables::LookRace;
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let movement = synthetic_movement(
            &[(0, [0., 1., 0.]), (0, [0., 1., 0.]), (1, [0., 1., 0.])],
            2,
            [half, 0., 0., half],
        );
        let records = FaceBank::extract(&movement).unwrap();
        let races: Vec<_> = LookRace::ALL
            .into_iter()
            .map(|race| (race, records.clone()))
            .collect();
        let bank = FaceBank::decode(&FaceBank::encode(&races).unwrap()).unwrap();
        for original in [false, true] {
            let mut body = face_body(original);
            body.clips.clear();
            assert!(body.face_clip(*b"eye3").is_none());
            let face = bank.race(LookRace::ElvaanFemale).unwrap();
            assert!(body.has_skeleton(&face.skeleton));
            let eye = face.clip(*b"eye3").unwrap();
            let mouth = face.clip(*b"mou4").unwrap();
            // One play at rate 1: 2 × (3 - 1) / 1 = 4 ticks.
            assert_eq!(face_clip_ticks(eye), Some(4.));
            let rest = sample_layers(&body.skeleton, &[], original, true).unwrap();
            let shut = body
                .face_local(&rest, &[(eye, 2., 1.), (mouth, 2., 1.)])
                .unwrap();
            assert_eq!(shut.joints[..2], rest.joints[..2], "only the lid moves");
            let angle = shut.joints[2]
                .rotation
                .angle_between(rest.joints[2].rotation);
            assert!(
                (angle - std::f32::consts::FRAC_PI_2).abs() < 1e-4,
                "{angle}"
            );
            // Another skeleton plays no face from it.
            let mut other = face_body(original);
            other.skeleton.bones[2].translation = [0., 2., 0.];
            assert!(!other.has_skeleton(&face.skeleton));
        }
    }

    #[test]
    fn face_motion_moves_only_its_tracked_bones_by_weight_over_ticks() {
        for original in [false, true] {
            let body = face_body(original);
            // One play at rate 1: 2 × (3 - 1) / 1 = 4 ticks.
            assert_eq!(body.face_ticks(*b"eye3"), Some(4.));
            assert_eq!(body.face_ticks(*b"mou4"), None);
            let rest = sample_layers(&body.skeleton, &[], original, true).unwrap();
            // 2 ticks in = frame 1, the closed lid.
            let eye = body.face_clip(*b"eye3").unwrap();
            let shut = body.face_local(&rest, &[(eye, 2., 1.)]).unwrap();
            assert_eq!(
                shut.joints[..2],
                rest.joints[..2],
                "head and root untouched"
            );
            let angle = shut.joints[2]
                .rotation
                .angle_between(rest.joints[2].rotation);
            assert!(
                (angle - std::f32::consts::FRAC_PI_2).abs() < 1e-4,
                "{angle}"
            );
            let half = body.face_local(&rest, &[(eye, 2., 0.5)]).unwrap();
            let angle = half.joints[2]
                .rotation
                .angle_between(rest.joints[2].rotation);
            assert!(
                (angle - std::f32::consts::FRAC_PI_4).abs() < 1e-3,
                "{angle}"
            );
            // The end (and past it) is the open lid again; no clip or a zero
            // weight leaves the pose.
            for layers in [
                &[(eye, 4., 1.)][..],
                &[(eye, 40., 1.)],
                &[(eye, 2., 0.)],
                &[],
            ] {
                let open = body.face_local(&rest, layers).unwrap();
                assert!(
                    open.joints[2]
                        .rotation
                        .angle_between(rest.joints[2].rotation)
                        < 1e-4
                );
            }
        }
    }
}
