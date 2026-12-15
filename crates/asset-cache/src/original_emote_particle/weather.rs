//! Selected weather owns direct generators independently of action schedules.
//! Ordinary precipitation uses full source clusters and fixed outdoor density.
//! Subquad random streams use the engine's SplitMix64, seeded per owner,
//! generator and parent particle. This deterministic adaptation preserves
//! source cube sampling and reverse xyz consumption without claiming the
//! original client's random sequence.
mod checkpoint;
#[cfg(test)]
mod day_rgb_tests;
pub mod lightning;
pub mod lightning_candidate;
pub(crate) mod mmb;
mod normal;
#[cfg(test)]
mod re738_tests;
pub(super) mod visibility;
use super::*;
use std::{collections::BTreeMap, sync::Arc};
pub(crate) use visibility::UpdateContext;

pub const MAX_WEATHER_QUADS: usize = 32_768;
/// re738: one update-0x60 screen-flash contribution of the latest update,
/// waiting for its update-0x53 visibility (SPEC-weather-lightning-
/// visibility-screen; SPEC-weather-census-re734 §5). The host decides
/// visibility from the scene depth over the 53 cube's footprint and the
/// screen-radius ramp from the projected point, then adds
/// `max(0, trunc(colour × screen ramp × distance))` per channel to the
/// frame's screen-colour accumulator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenFlash {
    /// The stored RGB bytes when 0x60 ran.
    pub colour: [u8; 3],
    /// The world-distance ramp (operands 0 and 1), already evaluated.
    pub distance: f32,
    /// The prepared view point Q (native view, looking down −Z, Y up).
    pub view: [f32; 3],
    /// The 53 cube's half-extent along the view axes.
    pub radius: f32,
    /// Boolean (multiplier 0) or coverage 53; either way only a nonzero
    /// result admits the contribution.
    pub boolean: bool,
    /// Squared screen-radius ramp bounds (operands 2 and 3), pixels².
    pub screen: [f32; 2],
    /// Whether an update 0x53 cube decides the visibility (`view`,
    /// `radius`); without one the flash always counts.
    pub probe: bool,
}
pub const MAX_SCREEN_FLASHES: usize = 64;
#[derive(Clone, Debug, PartialEq)]
pub struct DrawGroup {
    pub particle: u32,
    pub range: std::ops::Range<usize>,
    pub key: f32,
}
/// re731: the client's sun and moon positions in source space (Y down) for
/// the day fraction `day_phase`, around the camera eye. With
/// theta = day x 6.283, the moon lies 900 units from the eye opposite the
/// ray (sin theta, cos theta, 0), and the sun 1000 units opposite the ray at
/// theta + 3.1415 (wrapped into [-3.1415, 3.1415]): the sun is overhead at
/// noon and the moon at midnight. The optional environment angle (event
/// scheduler 0xC3) is zero here.
// The client uses these truncated constants, not the exact ones.
#[allow(clippy::approx_constant)]
pub fn celestial(eye: Vec3, day_phase: f32) -> [Vec3; 2] {
    let theta = day_phase * 6.283;
    let mut sun = theta + 3.1415;
    if sun > 3.1415 {
        sun -= 6.283;
    }
    if sun < -3.1415 {
        sun += 6.283;
    }
    let ray = |a: f32| Vec3::new(a.sin(), a.cos(), 0.);
    [eye - ray(sun) * 1000., eye - ray(theta) * 900.]
}
pub fn particle_queue_order(keys: &[f32]) -> Result<Vec<usize>, String> {
    mmb::queue_order(keys)
}
pub fn mmb_queue_order(keys: &[f32]) -> Result<Vec<usize>, String> {
    mmb::queue_order(keys)
}

/// Confirmed init56 coefficients. Shared quad scale never scales this volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterParameters {
    pub radius: f32,
    pub ellipsoid: Vec3,
    pub velocity: Vec3,
    pub radial_speed: f32,
    pub acceleration: Vec3,
    pub radial_acceleration: f32,
}
impl Default for ClusterParameters {
    fn default() -> Self {
        Self {
            radius: 0.,
            ellipsoid: Vec3::ONE,
            velocity: Vec3::ZERO,
            radial_speed: 0.,
            acceleration: Vec3::ZERO,
            radial_acceleration: 0.,
        }
    }
}
impl ClusterParameters {
    fn of(generator: &Generator) -> Result<Option<Self>, String> {
        if !generator.single_file() {
            return Ok(None);
        }
        if generator.create.kind != 0x0e || !generator.ops[1].iter().any(|op| op.code == 0x56) {
            return Err("only confirmed init56 type0E weather clusters are implemented".into());
        }
        if generator.ops[1]
            .iter()
            .any(|op| matches!(op.code, 0x4e | 0x4f))
        {
            return Err("auxiliary weather cluster geometry is not implemented".into());
        }
        let mut parameters = Self::default();
        for op in &generator.ops[1] {
            match op.code {
                0x02 => parameters.velocity = op.v3(0),
                0x06 => parameters.radius = op.f(0),
                0x07 => {
                    parameters.radius = op.f(0);
                    parameters.ellipsoid = op.v3(2);
                }
                0x08 => parameters.radial_speed = op.f(0),
                _ => (),
            }
        }
        for op in &generator.ops[2] {
            match op.code {
                0x03 => parameters.acceleration = op.v3(0),
                0x2c => parameters.radial_acceleration = op.f(0) - 1.,
                _ => (),
            }
        }
        if !parameters.radius.is_finite()
            || !parameters.ellipsoid.is_finite()
            || !parameters.velocity.is_finite()
            || !parameters.radial_speed.is_finite()
            || !parameters.acceleration.is_finite()
            || !parameters.radial_acceleration.is_finite()
        {
            return Err("nonfinite cluster parameters".into());
        }
        Ok(Some(parameters))
    }
    pub fn subquad(self, random: Vec3) -> Subquad {
        let direction = random.normalize_or_zero();
        Subquad {
            offset: random * self.radius * self.ellipsoid,
            direction,
            velocity: self.velocity + direction * self.radial_speed,
        }
    }
    pub fn position(self, quad: Subquad, age: f32) -> Vec3 {
        quad.offset
            + age * quad.velocity
            + 0.5 * age * age * (self.acceleration + self.radial_acceleration * quad.direction)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subquad {
    pub offset: Vec3,
    pub direction: Vec3,
    pub velocity: Vec3,
}

/// Camera-space matrices use the source Y-down frame. The decoder never
/// substitutes a player skeleton for a weather object.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub view: Mat4,
    /// Explicit engine option used when emitter0A supplies zero far distance.
    pub distance: f32,
}
impl Camera {
    pub(crate) fn valid(self) -> bool {
        self.view.is_finite()
            && self.view.determinant().abs() > 1e-6
            && self.distance.is_finite()
            && self.distance > 0.
    }
    pub(crate) fn eye(self) -> Vec3 {
        self.view.inverse().transform_point3(Vec3::ZERO)
    }
}

/// Clone is an exact retained presentation checkpoint, including PRNG and all
/// live birth frames. Disk integration is a separate host persistence boundary.
#[derive(Clone, Debug)]
pub struct WeatherSimulation {
    source: Arc<Particles>,
    prepared: Arc<Particles>,
    simulation: Simulation,
    direct: Vec<u16>,
    parameters: Vec<Option<ClusterParameters>>,
    clusters: BTreeMap<u32, Vec<Subquad>>,
    seed: u64,
    started: bool,
    /// re731: (moon phase, weekday, time of day) for updates 45/4E/4F.
    calendar: [u32; 3],
    /// re731: program launches waiting for the next tick.
    pending: Vec<u16>,
}
impl WeatherSimulation {
    #[cfg(feature = "lightning-owned-probe")]
    pub(crate) fn set_probe_replay(&mut self, replay: lightning_candidate::Replay) {
        self.simulation.weather_lightning = Some(replay);
    }
    #[cfg(feature = "lightning-owned-probe")]
    pub(crate) fn take_probe_replay(&mut self) -> Option<lightning_candidate::Replay> {
        self.simulation.weather_lightning.take()
    }
    #[cfg(all(test, feature = "lightning-owned-probe"))]
    pub(crate) fn drain_probe_sounds(&mut self) -> Vec<u32> {
        self.simulation.drain_sounds()
    }
    #[cfg(feature = "lightning-owned-probe")]
    pub(crate) fn probe_source(&self) -> Arc<Particles> {
        self.source.clone()
    }
    pub fn new(source: Arc<Particles>, direct: &[u16], seed: u64) -> Result<Self, String> {
        Self::new_inner(source, direct, seed, false, false)
    }
    /// re738: the latest update's screen-flash contributions.
    pub fn screen_flashes(&self) -> &[ScreenFlash] {
        &self.simulation.weather_flashes
    }
    /// re731: launch `generator` (a weather program's op 0x02) at the next
    /// advanced tick, beside the direct weather generators.
    pub fn launch(&mut self, generator: u16) -> Result<(), String> {
        if usize::from(generator) >= self.source.generators.len() || self.pending.len() >= 64 {
            return Err("weather program launch outside its folder".into());
        }
        self.pending.push(generator);
        Ok(())
    }
    /// re731: the calendar the moon and weekday updates read, from the host
    /// clock `tick` (60 Hz; 207,360 per day) and the time of day: the moon
    /// phase is ((day count of tick + half a day) / 7) mod 12 (an 84-day
    /// cycle), the weekday the day count mod 8.
    pub fn set_calendar(&mut self, tick: u64, day_phase: f32) {
        const DAY_TICKS: u64 = 207_360;
        let phase = ((tick + DAY_TICKS / 2) / DAY_TICKS / 7 % 12) as u32;
        let weekday = (tick / DAY_TICKS % 8) as u32;
        let now = (day_phase.clamp(0., 1.) * 5_184_000.) as u32 % 5_184_000;
        self.calendar = [phase, weekday, now];
    }
    /// re731: sound particles started/stopped since the last call
    /// (source-space positions).
    pub fn drain_sound_events(&mut self) -> Vec<SoundEvent> {
        self.simulation.drain_sound_events()
    }
    pub fn sound_positions(&self) -> Vec<(u32, [f32; 3])> {
        self.simulation.sound_positions()
    }
    /// The live sound particles' levels (volume and range).
    pub fn sound_levels(&self) -> Vec<(u32, SoundLevel)> {
        self.simulation.sound_levels()
    }
    pub fn finish_sound_particle(&mut self, id: u32) -> bool {
        self.simulation.finish_sound_particle(id)
    }
    fn new_inner(
        source: Arc<Particles>,
        direct: &[u16],
        seed: u64,
        lightning: bool,
        test_only_unrendered_mmb: bool,
    ) -> Result<Self, String> {
        if test_only_unrendered_mmb && !cfg!(any(test, feature = "lightning-owned-probe")) {
            return Err("test-only unrendered MMB mode is unavailable".into());
        }
        if lightning {
            source.validate_lightning_candidate(1)?;
            visibility::validate_lightning_candidate(&source)?;
        } else {
            source.validate_weather(1)?;
            visibility::validate(&source)?;
        }
        for g in &source.generators {
            if let Some(visual) = g
                .visual
                .and_then(|v| source.visuals.get(usize::from(v)))
                .filter(|v| v.kind.is_mmb())
            {
                #[cfg(any(test, feature = "lightning-owned-probe"))]
                let known_vm = test_only_unrendered_mmb
                    && lightning
                    && mmb::owned_vm_test_supported(
                        g.name,
                        visual.name,
                        &g.create,
                        g.anchor,
                        g.flags,
                        g.interval,
                        &g.ops,
                        true,
                    );
                #[cfg(not(any(test, feature = "lightning-owned-probe")))]
                let known_vm = {
                    let _ = visual;
                    false
                };
                if !known_vm {
                    mmb::certify(&g.create, g.anchor, g.flags, &g.ops)?;
                }
            }
        }
        if direct.len() > MAX_GENERATORS
            || direct.windows(2).any(|p| p[0] >= p[1])
            || direct.iter().any(|i| {
                source
                    .generators
                    .get(usize::from(*i))
                    .is_none_or(|g| g.flags & (1 << 12) == 0)
            })
        {
            return Err("invalid direct weather generator census".into());
        }
        let parameters = source
            .generators
            .iter()
            .map(ClusterParameters::of)
            .collect::<Result<Vec<_>, _>>()?;
        let budget = direct.iter().try_fold(0usize, |total, id| {
            let generator = &source.generators[usize::from(*id)];
            let count = if generator.single_file() {
                (generator.flags & 0x1ff) as usize + 1
            } else {
                generator.batch() as usize
            };
            let lifetime =
                i32::from(generator.create.life) + i32::from(generator.create.life_random);
            let cohorts = if generator.keep_one() {
                1
            } else {
                (lifetime.max(1) as usize).div_ceil(generator.interval[0] as usize + 1) + 1
            };
            total
                .checked_add(
                    count
                        .checked_mul(cohorts)
                        .ok_or("weather quad budget overflow")?,
                )
                .ok_or("weather quad budget overflow")
        })?;
        if budget > MAX_WEATHER_QUADS {
            return Err("weather resource exceeds the full-density quad budget; no density reduction was applied".into());
        }
        let mut prepared = (*source).clone();
        for generator in &mut prepared.generators {
            // Cluster displacement is evaluated once, per subquad, below.
            if generator.single_file() {
                generator.ops[1].retain(|op| !matches!(op.code, 0x02 | 0x06 | 0x07 | 0x08 | 0x56));
                generator.ops[2].retain(|op| !matches!(op.code, 0x03 | 0x2c));
            }
            // The owner supplies this per-frame factor; stored alpha is intact.
            generator.ops[2].retain(|op| op.code != 0x50);
            // Distance culling is handled before each direct emitter tick.
            generator.ops[0].retain(|op| op.code != 0x0a);
        }
        Ok(Self {
            source,
            prepared: Arc::new(prepared),
            simulation: Simulation::new(seed),
            direct: direct.to_vec(),
            parameters,
            clusters: BTreeMap::new(),
            seed,
            started: false,
            pending: Vec::new(),
            calendar: [0; 3],
        })
    }
    fn build_cluster(
        seed: u64,
        id: u32,
        generator: usize,
        source: &Particles,
        parameters: ClusterParameters,
    ) -> Vec<Subquad> {
        let count = (source.generators[generator].flags & 0x1ff) + 1;
        let mut random =
            Rng(seed ^ u64::from(id).wrapping_mul(0xd6e8_feb8_6659_fd93) ^ generator as u64);
        (0..count)
            .map(|_| {
                let z = (random.next() % 200_000) as f32 * 1e-5 - 1.;
                let y = (random.next() % 200_000) as f32 * 1e-5 - 1.;
                let x = (random.next() % 200_000) as f32 * 1e-5 - 1.;
                parameters.subquad(Vec3::new(x, y, z))
            })
            .collect()
    }
    pub fn tick(&self) -> u32 {
        self.simulation.tick()
    }
    pub fn live_particles(&self) -> usize {
        self.simulation.live_particles()
    }
    /// Full stored cluster census, including source-alpha-hidden cohorts.
    pub fn retained_quads(&self) -> usize {
        self.simulation
            .particles
            .iter()
            .map(|particle| self.clusters.get(&particle.id).map_or(1, Vec::len))
            .sum()
    }
    /// Retained source population, including transparent cohorts. Mesh also
    /// includes typed MMB; other kinds select their exact source class.
    pub fn retained_kind(&self, kind: VisualKind) -> usize {
        self.simulation
            .particles
            .iter()
            .filter(|p| {
                self.source.generators[p.generator]
                    .visual
                    .and_then(|v| self.source.visuals.get(usize::from(v)))
                    .is_some_and(|v| {
                        if kind == VisualKind::Mesh {
                            v.kind.is_mesh()
                        } else {
                            v.kind == kind
                        }
                    })
            })
            .map(|p| self.clusters.get(&p.id).map_or(1, Vec::len))
            .sum()
    }
    pub fn clear(&mut self) {
        self.simulation = Simulation::new(self.seed);
        self.clusters.clear();
        self.started = false;
    }
    fn culled(&self, generator: usize, camera: Camera) -> bool {
        let definition = &self.source.generators[generator];
        definition.ops[0]
            .iter()
            .filter(|op| op.code == 0x0a)
            .any(|op| {
                let far = if op.f(0) == 0. {
                    camera.distance
                } else {
                    op.f(0)
                };
                let distance = camera
                    .eye()
                    .distance(Vec3::from(definition.create.position));
                distance > far || distance < op.f(1)
            })
    }
    /// Age follows retained host ticks. An unchanged tick is a true pause;
    /// it does not reseed, restart direct generators, or age particle tails.
    pub fn advance_to(
        &mut self,
        tick: u32,
        camera: Camera,
        light: Option<[f32; 3]>,
    ) -> Result<(), String> {
        self.advance_to_at(tick, camera, light, 0.)
    }
    pub fn extended_state(&self) -> bool {
        visibility::extended(&self.source)
    }
    fn distance_state(&self) -> bool {
        visibility::distance(&self.source)
    }
    pub fn advance_to_at(
        &mut self,
        tick: u32,
        camera: Camera,
        light: Option<[f32; 3]>,
        day_phase: f32,
    ) -> Result<(), String> {
        if !day_phase.is_finite() || !(0. ..=1.).contains(&day_phase) {
            return Err("invalid weather day phase".into());
        }
        if !camera.valid() || tick < self.simulation.tick() {
            return Err("weather clock/camera requires its retained checkpoint".into());
        }
        let bones = [Mat4::IDENTITY];
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bones,
            size: 1.,
            light,
            ground: None,
        };
        if !self.started {
            for generator in &self.direct {
                self.simulation
                    .launch(&self.prepared, usize::from(*generator), None, &pose);
            }
            self.started = true;
        }
        self.simulation.weather_celestial = Some(celestial(
            camera.view.inverse().transform_point3(Vec3::ZERO),
            day_phase,
        ));
        if self.simulation.tick < tick {
            for generator in std::mem::take(&mut self.pending) {
                self.simulation
                    .launch(&self.prepared, usize::from(generator), None, &pose);
            }
        }
        while self.simulation.tick < tick {
            let old_ids: Vec<_> = self.simulation.particles.iter().map(|p| p.id).collect();
            self.simulation.weather_reserved_ids = Some(old_ids.iter().copied().collect());
            let culls: Vec<_> = self
                .simulation
                .instances
                .iter()
                .map(|instance| {
                    instance
                        .as_ref()
                        .is_some_and(|i| self.culled(i.generator, camera))
                })
                .collect();
            let mut masked = Vec::new();
            for (index, instance) in self.simulation.instances.iter_mut().enumerate() {
                if let Some(instance) = instance.as_mut().filter(|_| culls[index]) {
                    let synthetic_live = self.prepared.generators[instance.generator].keep_one()
                        && instance.live == 0;
                    masked.push((index, instance.countdown, synthetic_live));
                    // Suppress only emission. The indefinite owner and its
                    // existing particles keep updating while distance-culled.
                    instance.countdown = f32::MAX;
                    if synthetic_live {
                        instance.live = 1;
                    }
                }
            }
            self.simulation.weather_context = (self.extended_state()
                || self.simulation.weather_lightning.is_some()
                || ops_g::listens(&self.source))
            .then_some(UpdateContext {
                camera,
                day_phase,
                distance: self.distance_state(),
                calendar: self.calendar,
            });
            // re738: the screen accumulator is rebuilt every update.
            self.simulation.weather_flashes.clear();
            self.simulation
                .step(&self.prepared, &Schedule::default(), &pose);
            self.simulation.weather_reserved_ids = None;
            self.simulation.weather_context = None;
            let live = self
                .simulation
                .particles
                .iter()
                .map(|p| p.id)
                .collect::<std::collections::BTreeSet<_>>();
            self.simulation
                .weather_factors
                .retain(|id, _| live.contains(id));
            self.simulation
                .weather_views
                .retain(|id, _| live.contains(id));
            for (index, countdown, synthetic_live) in masked {
                if let Some(Some(instance)) = self.simulation.instances.get_mut(index) {
                    instance.countdown = countdown;
                    if synthetic_live {
                        instance.live = instance.live.saturating_sub(1);
                    }
                }
            }
            for particle in self
                .simulation
                .particles
                .iter_mut()
                .filter(|p| !old_ids.contains(&p.id))
            {
                // Bit26 captures inverse view once; source raw Z is negated.
                if particle.flags & FLAG_WORLD != 0 {
                    let mut position = particle.position;
                    position.z = -position.z;
                    particle.position = camera.view.inverse().transform_point3(position);
                    particle.fixed = Some(Mat4::IDENTITY);
                }
                if let Some(parameters) = self.parameters[particle.generator] {
                    let quads = Self::build_cluster(
                        self.seed,
                        particle.id,
                        particle.generator,
                        &self.source,
                        parameters,
                    );
                    self.clusters.insert(particle.id, quads);
                }
            }
            self.clusters
                .retain(|id, _| self.simulation.particles.iter().any(|p| p.id == *id));
        }
        Ok(())
    }
    /// The point lights of the live light particles, in source space
    /// ([`Simulation::lights`]).
    pub fn lights(&self) -> Vec<super::ParticleLight> {
        self.simulation.lights()
    }
    /// Source-space world matrices. The viewer performs its usual Y-up
    /// conversion once after the confirmed view-space cluster construction.
    pub fn draws(&self, camera: Camera, opacity: f32) -> Result<Vec<Draw>, String> {
        self.draws_grouped(camera, opacity).map(|(draws, _)| draws)
    }
    /// One native callback per parent, including every retained K subquad.
    /// Group admission order is regenerated from the saved particle order.
    pub fn draws_grouped(
        &self,
        camera: Camera,
        opacity: f32,
    ) -> Result<(Vec<Draw>, Vec<DrawGroup>), String> {
        if !camera.valid() || !opacity.is_finite() || !(0. ..=1.).contains(&opacity) {
            return Err("invalid weather draw context".into());
        }
        let rotation = Mat4::from_mat3(Mat3::from_mat4(camera.view));
        let inverse_rotation = rotation.inverse();
        let inverse_view = camera.view.inverse();
        let mut output = Vec::new();
        let mut groups = Vec::new();
        for particle in &self.simulation.particles {
            let Some(mut draw) = self.simulation.draw_particle(&self.prepared, particle) else {
                continue;
            };
            let mut factor = self
                .simulation
                .weather_factors
                .get(&particle.id)
                .copied()
                .unwrap_or(1.);
            let generator = &self.source.generators[particle.generator];
            if generator.ops[2].iter().any(|op| op.code == 0x50) {
                factor *= opacity;
            }
            // re738: a kind-0x39 flare ignores the particle matrix: it is
            // drawn from its anchor frame's translation (the sun or moon
            // position, source world) or, without an anchor frame, from
            // its raw position about the eye; its texture factor is the
            // stored colour with alpha × the update factor, truncated
            // (SPEC-weather-census-re734 §1.3, §1.5).
            if self.source.visuals[draw.visual].kind == VisualKind::Flare {
                let anchored = matches!(anchor_type(generator.anchor), 14 | 15);
                let point = if anchored {
                    self.simulation
                        .instance_frame(particle)
                        .transform_point3(Vec3::ZERO)
                } else {
                    inverse_view.transform_point3(Vec3::ZERO) + particle.position
                };
                let alpha = particle.colour[3].clamp(0, 255) as f32;
                let alpha = if factor < 1. {
                    (alpha * factor).max(0.).trunc()
                } else {
                    alpha
                };
                draw.tint = [
                    particle.colour[0].clamp(0, 255) as f32 / 255.,
                    particle.colour[1].clamp(0, 255) as f32 / 255.,
                    particle.colour[2].clamp(0, 255) as f32 / 255.,
                    alpha / 255.,
                ];
                draw.matrix = Mat4::from_translation(point);
                draw.facing = Facing::Fixed;
                if draw.tint[3] > 0. && point.is_finite() {
                    groups.push(DrawGroup {
                        particle: particle.id,
                        range: output.len()..output.len() + 1,
                        key: particle.sort,
                    });
                    output.push(draw);
                }
                continue;
            }
            let mmb = self.source.visuals[draw.visual].kind.is_mmb();
            // re738: blend letters 'd'/'h' replace the texture-factor alpha
            // with min(255, 2 × the high byte), 'b' with the high byte, after
            // the preparation (a zero factor still hides the particle); 'd'
            // also selects the bit-28 colour mode (SPEC-weather-census-
            // re734 §4.2).
            let letter = generator.ops[1]
                .iter()
                .rev()
                .find(|op| op.code == 0x1e)
                .map_or(0, |op| op.word(0));
            let replaced = match (letter & 0xff) as u8 {
                b'd' | b'h' => Some((2 * (letter >> 8)).min(255)),
                b'b' => Some((letter >> 8) & 0xff),
                _ => None,
            };
            if mmb {
                // Native preparation quantizes alpha exactly once after all
                // update-local factors, before the staged MMB texture shader.
                draw.tint[3] = if factor < 1. {
                    (particle.colour[3] as f32 * factor).max(0.).trunc() / 255.
                } else {
                    particle.colour[3] as f32 / 255.
                };
                if let Some(alpha) = replaced.filter(|_| factor > 0.) {
                    draw.tint[3] = alpha as f32 / 255.;
                }
                if letter & 0xff == u32::from(b'd') {
                    draw.mmb_bit28 = true;
                }
            } else {
                draw.tint[3] *= factor;
            }
            if draw.tint[3] <= 1e-3 {
                continue;
            }
            let parent = draw.matrix.transform_point3(Vec3::ZERO);
            let camera_centred = particle.flags & 4 != 0
                && particle.flags & 8 == 0
                && particle.flags & FLAG_WORLD == 0;
            let parent_view = if camera_centred {
                rotation.transform_vector3(parent)
            } else if particle.flags & (1 << 17) != 0 && particle.flags & 4 == 0 {
                let mut local = particle.position;
                if particle.flags & FLAG_BILLBOARD != 0 && (particle.flags >> 6) & 7 == 0 {
                    local.y = -local.y;
                }
                camera.view.transform_point3(
                    self.simulation
                        .instance_frame(particle)
                        .transform_point3(Vec3::ZERO),
                ) + local
            } else {
                camera.view.transform_point3(parent)
            };
            let mode3 = (particle.flags >> 6) & 7 == 3;
            if mode3 {
                draw.matrix = aim_mode3(
                    draw.matrix,
                    self.simulation.instance_frame(particle),
                    inverse_view.transform_point3(Vec3::ZERO),
                );
            }
            let local = Mat4::from_mat3(Mat3::from_mat4(draw.matrix));
            let key = if particle.flags & (1 << 22) != 0 {
                particle.sort
            } else {
                particle.sort - parent_view.z
            };
            if !key.is_finite() {
                return Err("nonfinite weather parent prepared queue key".into());
            }
            if mmb {
                draw.sort = key;
            }
            let billboard =
                !mode3 && (particle.flags & FLAG_BILLBOARD != 0 || (particle.flags >> 6) & 7 == 2);
            let quad_linear = if billboard {
                Mat4::from_rotation_x(PI) * local
            } else {
                rotation * local
            };
            let generator_frame =
                Mat4::from_mat3(Mat3::from_mat4(self.simulation.instance_frame(particle)));
            let relative = self.parameters[particle.generator];
            let age = (particle.total - particle.life - 1.).max(0.);
            let quads = self.clusters.get(&particle.id);
            let count = quads.map_or(1, Vec::len);
            let start = output.len();
            for index in 0..count {
                let offset = match (relative, quads) {
                    (Some(parameters), Some(quads)) => inverse_rotation.transform_vector3(
                        generator_frame.transform_vector3(parameters.position(quads[index], age)),
                    ),
                    _ => Vec3::ZERO,
                };
                let mut quad = draw;
                quad.matrix =
                    inverse_view * Mat4::from_translation(parent_view + offset) * quad_linear;
                quad.facing = Facing::Fixed;
                if quad.matrix.is_finite() {
                    output.push(quad);
                }
            }
            if output.len() > start {
                groups.push(DrawGroup {
                    particle: particle.id,
                    range: start..output.len(),
                    key,
                });
            }
        }
        if output.len() > MAX_WEATHER_QUADS {
            return Err("weather live quad budget exceeded".into());
        }
        Ok((output, groups))
    }
}

/// re734: orientation mode 3 (create flag bits 6-8 = 3) aims the
/// particle's local +X at the camera eye: in the generator frame, a pitch
/// about Z by the eye's elevation, then a yaw about Y by -atan2(dz, dx),
/// applied after the particle's own rotation and scale (SPEC-weather-sky-
/// raster-re734 §3.4). It is not a screen-plane billboard; the sun meshes
/// (`suns`, `yuhi`, ...) are authored facing +X.
fn aim_mode3(matrix: Mat4, frame: Mat4, eye: Vec3) -> Mat4 {
    let generator = Mat3::from_mat4(frame);
    let Some(inverse) = Some(generator.inverse()).filter(|m| m.is_finite()) else {
        return matrix;
    };
    let position = matrix.transform_point3(Vec3::ZERO);
    let d = (inverse * (eye - position)).normalize_or_zero();
    if d == Vec3::ZERO {
        return matrix;
    }
    let pitch = d.y.clamp(-1., 1.).asin();
    let yaw = (-d.z).atan2(d.x);
    let aim = Mat3::from_rotation_y(yaw) * Mat3::from_rotation_z(pitch);
    let local = inverse * Mat3::from_mat4(matrix);
    let linear = generator * aim * local;
    Mat4::from_translation(position) * Mat4::from_mat3(linear)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn weather_mode3_aims_local_x_at_the_eye_in_the_generator_frame() {
        let frame = Mat4::from_rotation_y(0.7);
        let matrix = frame
            * Mat4::from_translation(Vec3::new(5., -2., 1.))
            * Mat4::from_scale(Vec3::splat(3.));
        let eye = Vec3::new(-40., -30., 25.);
        let aimed = aim_mode3(matrix, frame, eye);
        let position = matrix.transform_point3(Vec3::ZERO);
        assert!(aimed.transform_point3(Vec3::ZERO).distance(position) < 1e-4);
        let x = aimed.transform_vector3(Vec3::X);
        assert!((x.length() - 3.).abs() < 1e-4, "scale kept");
        assert!(x.normalize().dot((eye - position).normalize()) > 0.9999);
    }
    #[test]
    fn weather_cluster_uses_cube_offset_and_normalized_radial_motion_once() {
        let rain = ClusterParameters {
            radius: 20.,
            velocity: Vec3::new(0., 0.3, 0.),
            acceleration: Vec3::new(0., 0.005, 0.),
            ..Default::default()
        };
        let quad = rain.subquad(Vec3::new(0.5, -0.5, 0.));
        assert!(rain.position(quad, 20.).distance(Vec3::new(10., -3., 0.)) < 1e-5);
        assert!(rain.position(quad, 40.).distance(Vec3::new(10., 6., 0.)) < 1e-5);
        let radial = ClusterParameters {
            radius: 10.,
            ellipsoid: Vec3::new(2., 1., 1.),
            radial_speed: 2.,
            radial_acceleration: -0.5,
            ..Default::default()
        };
        let quad = radial.subquad(Vec3::new(0.3, 0.4, 0.));
        assert!(quad.offset.distance(Vec3::new(6., 4., 0.)) < 1e-5);
        assert!(quad.direction.distance(Vec3::new(0.6, 0.8, 0.)) < 1e-5);
        assert!(radial.position(quad, 2.).distance(Vec3::new(7.8, 6.4, 0.)) < 1e-5);
    }
    #[test]
    fn weather_sun_and_moon_follow_the_day_and_the_84_day_moon_cycle() {
        let eye = Vec3::new(10., -5., 3.);
        // Noon: the sun is overhead (source Y down), the moon below.
        let [sun, moon] = celestial(eye, 0.5);
        assert!(sun.distance(eye + Vec3::new(0., -1000., 0.)) < 0.5, "{sun}");
        assert!(moon.distance(eye + Vec3::new(0., 900., 0.)) < 0.5, "{moon}");
        // Midnight: the moon is overhead, the sun below.
        let [sun, moon] = celestial(eye, 0.);
        assert!(
            moon.distance(eye + Vec3::new(0., -900., 0.)) < 0.5,
            "{moon}"
        );
        assert!(sun.distance(eye + Vec3::new(0., 1000., 0.)) < 0.5, "{sun}");
        // 06:00: the sun is on the +X horizon, 1000 from the eye.
        let [sun, _] = celestial(Vec3::ZERO, 0.25);
        assert!(sun.x > 999. && sun.y.abs() < 1., "{sun}");
        // Moon phase: 12 phases of 7 days (84-day cycle), switching at noon;
        // weekday: 8-day week.
        let day = 207_360u64;
        let mut simulation = WeatherSimulation::new(rain(), &[0], 1).unwrap();
        for (tick, phase, weekday) in [
            (0, 0, 0),
            (day * 6 + day / 2 - 1, 0, 6),
            (day * 6 + day / 2, 1, 6),
            (day * 9, 1, 1),
            (day * 84 + day / 2, 0, 4),
        ] {
            simulation.set_calendar(tick, 0.25);
            assert_eq!(simulation.calendar, [phase, weekday, 1_296_000], "{tick}");
        }
    }
    pub(crate) fn rain() -> Arc<Particles> {
        let mut set = sample_particles();
        set.generators.truncate(1);
        let generator = &mut set.generators[0];
        generator.anchor = 0;
        generator.caster = Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        };
        generator.target = generator.caster;
        generator.flags = GEN_SINGLE_FILE | (1 << 12) | 299;
        generator.interval = [19, 0];
        generator.create.flags = 4;
        generator.create.position = [0., -35., 0.];
        generator.create.life = 60;
        generator.create.life_random = 0;
        generator.ops = [
            vec![],
            vec![
                Op {
                    code: 0x02,
                    reg: 0,
                    args: vec![0., 0.3, 0.].into_iter().map(f32::to_bits).collect(),
                },
                Op {
                    code: 0x06,
                    reg: 0,
                    args: vec![20f32.to_bits(), 0],
                },
                Op {
                    code: 0x56,
                    reg: 0,
                    args: vec![],
                },
            ],
            vec![
                Op {
                    code: 0x03,
                    reg: 0,
                    args: vec![0., 0.005, 0.].into_iter().map(f32::to_bits).collect(),
                },
                Op {
                    code: 0x50,
                    reg: 0,
                    args: vec![],
                },
            ],
            vec![],
        ];
        Arc::new(set)
    }
    fn camera() -> Camera {
        Camera {
            view: Mat4::IDENTITY,
            distance: 100.,
        }
    }
    #[test]
    fn weather_direct_clusters_hold_count_alpha_pause_and_retained_resume() {
        let source = rain();
        let mut simulation = WeatherSimulation::new(source, &[0], 42).unwrap();
        simulation.advance_to(21, camera(), None).unwrap();
        let full = simulation.draws(camera(), 1.).unwrap();
        assert_eq!(full.len(), 600, "two parent clusters retain all300quads");
        let half = simulation.draws(camera(), 0.5).unwrap();
        assert_eq!(half.len(), full.len());
        for (a, b) in half.iter().zip(&full) {
            assert_eq!(a.tint[3], b.tint[3] * 0.5);
        }
        assert_eq!(
            simulation.draws(camera(), 0.5).unwrap(),
            half,
            "opacity never compounds storedalpha"
        );
        simulation.advance_to(21, camera(), None).unwrap();
        assert_eq!(
            simulation.draws(camera(), 1.).unwrap(),
            full,
            "pausedhosttickdoesnotage"
        );
        let mut continued = simulation.clone();
        simulation.advance_to(61, camera(), None).unwrap();
        continued.advance_to(61, camera(), None).unwrap();
        assert_eq!(
            continued.draws(camera(), 1.).unwrap(),
            simulation.draws(camera(), 1.).unwrap()
        );
        simulation.clear();
        assert_eq!(
            simulation.live_particles(),
            0,
            "weather retirementhardcleansownedparticles"
        );
    }
    #[test]
    fn weather_cluster_current_inverse_view_rotation_is_separate_from_quad_scale() {
        let mut simulation = WeatherSimulation::new(rain(), &[0], 42).unwrap();
        simulation.advance_to(1, camera(), None).unwrap();
        let particle = &mut simulation.simulation.particles[0];
        particle.position = Vec3::new(0., -35., 0.);
        particle.scale = Vec3::ONE;
        let id = particle.id;
        simulation.clusters.insert(
            id,
            vec![Subquad {
                offset: Vec3::X,
                direction: Vec3::ZERO,
                velocity: Vec3::ZERO,
            }],
        );
        let rotated = Camera {
            view: Mat4::from_rotation_y(PI / 2.),
            ..camera()
        };
        let draw = simulation.draws(rotated, 1.).unwrap()[0];
        let view = rotated.view * draw.matrix;
        assert!(
            view.transform_point3(Vec3::ZERO)
                .distance(Vec3::new(0., -35., 1.))
                < 1e-5
        );
        assert!(
            view.transform_point3(Vec3::X * 0.1)
                .distance(Vec3::new(0., -35., 0.9))
                < 1e-5
        );
        simulation.simulation.particles[0].scale = Vec3::splat(10.);
        let scaled = simulation.draws(rotated, 1.).unwrap()[0];
        assert!(
            (rotated.view * scaled.matrix)
                .transform_point3(Vec3::ZERO)
                .distance(Vec3::new(0., -35., 1.))
                < 1e-5,
            "quad mesh scale never expands the cluster volume"
        );
    }
    #[test]
    fn weather_birth_camera_is_retained_and_culling_does_not_destroy_the_owner() {
        let mut set = rain();
        {
            let generator = &mut Arc::make_mut(&mut set).generators[0];
            generator.create.flags = FLAG_WORLD | FLAG_BILLBOARD;
            generator.create.position = [0., 0., 10.];
            generator.ops[1].retain(|op| op.code == 0x56);
            generator.ops[2].clear();
        }
        let mut simulation = WeatherSimulation::new(set, &[0], 42).unwrap();
        simulation.advance_to(1, camera(), None).unwrap();
        assert_eq!(
            simulation.simulation.particles[0].position,
            Vec3::new(0., 0., -10.)
        );
        let moved = Camera {
            view: Mat4::from_translation(Vec3::NEG_X * 10.),
            ..camera()
        };
        simulation.advance_to(21, moved, None).unwrap();
        assert_eq!(
            simulation.simulation.particles[0].position,
            Vec3::new(0., 0., -10.)
        );
        assert_eq!(
            simulation.simulation.particles[1].position,
            Vec3::new(10., 0., -10.)
        );
        let mut set = rain();
        Arc::make_mut(&mut set).generators[0].ops[0].push(Op {
            code: 0x0a,
            reg: 0,
            args: vec![10f32.to_bits(), 0],
        });
        let mut simulation = WeatherSimulation::new(set, &[0], 42).unwrap();
        let far = Camera {
            view: Mat4::from_translation(Vec3::NEG_X * 100.),
            ..camera()
        };
        simulation.advance_to(10, far, None).unwrap();
        assert_eq!(simulation.live_particles(), 0);
        let near = Camera {
            view: Mat4::from_translation(Vec3::new(0., 35., 0.)),
            ..camera()
        };
        simulation.advance_to(11, near, None).unwrap();
        assert_eq!(
            simulation.live_particles(),
            1,
            "returning into range resumes the same indefinite generator"
        );
    }
}
