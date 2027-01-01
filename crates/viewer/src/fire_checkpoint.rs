//! One bounded, host-bound Fire continuation. All controller sampling, mesh
//! construction and effect validation finishes on detached candidates. The
//! caller builds detached GPU renderers before consuming `Pending::publish`.
//!
//! The outer presentation capsule must already pass profile/world/revision and
//! gameplay-digest validation. This package additionally binds the exact paid
//! action, both authority lives, area, scene and frozen host tick. Its checksums
//! detect corruption; they are not a substitute for that host validation.
use crate::{avatar, effects, music, npc_animation, play::PlayState};
use engine::{mesh::MeshData, surface::MeshSurface};
use glam::Mat4;
use world_core::fire_witness::{Phase, Receipt};

const MAGIC: &[u8; 8] = b"FIREAG02";
const HEADER: usize = 76;
const DIGEST: usize = 32;
const MAX_CONTROLLER: usize = 64 * 1024;
const MAX_EFFECTS: usize = 16 * 1024 * 1024;
const MAX_VOICES: usize = 12 * 1024 * 1024;
pub(crate) const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_POSES: usize = world_core::area::MAX_ACTORS + 16;

#[derive(Clone, Copy)]
pub(crate) struct Controllers<'a> {
    pub source: &'a avatar::Playback,
    pub target: &'a npc_animation::Playback,
    pub target_id: u32,
    /// The actual scene catalog transform also used by collect_action_poses.
    pub target_local: Mat4,
}

pub(crate) struct PreparedMesh {
    pub mesh: MeshData,
    pub surface: MeshSurface,
}
pub(crate) struct Meshes {
    pub source: PreparedMesh,
    pub preview: MeshData,
    pub target: PreparedMesh,
    pub weapon: Option<PreparedMesh>,
    pub sidearm: Option<PreparedMesh>,
}
pub(crate) struct Pending {
    source: avatar::Playback,
    target: npc_animation::Playback,
    target_id: u32,
    poses: Vec<effects::ActorPose>,
    meshes: Meshes,
    effects: effects::PendingFire,
    worker: Option<music::FireRestore>,
}
/// Retain this value through confirmed host save commit/abort. Encoding its
/// bytes must not drop the source worker/device pause lease early.
pub(crate) struct Capture {
    bytes: Vec<u8>,
    _lease: Option<effects::voices::CapturedFireVoices>,
}
impl Capture {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    #[cfg(test)]
    pub(crate) fn release(self) {
        drop(self);
    }
}
pub(crate) struct Stage {
    pending: Option<Pending>,
    voices: Option<effects::voices::FireVoiceStage>,
}
impl Stage {
    /// No controller/effect service is performed while waiting for the fresh
    /// worker. Failure or dropping this stage publishes nothing.
    pub(crate) fn try_take(&mut self) -> Result<Option<Pending>, String> {
        let pending = self
            .pending
            .as_mut()
            .ok_or("Fire aggregate stage already consumed")?;
        if let Some(voices) = &mut self.voices {
            let Some(staged) = voices.try_take()? else {
                return Ok(None);
            };
            let (voices, worker) = staged.into_parts();
            pending.effects.attach_voices(voices)?;
            pending.worker = Some(worker);
            self.voices = None;
        }
        Ok(self.pending.take())
    }
}
impl Pending {
    /// Actual detached controller used to stage attachment geometry before
    /// publication; never a mutable route into the candidate.
    pub(crate) fn source_controller(&self) -> &avatar::Playback {
        &self.source
    }
    pub(crate) fn target_id(&self) -> u32 {
        self.target_id
    }
    pub(crate) fn meshes(&self) -> &Meshes {
        &self.meshes
    }
    pub(crate) fn poses(&self) -> &[effects::ActorPose] {
        &self.poses
    }
    /// The same controller slots passed to stage, after every GPU candidate
    /// also succeeded. No host/controller/effect service may run in between.
    pub(crate) fn publish(
        self,
        source: &mut avatar::Playback,
        target: &mut npc_animation::Playback,
        effects: &mut effects::Effects,
    ) -> Option<music::FireRestore> {
        *source = self.source;
        *target = self.target;
        effects.publish_owned_fire(self.effects);
        self.worker
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    tick: u64,
    scene: u64,
    receipt: [u8; 32],
}
fn receipt_digest(receipt: Receipt) -> [u8; 32] {
    let mut bytes = b"fire-aggregate-receipt-v1\0".to_vec();
    for value in [
        receipt.action,
        receipt.area,
        receipt.source.serial,
        receipt.target.serial,
        receipt.paid_tick,
    ] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(receipt.source.actor.to_le_bytes());
    bytes.extend(receipt.target.actor.to_le_bytes());
    bytes.extend(receipt.mp_paid.to_le_bytes());
    match receipt.phase {
        Phase::Casting => bytes.push(0),
        Phase::Interrupted { tick } => {
            bytes.push(2);
            bytes.extend(tick.to_le_bytes());
        }
        Phase::Result {
            tick,
            amount,
            hit,
            effect_b,
        } => {
            bytes.push(1);
            bytes.extend(tick.to_le_bytes());
            bytes.extend(amount.to_le_bytes());
            bytes.push(u8::from(hit));
            match effect_b {
                None => bytes.extend([0, 0, 0]),
                Some(value) => bytes.extend([
                    1,
                    value.value(),
                    match value.origin() {
                        world_core::battle::EffectBOrigin::AcceptedNativeField => 0,
                        world_core::battle::EffectBOrigin::EngineAuthored => 1,
                    },
                ]),
            }
        }
    }
    asset_cache::external_decode::sha256(&bytes)
}
fn binding(state: &PlayState) -> Result<(Binding, Receipt), String> {
    if state.event_pose.is_some() {
        return Err("Fire continuation cannot include an event-owned player pose".into());
    }
    let area = state
        .area
        .as_ref()
        .ok_or("Fire continuation has no current area")?;
    state
        .fire_witness
        .validate_bound(area.identity(), &state.area_combat, state.clock.ticks())
        .map_err(str::to_owned)?;
    state
        .fire_witness
        .validate_cast(state.real_magic)
        .map_err(str::to_owned)?;
    let receipt = state
        .fire_witness
        .receipt()
        .ok_or("Fire continuation has no authority receipt")?;
    if receipt.source.actor != 0 || receipt.target.actor == 0 || receipt.mp_paid == 0 {
        return Err("invalid paid Fire participants".into());
    }
    Ok((
        Binding {
            tick: state.clock.ticks(),
            scene: area.binding().scene,
            receipt: receipt_digest(receipt),
        },
        receipt,
    ))
}

/// Select the actual authority target before finding its live renderer slot.
/// A missing receipt means there is no Fire aggregate to capture or restore.
pub(crate) fn target_id(state: &PlayState) -> Option<u32> {
    state.fire_witness.receipt().map(|r| r.target.actor)
}

fn checked_size(lengths: [usize; 4]) -> Result<usize, String> {
    if lengths[..3].contains(&0)
        || lengths[0] > MAX_CONTROLLER
        || lengths[1] > MAX_CONTROLLER
        || lengths[2] > MAX_EFFECTS
        || lengths[3] > MAX_VOICES
    {
        return Err("Fire aggregate section exceeds bound".into());
    }
    lengths
        .into_iter()
        .try_fold(HEADER + DIGEST, |total, n| total.checked_add(n))
        .filter(|n| *n <= MAX_BYTES)
        .ok_or("Fire aggregate exceeds bound".into())
}
fn encode(
    binding: Binding,
    source: &[u8],
    target: &[u8],
    effects: &[u8],
    voices: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    if voices.is_some_and(|bytes| bytes.is_empty()) {
        return Err("empty present Fire voice section".into());
    }
    let lengths = [
        source.len(),
        target.len(),
        effects.len(),
        voices.map_or(0, <[u8]>::len),
    ];
    let size = checked_size(lengths)?;
    let mut bytes = Vec::with_capacity(size);
    bytes.extend(MAGIC);
    bytes.extend(binding.tick.to_le_bytes());
    bytes.extend(binding.scene.to_le_bytes());
    bytes.extend(binding.receipt);
    for length in lengths {
        bytes.extend((length as u32).to_le_bytes());
    }
    bytes.extend([0; 4]);
    bytes.extend(source);
    bytes.extend(target);
    bytes.extend(effects);
    if let Some(voices) = voices {
        bytes.extend(voices);
    }
    let digest = asset_cache::external_decode::sha256(&bytes);
    bytes.extend(digest);
    Ok(bytes)
}
struct Sections<'a> {
    source: &'a [u8],
    target: &'a [u8],
    effects: &'a [u8],
    voices: Option<&'a [u8]>,
}
fn decode(bytes: &[u8], expected: Binding) -> Result<Sections<'_>, String> {
    if bytes.len() < HEADER + DIGEST
        || bytes.len() > MAX_BYTES
        || &bytes[..8] != MAGIC
        || bytes[72..76] != [0; 4]
    {
        return Err("invalid Fire aggregate envelope".into());
    }
    let actual = Binding {
        tick: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
        scene: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
        receipt: bytes[24..56].try_into().unwrap(),
    };
    if actual != expected {
        return Err("Fire aggregate host/action/life binding mismatch".into());
    }
    let lengths = [56, 60, 64, 68]
        .map(|at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize);
    if checked_size(lengths)? != bytes.len() {
        return Err("Fire aggregate length mismatch".into());
    }
    let end = bytes.len() - DIGEST;
    if asset_cache::external_decode::sha256(&bytes[..end]) != bytes[end..] {
        return Err("Fire aggregate checksum mismatch".into());
    }
    let target_at = HEADER + lengths[0];
    let effects_at = target_at + lengths[1];
    let voices_at = effects_at + lengths[2];
    Ok(Sections {
        source: &bytes[HEADER..target_at],
        target: &bytes[target_at..effects_at],
        effects: &bytes[effects_at..voices_at],
        voices: (lengths[3] != 0).then_some(&bytes[voices_at..end]),
    })
}

fn finite_pose(pose: &effects::ActorPose) -> Result<(), String> {
    if pose.generation == 0
        || !pose.world.is_finite()
        || !pose.size.is_finite()
        || pose.size <= 0.
        || pose.bones.is_empty()
        || pose.bones.len() > 256
        || pose.bones.iter().any(|bone| !bone.is_finite())
    {
        return Err("invalid current Fire actor pose".into());
    }
    Ok(())
}
fn matrix_equal(a: Mat4, b: Mat4) -> bool {
    a.to_cols_array().map(f32::to_bits) == b.to_cols_array().map(f32::to_bits)
}
fn frame_equal(a: &effects::ActorPose, b: &effects::ActorPose) -> Result<bool, String> {
    finite_pose(a)?;
    finite_pose(b)?;
    // Semantic identity and all consumed point values are compared below; the
    // rig's actual bone extent is the pose extent, never a guessed race count.
    let semantics = match (&a.semantics, &b.semantics) {
        (Some(x), Some(y)) => {
            x.rig == y.rig
                && avatar::fire_controller::semantic_digest(&x.points, a.bones.len())?
                    == avatar::fire_controller::semantic_digest(&y.points, b.bones.len())?
        }
        _ => false,
    };
    Ok(a.id == b.id
        && a.generation == b.generation
        && a.race == b.race
        && a.size.to_bits() == b.size.to_bits()
        && matrix_equal(a.world, b.world)
        && a.bones.len() == b.bones.len()
        && a.bones
            .iter()
            .zip(&b.bones)
            .all(|(a, b)| matrix_equal(*a, *b))
        && a.head_model == b.head_model
        && a.ranged == b.ranged
        && a.authored_stone_ordinary == b.authored_stone_ordinary
        && a.reaction_state.is_none()
        && b.reaction_state.is_none()
        && a.reaction_control_holds == b.reaction_control_holds
        && semantics)
}

fn poses_for(
    state: &PlayState,
    input: Controllers<'_>,
    poses: &[effects::ActorPose],
    require_current_frames: bool,
) -> Result<Vec<effects::ActorPose>, String> {
    if poses.len() > MAX_POSES || !input.target_local.is_finite() {
        return Err("Fire pose set exceeds bound or has invalid scene transform".into());
    }
    for (index, pose) in poses.iter().enumerate() {
        if poses[..index]
            .iter()
            .any(|other| other.id == pose.id || other.generation == pose.generation)
        {
            return Err("duplicate Fire actor pose or allocation".into());
        }
        finite_pose(pose)?;
    }
    let source_at = poses
        .iter()
        .position(|p| p.id == effects::ActorId::Player)
        .ok_or("Fire source pose is absent")?;
    let target_at = poses
        .iter()
        .position(|p| p.id == effects::ActorId::Npc(input.target_id))
        .ok_or("Fire target pose is absent")?;
    if !input.target.visible(state, input.target_id) {
        return Err("Fire target renderer is unavailable".into());
    }
    let actor = state
        .npcs
        .iter()
        .find(|npc| npc.id == input.target_id)
        .ok_or("Fire target is not in current authority population")?;
    let (race, bones, size) = input
        .source
        .action_effect_pose()
        .map_err(|e| e.to_string())?;
    let (head_model, mut ranged) = input.source.action_effect_resources();
    let range = state.inventory.equipped(world_core::loadout::Slot::Range);
    if range.is_none() {
        ranged = asset_cache::action_effects::RangedEquipment::Empty;
    } else if input.source.action_range_item() != Some(range) {
        ranged = asset_cache::action_effects::RangedEquipment::Unknown;
    }
    let (rig, points) = input
        .source
        .action_semantics()
        .ok_or("Fire player semantics unavailable")?;
    let source = effects::ActorPose {
        semantics: Some(effects::SemanticBinding {
            rig: asset_cache::action_effects::semantic::RigIdentity::Pc(rig),
            points,
        }),
        body_points: None,
        authored_stone_ordinary: false,
        reaction_state: None,
        reaction_control_holds: None,
        head_model,
        ranged,
        id: effects::ActorId::Player,
        generation: input.source.action_generation(),
        race: race as u8,
        world: state.actor_model(),
        bones,
        size,
    };
    let (rig, points) = input
        .target
        .creature_semantics()
        .ok_or("Fire target semantics unavailable")?;
    let target = effects::ActorPose {
        semantics: Some(effects::SemanticBinding {
            rig: asset_cache::action_effects::semantic::RigIdentity::Creature(rig),
            points,
        }),
        body_points: None,
        authored_stone_ordinary: input.target.authored_stone_ordinary(state, input.target_id),
        reaction_state: None,
        reaction_control_holds: input.target.reaction_control_holds(state, input.target_id),
        head_model: None,
        ranged: Default::default(),
        id: effects::ActorId::Npc(input.target_id),
        generation: input
            .target
            .action_generation()
            .ok_or("Fire target allocation unavailable")?,
        race: 0,
        world: crate::play::npc_model(state, actor) * input.target_local,
        bones: input
            .target
            .creature_bone_frames()
            .ok_or("Fire target bones unavailable")?
            .map_err(|e| e.to_string())?,
        size: 1.,
    };
    finite_pose(&source)?;
    finite_pose(&target)?;
    if require_current_frames
        && (!frame_equal(&source, &poses[source_at])? || !frame_equal(&target, &poses[target_at])?)
    {
        return Err("Fire capture poses differ from actual current controllers".into());
    }
    if source.generation != poses[source_at].generation
        || target.generation != poses[target_at].generation
    {
        return Err("Fire controller allocation differs from current renderer".into());
    }
    let mut result = poses.to_vec();
    result[source_at] = source;
    result[target_at] = target;
    Ok(result)
}

pub(crate) fn capture(
    state: &PlayState,
    input: Controllers<'_>,
    poses: &[effects::ActorPose],
    effects: &effects::Effects,
    voices: Option<effects::voices::CapturedFireVoices>,
) -> Result<Option<Capture>, String> {
    if target_id(state).is_none() {
        if voices.is_some() {
            return Err("fenced Fire voices lack an authority action".into());
        }
        return Ok(None);
    }
    let (bound, receipt) = binding(state)?;
    if input.target_id != receipt.target.actor {
        return Err("wrong Fire target controller".into());
    }
    let current = poses_for(state, input, poses, true)?;
    input
        .source
        .validate_fire_host_phase(state.cast_phase(), effects::cast_host_age(state.real_magic))?;
    let effect_bytes = match &voices {
        Some(voices) => effects.capture_owned_fire_fenced(state, &current, voices)?,
        None => effects.capture_owned_fire(state, &current)?,
    };
    let Some(effect_bytes) = effect_bytes else {
        if voices.is_some() {
            return Err("fenced Fire voices lack a matching effect owner".into());
        }
        return Ok(None);
    };
    let source = input
        .source
        .capture_fire_controller_at(bound.tick, bound.scene)?;
    let target = input.target.capture_fire_controller()?;
    let voice_bytes = voices.as_ref().map(|voices| voices.encode()).transpose()?;
    let bytes = encode(
        bound,
        &source,
        &target,
        &effect_bytes,
        voice_bytes.as_deref(),
    )?;
    Ok(Some(Capture {
        bytes,
        _lease: voices,
    }))
}

fn optional_mesh(
    mesh: Option<MeshData>,
    surface: Option<MeshSurface>,
) -> Result<Option<PreparedMesh>, String> {
    match (mesh, surface) {
        (None, None) => Ok(None),
        (Some(mesh), Some(surface)) => Ok(Some(PreparedMesh { mesh, surface })),
        _ => Err("Fire weapon geometry and surface disagree".into()),
    }
}
pub(crate) fn stage(
    bytes: &[u8],
    state: &PlayState,
    input: Controllers<'_>,
    poses: &[effects::ActorPose],
    effects: &effects::Effects,
    audio: Option<&music::Bgm>,
) -> Result<Stage, String> {
    let (bound, receipt) = binding(state)?;
    if input.target_id != receipt.target.actor {
        return Err("wrong Fire target controller".into());
    }
    let sections = decode(bytes, bound)?;
    let source = input
        .source
        .stage_fire_controller_at(sections.source, bound.tick, bound.scene)?;
    source
        .validate_fire_host_phase(state.cast_phase(), effects::cast_host_age(state.real_magic))?;
    let target = input
        .target
        .stage_fire_controller(sections.target, bound.tick, bound.scene)?;
    let staged_poses = poses_for(
        state,
        Controllers {
            source: &source,
            target: &target,
            ..input
        },
        poses,
        false,
    )?;
    let meshes = (|| -> Result<Meshes, asset_cache::character::CharacterError> {
        Ok(Meshes {
            source: PreparedMesh {
                mesh: source.mesh()?,
                surface: source.surface()?,
            },
            preview: source.preview_mesh()?,
            target: PreparedMesh {
                mesh: target.mesh()?,
                surface: target.surface()?,
            },
            weapon: optional_mesh(source.weapon_mesh()?, source.weapon_surface()?).map_err(
                |_| asset_cache::character::CharacterError::Invalid("Fire weapon pairing"),
            )?,
            sidearm: optional_mesh(source.sidearm_mesh()?, source.sidearm_surface()?).map_err(
                |_| asset_cache::character::CharacterError::Invalid("Fire sidearm pairing"),
            )?,
        })
    })()
    .map_err(|error| error.to_string())?;
    let voices = sections
        .voices
        .map(effects::voices::CapturedFireVoices::decode)
        .transpose()?;
    let pending_effects = match &voices {
        Some(voices) => {
            effects.stage_owned_fire_fenced(sections.effects, state, &staged_poses, voices)?
        }
        None => effects.stage_owned_fire(sections.effects, state, &staged_poses)?,
    };
    let voices = voices
        .map(|voices| {
            effects.stage_owned_fire_voices(
                voices,
                audio.ok_or("saved Fire voices require an available dedicated audio backend")?,
            )
        })
        .transpose()?;
    Ok(Stage {
        pending: Some(Pending {
            source,
            target,
            target_id: input.target_id,
            poses: staged_poses,
            meshes,
            effects: pending_effects,
            worker: None,
        }),
        voices,
    })
}

#[cfg(test)]
mod tests;
