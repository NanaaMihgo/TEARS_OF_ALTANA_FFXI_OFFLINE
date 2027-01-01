//! Host-phase spell cues with optional cached owned spell geometry. Mapping,
//! attachment, facing and lifecycle are authored, not source script execution.
pub(crate) mod battle;
#[allow(dead_code)]
mod cast_checkpoint;
pub(crate) mod event_actor;
pub(crate) mod event_mmb;
#[cfg(test)]
mod fire_acceptance;
mod owned;
mod trail;
pub(crate) mod voices;
use engine::mesh::MeshData;
use glam::{Mat4, Quat, Vec3};
pub(crate) use owned::join_extra;
pub(crate) use owned::PendingFire;
pub use owned::{ActorId, ActorPose, SemanticBinding};
/// The frame's camera and day for the particle simulations of actor
/// effects and emotes, in their action source space (the client reads both
/// as globals on every path). `None` when the frame's camera cannot be
/// recovered. Area effects build theirs from the native camera.
pub fn particle_view(
    view_projection: Mat4,
    eye: Vec3,
    day_phase: f32,
    tick: u64,
) -> Option<asset_cache::original_emote_particle::ops_j::PathView> {
    use asset_cache::original_emote_particle::ops_j;
    let mut camera = crate::weather::source_camera(view_projection, eye).ok()?;
    // The weather camera reads source world (engine = Y flip of it); actor
    // effects simulate in the action source space.
    camera.view = camera.view
        * Mat4::from_scale(Vec3::new(1., -1., 1.))
        * asset_cache::original_emote_effect::presentation();
    let day_phase = if day_phase.is_finite() { day_phase } else { 0. };
    Some(ops_j::PathView {
        camera,
        day_phase,
        calendar: ops_j::calendar(tick, day_phase),
    })
}
static NEXT_ACTOR_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
pub(crate) fn fresh_actor_generation() -> u64 {
    NEXT_ACTOR_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}
/// Reserve one new process-local presentation identity, rejecting exhaustion.
/// Skipped IDs remain unused; they are not authority or authentication data.
pub(crate) fn allocate_actor_generation(excluded: &[u64]) -> Result<u64, String> {
    loop {
        // fetch_update is available on the declared Rust 1.87 minimum;
        // its renamed replacement requires Rust 1.95.
        #[allow(deprecated)]
        let current = NEXT_ACTOR_GENERATION
            .fetch_update(
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
                |value| value.checked_add(1),
            )
            .map_err(|_| "presentation generation exhausted")?;
        if current != 0 && !excluded.contains(&current) {
            return Ok(current);
        }
    }
}
use renderer::mesh::MeshRenderer;
use world_core::{
    authority::State,
    magic::{Event, Magic},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Casting,
    Healing,
    SparkCasting,
    SparkImpact,
    StoneCasting,
    StoneImpact,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub kind: Kind,
    pub phase: f32,
}
pub fn cue(magic: Magic, alive: bool, playing: bool) -> Option<Cue> {
    if !playing || !alive {
        return None;
    }
    if let Some(n) = magic.casting {
        return (n < magic.spell.duration()).then_some(Cue {
            kind: if !magic.spell.healing() {
                Kind::SparkCasting
            } else {
                Kind::Casting
            },
            phase: f32::from(n) / f32::from(magic.spell.duration()),
        });
    }
    let completed_at = 180 - magic.spell.duration();
    let recent = magic.cooldown <= completed_at && magic.cooldown > completed_at.saturating_sub(30);
    if magic.event == Event::Struck && recent {
        return Some(Cue {
            kind: Kind::SparkImpact,
            phase: f32::from(completed_at - magic.cooldown) / 30.,
        });
    }
    if magic.event == Event::Restored && recent {
        return Some(Cue {
            kind: Kind::Healing,
            phase: f32::from(completed_at - magic.cooldown) / 30.,
        });
    }
    None
}
/// Real cues derive entirely from saved host phase/recast state: no local clock,
/// impact replay, resource change or offline animation is introduced.
pub fn real_cue(magic: world_core::real_magic::State, alive: bool, playing: bool) -> Option<Cue> {
    use world_core::real_magic::Event;
    if !playing || !alive {
        return None;
    }
    if let Some(cast) = magic.cast() {
        return Some(Cue {
            kind: if cast.friendly() {
                Kind::Casting
            } else {
                Kind::StoneCasting
            },
            phase: f32::from(cast.elapsed) / f32::from(magic.definition(cast.spell).casting_ticks),
        });
    }
    let spell = magic.spell()?;
    let completed = magic.definition(spell).recast_ticks - magic.definition(spell).casting_ticks;
    let remaining = magic.remaining(spell);
    if remaining > completed || remaining <= completed.saturating_sub(30) {
        return None;
    }
    let kind = match magic.event() {
        Event::Healed => Kind::Healing,
        Event::Hit => Kind::StoneImpact,
        _ => return None,
    };
    Some(Cue {
        kind,
        phase: f32::from(completed - remaining) / 30.,
    })
}

/// How long ago the player's last spell landed or healed, by the battle log.
/// The recast does not tell it: Fast Cast ends the cast sooner, and haste
/// shortens what is left of the recast.
fn landed_age(state: &State) -> Option<u64> {
    if state.real_magic.cast().is_some() {
        return None;
    }
    let tick = owned::landed(state, state.real_magic.spell()? as u16)?;
    (state.clock.ticks().checked_sub(tick)).filter(|age| *age <= 600)
}
/// [`real_cue`] with the cast's real length and its real landing.
pub fn real_cue_now(state: &State, playing: bool) -> Option<Cue> {
    use world_core::real_magic::Event;
    let alive = state.health.hp > 0;
    if let (Some(cast), Some(ticks)) = (state.real_magic.cast(), state.real_cast_ticks()) {
        return real_cue(state.real_magic, alive, playing).map(|cue| Cue {
            phase: (f32::from(cast.elapsed) / f32::from(ticks)).min(1.),
            ..cue
        });
    }
    let Some(age) = landed_age(state) else {
        return real_cue(state.real_magic, alive, playing);
    };
    let kind = match state.real_magic.event() {
        Event::Healed => Kind::Healing,
        Event::Hit => Kind::StoneImpact,
        _ => return None,
    };
    (playing && alive && age < 30).then_some(Cue {
        kind,
        phase: age as f32 / 30.,
    })
}
/// [`cast_host_age`] by the spell's real landing.
pub fn cast_age_now(state: &State) -> Option<f32> {
    match landed_age(state) {
        Some(age) => Some(age as f32),
        None => cast_host_age(state.real_magic),
    }
}

/// Saved producer age for the already-owned family body routines. Never infer
/// an elapsed age after recast expiry or an interrupted cast.
pub fn cast_host_age(real: world_core::real_magic::State) -> Option<f32> {
    if let Some(cast) = real.cast() {
        return Some(f32::from(cast.elapsed));
    }
    if !matches!(
        real.event(),
        world_core::real_magic::Event::Pending
            | world_core::real_magic::Event::Healed
            | world_core::real_magic::Event::Hit
            | world_core::real_magic::Event::Fizzled
    ) {
        return None;
    }
    let spell = real.spell()?;
    let definition = real.definition(spell);
    let post = definition
        .recast_ticks
        .checked_sub(definition.casting_ticks)?;
    let remaining = real.remaining(spell);
    (remaining > 0 && remaining <= post).then(|| f32::from(post - remaining))
}

/// Reuse the existing authored gesture until an owned casting clip is calibrated.
/// The host phase drives the pose, including exact paused/save-load presentation.
/// `ticks` is how long the cast takes in all (`None`: as its definition says).
pub fn casting_pose(
    legacy: Magic,
    real: world_core::real_magic::State,
    ticks: Option<u16>,
) -> Option<u16> {
    real.cast()
        .map(|cast| {
            let whole = ticks.unwrap_or(real.definition(cast.spell).casting_ticks);
            (cast.elapsed * 30 / whole.max(1)).min(30)
        })
        .or_else(|| legacy.casting.map(|n| n * 30 / legacy.spell.duration()))
}

fn mesh(color: [f32; 3]) -> MeshData {
    let mut mesh = MeshData::new();
    let mut triangle = |a: Vec3, b: Vec3, c: Vec3| {
        mesh.push_triangle(
            a.to_array(),
            b.to_array(),
            c.to_array(),
            (b - a).cross(c - a).normalize().to_array(),
            color,
        );
    };
    let point = |angle: f32, r: f32| Vec3::new(angle.cos() * r, 0.12, angle.sin() * r);
    for i in 0..32 {
        let a = i as f32 * std::f32::consts::TAU / 32.;
        let b = (i + 1) as f32 * std::f32::consts::TAU / 32.;
        let [ai, ao, bi, bo] = [
            point(a, 0.54),
            point(a, 0.60),
            point(b, 0.54),
            point(b, 0.60),
        ];
        triangle(ai, bo, ao);
        triangle(ai, bi, bo);
    }
    for i in 0..4 {
        let a = i as f32 * std::f32::consts::FRAC_PI_2;
        let center = Vec3::new(a.cos() * 0.56, 0.75, a.sin() * 0.56);
        let p = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z].map(|p| center + p * 0.075);
        let top = center + Vec3::Y * 0.13;
        let bottom = center - Vec3::Y * 0.13;
        for i in 0..4 {
            triangle(top, p[(i + 1) % 4], p[i]);
            triangle(bottom, p[i], p[(i + 1) % 4]);
        }
    }
    mesh
}
/// Generic casts remain available while separately owned accepted results
/// play their complete schedules; neither renderer pool borrows the other.
pub struct Effects {
    generic: GenericEffects,
    owned_actions: Option<owned::Owned>,
    retiring_voices: Vec<voices::Voices>,
    blocked_voices: Option<voices::Voices>,
    pending_fresh_owned: Option<owned::Owned>,
    restore_reset_pending: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnedRestoreStatus {
    Ready,
    PendingAudioRetirement,
}
impl std::ops::Deref for Effects {
    type Target = GenericEffects;
    fn deref(&self) -> &Self::Target {
        &self.generic
    }
}
impl std::ops::DerefMut for Effects {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.generic
    }
}
impl Effects {
    /// Call exactly once for a new host epoch, then poll while Host remains
    /// held. An older undrained voice backlog can delay CPU retirement; the
    /// pending latch guarantees Ready is never returned with that old CPU.
    pub(crate) fn reset_owned_for_restore(
        &mut self,
        audio: Option<&crate::music::Bgm>,
    ) -> OwnedRestoreStatus {
        self.restore_reset_pending = true;
        self.poll_owned_restore(audio)
    }
    pub(crate) fn poll_owned_restore(
        &mut self,
        audio: Option<&crate::music::Bgm>,
    ) -> OwnedRestoreStatus {
        self.service_retiring_voices(audio);
        if self.blocked_voices.is_some() || !self.retiring_voices.is_empty() {
            return OwnedRestoreStatus::PendingAudioRetirement;
        }
        if std::mem::take(&mut self.restore_reset_pending) {
            if let Some(old) = self.owned_actions.take() {
                let (fresh, mut voices) = old.into_fresh_for_restore();
                if !voices.retire_for_restore(audio) {
                    // The older backlog is empty at this point. Keep the
                    // current voice ownership until retirement completes.
                    self.retiring_voices.push(voices);
                    self.pending_fresh_owned = Some(fresh);
                    return OwnedRestoreStatus::PendingAudioRetirement;
                }
                self.owned_actions = Some(fresh);
            }
        }
        OwnedRestoreStatus::Ready
    }
    fn service_retiring_voices(&mut self, audio: Option<&crate::music::Bgm>) {
        self.retiring_voices
            .retain_mut(|voices| !voices.retire_for_restore(audio));
        if let Some(voices) = &mut self.blocked_voices {
            if voices.retire_for_restore(audio) {
                self.blocked_voices = None;
            }
        }
        if self.blocked_voices.is_some() && self.retiring_voices.len() < 128 {
            self.retiring_voices
                .push(self.blocked_voices.take().unwrap());
        }
        if self.blocked_voices.is_none()
            && self.retiring_voices.is_empty()
            && self.owned_actions.is_none()
        {
            self.owned_actions = self.pending_fresh_owned.take();
        }
    }
    pub(crate) fn capture_owned_fire(
        &self,
        state: &State,
        poses: &[ActorPose],
    ) -> Result<Option<Vec<u8>>, String> {
        match &self.owned_actions {
            Some(owned) => owned.capture_fire(state, poses),
            None => Ok(None),
        }
    }
    pub(crate) fn begin_owned_fire_voice_capture(
        &self,
        audio: &crate::music::Bgm,
    ) -> Result<Option<voices::FireCapture>, String> {
        self.owned_actions
            .as_ref()
            .ok_or("owned Fire cache unavailable")?
            .voices
            .begin_fire_checkpoint(audio)
    }
    pub(crate) fn capture_owned_fire_fenced(
        &self,
        state: &State,
        poses: &[ActorPose],
        voices: &voices::CapturedFireVoices,
    ) -> Result<Option<Vec<u8>>, String> {
        self.owned_actions
            .as_ref()
            .ok_or("owned Fire cache unavailable")?
            .capture_fire_fenced(state, poses, Some(voices))
    }
    pub(crate) fn stage_owned_fire_fenced(
        &self,
        bytes: &[u8],
        state: &State,
        poses: &[ActorPose],
        voices: &voices::CapturedFireVoices,
    ) -> Result<PendingFire, String> {
        self.owned_actions
            .as_ref()
            .ok_or("owned Fire cache unavailable")?
            .stage_fire_restore_fenced(bytes, state, poses, Some(voices))
    }
    pub(crate) fn stage_owned_fire_voices(
        &self,
        voices: voices::CapturedFireVoices,
        audio: &crate::music::Bgm,
    ) -> Result<voices::FireVoiceStage, String> {
        let owned = self
            .owned_actions
            .as_ref()
            .ok_or("owned Fire cache unavailable")?;
        voices.stage(&owned.cache, audio)
    }
    pub(crate) fn stage_owned_fire(
        &self,
        bytes: &[u8],
        state: &State,
        poses: &[ActorPose],
    ) -> Result<PendingFire, String> {
        self.owned_actions
            .as_ref()
            .ok_or("owned Fire cache unavailable")?
            .stage_fire_restore(bytes, state, poses)
    }
    pub(crate) fn publish_owned_fire(&mut self, pending: PendingFire) {
        self.owned_actions = Some(pending.publish());
    }
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Self {
            generic: GenericEffects::new(device, queue, format),
            owned_actions: owned::Owned::load(),
            retiring_voices: Vec::new(),
            blocked_voices: None,
            pending_fresh_owned: None,
            restore_reset_pending: false,
        }
    }
    /// When the result of `e`'s action shows, in ticks after the host's
    /// (`crate::result_hold`); `None` without the action's own routine.
    pub fn result_delay(
        &self,
        state: &State,
        e: &world_core::battle::Entry,
        poses: &[ActorPose],
    ) -> Option<u16> {
        self.owned_actions.as_ref()?.result_delay(state, e, poses)
    }
    pub fn has_owned_action_cache(&self) -> bool {
        self.owned_actions.is_some()
    }
    /// One scheduler of a synthesis's crystal effect on the player
    /// (`asset_cache::action_effects::synthesis`).
    pub fn present_synthesis(&mut self, action: u16, tick: u64) {
        if let Some(owned) = self.owned_actions.as_mut() {
            owned.present_ability(
                asset_cache::action_effects::SYNTHESIS_CATEGORY,
                action,
                tick,
                None,
            );
        }
    }
    /// The lengths of a synthesis's work and result schedulers for the
    /// player's body, when the cache holds both.
    pub fn synthesis_lengths(
        &self,
        request: crate::synth_show::Request,
        poses: &[ActorPose],
    ) -> Option<(u16, u16)> {
        self.owned_actions
            .as_ref()?
            .synthesis_lengths(request, poses)
    }
    /// Ends a synthesis's effects still running (a show cut short).
    pub fn stop_synthesis(&mut self) {
        if let Some(owned) = self.owned_actions.as_mut() {
            owned.stop_show(asset_cache::action_effects::SYNTHESIS_CATEGORY);
        }
    }
    /// A Trust call's own cast effects on the player
    /// (`asset_cache::action_effects::trust_cast`): the start as the call
    /// begins; as it ends the start's effects stop and, when the call was
    /// completed, the finish plays.
    /// A used scroll's light on the player (nothing without its entry).
    pub fn present_scroll(
        &mut self,
        scroll: asset_cache::action_effects::item_use::Scroll,
        tick: u64,
        poses: &[ActorPose],
    ) {
        use asset_cache::action_effects::ITEM_USE_CATEGORY;
        if let Some(owned) = self.owned_actions.as_mut() {
            if owned.has_show(ITEM_USE_CATEGORY, scroll as u16, poses) {
                owned.present_ability(ITEM_USE_CATEGORY, scroll as u16, tick, None);
            }
        }
    }
    /// Ends a scroll's light still running (another scroll is read).
    pub fn stop_scroll(&mut self) {
        if let Some(owned) = self.owned_actions.as_mut() {
            owned.stop_show(asset_cache::action_effects::ITEM_USE_CATEGORY);
        }
    }
    pub fn present_trust_cast(
        &mut self,
        stage: Option<asset_cache::action_effects::trust_cast::Stage>,
        tick: u64,
        poses: &[ActorPose],
    ) {
        use asset_cache::action_effects::{trust_cast::Stage, TRUST_CAST_CATEGORY};
        let Some(owned) = self.owned_actions.as_mut() else {
            return;
        };
        if stage != Some(Stage::Start) {
            owned.stop_show(TRUST_CAST_CATEGORY);
        }
        if let Some(stage) = stage {
            if owned.has_show(TRUST_CAST_CATEGORY, stage as u16, poses) {
                owned.present_ability(TRUST_CAST_CATEGORY, stage as u16, tick, None);
            }
        }
    }
    /// re711: accepted job-ability uses present their owned effects.
    pub fn present_abilities(&mut self, uses: Vec<crate::play::AbilityUse>) {
        if let Some(owned) = self.owned_actions.as_mut() {
            for u in uses {
                // re748: a row keyed to the actor's body bank presents as
                // category 3; every other row as category 6 (its client id).
                // re753: the use carries its (weapon variant) key.
                let (category, action) = u.key;
                owned.present_ability(category, action, u.tick, u.target);
            }
        }
    }
    pub fn prepare_actor_holds(&mut self, state: &State, playing: bool, poses: &[ActorPose]) {
        if let Some(owned) = self.owned_actions.as_mut() {
            owned.prepare(state, playing, poses);
        }
    }
    #[cfg(test)]
    pub(crate) fn take_native_reactions(&mut self, tick: u64) -> Vec<owned::NativeReactionEvent> {
        self.owned_actions
            .as_mut()
            .map_or_else(Vec::new, |o| o.take_native_reactions(tick))
    }
    /// re708: field play's owned reactions (`Owned::take_field_reactions`).
    pub(crate) fn take_field_reactions(
        &mut self,
        tick: u64,
        front: &dyn Fn(ActorId, ActorId) -> Option<f32>,
    ) -> Vec<owned::NativeReactionEvent> {
        self.owned_actions
            .as_mut()
            .map_or_else(Vec::new, |o| o.take_field_reactions(tick, front))
    }
    /// The owned actions' op 0x5E knockbacks due by `tick`.
    pub(crate) fn take_knockbacks(&mut self, tick: u64) -> Vec<owned::KnockbackEvent> {
        self.owned_actions
            .as_mut()
            .map_or_else(Vec::new, |o| o.take_knockbacks(tick))
    }
    /// re714: the owned actions' op 0x05 body clips due by `tick`.
    pub(crate) fn take_action_motions(&mut self, tick: u64) -> Vec<owned::MotionEvent> {
        self.owned_actions
            .as_mut()
            .map_or_else(Vec::new, |o| o.take_motions(tick))
    }
    pub(crate) fn take_authored_weapon_events(
        &mut self,
        tick: u64,
    ) -> Vec<owned::AuthoredWeaponEvent> {
        self.owned_actions
            .as_mut()
            .map_or_else(Vec::new, |o| o.take_authored_weapon_events(tick))
    }
    pub fn actor_hold_count(&self, id: ActorId, generation: u64) -> u32 {
        self.owned_actions
            .as_ref()
            .map_or(0, |o| o.hold_count(id, generation))
    }
    pub(crate) fn prepare_fire(&mut self, state: &State, playing: bool, poses: &[ActorPose]) {
        if let Some(owned) = &mut self.owned_actions {
            owned.prepare_fire(state, playing, poses);
        }
    }
    /// Reconcile completed audio at the same held Host tick. The caller must
    /// submit a replacement frame before retrying a failed capture census.
    pub(crate) fn reconcile_fire_capture_audio(
        &mut self,
        state: &State,
        eye: Vec3,
        audio: &crate::music::Bgm,
    ) -> Result<(), String> {
        self.owned_actions
            .as_mut()
            .ok_or("owned Fire cache unavailable")?
            .reconcile_audio_capture(state, eye, audio)
    }
    pub(crate) fn fire_body_color(
        &self,
        id: ActorId,
        generation: u64,
    ) -> Option<renderer::mesh::actor_color::FireBodyColor> {
        self.owned_actions.as_ref()?.fire_body_color(id, generation)
    }
    /// The point lights of the owned action effects' light particles
    /// ([`owned::Owned::point_lights`]).
    pub fn point_lights(&self, out: &mut viewer::particle_lights::ParticleLights) {
        if let Some(owned) = &self.owned_actions {
            owned.point_lights(out);
        }
    }
    /// Present the retained frame while host/audio transactions are held.
    /// This never services ownership, voices, callbacks or particle clocks.
    pub(crate) fn render_frozen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &State,
        eye: Vec3,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let mut out = Vec::new();
        let covered = self.owned_actions.as_ref().is_some_and(|owned| {
            if state.real_magic.cast().is_some() {
                owned.covers_cast()
            } else {
                owned.covers_result()
            }
        });
        if !covered {
            if let Some(renderer) = self.generic.update(state, true, eye) {
                out.push(renderer);
            }
        }
        if let Some(owned) = self.owned_actions.as_mut() {
            out.extend(owned.render_frozen(device, queue, format, eye)?);
        }
        Ok(out)
    }
    /// Without a camera or day (tests and capture tools).
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn update_all(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &State,
        playing: bool,
        eye: Vec3,
        poses: &[ActorPose],
        audio: Option<&crate::music::Bgm>,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let mut flashes = Vec::new();
        self.update_all_with_view(
            device,
            queue,
            format,
            state,
            playing,
            eye,
            None,
            &mut flashes,
            poses,
            audio,
        )
    }
    /// [`Self::update_all`] with the frame's camera and day (`view`,
    /// [`particle_view`]); the owned effects' update-0x60 screen flashes are
    /// added to `flashes`.
    #[allow(clippy::too_many_arguments)]
    pub fn update_all_with_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &State,
        playing: bool,
        eye: Vec3,
        view: Option<asset_cache::original_emote_particle::ops_j::PathView>,
        flashes: &mut Vec<asset_cache::original_emote_particle::weather::ScreenFlash>,
        poses: &[ActorPose],
        audio: Option<&crate::music::Bgm>,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        self.service_retiring_voices(audio);
        let owned_active = self
            .owned_actions
            .as_mut()
            .is_some_and(|o| o.prepare(state, playing, poses));
        let mut out = Vec::new();
        // An accepted owned result replaces the generic impact collapse.
        // Generic casts remain until this caster has a linked owned schedule.
        // A result's tail never counts as cast-start coverage.
        let owned_cast = self.owned_actions.as_ref().is_some_and(|o| o.covers_cast());
        if if state.real_magic.cast().is_some() {
            !owned_cast
        } else {
            !owned_active
        } {
            if let Some(renderer) = self.generic.update(state, playing, eye) {
                out.push(renderer);
            }
        }
        if let Some(owned) = self.owned_actions.as_mut() {
            out.extend(owned.update_with_view(
                device, queue, format, state, playing, eye, view, flashes, poses, audio,
            )?);
        }
        Ok(out)
    }
}

pub struct GenericEffects {
    cast: MeshRenderer,
    heal: MeshRenderer,
    spark: MeshRenderer,
    stone: MeshRenderer,
    stone_impact: MeshRenderer,
    cure: Option<OwnedCure>,
    owned_stone: Option<OwnedStone>,
}
struct OwnedVisual {
    renderer: MeshRenderer,
    facing: Option<engine::world_effect::Billboard>,
    tint: [f32; 4],
}
struct OwnedCure {
    casting: OwnedVisual,
    healing: OwnedVisual,
}
struct OwnedStone {
    casting: OwnedVisual,
    impact: OwnedVisual,
}
impl OwnedVisual {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layer: engine::world_effect::WorldEffectLayer,
    ) -> Result<Self, String> {
        let mut renderer = MeshRenderer::new_with_cull(device, format, None);
        renderer.upload_dynamic(device, queue, &layer.mesh);
        renderer.attach_surface_with_opacity(
            device,
            queue,
            &layer.mesh,
            &layer.surface,
            &layer.opacity,
        )?;
        renderer.set_surface_blend(crate::world_effect::surface_blend(layer.blend));
        renderer.set_surface_parameters(layer.tint, [0.; 2])?;
        renderer.set_unlit(layer.unlit);
        renderer.set_fog_enabled(layer.fog);
        log::info!(
            "cached owned spell geometry installed: {:?}; {:?}; explicit authored phase/attachment/facing, source lifecycle unassigned",
            renderer.upload_stats(),
            renderer.surface_stats()
        );
        Ok(Self {
            renderer,
            facing: layer.billboard,
            tint: layer.tint,
        })
    }
    fn update(&mut self, cue: Cue, position: Vec3, eye: Vec3) -> Result<&mut MeshRenderer, String> {
        // Saved host phase supplies all animation; no incremental local clock
        // or remembered impact survives interruption/load/travel.
        let (size, height, alpha) = match cue.kind {
            Kind::Casting => (
                0.25 + cue.phase * 0.2,
                1.35 + cue.phase * 0.2,
                0.45 + cue.phase * 0.55,
            ),
            Kind::Healing => (
                0.75 + cue.phase * 0.55,
                1.05 + cue.phase * 0.35,
                1. - cue.phase,
            ),
            Kind::StoneCasting => (
                0.35 + cue.phase * 0.25,
                1.25 + cue.phase * 0.15,
                0.45 + cue.phase * 0.55,
            ),
            // Keep the narrow owned rock mesh clear of the target's body.
            Kind::StoneImpact => (
                0.85 + cue.phase * 0.55,
                1.75 + cue.phase * 0.35,
                1. - cue.phase,
            ),
            _ => return Err("unsupported owned spell phase".into()),
        };
        let anchor = position + Vec3::Y * height;
        let facing = if let Some(facing) = self.facing {
            facing.model(eye - anchor)?
        } else {
            Mat4::from_rotation_y(cue.phase * std::f32::consts::TAU)
        };
        self.renderer.set_model(
            Mat4::from_translation(anchor) * facing * Mat4::from_scale(Vec3::splat(size)),
        );
        let mut tint = self.tint;
        tint[3] *= alpha;
        self.renderer.set_surface_parameters(tint, [0.; 2])?;
        Ok(&mut self.renderer)
    }
}
impl GenericEffects {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let mut cast = MeshRenderer::new_with_cull(device, format, None);
        let mut heal = MeshRenderer::new_with_cull(device, format, None);
        cast.set_unlit(true);
        heal.set_unlit(true);
        cast.upload(device, queue, &mesh([0.25, 0.65, 1.]));
        heal.upload(device, queue, &mesh([0.25, 1., 0.5]));
        let mut spark = MeshRenderer::new_with_cull(device, format, None);
        spark.set_unlit(true);
        spark.upload(device, queue, &mesh([1., 0.65, 0.15]));
        let mut stone = MeshRenderer::new_with_cull(device, format, None);
        stone.set_unlit(true);
        stone.upload(device, queue, &mesh([0.8, 0.45, 0.18]));
        let mut impact_mesh = mesh([0.8, 0.45, 0.18]);
        // Lift only the crystal clusters above the target's torso; the ground
        // ring remains at its feet. This keeps melee actors from hiding impact.
        for vertex in &mut impact_mesh.vertices {
            if vertex.position[1] > 0.2 {
                vertex.position[1] += 1.6;
            }
        }
        let mut stone_impact = MeshRenderer::new_with_cull(device, format, None);
        stone_impact.set_unlit(true);
        stone_impact.upload(device, queue, &impact_mesh);
        Self {
            cast,
            heal,
            spark,
            stone,
            stone_impact,
            cure: None,
            owned_stone: None,
        }
    }
    pub fn install_cure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        cure: engine::spell_effect::CureVisuals,
    ) -> Result<(), String> {
        cure.validate()?;
        self.cure = Some(OwnedCure {
            casting: OwnedVisual::new(device, queue, format, cure.casting)?,
            healing: OwnedVisual::new(device, queue, format, cure.healing)?,
        });
        Ok(())
    }
    pub fn has_owned_cure(&self) -> bool {
        self.cure.is_some()
    }
    pub fn install_stone(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        stone: engine::spell_effect::StoneVisuals,
    ) -> Result<(), String> {
        stone.validate()?;
        self.owned_stone = Some(OwnedStone {
            casting: OwnedVisual::new(device, queue, format, stone.casting)?,
            impact: OwnedVisual::new(device, queue, format, stone.impact)?,
        });
        Ok(())
    }
    pub fn has_owned_stone(&self) -> bool {
        self.owned_stone.is_some()
    }
    pub fn update(&mut self, state: &State, playing: bool, eye: Vec3) -> Option<&mut MeshRenderer> {
        let remaining = state.career.benediction_cooldown();
        let recast = world_core::job_content::BENEDICTION_RECAST;
        let real = real_cue_now(state, playing);
        if let Some(cue) = real.filter(|cue| matches!(cue.kind, Kind::Casting | Kind::Healing)) {
            if let Some(cure) = &mut self.cure {
                let plane = if cue.kind == Kind::Casting {
                    &mut cure.casting
                } else {
                    &mut cure.healing
                };
                return match plane.update(
                    cue,
                    if cue.kind == Kind::Healing {
                        state
                            .friendly_position(state.real_magic.friend())
                            .unwrap_or(state.player.position)
                    } else {
                        state.player.position
                    },
                    eye,
                ) {
                    Ok(renderer) => Some(renderer),
                    Err(error) => {
                        log::error!("owned Cure presentation: {error}");
                        None
                    }
                };
            }
        }
        if let Some(cue) =
            real.filter(|cue| matches!(cue.kind, Kind::StoneCasting | Kind::StoneImpact))
        {
            if let Some(stone) = &mut self.owned_stone {
                let (visual, center) = if cue.kind == Kind::StoneCasting {
                    (&mut stone.casting, state.player.position)
                } else {
                    let id = state.real_magic.target()?.npc_id();
                    (
                        &mut stone.impact,
                        state.npcs.iter().find(|npc| npc.id == id)?.position,
                    )
                };
                return match visual.update(cue, center, eye) {
                    Ok(renderer) => Some(renderer),
                    Err(error) => {
                        log::error!("owned Stone presentation: {error}");
                        None
                    }
                };
            }
        }
        let cue = if let Some(real) = real {
            real
        } else if playing && state.health.hp > 0 && remaining > recast - 30 {
            Cue {
                kind: Kind::Healing,
                phase: (recast - remaining) as f32 / 30.,
            }
        } else {
            cue(state.magic, state.health.hp > 0, playing)?
        };
        let (renderer, radius, height, spin) = match cue.kind {
            Kind::Casting => (
                &mut self.cast,
                0.85 + 0.15 * (cue.phase * std::f32::consts::TAU * 2.).sin(),
                0.,
                cue.phase * std::f32::consts::TAU,
            ),
            Kind::SparkCasting => (
                &mut self.spark,
                0.7 + cue.phase * 0.25,
                0.,
                cue.phase * std::f32::consts::TAU * 2.,
            ),
            Kind::StoneCasting => (
                &mut self.stone,
                0.7 + cue.phase * 0.25,
                0.,
                cue.phase * std::f32::consts::TAU * 2.,
            ),
            Kind::StoneImpact => (
                &mut self.stone_impact,
                0.85 + cue.phase,
                0.3 + cue.phase,
                cue.phase * std::f32::consts::TAU,
            ),
            Kind::SparkImpact => (
                &mut self.spark,
                0.5 + cue.phase,
                0.3 + cue.phase,
                cue.phase * std::f32::consts::TAU,
            ),
            Kind::Healing => (
                &mut self.heal,
                0.75 + cue.phase * 0.7,
                cue.phase * 0.9,
                cue.phase * std::f32::consts::PI,
            ),
        };
        let center = if cue.kind == Kind::StoneImpact {
            let id = state.real_magic.target()?.npc_id();
            state.npcs.iter().find(|npc| npc.id == id)?.position
        } else if cue.kind == Kind::Healing {
            state.friendly_position(state.real_magic.friend())?
        } else if cue.kind == Kind::SparkImpact {
            let id = state.magic.target?.npc_id();
            state.npcs.iter().find(|npc| npc.id == id)?.position
        } else {
            state.player.position
        };
        renderer.set_model(Mat4::from_scale_rotation_translation(
            Vec3::splat(radius),
            Quat::from_rotation_y(spin),
            center + Vec3::Y * height,
        ));
        Some(renderer)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owned_cure_cache_composites_follow_saved_host_phase_and_clean_up() {
        let Some(path) = std::env::var_os("FFXI_CURE_PROOF_BUNDLE") else {
            return;
        };
        let out = std::path::PathBuf::from(
            std::env::var_os("FFXI_CURE_PROOF_OUTPUT").expect("new private output required"),
        );
        std::fs::create_dir(&out).unwrap();
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path)).unwrap();
        let cure = bundle
            .cure_visuals
            .clone()
            .expect("owned Cure cache required");
        let gpu = renderer::Headless::new().expect("GPU required for owned Cure proof");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(
                gpu.adapter_info.name.contains(&name),
                "{:?}",
                gpu.adapter_info
            );
        }
        println!("CURE GPU {:?}", gpu.adapter_info);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut effects = Effects::new(&gpu.device, &gpu.queue, format);
        effects
            .install_cure(&gpu.device, &gpu.queue, format, cure)
            .unwrap();
        assert!(effects.has_owned_cure());
        let resident = |effects: &Effects| {
            let cure = effects.cure.as_ref().unwrap();
            [&cure.casting, &cure.healing].map(|p| {
                let m = p.renderer.upload_stats();
                let s = p.renderer.surface_stats().unwrap();
                (
                    m.uploaded_vertices,
                    m.vertex_bytes,
                    m.index_bytes,
                    s.texel_bytes,
                )
            })
        };
        let initial = resident(&effects);
        let (mesh, surface) = bundle.visual.as_ref().unwrap();
        let mut world = MeshRenderer::new(&gpu.device, format);
        world.upload_dynamic(&gpu.device, &gpu.queue, mesh);
        world
            .attach_surface(&gpu.device, &gpu.queue, mesh, surface)
            .unwrap();
        let play = crate::play::PlayState::new(&bundle.terrain).unwrap();
        let mut state = (*play).clone();
        state.career =
            world_core::jobs::Career::start_real_cast(world_core::jobs::Job::WhiteMage).unwrap();
        state
            .career
            .learn(
                world_core::jobs::SpellId::new(1).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            )
            .unwrap();
        state.magic.mana = 40;
        state.health.hp = 70;
        assert!(state
            .real_magic
            .begin(
                world_core::spellbook::Spell::Cure,
                None,
                state.career,
                &mut state.magic.mana
            )
            .unwrap());
        let duration = world_core::spellbook::Spell::Cure
            .definition()
            .casting_ticks;
        for _ in 0..duration / 2 {
            state.real_magic.advance_tick().unwrap();
        }
        let saved = state.real_magic.encode().unwrap();
        let magic = state.magic;
        let health = state.health;
        let center = state.player.position + Vec3::Y * 1.25;
        let difference = |a: &renderer::OffscreenFrame, b: &renderer::OffscreenFrame| {
            (0..a.height)
                .flat_map(|y| (0..a.width).map(move |x| (x, y)))
                .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
                .count()
        };
        for (view, offset) in [
            ("front", Vec3::new(0., 1., 5.)),
            ("east", Vec3::new(5., 1., 0.)),
            ("back", Vec3::new(0., 1., -5.)),
            ("west", Vec3::new(-5., 1., 0.)),
        ] {
            let eye = center + offset;
            let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 1000.)
                * Mat4::look_at_rh(eye, center, Vec3::Y);
            assert!(effects.update(&state, false, eye).is_none());
            let base = world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 960, 540);
            base.write_png(&out.join(format!("{view}-base.png")))
                .unwrap();
            let effect = effects.update(&state, true, eye).unwrap();
            let cast = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (960, 540),
                effect,
            );
            let changed = difference(&base, &cast);
            assert!(changed > 100, "owned Cure cast invisible {view}: {changed}");
            cast.write_png(&out.join(format!("{view}-casting.png")))
                .unwrap();
            state.real_magic = world_core::real_magic::State::decode(&saved).unwrap();
            for _ in 0..8 {
                let effect = effects.update(&state, true, eye).unwrap();
                let repeat = world.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    eye,
                    (960, 540),
                    effect,
                );
                assert_eq!(cast.pixels, repeat.pixels, "paused/restored Cure differs");
            }
            assert!(state.real_magic.interrupt());
            assert!(effects.update(&state, true, eye).is_none());
            let interrupted = world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 960, 540);
            assert_eq!(interrupted.pixels, base.pixels);
            state.real_magic = world_core::real_magic::State::decode(&saved).unwrap();
            for _ in duration / 2..duration {
                state.real_magic.advance_tick().unwrap();
            }
            state.real_magic.resolve(true).unwrap();
            let effect = effects.update(&state, true, eye).unwrap();
            let heal = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (960, 540),
                effect,
            );
            let healing = difference(&base, &heal);
            assert!(healing > 100, "owned Cure heal invisible {view}: {healing}");
            heal.write_png(&out.join(format!("{view}-healing.png")))
                .unwrap();
            let completed = state.real_magic.encode().unwrap();
            state.real_magic = world_core::real_magic::State::decode(&completed).unwrap();
            let restored = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (960, 540),
                effects.update(&state, true, eye).unwrap(),
            );
            assert_eq!(restored.pixels, heal.pixels);
            state.health.hp = 0;
            assert!(effects.update(&state, true, eye).is_none());
            state.health = health;
            for _ in 0..30 {
                state.real_magic.advance_tick().unwrap();
            }
            assert!(effects.update(&state, true, eye).is_none());
            assert_eq!(state.magic, magic);
            assert_eq!(state.health, health);
            println!(
                "CURE VIEW {view} cast_changed={changed} healing_changed={healing}; eight frozen/restored frames exact; interruption/downed/30tick expiry clear; resources unchanged"
            );
            state.real_magic = world_core::real_magic::State::decode(&saved).unwrap();
        }
        assert_eq!(initial, resident(&effects));
        println!(
            "PASS production Effects owned Cure; resident={initial:?}; saved host phase only, authored mapping/attachment/facing, no source effect VM"
        );
    }
    #[test]
    fn owned_stone_cache_composites_follow_saved_host_phase_and_clean_up() {
        let Some(path) = std::env::var_os("FFXI_STONE_PROOF_BUNDLE") else {
            return;
        };
        let out = std::path::PathBuf::from(
            std::env::var_os("FFXI_STONE_PROOF_OUTPUT").expect("new private output required"),
        );
        std::fs::create_dir(&out).unwrap();
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path)).unwrap();
        let stone = bundle
            .stone_visuals
            .clone()
            .expect("owned Stone cache required");
        let gpu = renderer::Headless::new().expect("GPU required for owned Stone proof");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(
                gpu.adapter_info.name.contains(&name),
                "{:?}",
                gpu.adapter_info
            );
        }
        println!("STONE GPU {:?}", gpu.adapter_info);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut effects = Effects::new(&gpu.device, &gpu.queue, format);
        effects
            .install_stone(&gpu.device, &gpu.queue, format, stone)
            .unwrap();
        assert!(effects.has_owned_stone());
        let resident = |effects: &Effects| {
            let stone = effects.owned_stone.as_ref().unwrap();
            [&stone.casting, &stone.impact].map(|p| {
                let m = p.renderer.upload_stats();
                let s = p.renderer.surface_stats().unwrap();
                (
                    m.uploaded_vertices,
                    m.vertex_bytes,
                    m.index_bytes,
                    s.texel_bytes,
                )
            })
        };
        let initial = resident(&effects);
        let (mesh, surface) = bundle.visual.as_ref().unwrap();
        let mut world = MeshRenderer::new(&gpu.device, format);
        world.upload_dynamic(&gpu.device, &gpu.queue, mesh);
        world
            .attach_surface(&gpu.device, &gpu.queue, mesh, surface)
            .unwrap();
        let play = crate::play::PlayState::new(&bundle.terrain).unwrap();
        let mut state = (*play).clone();
        state.career =
            world_core::jobs::Career::start_real_cast(world_core::jobs::Job::BlackMage).unwrap();
        state
            .career
            .learn(
                world_core::jobs::SpellId::new(159).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            )
            .unwrap();
        let target = world_core::practice::Opponent::Scout.npc_id();
        state
            .npcs
            .iter_mut()
            .find(|npc| npc.id == target)
            .unwrap()
            .position = state.player.position + Vec3::X * 0.75;
        // Include the actual cached Hume target, so scene-only visibility
        // cannot conceal an impact buried inside its body.
        let actor = crate::avatar::Playback::new(bundle.character);
        let actor_mesh = actor.mesh().unwrap();
        let mut target_renderer = MeshRenderer::new(&gpu.device, format);
        target_renderer.upload_dynamic(&gpu.device, &gpu.queue, &actor_mesh);
        target_renderer
            .attach_surface(
                &gpu.device,
                &gpu.queue,
                &actor_mesh,
                &actor.surface().unwrap(),
            )
            .unwrap();
        target_renderer.set_model(crate::play::npc_model(
            &play,
            state.npcs.iter().find(|npc| npc.id == target).unwrap(),
        ));
        fn frame(
            gpu: &renderer::Headless,
            world: &mut MeshRenderer,
            target: &mut MeshRenderer,
            effect: Option<&mut MeshRenderer>,
            vp: Mat4,
            eye: Vec3,
        ) -> renderer::OffscreenFrame {
            let mut actors = vec![target];
            if let Some(effect) = effect {
                actors.push(effect);
            }
            world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (960, 540),
                &mut actors,
                None,
            )
        }
        state.magic.mana = 40;
        state.health.hp = 70;
        assert!(state
            .real_magic
            .begin(
                world_core::spellbook::Spell::Stone,
                Some(world_core::practice::Opponent::Scout),
                state.career,
                &mut state.magic.mana
            )
            .unwrap());
        let duration = world_core::spellbook::Spell::Stone
            .definition()
            .casting_ticks;
        for _ in 0..duration / 2 {
            state.real_magic.advance_tick().unwrap();
        }
        let saved = state.real_magic.encode().unwrap();
        let magic = state.magic;
        let health = state.health;
        let center = state.player.position + Vec3::Y * 1.25;
        let difference = |a: &renderer::OffscreenFrame, b: &renderer::OffscreenFrame| {
            (0..a.height)
                .flat_map(|y| (0..a.width).map(move |x| (x, y)))
                .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
                .count()
        };
        for (view, offset) in [
            ("front", Vec3::new(0., 1., 5.)),
            ("east", Vec3::new(5., 1., 0.)),
            ("back", Vec3::new(0., 1., -5.)),
            ("west", Vec3::new(-5., 1., 0.)),
        ] {
            let eye = center + offset;
            let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 1000.)
                * Mat4::look_at_rh(eye, center, Vec3::Y);
            assert!(effects.update(&state, false, eye).is_none());
            let base = frame(&gpu, &mut world, &mut target_renderer, None, vp, eye);
            base.write_png(&out.join(format!("{view}-base.png")))
                .unwrap();
            let effect = effects.update(&state, true, eye).unwrap();
            let cast = frame(
                &gpu,
                &mut world,
                &mut target_renderer,
                Some(effect),
                vp,
                eye,
            );
            let changed = difference(&base, &cast);
            assert!(
                changed > 100,
                "owned Stone cast invisible {view}: {changed}"
            );
            cast.write_png(&out.join(format!("{view}-casting.png")))
                .unwrap();
            state.real_magic = world_core::real_magic::State::decode(&saved).unwrap();
            for _ in 0..8 {
                let effect = effects.update(&state, true, eye).unwrap();
                let repeat = frame(
                    &gpu,
                    &mut world,
                    &mut target_renderer,
                    Some(effect),
                    vp,
                    eye,
                );
                assert_eq!(cast.pixels, repeat.pixels, "paused/restored Stone differs");
            }
            assert!(state.real_magic.interrupt());
            assert!(effects.update(&state, true, eye).is_none());
            let interrupted = frame(&gpu, &mut world, &mut target_renderer, None, vp, eye);
            assert_eq!(interrupted.pixels, base.pixels);
            state.real_magic = world_core::real_magic::State::decode(&saved).unwrap();
            for _ in duration / 2..duration {
                state.real_magic.advance_tick().unwrap();
            }
            state.real_magic.resolve(true).unwrap();
            let effect = effects.update(&state, true, eye).unwrap();
            let impact = frame(
                &gpu,
                &mut world,
                &mut target_renderer,
                Some(effect),
                vp,
                eye,
            );
            let impact_changed = difference(&base, &impact);
            assert!(
                impact_changed > 100,
                "owned Stone impact invisible {view}: {impact_changed}"
            );
            impact
                .write_png(&out.join(format!("{view}-impact.png")))
                .unwrap();
            let target_index = state.npcs.iter().position(|npc| npc.id == target).unwrap();
            let target_npc = state.npcs.remove(target_index);
            assert!(effects.update(&state, true, eye).is_none());
            state.npcs.insert(target_index, target_npc);
            state.npcs[target_index].position += Vec3::X;
            let moved = frame(
                &gpu,
                &mut world,
                &mut target_renderer,
                Some(effects.update(&state, true, eye).unwrap()),
                vp,
                eye,
            );
            assert!(
                difference(&impact, &moved) > 100,
                "impact must follow the bound target"
            );
            state.npcs[target_index].position -= Vec3::X;
            let completed = state.real_magic.encode().unwrap();
            state.real_magic = world_core::real_magic::State::decode(&completed).unwrap();
            let restored = frame(
                &gpu,
                &mut world,
                &mut target_renderer,
                Some(effects.update(&state, true, eye).unwrap()),
                vp,
                eye,
            );
            assert_eq!(restored.pixels, impact.pixels);
            state.health.hp = 0;
            assert!(effects.update(&state, true, eye).is_none());
            state.health = health;
            for _ in 0..30 {
                state.real_magic.advance_tick().unwrap();
            }
            assert!(effects.update(&state, true, eye).is_none());
            assert_eq!(state.magic, magic);
            assert_eq!(state.health, health);
            println!(
                "STONE VIEW {view} cast_changed={changed} impact_changed={impact_changed}; eight frozen/restored frames exact; interruption/downed/30tick expiry clear; resources unchanged"
            );
            state.real_magic = world_core::real_magic::State::decode(&saved).unwrap();
        }
        assert_eq!(initial, resident(&effects));
        println!(
            "PASS production Effects owned Stone; resident={initial:?}; saved host phase only, authored mapping/attachment/facing, no source effect VM"
        );
    }
    #[test]
    fn real_cues_resume_host_phase_and_expire_without_replaying_outcomes() {
        use world_core::{
            jobs::{Career, Job, SpellId},
            practice::Opponent,
            real_magic::State,
            spellbook::Spell,
        };
        for spell in Spell::ALL {
            let mut career = Career::start_real_cast(if spell == Spell::Cure {
                Job::WhiteMage
            } else {
                Job::BlackMage
            })
            .unwrap();
            career
                .learn(
                    SpellId::new(spell as u16).unwrap(),
                    world_core::job_content::real_spell_rules().unwrap(),
                )
                .unwrap();
            let mut mana = 40;
            let mut state = State::default();
            let target = (spell == Spell::Stone).then_some(Opponent::Scout);
            assert!(state.begin(spell, target, career, &mut mana).unwrap());
            let duration = spell.definition().casting_ticks;
            for _ in 0..duration / 2 {
                state.advance_tick().unwrap();
            }
            let restored = State::decode(&state.encode().unwrap()).unwrap();
            let cast = real_cue(restored, true, true).unwrap();
            assert_eq!(cast.phase, 0.5);
            assert_eq!(
                cast.kind,
                if spell == Spell::Cure {
                    Kind::Casting
                } else {
                    Kind::StoneCasting
                }
            );
            assert_eq!(casting_pose(Magic::default(), restored, None), Some(15));
            assert_eq!(real_cue(restored, true, true), real_cue(state, true, true));
            assert!(real_cue(state, false, true).is_none());
            assert!(real_cue(state, true, false).is_none());
            let mut interrupted = restored;
            assert!(interrupted.interrupt());
            assert!(real_cue(interrupted, true, true).is_none());
            for _ in duration / 2..duration {
                state.advance_tick().unwrap();
            }
            assert_eq!(real_cue(state, true, true).unwrap().phase, 1.);
            let mut fizzled = state;
            fizzled.resolve(false).unwrap();
            assert!(real_cue(fizzled, true, true).is_none());
            state.resolve(true).unwrap();
            assert_eq!(state.target(), target);
            let completed = real_cue(state, true, true).unwrap();
            assert_eq!(completed.phase, 0.);
            assert_eq!(
                completed.kind,
                if spell == Spell::Cure {
                    Kind::Healing
                } else {
                    Kind::StoneImpact
                }
            );
            let resumed = State::decode(&state.encode().unwrap()).unwrap();
            assert_eq!(real_cue(resumed, true, true), Some(completed));
            assert_eq!(resumed.target(), target);
            assert_eq!(casting_pose(Magic::default(), resumed, None), None);
            for _ in 0..29 {
                state.advance_tick().unwrap();
            }
            assert!(real_cue(state, true, true).is_some());
            state.advance_tick().unwrap();
            assert!(real_cue(state, true, true).is_none());
            let old = State::decode(&state.encode().unwrap()).unwrap();
            assert!(real_cue(old, true, true).is_none());
        }
    }

    #[test]
    fn expanded_stone_pose_follows_its_saved_cast() {
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job, SpellId},
            practice::Opponent,
            real_magic::State,
            spellbook::Spell,
        };
        let mut career = Career::start_campaign(Job::BlackMage, Campaign::SanDoria).unwrap();
        career
            .learn(
                SpellId::new(Spell::Stone as u16).unwrap(),
                world_core::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        let mut state = State::default();
        state.adopt(career).unwrap();
        state.adopt_party(career).unwrap();
        let mut mp = 40;
        assert!(state
            .begin(
                Spell::Stone,
                Some(Opponent::Area(0x01064006)),
                career,
                &mut mp
            )
            .unwrap());
        for _ in 0..15 {
            state.advance_tick().unwrap();
        }
        let restored =
            State::decode_party(State::default(), &state.encode_party().unwrap()).unwrap();
        assert_eq!(casting_pose(Magic::default(), restored, None), Some(15));
        assert_eq!(real_cue(restored, true, true).unwrap().phase, 0.5);
        assert_eq!(mp, 36);
    }
    #[test]
    fn spell_cues_follow_host_phase_and_do_not_replay_old_heals() {
        let mut m = Magic::default();
        assert!(cue(m, true, true).is_none());
        m.begin();
        assert_eq!(
            cue(m, true, true).unwrap(),
            Cue {
                kind: Kind::Casting,
                phase: 0.
            }
        );
        for _ in 0..20 {
            m.tick(true);
        }
        let saved = Magic::decode(&m.encode()).unwrap();
        assert_eq!(cue(saved, true, true), cue(m, true, true));
        assert!(cue(m, true, false).is_none());
        assert!(cue(m, false, true).is_none());
        for _ in 0..25 {
            m.tick(true);
        }
        m.event = Event::Restored;
        assert_eq!(
            cue(m, true, true).unwrap(),
            Cue {
                kind: Kind::Healing,
                phase: 0.
            }
        );
        for _ in 0..30 {
            m.tick(true);
        }
        assert!(cue(m, true, true).is_none());
        m.cooldown = 0;
        assert!(cue(m, true, true).is_none());
        m.event = Event::Interrupted;
        m.cooldown = 135;
        assert!(cue(m, true, true).is_none());
    }
    #[test]
    fn learned_spell_cues_use_their_own_completion_times_after_restore() {
        use world_core::{magic::Spell, practice::Opponent};
        for spell in [Spell::Mend, Spell::Ember] {
            let mut magic = Magic::default();
            assert!(magic.begin_spell(
                spell,
                if spell.healing() {
                    None
                } else {
                    Some(Opponent::Scout)
                }
            ));
            let casting = cue(magic, true, true).unwrap();
            assert_eq!(
                casting.kind,
                if spell.healing() {
                    Kind::Casting
                } else {
                    Kind::SparkCasting
                }
            );
            for _ in 1..spell.duration() {
                assert!(!magic.tick(true));
            }
            assert!(magic.tick(true));
            magic.event = if spell.healing() {
                Event::Restored
            } else {
                Event::Struck
            };
            let saved = Magic::decode(&magic.encode()).unwrap();
            assert_eq!(cue(saved, true, true), cue(magic, true, true));
            assert_eq!(cue(saved, true, true).unwrap().phase, 0.);
            for _ in 0..30 {
                magic.tick(true);
            }
            assert!(cue(magic, true, true).is_none());
        }
    }
    #[test]
    fn fixed_effect_geometry_is_finite_and_non_degenerate() {
        let mesh = mesh([0.2, 0.6, 1.]);
        assert_eq!(mesh.triangle_count(), 96);
        for t in mesh.indices.as_chunks::<3>().0 {
            let v = t.map(|i| mesh.vertices[i as usize]);
            let [a, b, c] = v.map(|v| Vec3::from(v.position));
            assert!(a.is_finite() && (b - a).cross(c - a).length() > 0.0001);
            assert!((b - a).cross(c - a).dot(Vec3::from(v[0].normal)) > 0.);
        }
    }
}
