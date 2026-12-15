//! Area-owned event presentation. The host's mission receipt is independent
//! of this optional cache. Normal event completion preserves independent
//! particles/voices; actual area/Host replacement retires their entire scope.
//! Service order is an explicit engine policy: fresh event dispatch, manager,
//! particle service, audio handoff. Missed services hold the prior published
//! camera; they do not claim native frames that the viewer never sampled.
use asset_cache::{event_effects as ev, original_emote_particle as px};
use engine::event::{NamedEffectRequest, NamedEffectScope, Player};
use glam::{Mat4, Vec3};
use std::{collections::BTreeMap, sync::Arc};
#[cfg(test)]
#[path = "area_effects/light_publication_tests.rs"]
mod light_publication_tests;
#[cfg(test)]
mod tests;

type RunKey = (ev::Token, ev::Endpoint, ev::Endpoint);
struct Run {
    key: RunKey,
    id: usize,
    simulation: px::Simulation,
    pending: Vec<px::ActionOp>,
    pool: crate::particle_pool::ParticlePool,
    draws: Vec<px::Draw>,
}
#[derive(Clone, Copy)]
struct Camera {
    eye: Vec3,
    native_view: Mat4,
}
/// A renderer may acknowledge only this exact serviced retained-light publication.
/// Reading or redrawing it never advances registration or simulation state.
#[derive(Clone, Debug, PartialEq)]
pub struct LightPublication {
    pub scope: ev::Scope,
    pub generation: u64,
    pub service: u64,
    pub source_sha256: [u8; 32],
    pub lights: Vec<(usize, [u8; 4], ev::LightSubmission)>,
}
pub struct AreaEffects {
    generation: u64,
    service: u64,
    publication: Option<LightPublication>,
    cache: Arc<ev::Cache>,
    runtime: Option<ev::Runtime>,
    active: Option<ev::Token>,
    serial: u64,
    named_epoch: Option<u64>,
    runs: Vec<Run>,
    next_run: usize,
    direct: BTreeMap<crate::effects::voices::Key, (ev::Endpoint, ev::Endpoint)>,
    voices: crate::effects::voices::Voices,
    tick: Option<u64>,
    camera: Option<Camera>,
    day_phase: f32,
}
impl AreaEffects {
    pub fn from_environment() -> Option<Self> {
        let path = std::env::var_os("FFXI_EVENT_EFFECTS")?;
        match ev::read(std::path::Path::new(&path)).and_then(Self::new) {
            Ok(value) => Some(value),
            Err(error) => {
                log::warn!("owned scene effects unavailable: {error}");
                None
            }
        }
    }
    pub fn new(cache: ev::Cache) -> Result<Self, String> {
        cache.validate()?;
        Ok(Self {
            generation: 0,
            service: 0,
            publication: None,
            cache: Arc::new(cache),
            runtime: None,
            active: None,
            serial: 0,
            named_epoch: None,
            runs: vec![],
            next_run: 0,
            direct: BTreeMap::new(),
            voices: Default::default(),
            tick: None,
            camera: None,
            day_phase: 0.,
        })
    }
    pub fn scope(state: &crate::play::PlayState) -> Option<ev::Scope> {
        let area = state.area.as_ref()?;
        let scene = area.binding().scene;
        [
            world_core::windurst_charge::OUTER_SCENE,
            world_core::windurst_charge::WOODS_SCENE,
        ]
        .contains(&scene)
        .then_some(ev::Scope {
            scene,
            population: area.identity(),
            epoch: state.presentation_epoch(),
        })
    }
    /// These exact actors already have placed geometry in the certified Outer
    /// scene. Keep their event endpoints, but do not draw a marker over that
    /// geometry. A stale population/Host or another area's same actor id is
    /// never sufficient to hide an ordinary NPC.
    pub fn world_backed_actor(&self, scope: Option<ev::Scope>, id: u32) -> bool {
        let Some(scope) = scope else {
            return false;
        };
        scope.scene == world_core::windurst_charge::OUTER_SCENE
            && self.runtime.as_ref().map(ev::Runtime::scope) == Some(scope)
            && self
                .cache
                .bindings
                .iter()
                .any(|binding| binding.actor == id && !binding.placements.is_empty())
    }
    pub fn sync_scope(
        &mut self,
        scope: Option<ev::Scope>,
        tick: u64,
        audio: Option<&crate::music::Bgm>,
    ) -> Result<(), String> {
        if self.runtime.as_ref().map(ev::Runtime::scope) == scope {
            return Ok(());
        }
        // Validate a replacement before retiring the old owner. A rejected
        // scope cannot consume a generation or publish a half-created runtime.
        let replacement = scope
            .map(|s| ev::Runtime::new(self.cache.clone(), s))
            .transpose()?;
        let generation = if replacement.is_some() {
            self.generation
                .checked_add(1)
                .ok_or("Scene publication generation exhausted")?
        } else {
            self.generation
        };
        self.retire(audio);
        self.runtime = replacement;
        self.generation = generation;
        self.service = 0;
        self.tick = Some(tick);
        Ok(())
    }
    pub fn begin(&mut self, player: &mut Player) -> Result<(), String> {
        let Some(runtime) = &mut self.runtime else {
            return Ok(());
        };
        if self.active.is_some() {
            return Err("Previous scene owner is still active".into());
        }
        self.active = Some(runtime.begin_scene()?);
        self.named_epoch = player.named_task_epoch();
        self.serial = 0;
        self.ingest(player)
    }
    pub fn ingest(&mut self, player: &mut Player) -> Result<(), String> {
        let requests = player.take_named_tasks(|request| {
            request.scope == engine::event::NamedTaskScope::Area
                || self
                    .cache
                    .bindings
                    .iter()
                    .any(|b| b.actor == request.source)
        });
        for request in requests {
            let reply = self.dispatch_task(&request);
            let answer = reply.unwrap_or_else(engine::event::NamedTaskReply::Unavailable);
            player.reply_named_task(&request, answer)?;
        }
        let requests = player.drain_named_effects();
        for request in requests {
            self.dispatch(request)?;
        }
        Ok(())
    }
    fn dispatch_task(
        &mut self,
        request: &engine::event::NamedTaskRequest,
    ) -> Result<engine::event::NamedTaskReply, String> {
        use engine::event::{
            NamedTaskAction as Action, NamedTaskReply as Reply, NamedTaskScope as Scope,
        };
        if self.named_epoch != Some(request.epoch) {
            return Err("Foreign event named-task epoch for active scene owner".into());
        }
        let runtime = self
            .runtime
            .as_mut()
            .ok_or("No current area provider registry")?;
        let lookup = match request.scope {
            Scope::Actor => ev::Lookup::Actor,
            Scope::Area => ev::Lookup::Area,
        };
        let source = ev::Endpoint {
            entity: request.source,
            generation: runtime.scope().epoch,
        };
        let target = ev::Endpoint {
            entity: request.target,
            generation: runtime.scope().epoch,
        };
        match request.action {
            Action::Start => {
                let owner = self.active.ok_or("No event owner for scene named start")?;
                if self
                    .cache
                    .resolve(lookup, source.entity, request.name)
                    .is_none()
                {
                    return Err(
                        "Area named start missing from certified scene root registry".into(),
                    );
                }
                runtime.dispatch(owner, lookup, source, target, request.name)?;
                Ok(Reply::Ready)
            }
            Action::Stop => {
                runtime.stop_named(lookup, source, target, request.name)?;
                Ok(Reply::Ready)
            }
            Action::Query => Ok(
                if runtime.named_active(lookup, source, target, request.name)? {
                    Reply::Busy
                } else {
                    Reply::Ready
                },
            ),
            Action::LoadStart { .. } => {
                Err("Scenery does not admit humanoid event bank loading".into())
            }
        }
    }
    fn dispatch(&mut self, request: NamedEffectRequest) -> Result<(), String> {
        let Some(runtime) = &mut self.runtime else {
            return Ok(());
        };
        let Some(owner) = self.active else {
            return Err("Scene request has no live owner".into());
        };
        if request.serial <= self.serial || !request.tick.is_finite() || request.tick < 0. {
            return Err("Stale/nonfinite scene effect request".into());
        }
        self.serial = request.serial;
        let lookup = match request.scope {
            NamedEffectScope::Actor => ev::Lookup::Actor,
            NamedEffectScope::Area => ev::Lookup::Area,
            NamedEffectScope::Indexed {
                file,
                repeat_operand,
            } => {
                // Camera/fade providers retain their existing event consumer.
                if file != ev::QSTC_SLOT || request.name != *b"qstc" {
                    return Ok(());
                }
                if repeat_operand != 0 {
                    return Err("Unsupported indexed scene repeat operand".into());
                }
                ev::Lookup::Indexed(file)
            }
        };
        if self
            .cache
            .resolve(lookup, request.source, request.name)
            .is_none()
        {
            log::debug!(
                "no scene cache resource for {:?} {:?}",
                lookup,
                request.name
            );
            return Ok(());
        }
        let endpoint = |id| -> Result<ev::Endpoint, String> {
            // These exact shape actors are immutable for this population/Host
            // life. No humanoid/bone proxy is borrowed for a world-fixed root.
            if self.cache.bindings.iter().any(|b| b.actor == id)
                || matches!(lookup, ev::Lookup::Indexed(ev::QSTC_SLOT))
                    && id == formats::event::PLAYER_ACTOR
            {
                Ok(ev::Endpoint {
                    entity: id,
                    generation: runtime.scope().epoch,
                })
            } else {
                Err("Scene endpoint has no certified shape/player lifetime".into())
            }
        };
        runtime.dispatch(
            owner,
            lookup,
            endpoint(request.source)?,
            endpoint(request.target)?,
            request.name,
        )
    }
    pub fn end(&mut self, completed: bool) {
        self.named_epoch = None;
        let Some(owner) = self.active.take() else {
            return;
        };
        if let Some(runtime) = &mut self.runtime {
            if completed {
                runtime.normal_scene_end(owner);
            } else {
                runtime.cancel_scene(owner);
            }
        }
        if !completed {
            self.runs.retain(|r| r.key.0 != owner);
            self.direct.retain(|k, _| k.0 != owner.0);
        }
    }
    /// Explicit engine cancellation/unload policy. Stop acknowledgements are
    /// retried by Voices if the backend queue is temporarily full.
    pub fn retire(&mut self, audio: Option<&crate::music::Bgm>) {
        if let Some(runtime) = &mut self.runtime {
            runtime.unload();
        }
        self.runtime = None;
        self.service = 0;
        self.publication = None;
        self.runs.clear();
        self.direct.clear();
        self.active = None;
        self.named_epoch = None;
        self.tick = None;
        self.camera = None;
        self.voices.refresh(audio, Vec3::ZERO, &[]);
    }
    fn output(&mut self, eye: Vec3, audio: Option<&crate::music::Bgm>) -> Result<(), String> {
        let Some(runtime) = &mut self.runtime else {
            return Ok(());
        };
        let output = runtime.take_output();
        for message in output.diagnostics {
            log::warn!("scene effects: {message}");
        }
        for event in output.particles {
            let key = (event.owner, event.source, event.target);
            match event.op {
                px::ActionOp::Launch { .. } => {
                    let index = match self.runs.iter().position(|r| r.key == key) {
                        Some(index) => index,
                        None => {
                            if self.runs.len() >= 512 {
                                return Err("Scene run capacity exceeded".into());
                            }
                            self.next_run = self
                                .next_run
                                .checked_add(1)
                                .ok_or("Scene run identity exhausted")?;
                            self.runs.push(Run {
                                key,
                                id: self.next_run,
                                simulation: px::Simulation::new(
                                    event.owner.0 ^ self.next_run as u64,
                                ),
                                pending: vec![],
                                pool: Default::default(),
                                draws: vec![],
                            });
                            self.runs.len() - 1
                        }
                    };
                    self.runs[index].pending.push(event.op);
                }
                // Cleanup names a generator on the exact endpoint pair, even
                // when it belongs to a normally ended event's surviving work.
                px::ActionOp::SoftStop(_) | px::ActionOp::HardStop(_) => {
                    for run in self
                        .runs
                        .iter_mut()
                        .filter(|r| r.key.1 == event.source && r.key.2 == event.target)
                    {
                        run.pending.push(event.op);
                    }
                }
            }
        }
        for event in output.audio {
            let ev::AudioEvent::Play {
                owner,
                serial,
                wave,
                source,
                target,
                placement,
            } = event;
            let key = (
                owner.0,
                usize::MAX,
                u32::try_from(serial).map_err(|_| "Scene voice identity exhausted")?,
            );
            if self.direct.len() >= 1024 {
                return Err("Scene voice capacity exceeded".into());
            }
            let started = if placement == ev::SoundPlacement::NonSpatial {
                self.voices
                    .start_nonspatial(key, self.cache.sound(wave), audio)
            } else {
                let endpoint = if placement == ev::SoundPlacement::Source {
                    source
                } else {
                    target
                };
                let origin = self
                    .cache
                    .bindings
                    .iter()
                    .find(|b| b.actor == endpoint.entity)
                    .and_then(|b| b.origin)
                    .ok_or("Spatial scene voice has no unique owned origin")?;
                self.voices.start(
                    key,
                    self.cache.sound(wave),
                    engine::event::to_world(Vec3::from(origin)),
                    eye,
                    audio,
                )
            };
            if started {
                self.direct.insert(key, (source, target));
            }
        }
        Ok(())
    }
    /// The screen flashes (update 0x60) of the runs' latest services, in the
    /// native view of their camera.
    pub fn screen_flashes(&self) -> Vec<px::weather::ScreenFlash> {
        self.runs
            .iter()
            .flat_map(|run| run.simulation.screen_flashes().iter().copied())
            .collect()
    }
    /// The day fraction the next services' particle day curves read (with
    /// the host tick, their calendar); 0 until set.
    pub fn set_day_phase(&mut self, day_phase: f32) {
        self.day_phase = if day_phase.is_finite() { day_phase } else { 0. };
    }
    pub fn advance(
        &mut self,
        tick: u64,
        view_projection: Mat4,
        eye: Vec3,
        audio: Option<&crate::music::Bgm>,
    ) -> Result<(), String> {
        let day_phase = self.day_phase;
        let native_view = crate::weather::source_camera(view_projection, eye)?.view;
        let camera = Camera { eye, native_view };
        let previous = self.tick.unwrap_or(tick);
        let delta = tick
            .checked_sub(previous)
            .ok_or("Scene clock regressed without a new Host epoch")?;
        if delta > 20 {
            return Err("Scene clock gap has no retained service history".into());
        }
        self.refresh_audio(eye, audio);
        if self.runtime.is_none() {
            self.tick = Some(tick);
            return Ok(());
        }
        for index in 0..delta {
            let current = if index + 1 == delta {
                camera
            } else {
                self.camera.unwrap_or(camera)
            };
            let service = self
                .service
                .checked_add(1)
                .ok_or("Scene publication service exhausted")?;
            self.runtime.as_mut().unwrap().step(1.)?;
            self.output(current.eye, audio)?;
            self.runtime
                .as_mut()
                .unwrap()
                .update_lights(current.native_view)?;
            self.service = service;
            self.publication = self.snapshot_lights();
            // Registration is not acknowledged until an actual light renderer
            // accepts its exact source geometry/material publication.
            let bones = [Mat4::IDENTITY];
            let pose = px::Pose {
                world: Mat4::IDENTITY,
                bones: &bones,
                size: 1.,
                light: None,
                ground: None,
            };
            // The camera and day every particle op reads (ops_j).
            let path_view = px::ops_j::PathView {
                camera: px::weather::Camera {
                    view: current.native_view,
                    distance: px::ops_j::DEFAULT_FAR,
                },
                day_phase,
                calendar: px::ops_j::calendar(tick, day_phase),
            };
            for run in &mut self.runs {
                run.simulation.set_path_view(Some(path_view))?;
                run.simulation.advance_scene_tick_with_view_between_points(
                    &self.cache.particles,
                    &run.pending,
                    &pose,
                    &pose,
                    &[],
                    &[],
                    px::SceneEmissionCamera {
                        eye: engine::event::to_client(current.eye).to_array(),
                    },
                    current.native_view,
                    self.cache.scene_model_extents(),
                )?;
                run.pending.clear();
                for event in run.simulation.drain_sound_events() {
                    match event {
                        px::SoundEvent::Start {
                            particle,
                            wave,
                            position,
                            ..
                        } => {
                            if !self.voices.start(
                                (run.key.0 .0, run.id, particle),
                                self.cache.sound(wave),
                                engine::event::to_world(Vec3::from(position)),
                                current.eye,
                                audio,
                            ) {
                                run.simulation.finish_sound_particle(particle);
                            }
                        }
                        px::SoundEvent::Stop {
                            particle, total, ..
                        } => self.voices.stop((run.key.0 .0, run.id, particle), total),
                    }
                }
                for (particle, position) in run.simulation.sound_positions() {
                    self.voices.position(
                        (run.key.0 .0, run.id, particle),
                        engine::event::to_world(Vec3::from(position)),
                    );
                }
                for (particle, level) in run.simulation.sound_levels() {
                    self.voices.level((run.key.0 .0, run.id, particle), level);
                }
            }
            self.runs
                .retain(|r| !r.simulation.is_idle() || !r.pending.is_empty());
        }
        self.tick = Some(tick);
        self.camera = Some(camera);
        Ok(())
    }
    fn refresh_audio(&mut self, eye: Vec3, audio: Option<&crate::music::Bgm>) {
        let mut owners = self
            .runs
            .iter()
            .map(|r| (r.key.0 .0, r.id))
            .collect::<Vec<_>>();
        owners.extend(self.direct.keys().map(|k| (k.0, k.1)));
        for key in self.voices.refresh(audio, eye, &owners) {
            self.direct.remove(&key);
            if let Some(run) = self
                .runs
                .iter_mut()
                .find(|r| r.key.0 .0 == key.0 && r.id == key.1)
            {
                run.simulation.finish_sound_particle(key.2);
            }
        }
    }
    fn snapshot_lights(&self) -> Option<LightPublication> {
        let runtime = self.runtime.as_ref()?;
        if self.service == 0 {
            return None;
        }
        let source_sha256 = self
            .cache
            .sources
            .iter()
            .find(|(slot, _)| *slot == ev::OUTER_SLOT)?
            .1;
        let lights = self
            .cache
            .lights
            .iter()
            .enumerate()
            .filter_map(|(index, light)| {
                runtime
                    .light_submission(index)
                    .map(|submission| (index, light.resource.name, submission))
            })
            .collect();
        Some(LightPublication {
            scope: runtime.scope(),
            generation: self.generation,
            service: self.service,
            source_sha256,
            lights,
        })
    }
    pub fn light_submissions(&self) -> Option<LightPublication> {
        self.publication.clone()
    }
    pub fn acknowledge_light(
        &mut self,
        expected_scope: ev::Scope,
        generation: u64,
        service: u64,
        index: usize,
    ) -> Result<(), String> {
        let publication = self
            .publication
            .as_ref()
            .ok_or("Light publication has not been serviced")?;
        if publication.scope != expected_scope
            || publication.generation != generation
            || publication.service != service
            || !publication.lights.iter().any(|(id, _, _)| *id == index)
        {
            return Err("Stale/foreign light publication acknowledgment".into());
        }
        let runtime = self
            .runtime
            .as_mut()
            .ok_or("Light publication has no runtime")?;
        if runtime.scope() != expected_scope
            || self.generation != generation
            || self.service == 0
            || self.service != service
        {
            return Err("Stale/foreign light publication acknowledgment".into());
        }
        runtime.acknowledge_light(index)
    }
    /// The point lights of the scene's light particles, in engine world
    /// space (the scene draws' Y flip), for dynamic lighting.
    pub fn point_lights(&self, out: &mut viewer::particle_lights::ParticleLights) {
        let generators = self.cache.particles.generators();
        for run in &self.runs {
            let lights = run.simulation.lights();
            out.add(
                lights
                    .iter()
                    .filter_map(|l| Some((generators.get(l.generator)?.name(), l))),
                Mat4::from_scale(Vec3::new(1., -1., 1.)),
                renderer::lighting::LightKind::Local,
            );
        }
    }
    pub fn renderers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        view_projection: Mat4,
        eye: Vec3,
    ) -> Result<Vec<&mut renderer::mesh::MeshRenderer>, String> {
        let mut out = vec![];
        let native_view = crate::weather::source_camera(view_projection, eye)?.view;
        for run in &mut self.runs {
            run.draws = run
                .simulation
                .scene_draws(&self.cache.particles, native_view)?;
            for draw in &mut run.draws {
                draw.matrix = Mat4::from_scale(Vec3::new(1., -1., 1.)) * draw.matrix;
            }
            out.extend(run.pool.update_scene(
                device,
                queue,
                format,
                self.cache.particles.visuals(),
                &run.draws,
                eye,
            )?);
        }
        Ok(out)
    }
}
