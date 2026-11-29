//! Prepare all GPU state before publishing a saved Fire presentation.
//! The caller owns the host epoch barrier and passes an already admitted
//! capsule; this module never advances gameplay or presentation clocks.
pub(crate) mod reset;
use crate::{avatar, effects, fire_checkpoint, npc_animation, play, SceneNpc, Sidearms};
use engine::{mesh::MeshData, surface::MeshSurface};
use glam::Mat4;
use renderer::mesh::MeshRenderer;

pub(crate) struct Gpu<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub format: wgpu::TextureFormat,
}
pub(crate) struct Scene<'a> {
    pub state: &'a play::PlayState,
    pub source: &'a mut avatar::Playback,
    pub npcs: &'a mut [SceneNpc],
    pub effects: &'a mut effects::Effects,
    pub actor: &'a mut MeshRenderer,
    pub preview: &'a mut MeshRenderer,
    pub weapon: &'a mut MeshRenderer,
    pub weapon_item: &'a mut (
        world_core::inventory::Item,
        Option<world_core::appearance::Appearance>,
    ),
    pub sidearm: &'a mut (MeshRenderer, Option<Sidearms>),
}
pub(crate) fn capture(
    state: &play::PlayState,
    source: Option<&avatar::Playback>,
    npcs: &[SceneNpc],
    effects: &effects::Effects,
    poses: &[effects::ActorPose],
    voices: Option<effects::voices::CapturedFireVoices>,
) -> Result<Option<fire_checkpoint::Capture>, String> {
    let Some(target_id) = fire_checkpoint::target_id(state) else {
        return if voices.is_some() {
            Err("fenced Fire voices lack an authority action".into())
        } else {
            Ok(None)
        };
    };
    let source = source.ok_or("Fire capture player controller is unavailable")?;
    let target = npcs
        .iter()
        .find(|npc| npc.id == target_id)
        .ok_or("Fire capture target controller is unavailable")?;
    fire_checkpoint::capture(
        state,
        fire_checkpoint::Controllers {
            source,
            target: &target.animation,
            target_id,
            target_local: target.local,
        },
        poses,
        effects,
        voices,
    )
}
fn draw(
    gpu: &Gpu<'_>,
    mesh: &MeshData,
    surface: &MeshSurface,
    model: Mat4,
) -> Result<MeshRenderer, String> {
    if !model.is_finite()
        || mesh.vertices.iter().any(|v| {
            v.position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .any(|value| !value.is_finite())
        })
    {
        return Err("saved Fire mesh has nonfinite geometry".into());
    }
    let mut candidate = MeshRenderer::new(gpu.device, gpu.format);
    candidate.upload_dynamic(gpu.device, gpu.queue, mesh);
    candidate.attach_surface(gpu.device, gpu.queue, mesh, surface)?;
    candidate.set_model(model);
    Ok(candidate)
}
/// Prepare CPU/controller/audio candidates without touching any live renderer.
pub(crate) fn stage(
    bytes: &[u8],
    state: &play::PlayState,
    source: Option<&avatar::Playback>,
    npcs: &[SceneNpc],
    effects: &effects::Effects,
    audio: Option<&crate::music::Bgm>,
) -> Result<fire_checkpoint::Stage, String> {
    let target_id =
        fire_checkpoint::target_id(state).ok_or("saved Fire has no current authority action")?;
    let source = source.ok_or("saved Fire player controller is unavailable")?;
    let target = npcs
        .iter()
        .find(|npc| npc.id == target_id)
        .ok_or("saved Fire target has no scene renderer")?;
    if !matches!(target.animation, npc_animation::Playback::Creature { .. })
        || target.weapon.is_some()
    {
        return Err("saved Fire target assembly is unsupported".into());
    }
    let poses = crate::collect_action_poses(state, Some(source), npcs);
    fire_checkpoint::stage(
        bytes,
        state,
        fire_checkpoint::Controllers {
            source,
            target: &target.animation,
            target_id,
            target_local: target.local,
        },
        &poses,
        effects,
        audio,
    )
}
/// Publish only after Stage has acknowledged its detached audio worker. Every
/// GPU upload below still precedes any controller/effect/renderer mutation.
pub(crate) fn publish(
    pending: fire_checkpoint::Pending,
    scene: Scene<'_>,
    gpu: Gpu<'_>,
) -> Result<Option<crate::music::FireRestore>, String> {
    let target = fire_checkpoint::target_id(scene.state)
        .ok_or("saved Fire has no current authority action")?;
    let index = scene
        .npcs
        .iter()
        .position(|npc| npc.id == target)
        .ok_or("saved Fire target has no scene renderer")?;
    if pending.target_id() != target {
        return Err("saved Fire target changed during staging".into());
    }
    let target_model = pending
        .poses()
        .iter()
        .find(|pose| pose.id == effects::ActorId::Npc(target))
        .ok_or("staged Fire target pose is absent")?
        .world;
    let meshes = pending.meshes();
    let actor = draw(
        &gpu,
        &meshes.source.mesh,
        &meshes.source.surface,
        scene.state.actor_model(),
    )?;
    let preview = draw(
        &gpu,
        &meshes.preview,
        &meshes.source.surface,
        Mat4::from_translation(scene.state.spawn),
    )?;
    let target_draw = draw(
        &gpu,
        &meshes.target.mesh,
        &meshes.target.surface,
        target_model,
    )?;
    let (weapon, weapon_item) = match (scene.state.inventory.weapon, meshes.weapon.as_ref()) {
        (Some(item), Some(mesh)) => (
            Some(draw(
                &gpu,
                &mesh.mesh,
                &mesh.surface,
                scene.state.actor_model(),
            )?),
            Some((item, Some(pending.source_controller().appearance()))),
        ),
        (Some(item), None) => {
            let hand = pending
                .source_controller()
                .hand_attachment()
                .map_err(|error| error.to_string())?;
            (
                Some(reset::plain(
                    &gpu,
                    &crate::weapon::placeholder(item),
                    scene.state.actor_model() * hand * crate::weapon::grip(item),
                )?),
                Some((item, None)),
            )
        }
        (None, None) => (None, None),
        (None, Some(_)) => return Err("saved Fire weapon has no current equipped item".into()),
    };
    let sidearm = meshes
        .sidearm
        .as_ref()
        .map(|mesh| draw(&gpu, &mesh.mesh, &mesh.surface, scene.state.actor_model()))
        .transpose()?;
    // Every fallible decode, resource join and GPU upload has completed. The
    // authority was only borrowed; publication changes presentation as a unit.
    let worker = pending.publish(
        scene.source,
        &mut scene.npcs[index].animation,
        scene.effects,
    );
    *scene.actor = actor;
    *scene.preview = preview;
    scene.npcs[index].renderer = target_draw;
    if let Some((renderer, item)) = weapon.zip(weapon_item) {
        *scene.weapon = renderer;
        *scene.weapon_item = item;
    }
    if let Some(renderer) = sidearm {
        *scene.sidearm = (
            renderer,
            Some((scene.source.sidearms().to_vec(), scene.source.appearance())),
        );
    } else {
        scene.sidearm.1 = None;
    }
    Ok(worker)
}
