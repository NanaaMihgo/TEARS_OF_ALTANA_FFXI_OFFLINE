//! re757: the owned effect-type NPC models of the warp sites (re751): the
//! Home Point crystal (look 51, `ROM/3/25.DAT`) and the Survival Guide
//! (look 2433, `ROM/318/32.DAT`). Their looks are type-5 generators, not a
//! skinned mesh; `original_emote::effect_model` resolves each file's own
//! binding routine against the owned generator graph (the codec the action
//! effects cache uses), and [`Presenter`] runs it with the particle
//! simulation the emotes use, anchored at the site, looping the routine.
//!
//! Cache `FFXIEMDL` (private, `FFXI_EFFECT_MODELS`): the bake reads the
//! owned install; the runtime reads only the cache. No owned bytes are
//! embedded here.
use crate::original_emote_particle::{self as px, Draw, Particles, Schedule};
use crate::rig_probe::SourceFile;
use std::path::Path;
use std::sync::Arc;
use world_core::area::fingerprint;

pub const MAGIC: &[u8; 8] = b"FFXIEMDL";
pub const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const HOME_POINT_ROUTINES: [[u8; 4]; 2] = [*b"aper", *b"bind"];
const GUIDE_ROUTINES: [[u8; 4]; 1] = [*b"main"];
const GEYSER_ROUTINES: [[[u8; 4]; 1]; 3] = [[*b"kkj2"], [*b"kkj1"], [*b"kkj3"]];
const POINT_ROUTINES: [[u8; 4]; 1] = [*b"str0"];

/// What a model stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Site {
    HomePoint,
    SurvivalGuide,
    /// The gathering points' sparkles (`world_core::helm`).
    HarvestingPoint,
    LoggingPoint,
    /// Mining and excavation points.
    MiningPoint,
    /// The steam of Dangruf Wadi's geysers, in the order of
    /// `world_core::geysers::GEYSERS`. Not a look: routines of the zone's
    /// own file, whose generators stand at their places in the zone.
    Geyser1,
    Geyser2,
    Geyser3,
    /// The eight elementals, by element. Their skinned mesh is a handful of
    /// blank triangles (the earth elemental's alone is a body): the orbs and
    /// lights are the generators of its file that start by themselves, on the
    /// bones of its skeleton.
    FireElemental,
    IceElemental,
    AirElemental,
    EarthElemental,
    WaterElemental,
    ThunderElemental,
    LightElemental,
    DarkElemental,
}
impl Site {
    pub const GEYSERS: [Self; 3] = [Self::Geyser1, Self::Geyser2, Self::Geyser3];
    /// The elementals, in the order of their models.
    pub const ELEMENTALS: [Self; 8] = [
        Self::FireElemental,
        Self::IceElemental,
        Self::AirElemental,
        Self::EarthElemental,
        Self::WaterElemental,
        Self::ThunderElemental,
        Self::LightElemental,
        Self::DarkElemental,
    ];
    pub const ALL: [Self; 16] = [
        Self::HomePoint,
        Self::SurvivalGuide,
        Self::HarvestingPoint,
        Self::LoggingPoint,
        Self::MiningPoint,
        Self::Geyser1,
        Self::Geyser2,
        Self::Geyser3,
        Self::FireElemental,
        Self::IceElemental,
        Self::AirElemental,
        Self::EarthElemental,
        Self::WaterElemental,
        Self::ThunderElemental,
        Self::LightElemental,
        Self::DarkElemental,
    ];
    /// The elemental a creature of owned model `model` is: 436-443, and the
    /// summoned spirits' 8-15, whose files hold the same model.
    pub fn elemental(model: u16) -> Option<Self> {
        let at = match model {
            8..=15 => model - 8,
            436..=443 => model - 436,
            _ => return None,
        };
        Some(Self::ELEMENTALS[usize::from(at)])
    }
    /// Whether the look is a creature's: posed on its bones, and started
    /// once instead of looped.
    pub fn creature(self) -> bool {
        Self::ELEMENTALS.contains(&self)
    }
    fn code(self) -> u8 {
        self as u8
    }
    fn from_code(c: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.code() == c)
    }
    /// The owned look model (LandSandBoat's look word, re751); 0 for the
    /// steam, which is no look.
    pub fn look(self) -> u16 {
        match self {
            Self::HomePoint => 51,
            Self::SurvivalGuide => 2433,
            Self::HarvestingPoint => 2422,
            Self::LoggingPoint => 2423,
            Self::MiningPoint => 2424,
            Self::Geyser1 | Self::Geyser2 | Self::Geyser3 => 0,
            Self::FireElemental => 436,
            Self::IceElemental => 437,
            Self::AirElemental => 438,
            Self::EarthElemental => 439,
            Self::WaterElemental => 440,
            Self::ThunderElemental => 441,
            Self::LightElemental => 442,
            Self::DarkElemental => 443,
        }
    }
    /// The owned model file of the look; `None` for a creature's, which is
    /// the file the install's own tables give its model.
    pub fn source(self) -> Option<SourceFile> {
        Some(match self {
            Self::HomePoint => SourceFile {
                path: "ROM/3/25.DAT",
                bytes: 77120,
                sha256: "107a0ac5c7fe7e16868346f68c59bc142f9a2abed9a83b2cdf006ebf6a0ff1c3",
            },
            Self::SurvivalGuide => SourceFile {
                path: "ROM/318/32.DAT",
                bytes: 140336,
                sha256: "aff56973fd175d2494ee0f39edd0bced56d50dcf4a6bef7dc426663d48363f82",
            },
            Self::HarvestingPoint => SourceFile {
                path: "ROM/317/117.DAT",
                bytes: 25760,
                sha256: "d76ac0b285c3241048e36ae3e3499c8bf0c7d53071b8c788b7d08a759579a29d",
            },
            Self::LoggingPoint => SourceFile {
                path: "ROM/317/118.DAT",
                bytes: 25760,
                sha256: "246b8b811e30acbf8ded3772e4a26dac7fd3ff0dc70dd975d5e5fcaa38ab2f09",
            },
            Self::MiningPoint => SourceFile {
                path: "ROM/317/119.DAT",
                bytes: 25760,
                sha256: "c125d00cb347a8e43e424a0b7c6d05b6d50645b660ccb26744735e120b3d01dd",
            },
            Self::Geyser1 | Self::Geyser2 | Self::Geyser3 => SourceFile {
                path: "ROM/0/52.DAT",
                bytes: 10082848,
                sha256: "01980b398442673af7ee11a683b131ee3941e9afd48f01fa49590aca3c4e79c3",
            },
            _ => return None,
        })
    }
    fn read(self, root: &Path) -> Result<Vec<u8>, String> {
        if let Some(source) = self.source() {
            return crate::rig_probe::read_source(root, source);
        }
        let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
        let slot = formats::ftable::model_slot(self.look());
        let file = tables
            .resolve(slot as usize)
            .ok_or_else(|| format!("the install has no model {}", self.look()))?;
        crate::rig_probe::read_installed(root, &file.relative_path())
    }
    /// Whether the engine's marker still stands in for part of the look:
    /// the guide's book generators (`nul1`, `lin1`, `rg01`) use ops the
    /// particle simulation does not model (create 0x77, update 0x58), so
    /// its owned glow is drawn around the engine's book. The crystal's
    /// left-out launches are two sparkle quad sets; its body is whole.
    pub fn keeps_marker(self) -> bool {
        matches!(self, Self::SurvivalGuide)
    }
    /// The routines presented together (engine-authored choice: the
    /// crystal's `aper` and `bind` programs, the guide's `main`); none for a
    /// creature, whose look runs by itself.
    pub fn routines(self) -> &'static [[u8; 4]] {
        match self {
            Self::HomePoint => &HOME_POINT_ROUTINES,
            Self::SurvivalGuide => &GUIDE_ROUTINES,
            Self::HarvestingPoint | Self::LoggingPoint | Self::MiningPoint => &POINT_ROUTINES,
            Self::Geyser1 => &GEYSER_ROUTINES[0],
            Self::Geyser2 => &GEYSER_ROUTINES[1],
            Self::Geyser3 => &GEYSER_ROUTINES[2],
            _ => &[],
        }
    }
}

/// One cached model.
#[derive(Clone, Debug)]
pub struct Model {
    pub site: Site,
    pub particles: Arc<Particles>,
    pub schedule: Arc<Schedule>,
    /// The routine's length in ticks; the presenter starts it again after.
    pub length: u16,
}

/// The cache.
#[derive(Clone, Debug, Default)]
pub struct Cache {
    pub models: Vec<Model>,
}

impl Cache {
    pub fn model(&self, site: Site) -> Option<&Model> {
        self.models.iter().find(|m| m.site == site)
    }
}

/// The rules of a cache without the elementals, still read: such a build
/// keeps its crystals and guides, and its elementals stay unseen.
fn rules_before_elementals() -> u64 {
    fingerprint(b"effect-models-v1:look51-rom3-25-aper-bind:look2433-rom318-32-main:looks2422-2424-rom317-117-119-str0:zone191-rom0-52-kkj2-kkj1-kkj3:own-type7-routines:root-points:system-bank-0-0:action-particle-codec")
}
/// The rules of a cache whose elementals only ran their appear routine, still
/// read: most of their lights go out after it.
fn rules_of_arrivals() -> u64 {
    fingerprint(b"effect-models-v2:v1-sites:looks436-443-aper-own-skeleton-points")
}
fn rules() -> u64 {
    fingerprint(b"effect-models-v3:v1-sites:looks436-443-self-running-own-skeleton-points")
}

fn resolve(
    site: Site,
    bytes: &[u8],
    system: Option<Vec<u8>>,
) -> Result<crate::original_emote::effect_model::Resolved, String> {
    use crate::original_emote::effect_model;
    if site.creature() {
        effect_model::resolve_standing(bytes, system)
    } else {
        effect_model::resolve(bytes, system, site.routines(), false)
    }
}

/// Bake both models from an owned install. Returns the cache and, per
/// model, the launches the routine has that were left out.
/// Per model, the launches its routines have that were left out.
pub type LeftOut = Vec<(Site, Vec<String>)>;

pub fn bake(root: &Path) -> Result<(Cache, LeftOut), String> {
    let system = crate::original_emote::effect_model::system(root)?;
    let mut cache = Cache::default();
    let mut skipped = Vec::new();
    for site in Site::ALL {
        let bytes = site.read(root)?;
        let r = resolve(site, &bytes, Some(system.clone()))?;
        skipped.push((site, r.skipped));
        cache.models.push(Model {
            site,
            particles: Arc::new(r.particles),
            schedule: Arc::new(r.schedule),
            length: r.length,
        });
    }
    Ok((cache, skipped))
}

/// Audit: resolve another routine of a site's model file (generators,
/// visuals, launches and the launches left out).
pub fn survey(
    root: &Path,
    site: Site,
    routine: [u8; 4],
) -> Result<(usize, usize, usize, Vec<String>), String> {
    let system = crate::original_emote::effect_model::system(root)?;
    let bytes = site.read(root)?;
    let r = crate::original_emote::effect_model::resolve(
        &bytes,
        Some(system),
        &[routine],
        site.creature(),
    )?;
    Ok((
        r.particles.generators().len(),
        r.particles.visuals().len(),
        r.schedule.launches().len(),
        r.skipped,
    ))
}

/// re763 research: resolve routines of any owned model file (read
/// unchecked, never cached) into a [`Model`] for a survey: does an NPC
/// look without a rig record draw with its own routines?
pub fn survey_file(
    root: &Path,
    path: &str,
    routines: &[[u8; 4]],
) -> Result<(Model, Vec<String>), String> {
    let system = crate::original_emote::effect_model::system(root)?;
    let bytes = std::fs::read(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
    let r = crate::original_emote::effect_model::resolve(&bytes, Some(system), routines, false)?;
    Ok((
        Model {
            site: Site::SurvivalGuide,
            particles: Arc::new(r.particles),
            schedule: Arc::new(r.schedule),
            length: r.length,
        },
        r.skipped,
    ))
}

fn put(out: &mut Vec<u8>, b: &[u8]) {
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(b);
}

pub fn encode(cache: &Cache) -> Result<Vec<u8>, String> {
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(rules().to_le_bytes());
    out.extend((cache.models.len() as u32).to_le_bytes());
    for m in &cache.models {
        out.push(m.site.code());
        out.extend(m.length.to_le_bytes());
        let blob = crate::bundle::encode_action_particles(
            &m.particles,
            std::slice::from_ref(&*m.schedule),
        )
        .map_err(|e| e.to_string())?;
        put(&mut out, &blob);
    }
    let sum = fingerprint(&out);
    out.extend(sum.to_le_bytes());
    Ok(out)
}

pub fn decode(b: &[u8]) -> Result<Cache, String> {
    let bad = || "Not a private effect model cache (FFXIEMDL).".to_string();
    if b.len() > MAX_BYTES || b.len() < 32 || &b[..8] != MAGIC {
        return Err(bad());
    }
    let (body, sum) = b.split_at(b.len() - 8);
    if fingerprint(body).to_le_bytes() != sum {
        return Err("Effect model cache checksum mismatch.".into());
    }
    let u32_at = |at: usize| -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            body.get(at..at + 4).ok_or_else(bad)?.try_into().unwrap(),
        ))
    };
    let known = [rules(), rules_of_arrivals(), rules_before_elementals()].map(u64::to_le_bytes);
    if u32_at(8)? != VERSION || !known.iter().any(|r| body.get(12..20) == Some(&r[..])) {
        return Err("Effect model cache version or rules differ.".into());
    }
    let n = u32_at(20)? as usize;
    if n > Site::ALL.len() {
        return Err(bad());
    }
    let mut at = 24;
    let mut cache = Cache::default();
    for _ in 0..n {
        let site = Site::from_code(*body.get(at).ok_or_else(bad)?).ok_or_else(bad)?;
        let length = u16::from_le_bytes(
            body.get(at + 1..at + 3)
                .ok_or_else(bad)?
                .try_into()
                .unwrap(),
        );
        let len = u32_at(at + 3)? as usize;
        let blob = body.get(at + 7..at + 7 + len).ok_or_else(bad)?;
        at += 7 + len;
        let (particles, mut schedules) =
            crate::bundle::decode_action_particles(blob).map_err(|e| e.to_string())?;
        if schedules.len() != 1 || cache.model(site).is_some() {
            return Err(bad());
        }
        cache.models.push(Model {
            site,
            particles: Arc::new(particles),
            schedule: Arc::new(schedules.remove(0)),
            length,
        });
    }
    if at != body.len() {
        return Err(bad());
    }
    Ok(cache)
}

pub fn read(path: &Path) -> Result<Cache, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.len() as usize > MAX_BYTES {
        return Err("Effect model cache is too large.".into());
    }
    decode(&std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?)
}

pub fn write(path: &Path, cache: &Cache) -> Result<(), String> {
    std::fs::write(path, encode(cache)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// The routine's length the presenter loops at (a routine shorter than a
/// second still runs for one).
fn period(model: &Model) -> u32 {
    u32::from(model.length).max(60)
}

/// One site's running model: the emotes' particle simulation over the
/// model's set, anchored at `world` (source frame: the site's engine
/// matrix converted by the caller). The routine's launches repeat every
/// period, so the look never runs out. A simulation's clock is 16-bit, so
/// the presenter starts a fresh one every window (a whole number of
/// periods, at most about eight minutes); within a window the look is a
/// pure function of the ticks run since the window began.
pub struct Presenter {
    model: Model,
    seed: u64,
    simulation: px::Simulation,
    /// The schedule repeated over the periods queued so far.
    looped: Schedule,
    periods: u32,
    window: u32,
    /// Run the routine a single time.
    once: bool,
    /// What it started goes on for good (a creature's look).
    stands: bool,
    eye: Option<glam::Vec3>,
}

/// The longest window, in ticks.
const WINDOW: u32 = 30_000;

impl Presenter {
    pub fn new(model: Model, seed: u64) -> Self {
        Self {
            simulation: px::Simulation::new(seed),
            looped: Schedule::default(),
            periods: 0,
            window: 0,
            seed,
            model,
            once: false,
            stands: false,
            eye: None,
        }
    }
    /// A presenter that runs its routine a single time.
    pub fn once(model: Model, seed: u64) -> Self {
        Self {
            once: true,
            ..Self::new(model, seed)
        }
    }
    /// A creature's look: its generators are started a single time and go on
    /// (an older cache's appear routine: those it leaves running).
    pub fn standing(model: Model, seed: u64) -> Self {
        Self {
            stands: true,
            ..Self::new(model, seed)
        }
    }
    /// Whether a single run is over and its last particles are gone.
    pub fn over(&self, tick: u32) -> bool {
        self.once && tick > period(&self.model) && self.simulation.live_particles() == 0
    }
    /// Where the camera is (source frame): a generator with a range (emitter
    /// op 0x0A) runs only within it, and without a camera not at all.
    pub fn look_from(&mut self, eye: glam::Vec3) {
        self.eye = Some(eye);
    }
    pub fn model(&self) -> &Model {
        &self.model
    }
    /// Run to `tick` ticks since the site appeared, anchored at `world`.
    pub fn advance_to(&mut self, tick: u32, world: glam::Mat4) {
        self.advance_posed(tick, world, &[glam::Mat4::IDENTITY]);
    }
    /// [`Self::advance_to`] on a body whose bone frames are `bones` (source
    /// frame, actor space).
    pub fn advance_posed(&mut self, tick: u32, world: glam::Mat4, bones: &[glam::Mat4]) {
        let period = period(&self.model);
        let span = (WINDOW / period).max(1) * period;
        let window = tick / span;
        if window != self.window {
            self.simulation = px::Simulation::new(self.seed);
            self.looped = Schedule::default();
            self.periods = 0;
            self.window = window;
        }
        let local = tick % span;
        // The repeated launches, one period ahead of the tick. A generator
        // that keeps one particle alive (the crystal's standing body) is
        // launched in the first period only: it never runs out.
        let wanted = if self.once || self.stands {
            1
        } else {
            (local / period + 1).min(span / period)
        };
        let generators = self.model.particles.generators();
        while self.periods < wanted {
            let base = (self.periods * period) as u16;
            // A standing look's later windows go on without its arrival.
            let arrived = self.stands && self.window > 0;
            for l in self.model.schedule.launches.iter().filter(|l| {
                let keeps = generators[usize::from(l.generator)].keeps_one();
                let stopped = self
                    .model
                    .schedule
                    .stops
                    .iter()
                    .any(|(_, g)| *g == l.generator);
                let endless = l.duration == crate::original_emote::effect_model::ENDLESS;
                (self.periods == 0 || !keeps) && (!arrived || endless || (keeps && !stopped))
            }) {
                self.looped.launches.push(px::Launch {
                    at: if arrived {
                        0
                    } else {
                        base.saturating_add(l.at)
                    },
                    duration: l.duration,
                    generator: l.generator,
                });
            }
            for (at, g) in self.model.schedule.stops.iter().filter(|_| !arrived) {
                self.looped.stops.push((base.saturating_add(*at), *g));
            }
            self.periods += 1;
        }
        let pose = px::Pose {
            world,
            bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let view = self.eye.map(|eye| px::ops_j::PathView {
            camera: px::weather::Camera {
                view: glam::Mat4::from_translation(-eye),
                distance: px::ops_j::DEFAULT_FAR,
            },
            day_phase: 0.,
            calendar: px::ops_j::calendar(0, 0.),
        });
        // A camera that is not finite is no camera.
        let _ = self.simulation.set_path_view(view);
        self.simulation
            .advance_to(&self.model.particles, &self.looped, local, &pose);
        self.simulation.drain_sounds();
    }
    /// The live particles' draws (source frame).
    pub fn draws(&self) -> Vec<Draw> {
        self.simulation.draws(&self.model.particles)
    }
    pub fn tick(&self) -> u32 {
        self.simulation.tick()
    }
    pub fn live_particles(&self) -> usize {
        self.simulation.live_particles()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_cache_round_trips_and_a_damaged_one_is_refused() {
        let bytes = encode(&Cache::default()).unwrap();
        assert!(decode(&bytes).unwrap().models.is_empty());
        let mut bad = bytes.clone();
        bad[20] ^= 1;
        assert!(decode(&bad).is_err());
        assert!(decode(b"FFXIEVNT").is_err());
        assert_eq!(Site::HomePoint.look(), 51);
        assert!(!Site::HomePoint.keeps_marker() && Site::SurvivalGuide.keeps_marker());
    }

    /// Owned data: every elemental shows itself around its own bones, for as
    /// long as it stands (testers met a Water Elemental with a name plate and
    /// no body).
    #[test]
    fn owned_elementals_have_a_lasting_body() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        let system = crate::original_emote::effect_model::system(root).unwrap();
        let rows = crate::monster_models::table().unwrap();
        for site in Site::ELEMENTALS {
            let bytes = site.read(root).unwrap();
            let r = resolve(site, &bytes, Some(system.clone())).unwrap();
            let started = r.particles.generators().len();
            let model = Model {
                site,
                particles: Arc::new(r.particles),
                schedule: Arc::new(r.schedule),
                length: r.length,
            };
            let rig = crate::monster_models::lookup_field(&rows, "", Some(site.look()))
                .unwrap()
                .load(root, Path::new("."))
                .unwrap();
            let bones = rig.bone_frames(crate::creature::Motion::Idle, 0.).unwrap();
            let mut p = Presenter::standing(model, 7);
            for tick in [600, 1200, 6000, WINDOW - 10, WINDOW + 600, 3 * WINDOW + 600] {
                p.advance_posed(tick, glam::Mat4::IDENTITY, &bones);
                let draws = p.draws();
                assert!(!draws.is_empty() && draws.len() < 200, "{site:?} {tick}");
                // Source space is y down: the body floats above its feet.
                let highest = draws
                    .iter()
                    .map(|d| -d.matrix.w_axis.y)
                    .fold(f32::MIN, f32::max);
                assert!((0.3..4.).contains(&highest), "{site:?} {tick} {highest}");
            }
            // All of it goes on, not the glow alone: testers met a Thunder
            // Elemental without its lightning.
            assert!(started > 1, "{site:?}");
            let mut seen = std::collections::BTreeSet::new();
            for tick in (3 * WINDOW + 600..3 * WINDOW + 1200).step_by(5) {
                p.advance_posed(tick, glam::Mat4::IDENTITY, &bones);
                seen.extend(p.draws().iter().map(|d| d.visual));
            }
            if site == Site::ThunderElemental {
                let names = p.model().particles.visuals();
                let seen: Vec<_> = seen.iter().map(|v| names[*v].name()).collect();
                for name in [*b"ina ", *b"biri", *b"pou "] {
                    assert!(seen.contains(&name), "{site:?} {seen:?}");
                }
            }
        }
    }

    #[test]
    fn the_elementals_are_known_by_their_models() {
        assert_eq!(Site::elemental(440), Some(Site::WaterElemental));
        assert_eq!(Site::elemental(12), Some(Site::WaterElemental));
        assert_eq!((Site::elemental(435), Site::elemental(444)), (None, None));
        for site in Site::ELEMENTALS {
            assert_eq!(Site::elemental(site.look()), Some(site));
        }
        // A cache of an earlier build is still read.
        for rules in [rules_before_elementals(), rules_of_arrivals()] {
            let mut old = encode(&Cache::default()).unwrap();
            old[12..20].copy_from_slice(&rules.to_le_bytes());
            let at = old.len() - 8;
            let sum = fingerprint(&old[..at]);
            old[at..].copy_from_slice(&sum.to_le_bytes());
            assert!(decode(&old).is_ok());
        }
    }

    /// Owned data: both models bake, round-trip through the cache and
    /// present a steady look (the crystal's standing body is launched once).
    #[test]
    fn owned_site_models_bake_and_present() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let (cache, _) = bake(Path::new(&root)).unwrap();
        let again = decode(&encode(&cache).unwrap()).unwrap();
        for site in Site::ALL {
            let (a, b) = (cache.model(site).unwrap(), again.model(site).unwrap());
            assert_eq!(
                a.particles.generators().len(),
                b.particles.generators().len()
            );
            assert_eq!(*a.schedule, *b.schedule);
            let mut p = Presenter::new(b.clone(), 1);
            // A geyser's generators stand at their places in the zone.
            if matches!(site, Site::Geyser1 | Site::Geyser2 | Site::Geyser3) || site.creature() {
                assert!(!b.particles.generators().is_empty(), "{site:?}");
                continue;
            }
            // The points' generators run only near a camera.
            p.look_from(glam::Vec3::new(0., -1.5, -5.));
            let live: Vec<_> = (12..=60)
                .map(|t| {
                    p.advance_to(t * 10, glam::Mat4::IDENTITY);
                    p.draws().len()
                })
                .collect();
            // A point twinkles; the others are steady.
            let steady = matches!(site, Site::HomePoint | Site::SurvivalGuide);
            assert!(
                live.iter().all(|n| (*n > 0 || !steady) && *n < 200) && live.iter().any(|n| *n > 0),
                "{site:?} {live:?}"
            );
        }
        let crystal = cache.model(Site::HomePoint).unwrap();
        assert!(crystal
            .particles
            .visuals()
            .iter()
            .any(|v| v.name() == *b"sil "));
    }
}
