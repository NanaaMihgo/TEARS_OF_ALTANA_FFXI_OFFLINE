//! re713: live zone scenery behind the title (lobby) menu.
//!
//! The owned client of this install draws its 2D `loby1win` window behind
//! the title menu and loads no zone there (it loads the zone 133 stage only
//! for character select and creation). The scenery is therefore
//! **engine-authored**: a shot list (`FFXI_UI_SCENERY`, format
//! `FFXI_TITLE_SCENERY_V1`) over zone bundles already baked for the world,
//! each shot with an authored hour, a straight camera move and a duration.
//! Shots play in list order and loop; each fades in from and out to the
//! title's backdrop colour.
//!
//! Loading: one scene is resident on the GPU at a time. The next shot's
//! bundle is read and decoded on a worker thread while the current one
//! plays; it is uploaded only at the black point between the two fades, and
//! the current scene is dropped first. Only the visual mesh, the sky layer
//! and the water layers are kept from a bundle; nothing reads or writes
//! saves, and no world, session or authority is created.
//!
//! Lighting follows the packaged play rule for a zone without the weather
//! cache: the hour's `Lighting::day_night` and the bundle's own sky tinted
//! for that hour; water scrolls with the shot's clock. re725: the Settings
//! weather and sky apply here too ([`Weathering`]); a row's optional tenth
//! field names its area ordinal for the zone weather and Classic weather.
use crate::{sky::Sky, water::Water};
use engine::{mesh::MeshData, sky::SkyLayer, surface::MeshSurface, water::WaterLayer};
use glam::{Mat4, Vec3};
use renderer::{
    mesh::{Lighting, MeshRenderer},
    overlay::OverlayRenderer,
    GpuContext, GraphicsOptions, OffscreenFrame,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};
use world_core::clock::WorldClock;

pub const MAGIC: &str = "FFXI_TITLE_SCENERY_V1";
pub const ENV: &str = "FFXI_UI_SCENERY";
/// Fade in at the start of a shot and out at its end (seconds).
pub const FADE_SECONDS: f32 = 1.5;
/// A shot whose successor is still loading keeps moving at the same speed
/// for at most this fraction of its length past its authored end.
pub const OVERRUN: f32 = 0.5;
pub const MAX_SHOTS: usize = 32;
/// The backdrop colour always laid over the scenery (authored), so the
/// light key art, logo and copyright stay legible over bright zones.
pub const VEIL: f32 = 0.3;
const NEAR: f32 = 0.5;
const FAR: f32 = 2500.;
/// Game ticks per real second (the world clock's fixed 60 Hz).
const TICKS_PER_SECOND: f32 = 60.;
const TICKS_PER_MINUTE: u64 = 144;

/// One authored shot: a zone bundle seen at an hour along a straight move.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub name: String,
    pub bundle: PathBuf,
    /// Vana'diel minute of the day (0..1440) the shot is lit for.
    pub minute: u32,
    pub seconds: f32,
    /// Camera eye at the start and the end of the move (engine units).
    pub eye: [Vec3; 2],
    /// Look-at point at the start and the end of the move.
    pub target: [Vec3; 2],
    /// Vertical field of view, radians.
    pub fov: f32,
    /// re725: the zone's area ordinal (optional tenth field): its zone
    /// weather and owned Classic weather. Without it the Modern sky uses
    /// [`DEFAULT_WEATHER_AREA`]'s weathers and Classic weather is not drawn.
    pub area: Option<u16>,
}

/// re725: the area whose weather list a shot without an area uses for the
/// Modern sky (West Ronfaure: clear, sunny, cloudy, mist).
pub const DEFAULT_WEATHER_AREA: u16 = 100;

/// re725: the weather and sky for the scenery: the Settings choice and the
/// Classic presenter (when Classic weather is chosen and loaded).
pub struct Weathering<'a> {
    pub settings: crate::settings::AtmosphereSettings,
    pub weather: Option<&'a mut crate::weather::Weather>,
    /// A weather id shown instead of the schedule (captures; `None` in play).
    pub forced: Option<u8>,
}

impl Weathering<'_> {
    /// The pre-re725 scenery: no weather, the classic sky.
    pub fn none() -> Self {
        Self {
            settings: Default::default(),
            weather: None,
            forced: None,
        }
    }
}

impl Shot {
    /// The camera `t` seconds into the shot: linear along the move, carried
    /// on past the end (up to [`OVERRUN`]) while the next shot loads.
    pub fn camera(&self, t: f32) -> (Vec3, Vec3) {
        let u = (t / self.seconds).clamp(0., 1. + OVERRUN);
        (
            self.eye[0].lerp(self.eye[1], u),
            self.target[0].lerp(self.target[1], u),
        )
    }
    pub fn view(&self, t: f32, aspect: f32) -> (Mat4, Vec3) {
        let (eye, target) = self.camera(t);
        let aspect = if aspect.is_finite() && aspect > 0. {
            aspect
        } else {
            16. / 9.
        };
        (
            renderer::perspective(self.fov, aspect, NEAR, FAR)
                * Mat4::look_at_rh(eye, target, Vec3::Y),
            eye,
        )
    }
    /// The world clock the shot is lit by, `t` seconds in.
    pub fn clock(&self, t: f32) -> WorldClock {
        let ticks =
            u64::from(self.minute) * TICKS_PER_MINUTE + (t.max(0.) * TICKS_PER_SECOND) as u64;
        WorldClock::decode(ticks).unwrap_or_default()
    }
}

fn vec3(field: &str) -> Result<Vec3, String> {
    let parts: Vec<f32> = field
        .split(',')
        .map(|p| {
            p.trim()
                .parse::<f32>()
                .map_err(|_| format!("bad number in {field:?}"))
        })
        .collect::<Result<_, _>>()?;
    match parts[..] {
        [x, y, z] if x.is_finite() && y.is_finite() && z.is_finite() => Ok(Vec3::new(x, y, z)),
        _ => Err(format!("{field:?} is not x,y,z")),
    }
}

/// Parse a shot list. Bundle paths are relative to `base` (the list's
/// directory); absolute paths are refused.
pub fn parse(text: &str, base: &Path) -> Result<Vec<Shot>, String> {
    let mut lines = text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    if lines.next() != Some(MAGIC) {
        return Err(format!("title scenery list must start with {MAGIC}"));
    }
    let mut shots = Vec::new();
    for (row, line) in lines.enumerate() {
        let at = |e: String| format!("title scenery row {}: {e}", row + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let (fields, area) = match f.len() {
            9 => (&f[..], None),
            10 => (
                &f[..9],
                Some(
                    f[9].trim()
                        .parse::<u16>()
                        .map_err(|_| at(format!("area {:?} is not an ordinal", f[9])))?,
                ),
            ),
            n => {
                return Err(at(format!(
                    "expected 9 tab-separated fields (or 10 with the area), found {n}"
                )))
            }
        };
        let [name, bundle, hour, seconds, eye0, eye1, target0, target1, fov] = fields[..] else {
            unreachable!("nine fields");
        };
        if name.trim().is_empty() {
            return Err(at("empty name".into()));
        }
        let rel = Path::new(bundle);
        // `has_root`: on Windows a path such as `/abs/r.bin` is rooted but
        // not absolute, and joining it would still leave the list's folder.
        if bundle.is_empty() || rel.is_absolute() || rel.has_root() {
            return Err(at(format!("bundle {bundle:?} must be a relative path")));
        }
        let minute = hour
            .split_once(':')
            .and_then(|(h, m)| Some((h.parse::<u32>().ok()?, m.parse::<u32>().ok()?)))
            .filter(|(h, m)| *h < 24 && *m < 60)
            .map(|(h, m)| h * 60 + m)
            .ok_or_else(|| at(format!("hour {hour:?} is not HH:MM")))?;
        let seconds: f32 = seconds
            .parse()
            .ok()
            .filter(|s: &f32| s.is_finite() && *s >= 4. * FADE_SECONDS && *s <= 120.)
            .ok_or_else(|| at(format!("seconds {seconds:?} must be 6..=120")))?;
        let fov: f32 = fov
            .parse()
            .ok()
            .filter(|f: &f32| (10. ..=100.).contains(f))
            .ok_or_else(|| at(format!("fov {fov:?} must be 10..=100 degrees")))?;
        let eye = [vec3(eye0).map_err(at)?, vec3(eye1).map_err(at)?];
        let target = [vec3(target0).map_err(at)?, vec3(target1).map_err(at)?];
        if eye
            .iter()
            .zip(&target)
            .any(|(e, t)| e.distance(*t) < 1e-3 || (*t - *e).cross(Vec3::Y).length() < 1e-4)
        {
            return Err(at(
                "a camera looks at its own eye or straight up/down".into()
            ));
        }
        shots.push(Shot {
            name: name.to_string(),
            bundle: base.join(rel),
            minute,
            seconds,
            eye,
            target,
            fov: fov.to_radians(),
            area,
        });
    }
    if shots.is_empty() || shots.len() > MAX_SHOTS {
        return Err(format!("title scenery needs 1..={MAX_SHOTS} shots"));
    }
    Ok(shots)
}

pub fn read(path: &Path) -> Result<Vec<Shot>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("read title scenery {}: {e}", path.display()))?;
    parse(&text, path.parent().unwrap_or(Path::new(".")))
}

/// The list named by `FFXI_UI_SCENERY`, when set.
pub fn from_environment() -> Option<Result<Vec<Shot>, String>> {
    std::env::var_os(ENV).map(|path| read(Path::new(&path)))
}

/// The parts of a bundle the scenery draws.
pub struct Prepared {
    pub shot: usize,
    pub visual: (MeshData, MeshSurface),
    pub sky: Option<SkyLayer>,
    pub water: Vec<WaterLayer>,
}

/// Read one shot's bundle and keep only what the scenery draws.
pub fn prepare(index: usize, shot: &Shot) -> Result<Prepared, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&shot.bundle)?;
    let visual = bundle
        .visual
        .ok_or_else(|| format!("{}: bundle has no visual mesh", shot.name))?;
    Ok(Prepared {
        shot: index,
        visual,
        sky: bundle.sky,
        water: bundle.water,
    })
}

/// One background read at a time; dropping it abandons a read in flight.
pub struct Loader {
    rx: mpsc::Receiver<(usize, Result<Prepared, String>)>,
    tx: mpsc::Sender<(usize, Result<Prepared, String>)>,
    cancel: Arc<AtomicBool>,
    busy: Option<usize>,
}

impl Default for Loader {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            rx,
            tx,
            cancel: Arc::new(AtomicBool::new(false)),
            busy: None,
        }
    }
}

impl Loader {
    pub fn busy(&self) -> Option<usize> {
        self.busy
    }
    pub fn request(&mut self, index: usize, shot: Shot) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(index);
        let (tx, cancel) = (self.tx.clone(), self.cancel.clone());
        let spawned = std::thread::Builder::new()
            .name("title-scenery".into())
            .spawn(move || {
                let result = prepare(index, &shot);
                if !cancel.load(Ordering::Relaxed) {
                    let _ = tx.send((index, result));
                }
            });
        if let Err(error) = spawned {
            let _ = self
                .tx
                .send((index, Err(format!("title scenery thread: {error}"))));
        }
    }
    pub fn poll(&mut self) -> Option<(usize, Result<Prepared, String>)> {
        let got = self.rx.try_recv().ok()?;
        self.busy = None;
        Some(got)
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// What a [`Timeline`] step asks of its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Play,
    /// The screen is at the backdrop colour: show the prepared next shot.
    Swap,
}

/// Shot timing and fades, without any GPU or file work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    /// (shot length, seconds into it) of the shot on screen.
    current: Option<(f32, f32)>,
    /// When the fade-out began, in seconds into the shot.
    fade_out: Option<f32>,
}

impl Timeline {
    pub fn showing(&self) -> bool {
        self.current.is_some()
    }
    pub fn time(&self) -> f32 {
        self.current.map_or(0., |(_, t)| t)
    }
    /// Start a shot of `seconds` (fully covered, about to fade in).
    pub fn start(&mut self, seconds: f32) {
        self.current = Some((seconds, 0.));
        self.fade_out = None;
    }
    /// Advance by `dt`. `next_ready`: the next shot is prepared.
    pub fn advance(&mut self, dt: f32, next_ready: bool) -> Step {
        let dt = if dt.is_finite() {
            dt.clamp(0., 0.25)
        } else {
            0.
        };
        let Some((seconds, t)) = self.current.as_mut() else {
            return if next_ready { Step::Swap } else { Step::Play };
        };
        *t += dt;
        if self.fade_out.is_none() && next_ready && *t >= *seconds - FADE_SECONDS {
            self.fade_out = Some(*t);
        }
        // A successor that never arrives: the clock runs on and the camera
        // holds the end of its overrun (`Shot::camera`).
        match self.fade_out {
            Some(start) if *t - start >= FADE_SECONDS => Step::Swap,
            _ => Step::Play,
        }
    }
    /// How much of the backdrop colour covers the scene (1 = fully).
    pub fn cover(&self) -> f32 {
        let Some((_, t)) = self.current else {
            return 1.;
        };
        let fade_in = 1. - t / FADE_SECONDS;
        let fade_out = self.fade_out.map_or(0., |s| (t - s) / FADE_SECONDS);
        fade_in.max(fade_out).clamp(0., 1.)
    }
}

/// One shot's zone resident on the GPU.
pub struct Scene {
    pub shot: usize,
    world: MeshRenderer,
    sky: Option<Sky>,
    water: Vec<Water>,
}

impl Scene {
    pub fn upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        prepared: Prepared,
    ) -> Result<Self, String> {
        let Prepared {
            shot,
            visual: (mesh, surface),
            sky,
            water,
        } = prepared;
        let mut world = MeshRenderer::new(device, format);
        world.upload_dynamic(device, queue, &mesh);
        world.attach_surface(device, queue, &mesh, &surface)?;
        Ok(Self {
            shot,
            world,
            sky: sky
                .map(|layer| Sky::new(device, queue, format, layer))
                .transpose()?,
            water: water
                .into_iter()
                .map(|layer| Water::new(device, queue, format, layer))
                .collect::<Result<_, _>>()?,
        })
    }
    /// Draw to the window, then `overlays` in order, then (re902) the
    /// `stage` over them.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        ctx: &GpuContext,
        shot: &Shot,
        t: f32,
        graphics: GraphicsOptions,
        weathering: Weathering<'_>,
        overlays: &[&OverlayRenderer],
        stage: Option<renderer::mesh::Stage<'_>>,
    ) -> Result<(), String> {
        let aspect = ctx.config.width as f32 / ctx.config.height.max(1) as f32;
        let Self {
            world, sky, water, ..
        } = self;
        let gpu = (&ctx.device, &ctx.queue, ctx.config.format);
        let (camera, mut layers) = frame(
            world, sky, water, shot, t, aspect, graphics, weathering, gpu,
        )?;
        world.render_with_actors_overlays_and_stage(ctx, camera, &mut layers, overlays, stage);
        Ok(())
    }
    /// GPU milliseconds per offscreen frame (re725 timing; see
    /// `MeshRenderer::benchmark_frames`). `None` without timestamps.
    #[allow(clippy::too_many_arguments)]
    pub fn benchmark(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        shot: &Shot,
        t: f32,
        size: (u32, u32),
        graphics: GraphicsOptions,
        weathering: Weathering<'_>,
        samples: (u32, u32),
    ) -> Option<Vec<f64>> {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let Self {
            world, sky, water, ..
        } = self;
        let (camera, mut layers) = frame(
            world,
            sky,
            water,
            shot,
            t,
            aspect,
            graphics,
            weathering,
            (device, queue, format),
        )
        .ok()?;
        world.benchmark_frames(
            device,
            queue,
            camera,
            size,
            &mut layers,
            samples.0,
            samples.1,
        )
    }
    /// Draw offscreen (tests and shot authoring); `format` is the colour
    /// format the scene was uploaded for.
    #[allow(clippy::too_many_arguments)]
    pub fn render_offscreen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        shot: &Shot,
        t: f32,
        size: (u32, u32),
        graphics: GraphicsOptions,
        weathering: Weathering<'_>,
        overlays: &[&OverlayRenderer],
    ) -> Result<OffscreenFrame, String> {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let Self {
            world, sky, water, ..
        } = self;
        let (camera, mut layers) = frame(
            world,
            sky,
            water,
            shot,
            t,
            aspect,
            graphics,
            weathering,
            (device, queue, format),
        )?;
        Ok(
            world.render_offscreen_with_overlays(
                device,
                queue,
                camera,
                size,
                &mut layers,
                overlays,
            ),
        )
    }
}

/// Light `world` for `shot` at `t`; returns the camera and the layers drawn
/// over the zone (water, then sky).
type Framed<'a> = ((Mat4, Vec3), Vec<&'a mut MeshRenderer>);
type Gpu<'g> = (&'g wgpu::Device, &'g wgpu::Queue, wgpu::TextureFormat);
#[allow(clippy::too_many_arguments)]
fn frame<'a>(
    world: &mut MeshRenderer,
    sky: &'a mut Option<Sky>,
    water: &'a mut [Water],
    shot: &Shot,
    t: f32,
    aspect: f32,
    graphics: GraphicsOptions,
    weathering: Weathering<'a>,
    gpu: Gpu<'_>,
) -> Result<Framed<'a>, String> {
    let clock = shot.clock(t);
    let camera = shot.view(t, aspect);
    let (phase, daylight, ticks) = (clock.phase(), clock.daylight(), clock.ticks());
    world.set_graphics_options(graphics);
    world.set_backdrop(None);
    // re725: Classic weather lights the shot from the owned records when
    // the shot names its area; the Modern sky/weather follow the zone
    // weather. At the defaults neither applies (the re713 frame).
    let Weathering {
        settings,
        weather,
        forced,
    } = weathering;
    let classic = weather
        .filter(|_| settings.weather == crate::settings::WeatherEffects::Classic)
        .zip(shot.area)
        .and_then(|(weather, area)| {
            weather.set_normal_mode(true);
            weather.set_schedule_override(forced);
            let sample = weather.sample_at(area, phase, None, ticks)?;
            Some((weather, area, sample))
        });
    let (mut lighting, rig) = match &classic {
        Some((_, _, sample)) => {
            let (l, r) = crate::weather::lighting(*sample, phase, daylight);
            (l, Some(r))
        }
        None => (Lighting::day_night(phase, daylight), None),
    };
    let atmosphere = crate::modern_atmosphere::frame(
        &crate::modern_atmosphere::Inputs {
            settings,
            area: Some(shot.area.unwrap_or(DEFAULT_WEATHER_AREA)),
            tick: ticks,
            phase,
            forced,
            owned_lighting: classic.is_some(),
        },
        &mut lighting,
    );
    let modern_sky = atmosphere.is_some_and(|a| a.sky.is_some());
    world.set_lighting(lighting)?;
    world.set_light_rig(rig)?;
    world.set_atmosphere(atmosphere);
    let mut layers: Vec<&mut MeshRenderer> = Vec::new();
    layers.extend(water.iter_mut().map(|w| w.update(ticks)));
    if let Some((weather, area, sample)) = classic {
        weather.set_draw_sky(!modern_sky);
        let context = crate::weather::Context {
            area,
            forced: None,
            tick: ticks,
            day_phase: phase,
            view_projection: camera.0,
            eye: camera.1,
            transition: 0,
            light: asset_cache::original_emote_particle::zone_light(
                sample.lights[1].ambient,
                &[sample.lights[1].direct, sample.lights[1].secondary],
            ),
        };
        let (device, queue, format) = gpu;
        match weather.renderers_and_screen(device, queue, format, sample, context) {
            Ok((renderers, screen)) => {
                layers.extend(renderers);
                // re738: lens flares, glare and screen flashes.
                world.set_screen_effects(screen);
            }
            Err(error) => {
                world.set_screen_effects(None);
                log::warn!("title scenery owned weather: {error}")
            }
        }
    } else {
        world.set_screen_effects(None);
        if let Some(sky) = sky.as_mut().filter(|_| !modern_sky) {
            layers.push(sky.update(camera.1, phase)?);
        }
    }
    Ok((camera, layers))
}

/// The scenery player: the shot list, the background loader, the timeline
/// and the one resident scene.
pub struct TitleScenery {
    shots: Arc<Vec<Shot>>,
    loader: Loader,
    timeline: Timeline,
    scene: Option<Scene>,
    pending: Option<Prepared>,
    /// The next shot to read.
    next: usize,
    /// Reads failed in a row; when every shot has failed the scenery stops.
    failures: usize,
}

impl TitleScenery {
    /// Starts reading the first shot at once.
    pub fn new(shots: Arc<Vec<Shot>>) -> Self {
        let mut scenery = Self {
            shots,
            loader: Loader::default(),
            timeline: Timeline::default(),
            scene: None,
            pending: None,
            next: 0,
            failures: 0,
        };
        scenery.request_next();
        scenery
    }
    fn request_next(&mut self) {
        if self.pending.is_none() && self.loader.busy().is_none() && self.active() {
            let index = self.next % self.shots.len();
            self.loader.request(index, self.shots[index].clone());
        }
    }
    /// False once every shot in the list has failed to load in a row.
    pub fn active(&self) -> bool {
        self.failures < self.shots.len()
    }
    pub fn scene_shot(&self) -> Option<usize> {
        self.scene.as_ref().map(|s| s.shot)
    }
    /// How much of the backdrop colour lies over the scene: the fades, and
    /// never less than [`VEIL`] so the menus stay legible.
    pub fn cover(&self) -> f32 {
        if self.scene.is_some() {
            self.timeline.cover().max(VEIL)
        } else {
            1.
        }
    }
    /// Collect a finished read, advance the timeline and, at the black
    /// point, replace the resident scene with the prepared one. Returns
    /// whether a scene was replaced (re856: the caller hands the old one's
    /// memory and the prepared copies back).
    pub fn update(
        &mut self,
        dt: f32,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> bool {
        let mut swapped = false;
        if let Some((index, result)) = self.loader.poll() {
            self.next = index + 1;
            match result {
                Ok(prepared) => {
                    self.failures = 0;
                    self.pending = Some(prepared);
                }
                Err(error) => {
                    self.failures += 1;
                    log::warn!(
                        "title scenery shot {} ({}) unavailable: {error}",
                        index,
                        self.shots[index].name
                    );
                }
            }
        }
        let ready = self.pending.is_some();
        let step = if self.scene.is_some() {
            self.timeline.advance(dt, ready)
        } else if ready {
            Step::Swap
        } else {
            Step::Play
        };
        if step == Step::Swap {
            if let Some(prepared) = self.pending.take() {
                // Free the old scene before the new one is uploaded.
                self.scene = None;
                swapped = true;
                let index = prepared.shot;
                match Scene::upload(device, queue, format, prepared) {
                    Ok(scene) => {
                        log::info!(
                            "title scenery: shot {index} ({}) on screen",
                            self.shots[index].name
                        );
                        self.timeline.start(self.shots[index].seconds);
                        self.scene = Some(scene);
                    }
                    Err(error) => {
                        self.failures += 1;
                        log::warn!("title scenery shot {index} upload failed: {error}");
                    }
                }
            }
        }
        self.request_next();
        swapped
    }
    /// Draw the resident scene, then `overlays`. False when no scene is
    /// resident (the caller clears to the backdrop colour instead).
    pub fn render(
        &mut self,
        ctx: &GpuContext,
        graphics: GraphicsOptions,
        weathering: Weathering<'_>,
        overlays: &[&OverlayRenderer],
        stage: Option<renderer::mesh::Stage<'_>>,
    ) -> bool {
        let Some(scene) = self.scene.as_mut() else {
            return false;
        };
        let shot = &self.shots[scene.shot];
        if let Err(error) = scene.render(
            ctx,
            shot,
            self.timeline.time(),
            graphics,
            weathering,
            overlays,
            stage,
        ) {
            log::warn!("title scenery frame: {error}");
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str = "Ronfaure\tronfaure.bin\t07:30\t20\t0,10,0\t10,10,0\t0,0,-50\t10,0,-50\t45";

    #[test]
    fn parse_reads_rows_and_refuses_malformed_lists() {
        let base = Path::new("/pkg/ui");
        let text = format!(
            "# comment\n{MAGIC}\n{ROW}\n\n{}\n",
            ROW.replace("07:30", "18:00")
        );
        let shots = parse(&text, base).unwrap();
        assert_eq!(shots.len(), 2);
        assert_eq!(shots[0].bundle, Path::new("/pkg/ui/ronfaure.bin"));
        assert_eq!(shots[0].minute, 450);
        assert_eq!(shots[1].minute, 1080);
        assert_eq!(shots[0].seconds, 20.);
        assert!((shots[0].fov - 45f32.to_radians()).abs() < 1e-6);
        assert_eq!(
            shots[0].eye,
            [Vec3::new(0., 10., 0.), Vec3::new(10., 10., 0.)]
        );

        let bad = |row: &str| parse(&format!("{MAGIC}\n{row}\n"), base).unwrap_err();
        assert!(parse(ROW, base).unwrap_err().contains(MAGIC));
        assert!(parse(MAGIC, base).unwrap_err().contains("1..="));
        assert!(bad(&ROW.replace("\t45", "")).contains("9 tab-separated"));
        // re725: an optional tenth field names the area ordinal.
        assert_eq!(shots[0].area, None);
        let with_area = parse(&format!("{MAGIC}\n{ROW}\t100\n"), base).unwrap();
        assert_eq!(with_area[0].area, Some(100));
        assert!(bad(&format!("{ROW}\tWest")).contains("ordinal"));
        assert!(bad(&format!("{ROW}\t100\tx")).contains("found 11"));
        assert!(bad(&ROW.replace("ronfaure.bin", "/abs/r.bin")).contains("relative"));
        assert!(bad(&ROW.replace("07:30", "24:00")).contains("HH:MM"));
        assert!(bad(&ROW.replace("\t20\t", "\t5\t")).contains("6..=120"));
        assert!(bad(&ROW.replace("\t45", "\t5")).contains("10..=100"));
        assert!(bad(&ROW.replace("0,10,0\t10", "0,1\t10")).contains("x,y,z"));
        assert!(bad(&ROW.replace("0,0,-50\t", "0,10,0\t")).contains("own eye"));
        assert!(bad(&ROW.replace("0,0,-50\t", "0,-5,0\t")).contains("straight"));
    }

    #[test]
    fn shot_camera_moves_linearly_and_carries_on_past_its_end() {
        let shot = parse(&format!("{MAGIC}\n{ROW}\n"), Path::new(".")).unwrap()[0].clone();
        assert_eq!(shot.camera(0.).0, Vec3::new(0., 10., 0.));
        assert_eq!(shot.camera(10.).0, Vec3::new(5., 10., 0.));
        assert_eq!(shot.camera(20.).1, Vec3::new(10., 0., -50.));
        // Past the end it keeps the same speed, up to the overrun.
        assert_eq!(shot.camera(25.).0, Vec3::new(12.5, 10., 0.));
        assert_eq!(shot.camera(100.).0, Vec3::new(15., 10., 0.));
        let (vp, eye) = shot.view(0., 16. / 9.);
        assert!(vp.is_finite());
        assert_eq!(eye, Vec3::new(0., 10., 0.));
        // 07:30 is lit as morning; the clock runs at 60 ticks a second.
        let clock = shot.clock(0.);
        assert!((clock.phase() - 450. / 1440.).abs() < 1e-6);
        assert!(clock.daylight() > 0.3 && clock.daylight() < 0.6);
        let noon = Shot {
            minute: 720,
            ..shot.clone()
        };
        assert!(noon.clock(0.).daylight() > 0.99);
        assert_eq!(shot.clock(1.).ticks(), clock.ticks() + 60);
    }

    #[test]
    fn timeline_fades_in_waits_for_the_next_shot_and_swaps_at_black() {
        let mut line = Timeline::default();
        assert_eq!(line.cover(), 1.);
        assert_eq!(line.advance(0.1, false), Step::Play);
        assert_eq!(line.advance(0.1, true), Step::Swap);
        line.start(10.);
        assert_eq!(line.cover(), 1.);
        for _ in 0..3 {
            assert_eq!(line.advance(0.25, false), Step::Play);
        }
        assert!((line.cover() - 0.5).abs() < 1e-5);
        while line.time() < 8.4 {
            line.advance(0.2, false);
        }
        assert_eq!(line.cover(), 0.);
        // The next shot is not ready: no fade-out, the move overruns.
        while line.time() < 30. {
            assert_eq!(line.advance(0.25, false), Step::Play);
            assert_eq!(line.cover(), 0.);
        }
        // Ready: fade out over FADE_SECONDS, then swap.
        let mut steps = 0;
        while line.advance(0.1, true) == Step::Play {
            steps += 1;
            assert!(steps < 100);
        }
        assert!((14..=16).contains(&steps), "{steps}");
        assert!(line.cover() >= 1.);
        // Long or bad frame times are bounded.
        line.start(10.);
        line.advance(f32::NAN, true);
        line.advance(5., true);
        assert_eq!(line.time(), 0.25);
    }

    #[test]
    fn a_prepared_zone_draws_under_the_fade_and_the_fade_covers_it() {
        use engine::surface::{AlphaMode, RgbaImage, SurfaceVertex};
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        // A 200x200 red ground at y = 0, double-sided by winding both ways.
        let mut mesh = MeshData::new();
        let (a, b, c, d) = (
            [-100., 0., -100.],
            [100., 0., -100.],
            [100., 0., 100.],
            [-100., 0., 100.],
        );
        for (p, q, r) in [(a, b, c), (a, c, d), (a, c, b), (a, d, c)] {
            mesh.push_triangle(p, q, r, [0., 1., 0.], [1.; 3]);
        }
        let surface = MeshSurface {
            repeat: true,
            vertices: vec![
                SurfaceVertex {
                    uv: [0.5; 2],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::OPAQUE,
                    opacity: 1.,
                };
                mesh.vertices.len()
            ],
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![255, 0, 0, 255],
            }],
        };
        let prepared = Prepared {
            shot: 0,
            visual: (mesh, surface),
            sky: None,
            water: Vec::new(),
        };
        let mut scene = Scene::upload(&gpu.device, &gpu.queue, format, prepared).unwrap();
        let shot = parse(
            &format!("{MAGIC}\nG\tg.bin\t12:00\t18\t0,30,60\t0,30,50\t0,0,0\t0,0,0\t50\n"),
            Path::new("."),
        )
        .unwrap()
        .remove(0);
        let size = (64, 48);
        let frame = scene
            .render_offscreen(
                &gpu.device,
                &gpu.queue,
                format,
                &shot,
                0.,
                size,
                GraphicsOptions::default(),
                Weathering::none(),
                &[],
            )
            .unwrap();
        let ground = frame.pixel(32, 30);
        assert!(ground[0] > 2 * ground[1].max(ground[2]), "{ground:?}");
        // The noon sky (the frame clear) above the horizon is not red.
        let sky = frame.pixel(32, 1);
        assert!(sky[2] > sky[0], "{sky:?}");
        // A full-cover fade layer in the backdrop colour hides the zone.
        let mut fade = OverlayRenderer::new(&gpu.device, format);
        fade.upload(
            &gpu.device,
            &gpu.queue,
            size,
            &[10, 11, 18, 255].repeat(64 * 48),
        )
        .unwrap();
        fade.set_alpha(1.);
        let covered = scene
            .render_offscreen(
                &gpu.device,
                &gpu.queue,
                format,
                &shot,
                0.,
                size,
                GraphicsOptions::default(),
                Weathering::none(),
                &[&fade],
            )
            .unwrap();
        assert_eq!(covered.pixel(32, 30), [10, 11, 18, 255]);
        fade.set_alpha(VEIL);
        let veiled = scene
            .render_offscreen(
                &gpu.device,
                &gpu.queue,
                format,
                &shot,
                0.,
                size,
                GraphicsOptions::default(),
                Weathering::none(),
                &[&fade],
            )
            .unwrap()
            .pixel(32, 30);
        assert!(veiled[0] < ground[0] && veiled[0] > 10, "{veiled:?}");
        // re725: the Modern sky and weather draw over the same shot, and
        // the default weathering returns to the identical re713 frame.
        let modern = Weathering {
            settings: crate::settings::AtmosphereSettings {
                weather: crate::settings::WeatherEffects::Modern,
                sky: crate::settings::SkyStyle::Modern,
                clouds: crate::settings::CloudQuality::Low,
                baked_shading: true,
            },
            weather: None,
            forced: None,
        };
        let drawn = scene
            .render_offscreen(
                &gpu.device,
                &gpu.queue,
                format,
                &shot,
                0.,
                size,
                GraphicsOptions::default(),
                modern,
                &[],
            )
            .unwrap();
        assert_ne!(drawn.pixels, frame.pixels);
        let sky = drawn.pixel(32, 1);
        // A bright noon sky near the horizon, not the red ground.
        assert!(sky[1] > 150 && sky[2] > 150, "{sky:?}");
        let again = scene
            .render_offscreen(
                &gpu.device,
                &gpu.queue,
                format,
                &shot,
                0.,
                size,
                GraphicsOptions::default(),
                Weathering::none(),
                &[],
            )
            .unwrap();
        assert_eq!(again.pixels, frame.pixels);
    }

    #[test]
    fn scenery_marks_itself_inactive_when_every_shot_fails() {
        let shots = parse(
            &format!(
                "{MAGIC}\n{ROW}\n{}\n",
                ROW.replace("ronfaure.bin", "missing-2.bin")
            ),
            Path::new("/nonexistent-re713"),
        )
        .unwrap();
        let mut scenery = TitleScenery::new(Arc::new(shots));
        // Drive the loader without a GPU: only failures arrive.
        for _ in 0..2 {
            let (index, result) = loop {
                if let Some(got) = scenery.loader.poll() {
                    break got;
                }
                std::thread::yield_now();
            };
            assert!(result.is_err());
            scenery.next = index + 1;
            scenery.failures += 1;
            scenery.request_next();
        }
        assert!(!scenery.active());
        assert_eq!(scenery.cover(), 1.);
        assert!(scenery.loader.busy().is_none());
    }
}
