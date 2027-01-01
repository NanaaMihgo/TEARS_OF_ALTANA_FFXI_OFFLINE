//! Selected owned weather lighting, fog and eight-ring sky gradient. Normal
//! weather scheduling, sun directions when absent from the record, and switch
//! timing are engine policy. Selected precipitation retains native cluster
//! geometry, camera birth frames and independent weather ownership.
use asset_cache::{
    original_emote_particle::weather::Camera,
    weather::runtime::{Owners, Selection},
};
use engine::mesh::{MeshData, MeshVertex};
use formats::weather::Sample;
use glam::{Mat4, Vec3};
use renderer::mesh::{LightRig, Lighting, MeshRenderer};
pub(crate) mod batch;
#[cfg(feature = "lightning-owned-probe")]
pub mod lightning_probe;
mod normal;

#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub area: u16,
    pub forced: Option<u8>,
    pub tick: u64,
    /// Environment day fraction, including explicit event/forced time.
    pub day_phase: f32,
    pub view_projection: Mat4,
    pub eye: Vec3,
    /// Explicit native transition duration; ordinary op77 changes use zero.
    pub transition: u64,
    pub light: Option<[f32; 3]>,
}

/// Recover camera axes from the actual projection/view product, retaining event
/// roll and FOV. Native RH look-at uses source up(0,-1,0), while view Y stays up.
pub fn source_camera(view_projection: Mat4, eye: Vec3) -> Result<Camera, String> {
    if !view_projection.is_finite()
        || !eye.is_finite()
        || view_projection.determinant().abs() < 1e-8
    {
        return Err("invalid weather camera".into());
    }
    // The presented projection is mirrored (`renderer::perspective`); the
    // native camera is recovered from the unmirrored one.
    let view_projection = Mat4::from_scale(Vec3::new(-1., 1., 1.)) * view_projection;
    let rows = view_projection.transpose();
    // Engine projections are centred: their first two rows scale the view's
    // right/up axes. Normalization removes FOV/aspect without subtracting
    // large world translations or losing event camera roll.
    let right = rows
        .x_axis
        .truncate()
        .try_normalize()
        .ok_or("weather camera has no right axis")?;
    let up = rows
        .y_axis
        .truncate()
        .try_normalize()
        .ok_or("weather camera has no up axis")?;
    let back = right
        .cross(up)
        .try_normalize()
        .ok_or("weather camera axes are degenerate")?;
    let world = Mat4::from_cols(
        right.extend(0.),
        up.extend(0.),
        back.extend(0.),
        eye.extend(1.),
    );
    let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
    let view_flip = Mat4::from_scale(Vec3::new(-1., 1., 1.));
    Ok(Camera {
        view: view_flip * world.inverse() * flip,
        distance: 100.,
    })
}

/// An update-0x60 screen flash (made in the native view of `camera`, the
/// [`source_camera`] of the frame) for the screen-effects pass. Any
/// particle path's flashes go through here: the view point is the same
/// whatever world space the effect simulated in.
pub fn screen_flash(
    flash: &asset_cache::original_emote_particle::weather::ScreenFlash,
    camera: Camera,
) -> renderer::screen_effects::Flash {
    let flip = |p: Vec3| Vec3::new(p.x, -p.y, p.z);
    let to_world = camera.view.inverse();
    let q = Vec3::from(flash.view);
    let r = flash.radius;
    let corners = std::array::from_fn(|i| {
        let offset = Vec3::new(
            if i & 1 == 0 { -r } else { r },
            if i & 2 == 0 { -r } else { r },
            if i & 4 == 0 { -r } else { r },
        );
        flip(to_world.transform_point3(q + offset)).to_array()
    });
    renderer::screen_effects::Flash {
        centre: flip(to_world.transform_point3(q)).to_array(),
        corners,
        colour: flash.colour,
        distance: flash.distance,
        screen: flash.screen,
        occluded: flash.probe,
    }
}

pub use asset_cache::weather::checkpoint::Checkpoint;

pub struct Weather {
    cache: asset_cache::weather::Cache,
    sky: Option<MeshRenderer>,
    owners: Owners,
    batches: batch::Batches,
    last_quads: usize,
    lighting_fallback: Option<(u16, [u8; 4])>,
    owner_lighting: Vec<(Selection, [u8; 4])>,
    warned_missing: Option<(u16, Option<u8>)>,
    normal_profiles: std::collections::BTreeMap<u16, asset_cache::weather::normal::Profile>,
    normal_state: Option<asset_cache::weather::normal::Stamp>,
    normal_enabled: bool,
    /// re725: the zone weather schedule (`viewer::zone_weather`) chooses the
    /// normal target instead of the re-era alternation; `None` keeps it.
    zone_schedule: Option<normal::ZoneSchedule>,
    /// re725: loaded for the Classic weather setting. Presentation only: the
    /// play loop never writes this presenter into a save.
    presentation_only: bool,
    /// Whether the weather-tinted sky gradient is drawn (off under the
    /// Modern sky, re725).
    draw_sky: bool,
    /// re738: this frame's lens flares, glares and screen flashes.
    screen: renderer::screen_effects::ScreenEffects,
    /// re738: each flare visual's image and element vertices, by
    /// (owner resource, visual).
    flare_visuals: std::collections::BTreeMap<(u64, usize), FlareVisual>,
}

/// re738: a flare visual's GPU-ready image and element vertices.
#[derive(Clone)]
struct FlareVisual {
    image: std::sync::Arc<engine::surface::RgbaImage>,
    vertices: std::sync::Arc<Vec<renderer::screen_effects::FlareVertex>>,
}
impl FlareVisual {
    fn of(visual: &asset_cache::original_emote_particle::Visual) -> Option<Self> {
        let layer = visual.layer();
        let image = layer.surface.images.first()?.clone();
        let vertices = layer
            .mesh
            .indices
            .iter()
            .filter_map(|i| {
                let i = *i as usize;
                let v = layer.mesh.vertices.get(i)?;
                Some(renderer::screen_effects::FlareVertex {
                    offset: [v.position[0], v.position[1]],
                    t: v.position[2],
                    colour: [v.color[0], v.color[1], v.color[2], *layer.opacity.get(i)?],
                    uv: layer.surface.vertices.get(i)?.uv,
                })
            })
            .collect();
        Some(Self {
            image: std::sync::Arc::new(image),
            vertices: std::sync::Arc::new(vertices),
        })
    }
}

/// re738: the engine's sky gradient is a dome of radius 1,500 around the
/// eye (the client's lies beyond the far plane, unwritten in depth): a
/// scene point at least this far away is open sky for the flare probe.
pub const SKY_RANGE: f32 = 1400.;

impl Weather {
    pub fn from_cache(cache: asset_cache::weather::Cache) -> Self {
        let normal_profiles = cache
            .areas
            .keys()
            .filter(|area| !cache.lazy_pending(**area))
            .filter_map(|area| {
                asset_cache::weather::normal::Profile::build(&cache, *area).map(|p| (*area, p))
            })
            .collect();
        Self {
            cache,
            normal_profiles,
            normal_state: None,
            normal_enabled: true,
            sky: None,
            owners: Owners::default(),
            batches: batch::Batches::default(),
            last_quads: 0,
            lighting_fallback: None,
            owner_lighting: Vec::new(),
            warned_missing: None,
            zone_schedule: None,
            presentation_only: false,
            draw_sky: true,
            screen: Default::default(),
            flare_visuals: Default::default(),
        }
    }
    /// re731: the owned cache (sound folders and waves).
    pub fn cache(&self) -> &asset_cache::weather::Cache {
        &self.cache
    }
    /// re731: the newest weather owner's folder tag.
    pub fn selected_tag(&self) -> Option<[u8; 4]> {
        self.owners.selected().map(|s| s.tag)
    }
    /// re731: the owners' sound requests since the last call.
    pub fn drain_audio(&mut self) -> Vec<asset_cache::weather::runtime::AudioEvent> {
        self.owners.drain_audio()
    }
    /// re731: live owner identities (voices of other owners stop).
    pub fn owner_identities(&self) -> Vec<u64> {
        self.owners.identities()
    }
    /// re731: live sound particles (owner, particle, source position).
    pub fn sound_positions(&self) -> Vec<(u64, u32, [f32; 3])> {
        self.owners.sound_positions()
    }
    /// The weather sound particles' levels (volume and range).
    pub fn sound_levels(
        &self,
    ) -> Vec<(u64, u32, asset_cache::original_emote_particle::SoundLevel)> {
        self.owners.sound_levels()
    }
    /// re731: end a sound particle whose voice could not play or ended.
    pub fn finish_sound(&mut self, owner: u64, particle: u32) {
        self.owners.finish_sound(owner, particle);
    }
    /// re731: running weather program tasks (diagnostics).
    pub fn program_tasks(&self) -> usize {
        self.owners.program_tasks()
    }
    /// re731: read a lazily indexed area's effects before it is presented,
    /// and rebuild the normal profiles of the areas read or dropped.
    pub fn ensure_area(&mut self, area: u16) {
        if !self.cache.lazy_pending(area) {
            return;
        }
        match self.cache.load_area(area, 2) {
            Ok(_) => {
                let stale: Vec<u16> = self
                    .normal_profiles
                    .keys()
                    .copied()
                    .filter(|a| self.cache.lazy_pending(*a))
                    .collect();
                for a in stale {
                    self.normal_profiles.remove(&a);
                }
                self.build_profile(area);
                log::info!("owned weather: area {area} effects read");
            }
            Err(error) => {
                log::warn!("owned weather: area {area} effects unreadable: {error}");
            }
        }
    }
    /// The Classic weather setting's presenter (re725): the owned cache,
    /// the zone weather schedule, presentation only (never saved).
    pub fn for_presentation(cache: asset_cache::weather::Cache) -> Self {
        let mut weather = Self::from_cache(cache);
        weather.presentation_only = true;
        weather.set_zone_schedule(true);
        weather
    }
    /// The packaged owned weather cache for the Classic setting (re725):
    /// `ui/world.weather` beside the engine binary. No environment variable
    /// is needed; `FFXI_WEATHER` (the development route) still wins.
    pub fn packaged_cache_path() -> Option<std::path::PathBuf> {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.join("ui").join("world.weather"))
    }
    /// Load [`Self::packaged_cache_path`] (or `FFXI_WEATHER` when set) for
    /// the Classic setting.
    pub fn load_for_presentation() -> Result<Self, String> {
        let path = std::env::var_os("FFXI_WEATHER")
            .map(std::path::PathBuf::from)
            .or_else(Self::packaged_cache_path)
            .ok_or("no owned weather cache path")?;
        asset_cache::weather::read_lazy(&path)
            .map(Self::for_presentation)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
    /// Whether this presenter was loaded for the Classic setting (never
    /// saved; re725).
    pub fn presentation_only(&self) -> bool {
        self.presentation_only
    }
    /// Draw (true, default) or omit the weather-tinted sky gradient.
    pub fn set_draw_sky(&mut self, draw: bool) {
        self.draw_sky = draw;
    }
    pub fn from_environment() -> Option<Self> {
        let path = std::env::var_os("FFXI_WEATHER")?;
        match asset_cache::weather::read(std::path::Path::new(&path)) {
            Ok(cache) => Some(Self::from_cache(cache)),
            Err(error) => {
                log::warn!("owned weather cache unavailable: {error}");
                None
            }
        }
    }

    fn sample_explicit(&self, area: u16, phase: f32, forced: Option<u8>) -> Option<Sample> {
        let tag = self.effective_tag(area, forced)?;
        let lighting = self.lighting_tag(area, tag)?;
        let id = formats::weather::TAGS
            .iter()
            .position(|tag| *tag == lighting)? as u8;
        let selected = self
            .cache
            .areas
            .get(&area)?
            .sample(id, false, phase * 1440.)
            .ok()?;
        if !self
            .owners
            .selected()
            .is_some_and(|owner| owner.area == area && owner.tag == tag)
        {
            return Some(selected);
        }
        let mut combined: Option<Sample> = None;
        let mut weight = 0.;
        for (index, (selection, coefficient)) in self
            .owners
            .weights()
            .into_iter()
            .enumerate()
            .filter(|(_, (_, coefficient))| *coefficient > 0.)
        {
            let lighting = self
                .owner_lighting
                .get(index)
                .filter(|(owner, _)| *owner == selection)
                .map(|(_, tag)| *tag)
                .or_else(|| self.lighting_tag(selection.area, selection.tag))?;
            let id = formats::weather::TAGS
                .iter()
                .position(|tag| *tag == lighting)? as u8;
            let sample = self
                .cache
                .areas
                .get(&selection.area)?
                .sample(id, false, phase * 1440.)
                .ok()?;
            let total = weight + coefficient;
            combined =
                Some(combined.map_or(sample, |previous| previous.mix(sample, coefficient / total)));
            weight = total;
        }
        combined.or(Some(selected))
    }

    /// Engine-authored initial selection, not original weather distribution:
    /// the first ordinary tag with validated time records in table order.
    pub fn normal_weather(&self, area: u16) -> Option<u8> {
        let folders = &self.cache.areas.get(&area)?.folders;
        formats::weather::TAGS
            .iter()
            .position(|tag| folders.contains_key(tag))
            .map(|id| id as u8)
    }
    fn tag(&self, area: u16, forced: Option<u8>) -> Option<[u8; 4]> {
        let id = forced.or_else(|| self.normal_weather(area))?;
        let tag = *formats::weather::TAGS.get(usize::from(id))?;
        let records = &self.cache.areas.get(&area)?.folders;
        let present =
            |tag: &[u8; 4]| records.contains_key(tag) || self.cache.has_effect_folder(area, tag);
        if present(&tag) {
            Some(tag)
        } else {
            present(b"suny").then_some(*b"suny")
        }
    }
    /// The weather id the area's lighting selects now (the forced event
    /// weather, the normal schedule's target, or the explicit selection):
    /// the id a sub-area's `ev10` environment is sampled with
    /// (SPEC-event-host-state §6.4).
    pub fn weather_id(&self, area: u16, forced: Option<u8>, tick: u64) -> Option<u8> {
        if let Some(id) = forced {
            return Some(id);
        }
        if self.normal_enabled {
            if let Some(profile) = self.normal_profiles.get(&area) {
                return Some(self.target(profile, tick));
            }
        }
        let tag = self.effective_tag(area, None)?;
        formats::weather::TAGS
            .iter()
            .position(|t| *t == tag)
            .map(|i| i as u8)
    }
    fn effective_tag(&self, area: u16, forced: Option<u8>) -> Option<[u8; 4]> {
        self.tag(area, forced)
            .or_else(|| {
                self.owners
                    .selected()
                    .filter(|selection| selection.area == area)
                    .map(|selection| selection.tag)
            })
            .or_else(|| {
                self.normal_weather(area)
                    .map(|id| formats::weather::TAGS[usize::from(id)])
            })
    }
    fn lighting_tag(&self, area: u16, tag: [u8; 4]) -> Option<[u8; 4]> {
        let folders = &self.cache.areas.get(&area)?.folders;
        if folders.contains_key(&tag) {
            return Some(tag);
        }
        if folders.contains_key(b"suny") {
            return Some(*b"suny");
        }
        self.lighting_fallback
            .filter(|(previous_area, previous)| {
                *previous_area == area && folders.contains_key(previous)
            })
            .map(|(_, previous)| previous)
            .or_else(|| {
                self.normal_weather(area)
                    .map(|id| formats::weather::TAGS[usize::from(id)])
            })
    }
    pub fn reset(&mut self) {
        self.owners.clear();
        self.batches.clear();
        self.last_quads = 0;
        self.lighting_fallback = None;
        self.owner_lighting.clear();
        self.warned_missing = None;
        self.normal_state = None;
    }
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            owners: self.owners.clone(),
            lighting: self.lighting_fallback,
            owner_lighting: self.owner_lighting.clone(),
            normal: self.normal_state,
        }
    }
    /// CPU-only framing; host disk Save/Continue integration is separate.
    pub fn checkpoint_bytes(&self) -> Result<Vec<u8>, String> {
        self.checkpoint().encode(&self.cache)
    }
    /// Decode/validate a complete candidate before publishing any presenter state.
    pub fn restore_checkpoint_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let checkpoint = Checkpoint::decode(bytes, &self.cache)?;
        self.restore(checkpoint)
    }
    pub fn restore_checkpoint_bytes_at(&mut self, bytes: &[u8], tick: u64) -> Result<(), String> {
        let checkpoint = Checkpoint::decode(bytes, &self.cache)?;
        if checkpoint.owners.tick() != Some(tick) {
            return Err("weather checkpoint differs from its host tick".into());
        }
        self.restore(checkpoint)
    }
    pub fn retained_quads(&self) -> usize {
        self.owners.retained_quads()
    }
    pub fn retained_kind(&self, kind: asset_cache::original_emote_particle::VisualKind) -> usize {
        self.owners.retained_kind(kind)
    }
    /// Restore retained birth frames and transition clocks without starting a
    /// new owner. Host disk framing must retain this checkpoint separately.
    pub fn restore(&mut self, checkpoint: Checkpoint) -> Result<(), String> {
        for (selection, _) in checkpoint.owners.weights() {
            let expected = self
                .cache
                .effects
                .get(&selection.area)
                .and_then(|folders| folders.get(&selection.tag))
                .map_or(0, |effects| effects.source);
            if !self.cache.areas.contains_key(&selection.area) || expected != selection.source {
                return Err("weather checkpoint names different resources".into());
            }
        }
        if checkpoint.lighting.is_some_and(|(area, tag)| {
            self.cache
                .areas
                .get(&area)
                .is_none_or(|records| !records.folders.contains_key(&tag))
        }) {
            return Err("weather checkpoint lacks its retained lighting".into());
        }
        if checkpoint.owner_lighting.len() != checkpoint.owners.owner_count()
            || checkpoint
                .owner_lighting
                .iter()
                .zip(checkpoint.owners.weights())
                .any(|((owner, tag), (expected, _))| {
                    *owner != expected
                        || self
                            .cache
                            .areas
                            .get(&owner.area)
                            .is_none_or(|area| !area.folders.contains_key(tag))
                })
        {
            return Err("weather checkpoint owner lighting does not match its resources".into());
        }
        if let Some(stamp) = checkpoint.normal {
            stamp.validate(&self.cache, &checkpoint.owners)?;
        }
        self.normal_state = checkpoint.normal;
        self.owners = checkpoint.owners;
        self.lighting_fallback = checkpoint.lighting;
        self.owner_lighting = checkpoint.owner_lighting;
        self.warned_missing = None;
        self.batches.clear();
        self.last_quads = 0;
        Ok(())
    }
    /// Uploaded source-vertex capacity versus the previous all-frame capacity.
    /// Native subquad counts and owner state are independent of this rendering statistic.
    pub fn geometry_stats(&self) -> (usize, usize) {
        self.batches.geometry_stats()
    }
    pub fn stats(&self) -> (usize, usize, usize, usize) {
        (
            self.owners.owner_count(),
            self.owners.live_particles(),
            self.last_quads,
            self.batches.count(),
        )
    }
    fn select_explicit(&mut self, context: Context) -> Result<(), String> {
        let camera = source_camera(context.view_projection, context.eye)?;
        if self.owners.tick().is_some_and(|tick| context.tick < tick) {
            // Same-world F9 can rewind the host without a matching persisted
            // presenter checkpoint. Restart transient ownership explicitly,
            // rather than refusing every subsequent frame. This recovery does
            // not claim to preserve the pre-load precipitation cohorts.
            let lighting = self
                .lighting_fallback
                .filter(|(area, _)| *area == context.area);
            self.reset();
            self.lighting_fallback = lighting;
            log::warn!(
                "weather presenter restarted after a host clock rewind; durable cohort restoration is not yet available"
            );
        }
        let native = self.tag(context.area, context.forced);
        let tag = self
            .effective_tag(context.area, context.forced)
            .ok_or("weather folder and validated default are absent")?;
        let lighting = self
            .lighting_tag(context.area, tag)
            .ok_or("weather has no validated lighting")?;
        if native.is_none() && self.warned_missing != Some((context.area, context.forced)) {
            log::warn!(
                "area{} requested weather{:?} and suny are absent; retaining validated environment{}",
                context.area,
                context.forced,
                String::from_utf8_lossy(&tag)
            );
            self.warned_missing = Some((context.area, context.forced));
        } else if native.is_some() {
            self.warned_missing = None;
        }
        let effects = self
            .cache
            .effects
            .get(&context.area)
            .and_then(|folders| folders.get(&tag));
        let selection = Selection {
            area: context.area,
            tag,
            source: effects.map_or(0, |effects| effects.source),
        };
        // re731: the folder's sound programs start with a new owner only.
        let programs = (self.owners.selected() != Some(selection))
            .then(|| {
                self.cache
                    .audio
                    .folders
                    .get(&context.area)
                    .and_then(|f| f.get(&tag))
                    .filter(|f| !f.programs.is_empty())
                    .cloned()
                    .map(std::sync::Arc::new)
            })
            .flatten();
        let changed = self.owners.select_with_audio(
            selection,
            effects,
            programs,
            context.tick,
            context.transition,
            camera,
            context.light,
            context.day_phase,
        )?;
        if changed {
            if self.owners.owner_count() == 1 {
                self.owner_lighting.clear();
            }
            self.owner_lighting.push((selection, lighting));
        }
        let retired = self
            .owner_lighting
            .len()
            .saturating_sub(self.owners.owner_count());
        self.owner_lighting.drain(..retired).for_each(drop);
        self.lighting_fallback = Some((context.area, lighting));
        if changed {
            if let Some(effects) = effects {
                for diagnostic in &effects.diagnostics {
                    log::warn!(
                        "owned weather {:?}: {diagnostic}",
                        String::from_utf8_lossy(&tag)
                    );
                }
            }
        }
        Ok(())
    }
    /// Sky and full-density precipitation share the scene camera and selected
    /// environment. Distinct owners retain independent generator lifetimes.
    pub fn renderers<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        sample: Sample,
        context: Context,
    ) -> Result<Vec<&'a mut MeshRenderer>, String> {
        self.renderers_matching(device, queue, format, sample, context, None)
            .map(|(renderers, _)| renderers)
    }
    /// re738: [`Self::renderers`] and this frame's screen effects (for
    /// [`renderer::mesh::MeshRenderer::set_screen_effects`]).
    #[allow(clippy::type_complexity)]
    /// The point lights of the weather's light particles, in engine world
    /// space (the weather draws' Y flip), for dynamic lighting.
    pub fn point_lights(&self, out: &mut crate::particle_lights::ParticleLights) {
        let lights = self.owners.lights();
        out.add(
            lights.iter().map(|(name, light)| (*name, light)),
            Mat4::from_scale(Vec3::new(1., -1., 1.)),
            renderer::lighting::LightKind::Local,
        );
    }
    pub fn renderers_and_screen<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        sample: Sample,
        context: Context,
    ) -> Result<
        (
            Vec<&'a mut MeshRenderer>,
            Option<renderer::screen_effects::ScreenEffects>,
        ),
        String,
    > {
        self.renderers_matching(device, queue, format, sample, context, None)
    }
    /// Diagnostic/capture pass using the identical owner and batching paths.
    /// Filtering draw classes does not remove or resimulate retained particles.
    pub fn renderers_for_kind<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        sample: Sample,
        context: Context,
        kind: asset_cache::original_emote_particle::VisualKind,
    ) -> Result<Vec<&'a mut MeshRenderer>, String> {
        self.renderers_matching(device, queue, format, sample, context, Some(kind))
            .map(|(renderers, _)| renderers)
    }
    fn renderers_matching<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        sample: Sample,
        context: Context,
        kind: Option<asset_cache::original_emote_particle::VisualKind>,
    ) -> Result<
        (
            Vec<&'a mut MeshRenderer>,
            Option<renderer::screen_effects::ScreenEffects>,
        ),
        String,
    > {
        self.select(context)?;
        let camera = source_camera(context.view_projection, context.eye)?;
        let mut frames = self.owners.frames(camera)?;
        self.screen = self.screen_effects_of(&mut frames, camera, context.eye)?;
        if let Some(kind) = kind {
            for frame in &mut frames {
                frame.retain_kind(kind)?;
            }
        }
        self.last_quads = frames.iter().map(|frame| frame.draws.len()).sum();
        upload_sky(&mut self.sky, device, queue, format, sample, context.eye)?;
        let screen = (!self.screen.is_empty()).then(|| self.screen.clone());
        let mut renderers = self.batches.update(device, queue, format, &frames)?;
        if sample.sky_enabled && self.draw_sky {
            if let Some(sky) = &mut self.sky {
                renderers.push(sky);
            }
        }
        Ok((renderers, screen))
    }

    /// re738: this frame's Classic screen effects (lens flares and glares
    /// of kind 0x39, update-0x60 screen flashes) for the scene renderer
    /// ([`renderer::mesh::MeshRenderer::set_screen_effects`]); empty when
    /// none is live. Set by [`Self::renderers`].
    pub fn screen_effects(&self) -> Option<renderer::screen_effects::ScreenEffects> {
        (!self.screen.is_empty()).then(|| self.screen.clone())
    }

    /// Take the flare draws out of `frames` (they are not batched meshes)
    /// and gather the owners' flashes, in engine world coordinates.
    fn screen_effects_of(
        &mut self,
        frames: &mut [asset_cache::weather::runtime::Frame],
        camera: Camera,
        eye: Vec3,
    ) -> Result<renderer::screen_effects::ScreenEffects, String> {
        use asset_cache::original_emote_particle::Section;
        let flip = |p: Vec3| Vec3::new(p.x, -p.y, p.z);
        let mut flares = Vec::new();
        for frame in frames.iter_mut() {
            for draw in frame.take_flares()? {
                let key = (frame.resource, draw.visual);
                if !self.flare_visuals.contains_key(&key) {
                    let Some(visual) = frame
                        .particles
                        .visuals()
                        .get(draw.visual)
                        .and_then(FlareVisual::of)
                    else {
                        continue;
                    };
                    if self.flare_visuals.len() > 64 {
                        self.flare_visuals.clear();
                    }
                    self.flare_visuals.insert(key, visual);
                }
                let visual = &self.flare_visuals[&key];
                // The glare colour: init 0x4B word 2, bytes R, G, B.
                let glare = frame
                    .particles
                    .generators()
                    .get(draw.generator)
                    .and_then(|g| {
                        g.ops(Section::Init)
                            .iter()
                            .rev()
                            .find(|op| op.code() == 0x4b)
                            .and_then(|op| op.args().get(2).copied())
                    })
                    .unwrap_or(0)
                    .to_le_bytes();
                let source = flip(draw.matrix.w_axis.truncate());
                flares.push(renderer::screen_effects::Flare {
                    direction: (source - eye).to_array(),
                    texture: key.0.rotate_left(16) ^ key.1 as u64,
                    image: visual.image.clone(),
                    vertices: visual.vertices.as_ref().clone(),
                    factor: draw.tint[3],
                    glare: [glare[0], glare[1], glare[2]],
                });
            }
        }
        let flashes = self
            .owners
            .screen_flashes()
            .iter()
            .map(|flash| screen_flash(flash, camera))
            .collect();
        Ok(renderer::screen_effects::ScreenEffects {
            flares,
            flashes,
            sky_range: SKY_RANGE,
        })
    }

    pub fn sky<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        sample: Sample,
        eye: Vec3,
    ) -> Result<Option<&'a mut MeshRenderer>, String> {
        upload_sky(&mut self.sky, device, queue, format, sample, eye)?;
        Ok(if sample.sky_enabled && self.draw_sky {
            self.sky.as_mut()
        } else {
            None
        })
    }
}

fn upload_sky(
    sky: &mut Option<MeshRenderer>,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    sample: Sample,
    eye: Vec3,
) -> Result<(), String> {
    if !sample.sky_enabled {
        return Ok(());
    }
    let mesh = gradient(sample);
    let renderer = sky.get_or_insert_with(|| {
        let mut renderer = MeshRenderer::new_with_cull(device, format, None);
        renderer.upload_dynamic(device, queue, &mesh);
        renderer.set_unlit(true);
        renderer.set_fog_enabled(false);
        renderer
    });
    renderer.update_dynamic(queue, &mesh)?;
    renderer.set_model(Mat4::from_translation(eye));
    Ok(())
}

/// The ordinary global fog uses environment set two. The fallback sun/moon
/// direction remains authored when the owned record provides colors only.
/// The rig is the world group's (terrain and world meshes): its colours
/// times the world intensity float 0x44, ambient unscaled
/// (SPEC-world-actor-light-intensity §3).
pub fn lighting(sample: Sample, phase: f32, daylight: f32) -> (Lighting, LightRig) {
    lighting_with(sample, phase, daylight, None)
}

/// [`lighting`], with re887's sun and moon (Settings > Graphics > Dynamic
/// lighting) when `sky` is given: the zone's own colours from the
/// directions the sun and moon actually stand in ([`celestial_rig`]); the
/// scene light points at whichever of them lights the scene.
pub fn lighting_with(
    sample: Sample,
    phase: f32,
    daylight: f32,
    sky: Option<&renderer::lighting::Celestial>,
) -> (Lighting, LightRig) {
    let mut light = Lighting::day_night(phase, daylight);
    let group = sample.lights[1];
    // re734: with the sky dome enabled (record byte 0x5E > 2) the clear
    // colour is ring 0, else the 0x4C background (SPEC-weather-sky-raster-
    // re734 §3).
    light.sky = display(if sample.sky_enabled {
        sample.sky_colors[0]
    } else {
        sample.background
    });
    light.fog_color = Some(display(group.fog));
    light.fog = fog_range(group);
    let Some(sky) = sky else {
        return (light, group_rig(group, phase, Lit::World));
    };
    let rig = celestial_rig(group, Lit::World, sky);
    let lit = if sky.sun[1] > 0. {
        rig.lights[0]
    } else {
        rig.lights[1]
    };
    if Vec3::from(lit.0).length_squared() > 1e-8 {
        light.direction = lit.0;
    }
    (light, rig)
}

/// re887: the direction the night light comes from: the moon while it is
/// up, else (as the zone's own rig does) the point opposite the sun.
fn night_direction(sky: &renderer::lighting::Celestial) -> [f32; 3] {
    let moon = Vec3::from(sky.moon);
    let opposite = -Vec3::from(sky.sun);
    opposite
        .lerp(moon, sky.moon_up)
        .try_normalize()
        .unwrap_or(Vec3::Y)
        .to_array()
}

/// re887: one light group as a rig lit from the sun and moon (Settings >
/// Graphics > Dynamic lighting > Sun and moon direction). The colours are
/// the group's own (A by the sun, B by night), B scaled by the moon's
/// light; only the directions change. ENGINE: the sun and moon paths
/// ([`renderer::lighting::celestial`]) and the moon-phase scale.
pub fn celestial_rig(
    group: formats::weather::LightGroup,
    lit: Lit,
    sky: &renderer::lighting::Celestial,
) -> LightRig {
    let scaled = |colour: [f32; 3]| colour.map(|c| c * group.intensity);
    let night = night_direction(sky);
    let moon = scaled(group.secondary).map(|c| c * sky.moon_light);
    let off = ([0., 1., 0.], [0.; 3]);
    let (ambient, lights) = match lit {
        Lit::World => (
            group.ambient.map(|a| (128. * a).trunc() / 255.),
            [(sky.sun, scaled(group.direct)), (night, moon), off, off],
        ),
        Lit::Actor => {
            let selected = if sky.sun[1] < 0. {
                (night, moon)
            } else {
                (sky.sun, scaled(group.direct))
            };
            (group.ambient, [selected, off, off, off])
        }
    };
    LightRig {
        display_referred: true,
        lift: 0.,
        ambient,
        lights,
    }
}

/// re887: an indoor or underground area: one whose zone weather is only
/// the indoor darkness, glare or aura sets (the built-in zone weather
/// table), else, for an area that table does not list, one without a sky
/// dome in its weather record. No sun or moon lights or shadows it.
pub fn indoor(area: u16, sample: &Sample) -> bool {
    let table = world_core::zone_weather::table();
    if table.weathers(area).is_some() {
        !table.outdoor(area)
    } else {
        !sample.sky_enabled
    }
}

/// ENGINE: how much a fully roofed spot's dark surfaces are brightened at
/// 100 % (`renderer::mesh::LightRig::lift`).
const INDOOR_LIFT: f32 = 1.2;

/// ENGINE: the light rig's lift where `roofed` (0 open sky to 1 a cave or a
/// hall) at `percent` of [`INDOOR_LIFT`] (Settings > Graphics > Indoor
/// light). The install's own light is not changed: its dungeons are dark by
/// their baked shading, which swallows any light added to them.
pub fn indoor_lift(roofed: f32, percent: u16) -> f32 {
    (INDOOR_LIFT * f32::from(percent) / 100. * roofed.clamp(0., 1.)).min(LightRig::MAX_LIFT)
}

/// re734: an owned record colour (a display value, byte / 255) as the
/// linear colour the engine's sRGB target presents as that same value. The
/// client composes in display values (no sRGB conversion anywhere), so a
/// flat record colour (sky ring, background, fog) is decoded once here.
pub fn display(colour: [f32; 3]) -> [f32; 3] {
    colour.map(|c| {
        let c = c.max(0.);
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// One light group's fog range (near, far). The owned per-area accessor
/// scales both endpoints, then repairs an unordered span to one unit beyond
/// its near plane; the world and actors use the same rule, each with its own
/// group (SPEC-world-actor-light-intensity §8.4). Ordinary presentation uses
/// a unit distance scale; the source records remain unchanged.
fn fog_range(group: formats::weather::LightGroup) -> [f32; 2] {
    let far = if group.far <= group.near {
        group.near + 1.
    } else {
        group.far
    };
    // No negative near planes occur in the owned census. Preserve the
    // renderer's nonnegative-domain guard for malformed custom caches.
    if group.near >= 0. {
        [group.near, far]
    } else {
        [1e9, 1e9 + 1.]
    }
}

/// How one ordinary actor (character, NPC, monster, and the weapons it
/// holds) is lit: a light rig and its own fog range. The fog colour stays
/// the frame's world fog colour for every actor (SPEC-world-actor-light-
/// intensity §4, §8.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorLight {
    pub rig: LightRig,
    pub fog: [f32; 2],
}

/// The frame's two actor lights: the actor group, which lights every actor
/// by default, and the world group, which lights an actor an event switched
/// to it (op 0x59 sub 7 / 8, SPEC-world-actor-light-intensity §8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorLights {
    pub actor: ActorLight,
    pub world: ActorLight,
}

impl ActorLights {
    /// Both lights with the indoor lift ([`indoor_lift`]).
    pub fn lifted(mut self, lift: f32) -> Self {
        self.actor.rig.lift = lift;
        self.world.rig.lift = lift;
        self
    }
    /// The light of one actor: the world group's when `world`, else the
    /// actor group's.
    pub fn select(&self, world: bool) -> ActorLight {
        if world {
            self.world
        } else {
            self.actor
        }
    }
}

/// Both actor lights of a weather sample. The actor group (record 0x0C
/// colour A, 0x10 colour B or direction, 0x14 ambient, fog near 0x20 / far
/// 0x1C) has its colours times the actor intensity float 0x24; the world
/// group is the world rig (× 0x44) with the world fog range. Ambient is
/// never scaled (SPEC-world-actor-light-intensity §2, §4).
pub fn actor_lights(sample: Sample, phase: f32) -> ActorLights {
    actor_lights_with(sample, phase, None)
}

/// [`actor_lights`], lit from re887's sun and moon when `sky` is given.
pub fn actor_lights_with(
    sample: Sample,
    phase: f32,
    sky: Option<&renderer::lighting::Celestial>,
) -> ActorLights {
    let light = |group: formats::weather::LightGroup| ActorLight {
        rig: match sky {
            Some(sky) => celestial_rig(group, Lit::Actor, sky),
            None => group_rig(group, phase, Lit::Actor),
        },
        fog: fog_range(group),
    };
    ActorLights {
        actor: light(sample.lights[0]),
        world: light(sample.lights[1]),
    }
}

/// The light rig of ordinary actors: the actor group of [`actor_lights`].
pub fn actor_rig(sample: Sample, phase: f32) -> LightRig {
    actor_lights(sample, phase).actor.rig
}

/// Light one ordinary actor renderer with `light`: its rig, and its own fog
/// range under the scene's fog colour. Without a weather sample (`None`) both
/// are cleared, so the actor follows the scene lighting and fog with s = 1.
/// Every path that draws ordinary actors uses this one rule.
pub fn light_actor(renderer: &mut MeshRenderer, light: Option<ActorLight>) -> &mut MeshRenderer {
    // Characters, NPCs, creatures and what they hold take the optional rim
    // light (an engine enhancement; no effect while it is off).
    renderer.set_rim_lit(true);
    let applied = renderer
        .set_light_rig(light.map(|l| l.rig))
        .and_then(|()| renderer.set_fog_range(light.map(|l| l.fog)));
    if let Err(error) = applied {
        log::warn!("actor weather light refused: {error}");
        renderer
            .set_light_rig(None)
            .expect("clearing an actor light rig");
        renderer
            .set_fog_range(None)
            .expect("clearing an actor fog range");
    }
    renderer
}

/// How a sub-area model is lit while its area's `ev10` environment is
/// current (SPEC-event-host-state §6.4): that environment's world group
/// (the one the zone's world meshes use from the zone's own records) as
/// the model's rig, fog range and fog colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvironmentLight {
    pub rig: LightRig,
    pub fog: [f32; 2],
    pub fog_color: [f32; 3],
}

/// `environment` sampled with `weather` (its own folder, else its `suny`)
/// at the day `phase`. `None` when it has neither.
pub fn environment_light(
    environment: &formats::weather::Area,
    weather: u8,
    phase: f32,
) -> Option<EnvironmentLight> {
    let sample = environment
        .sample(weather, false, phase.rem_euclid(1.) * 1440.)
        .ok()?;
    let group = sample.lights[1];
    Some(EnvironmentLight {
        rig: group_rig(group, phase, Lit::World),
        fog: fog_range(group),
        fog_color: display(group.fog),
    })
}

/// Light the sub-area model's renderer with its environment, or (`None`)
/// with the scene's light, fog and fog colour.
pub fn light_sub_area(
    renderer: &mut MeshRenderer,
    light: Option<EnvironmentLight>,
) -> &mut MeshRenderer {
    let applied = renderer
        .set_light_rig(light.map(|l| l.rig))
        .and_then(|()| renderer.set_fog_range(light.map(|l| l.fog)))
        .and_then(|()| renderer.set_fog_color(light.map(|l| l.fog_color)));
    if let Err(error) = applied {
        log::warn!("sub-area environment light refused: {error}");
        renderer.set_light_rig(None).expect("clearing a light rig");
        renderer.set_fog_range(None).expect("clearing a fog range");
        renderer.set_fog_color(None).expect("clearing a fog colour");
    }
    renderer
}

/// Which owned light builder lights a draw (SPEC-weather-night-lighting-
/// re734 §1–§5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lit {
    /// Zone geometry (terrain, world meshes, a sub-area model): the fixed-
    /// function two-light pass, colour A and colour B each times the
    /// group's intensity, and the AMBIENT state packed trunc(128 a) / 255.
    World,
    /// An actor: one light, the selected colour times the intensity (A
    /// while the A ray points down, i.e. the sun is up; else B, opposite
    /// direction), ambient unscaled. The client eases the selected light
    /// over several updates; the engine takes its target.
    Actor,
}

/// One environment light group as a rig (display referred, re734): the
/// directional colours times the group's intensity float (plain multiply,
/// no clamp), the ambient per [`Lit`]. Directions: the record's (flag bit 0,
/// colour B black), else A toward (sin θ, −cos θ, 0) with θ = 2π × day
/// fraction and B opposite (SPEC-world-actor-light-intensity §2).
fn group_rig(group: formats::weather::LightGroup, phase: f32, lit: Lit) -> LightRig {
    let angle = phase * std::f32::consts::TAU;
    let direction = group.direction.unwrap_or([angle.sin(), -angle.cos(), 0.]);
    let opposite = direction.map(|d| -d);
    let scaled = |colour: [f32; 3]| colour.map(|c| c * group.intensity);
    let off = ([0., 1., 0.], [0.; 3]);
    let (ambient, lights) = match lit {
        Lit::World => (
            group.ambient.map(|a| (128. * a).trunc() / 255.),
            [
                (direction, scaled(group.direct)),
                (opposite, scaled(group.secondary)),
                off,
                off,
            ],
        ),
        Lit::Actor => {
            let selected = if direction[1] < 0. && group.direction.is_none() {
                (opposite, scaled(group.secondary))
            } else {
                (direction, scaled(group.direct))
            };
            (group.ambient, [selected, off, off, off])
        }
    };
    LightRig {
        display_referred: true,
        lift: 0.,
        ambient,
        lights,
    }
}

/// Source sky elevation stops run from horizon0 to zenith1, each multiplied
/// by pi/2. Azimuth sampling is tessellation policy; source ring colors stay
/// unchanged and interpolate through the GPU's ordinary vertex color path.
fn gradient(sample: Sample) -> MeshData {
    const SEGMENTS: usize = 48;
    let mut mesh = MeshData::new();
    for (elevation, color) in sample.sky_elevations.iter().zip(sample.sky_colors) {
        let angle = elevation * std::f32::consts::FRAC_PI_2;
        for segment in 0..=SEGMENTS {
            let azimuth = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            let point = Vec3::new(
                angle.cos() * azimuth.cos(),
                angle.sin(),
                angle.cos() * azimuth.sin(),
            ) * 1500.;
            mesh.vertices.push(MeshVertex::new(
                point.to_array(),
                (-point.normalize()).to_array(),
                display(color),
            ));
        }
    }
    for ring in 0..7 {
        for segment in 0..SEGMENTS {
            let a = (ring * (SEGMENTS + 1) + segment) as u32;
            let b = a + (SEGMENTS + 1) as u32;
            mesh.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weather_default_and_generator_only_folders_preserve_validated_lighting() {
        use std::collections::BTreeMap;
        let record = |tint: u8| {
            let mut raw = [0; formats::weather::RECORD_BYTES];
            for offset in [0x1c, 0x3c] {
                raw[offset..offset + 4].copy_from_slice(&100f32.to_le_bytes());
            }
            raw[0x4c..0x50].fill(tint);
            formats::weather::Record { minute: 720, raw }
        };
        let cache = asset_cache::weather::Cache {
            areas: BTreeMap::from([
                (
                    111,
                    formats::weather::Area {
                        folders: BTreeMap::from([
                            (*b"clod", vec![record(20)]),
                            (*b"snow", vec![record(80)]),
                        ]),
                    },
                ),
                (
                    112,
                    formats::weather::Area {
                        folders: BTreeMap::from([(*b"suny", vec![record(40)])]),
                    },
                ),
            ]),
            effects: BTreeMap::from([
                (
                    111,
                    BTreeMap::from([(
                        *b"rain",
                        asset_cache::weather::Effects {
                            source: 1,
                            ..Default::default()
                        },
                    )]),
                ),
                (
                    112,
                    BTreeMap::from([(
                        *b"rain",
                        asset_cache::weather::Effects {
                            source: 2,
                            ..Default::default()
                        },
                    )]),
                ),
            ]),
            ..Default::default()
        };
        let mut weather = Weather::from_cache(cache.clone());
        assert_eq!(
            weather.normal_weather(111),
            Some(2),
            "an area without fine/suny starts on its first validated ordinary tag"
        );
        assert_eq!(
            weather.sample(111, 0.5, None).unwrap().background,
            [20. / 255.; 3]
        );
        assert_eq!(
            weather.tag(111, Some(0)),
            None,
            "forced lookup still has only the native requested/suny path"
        );
        assert_eq!(weather.tag(112, Some(7)), Some(*b"suny"));
        assert_eq!(
            weather.tag(112, Some(6)),
            Some(*b"rain"),
            "generator-only folder presence is independent of HHMM records"
        );
        assert_eq!(
            weather.sample(112, 0.5, Some(6)).unwrap().background,
            [40. / 255.; 3]
        );
        let eye = Vec3::Z * 4.;
        let vp = renderer::perspective(0.9, 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        let mut context = Context {
            area: 111,
            forced: Some(12),
            tick: 0,
            day_phase: 0.5,
            view_projection: vp,
            eye,
            transition: 0,
            light: None,
        };
        weather.select(context).unwrap();
        context.tick = 1;
        context.forced = Some(0);
        weather.select(context).unwrap();
        assert_eq!(
            weather.owners.selected().unwrap().tag,
            *b"snow",
            "missing requested/suny retains the valid prior selection"
        );
        context.tick = 2;
        context.forced = Some(6);
        weather.select(context).unwrap();
        assert_eq!(weather.owners.selected().unwrap().tag, *b"rain");
        assert_eq!(
            weather.sample(111, 0.5, Some(6)).unwrap().background,
            [80. / 255.; 3]
        );
        let mut restored = Weather::from_cache(cache);
        restored.restore(weather.checkpoint()).unwrap();
        let persisted = weather.checkpoint_bytes().unwrap();
        restored.restore_checkpoint_bytes(&persisted).unwrap();
        assert_eq!(restored.checkpoint_bytes().unwrap(), persisted);
        let mut damaged = persisted.clone();
        damaged[0] ^= 1;
        assert!(restored.restore_checkpoint_bytes(&damaged).is_err());
        assert_eq!(
            restored.checkpoint_bytes().unwrap(),
            persisted,
            "failed CPU restore is atomic"
        );
        assert_eq!(
            restored.sample(111, 0.5, Some(6)).unwrap().background,
            [80. / 255.; 3],
            "retained lighting survives presenter restore"
        );
        context.forced = Some(2);
        context.transition = 50;
        weather.select(context).unwrap();
        context.tick = 3;
        weather.select(context).unwrap();
        let half = weather.sample(111, 0.5, Some(2)).unwrap().background;
        assert!(
            half.iter().all(|value| (*value - 50. / 255.).abs() < 1e-6),
            "generator-only predecessor keeps its original lighting through a timed blend"
        );
        context.tick = 10;
        weather.select(context).unwrap();
        context.tick = 4;
        context.transition = 0;
        weather.select(context).unwrap();
        assert_eq!(
            weather.owners.tick(),
            Some(4),
            "a same-world load does not leave the presenter permanently ahead of the host"
        );
        assert_eq!(
            weather.owners.owner_count(),
            1,
            "unpersisted future transition ownership was explicitly discarded"
        );
        assert_eq!(weather.owners.selected().unwrap().tag, *b"clod");
    }
    #[test]
    fn weather_camera_basis_preserves_actual_roll_and_camera_birth_forward() {
        let eye = Vec3::new(-260., 4., -317.);
        let view = Mat4::from_rotation_z(0.37) * Mat4::look_at_rh(eye, eye + Vec3::NEG_Z, Vec3::Y);
        let projection = renderer::perspective(0.9, 16. / 9., 0.05, 2500.);
        let camera = source_camera(projection * view, eye).unwrap();
        let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
        let expected = Mat4::from_scale(Vec3::new(-1., 1., 1.)) * view * flip;
        assert!(camera.view.abs_diff_eq(expected, 0.0001));
        let birth = camera
            .view
            .inverse()
            .transform_point3(Vec3::new(0., 0., -10.));
        let engine = flip.transform_point3(birth);
        assert!(engine.distance(eye + Vec3::NEG_Z * 10.) < 0.0001);
    }
    #[test]
    fn actor_lights_take_their_group_fog_range_and_the_switch_selects_the_world_group() {
        // SPEC-world-actor-light-intensity §8.4: each group's own near/far,
        // with the same unordered-span repair; the colour stays world fog.
        let group = |near: f32, far: f32, intensity: f32| formats::weather::LightGroup {
            direct: [0.5; 3],
            secondary: [0.1; 3],
            direction: Some([0., 1., 0.]),
            ambient: [0.2; 3],
            fog: [near / 100.; 3],
            near,
            far,
            intensity,
        };
        let sample = Sample {
            lights: [group(20., 200., 2.), group(5., 50., 1.5)],
            background: [0.; 3],
            sky_enabled: false,
            sky_colors: [[0.; 3]; 8],
            sky_elevations: [0.; 8],
        };
        let lights = actor_lights(sample, 0.5);
        assert_eq!(lights.actor.fog, [20., 200.]);
        assert_eq!(lights.world.fog, [5., 50.]);
        let (world_light, world_rig) = lighting(sample, 0.5, 1.);
        // re734: a switched actor takes the world group's colours through
        // the actor light builder (one selected light, ambient unscaled),
        // not the zone's two-light pass.
        assert_eq!(
            lights.world.rig,
            group_rig(sample.lights[1], 0.5, Lit::Actor)
        );
        assert_eq!(lights.world.rig.lights[0], world_rig.lights[0]);
        assert_eq!(lights.world.fog, world_light.fog);
        assert_eq!(
            world_light.fog_color,
            Some(display([0.05; 3])),
            "world fog colour"
        );
        assert_eq!(lights.actor.rig, actor_rig(sample, 0.5));
        assert_eq!(lights.actor.rig.lights[0].1, [1.; 3], "× 0x24");
        assert_eq!(lights.world.rig.lights[0].1, [0.75; 3], "× 0x44");
        assert_eq!(lights.select(false), lights.actor);
        assert_eq!(lights.select(true), lights.world);
        // An unordered actor span is repaired to near + 1, as the world's.
        let mut reversed = sample;
        reversed.lights[0] = group(30., 10., 1.);
        assert_eq!(actor_lights(reversed, 0.5).actor.fog, [30., 31.]);
        // The one per-actor rule sets both, and clears both without a sample.
        if let Some(gpu) = renderer::Headless::new() {
            let mut actor = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            light_actor(&mut actor, Some(lights.world));
            assert_eq!(actor.light_rig(), Some(lights.world.rig));
            assert_eq!(actor.fog_range(), Some([5., 50.]));
            light_actor(&mut actor, None);
            assert_eq!((actor.light_rig(), actor.fog_range()), (None, None));
        }
    }
    #[test]
    fn a_sub_area_environment_lights_its_model_with_its_own_world_group_and_fog() {
        // SPEC-event-host-state §6.4: the `ev10` folder's records, sampled
        // with the selected weather (else `suny`), give the model the
        // world group's rig, fog range and fog colour.
        let mut raw = [0u8; formats::weather::RECORD_BYTES];
        for (at, tint) in [(0x0c, 10u8), (0x2c, 60)] {
            raw[at..at + 16].fill(tint);
            raw[at + 16..at + 20].copy_from_slice(&80f32.to_le_bytes());
            raw[at + 20..at + 24].copy_from_slice(&8f32.to_le_bytes());
            raw[at + 24..at + 28].copy_from_slice(&1f32.to_le_bytes());
        }
        let mut env = formats::weather::Area::default();
        env.folders
            .insert(*b"suny", vec![formats::weather::Record { minute: 0, raw }]);
        // Rain (6) is absent: `suny` is used.
        let light = environment_light(&env, 6, 0.25).unwrap();
        let group = formats::weather::Record { minute: 0, raw }
            .sample()
            .unwrap()
            .lights[1];
        assert_eq!(light.rig, group_rig(group, 0.25, Lit::World));
        assert_eq!(light.fog, [8., 80.]);
        assert_eq!(light.fog_color, display([60. / 255.; 3]));
        assert!(environment_light(&formats::weather::Area::default(), 1, 0.).is_none());
        if let Some(gpu) = renderer::Headless::new() {
            let mut r = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            light_sub_area(&mut r, Some(light));
            assert_eq!(
                (r.light_rig(), r.fog_range()),
                (Some(light.rig), Some(light.fog))
            );
            light_sub_area(&mut r, None);
            assert_eq!((r.light_rig(), r.fog_range()), (None, None));
        }
    }
    #[test]
    fn weather_world_and_actor_rigs_scale_light_colours_by_their_group_intensity() {
        // SPEC-world-actor-light-intensity §2–§4: world rig × float 0x44,
        // actor rig × float 0x24, ambient never scaled, no clamp.
        let group = |direct: f32, ambient: f32, intensity: f32| formats::weather::LightGroup {
            direct: [direct, direct / 2., direct / 4.],
            secondary: [direct / 5.; 3],
            direction: Some([0., 1., 0.]),
            ambient: [ambient; 3],
            fog: [0.1; 3],
            near: 10.,
            far: 100.,
            intensity,
        };
        let sample = |actor: f32, world: f32| Sample {
            lights: [group(0.4, 0.3, actor), group(0.8, 0.2, world)],
            background: [0.; 3],
            sky_enabled: false,
            sky_colors: [[0.; 3]; 8],
            sky_elevations: [0.; 8],
        };
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
        let a = sample(2., 1.5);
        let (_, world) = lighting(a, 0.5, 1.);
        assert!(
            close(world.lights[0].1, [1.2, 0.6, 0.3]),
            "unclamped × 0x44"
        );
        assert!(close(world.lights[1].1, [0.24; 3]));
        // re734: the zone's AMBIENT state packs trunc(128 a) / 255.
        assert_eq!(world.ambient, [25. / 255.; 3], "world ambient packed");
        assert!(world.display_referred);
        let actor = actor_rig(a, 0.5);
        assert!(
            close(actor.lights[0].1, [0.8, 0.4, 0.2]),
            "actor group × 0x24"
        );
        // re734: actors take one light (the record direction: colour A).
        assert_eq!(actor.lights[1].1, [0.; 3]);
        assert_eq!(actor.ambient, [0.3; 3], "actor ambient unscaled");
        assert_eq!(actor.lights[0].0, [0., 1., 0.]);
        // s = 1 leaves the record colours as they are.
        let (_, unit) = lighting(sample(1., 1.), 0.5, 1.);
        assert_eq!(unit.lights[0].1, group(0.8, 0.2, 1.).direct);
        // Blends interpolate s linearly with the colours: 1.5 → 0.5 at 0.25
        // gives s = 1.25 on the blended colour.
        let mixed = a.mix(sample(1., 0.5), 0.25);
        let (_, blended) = lighting(mixed, 0.5, 1.);
        assert!(close(blended.lights[0].1, [1., 0.5, 0.25]));
        let blended_actor = actor_rig(mixed, 0.5);
        assert!(close(blended_actor.lights[0].1, [0.7, 0.35, 0.175]));
        assert_eq!(blended.ambient, [25. / 255.; 3]);
        // Without a record direction the actor's light is A while the sun
        // is up (noon) and B, from the opposite side, while it is down.
        let mut timed = a;
        timed.lights[0].direction = None;
        let noon = actor_rig(timed, 0.5);
        assert!(close(noon.lights[0].1, [0.8, 0.4, 0.2]));
        assert!(noon.lights[0].0[1] > 0.99);
        let night = actor_rig(timed, 0.);
        assert!(close(night.lights[0].1, [0.16; 3]));
        assert!(night.lights[0].0[1] > 0.99, "B from above at midnight");
    }
    /// re887: the sun and moon option keeps the zone's own colours and
    /// ambient and only moves the lights: A by the sun, B by the moon (its
    /// light scaled by the phase); actors take the sun by day, the moon by
    /// night; without it the frame is the owned rig, unchanged.
    #[test]
    fn the_sun_and_moon_move_the_zone_lights_and_keep_their_colours() {
        let group = formats::weather::LightGroup {
            direct: [0.8, 0.7, 0.5],
            secondary: [0.2, 0.25, 0.4],
            direction: None,
            ambient: [0.3; 3],
            fog: [0.1, 0.2, 0.3],
            near: 10.,
            far: 100.,
            intensity: 1.5,
        };
        let sample = Sample {
            lights: [group; 2],
            background: [0.4; 3],
            sky_enabled: true,
            sky_colors: [[0.5; 3]; 8],
            sky_elevations: std::array::from_fn(|i| i as f32 / 7.),
        };
        for phase in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let owned = lighting(sample, phase, 1.);
            let unchanged = lighting_with(sample, phase, 1., None);
            assert_eq!(owned.1, unchanged.1);
            assert_eq!(owned.0.direction, unchanged.0.direction);
            let sky = renderer::lighting::celestial(phase, 100, true);
            let (light, rig) = lighting_with(sample, phase, 1., Some(&sky));
            let (_, own) = lighting(sample, phase, 1.);
            assert_eq!(rig.ambient, own.ambient, "the zone's own ambient");
            assert_eq!(rig.lights[0].1, own.lights[0].1, "A: the zone's colour");
            assert_eq!(rig.lights[0].0, sky.sun);
            assert_eq!(rig.lights[1].1, own.lights[1].1.map(|c| c * sky.moon_light));
            let night = Vec3::from(rig.lights[1].0);
            assert!((night.length() - 1.).abs() < 1e-4);
            // The scene light points at whichever lights the scene.
            let up = if sky.sun[1] > 0. {
                sky.sun
            } else {
                rig.lights[1].0
            };
            assert_eq!(light.direction, up);
            let actor = actor_lights_with(sample, phase, Some(&sky)).actor.rig;
            if sky.sun[1] > 0. {
                assert_eq!(actor.lights[0].0, sky.sun);
            } else {
                assert_eq!(actor.lights[0].0, rig.lights[1].0);
            }
        }
        // A new moon at midnight is below the horizon: the night light comes
        // from opposite the sun, dimmed.
        let dark = renderer::lighting::celestial(0., 0, true);
        let (_, rig) = lighting_with(sample, 0., 1., Some(&dark));
        assert!(rig.lights[1].0[1] > 0.8);
        assert!(rig.lights[1].1[2] < group.secondary[2] * group.intensity * 0.4);
    }

    #[test]
    fn owned_weather_sky_retains_ring_colors_and_separate_fog() {
        let group = formats::weather::LightGroup {
            direct: [1.; 3],
            secondary: [0.; 3],
            direction: Some([0., 1., 0.]),
            ambient: [0.2; 3],
            fog: [0.1, 0.2, 0.3],
            near: 10.,
            far: 100.,
            intensity: 0.,
        };
        let sample = Sample {
            lights: [group; 2],
            background: [0.4; 3],
            sky_enabled: true,
            sky_colors: std::array::from_fn(|i| [i as f32 / 7., 0., 0.]),
            sky_elevations: std::array::from_fn(|i| i as f32 / 7.),
        };
        let mesh = gradient(sample);
        assert_eq!(mesh.vertices.len(), 8 * 49);
        // re734: ring colours are display values, decoded once.
        assert_eq!(mesh.vertices[0].color, display(sample.sky_colors[0]));
        assert_eq!(mesh.vertices[7 * 49].color, display(sample.sky_colors[7]));
        assert!((display([0.5; 3])[0] - 0.21404).abs() < 1e-4);
        assert!(mesh.vertices[7 * 49].position[1] > 1499.);
        let (light, rig) = lighting(sample, 0.5, 1.);
        // The indoor lift: none under open sky or at 0 %.
        assert_eq!((indoor_lift(0., 300), indoor_lift(1., 0)), (0., 0.));
        assert!(indoor_lift(1., 100) > indoor_lift(0.5, 100));
        assert!(indoor_lift(1., u16::MAX) <= LightRig::MAX_LIFT);
        assert_eq!(light.sky, display(sample.sky_colors[0]), "dome on: ring 0");
        assert_eq!(light.fog_color, Some(display(group.fog)));
        assert_eq!(light.fog, [10., 100.]);
        assert_eq!(rig.ambient, [25. / 255.; 3]);
        let mut indoor = sample;
        indoor.lights[1].near = 168.3;
        indoor.lights[1].far = 0.;
        indoor.sky_enabled = false;
        let (light, _) = lighting(indoor, 0.5, 1.);
        assert_eq!(light.fog, [168.3, 169.3]);
        assert_eq!(
            light.sky,
            display(sample.background),
            "dome off: background"
        );
    }
}
