//! Detached replacement of every existing actor at a Host presentation epoch.
//! Static rigs remain explicitly selected; only current authority inputs are
//! sampled. The caller holds Host time and retains one candidate per epoch.
use super::{draw, Gpu};
use crate::{avatar, effects, fire_checkpoint, npc_animation, play, session, SceneNpc, Sidearms};
use engine::mesh::MeshData;
use glam::{Mat4, Quat, Vec3};
use renderer::mesh::MeshRenderer;
use std::sync::Arc;
use world_core::{
    appearance::{Appearance, Look},
    inventory::Item,
    loadout::Slot,
};

pub(crate) struct Reset {
    pub source: Option<Box<avatar::Playback>>,
    pub npcs: Vec<SceneNpc>,
    actor: Option<MeshRenderer>,
    preview: Option<MeshRenderer>,
    weapon: MeshRenderer,
    weapon_item: (Item, Option<Appearance>),
    sidearm: (MeshRenderer, Option<Sidearms>),
    epoch: u64,
    tick: u64,
    scene: u64,
    appearance: Appearance,
    look: Look,
    equipped: avatar::Equipped,
    actor_model: Mat4,
    preview_model: Mat4,
    player_height: Option<f32>,
}

/// Only mutable presentation destinations; publishing cannot fail or service
/// gameplay, audio, particles or an animation clock.
pub(crate) struct Destination<'a> {
    pub source: &'a mut Option<Box<avatar::Playback>>,
    pub npcs: &'a mut Vec<SceneNpc>,
    pub actor: &'a mut MeshRenderer,
    pub preview: &'a mut MeshRenderer,
    pub weapon: &'a mut MeshRenderer,
    pub weapon_item: &'a mut (Item, Option<Appearance>),
    pub sidearm: &'a mut (MeshRenderer, Option<Sidearms>),
}

fn equipped(state: &play::PlayState) -> avatar::Equipped {
    let inventory = &state.inventory;
    [
        inventory.equipped(Slot::Head),
        inventory.equipped(Slot::Body),
        inventory.equipped(Slot::Hands),
        inventory.equipped(Slot::Legs),
        inventory.equipped(Slot::Feet),
        inventory.weapon,
        inventory.equipped(Slot::Sub),
        inventory.equipped(Slot::Range),
    ]
}
fn scene(state: &play::PlayState) -> u64 {
    state.area.as_ref().map_or(0, |area| area.binding().scene)
}
pub(super) fn plain(gpu: &Gpu<'_>, mesh: &MeshData, model: Mat4) -> Result<MeshRenderer, String> {
    if !model.is_finite()
        || mesh.vertices.iter().any(|vertex| {
            vertex
                .position
                .iter()
                .chain(&vertex.normal)
                .chain(&vertex.color)
                .any(|value| !value.is_finite())
        })
    {
        return Err("epoch reset authored geometry is nonfinite".into());
    }
    let mut renderer = MeshRenderer::new(gpu.device, gpu.format);
    renderer.upload_dynamic(gpu.device, gpu.queue, mesh);
    renderer.set_model(model);
    Ok(renderer)
}
fn source_controller(
    state: &play::PlayState,
    session: &session::Session,
    source: &avatar::Playback,
    cast_motions: Option<&Arc<asset_cache::original_cast::CastMotions>>,
) -> Result<Box<avatar::Playback>, String> {
    let mut selected = source.clone();
    selected.select_presentation(session.appearance(), session.look())?;
    // Select first: a complete body replacement may itself allocate a local
    // identity; the final detached epoch uses the checked reset allocator.
    let mut selected = selected.stage_epoch_reset()?;
    selected.dress(equipped(state))?;
    selected.install_cast_motions(cast_motions);
    selected.set_health(state.health);
    selected.set_dialogue(state.conversation.is_open());
    selected.set_action_holds(0, false);
    selected.set_action_scene(Some(scene(state)));
    selected.set_action_tick(state.clock.ticks());
    selected.set_equipment(
        [
            state.inventory.weapon,
            state.inventory.equipped(Slot::Sub),
            state.inventory.equipped(Slot::Range),
        ],
        state.online() && state.auto_attack.is_some(),
    );
    selected.set_ranged(state.projectile.phase());
    selected.set_cast(state.cast_phase());
    selected.set_cast_family(state.cast_family());
    selected.set_cast_host_age(effects::cast_host_age(state.real_magic));
    let moving = state.moving && !state.player.motion.airborne();
    selected.observe_position(state.player.position, moving, 0.);
    selected.sample_epoch_action(moving, state.emote, state.action_pose())?;
    // Current host emote/ranged state can select a pose, but restarting a
    // historical cue is not a valid consequence of replacing the epoch.
    drop(selected.drain_sounds());
    drop(selected.drain_emote_sounds());
    Ok(Box::new(selected))
}

/// Build all controller and GPU candidates without touching the live scene.
/// Source-less calibrated worlds retain their static actor mesh; every NPC
/// still receives a fresh controller lifetime and replacement GPU resources.
pub(crate) fn stage_reset(
    state: &play::PlayState,
    session: &session::Session,
    source: Option<&avatar::Playback>,
    npcs: &[SceneNpc],
    mammets: &[(u32, u32)],
    cast_motions: Option<&Arc<asset_cache::original_cast::CastMotions>>,
    gpu: Gpu<'_>,
) -> Result<Reset, String> {
    session.validate_appearance()?;
    if state.model_height_of() != Some(session.appearance())
        || state.model_height_look() != Some(session.look())
    {
        return Err("bind the selected player presentation scale before epoch reset".into());
    }
    let actor_model = state.actor_model();
    let preview_model = Mat4::from_translation(state.spawn);
    if !actor_model.is_finite() || !preview_model.is_finite() {
        return Err("epoch reset player placement is nonfinite".into());
    }
    if npcs.len() > world_core::area::MAX_ACTORS + 16 {
        return Err("epoch reset actor count exceeds scene bound".into());
    }
    let source = source
        .map(|source| source_controller(state, session, source, cast_motions))
        .transpose()?;
    let mut player_height = None;
    let (actor, preview) = match source.as_deref() {
        Some(source) => {
            let mesh = source.mesh().map_err(|error| error.to_string())?;
            let surface = source.surface().map_err(|error| error.to_string())?;
            let preview_mesh = source.preview_mesh().map_err(|error| error.to_string())?;
            // Stable idle height matches initial appearance binding; a restored
            // cast pose must not permanently change the camera/nameplate height.
            player_height = preview_mesh.bounds().map(|bounds| bounds.max[1]);
            (
                Some(draw(&gpu, &mesh, &surface, state.actor_model())?),
                Some(draw(
                    &gpu,
                    &preview_mesh,
                    &surface,
                    Mat4::from_translation(state.spawn),
                )?),
            )
        }
        None => (None, None),
    };
    let (weapon, weapon_item) = match state.inventory.weapon {
        Some(item) => {
            if let Some(source) = source
                .as_deref()
                .filter(|source| !source.real_weapons().is_empty())
            {
                let mesh = source
                    .weapon_mesh()
                    .map_err(|error| error.to_string())?
                    .ok_or("epoch reset selected weapon mesh is absent")?;
                let surface = source
                    .weapon_surface()
                    .map_err(|error| error.to_string())?
                    .ok_or("epoch reset selected weapon surface is absent")?;
                (
                    draw(&gpu, &mesh, &surface, state.actor_model())?,
                    (item, Some(source.appearance())),
                )
            } else {
                let hand = source
                    .as_deref()
                    .map_or(
                        Ok(Mat4::from_translation(Vec3::new(0.4, 0.85, 0.))),
                        avatar::Playback::hand_attachment,
                    )
                    .map_err(|error| error.to_string())?;
                (
                    plain(
                        &gpu,
                        &crate::weapon::placeholder(item),
                        state.actor_model() * hand * crate::weapon::grip(item),
                    )?,
                    (item, None),
                )
            }
        }
        None => (
            MeshRenderer::new(gpu.device, gpu.format),
            (Item::TrainingBlade, None),
        ),
    };
    let sidearm = if let Some(source) = source
        .as_deref()
        .filter(|source| !source.sidearms().is_empty())
    {
        let mesh = source
            .sidearm_mesh()
            .map_err(|error| error.to_string())?
            .ok_or("epoch reset selected sidearm mesh is absent")?;
        let surface = source
            .sidearm_surface()
            .map_err(|error| error.to_string())?
            .ok_or("epoch reset selected sidearm surface is absent")?;
        (
            draw(&gpu, &mesh, &surface, state.actor_model())?,
            Some((source.sidearms().to_vec(), source.appearance())),
        )
    } else {
        (MeshRenderer::new(gpu.device, gpu.format), None)
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut replacement = Vec::with_capacity(npcs.len());
    for old in npcs {
        if !seen.insert(old.id) {
            return Err("epoch reset has duplicate scene actor identity".into());
        }
        let mut animation = old.animation.stage_epoch_reset()?;
        animation.set_action_holds(0, false);
        animation.set_action_scene(Some(scene(state)));
        animation.set_action_tick(state.clock.ticks());
        let mut corpse = mammets.iter().filter(|(id, _)| *id == old.id);
        if let Some(&(id, elapsed)) = corpse.next() {
            if corpse.next().is_some() {
                return Err("epoch reset has duplicate Mammet corpse records".into());
            }
            // The existing adapter independently checks current actor and
            // ledger eligibility; unrelated legacy rows have no effect.
            animation.restore_mammet_corpse(state, id, elapsed);
        }
        animation
            .update(state, old.id, false, 0.)
            .map_err(|error| error.to_string())?;
        let model = match &animation {
            npc_animation::Playback::Companion { member, .. } => {
                let pose = state.party_battle.actor(*member);
                Mat4::from_rotation_translation(Quat::from_rotation_y(pose.heading), pose.position)
            }
            _ => {
                let mut actors = state.npcs.iter().filter(|actor| actor.id == old.id);
                let actor = actors
                    .next()
                    .ok_or("epoch reset NPC has no current authority placement")?;
                if actors.next().is_some() {
                    return Err("epoch reset NPC authority placement is ambiguous".into());
                }
                play::npc_model(state, actor) * old.local
            }
        };
        let mesh = animation.mesh().map_err(|error| error.to_string())?;
        let surface = animation.surface().map_err(|error| error.to_string())?;
        let mut renderer = draw(&gpu, &mesh, &surface, model)?;
        if let Some(alpha) = animation.defeat_alpha(state, old.id) {
            renderer.set_layer_opacity(alpha);
        }
        let weapon = match (&animation, &old.weapon) {
            (npc_animation::Playback::Companion { playback, .. }, Some((item, _))) => {
                let hand = playback
                    .hand_attachment()
                    .map_err(|error| error.to_string())?;
                Some((
                    *item,
                    plain(
                        &gpu,
                        &crate::weapon::placeholder(*item),
                        model * hand * crate::weapon::grip(*item),
                    )?,
                ))
            }
            (_, None) => None,
            _ => return Err("epoch reset NPC weapon has no admitted companion assembly".into()),
        };
        // re756: a town NPC body's own weapon models, rebuilt with it.
        let arms = crate::npc_arms(gpu.device, gpu.queue, gpu.format, &animation)
            .into_iter()
            .map(|mut arm| {
                arm.set_model(model);
                arm
            })
            .collect();
        replacement.push(SceneNpc {
            id: old.id,
            pose: Default::default(),
            renderer,
            animation,
            local: old.local,
            weapon,
            arms,
        });
    }
    Ok(Reset {
        source,
        npcs: replacement,
        actor,
        preview,
        weapon,
        weapon_item,
        sidearm,
        epoch: state.presentation_epoch(),
        tick: state.clock.ticks(),
        scene: scene(state),
        appearance: session.appearance(),
        look: session.look(),
        equipped: equipped(state),
        actor_model,
        preview_model,
        player_height,
    })
}
impl Reset {
    /// Already measured from the actual staged, unscaled player mesh. Apply
    /// through PlayState::set_player_presentation while Host remains held,
    /// before optional Fire staging and any camera/frozen-frame construction.
    pub(crate) fn player_presentation(&self) -> (Appearance, Look, Option<f32>) {
        (self.appearance, self.look, self.player_height)
    }
    /// Recheck the held authority boundary before any optional Fire publication.
    pub(crate) fn validate(
        &self,
        state: &play::PlayState,
        session: &session::Session,
    ) -> Result<(), String> {
        if (
            state.presentation_epoch(),
            state.clock.ticks(),
            scene(state),
            session.appearance(),
            session.look(),
            equipped(state),
        ) != (
            self.epoch,
            self.tick,
            self.scene,
            self.appearance,
            self.look,
            self.equipped,
        ) {
            return Err("epoch reset candidate no longer matches the held authority".into());
        }
        Ok(())
    }
    /// All Fire CPU/GPU validation occurs before this changes the candidate or
    /// live Effects. On Err the clean ordinary candidate remains available.
    /// After Ok immediately call publish; it has no remaining fallible work.
    pub(crate) fn overlay_fire(
        &mut self,
        pending: fire_checkpoint::Pending,
        state: &play::PlayState,
        session: &session::Session,
        effects: &mut effects::Effects,
        gpu: Gpu<'_>,
    ) -> Result<Option<crate::music::FireRestore>, String> {
        self.validate(state, session)?;
        let source = self
            .source
            .as_deref_mut()
            .ok_or("saved Fire has no reset player controller")?;
        super::publish(
            pending,
            super::Scene {
                state,
                source,
                npcs: &mut self.npcs,
                effects,
                actor: self
                    .actor
                    .as_mut()
                    .ok_or("saved Fire reset actor renderer is absent")?,
                preview: self
                    .preview
                    .as_mut()
                    .ok_or("saved Fire reset preview renderer is absent")?,
                weapon: &mut self.weapon,
                weapon_item: &mut self.weapon_item,
                sidearm: &mut self.sidearm,
            },
            gpu,
        )
    }
    pub(crate) fn publish(self, destination: Destination<'_>) {
        *destination.source = self.source;
        *destination.npcs = self.npcs;
        if let Some(actor) = self.actor {
            *destination.actor = actor;
        } else {
            destination.actor.set_layer_opacity(1.);
            destination.actor.set_fire_body_color(None);
        }
        if let Some(preview) = self.preview {
            *destination.preview = preview;
        } else {
            destination.preview.set_layer_opacity(1.);
            destination.preview.set_fire_body_color(None);
        }
        destination.actor.set_model(self.actor_model);
        destination.preview.set_model(self.preview_model);
        *destination.weapon = self.weapon;
        *destination.weapon_item = self.weapon_item;
        *destination.sidearm = self.sidearm;
    }
}
